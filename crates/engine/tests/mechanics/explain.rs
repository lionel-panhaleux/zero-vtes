//! Boundary tests for read-only clarity diagnostics (`explain.rs`):
//! unplayable hand reasons, live stat breakdown sums, and public active effects.

use crate::common::{
    bleed, block, fallback, fixture_vampire, hand, in_play, pick, pick_when, plain, play, request,
    until,
};
use zvtes::copies::CopyId;
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::explain::{ActiveEffectTag, ActiveScope, ExpectedTiming, StatTermKind, UnplayableKind};
use zvtes::game::{Engine, Step};
use zvtes::ids::SeatId;
use zvtes::state::{find_card, find_library, CardId, CardInPlay, Expiry, TimedStat};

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

#[test]
fn intercept_breakdown_reads_acting_minion_and_keeps_negative_gear_under_no_gear() {
    use zvtes::cards::{Bearer, Layer, Modifier, Scope, Stat};

    // Chandler Hungerford gets +1 intercept when attempting to block Gangrel.
    // Acting minion is non-Gangrel (Babalawo Alafin, Harbinger of Skulls)
    // hunting with Din of the Damned (`no_gear_intercept = true`).
    let mut e = Engine::bare(3);
    let acting = e.add_minion(SeatId(0), find_card("Babalawo Alafin"), 5, false);
    let blocker = e.add_minion(SeatId(1), find_card("Chandler Hungerford"), 3, false);
    let chandler_card = find_card("Chandler Hungerford");

    // Equip Sport Bike (+1 intercept gear) and a negative-intercept gear
    // layer (-1).
    let bike = find_library("Sport Bike");
    let bike_id = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::entering(
        bike,
        CopyId::NONE,
        SeatId(1),
        Some(blocker),
        0,
    ));
    e.state.layers.push(Layer {
        scope: Scope::InPlay,
        modifier: Modifier::Bearer {
            stat: Stat::Intercept,
            n: 1,
            during: &[],
            who: Bearer::Any,
        },
        source: bike_id,
    });
    let neg_gear = find_library("Camera Phone");
    let neg_id = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::entering(
        neg_gear,
        CopyId::NONE,
        SeatId(1),
        Some(blocker),
        0,
    ));
    e.state.layers.push(Layer {
        scope: Scope::InPlay,
        modifier: Modifier::Bearer {
            stat: Stat::Intercept,
            n: -1,
            during: &[],
            who: Bearer::Any,
        },
        source: neg_id,
    });
    hand(&mut e, 0, &["Din of the Damned"]);
    hand(&mut e, 1, &["Enhanced Senses"]);

    pick(
        &mut e,
        Choice::TakeAction {
            minion: acting,
            action: ActionKind::Hunt,
            target: None,
        },
    );
    // Play Din of the Damned in ActionAsAnnounced to set `no_gear_intercept`.
    pick_when(&mut e, play(0, 0, acting));
    let _ = request(&mut e);
    assert!(e.action().unwrap().no_gear_intercept);

    let terms = e.intercept_breakdown(blocker);
    let live = e.action().unwrap().intercept_of(&e.state, blocker);
    assert_eq!(live, -1);
    assert_eq!(terms.iter().map(|t| t.n).sum::<i32>(), live);
    assert!(
        !terms
            .iter()
            .any(|t| t.crypt && t.card == Some(chandler_card)),
        "non-Gangrel acting must not trigger Chandler's vs-Gangrel intercept: {terms:?}"
    );
    assert!(
        !terms.iter().any(|t| !t.crypt && t.card == Some(bike)),
        "positive gear intercept must be dropped under no_gear_intercept: {terms:?}"
    );
    assert!(
        terms.iter().any(|t| t.kind == StatTermKind::Card
            && !t.crypt
            && t.card == Some(neg_gear)
            && t.n == -1),
        "negative gear intercept must remain attributed under no_gear_intercept: {terms:?}"
    );

    // Against a Gangrel acting minion, Chandler's printed +1 intercept appears.
    let mut e2 = Engine::bare(3);
    let gangrel = e2.add_minion(
        SeatId(0),
        find_card("Camille Devereux, The Raven"),
        5,
        false,
    );
    let chandler2 = e2.add_minion(SeatId(1), find_card("Chandler Hungerford"), 3, false);
    pick(&mut e2, bleed(gangrel));
    let _ = request(&mut e2);

    let terms2 = e2.intercept_breakdown(chandler2);
    assert_eq!(
        terms2.iter().map(|t| t.n).sum::<i32>(),
        e2.action().unwrap().intercept_of(&e2.state, chandler2)
    );
    assert!(
        terms2.iter().any(|t| {
            t.kind == StatTermKind::Card && t.crypt && t.card == Some(chandler_card) && t.n == 1
        }),
        "Gangrel acting must trigger Chandler's printed +1 intercept: {terms2:?}"
    );
}

#[test]
fn diagnose_mode_covers_once_per_action_conditional_limited_bleed_boons_and_as_played() {
    use zvtes::decision::DecisionRequest;

    // 1. Real `once_per_action` + conditional limited bleed (`Foreshadowing
    // Destruction` [DOM] when prey pool <= 9) + `modifier_bars` (Arnulf).
    let mut e = Engine::bare(3);
    let acting = e.add_minion(SeatId(0), find_card("Marchesa Liliana"), 6, false);
    e.state.minions[acting.index()]
        .gained_levels
        .extend(["dom", "dom", "obf", "obf"]);
    let blocker = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    e.state.seats[1].pool = 9;
    let cloak = find_library("Cloak the Gathering");
    let foreshadow = find_library("Foreshadowing Destruction");
    let conditioning = find_library("Conditioning");
    hand(
        &mut e,
        0,
        &[
            "Cloak the Gathering",
            "Cloak the Gathering",
            "Conditioning",
            "Foreshadowing Destruction",
            "Lost in Crowds",
        ],
    );
    hand(&mut e, 1, &["Enhanced Senses", "Enhanced Senses"]);

    pick(&mut e, bleed(acting));
    // Pass acting impulse so blocker attempts to block, making stealth needed.
    pick(&mut e, Choice::Pass);
    pick_when(&mut e, block(blocker));
    // Play first Cloak the Gathering -> second copy blocked by
    // `once_per_action`.
    pick_when(&mut e, play(0, 0, acting));
    // Let blocker add intercept so stealth is still needed on the second copy.
    pick(&mut e, Choice::Pass);
    pick_when(&mut e, play(0, 0, blocker));
    let req = request(&mut e);
    assert_eq!(req.window, WindowLabel::ActionBlock);
    assert_eq!(req.seat, SeatId(0));
    assert_eq!(
        e.explain_unplayable_card(&req, cloak).reason,
        UnplayableKind::AlreadyPlayedTurn
    );

    // Play Conditioning (uses limited bleed) -> Foreshadowing Destruction
    // (mode 0 unconditional + mode 1 conditional `BleedTargetPoolAtMost(9)`)
    // must report `LimitedBleedUsed` (not `ConditionNotMet`).
    let cond_pos = e.state.seats[0]
        .hand
        .iter()
        .position(|&c| c == conditioning)
        .expect("Conditioning in hand");
    pick(&mut e, play(cond_pos as u8, 0, acting));
    let req_after_cond = request(&mut e);
    assert_eq!(req_after_cond.seat, SeatId(0));
    assert_eq!(
        e.explain_unplayable_card(&req_after_cond, foreshadow)
            .reason,
        UnplayableKind::LimitedBleedUsed
    );

    // Let Arnulf attempt to block (`modifier_bars` adds `dom`), then check
    // a Dominate modifier (`Bonding`) is reported as `Barred`.
    let mut e_bar = Engine::bare(3);
    let act_b = e_bar.add_minion(SeatId(0), find_card("Marchesa Liliana"), 6, false);
    e_bar.state.minions[act_b.index()]
        .gained_levels
        .extend(["dom", "obf"]);
    let arn = e_bar.add_minion(SeatId(1), find_card("Arnulf Jormungandrsson"), 8, false);
    let bonding = find_library("Bonding");
    hand(&mut e_bar, 0, &["Bonding", "Cloak the Gathering"]);
    pick(&mut e_bar, bleed(act_b));
    // Pass acting impulse so Arnulf can attempt to block.
    pick(&mut e_bar, Choice::Pass);
    pick_when(&mut e_bar, block(arn));
    let req_bar = request(&mut e_bar);
    assert_eq!(req_bar.seat, SeatId(0));
    assert_eq!(
        e_bar.explain_unplayable_card(&req_bar, bonding).reason,
        UnplayableKind::Barred
    );

    // 2. Boons under `Blood Trade` (`NoBoons`): non-entering political Boon
    // (`Consanguineous Boon`) is NOT falsely Barred; entering-play
    // `Major Boon` IS Barred.
    let mut e_boon = Engine::bare(3);
    let v0 = e_boon.add_minion(SeatId(0), find_card("Marchesa Liliana"), 6, false);
    e_boon.state.minions[v0.index()].locked = true;
    in_play(&mut e_boon, 2, "Blood Trade", None);
    let consang = find_library("Consanguineous Boon");
    let minion_req = DecisionRequest::new(SeatId(0), WindowLabel::MinionPhase, vec![Choice::Pass]);
    let d_consang = e_boon.explain_unplayable_card(&minion_req, consang);
    assert_ne!(
        d_consang.reason,
        UnplayableKind::Barred,
        "non-entering Boon must not be Barred under NoBoons"
    );
    assert_eq!(d_consang.reason, UnplayableKind::NoActor);

    let mut e_major = Engine::bare(3);
    let bleeder = e_major.add_minion(SeatId(0), find_card("Marchesa Liliana"), 6, false);
    let v1 = e_major.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    e_major.state.minions[v1.index()].gained_levels.push("aus");
    in_play(&mut e_major, 2, "Blood Trade", None);
    let major = find_library("Major Boon");
    hand(&mut e_major, 1, &["Telepathic Counter"]);
    hand(&mut e_major, 2, &["Major Boon"]);
    pick(&mut e_major, bleed(bleeder));
    let decl_req = until(&mut e_major, SeatId(1), WindowLabel::ActionBlocksDeclined);
    let seat2_decl = DecisionRequest::new(SeatId(2), decl_req.window, vec![Choice::Pass]);
    assert_eq!(
        e_major.explain_unplayable_card(&seat2_decl, major).reason,
        UnplayableKind::Barred
    );

    // 3. `CardAsPlayed`: passes `as_played_top()` (`played`) and excludes
    // Wake/AnyImpulse.
    let mut e_ap = Engine::bare(3);
    let v_act = e_ap.add_minion(SeatId(0), find_card("Marchesa Liliana"), 6, false);
    let v_def = e_ap.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    let _ = v_def;
    let sudden = find_library("Sudden Reversal");
    let wake = find_library("Wake with Evening's Freshness");
    let angel = find_library("Angel of Berlin");
    hand(&mut e_ap, 0, &["Govern the Unaligned"]);
    hand(
        &mut e_ap,
        1,
        &[
            "Direct Intervention",
            "Sudden Reversal",
            "Wake with Evening's Freshness",
            "Angel of Berlin",
        ],
    );
    pick(&mut e_ap, play(0, 0, v_act));
    let ap_req = request(&mut e_ap);
    assert_eq!(ap_req.window, WindowLabel::CardAsPlayed);
    assert_eq!(ap_req.seat, SeatId(1));

    // AnyImpulse is NOT open in CardAsPlayed (`Angel of Berlin`), while
    // `Wake with Evening's Freshness` carries `Window::CardAsPlayed`.
    assert_eq!(
        e_ap.explain_unplayable_card(&ap_req, angel).reason,
        UnplayableKind::WrongWindow
    );
    assert_eq!(
        e_ap.explain_unplayable_card(&ap_req, wake).reason,
        UnplayableKind::NoActor
    );
    // Sudden Reversal requires `PlayedCardIsMaster` — Govern is not a master.
    assert_eq!(
        e_ap.explain_unplayable_card(&ap_req, sudden).reason,
        UnplayableKind::ConditionNotMet
    );
}

#[test]
fn play_windows_for_eliminates_open_play_window_drifts() {
    use zvtes::decision::DecisionRequest;

    // 1. InfluenceTransfers opens `InfluencedOut` / `InfluencePhaseOwn`.
    let mut e_inf = Engine::bare(3);
    e_inf.add_minion(SeatId(0), plain("Giovanni", 0), 4, false);
    let proxy = find_library("Proxy Kissed");
    let inf_req = DecisionRequest::new(
        SeatId(0),
        WindowLabel::InfluenceTransfers,
        vec![Choice::Pass],
    );
    let d_proxy = e_inf.explain_unplayable_card(&inf_req, proxy);
    assert_eq!(
        d_proxy.reason,
        UnplayableKind::NoTarget,
        "InfluencedOut card must open in InfluenceTransfers (not WrongWindow): {d_proxy:?}"
    );

    // 2. DiscardPhase closes `Window::DiscardPhase` once `event_played` or
    // `dpa == 0`.
    let mut e_disc = Engine::bare(3);
    let event_card = find_library("Blood Trade");
    e_disc.state.seats[0].dpa = 1;
    e_disc.state.seats[0].event_played = true;
    let disc_req = DecisionRequest::new(SeatId(0), WindowLabel::DiscardPhase, vec![Choice::Pass]);
    assert_eq!(
        e_disc.explain_unplayable_card(&disc_req, event_card).reason,
        UnplayableKind::WrongWindow
    );

    // 3. Action windows respect `ActionCtx::action_windows` (no ActionDuring in
    // ActionAsAnnounced; no ActionBlockAttempt while ActionState::Open).
    let mut e_act = Engine::bare(3);
    let acting = e_act.add_minion(SeatId(0), find_card("Marchesa Liliana"), 6, false);
    e_act.state.minions[acting.index()]
        .gained_levels
        .extend(["dom", "obf", "obt"]);
    let _def = e_act.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    let conditioning = find_library("Conditioning");
    let hedonism = find_library("Hedonism");
    hand(&mut e_act, 0, &["Seduction", "Conditioning", "Hedonism"]);
    pick(&mut e_act, bleed(acting));
    let aa_req = request(&mut e_act);
    assert_eq!(aa_req.window, WindowLabel::ActionAsAnnounced);
    assert_eq!(
        e_act.explain_unplayable_card(&aa_req, conditioning).reason,
        UnplayableKind::WrongWindow
    );

    // Pass as-announced -> ActionBlock (`ActionState::Open`);
    // ActionBlockAttempt-only card (`Hedonism`) is WrongWindow until a block
    // attempt is declared.
    pick(&mut e_act, Choice::Pass);
    let open_req = request(&mut e_act);
    assert_eq!(open_req.window, WindowLabel::ActionBlock);
    assert_eq!(
        e_act.explain_unplayable_card(&open_req, hedonism).reason,
        UnplayableKind::WrongWindow
    );

    // 4. CombatPreventionAllocation has no play windows (not even
    // CombatDamagePrevention or AnyImpulse).
    let mut e_alloc = Engine::bare(2);
    let a = e_alloc.add_minion(SeatId(0), fixture_vampire(|c| c.capacity == 5, 0), 5, false);
    e_alloc.state.minions[a.index()]
        .gained_levels
        .extend(["pro", "pro"]);
    let _a2 = e_alloc.add_minion(SeatId(0), plain("Ventrue", 0), 5, false);
    let z = e_alloc.add_minion(SeatId(1), fixture_vampire(|c| c.capacity == 5, 1), 5, false);
    e_alloc.state.minions[z.index()]
        .gained_levels
        .extend(["ani", "pro"]);
    let skin = find_library("Skin of Rock");
    let angel = find_library("Angel of Berlin");
    hand(
        &mut e_alloc,
        0,
        &["Flesh of Marble", "Skin of Rock", "Angel of Berlin"],
    );
    hand(&mut e_alloc, 1, &["Carrion Crows", "Wolf Claws"]);
    pick(&mut e_alloc, bleed(a));
    pick_when(&mut e_alloc, block(z));
    pick_when(&mut e_alloc, play(0, 1, a)); // Flesh of Marble [PRO]
    pick_when(&mut e_alloc, play(0, 0, z)); // Carrion Crows
    pick_when(&mut e_alloc, play(0, 0, z)); // Wolf Claws
    let alloc_req = until(
        &mut e_alloc,
        SeatId(0),
        WindowLabel::CombatPreventionAllocation,
    );
    assert_eq!(
        e_alloc.explain_unplayable_card(&alloc_req, skin).reason,
        UnplayableKind::WrongWindow
    );
    assert_eq!(
        e_alloc.explain_unplayable_card(&alloc_req, angel).reason,
        UnplayableKind::WrongWindow
    );
}

#[test]
fn strike_breakdown_handles_second_swap_and_special_strike_terms() {
    use zvtes::cards::StrikeKind;

    // Real Winged Second combat: main combatant `z` (Theo Bell, strength 2)
    // vs second `w` (strength 1) so `second_swap` holds a side with different
    // strength than the swapped-in second.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), fixture_vampire(|c| c.capacity == 6, 0), 6, false);
    let _a2 = e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let z = e.add_minion(SeatId(1), find_card("Theo Bell"), 7, false);
    let w = e.add_minion(SeatId(1), plain("Ventrue", 1), 4, false);
    e.state.minions[w.index()].gained_levels = vec!["FLIGHT", "FLIGHT"];
    hand(&mut e, 1, &["Winged Second"]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(z));
    pick_when(&mut e, play(0, 0, w));
    // Advance until the second's own strike request (`second_swap` active).
    let sec_req = loop {
        let req = request(&mut e);
        if req.window == WindowLabel::CombatStrike
            && e.combat().is_some_and(|c| c.second_swap.is_some())
        {
            break req;
        }
        e.choose(fallback(&req));
    };
    assert_eq!(sec_req.seat, SeatId(1));

    // During `second_swap`, `strike_breakdown(1, Hand)` must evaluate the
    // swapped-in second `w` (strength 1), NOT the held main combatant `z`
    // (Theo Bell, strength 2).
    let hand_k = StrikeKind::Hand { bonus: 0 };
    let told = e
        .combat()
        .unwrap()
        .strike_told(&e.state, e.action(), 1, hand_k)
        .unwrap();
    let terms = e.strike_breakdown(1, hand_k);
    assert_eq!(told.n, 1);
    assert_eq!(terms.iter().map(|t| t.n).sum::<i32>(), i32::from(told.n));
    assert!(
        !terms.iter().any(|t| t.kind == StatTermKind::Reduction),
        "second_swap must not synthesize a reduction from held main combatant: {terms:?}"
    );

    // Special strike kinds (`BurnEquipment`, `CapacityGap`) must yield
    // non-empty breakdowns summing identically to `strike_told`.
    let burn_k = StrikeKind::BurnEquipment { damage: 4 };
    let burn_told = e
        .combat()
        .unwrap()
        .strike_told(&e.state, e.action(), 0, burn_k)
        .unwrap();
    let burn_terms = e.strike_breakdown(0, burn_k);
    assert_eq!(burn_told.n, 4);
    assert_eq!(
        burn_terms.iter().map(|t| t.n).sum::<i32>(),
        i32::from(burn_told.n)
    );
    assert!(!burn_terms.is_empty());

    let gap_k = StrikeKind::CapacityGap { minus: 0, cap: 5 };
    let gap_told = e
        .combat()
        .unwrap()
        .strike_told(&e.state, e.action(), 0, gap_k)
        .unwrap();
    let gap_terms = e.strike_breakdown(0, gap_k);
    let expected_gap = e
        .state
        .capacity_by(a, SeatId(0))
        .unwrap()
        .saturating_sub(e.state.capacity_by(w, SeatId(0)).unwrap());
    assert_eq!(gap_told.n, expected_gap);
    assert!(gap_told.n > 0);
    assert_eq!(
        gap_terms.iter().map(|t| t.n).sum::<i32>(),
        i32::from(gap_told.n)
    );
    assert!(!gap_terms.is_empty());
}

#[test]
fn unplayable_explains_referendum_terms_requirements_targets_actor_and_in_play_abilities() {
    use zvtes::explain::UnplayableCond;
    use zvtes::state::CardInPlay;

    // 1. Camarilla's Iron Fist in a 2-player duel with a titled Camarilla
    // vampire: fails allocation across >= 2 other Methuselahs.
    let mut e_duel = Engine::bare(2);
    let prince = e_duel.add_minion(SeatId(0), find_card("Marcus Vitel"), 10, false);
    let _opp = e_duel.add_minion(SeatId(1), plain("Brujah", 0), 5, false);
    let iron_fist = find_library("Camarilla's Iron Fist");
    let parity = find_library("Parity Shift");
    let reckless = find_library("Reckless Agitation");
    let ventrue_hq = find_library("Ventrue Headquarters");
    let cloak_of_blood = find_library("Cloak of Blood");
    let ind_vamp = e_duel.add_minion(
        SeatId(0),
        fixture_vampire(
            |c| c.sect == Some(zvtes::crypt::Sect::Independent) && c.capacity >= 5,
            0,
        ),
        5,
        false,
    );
    let _ = ind_vamp;
    hand(
        &mut e_duel,
        0,
        &[
            "Camarilla's Iron Fist",
            "Parity Shift",
            "Reckless Agitation",
            "Cloak of Blood",
        ],
    );
    // Seat 0 and Seat 1 have equal pool (30 vs 30), so Parity Shift has no
    // Methuselah with strictly more pool.
    let req_duel = request(&mut e_duel);
    assert_eq!(req_duel.window, WindowLabel::MinionPhase);

    let d_fist = e_duel.explain_unplayable_card(&req_duel, iron_fist);
    assert_eq!(d_fist.reason, UnplayableKind::ConditionNotMet);
    assert_eq!(
        d_fist.condition,
        Some(UnplayableCond::NotEnoughOtherMethuselahs)
    );
    assert_eq!(d_fist.n, Some(2));

    let d_reckless = e_duel.explain_unplayable_card(&req_duel, reckless);
    assert_eq!(d_reckless.reason, UnplayableKind::ConditionNotMet);
    assert_eq!(
        d_reckless.condition,
        Some(UnplayableCond::NotEnoughOtherMethuselahs)
    );
    assert_eq!(d_reckless.n, Some(2));

    let d_parity = e_duel.explain_unplayable_card(&req_duel, parity);
    assert_eq!(d_parity.reason, UnplayableKind::ConditionNotMet);
    assert_eq!(
        d_parity.condition,
        Some(UnplayableCond::NoMethuselahMorePool)
    );

    // Cloak of Blood requires a vampire in torpor (`NoTargetInTorpor`).
    let d_cloak = e_duel.explain_unplayable_card(&req_duel, cloak_of_blood);
    assert_eq!(d_cloak.reason, UnplayableKind::NoTarget);
    assert_eq!(d_cloak.condition, Some(UnplayableCond::NoTargetInTorpor));

    // 2. Priority ordering: without a Camarilla/titled vampire, shallower
    // trait requirements report BEFORE downstream referendum term failures.
    let mut e_traits = Engine::bare(2);
    let _untitled = e_traits.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
    let _opp2 = e_traits.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    hand(&mut e_traits, 0, &["Camarilla's Iron Fist", "Parity Shift"]);
    let req_traits = request(&mut e_traits);

    let d_parity_notitle = e_traits.explain_unplayable_card(&req_traits, parity);
    assert_eq!(d_parity_notitle.reason, UnplayableKind::MissingRequirement);
    assert_eq!(
        d_parity_notitle.condition,
        Some(UnplayableCond::RequiresTitle)
    );
    assert_eq!(d_parity_notitle.detail.as_deref(), Some("prince/justicar"));

    let d_fist_notitle = e_traits.explain_unplayable_card(&req_traits, iron_fist);
    assert_eq!(d_fist_notitle.reason, UnplayableKind::MissingRequirement);
    assert!(matches!(
        d_fist_notitle.condition,
        Some(UnplayableCond::RequiresSect | UnplayableCond::RequiresTitle)
    ));

    // Sabbat titled vampire in a 2p duel fails sect (`camarilla`) before duel
    // allocation terms.
    let mut e_sabbat = Engine::bare(2);
    let _archbishop = e_sabbat.add_minion(
        SeatId(0),
        find_card("Ambrosio Luis Monçada, Plenipotentiary"),
        10,
        false,
    );
    let _opp3 = e_sabbat.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    hand(&mut e_sabbat, 0, &["Camarilla's Iron Fist"]);
    let req_sabbat = request(&mut e_sabbat);
    let d_fist_sabbat = e_sabbat.explain_unplayable_card(&req_sabbat, iron_fist);
    assert_eq!(d_fist_sabbat.reason, UnplayableKind::MissingRequirement);
    assert_eq!(d_fist_sabbat.condition, Some(UnplayableCond::RequiresSect));
    assert_eq!(d_fist_sabbat.detail.as_deref(), Some("camarilla"));

    // 3. Staged-minion mismatch: seat 0 controls both a Prince and an untitled
    // vampire, and seat 1 has strictly more pool so Parity Shift IS legal for
    // the Prince — `explain_unplayable_for_actor` explains why the untitled
    // vampire cannot play it.
    let mut e_staged = Engine::bare(2);
    let _prince_ok = e_staged.add_minion(SeatId(0), find_card("Marcus Vitel"), 10, false);
    let untitled_m = e_staged.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
    let _opp4 = e_staged.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    e_staged.state.seats[0].pool = 20;
    e_staged.state.seats[1].pool = 30;
    hand(&mut e_staged, 0, &["Parity Shift"]);
    let req_staged = request(&mut e_staged);
    let d_actor = e_staged
        .explain_unplayable_for_actor(&req_staged, parity, untitled_m)
        .expect("actor-specific diagnostic for untitled vampire");
    assert_eq!(d_actor.reason, UnplayableKind::MissingRequirement);
    assert_eq!(d_actor.condition, Some(UnplayableCond::RequiresTitle));
    assert_eq!(d_actor.detail.as_deref(), Some("prince/justicar"));

    // 4. Clan requirement on a Master card (`Ventrue Headquarters`, snake_case
    // clan detail per protocol.md §12) and `NoEquippableInHand`
    // (`Concealed Weapon` in combat with no equipment in hand).
    let mut e_master = Engine::bare(2);
    let brujah = e_master.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
    let _opp5 = e_master.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    hand(&mut e_master, 0, &["Ventrue Headquarters", "Blood Doll"]);
    let m_req = until(&mut e_master, SeatId(0), WindowLabel::MasterPhase);
    let d_hq = e_master.explain_unplayable_card(&m_req, ventrue_hq);
    assert_eq!(d_hq.reason, UnplayableKind::MissingRequirement);
    assert_eq!(d_hq.condition, Some(UnplayableCond::RequiresClan));
    assert_eq!(d_hq.detail.as_deref(), Some("ventrue"));

    // 5. In-play active ability unavailability: locked location timed in the
    // current phase (`Dreams of the Sphinx` in MasterPhase), locked
    // `Barrens, The` with empty hand reports `CardLocked` ahead of downstream
    // `NotEnoughDiscardCards`, and `Vessel` (Unlock-only) stays quiet.
    let dreams_card = find_library("Dreams of the Sphinx");
    let dreams_id = zvtes::state::CardId(e_master.state.cards.len() as u32);
    let mut dreams = CardInPlay::new(dreams_card, SeatId(0), None, 0);
    dreams.locked = true;
    e_master.state.cards.push(dreams);
    let d_dreams = e_master
        .explain_in_play_card(&m_req, dreams_id)
        .expect("locked Dreams of the Sphinx in MasterPhase");
    assert_eq!(d_dreams.reason, UnplayableKind::Barred);
    assert_eq!(d_dreams.condition, Some(UnplayableCond::CardLocked));
    let barrens_card = find_library("Barrens, The");
    let barrens_id = zvtes::state::CardId(e_master.state.cards.len() as u32);
    let mut barrens = CardInPlay::new(barrens_card, SeatId(0), None, 0);
    barrens.locked = true;
    e_master.state.cards.push(barrens);
    e_master.state.seats[0].hand.clear();
    let d_barrens = e_master
        .explain_in_play_card(&m_req, barrens_id)
        .expect("locked Barrens with empty hand");
    assert_eq!(d_barrens.reason, UnplayableKind::Barred);
    assert_eq!(d_barrens.condition, Some(UnplayableCond::CardLocked));
    let vessel_card = find_library("Vessel");
    let vessel_id = zvtes::state::CardId(e_master.state.cards.len() as u32);
    e_master
        .state
        .cards
        .push(CardInPlay::new(vessel_card, SeatId(0), Some(brujah), 0));
    assert_eq!(e_master.explain_in_play_card(&m_req, vessel_id), None);

    // 6. Sweep of audited requirement, term, target, actor-filter, and combat
    // placement checks: `NoEquippableInHand` (`Concealed Weapon`), silent
    // non-combatant equipment, `actor_candidates` mismatch, capacity, and
    // `NoTargetCardInPlay` (`Arson`).
    let mut e_cb = Engine::bare(2);
    let fighter = e_cb.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
    e_cb.state.minions[fighter.index()]
        .gained_levels
        .push("ani");
    let bystander = e_cb.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let blocker = e_cb.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    let sniper_card = find_library("Sniper Rifle");
    let sniper_id = zvtes::state::CardId(e_cb.state.cards.len() as u32);
    e_cb.state
        .cards
        .push(CardInPlay::new(sniper_card, SeatId(0), Some(bystander), 0));
    let concealed = find_library("Concealed Weapon");
    hand(&mut e_cb, 0, &["Concealed Weapon", "Carrion Crows"]);
    pick(&mut e_cb, bleed(fighter));
    pick_when(&mut e_cb, block(blocker));
    let strike_req = until(&mut e_cb, SeatId(0), WindowLabel::CombatBeforeRange);
    let d_cw = e_cb.explain_unplayable_card(&strike_req, concealed);
    assert_eq!(d_cw.reason, UnplayableKind::ConditionNotMet);
    assert_eq!(d_cw.condition, Some(UnplayableCond::NoEquippableInHand));
    // Bystander's Sniper Rifle is not in this combat -> quiet (`None`).
    assert_eq!(e_cb.explain_in_play_card(&strike_req, sniper_id), None);

    let mut e_sweep = Engine::bare(2);
    let young = e_sweep.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let locked_v = e_sweep.add_minion(SeatId(0), plain("Ventrue", 0), 6, false);
    e_sweep.state.minions[locked_v.index()].locked = true;
    let torpid_v = e_sweep.add_minion(SeatId(0), plain("Ventrue", 1), 6, true);
    let _opp6 = e_sweep.add_minion(SeatId(1), plain("Ventrue", 2), 5, false);
    let arson = find_library("Arson");
    let govern = find_library("Govern the Unaligned");
    hand(
        &mut e_sweep,
        0,
        &["Cloak of Blood", "Arson", "Govern the Unaligned"],
    );
    let sweep_req = request(&mut e_sweep);
    let d_cap = e_sweep.explain_unplayable_card(&sweep_req, cloak_of_blood);
    assert_eq!(d_cap.reason, UnplayableKind::MissingRequirement);
    assert_eq!(
        d_cap.condition,
        Some(UnplayableCond::RequiresCapacityAtLeast)
    );
    assert_eq!(d_cap.n, Some(6));
    let d_arson = e_sweep.explain_unplayable_card(&sweep_req, arson);
    assert_eq!(d_arson.reason, UnplayableKind::NoTarget);
    assert_eq!(d_arson.condition, Some(UnplayableCond::NoTargetCardInPlay));
    assert_eq!(d_arson.detail.as_deref(), Some("location"));
    // Locked and torpid minions filtered out of `actor_candidates` report
    // `RequiresUnlocked` and `RequiresReady` respectively.
    let d_locked = e_sweep
        .explain_unplayable_for_actor(&sweep_req, govern, locked_v)
        .expect("locked vampire actor mismatch");
    assert_eq!(d_locked.reason, UnplayableKind::MissingRequirement);
    assert_eq!(d_locked.condition, Some(UnplayableCond::RequiresUnlocked));
    let d_torpid = e_sweep
        .explain_unplayable_for_actor(&sweep_req, govern, torpid_v)
        .expect("torpid vampire actor mismatch");
    assert_eq!(d_torpid.reason, UnplayableKind::MissingRequirement);
    assert_eq!(d_torpid.condition, Some(UnplayableCond::RequiresReady));

    // 7. `ability_windows_for` covers `UnlockPhaseOwn` (`Vessel` after being
    // used once this phase -> `AlreadyUsedPhase`) and `MasterPhase`
    // `SpendMasterPhaseAction` (`Powerbase: Berlin`) at `mpa_left == 0`.
    let mut e_win = Engine::bare(2);
    let ready_host = e_win.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
    let other_host = e_win.add_minion(SeatId(0), plain("Brujah", 1), 5, false);
    let _opp7 = e_win.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    let vessel_id2 = zvtes::state::CardId(e_win.state.cards.len() as u32);
    e_win
        .state
        .cards
        .push(CardInPlay::new(vessel_card, SeatId(0), Some(ready_host), 0));
    // Keep UnlockAbilities open via a second Vessel on `other_host`.
    e_win
        .state
        .cards
        .push(CardInPlay::new(vessel_card, SeatId(0), Some(other_host), 0));
    let _unlock_open = until(&mut e_win, SeatId(0), WindowLabel::UnlockAbilities);
    pick(
        &mut e_win,
        Choice::UseAbility {
            source: zvtes::cards::AbilitySource::Card(vessel_id2),
            ability: 0,
            actor: None,
            target: zvtes::cards::Target::None,
        },
    );
    let unlock_after = until(&mut e_win, SeatId(0), WindowLabel::UnlockAbilities);
    let d_vessel_unlock = e_win
        .explain_in_play_card(&unlock_after, vessel_id2)
        .expect("used Vessel in UnlockAbilities");
    assert_eq!(d_vessel_unlock.reason, UnplayableKind::AlreadyPlayedTurn);
    assert_eq!(
        d_vessel_unlock.condition,
        Some(UnplayableCond::AlreadyUsedPhase)
    );

    let pb_berlin = find_library("Powerbase: Berlin");
    let pb_id = zvtes::state::CardId(e_win.state.cards.len() as u32);
    e_win
        .state
        .cards
        .push(CardInPlay::new(pb_berlin, SeatId(0), None, 0));
    // Keep MasterPhase open at mpa_left == 0 via an AnyImpulse ability.
    e_win
        .state
        .cards
        .push(CardInPlay::new(dreams_card, SeatId(0), None, 0));
    hand(&mut e_win, 0, &["Blood Doll"]);
    let master_req = until(&mut e_win, SeatId(0), WindowLabel::MasterPhase);
    assert_eq!(e_win.state.mpa_left(SeatId(0)), 1);
    let _ = master_req;
    pick(
        &mut e_win,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: None,
            target: zvtes::cards::Target::Minion(ready_host),
        },
    );
    let post_mpa_req = until(&mut e_win, SeatId(0), WindowLabel::MasterPhase);
    assert_eq!(e_win.state.mpa_left(SeatId(0)), 0);
    let d_pb = e_win
        .explain_in_play_card(&post_mpa_req, pb_id)
        .expect("Powerbase: Berlin at mpa_left == 0");
    assert_eq!(d_pb.reason, UnplayableKind::NoMasterPhaseAction);

    let _ = (prince, young, req_duel);
}
