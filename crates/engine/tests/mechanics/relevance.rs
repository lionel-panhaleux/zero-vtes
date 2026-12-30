use crate::common::*;
use zvtes::actions::ActionState;
use zvtes::cards::{AbilitySource, Effect, Lasting, Layer, Modifier, Scope, Target};
use zvtes::combat::Step as CombatStep;
use zvtes::copies::CopyId;
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::game::{Engine, Step};
use zvtes::ids::SeatId;
use zvtes::relevance::{AutoResolveReason, NoiseReason, OptionRelevance, SmartDecision};
use zvtes::state::{find_card, find_library, CardId, CardInPlay, Expiry};

/// Pure bleed-reduction hand plays (`Telepathic Counter`, `Protected District`)
/// stay `Relevant` during `ActionState::Open` and `ActionState::Attempt(_)` so
/// players can cycle or reduce before declining to block, while non-cycling
/// in-play abilities (`Dummy Corporation`) defer as `EarlyBleedReduction` until
/// `ActionBlocksDeclined` and become `Noise(NoOp)` at 0 bleed.
#[test]
fn pure_bleed_reduction_hand_plays_stay_relevant_while_abilities_defer() {
    let mut e = Engine::bare(3);
    let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let primogen = zvtes::crypt::CRYPT
        .iter()
        .position(|c| c.title == zvtes::crypt::Title::Primogen)
        .expect("a Primogen") as u16;
    let victim = e.add_minion(SeatId(1), primogen, 4, false);
    e.state.minions[victim.index()]
        .gained_levels
        .extend(["aus", "pre"]);
    // Second ready minion (Kaiser: discard-cycling bleed reduction) so seat 1
    // can attempt a block while victim reacts, and test Terms::Discard cycling.
    let blocker = e.add_minion(SeatId(1), find_card("Kaiser"), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    // Give actor +1 stealth so blocker's attempt stays in ActionState::Attempt.
    e.state.minions[actor.index()]
        .timed
        .push((Lasting::Stealth(1), Expiry::EndOfTurn, SeatId(0)));
    e.state.seats[1]
        .hand
        .push(find_library("Telepathic Counter"));
    e.state.seats[1]
        .hand
        .push(find_library("Protected District"));
    e.state.seats[1].hand.push(find_library("Rewind Time"));
    let dummy = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::entering(
        find_library("Dummy Corporation"),
        CopyId::NONE,
        SeatId(1),
        None,
        0,
    ));

    let bleed = Choice::TakeAction {
        minion: actor,
        action: ActionKind::Bleed,
        target: None,
    };
    let tc = Choice::Play {
        card: 0,
        mode: 0,
        actor: Some(victim),
        target: Target::None,
    };
    let pd = Choice::Play {
        card: 1,
        mode: 0,
        actor: Some(victim),
        target: Target::None,
    };
    let use_dummy = Choice::UseAbility {
        source: AbilitySource::Card(dummy),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    let use_kaiser = Choice::UseAbility {
        source: AbilitySource::Vampire(blocker),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    let attempt = Choice::DeclareBlock { minion: blocker };

    let (mut saw_open, mut saw_attempt, mut saw_declined_pos, mut saw_declined_zero) =
        (false, false, false, false);
    for _ in 0..80 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlock {
            if let Some(a) = e.action() {
                if a.state == ActionState::Open && !saw_open {
                    let ti = req
                        .options
                        .iter()
                        .position(|o| *o == tc)
                        .expect("TC offered");
                    let pi = req
                        .options
                        .iter()
                        .position(|o| *o == pd)
                        .expect("Protected District offered");
                    let di = req
                        .options
                        .iter()
                        .position(|o| *o == use_dummy)
                        .expect("Dummy offered");
                    let ki = req
                        .options
                        .iter()
                        .position(|o| *o == use_kaiser)
                        .expect("Kaiser offered");
                    assert_eq!(e.classify_option(&req, ti), OptionRelevance::Relevant);
                    assert_eq!(e.classify_option(&req, pi), OptionRelevance::Relevant);
                    assert_eq!(e.classify_option(&req, ki), OptionRelevance::Relevant);
                    assert_eq!(
                        e.classify_option(&req, di),
                        OptionRelevance::Noise(NoiseReason::EarlyBleedReduction)
                    );
                    saw_open = true;
                    let bi = req
                        .options
                        .iter()
                        .position(|o| *o == attempt)
                        .expect("block attempt offered");
                    e.choose(bi);
                    continue;
                }
                if matches!(a.state, ActionState::Attempt(_)) && !saw_attempt {
                    let ti = req
                        .options
                        .iter()
                        .position(|o| *o == tc)
                        .expect("TC offered during attempt");
                    let pi = req
                        .options
                        .iter()
                        .position(|o| *o == pd)
                        .expect("Protected District offered during attempt");
                    let di = req
                        .options
                        .iter()
                        .position(|o| *o == use_dummy)
                        .expect("Dummy offered during attempt");
                    let ki = req
                        .options
                        .iter()
                        .position(|o| *o == use_kaiser)
                        .expect("Kaiser offered during attempt");
                    assert_eq!(e.classify_option(&req, ti), OptionRelevance::Relevant);
                    assert_eq!(e.classify_option(&req, pi), OptionRelevance::Relevant);
                    assert_eq!(e.classify_option(&req, ki), OptionRelevance::Relevant);
                    assert_eq!(
                        e.classify_option(&req, di),
                        OptionRelevance::Noise(NoiseReason::EarlyBleedReduction)
                    );
                    saw_attempt = true;
                }
            }
        }
        if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlocksDeclined {
            let di = req
                .options
                .iter()
                .position(|o| *o == use_dummy)
                .expect("Dummy offered");
            if !saw_declined_pos {
                let ti = req
                    .options
                    .iter()
                    .position(|o| *o == tc)
                    .expect("TC offered");
                assert_eq!(e.classify_option(&req, ti), OptionRelevance::Relevant);
                assert_eq!(e.classify_option(&req, di), OptionRelevance::Relevant);
                saw_declined_pos = true;
                // Play Telepathic Counter (-1 bleed) to drop bleed to 0; Rewind
                // Time remains in hand to test 0-bleed cycling vs ability no-op.
                e.choose(ti);
                continue;
            } else {
                let ri = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(*o, Choice::Play { card, mode: 0, .. }
                            if e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Rewind Time"))
                    })
                    .expect("Rewind Time offered");
                let ki = req
                    .options
                    .iter()
                    .position(|o| *o == use_kaiser)
                    .expect("Kaiser offered at 0 bleed");
                assert_eq!(e.action().unwrap().bleed_amount(&e.state), 0);
                assert_eq!(
                    e.classify_option(&req, ri),
                    OptionRelevance::Relevant,
                    "hand card stays relevant at 0 bleed for cycling"
                );
                assert_eq!(
                    e.classify_option(&req, ki),
                    OptionRelevance::Relevant,
                    "discard-cycling ability stays relevant at 0 bleed"
                );
                assert_eq!(
                    e.classify_option(&req, di),
                    OptionRelevance::Noise(NoiseReason::NoOp),
                    "in-play burn ability is NoOp at 0 bleed"
                );
                saw_declined_zero = true;
                break;
            }
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == bleed)
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_open && saw_attempt && saw_declined_pos && saw_declined_zero);
}

/// Side-effect block denials (`Siren's Lure`) stay `Relevant` even on a short
/// block attempt, while pure denials (`Elder Impersonation`) are hidden until
/// intercept meets stealth.
#[test]
fn side_effect_denial_stays_relevant_on_short_attempt() {
    let mut e = Engine::bare(3);
    let actor = e.add_minion(SeatId(0), plain("Toreador", 0), 5, false);
    e.state.minions[actor.index()]
        .gained_levels
        .extend(["obf", "obf"]);
    let helper = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.state.minions[helper.index()]
        .gained_levels
        .extend(["mel", "cel"]);
    let blocker = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.seats[0].hand.push(find_library("Siren's Lure"));
    e.state.seats[0]
        .hand
        .push(find_library("Elder Impersonation"));
    e.state.seats[1].hand.push(find_library("Enhanced Senses"));
    e.state.minions[blocker.index()].gained_levels.push("aus");

    // Hunt gives +1 stealth so blocker's 0-intercept attempt is initially short.
    let hunt = Choice::TakeAction {
        minion: actor,
        action: ActionKind::Hunt,
        target: None,
    };
    let block = Choice::DeclareBlock { minion: blocker };
    let (mut saw_short, mut saw_matched) = (false, false);
    for _ in 0..80 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(0) && req.window == WindowLabel::ActionBlock {
            if let Some(a) = e.action() {
                if let ActionState::Attempt(x) = a.state {
                    let siren = req.options.iter().position(|o| {
                        matches!(*o, Choice::Play { card, .. }
                            if e.virtual_hand(SeatId(0))[card as usize].0 == find_library("Siren's Lure"))
                    });
                    let elder = req.options.iter().position(|o| {
                        matches!(*o, Choice::Play { card, .. }
                            if e.virtual_hand(SeatId(0))[card as usize].0 == find_library("Elder Impersonation"))
                    });
                    let (si, ei) = (siren.expect("Siren's Lure"), elder.expect("Elder Imp"));
                    if a.intercept_of(&e.state, x) < a.stealth(&e.state) {
                        assert_eq!(e.classify_option(&req, si), OptionRelevance::Relevant);
                        assert_eq!(
                            e.classify_option(&req, ei),
                            OptionRelevance::Noise(NoiseReason::UnmatchedAttempt)
                        );
                        saw_short = true;
                    } else {
                        assert_eq!(e.classify_option(&req, si), OptionRelevance::Relevant);
                        assert_eq!(e.classify_option(&req, ei), OptionRelevance::Relevant);
                        saw_matched = true;
                        break;
                    }
                }
            }
        }
        let enhance = req.options.iter().position(|o| {
            matches!(*o, Choice::Play { card, .. }
                if req.seat == SeatId(1)
                    && e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Enhanced Senses"))
        });
        let pick = req
            .options
            .iter()
            .position(|o| *o == hunt)
            .or_else(|| req.options.iter().position(|o| *o == block))
            .or(enhance)
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_short && saw_matched);
}

/// Anti-aggravated combat-untimed hand cards (`Skin of Night`) defer to
/// `BeforeResolution` (shown once there for cycling), while in-play abilities
/// (`Karsh`) stay hidden at `BeforeResolution` unless aggravated damage is
/// incoming.
#[test]
fn anti_aggravated_hand_card_prompts_at_before_resolution_while_ability_needs_aggravated() {
    let mut e = Engine::bare(3);
    let attacker = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.state.minions[attacker.index()].gained_levels.push("pro");
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let karsh_card = (0..zvtes::crypt::CRYPT.len() as u16)
        .find(|&i| {
            zvtes::crypt::CRYPT[i as usize].name == "Karsh" && !zvtes::crypt::CRYPT[i as usize].adv
        })
        .expect("base Karsh");
    let karsh = e.add_minion(SeatId(1), karsh_card, 10, false);
    e.state.minions[karsh.index()].gained_levels.push("obt");
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.seats[0]
        .hand
        .push(find_library("Claws of the Dead"));
    e.state.seats[1].hand.push(find_library("Skin of Night"));

    let bleed = Choice::TakeAction {
        minion: attacker,
        action: ActionKind::Bleed,
        target: None,
    };
    let block = Choice::DeclareBlock { minion: karsh };

    let (mut saw_early, mut saw_normal_br, mut saw_agg_br, mut played_claws) =
        (false, false, false, false);
    for _ in 0..120 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if let Some(c) = e.combat() {
            if req.seat == SeatId(1) {
                let skin = req.options.iter().position(|o| {
                    matches!(*o, Choice::Play { card, mode: 0, .. }
                        if e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Skin of Night"))
                });
                let karsh_ab = req.options.iter().position(|o| {
                    matches!(*o, Choice::UseAbility {
                        source: AbilitySource::Vampire(v),
                        ability,
                        ..
                    } if v == karsh && AbilitySource::Vampire(v).mode(&e.state, ability).effects.iter().any(|f| matches!(f, Effect::AggravatedAsNormal { .. })))
                });
                if c.step == CombatStep::BeforeRange {
                    let (si, ki) = (skin.expect("Skin of Night"), karsh_ab.expect("Karsh ab"));
                    assert_eq!(
                        e.classify_option(&req, si),
                        OptionRelevance::Noise(NoiseReason::EarlyCombatEffect)
                    );
                    assert_eq!(
                        e.classify_option(&req, ki),
                        OptionRelevance::Noise(NoiseReason::EarlyCombatEffect)
                    );
                    saw_early = true;
                } else if c.step == CombatStep::BeforeResolution {
                    let (si, ki) = (skin.expect("Skin of Night"), karsh_ab.expect("Karsh ab"));
                    if !played_claws {
                        assert_eq!(
                            e.classify_option(&req, si),
                            OptionRelevance::Relevant,
                            "hand card prompts once at BeforeResolution for cycling"
                        );
                        assert_eq!(
                            e.classify_option(&req, ki),
                            OptionRelevance::Noise(NoiseReason::EarlyCombatEffect),
                            "Karsh ability hidden when no aggravated damage incoming"
                        );
                        saw_normal_br = true;
                    } else {
                        assert_eq!(e.classify_option(&req, si), OptionRelevance::Relevant);
                        assert_eq!(
                            e.classify_option(&req, ki),
                            OptionRelevance::Relevant,
                            "Karsh ability relevant once Claws makes strike aggravated"
                        );
                        saw_agg_br = true;
                        break;
                    }
                }
            }
            if req.seat == SeatId(0)
                && c.step == CombatStep::BeforeResolution
                && saw_normal_br
                && !played_claws
            {
                if let Some(ci) = req.options.iter().position(|o| {
                    matches!(*o, Choice::Play { card, .. }
                        if e.virtual_hand(SeatId(0))[card as usize].0 == find_library("Claws of the Dead"))
                }) {
                    played_claws = true;
                    e.choose(ci);
                    continue;
                }
            }
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == bleed)
            .or_else(|| req.options.iter().position(|o| *o == block))
            .or_else(|| req.options.iter().position(|o| *o == Choice::HandStrike))
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_early && saw_normal_br && saw_agg_br);
}

/// `ReactionUnlockAttempt` (`Second Tradition: Domain`) stays `Relevant` at the
/// seat's `block_moment` even when action stealth is unreachable, so the player
/// can still unlock or cycle it.
#[test]
fn reaction_unlock_attempt_stays_relevant_even_when_unreachable() {
    let mut e = Engine::bare(3);
    let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    // Seat 1 is prey; Seat 2 is predator (locked base Prince with 2nd Trad).
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let prince_card = (0..zvtes::crypt::CRYPT.len() as u16)
        .find(|&i| {
            zvtes::crypt::CRYPT[i as usize].name == "Marcus Vitel"
                && !zvtes::crypt::CRYPT[i as usize].adv
        })
        .expect("base Marcus Vitel");
    let prince = e.add_minion(SeatId(2), prince_card, 10, false);
    e.state.minions[prince.index()].locked = true;
    e.state.seats[2]
        .hand
        .push(find_library("Second Tradition: Domain"));
    // Raise actor's stealth by +4 so 2nd Trad (+2 intercept) is unreachable.
    e.state.minions[actor.index()]
        .timed
        .push((Lasting::Stealth(4), Expiry::EndOfTurn, SeatId(0)));

    let hunt = Choice::TakeAction {
        minion: actor,
        action: ActionKind::Hunt,
        target: None,
    };
    let mut saw_at_moment = false;
    for _ in 0..80 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(2) && req.window == WindowLabel::ActionBlock {
            if let Some(idx) = req.options.iter().position(|o| {
                matches!(*o, Choice::Play { card, actor: Some(a), .. }
                    if a == prince && e.virtual_hand(SeatId(2))[card as usize].0 == find_library("Second Tradition: Domain"))
            }) {
                assert!(e.block_moment(SeatId(2)));
                assert!(!e.block_can_reach(SeatId(2), prince));
                assert_eq!(
                    e.classify_option(&req, idx),
                    OptionRelevance::Relevant,
                    "unreachable ReactionUnlockAttempt stays Relevant at block_moment"
                );
                saw_at_moment = true;
                break;
            }
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == hunt)
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_at_moment);
}

/// Ability wakes (`Gracetius`) follow wake-moment rules just like card wakes.
#[test]
fn ability_wake_follows_wake_moment_rules() {
    let mut e = Engine::bare(3);
    let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let gracetius = e.add_minion(SeatId(2), find_card("Gracetius"), 6, false);
    e.state.minions[gracetius.index()].locked = true;
    e.state.seats[2].has_edge = true;

    // Seat 0 bleeds seat 1 (cross-table for seat 2): Gracetius's wake is out of moment.
    let bleed = Choice::TakeAction {
        minion: actor,
        action: ActionKind::Bleed,
        target: None,
    };
    let mut saw_cross = false;
    for _ in 0..60 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(2) && req.window == WindowLabel::ActionBlock {
            let gi = req
                .options
                .iter()
                .position(|o| {
                    matches!(*o, Choice::UseAbility {
                        source: AbilitySource::Vampire(v),
                        ..
                    } if v == gracetius)
                })
                .expect("Gracetius wake offered");
            assert_eq!(
                e.classify_option(&req, gi),
                OptionRelevance::Noise(NoiseReason::OutOfMomentWake)
            );
            saw_cross = true;
            break;
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == bleed)
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_cross);
}

/// 0-torpor `Dragonbound` (`Modifier::TorporPoolBurn`) is classified as
/// `AutoResolve(ZeroEffectTrigger)` and auto-taken by `Engine::smart_filter`.
#[test]
fn dragonbound_zero_torpor_auto_resolves_via_engine_classifier() {
    for in_torpor in [false, true] {
        let mut e = Engine::bare(3);
        let v0 = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.state.minions[v0.index()].in_torpor = in_torpor;
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        e.state.seats[0].hand.push(find_library("Blood Doll"));
        let db = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Dragonbound"),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        ));
        e.state.layers.push(Layer {
            scope: Scope::InPlay,
            modifier: Modifier::TorporPoolBurn,
            source: db,
        });
        let mut saw_discard = false;
        for _ in 0..40 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(0) && req.window == WindowLabel::DiscardPhase {
                let idx = req
                    .options
                    .iter()
                    .position(|o| *o == Choice::ResolveRider { card: db.0 })
                    .expect("Dragonbound offered");
                if in_torpor {
                    assert_eq!(e.classify_option(&req, idx), OptionRelevance::Relevant);
                    assert!(matches!(e.smart_filter(&req), SmartDecision::Ask(_)));
                } else {
                    assert_eq!(
                        e.classify_option(&req, idx),
                        OptionRelevance::AutoResolve(AutoResolveReason::ZeroEffectTrigger)
                    );
                    assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(idx));
                }
                saw_discard = true;
                break;
            }
            let pass = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(saw_discard, "in_torpor={in_torpor}");
    }
}

/// `Skin of Night [FOR]` lists both `CombatUntimed` and
/// `CombatDamagePrevention`; during `CombatPrevention` it must stay `Relevant`
/// rather than being silenced as `EarlyCombatEffect`.
#[test]
fn skin_of_night_superior_stays_relevant_in_combat_prevention() {
    let mut e = Engine::bare(3);
    let attacker = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let defender = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.state.minions[defender.index()]
        .gained_levels
        .extend(["for", "for"]);
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.seats[1].hand.push(find_library("Skin of Night"));

    let bleed = Choice::TakeAction {
        minion: attacker,
        action: ActionKind::Bleed,
        target: None,
    };
    let block = Choice::DeclareBlock { minion: defender };
    let mut saw_prevention = false;
    for _ in 0..80 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(1) && req.window == WindowLabel::CombatPrevention {
            let idx = req
                .options
                .iter()
                .position(|o| {
                    matches!(*o, Choice::Play { card, mode: 1, .. }
                        if e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Skin of Night"))
                })
                .expect("Skin of Night [FOR] offered in CombatPrevention");
            assert_eq!(e.classify_option(&req, idx), OptionRelevance::Relevant);
            assert!(
                matches!(e.smart_filter(&req), SmartDecision::Ask(ref shown) if shown.contains(&idx)),
                "Skin of Night [FOR] must pause in CombatPrevention"
            );
            saw_prevention = true;
            break;
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == bleed)
            .or_else(|| req.options.iter().position(|o| *o == block))
            .or_else(|| req.options.iter().position(|o| *o == Choice::HandStrike))
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_prevention);
}

/// On a short block attempt, `Blanket of Night [OBT]` (only `LockActor` +
/// `AttemptFails`) is hidden as `UnmatchedAttempt`, while `Crocodile's Tongue`
/// (`AttemptFailsBarSeat`) stays `Relevant` because it bars the blocking seat.
#[test]
fn blanket_of_night_hidden_and_crocodiles_tongue_kept_on_short_attempt() {
    let mut e = Engine::bare(3);
    let actor = e.add_minion(SeatId(0), find_card("Arika"), 11, false);
    e.state.minions[actor.index()].gained_levels.push("aus");
    let helper = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.state.minions[helper.index()]
        .gained_levels
        .extend(["obt", "obt"]);
    // Younger blocker so Crocodile's Tongue is legal.
    let blocker = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.seats[0].hand.push(find_library("Blanket of Night"));
    e.state.seats[0]
        .hand
        .push(find_library("Crocodile's Tongue"));

    let hunt = Choice::TakeAction {
        minion: actor,
        action: ActionKind::Hunt,
        target: None,
    };
    let block = Choice::DeclareBlock { minion: blocker };
    let mut saw_short = false;
    for _ in 0..80 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(0) && req.window == WindowLabel::ActionBlock {
            if let Some(a) = e.action() {
                if let ActionState::Attempt(x) = a.state {
                    assert!(a.intercept_of(&e.state, x) < a.stealth(&e.state));
                    let blanket = req
                        .options
                        .iter()
                        .position(|o| {
                            matches!(*o, Choice::Play { card, mode: 1, .. }
                                if e.virtual_hand(SeatId(0))[card as usize].0 == find_library("Blanket of Night"))
                        })
                        .expect("Blanket of Night [OBT] offered");
                    let croc = req
                        .options
                        .iter()
                        .position(|o| {
                            matches!(*o, Choice::Play { card, .. }
                                if e.virtual_hand(SeatId(0))[card as usize].0 == find_library("Crocodile's Tongue"))
                        })
                        .expect("Crocodile's Tongue offered");
                    assert_eq!(
                        e.classify_option(&req, blanket),
                        OptionRelevance::Noise(NoiseReason::UnmatchedAttempt)
                    );
                    assert_eq!(e.classify_option(&req, croc), OptionRelevance::Relevant);
                    saw_short = true;
                    break;
                }
            }
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == hunt)
            .or_else(|| req.options.iter().position(|o| *o == block))
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_short);
}

/// `Blood of Acid [VIC]` reflects landed strike damage back as aggravated in
/// the same resolution; `Karsh`'s in-play anti-aggravated ability must stay
/// `Relevant` at `BeforeResolution` once `Blood of Acid [VIC]` is active.
#[test]
fn blood_of_acid_makes_karsh_anti_aggravated_relevant() {
    let mut e = Engine::bare(3);
    let attacker = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.state.minions[attacker.index()]
        .gained_levels
        .extend(["vic", "vic"]);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let karsh_card = (0..zvtes::crypt::CRYPT.len() as u16)
        .find(|&i| {
            zvtes::crypt::CRYPT[i as usize].name == "Karsh" && !zvtes::crypt::CRYPT[i as usize].adv
        })
        .expect("base Karsh");
    let karsh = e.add_minion(SeatId(1), karsh_card, 10, false);
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.seats[0].hand.push(find_library("Blood of Acid"));

    let bleed = Choice::TakeAction {
        minion: attacker,
        action: ActionKind::Bleed,
        target: None,
    };
    let block = Choice::DeclareBlock { minion: karsh };
    let mut played_acid = false;
    let mut saw_karsh_relevant = false;
    for _ in 0..100 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if let Some(c) = e.combat() {
            if req.seat == SeatId(0) && c.step == CombatStep::BeforeStrikes && !played_acid {
                if let Some(ai) = req.options.iter().position(|o| {
                    matches!(*o, Choice::Play { card, mode: 1, .. }
                        if e.virtual_hand(SeatId(0))[card as usize].0 == find_library("Blood of Acid"))
                }) {
                    played_acid = true;
                    e.choose(ai);
                    continue;
                }
            }
            if req.seat == SeatId(1) && c.step == CombatStep::BeforeResolution && played_acid {
                let ki = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(*o, Choice::UseAbility {
                            source: AbilitySource::Vampire(v),
                            ability,
                            ..
                        } if v == karsh
                            && AbilitySource::Vampire(v)
                                .mode(&e.state, ability)
                                .effects
                                .iter()
                                .any(|f| matches!(f, Effect::AggravatedAsNormal { .. })))
                    })
                    .expect("Karsh anti-aggravated ability offered");
                assert_eq!(
                    e.classify_option(&req, ki),
                    OptionRelevance::Relevant,
                    "Karsh ability must be Relevant against Blood of Acid [VIC]"
                );
                saw_karsh_relevant = true;
                break;
            }
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == bleed)
            .or_else(|| req.options.iter().position(|o| *o == block))
            .or_else(|| req.options.iter().position(|o| *o == Choice::HandStrike))
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(played_acid && saw_karsh_relevant);
}

/// An ally's `UnlockSelf` (`The Vozhd of Szczecin`) unlocks its minion body:
/// it must be `Relevant` during `ActionBlock` in its controller's
/// `wake_moment`, and `Noise(OutOfMomentAnyTime)` on a cross-table bleed.
#[test]
fn vozhd_of_szczecin_unlock_self_prompts_during_block_moment() {
    for (owner, expect_relevant) in [(SeatId(1), true), (SeatId(2), false)] {
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let t = e.add_minion(owner, plain("Tzimisce", 0), 4, false);
        e.state.cards.push(CardInPlay::entering(
            find_library("Revenant"),
            CopyId::NONE,
            owner,
            Some(t),
            0,
        ));
        let vozhd = e.add_ally(owner, find_library("Vozhd of Szczecin, The"));
        request(&mut e); // entry burn elides onto Revenant
        let id = e.state.minions[vozhd.index()].ally_id().unwrap();
        e.state.minions[vozhd.index()].locked = true;
        e.state.minions[t.index()].locked = true;
        let other = if owner == SeatId(1) {
            SeatId(2)
        } else {
            SeatId(1)
        };
        e.add_minion(other, plain("Brujah", 0), 4, false);

        let bleed = Choice::TakeAction {
            minion: a,
            action: ActionKind::Bleed,
            target: None,
        };
        let unlock = Choice::UseAbility {
            source: AbilitySource::Card(id),
            ability: 2,
            actor: None,
            target: Target::Minion(t),
        };
        let mut saw = false;
        for _ in 0..60 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == owner && req.window == WindowLabel::ActionBlock {
                let idx = req
                    .options
                    .iter()
                    .position(|o| *o == unlock)
                    .expect("Vozhd unlock offered");
                if expect_relevant {
                    assert_eq!(e.classify_option(&req, idx), OptionRelevance::Relevant);
                } else {
                    assert_eq!(
                        e.classify_option(&req, idx),
                        OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
                    );
                }
                saw = true;
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == bleed)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw, "owner={owner:?}");
    }
}

/// When pre-range aggravated damage is staged (`Dawn Operation` + `Outside the
/// Hourglass [TEM]`, `ANK 20220114`), anti-aggravated options (`Skin of Night`,
/// `Karsh`) must stay `Relevant` during `CombatBeforeRange` before that damage
/// lands.
#[test]
fn pre_range_aggravated_keeps_anti_aggravated_relevant_in_before_range() {
    let mut e = Engine::bare(3);
    let attacker = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.state.minions[attacker.index()]
        .gained_levels
        .extend(["for", "tem", "tem"]);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let karsh_card = (0..zvtes::crypt::CRYPT.len() as u16)
        .find(|&i| {
            zvtes::crypt::CRYPT[i as usize].name == "Karsh" && !zvtes::crypt::CRYPT[i as usize].adv
        })
        .expect("base Karsh");
    let karsh = e.add_minion(SeatId(1), karsh_card, 10, false);
    e.state.minions[karsh.index()].gained_levels.push("obt");
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.seats[0].hand.push(find_library("Dawn Operation"));
    e.state.seats[0]
        .hand
        .push(find_library("Outside the Hourglass"));
    e.state.seats[1].hand.push(find_library("Skin of Night"));

    let bleed = Choice::TakeAction {
        minion: attacker,
        action: ActionKind::Bleed,
        target: None,
    };
    let block = Choice::DeclareBlock { minion: karsh };
    let (mut played_dawn, mut played_hourglass, mut saw_after_hourglass) = (false, false, false);
    for _ in 0..100 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(0) && !played_dawn {
            if let Some(di) = req.options.iter().position(|o| {
                matches!(*o, Choice::Play { card, .. }
                    if e.virtual_hand(SeatId(0))[card as usize].0 == find_library("Dawn Operation"))
            }) {
                played_dawn = true;
                e.choose(di);
                continue;
            }
        }
        if let Some(c) = e.combat() {
            if req.seat == SeatId(0) && c.step == CombatStep::BeforeRange && !played_hourglass {
                if let Some(ci) = req.options.iter().position(|o| {
                    matches!(*o, Choice::Play { card, mode: 3, .. }
                        if e.virtual_hand(SeatId(0))[card as usize].0 == find_library("Outside the Hourglass"))
                }) {
                    played_hourglass = true;
                    e.choose(ci);
                    continue;
                }
            }
            if req.seat == SeatId(1) && c.step == CombatStep::BeforeRange && played_hourglass {
                let skin = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(*o, Choice::Play { card, mode: 0, .. }
                            if e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Skin of Night"))
                    })
                    .expect("Skin of Night [obt] offered");
                let karsh_ab = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(*o, Choice::UseAbility {
                            source: AbilitySource::Vampire(v),
                            ability,
                            ..
                        } if v == karsh
                            && AbilitySource::Vampire(v)
                                .mode(&e.state, ability)
                                .effects
                                .iter()
                                .any(|f| matches!(f, Effect::AggravatedAsNormal { .. })))
                    })
                    .expect("Karsh ability offered");
                assert_eq!(e.classify_option(&req, skin), OptionRelevance::Relevant);
                assert_eq!(e.classify_option(&req, karsh_ab), OptionRelevance::Relevant);
                saw_after_hourglass = true;
                break;
            }
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == bleed)
            .or_else(|| req.options.iter().position(|o| *o == block))
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(played_dawn && played_hourglass && saw_after_hourglass);
}

/// `Dawn Operation` + `Weather Control` alone (with no `pre_range` damage
/// staged) still deals pre-range aggravated weather damage to vampires, so
/// anti-aggravated options (`Skin of Night`, `Karsh`) stay `Relevant` in
/// `CombatBeforeRange`.
#[test]
fn pre_range_weather_under_dawn_operation_keeps_anti_aggravated_relevant() {
    let mut e = Engine::bare(3);
    let attacker = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.state.minions[attacker.index()]
        .gained_levels
        .extend(["for", "tha"]);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let karsh_card = (0..zvtes::crypt::CRYPT.len() as u16)
        .find(|&i| {
            zvtes::crypt::CRYPT[i as usize].name == "Karsh" && !zvtes::crypt::CRYPT[i as usize].adv
        })
        .expect("base Karsh");
    let karsh = e.add_minion(SeatId(1), karsh_card, 10, false);
    e.state.minions[karsh.index()].gained_levels.push("obt");
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.seats[0].hand.push(find_library("Dawn Operation"));
    e.state.seats[0].hand.push(find_library("Weather Control"));
    e.state.seats[1].hand.push(find_library("Skin of Night"));

    let bleed = Choice::TakeAction {
        minion: attacker,
        action: ActionKind::Bleed,
        target: None,
    };
    let block = Choice::DeclareBlock { minion: karsh };
    let (mut played_dawn, mut played_weather, mut saw_after_weather) = (false, false, false);
    for _ in 0..100 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(0) && !played_dawn {
            if let Some(di) = req.options.iter().position(|o| {
                matches!(*o, Choice::Play { card, .. }
                    if e.virtual_hand(SeatId(0))[card as usize].0 == find_library("Dawn Operation"))
            }) {
                played_dawn = true;
                e.choose(di);
                continue;
            }
        }
        if let Some(c) = e.combat() {
            if req.seat == SeatId(0) && c.step == CombatStep::BeforeRange && !played_weather {
                if let Some(wi) = req.options.iter().position(|o| {
                    matches!(*o, Choice::Play { card, mode: 0, .. }
                        if e.virtual_hand(SeatId(0))[card as usize].0 == find_library("Weather Control"))
                }) {
                    played_weather = true;
                    e.choose(wi);
                    continue;
                }
            }
            if req.seat == SeatId(1) && c.step == CombatStep::BeforeRange && played_weather {
                let skin = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(*o, Choice::Play { card, mode: 0, .. }
                            if e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Skin of Night"))
                    })
                    .expect("Skin of Night [obt] offered");
                let karsh_ab = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(*o, Choice::UseAbility {
                            source: AbilitySource::Vampire(v),
                            ability,
                            ..
                        } if v == karsh
                            && AbilitySource::Vampire(v)
                                .mode(&e.state, ability)
                                .effects
                                .iter()
                                .any(|f| matches!(f, Effect::AggravatedAsNormal { .. })))
                    })
                    .expect("Karsh ability offered");
                assert_eq!(e.classify_option(&req, skin), OptionRelevance::Relevant);
                assert_eq!(e.classify_option(&req, karsh_ab), OptionRelevance::Relevant);
                saw_after_weather = true;
                break;
            }
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == bleed)
            .or_else(|| req.options.iter().position(|o| *o == block))
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(played_dawn && played_weather && saw_after_weather);
}

/// All-turn minion-unlocking `AnyImpulse` abilities (`Shalmath`) must be
/// `Relevant` during `ActionBlock` in their controller's `wake_moment`,
/// `Noise(OutOfMomentAnyTime)` on a cross-table bleed, and in
/// `ActionBlocksDeclined` `Relevant` only when unlocking enables a newly
/// relevant reaction (`Deflection`).
#[test]
fn shalmath_all_turn_unlock_prompts_in_wake_moment() {
    for (owner, expect_relevant) in [(SeatId(1), true), (SeatId(2), false)] {
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let shalmath = e.add_minion(owner, find_card("Shalmath"), 10, false);
        e.state.minions[shalmath.index()].locked = true;
        let other = if owner == SeatId(1) {
            SeatId(2)
        } else {
            SeatId(1)
        };
        e.add_minion(other, plain("Brujah", 0), 4, false);

        let bleed = Choice::TakeAction {
            minion: a,
            action: ActionKind::Bleed,
            target: None,
        };
        let unlock = Choice::UseAbility {
            source: AbilitySource::Vampire(shalmath),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        let mut saw = false;
        for _ in 0..60 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == owner && req.window == WindowLabel::ActionBlock {
                let idx = req
                    .options
                    .iter()
                    .position(|o| *o == unlock)
                    .expect("Shalmath unlock offered");
                if expect_relevant {
                    assert_eq!(e.classify_option(&req, idx), OptionRelevance::Relevant);
                } else {
                    assert_eq!(
                        e.classify_option(&req, idx),
                        OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
                    );
                }
                saw = true;
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == bleed)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw, "owner={owner:?}");
    }

    // In ActionBlocksDeclined on a directed bleed, Shalmath's unlock is
    // OutOfMomentAnyTime without a reaction and Relevant once holding
    // Deflection [dom].
    for with_deflection in [false, true] {
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.state.minions[a.index()]
            .timed
            .push((Lasting::Stealth(2), Expiry::EndOfTurn, SeatId(0)));
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let shalmath = e.add_minion(SeatId(1), find_card("Shalmath"), 10, false);
        e.state.minions[shalmath.index()].locked = true;
        e.state.minions[shalmath.index()].gained_levels.push("dom");
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        if with_deflection {
            e.state.seats[1].hand.push(find_library("Deflection"));
        }

        let bleed = Choice::TakeAction {
            minion: a,
            action: ActionKind::Bleed,
            target: None,
        };
        let unlock = Choice::UseAbility {
            source: AbilitySource::Vampire(shalmath),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        let mut saw_declined = false;
        for _ in 0..60 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlocksDeclined {
                let idx = req
                    .options
                    .iter()
                    .position(|o| *o == unlock)
                    .expect("Shalmath unlock offered");
                if with_deflection {
                    assert_eq!(e.classify_option(&req, idx), OptionRelevance::Relevant);
                } else {
                    assert_eq!(
                        e.classify_option(&req, idx),
                        OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
                    );
                }
                saw_declined = true;
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == bleed)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw_declined, "with_deflection={with_deflection}");
    }
}

/// In `CardAsPlayed`, holding `Direct Intervention` already in `req.options`
/// must not make a locked vampire's `On the Qui Vive` look like it enables a
/// new cancel (`NoiseReason::OutOfMomentWake`).
#[test]
fn wake_in_as_played_hidden_when_direct_intervention_already_available() {
    let mut e = Engine::bare(3);
    let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.state.minions[actor.index()].gained_levels.push("dom");
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let locked_v = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.state.minions[locked_v.index()].locked = true;
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.seats[0]
        .hand
        .push(find_library("Govern the Unaligned"));
    e.state.seats[1].hand.push(find_library("On the Qui Vive"));
    e.state.seats[1]
        .hand
        .push(find_library("Direct Intervention"));

    let mut saw_as_played = false;
    for _ in 0..40 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(1) && req.window == WindowLabel::CardAsPlayed {
            let wake = req
                .options
                .iter()
                .position(|o| {
                    matches!(*o, Choice::Play { card, actor: Some(a), .. }
                        if a == locked_v && e.virtual_hand(SeatId(1))[card as usize].0 == find_library("On the Qui Vive"))
                })
                .expect("On the Qui Vive offered");
            let di = req
                .options
                .iter()
                .position(|o| {
                    matches!(*o, Choice::Play { card, .. }
                        if e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Direct Intervention"))
                })
                .expect("Direct Intervention offered");
            assert_eq!(e.classify_option(&req, di), OptionRelevance::Relevant);
            assert_eq!(
                e.classify_option(&req, wake),
                OptionRelevance::Noise(NoiseReason::OutOfMomentWake),
                "wake that unlocks no new cancel stays OutOfMomentWake"
            );
            saw_as_played = true;
            break;
        }
        let govern = req.options.iter().position(|o| {
            matches!(*o, Choice::Play { card, actor: Some(a), .. }
                if a == actor && e.virtual_hand(SeatId(0))[card as usize].0 == find_library("Govern the Unaligned"))
        });
        let pick = govern
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_as_played);
}

/// `The Louvre, Paris` (`AnyImpulse` `LockTarget`) is `Relevant` at
/// `PhaseImpulse` closing another Methuselah's `MasterPhase` when targeting a
/// ready unlocked minion of the active seat (so the controller can lock a
/// predator's minion before it acts), auto-passes when the active seat has no
/// ready unlocked legal target, and stays `Relevant` in `ActionBlock` when
/// locking an unwoken blocker fails a matching block attempt (`LSJ 20010702`).
#[test]
fn the_louvre_prompts_before_others_minion_phase_and_on_matching_block_attempt() {
    // Part 1: MasterPhase PhaseImpulse on predator's turn — relevant with
    // Prince of Paris targeting predator's ready unlocked minion; noise when
    // targeting another seat's minion, a locked minion, or when predator has
    // no legal target (no Prince of Paris and predator has no Toreador).
    for (with_prince, pred_locked, expect_ask) in [
        (true, false, true),
        (true, true, false),
        (false, false, false),
    ] {
        let mut e = Engine::bare(3);
        let pred_v = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let own_v = if with_prince {
            e.add_minion(SeatId(1), find_card("François Villon"), 4, false)
        } else {
            e.add_minion(SeatId(1), find_card("Diana Iadanza"), 4, false)
        };
        let prey_v = e.add_minion(SeatId(2), find_card("Aline Gädeke"), 4, false);
        for seat in &mut e.state.seats {
            seat.library.put(find_library("Minion Tap"), CopyId::NONE);
        }
        let louvre = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Louvre, Paris, The"),
            CopyId::NONE,
            SeatId(1),
            None,
            0,
        ));
        // Advance to Seat 0's next turn (Seat 1's predator).
        e.state.active = SeatId(2);
        let (mut saw_unlock, mut saw_master_impulse) = (false, false);
        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if pred_locked && e.state.active == SeatId(0) && e.phase() == zvtes::game::Phase::Master
            {
                e.state.minions[pred_v.index()].locked = true;
            }
            if req.seat == SeatId(1) && e.state.active == SeatId(0) {
                if req.window == WindowLabel::UnlockAbilities {
                    assert!(
                        matches!(e.smart_filter(&req), SmartDecision::AutoTake(_)),
                        "Louvre stays auto-passed at predator's UnlockAbilities"
                    );
                    saw_unlock = true;
                }
                if req.window == WindowLabel::PhaseImpulse
                    && e.phase() == zvtes::game::Phase::Master
                {
                    let lock_pred = Choice::UseAbility {
                        source: AbilitySource::Card(louvre),
                        ability: 1,
                        actor: None,
                        target: Target::Minion(pred_v),
                    };
                    let lock_prey = Choice::UseAbility {
                        source: AbilitySource::Card(louvre),
                        ability: 1,
                        actor: None,
                        target: Target::Minion(prey_v),
                    };
                    let _ = own_v;
                    if expect_ask {
                        let pi = req
                            .options
                            .iter()
                            .position(|o| *o == lock_pred)
                            .expect("Louvre on predator's minion offered");
                        let qi = req
                            .options
                            .iter()
                            .position(|o| *o == lock_prey)
                            .expect("Louvre on prey's minion offered");
                        assert_eq!(e.classify_option(&req, pi), OptionRelevance::Relevant);
                        assert_eq!(
                            e.classify_option(&req, qi),
                            OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
                        );
                        assert!(
                            matches!(e.smart_filter(&req), SmartDecision::Ask(ref s) if s.contains(&pi))
                        );
                    } else {
                        assert!(
                            matches!(e.smart_filter(&req), SmartDecision::AutoTake(_)),
                            "with_prince={with_prince}, pred_locked={pred_locked}: should auto-pass"
                        );
                    }
                    saw_master_impulse = true;
                    break;
                }
            }
            let pass = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(
            saw_unlock && saw_master_impulse,
            "with_prince={with_prince}, pred_locked={pred_locked}: unlock={saw_unlock}, master={saw_master_impulse}"
        );
    }

    // Part 2: ActionBlock on a matching block attempt — relevant against an
    // unwoken unlocked blocker, out of moment if the blocker woke.
    for woke in [false, true] {
        let mut e = Engine::bare(3);
        let francois = e.add_minion(SeatId(0), find_card("François Villon"), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let blocker = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
        if woke {
            e.state.minions[blocker.index()].locked = true;
            e.state.seats[1]
                .hand
                .push(find_library("Wake with Evening's Freshness"));
        }
        e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
        let louvre = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Louvre, Paris, The"),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        ));
        let bleed = Choice::TakeAction {
            minion: francois,
            action: ActionKind::Bleed,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: blocker };
        let lock_blocker = Choice::UseAbility {
            source: AbilitySource::Card(louvre),
            ability: 1,
            actor: None,
            target: Target::Minion(blocker),
        };
        let mut saw_attempt = false;
        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(0) && req.window == WindowLabel::ActionBlock {
                if let Some(a) = e.action() {
                    if a.state == ActionState::Attempt(blocker) {
                        let idx = req
                            .options
                            .iter()
                            .position(|o| *o == lock_blocker)
                            .expect("Louvre on blocker offered");
                        if woke {
                            assert_eq!(
                                e.classify_option(&req, idx),
                                OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
                            );
                        } else {
                            assert_eq!(e.classify_option(&req, idx), OptionRelevance::Relevant);
                            assert!(
                                matches!(e.smart_filter(&req), SmartDecision::Ask(ref s) if s.contains(&idx))
                            );
                        }
                        saw_attempt = true;
                        break;
                    }
                }
            }
            let wake_play = req.options.iter().position(|o| {
                matches!(*o, Choice::Play { card, .. }
                    if req.seat == SeatId(1)
                        && e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Wake with Evening's Freshness"))
            });
            let pick = req
                .options
                .iter()
                .position(|o| *o == bleed)
                .or(wake_play)
                .or_else(|| req.options.iter().position(|o| *o == block))
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw_attempt, "woke={woke}");
    }

    // Part 3: `ToggleLockTarget` (`Alexandra`) in `ActionBlock` also prompts
    // against an unwoken matching blocker (`LSJ 20010702`).
    let mut e = Engine::bare(3);
    let alexandra = e.add_minion(SeatId(0), find_card("Alexandra"), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let blocker = e.add_minion(SeatId(1), find_card("Diana Iadanza"), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    let bleed = Choice::TakeAction {
        minion: alexandra,
        action: ActionKind::Bleed,
        target: None,
    };
    let block = Choice::DeclareBlock { minion: blocker };
    let toggle_lock = Choice::UseAbility {
        source: AbilitySource::Vampire(alexandra),
        ability: 0,
        actor: None,
        target: Target::Minion(blocker),
    };
    let mut saw_toggle = false;
    for _ in 0..80 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(0) && req.window == WindowLabel::ActionBlock {
            if let Some(a) = e.action() {
                if a.state == ActionState::Attempt(blocker) {
                    let idx = req
                        .options
                        .iter()
                        .position(|o| *o == toggle_lock)
                        .expect("Alexandra ToggleLockTarget offered");
                    assert_eq!(e.classify_option(&req, idx), OptionRelevance::Relevant);
                    assert!(
                        matches!(e.smart_filter(&req), SmartDecision::Ask(ref s) if s.contains(&idx))
                    );
                    saw_toggle = true;
                    break;
                }
            }
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == bleed)
            .or_else(|| req.options.iter().position(|o| *o == block))
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_toggle);
}

/// Unreachable `DeclareBlock` attempts stay `Relevant` in `PromptMode::Smart`
/// so players explicitly decline to block on directed actions and undirected
/// prey/predator actions (while `Engine::block_can_reach` remains false for
/// `zvtes_policy::reachable_blocks` and pre-`73.8` replay).
#[test]
fn unreachable_declare_block_stays_relevant_in_smart_mode() {
    for (action, stealth_bonus, check_seats) in [
        (ActionKind::Bleed, 1, vec![SeatId(1)]),
        (ActionKind::Hunt, 0, vec![SeatId(1), SeatId(2)]),
    ] {
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        if stealth_bonus > 0 {
            e.state.minions[actor.index()].timed.push((
                Lasting::Stealth(stealth_bonus),
                Expiry::EndOfTurn,
                SeatId(0),
            ));
        }
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let m1 = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        let m2 = e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);

        let act = Choice::TakeAction {
            minion: actor,
            action,
            target: None,
        };
        let mut seen = Vec::new();
        for _ in 0..40 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.window == WindowLabel::ActionBlock && check_seats.contains(&req.seat) {
                let minion = if req.seat == SeatId(1) { m1 } else { m2 };
                let block = Choice::DeclareBlock { minion };
                if let Some(bi) = req.options.iter().position(|o| *o == block) {
                    assert!(
                        !e.block_can_reach(req.seat, minion),
                        "block must be unreachable"
                    );
                    assert_eq!(e.classify_option(&req, bi), OptionRelevance::Relevant);
                    assert!(
                        matches!(e.smart_filter(&req), SmartDecision::Ask(ref s) if s.contains(&bi)),
                        "smart_filter must prompt unreachable DeclareBlock for {:?}",
                        req.seat
                    );
                    if !seen.contains(&req.seat) {
                        seen.push(req.seat);
                    }
                    if seen.len() == check_seats.len() {
                        break;
                    }
                }
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == act)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        assert_eq!(seen.len(), check_seats.len(), "action={action:?}");
    }
}

/// On directed actions and undirected prey/predator actions (even at +1 stealth
/// with no intercept in hand), hand wakes (`On the Qui Vive`, `Eyes of Argus`)
/// stay `Relevant` at the seat's `block_moment` so players can wake to block or
/// cycle, while staying `OutOfMomentWake` on unrelated cross-table actions.
#[test]
fn wake_in_action_block_prompts_on_directed_and_adjacent_but_hides_unrelated() {
    // Part 1: 4-seat undirected +1 stealth Hunt — Relevant for prey (seat 1)
    // and predator (seat 3) at their block_moment, OutOfMomentWake for
    // cross-table seat 2.
    let mut e = Engine::bare(4);
    let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let mut locked = [None; 4];
    for s in 1..4usize {
        let v = e.add_minion(SeatId(s as u8), plain("Brujah", 0), 4, false);
        e.state.minions[v.index()].locked = true;
        e.state.seats[s].hand.push(find_library("On the Qui Vive"));
        locked[s] = Some(v);
    }
    let hunt = Choice::TakeAction {
        minion: actor,
        action: ActionKind::Hunt,
        target: None,
    };
    let mut saw = [false; 4];
    for _ in 0..80 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.window == WindowLabel::ActionBlock && req.seat.index() > 0 {
            let s = req.seat.index();
            let v = locked[s].unwrap();
            if let Some(wi) = req.options.iter().position(|o| {
                matches!(*o, Choice::Play { card, actor: Some(a), .. }
                    if a == v && e.virtual_hand(req.seat)[card as usize].0 == find_library("On the Qui Vive"))
            }) {
                let expected = if e.block_moment(req.seat) && (s == 1 || s == 3) {
                    OptionRelevance::Relevant
                } else {
                    OptionRelevance::Noise(NoiseReason::OutOfMomentWake)
                };
                assert_eq!(
                    e.classify_option(&req, wi),
                    expected,
                    "seat={s}, block_moment={}",
                    e.block_moment(req.seat)
                );
                if expected == OptionRelevance::Relevant || s == 2 {
                    saw[s] = true;
                }
            }
        }
        if saw[1] && saw[2] && saw[3] {
            break;
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == hunt)
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw[1] && saw[2] && saw[3], "saw={saw:?}");

    // Part 2: Sole `Eyes of Argus` on a +1 stealth directed bleed at seat 1 —
    // Relevant for target seat 1 (wake to block/cycle), OutOfMomentWake for
    // unrelated seat 2.
    let mut e = Engine::bare(3);
    let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.state.minions[actor.index()]
        .timed
        .push((Lasting::Stealth(1), Expiry::EndOfTurn, SeatId(0)));
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let v1 = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.state.minions[v1.index()].locked = true;
    e.state.minions[v1.index()]
        .gained_levels
        .extend(["aus", "aus"]);
    e.state.seats[1].hand.push(find_library("Eyes of Argus"));
    let v2 = e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.minions[v2.index()].locked = true;
    e.state.minions[v2.index()]
        .gained_levels
        .extend(["aus", "aus"]);
    e.state.seats[2].hand.push(find_library("Eyes of Argus"));

    let bleed = Choice::TakeAction {
        minion: actor,
        action: ActionKind::Bleed,
        target: None,
    };
    let (mut saw_target, mut saw_other) = (false, false);
    for _ in 0..60 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.window == WindowLabel::ActionBlock && req.seat != SeatId(0) {
            let v = if req.seat == SeatId(1) { v1 } else { v2 };
            if let Some(wi) = req.options.iter().position(|o| {
                matches!(*o, Choice::Play { card, mode: 1, actor: Some(a), .. }
                    if a == v && e.virtual_hand(req.seat)[card as usize].0 == find_library("Eyes of Argus"))
            }) {
                if req.seat == SeatId(1) {
                    assert_eq!(e.classify_option(&req, wi), OptionRelevance::Relevant);
                    saw_target = true;
                } else {
                    assert_eq!(
                        e.classify_option(&req, wi),
                        OptionRelevance::Noise(NoiseReason::OutOfMomentWake)
                    );
                    saw_other = true;
                }
            }
        }
        if saw_target && saw_other {
            break;
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == bleed)
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_target && saw_other);
}

/// On a directed bleed at the seat, a hand wake (`On the Qui Vive`) stays
/// `Relevant` in `ActionBlock` and `ActionBlocksDeclined` (even without a
/// bounce/reduction in hand, so the player can cycle), while on an undirected
/// `Hunt` it stays `OutOfMomentWake` in `ActionBlocksDeclined` without a newly
/// unlocked reaction, and an in-play ability wake (`Gracetius`) in
/// `ActionBlocksDeclined` still requires a newly unlocked reaction.
#[test]
fn wake_in_blocks_declined_prompts_hand_cycling_on_bleed_and_reactions_otherwise() {
    for extra_card in [
        None,
        Some("Deflection"),
        Some("Telepathic Counter"),
        Some("Strix"),
    ] {
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.state.minions[actor.index()].timed.push((
            Lasting::Stealth(2),
            Expiry::EndOfTurn,
            SeatId(0),
        ));
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let v = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.state.minions[v.index()].locked = true;
        e.state.minions[v.index()]
            .gained_levels
            .extend(["dom", "aus", "str", "str"]);
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        e.state.seats[1].hand.push(find_library("On the Qui Vive"));
        if let Some(name) = extra_card {
            e.state.seats[1].hand.push(find_library(name));
        }

        let bleed = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        };
        let (mut saw_open, mut saw_declined) = (false, false);
        for _ in 0..60 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(1) {
                if let Some(wi) = req.options.iter().position(|o| {
                    matches!(*o, Choice::Play { card, actor: Some(a), .. }
                        if a == v && e.virtual_hand(SeatId(1))[card as usize].0 == find_library("On the Qui Vive"))
                }) {
                    if req.window == WindowLabel::ActionBlock {
                        assert_eq!(
                            e.classify_option(&req, wi),
                            OptionRelevance::Relevant,
                            "extra={extra_card:?}: directed bleed ActionBlock wake stays Relevant"
                        );
                        saw_open = true;
                    } else if req.window == WindowLabel::ActionBlocksDeclined {
                        assert_eq!(
                            e.classify_option(&req, wi),
                            OptionRelevance::Relevant,
                            "extra={extra_card:?}: directed bleed ActionBlocksDeclined hand wake stays Relevant"
                        );
                        saw_declined = true;
                        break;
                    }
                }
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == bleed)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(
            saw_open && saw_declined,
            "extra={extra_card:?}: open={saw_open}, declined={saw_declined}"
        );
    }

    // Undirected Hunt: hand wake stays OutOfMomentWake in ActionBlocksDeclined
    // without a newly unlocked reaction (already prompted in ActionBlock).
    let mut e = Engine::bare(3);
    let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let v = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.state.minions[v.index()].locked = true;
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.seats[1].hand.push(find_library("On the Qui Vive"));
    let hunt = Choice::TakeAction {
        minion: actor,
        action: ActionKind::Hunt,
        target: None,
    };
    let mut saw_hunt_declined = false;
    for _ in 0..60 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlocksDeclined {
            let wi = req
                .options
                .iter()
                .position(|o| {
                    matches!(*o, Choice::Play { card, actor: Some(a), .. }
                        if a == v && e.virtual_hand(SeatId(1))[card as usize].0 == find_library("On the Qui Vive"))
                })
                .expect("On the Qui Vive offered");
            assert_eq!(
                e.classify_option(&req, wi),
                OptionRelevance::Noise(NoiseReason::OutOfMomentWake)
            );
            saw_hunt_declined = true;
            break;
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == hunt)
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_hunt_declined);

    // In-play ability wake (`Gracetius`) in ActionBlocksDeclined on a directed
    // bleed cannot cycle: OutOfMomentWake without a reaction, Relevant with
    // Deflection.
    for with_deflection in [false, true] {
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let gracetius = e.add_minion(SeatId(1), find_card("Gracetius"), 6, false);
        e.state.minions[gracetius.index()].locked = true;
        e.state.minions[gracetius.index()].gained_levels.push("dom");
        e.state.seats[1].has_edge = true;
        if with_deflection {
            e.state.seats[1].hand.push(find_library("Deflection"));
        }
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        let bleed = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        };
        let mut saw_declined = false;
        for _ in 0..60 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlocksDeclined {
                let gi = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(*o, Choice::UseAbility {
                            source: AbilitySource::Vampire(v),
                            ..
                        } if v == gracetius)
                    })
                    .expect("Gracetius wake offered");
                let expected = if with_deflection {
                    OptionRelevance::Relevant
                } else {
                    OptionRelevance::Noise(NoiseReason::OutOfMomentWake)
                };
                assert_eq!(
                    e.classify_option(&req, gi),
                    expected,
                    "with_deflection={with_deflection}"
                );
                saw_declined = true;
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == bleed)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw_declined, "with_deflection={with_deflection}");
    }
}

/// During a seat's own block attempt, a hand wake (`Eyes of Argus [AUS]`) is
/// `Relevant` while the attempt is short of stealth (so the player can wake to
/// switch blockers or cycle) and `OutOfMomentWake` once intercept meets
/// stealth.
#[test]
fn wake_during_own_attempt_prompts_only_while_short_of_stealth() {
    for (action, expect_relevant) in [(ActionKind::Hunt, true), (ActionKind::Bleed, false)] {
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        let z = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
        e.state.minions[z.index()].locked = true;
        e.state.minions[z.index()]
            .gained_levels
            .extend(["aus", "aus"]);
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        e.state.seats[1].hand.push(find_library("Eyes of Argus"));
        let act = Choice::TakeAction {
            minion: actor,
            action,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: b };
        let mut saw_attempt = false;
        for _ in 0..60 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(1)
                && matches!(
                    e.action().map(|a| a.state),
                    Some(ActionState::Attempt(x)) if x == b
                )
            {
                let wi = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(*o, Choice::Play { card, mode: 1, actor: Some(a), .. }
                            if a == z && e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Eyes of Argus"))
                    })
                    .expect("Eyes of Argus [AUS] offered");
                if expect_relevant {
                    assert_eq!(e.classify_option(&req, wi), OptionRelevance::Relevant);
                } else {
                    assert_eq!(
                        e.classify_option(&req, wi),
                        OptionRelevance::Noise(NoiseReason::OutOfMomentWake)
                    );
                }
                saw_attempt = true;
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == act)
                .or_else(|| req.options.iter().position(|o| *o == block))
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw_attempt, "action={action:?}");
    }
}

/// Zero-effect `Nightmares upon Nightmares` (`Effect::LockUnlessDiscard`)
/// auto-resolves as `AutoResolve(ZeroEffectTrigger)` when the active seat
/// controls no affected minion (none, only vampires above the Gehenna count, or
/// only mortal allies), and stays `Relevant` when an affected vampire or
/// non-mortal ally is controlled.
#[test]
fn nightmares_upon_nightmares_zero_effect_auto_resolves_via_engine_classifier() {
    #[derive(Clone, Copy, Debug)]
    enum Case {
        NoMinions,
        BigVampireOnly,
        MortalAllyOnly,
        SmallVampire,
        NonMortalAlly,
    }
    for (case, expect_auto) in [
        (Case::NoMinions, true),
        (Case::BigVampireOnly, true),
        (Case::MortalAllyOnly, true),
        (Case::SmallVampire, false),
        (Case::NonMortalAlly, false),
    ] {
        let mut e = Engine::bare(3);
        e.state.active = SeatId(2);
        match case {
            Case::NoMinions => {}
            Case::BigVampireOnly => {
                e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
            }
            Case::MortalAllyOnly => {
                e.add_ally(SeatId(0), find_library("Vagabond Mystic"));
            }
            Case::SmallVampire => {
                e.add_minion(SeatId(0), find_card("Royce"), 1, false);
            }
            Case::NonMortalAlly => {
                e.add_ally(SeatId(0), find_library("Ossian"));
            }
        }
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.put(find_library("Minion Tap"), CopyId::NONE);
        }
        let nm = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Nightmares upon Nightmares"),
            CopyId::NONE,
            SeatId(1),
            None,
            0,
        ));
        // Give seat 0 the Edge so UnlockAbilities has >= 2 options and does
        // not elide in the engine.
        e.state.seats[0].has_edge = true;

        let mut saw_unlock = false;
        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early ({case:?})");
            };
            if req.seat == SeatId(0) && req.window == WindowLabel::UnlockAbilities {
                let idx = req
                    .options
                    .iter()
                    .position(|o| *o == Choice::ResolveRider { card: nm.0 })
                    .expect("Nightmares upon Nightmares offered");
                if expect_auto {
                    assert_eq!(
                        e.classify_option(&req, idx),
                        OptionRelevance::AutoResolve(AutoResolveReason::ZeroEffectTrigger),
                        "case={case:?}"
                    );
                    assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(idx));
                } else {
                    assert_eq!(
                        e.classify_option(&req, idx),
                        OptionRelevance::Relevant,
                        "case={case:?}"
                    );
                    assert!(matches!(e.smart_filter(&req), SmartDecision::Ask(_)));
                }
                saw_unlock = true;
                break;
            }
            let pass = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(saw_unlock, "case={case:?}");
    }
}

/// A blood-cost `ReactionUnlock` (`Forced Vigilance [FOR]`) played by a
/// vampire with an optional blood discount (`Nergal`, opening `PlayTerms`)
/// still settles past `PlayTerms` inside `after_wake` and stays `Relevant` in
/// `ActionBlocksDeclined` when unlocking enables `Deflection`.
#[test]
fn reaction_unlock_with_cost_terms_settles_past_play_terms_in_blocks_declined() {
    let mut e = Engine::bare(3);
    let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.state.minions[actor.index()]
        .timed
        .push((Lasting::Stealth(2), Expiry::EndOfTurn, SeatId(0)));
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let nergal = e.add_minion(SeatId(1), find_card("Nergal"), 10, false);
    e.state.minions[nergal.index()].locked = true;
    e.state.minions[nergal.index()]
        .gained_levels
        .extend(["for", "for", "dom"]);
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.seats[1].hand.push(find_library("Forced Vigilance"));
    e.state.seats[1].hand.push(find_library("Deflection"));

    let bleed = Choice::TakeAction {
        minion: actor,
        action: ActionKind::Bleed,
        target: None,
    };
    let mut saw_declined = false;
    for _ in 0..60 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlocksDeclined {
            let fv = req
                .options
                .iter()
                .position(|o| {
                    matches!(*o, Choice::Play { card, mode: 1, actor: Some(a), .. }
                        if a == nergal && e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Forced Vigilance"))
                })
                .expect("Forced Vigilance [FOR] offered");
            assert_eq!(
                e.classify_option(&req, fv),
                OptionRelevance::Relevant,
                "Forced Vigilance [FOR] must settle past PlayTerms to see Deflection"
            );
            saw_declined = true;
            break;
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == bleed)
            .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_declined);
}

/// `Recalled to the Founder` (`Effect::BurnOfCrowdedClan`) auto-resolves as
/// `AutoResolve(ZeroEffectTrigger)` when the active seat controls fewer than 3
/// vampires of the same clan or already ignores it, and stays `Relevant` when
/// 3+ same-clan vampires are controlled.
#[test]
fn recalled_to_the_founder_zero_effect_auto_resolves_via_clone_probe() {
    #[derive(Clone, Copy, Debug)]
    enum Case {
        TwoSameClan,
        ThreeSameClan,
        ThreeSameClanIgnored,
    }
    for (case, expect_auto) in [
        (Case::TwoSameClan, true),
        (Case::ThreeSameClan, false),
        (Case::ThreeSameClanIgnored, true),
    ] {
        let mut e = Engine::bare(3);
        e.state.active = SeatId(2);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        if matches!(case, Case::ThreeSameClan | Case::ThreeSameClanIgnored) {
            e.add_minion(SeatId(0), plain("Brujah", 2), 4, false);
        }
        if matches!(case, Case::ThreeSameClanIgnored) {
            e.state.seats[0].recalled_ignored = true;
        }
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.put(find_library("Minion Tap"), CopyId::NONE);
        }
        let recalled = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Recalled to the Founder"),
            CopyId::NONE,
            SeatId(1),
            None,
            0,
        ));
        e.state.seats[0].has_edge = true;

        let mut saw_unlock = false;
        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early ({case:?})");
            };
            if req.seat == SeatId(0) && req.window == WindowLabel::UnlockAbilities {
                let idx = req
                    .options
                    .iter()
                    .position(|o| *o == Choice::ResolveRider { card: recalled.0 })
                    .expect("Recalled to the Founder offered");
                if expect_auto {
                    assert_eq!(
                        e.classify_option(&req, idx),
                        OptionRelevance::AutoResolve(AutoResolveReason::ZeroEffectTrigger),
                        "case={case:?}"
                    );
                    assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(idx));
                } else {
                    assert_eq!(
                        e.classify_option(&req, idx),
                        OptionRelevance::Relevant,
                        "case={case:?}"
                    );
                    assert!(matches!(e.smart_filter(&req), SmartDecision::Ask(_)));
                }
                saw_unlock = true;
                break;
            }
            let pass = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(saw_unlock, "case={case:?}");
    }
}

/// Non-zero state-mutating mandatory triggers (`Army of Rats` burning prey
/// pool; `Condemnation: Betrayed` [DAI] burning the top library card when the
/// library is non-empty) stay `Relevant`, while an empty-library
/// `Condemnation: Betrayed` [DAI] auto-resolves as `ZeroEffectTrigger`.
#[test]
fn state_mutating_mandatory_triggers_stay_relevant_while_empty_mill_auto_resolves() {
    // Army of Rats: prey loses 1 pool directly (no interrupt).
    {
        let mut e = Engine::bare(3);
        e.state.active = SeatId(2);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.put(find_library("Minion Tap"), CopyId::NONE);
        }
        let rats = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Army of Rats"),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        ));
        e.state.seats[0].has_edge = true;

        let mut saw_unlock = false;
        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early (Army of Rats)");
            };
            if req.seat == SeatId(0) && req.window == WindowLabel::UnlockAbilities {
                let idx = req
                    .options
                    .iter()
                    .position(|o| *o == Choice::ResolveRider { card: rats.0 })
                    .expect("Army of Rats offered");
                assert_eq!(e.classify_option(&req, idx), OptionRelevance::Relevant);
                assert!(matches!(e.smart_filter(&req), SmartDecision::Ask(_)));
                saw_unlock = true;
                break;
            }
            let pass = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(saw_unlock);
    }

    // Condemnation: Betrayed [DAI]: library-top burn stays Relevant when
    // library is non-empty (redacted probe preserves length), auto-resolves
    // when library is empty.
    for has_library in [true, false] {
        let mut e = Engine::bare(3);
        e.state.active = SeatId(2);
        let host = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        if has_library {
            for _ in 0..10 {
                e.state.seats[0]
                    .library
                    .put(find_library("Minion Tap"), CopyId::NONE);
            }
        }
        e.state.seats[1]
            .library
            .put(find_library("Minion Tap"), CopyId::NONE);
        e.state.seats[2]
            .library
            .put(find_library("Minion Tap"), CopyId::NONE);
        let betrayed = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Condemnation: Betrayed"),
            CopyId::NONE,
            SeatId(1),
            Some(host),
            2,
        ));
        e.state.seats[0].has_edge = true;

        let mut saw_unlock = false;
        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early (has_library={has_library})");
            };
            if req.seat == SeatId(0) && req.window == WindowLabel::UnlockAbilities {
                let idx = req
                    .options
                    .iter()
                    .position(|o| *o == Choice::ResolveRider { card: betrayed.0 })
                    .expect("Condemnation: Betrayed offered");
                if has_library {
                    assert_eq!(e.classify_option(&req, idx), OptionRelevance::Relevant);
                    assert!(matches!(e.smart_filter(&req), SmartDecision::Ask(_)));
                } else {
                    assert_eq!(
                        e.classify_option(&req, idx),
                        OptionRelevance::AutoResolve(AutoResolveReason::ZeroEffectTrigger)
                    );
                    assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(idx));
                }
                saw_unlock = true;
                break;
            }
            let pass = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(saw_unlock, "has_library={has_library}");
    }
}

/// `Scobax` `[str]` (`Effect::ActionStealthMinus(1)`) is `Relevant` on a short
/// block attempt, `Noise(UnneededDenial)` when the attempt already meets
/// stealth or blocks are declined, while `[STR]` (with `ActingBurnsOrFails`
/// side effect) stays `Relevant` when blocks are declined.
#[test]
fn scobax_stealth_reduction_noise_respects_attempt_and_side_effects() {
    // 1. Short attempt (Hunt at 1 stealth vs 0 intercept): [str] is Relevant.
    {
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let blocker = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.state.minions[blocker.index()].gained_levels.push("str");
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        e.state.seats[1].hand.push(find_library("Scobax"));

        let hunt = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Hunt,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: blocker };
        let mut saw_short = false;
        for _ in 0..60 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlock {
                if let Some(a) = e.action() {
                    if let ActionState::Attempt(x) = a.state {
                        assert!(a.intercept_of(&e.state, x) < a.stealth(&e.state));
                        let si = req
                            .options
                            .iter()
                            .position(|o| {
                                matches!(*o, Choice::Play { card, mode: 1, .. }
                                    if e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Scobax"))
                            })
                            .expect("Scobax [str] offered on short attempt");
                        assert_eq!(e.classify_option(&req, si), OptionRelevance::Relevant);
                        saw_short = true;
                        break;
                    }
                }
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == hunt)
                .or_else(|| req.options.iter().position(|o| *o == block))
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw_short);
    }

    // 2. Matching attempt (Bleed at 0 stealth vs 0 intercept): [str] is
    // UnneededDenial.
    {
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let blocker = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.state.minions[blocker.index()].gained_levels.push("str");
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        e.state.seats[1].hand.push(find_library("Scobax"));

        let bleed = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: blocker };
        let mut saw_matched = false;
        for _ in 0..60 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlock {
                if let Some(a) = e.action() {
                    if let ActionState::Attempt(x) = a.state {
                        assert!(a.intercept_of(&e.state, x) >= a.stealth(&e.state));
                        let si = req
                            .options
                            .iter()
                            .position(|o| {
                                matches!(*o, Choice::Play { card, mode: 1, .. }
                                    if e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Scobax"))
                            })
                            .expect("Scobax [str] offered on matching attempt");
                        assert_eq!(
                            e.classify_option(&req, si),
                            OptionRelevance::Noise(NoiseReason::UnneededDenial)
                        );
                        saw_matched = true;
                        break;
                    }
                }
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == bleed)
                .or_else(|| req.options.iter().position(|o| *o == block))
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw_matched);
    }

    // 3. Blocks declined: [str] is UnneededDenial, while [STR] (burn or fail)
    // stays Relevant.
    {
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let reactor = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.state.minions[reactor.index()]
            .gained_levels
            .extend(["str", "str"]);
        e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
        e.state.seats[1].hand.push(find_library("Scobax"));

        let bleed = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        };
        let mut saw_declined = false;
        for _ in 0..60 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlocksDeclined {
                let inf = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(*o, Choice::Play { card, mode: 1, .. }
                            if e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Scobax"))
                    })
                    .expect("Scobax [str] offered when blocks declined");
                let sup = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(*o, Choice::Play { card, mode: 2, .. }
                            if e.virtual_hand(SeatId(1))[card as usize].0 == find_library("Scobax"))
                    })
                    .expect("Scobax [STR] offered when blocks declined");
                assert_eq!(
                    e.classify_option(&req, inf),
                    OptionRelevance::Noise(NoiseReason::UnneededDenial)
                );
                assert_eq!(e.classify_option(&req, sup), OptionRelevance::Relevant);
                saw_declined = true;
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == bleed)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw_declined);
    }
}

/// `Vagabond Mystic` (`AnyImpulse` `BloodToTarget`) pauses smart-pass when
/// targeting a hurt combatant in `CombatBeforeStrikes`, `CombatPress`, and
/// `CombatEndOfRound`, stays barred during `CombatPrevention` (`LSJ 20001111`),
/// and stays `OutOfMomentAnyTime` for a hurt non-combatant ally.
#[test]
fn vagabond_mystic_pauses_smart_pass_for_hurt_combatant_outside_damage_resolution() {
    // 1. Hurt combatant ally (`Double Deuce` at 2/3 life): Relevant in
    // BeforeStrikes / Press / EndOfRound, barred in CombatPrevention, and
    // OutOfMomentAnyTime in BeforeRange / DetermineRange / BeforeResolution.
    {
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        e.add_minion(SeatId(1), plain("Brujah", 2), 4, false);
        let mystic = e.add_ally(SeatId(1), find_library("Vagabond Mystic"));
        let deuce = e.add_ally(SeatId(1), find_library("Double Deuce"));
        e.state.minions[deuce.index()].blood = 2;
        let mystic_id = e.state.minions[mystic.index()].ally_id().unwrap();
        // Keep `CombatPrevention` non-elided for seat 1 via an `AnyImpulse`
        // card not barred in damage resolution (targeting non-combatant).
        e.state.cards.push(CardInPlay::entering(
            find_library("Coven, The"),
            CopyId::NONE,
            SeatId(1),
            None,
            0,
        ));

        let bleed = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: deuce };
        let heal = Choice::UseAbility {
            source: AbilitySource::Card(mystic_id),
            ability: 0,
            actor: None,
            target: Target::Minion(deuce),
        };
        let mut saw_before_range = false;
        let mut saw_before_strikes = false;
        let mut saw_prevention = false;
        let mut saw_press = false;
        let mut saw_end_of_round = false;

        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(1) {
                match req.window {
                    WindowLabel::CombatBeforeRange
                    | WindowLabel::CombatDetermineRange
                    | WindowLabel::CombatBeforeResolution => {
                        let hi = req
                            .options
                            .iter()
                            .position(|o| *o == heal)
                            .expect("Vagabond Mystic offered");
                        assert_eq!(
                            e.classify_option(&req, hi),
                            OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime),
                            "window={:?}",
                            req.window
                        );
                        let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                        assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(pass));
                        if req.window == WindowLabel::CombatBeforeRange {
                            saw_before_range = true;
                        }
                    }
                    WindowLabel::CombatBeforeStrikes
                    | WindowLabel::CombatPress
                    | WindowLabel::CombatEndOfRound => {
                        let hi = req
                            .options
                            .iter()
                            .position(|o| *o == heal)
                            .expect("Vagabond Mystic offered");
                        assert_eq!(
                            e.classify_option(&req, hi),
                            OptionRelevance::Relevant,
                            "window={:?}",
                            req.window
                        );
                        assert!(
                            matches!(e.smart_filter(&req), SmartDecision::Ask(ref s) if s.contains(&hi)),
                            "smart_filter must pause for Vagabond Mystic in {:?}",
                            req.window
                        );
                        match req.window {
                            WindowLabel::CombatBeforeStrikes => saw_before_strikes = true,
                            WindowLabel::CombatPress => saw_press = true,
                            WindowLabel::CombatEndOfRound => {
                                saw_end_of_round = true;
                                break;
                            }
                            _ => {}
                        }
                    }
                    WindowLabel::CombatPrevention => {
                        assert!(
                            !req.options.contains(&heal),
                            "Vagabond Mystic must stay barred in CombatPrevention"
                        );
                        saw_prevention = true;
                    }
                    _ => {}
                }
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == bleed)
                .or_else(|| req.options.iter().position(|o| *o == block))
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|o| matches!(o, Choice::Pass | Choice::HandStrike))
                })
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw_before_range);
        assert!(saw_before_strikes);
        assert!(saw_prevention);
        assert!(saw_press);
        assert!(saw_end_of_round);
    }

    // 2. Hurt non-combatant ally only: stays OutOfMomentAnyTime in combat.
    {
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let mystic = e.add_ally(SeatId(1), find_library("Vagabond Mystic"));
        let deuce = e.add_ally(SeatId(1), find_library("Double Deuce"));
        let bystander = e.add_ally(SeatId(1), find_library("Carlton Van Wyk"));
        e.state.minions[bystander.index()].blood = 1;
        let mystic_id = e.state.minions[mystic.index()].ally_id().unwrap();

        let bleed = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: deuce };
        let heal_bystander = Choice::UseAbility {
            source: AbilitySource::Card(mystic_id),
            ability: 0,
            actor: None,
            target: Target::Minion(bystander),
        };
        let mut saw_before_strikes = false;

        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(1) && req.window == WindowLabel::CombatBeforeStrikes {
                let hi = req
                    .options
                    .iter()
                    .position(|o| *o == heal_bystander)
                    .expect("Vagabond Mystic offered for hurt bystander");
                assert_eq!(
                    e.classify_option(&req, hi),
                    OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
                );
                let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(pass));
                saw_before_strikes = true;
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == bleed)
                .or_else(|| req.options.iter().position(|o| *o == block))
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|o| matches!(o, Choice::Pass | Choice::HandStrike))
                })
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw_before_strikes);
    }
}

/// Marking a Red List minion in torpor during `MasterPhase` is `Noise(NoOp)`
/// and auto-passes in `smart_filter`, while marking a ready Red List minion
/// stays `Relevant` and prompts.
#[test]
fn torpid_red_list_mark_is_noise_while_ready_is_relevant() {
    for in_torpor in [true, false] {
        let mut e = Engine::bare(2);
        let rl = e.add_minion(SeatId(0), find_card("Enkidu, The Noah"), 6, in_torpor);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 1), 4, false);

        let mut saw_master = false;
        for _ in 0..40 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(1) && req.window == WindowLabel::MasterPhase {
                let mark = req
                    .options
                    .iter()
                    .position(|o| *o == Choice::ChooseMinion(rl))
                    .expect("Red List mark offered");
                let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                if in_torpor {
                    assert_eq!(
                        e.classify_option(&req, mark),
                        OptionRelevance::Noise(NoiseReason::NoOp)
                    );
                    assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(pass));
                } else {
                    assert_eq!(e.classify_option(&req, mark), OptionRelevance::Relevant);
                    assert_eq!(e.smart_filter(&req), SmartDecision::Ask(vec![pass, mark]));
                }
                saw_master = true;
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(saw_master, "in_torpor={in_torpor}");
    }

    // With both a ready and a torpid Red List minion, only the ready mark is
    // kept in `smart_filter`.
    let mut e = Engine::bare(2);
    let ready_rl = e.add_minion(SeatId(0), find_card("Enkidu, The Noah"), 6, false);
    let torpid_rl = e.add_minion(SeatId(0), plain("Brujah", 0), 4, true);
    e.state.minions[torpid_rl.index()].made_red_list = true;
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 1), 4, false);

    let mut saw_master = false;
    for _ in 0..40 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(1) && req.window == WindowLabel::MasterPhase {
            let ready_idx = req
                .options
                .iter()
                .position(|o| *o == Choice::ChooseMinion(ready_rl))
                .expect("ready Red List mark offered");
            let torpid_idx = req
                .options
                .iter()
                .position(|o| *o == Choice::ChooseMinion(torpid_rl))
                .expect("torpid Red List mark offered");
            let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
            assert_eq!(
                e.classify_option(&req, ready_idx),
                OptionRelevance::Relevant
            );
            assert_eq!(
                e.classify_option(&req, torpid_idx),
                OptionRelevance::Noise(NoiseReason::NoOp)
            );
            assert_eq!(
                e.smart_filter(&req),
                SmartDecision::Ask(vec![pass, ready_idx])
            );
            saw_master = true;
            break;
        }
        let pick = req
            .options
            .iter()
            .position(|o| *o == Choice::Pass)
            .unwrap_or(0);
        e.choose(pick);
    }
    assert!(saw_master);
}

/// On a cross-table bleed, waking a locked vampire (`Eyes of Argus`) stays
/// `Relevant` when it unlocks a cross-table block (`Eagle's Sight [AUS]` or
/// `Anneke`'s `BlocksAnyVampire`), and is `Noise(OutOfMomentWake)` without a
/// playable cross-table block (missing card or lacking `[AUS]`).
#[test]
fn cross_table_wake_for_eagles_sight_and_anneke() {
    let eyes = find_library("Eyes of Argus");
    let qui_vive = find_library("On the Qui Vive");
    let eagle = find_library("Eagle's Sight");
    let falcon = find_library("Falcon's Eye");
    for (vampire, gained, wake_card, block_card, expect_relevant) in [
        ("Madison", &["aus", "aus"][..], eyes, Some(eagle), true),
        ("Madison", &["aus", "aus"][..], eyes, None, false),
        ("Madison", &["aus"][..], qui_vive, Some(eagle), false),
        ("Madison", &["aus", "aus"][..], eyes, Some(falcon), false),
        ("Anneke", &[][..], eyes, None, true),
    ] {
        let mut e = Engine::bare(3);
        let b = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
        e.add_minion(SeatId(0), plain("Ventrue", 1), 4, false);
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        let w = e.add_minion(SeatId(2), find_card(vampire), 4, false);
        e.state.minions[w.index()].locked = true;
        e.state.minions[w.index()]
            .gained_levels
            .extend_from_slice(gained);
        e.state.seats[2].hand.put(wake_card, CopyId::NONE);
        if let Some(card) = block_card {
            e.state.seats[2].hand.put(card, CopyId::NONE);
        }

        let Step::Decision(req) = e.run() else {
            panic!("minion phase");
        };
        let bleed = req
            .options
            .iter()
            .position(|o| {
                *o == Choice::TakeAction {
                    minion: b,
                    action: ActionKind::Bleed,
                    target: None,
                }
            })
            .expect("bleed");
        e.choose(bleed);

        let mut saw_seat2 = false;
        for _ in 0..40 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.seat == SeatId(2) && req.window == WindowLabel::ActionBlock {
                let wake = req
                    .options
                    .iter()
                    .position(|o| matches!(o, Choice::Play { actor: Some(a), .. } if *a == w))
                    .expect("wake offered");
                let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                if expect_relevant {
                    assert_eq!(
                        e.classify_option(&req, wake),
                        OptionRelevance::Relevant,
                        "vampire={vampire} gained={gained:?} block_card={block_card:?}"
                    );
                    assert_eq!(
                        e.smart_filter(&req),
                        SmartDecision::Ask(vec![pass, wake]),
                        "vampire={vampire} gained={gained:?} block_card={block_card:?}"
                    );
                } else {
                    assert_eq!(
                        e.classify_option(&req, wake),
                        OptionRelevance::Noise(NoiseReason::OutOfMomentWake),
                        "vampire={vampire} gained={gained:?} block_card={block_card:?}"
                    );
                    assert_eq!(
                        e.smart_filter(&req),
                        SmartDecision::AutoTake(pass),
                        "vampire={vampire} gained={gained:?} block_card={block_card:?}"
                    );
                }
                saw_seat2 = true;
                break;
            }
            let pass = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .expect("pass");
            e.choose(pass);
        }
        assert!(
            saw_seat2,
            "vampire={vampire} gained={gained:?} block_card={block_card:?}"
        );
    }
}

/// Out-of-turn non-unlocking `AnyImpulse` hand plays (`Angel of Berlin` equip
/// mode) pause Smart Pass at the end of the predator's `Discard` phase even
/// when no blockable actions occur, stay `OutOfMomentAnyTime` at earlier
/// phases or non-predator turns, and do not wake `Angel of Berlin`'s unlock
/// mode at predator discard while keeping own-turn `Emergency Preparations`
/// `Relevant` in its own `MinionPhase`.
#[test]
fn angel_of_berlin_equip_prompts_at_predator_discard_impulse() {
    let imbued = (0..zvtes::crypt::CRYPT.len() as u16)
        .find(|&i| zvtes::crypt::CRYPT[i as usize].imbued)
        .expect("an imbued");
    let angel = find_library("Angel of Berlin");
    let laptop = find_library("Laptop Computer");
    let emergency = find_library("Emergency Preparations");

    // 1. 3-player game, seat 0 active taking no actions:
    //    - seat 1 (prey of seat 0; seat 0 is seat 1's predator) holds Angel of
    //      Berlin + Laptop Computer -> OutOfMomentAnyTime in Minion/Influence
    //      PhaseImpulse, Relevant (SmartDecision::Ask) at Discard PhaseImpulse.
    //    - seat 2 (predator of seat 0; seat 0 is NOT seat 2's predator) also
    //      holds Angel of Berlin + Laptop Computer -> OutOfMomentAnyTime even
    //      at seat 0's Discard PhaseImpulse.
    let mut e = Engine::bare(3);
    e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.add_minion(SeatId(1), imbued, 4, false);
    e.add_minion(SeatId(2), imbued, 4, false);
    e.state.seats[0].hand.push(find_library("Blood Doll"));
    e.state.seats[1].hand.push(angel);
    e.state.seats[1].hand.push(laptop);
    e.state.seats[2].hand.push(angel);
    e.state.seats[2].hand.push(laptop);

    let mut saw_seat1_early = false;
    let mut saw_seat1_discard = false;
    let mut saw_seat2_discard = false;
    for _ in 0..80 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.window == WindowLabel::PhaseImpulse
            && (req.seat == SeatId(1) || req.seat == SeatId(2))
        {
            if let Some(idx) = req.options.iter().position(|o| {
                matches!(*o, Choice::Play { card, mode: 1, .. }
                    if e.virtual_hand(req.seat)[card as usize].0 == angel)
            }) {
                let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                if req.seat == SeatId(1) && e.phase() == zvtes::game::Phase::Discard {
                    assert_eq!(e.classify_option(&req, idx), OptionRelevance::Relevant);
                    assert!(
                        matches!(
                            e.smart_filter(&req),
                            SmartDecision::Ask(ref shown)
                                if shown.contains(&pass) && shown.contains(&idx)
                        ),
                        "Angel of Berlin equip must pause at predator Discard PhaseImpulse"
                    );
                    saw_seat1_discard = true;
                } else {
                    assert_eq!(
                        e.classify_option(&req, idx),
                        OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime),
                        "seat={:?} phase={:?}",
                        req.seat,
                        e.phase()
                    );
                    assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(pass));
                    if req.seat == SeatId(1) {
                        saw_seat1_early = true;
                    } else if e.phase() == zvtes::game::Phase::Discard {
                        saw_seat2_discard = true;
                    }
                }
            }
        }
        if saw_seat1_discard && saw_seat2_discard {
            break;
        }
        let pass = req
            .options
            .iter()
            .position(|o| *o == Choice::Pass)
            .unwrap_or(0);
        e.choose(pass);
    }
    assert!(saw_seat1_early && saw_seat1_discard && saw_seat2_discard);

    // 2. Angel of Berlin mode 0 (unlock) alone at predator's Discard
    //    PhaseImpulse stays OutOfMomentAnyTime (own Unlock phase is next).
    let mut e = Engine::bare(3);
    e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    let imb = e.add_minion(SeatId(1), imbued, 4, false);
    e.state.minions[imb.index()].locked = true;
    e.add_minion(SeatId(2), plain("Brujah", 0), 4, false);
    e.state.seats[0].hand.push(find_library("Blood Doll"));
    e.state.seats[1].hand.push(angel);
    let mut saw_unlock_discard = false;
    for _ in 0..80 {
        let Step::Decision(req) = e.run() else {
            panic!("game ended early");
        };
        if req.seat == SeatId(1)
            && req.window == WindowLabel::PhaseImpulse
            && e.phase() == zvtes::game::Phase::Discard
        {
            let idx = req
                .options
                .iter()
                .position(|o| {
                    matches!(*o, Choice::Play { card, mode: 0, .. }
                        if e.virtual_hand(SeatId(1))[card as usize].0 == angel)
                })
                .expect("Angel of Berlin mode 0 offered");
            let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
            assert_eq!(
                e.classify_option(&req, idx),
                OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
            );
            assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(pass));
            saw_unlock_discard = true;
            break;
        }
        let pass = req
            .options
            .iter()
            .position(|o| *o == Choice::Pass)
            .unwrap_or(0);
        e.choose(pass);
    }
    assert!(saw_unlock_discard);

    // 3. Audited sibling: Emergency Preparations mode 1 (OwnMinionPhase +
    //    UnlockTarget) stays Relevant in own MinionPhase.
    let mut e = Engine::bare(3);
    let big = (0..zvtes::crypt::CRYPT.len() as u16)
        .find(|&i| zvtes::crypt::CRYPT[i as usize].capacity >= 8)
        .expect("8+ cap vampire");
    let v = e.add_minion(SeatId(0), big, 8, false);
    e.state.minions[v.index()].locked = true;
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 1), 4, false);
    for name in ["Blood Trade", "Blood Weakens"] {
        e.state.cards.push(CardInPlay::entering(
            find_library(name),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        ));
    }
    e.state.seats[0].hand.push(emergency);
    let Step::Decision(req) = e.run() else {
        panic!("minion phase");
    };
    assert_eq!(req.window, WindowLabel::MinionPhase);
    let idx = req
        .options
        .iter()
        .position(|o| {
            matches!(*o, Choice::Play { card, mode: 1, .. }
                if e.virtual_hand(SeatId(0))[card as usize].0 == emergency)
        })
        .expect("Emergency Preparations mode 1 offered in own MinionPhase");
    assert_eq!(e.classify_option(&req, idx), OptionRelevance::Relevant);
}

/// Pure-intercept abilities in `ActionDuring` / `ReactionDuringAction`
/// (`The Rumor Mill`, `Marciana Giovanni`) are `UnneededIntercept` noise in
/// `ActionState::Open` (own or opponent action), `ActionBlocksDeclined`,
/// non-matching `Attempt` targets, 0-blood targets, and already-met attempts,
/// and `Relevant` only on a short `ActionState::Attempt(x)` targeting `x`
/// with blood to burn.
#[test]
fn pure_intercept_abilities_prompt_only_on_short_matching_attempt() {
    let mill_card = find_library("Rumor Mill, Tabloid Newspaper, The");
    let marciana_card = find_card("Marciana Giovanni, Investigator");
    let shroud = find_library("Lost in Crowds");

    // 1. Own action with no blocker (Open) and ActionBlocksDeclined:
    //    both The Rumor Mill and Marciana Giovanni auto-pass.
    for use_marciana in [false, true] {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
        let b = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        if use_marciana {
            e.add_minion(SeatId(0), marciana_card, 5, false);
        } else {
            e.state.cards.push(CardInPlay::entering(
                mill_card,
                CopyId::NONE,
                SeatId(0),
                None,
                0,
            ));
        }
        let Step::Decision(req) = e.run() else {
            panic!("minion phase");
        };
        let bleed = req
            .options
            .iter()
            .position(|o| {
                *o == Choice::TakeAction {
                    minion: a,
                    action: ActionKind::Bleed,
                    target: None,
                }
            })
            .expect("bleed");
        e.choose(bleed);

        let mut saw_open = false;
        let mut saw_declined = false;
        for _ in 0..20 {
            let Step::Decision(req) = e.run() else {
                break;
            };
            if req.seat == SeatId(0)
                && matches!(
                    req.window,
                    WindowLabel::ActionBlock | WindowLabel::ActionBlocksDeclined
                )
            {
                let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                let uses: Vec<usize> = req
                    .options
                    .iter()
                    .enumerate()
                    .filter_map(|(i, o)| matches!(o, Choice::UseAbility { .. }).then_some(i))
                    .collect();
                assert!(!uses.is_empty(), "offered in {:?}", req.window);
                for i in uses {
                    assert_eq!(
                        e.classify_option(&req, i),
                        OptionRelevance::Noise(NoiseReason::UnneededIntercept)
                    );
                }
                assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(pass));
                if req.window == WindowLabel::ActionBlock {
                    saw_open = true;
                } else {
                    saw_declined = true;
                    break;
                }
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            e.choose(pick);
            let _ = b;
        }
        assert!(saw_open && saw_declined, "use_marciana={use_marciana}");
    }

    // 2. Short ActionState::Attempt(blocker) vs 1 stealth (Lost in Crowds):
    //    defender with blood gets prompted ONLY for blocker; 0 blood or
    //    already-met stealth is UnneededIntercept noise.
    for (use_marciana, blocker_blood, stealth_card, expect_relevant) in [
        (false, 2, true, true),
        (true, 2, true, true),
        (false, 0, true, false),
        (true, 0, true, false),
        (false, 2, false, false),
        (true, 2, false, false),
    ] {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), vampire_with("obf", 0), 4, false);
        let b = e.add_minion(SeatId(1), plain("Brujah", 0), blocker_blood, false);
        if use_marciana {
            // Marciana's ability works in torpor too (LSJ 20010813-2);
            // torpor isolates her ability from DeclareBlock.
            e.add_minion(SeatId(1), marciana_card, 5, true);
        } else {
            e.state.cards.push(CardInPlay::entering(
                mill_card,
                CopyId::NONE,
                SeatId(1),
                None,
                0,
            ));
        }
        if stealth_card {
            e.state.seats[0].hand.put(shroud, CopyId::NONE);
        }
        let Step::Decision(req) = e.run() else {
            panic!("minion phase");
        };
        let bleed = req
            .options
            .iter()
            .position(|o| {
                *o == Choice::TakeAction {
                    minion: a,
                    action: ActionKind::Bleed,
                    target: None,
                }
            })
            .expect("bleed");
        e.choose(bleed);

        let mut played_stealth = false;
        let mut declared_block = false;
        let mut saw_attempt = false;
        for _ in 0..30 {
            let Step::Decision(req) = e.run() else {
                break;
            };
            if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlock && !declared_block {
                if let Some(blk) = req
                    .options
                    .iter()
                    .position(|o| *o == Choice::DeclareBlock { minion: b })
                {
                    declared_block = true;
                    e.choose(blk);
                    continue;
                }
            }
            if req.seat == SeatId(0)
                && req.window == WindowLabel::ActionBlock
                && declared_block
                && stealth_card
                && !played_stealth
            {
                if let Some(p) = req
                    .options
                    .iter()
                    .position(|o| matches!(o, Choice::Play { .. }))
                {
                    played_stealth = true;
                    e.choose(p);
                    continue;
                }
            }
            if req.seat == SeatId(1)
                && req.window == WindowLabel::ActionBlock
                && declared_block
                && (!stealth_card || played_stealth)
            {
                let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                let on_b = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(
                            o,
                            Choice::UseAbility {
                                target: Target::Minion(t),
                                ..
                            } if *t == b
                        )
                    })
                    .expect("ability targeting blocker offered");
                let on_a = req.options.iter().position(|o| {
                    matches!(
                        o,
                        Choice::UseAbility {
                            target: Target::Minion(t),
                            ..
                        } if *t == a
                    )
                });
                if let Some(idx_a) = on_a {
                    assert_eq!(
                        e.classify_option(&req, idx_a),
                        OptionRelevance::Noise(NoiseReason::UnneededIntercept)
                    );
                }
                if expect_relevant {
                    assert_eq!(e.classify_option(&req, on_b), OptionRelevance::Relevant);
                    assert_eq!(
                        e.smart_filter(&req),
                        SmartDecision::Ask(vec![pass, on_b]),
                        "options={:?}",
                        req.options
                    );
                } else {
                    assert_eq!(
                        e.classify_option(&req, on_b),
                        OptionRelevance::Noise(NoiseReason::UnneededIntercept)
                    );
                    assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(pass));
                }
                saw_attempt = true;
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            e.choose(pick);
        }
        assert!(
            saw_attempt,
            "use_marciana={use_marciana} blood={blocker_blood} stealth={stealth_card}"
        );
    }
}

/// `Engine::block_can_reach` enforces mode windows, clans, requirements,
/// costs, and `ActorAttempting` stealth strips before counting hand cards
/// or triggering the library-replacement reach shortcut (rules-qa 73.8).
#[test]
fn intercept_reachable_enforces_windows_clans_requirements_and_costs() {
    let run_to_block = |e: &mut Engine,
                        actor: zvtes::ids::MinionId,
                        kind: ActionKind|
     -> zvtes::decision::DecisionRequest {
        let act = Choice::TakeAction {
            minion: actor,
            action: kind,
            target: None,
        };
        for _ in 0..40 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.window == WindowLabel::ActionBlock && req.seat == SeatId(1) {
                return req;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == act)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        panic!("never reached ActionBlock for SeatId(1)");
    };

    // 1. Organized Resistance: requires a Baron AND an Anarch blocker; a
    //    locked Baron still qualifies for an Anarch blocker.
    for (baron_present, blocker_anarch, expected) in [
        (false, true, false),
        (true, false, false),
        (true, true, true),
    ] {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(
            SeatId(1),
            if blocker_anarch {
                find_card("\"Coach\" Tyrone Soros")
            } else {
                find_card("Larissa Moreira")
            },
            4,
            false,
        );
        if baron_present {
            let baron = e.add_minion(SeatId(1), find_card("Benedito, a Lanterna"), 4, false);
            e.state.minions[baron.index()].locked = true;
        }
        e.state.seats[1]
            .hand
            .push(find_library("Organized Resistance"));
        e.state.seats[1].library.push(find_library("Blood Doll"));
        run_to_block(&mut e, a, ActionKind::Hunt);
        assert_eq!(
            e.block_can_reach(SeatId(1), b),
            expected,
            "baron={baron_present} anarch={blocker_anarch}"
        );
    }

    // 2. Second Tradition: Domain (Prince/Justicar) and Sense the Savage Way
    //    (cap >= 7) do not count for 6-cap Primogen Larissa Moreira, but do
    //    for 7-cap Prince Nikolaus Vermeulen.
    for card_name in ["Second Tradition: Domain", "Sense the Savage Way"] {
        for (vamp_name, expected) in [("Larissa Moreira", false), ("Nikolaus Vermeulen", true)] {
            let mut e = Engine::bare(2);
            let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
            e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
            let b = e.add_minion(SeatId(1), find_card(vamp_name), 4, false);
            e.state.seats[1].hand.push(find_library(card_name));
            e.state.seats[1].library.push(find_library("Blood Doll"));
            run_to_block(&mut e, a, ActionKind::Hunt);
            assert_eq!(
                e.block_can_reach(SeatId(1), b),
                expected,
                "{card_name} with {vamp_name}"
            );
        }
    }

    // 3. The Warrens requires Nosferatu, DirectedAtYou, and 1 blood.
    for (clan, blood, expected) in [
        ("Brujah", 2, false),
        ("Nosferatu", 0, false),
        ("Nosferatu", 1, true),
    ] {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.state.minions[a.index()]
            .timed
            .push((Lasting::Stealth(1), Expiry::EndOfTurn, SeatId(0)));
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), plain(clan, 0), blood, false);
        e.state.seats[1].hand.push(find_library("Warrens, The"));
        e.state.seats[1].library.push(find_library("Blood Doll"));
        run_to_block(&mut e, a, ActionKind::Bleed);
        assert_eq!(
            e.block_can_reach(SeatId(1), b),
            expected,
            "The Warrens clan={clan} blood={blood}"
        );
    }

    // 4. Form of the Bat: [pro] is an ActingMinion action modifier (never
    //    reaches for a blocker), while [PRO] is an intercept reaction;
    //    Suppressing Fire is OtherOwnMinion (acting seat only).
    for (levels, expected) in [(vec!["pro"], false), (vec!["pro", "pro"], true)] {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), find_card("Larissa Moreira"), 4, false);
        e.state.minions[b.index()].gained_levels = levels.clone();
        e.state.seats[1].hand.push(find_library("Form of the Bat"));
        e.state.seats[1].library.push(find_library("Blood Doll"));
        run_to_block(&mut e, a, ActionKind::Hunt);
        assert_eq!(
            e.block_can_reach(SeatId(1), b),
            expected,
            "Form of the Bat {levels:?}"
        );
    }
    {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), find_card("Larissa Moreira"), 4, false);
        e.state.seats[1].hand.push(find_library("Suppressing Fire"));
        e.state.seats[1].library.push(find_library("Blood Doll"));
        run_to_block(&mut e, a, ActionKind::Hunt);
        assert!(!e.block_can_reach(SeatId(1), b));
    }

    // 5. Veiled Sight requires ActorAttempting + ActorVampire: an ally
    //    blocker cannot rely on a friendly [chi] vampire's Veiled Sight,
    //    while the [chi] vampire itself reaches +1 stealth.
    {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let ally = e.add_ally(SeatId(1), find_library("Nephandus"));
        let chi_vamp = e.add_minion(SeatId(1), plain("Ravnos", 0), 4, false);
        e.state.minions[chi_vamp.index()].gained_levels = vec!["chi"];
        e.state.seats[1].hand.push(find_library("Veiled Sight"));
        run_to_block(&mut e, a, ActionKind::Hunt);
        assert!(!e.block_can_reach(SeatId(1), ally));
        assert!(e.block_can_reach(SeatId(1), chi_vamp));
    }

    // 6. Sense the Sin [dai]: conditional +1 intercept (TargetCorrupted)
    //    counts only when the acting minion is actually corrupted.
    for corrupted in [false, true] {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.state.minions[a.index()]
            .timed
            .push((Lasting::Stealth(1), Expiry::EndOfTurn, SeatId(0)));
        if corrupted {
            e.state.minions[a.index()].corruption.push((SeatId(1), 1));
        }
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), find_card("Larissa Moreira"), 4, false);
        e.state.minions[b.index()].gained_levels = vec!["dai"];
        e.state.seats[1].hand.push(find_library("Sense the Sin"));
        run_to_block(&mut e, a, ActionKind::Hunt);
        assert_eq!(
            e.block_can_reach(SeatId(1), b),
            corrupted,
            "Sense the Sin corrupted={corrupted}"
        );
    }
}

/// `Engine::block_can_reach_known` excludes speculative third-party hidden-hand
/// stealth strips while keeping own-hand strips, in-play strips/intercept
/// (including third-party in-play abilities and face-up stored cards), and
/// `legal_view` equivalence, while `Engine::block_can_reach` stays compatible
/// with pre-`rules-qa 73.8` replay.
#[test]
fn block_can_reach_known_excludes_speculative_third_party_hidden_hands() {
    let to_block = |e: &mut Engine, actor: zvtes::ids::MinionId| {
        let hunt = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Hunt,
            target: None,
        };
        for _ in 0..40 {
            let Step::Decision(req) = e.run() else {
                panic!("game ended early");
            };
            if req.window == WindowLabel::ActionBlock && req.seat == SeatId(1) {
                return;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == hunt)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        }
        panic!("never reached ActionBlock for SeatId(1)");
    };

    // 1. Third-party hidden hand with [obf][pre] vampire: full block_can_reach
    //    is true (replay-compatible), block_can_reach_known is false.
    {
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        let tp = e.add_minion(SeatId(2), plain("Ravnos", 0), 4, false);
        e.state.minions[tp.index()].gained_levels = vec!["obf", "pre"];
        e.state.seats[2].hand.push(find_library("Night Terrors"));
        to_block(&mut e, a);
        assert!(e.block_can_reach(SeatId(1), b));
        assert!(!e.block_can_reach_known(SeatId(1), b));
        let mut view = e.clone();
        view.state = e.state.legal_view(SeatId(1));
        assert!(!view.block_can_reach_known(SeatId(1), b));
    }

    // 2. Own hand holding Night Terrors with own [obf][pre] vampire: both true.
    {
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        let helper = e.add_minion(SeatId(1), plain("Ravnos", 0), 4, false);
        e.state.minions[helper.index()].gained_levels = vec!["obf", "pre"];
        e.state.seats[1].hand.push(find_library("Night Terrors"));
        to_block(&mut e, a);
        assert!(e.block_can_reach(SeatId(1), b));
        assert!(e.block_can_reach_known(SeatId(1), b));
    }

    // 3. Third-party in-play Draba on acting minion and third-party in-play
    //    Maris Streck with blood: both true.
    {
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        let draba = zvtes::state::CardInPlay::new(find_library("Draba"), SeatId(2), Some(a), 0);
        e.state.cards.push(draba);
        to_block(&mut e, a);
        assert!(e.block_can_reach(SeatId(1), b));
        assert!(e.block_can_reach_known(SeatId(1), b));
    }
    {
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        e.add_minion(SeatId(2), find_card("Maris Streck"), 2, false);
        to_block(&mut e, a);
        assert!(e.block_can_reach(SeatId(1), b));
        assert!(e.block_can_reach_known(SeatId(1), b));
    }

    // 4. Third-party face-up stored Night Terrors (Erciyes Fragments): in-play
    //    and identical under legal_view.
    {
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        let tp = e.add_minion(SeatId(2), plain("Ravnos", 0), 4, false);
        e.state.minions[tp.index()].gained_levels = vec!["obf", "pre"];
        let mut erciyes = zvtes::state::CardInPlay::new(
            find_library("Erciyes Fragments, The"),
            SeatId(2),
            None,
            0,
        );
        erciyes.stored.push(find_library("Night Terrors"));
        e.state.cards.push(erciyes);
        to_block(&mut e, a);
        assert!(e.block_can_reach(SeatId(1), b));
        assert!(e.block_can_reach_known(SeatId(1), b));
        let mut view = e.clone();
        view.state = e.state.legal_view(SeatId(1));
        assert!(view.block_can_reach_known(SeatId(1), b));
    }
}

/// `intercept_reachable` routes in-play card, printed vampire, and
/// blood-for-intercept grantor abilities through `ability_gate_at` and
/// `ability_targets_at` without cloning `ActionCtx`.
#[test]
fn intercept_reachable_routes_abilities_through_shared_gates() {
    let to_stealth_block = |e: &mut Engine, a: zvtes::ids::MinionId| {
        e.state.minions[a.index()]
            .timed
            .push((Lasting::Stealth(1), Expiry::EndOfTurn, SeatId(0)));
        loop {
            let Step::Decision(req) = e.run() else {
                panic!("game ended before ActionBlock");
            };
            if req.window == WindowLabel::ActionBlock {
                return;
            }
            let idx = req
                .options
                .iter()
                .position(|o| {
                    matches!(
                        o,
                        Choice::TakeAction {
                            minion,
                            action: ActionKind::Bleed,
                            ..
                        } if *minion == a
                    )
                })
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(idx);
        }
    };

    // 1. Equipment ability (Bowl of Convergence): requires AUS, blood >= 1,
    //    and is blocked when the bearer's equipment is barred.
    for (aus, blood, barred, expected) in [
        (true, 1, false, true),
        (false, 1, false, false),
        (true, 0, false, false),
        (true, 1, true, false),
    ] {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), plain("Ventrue", 0), blood, false);
        if aus {
            e.state.minions[b.index()].gained_levels = vec!["aus", "aus"];
        }
        e.state.cards.push(zvtes::state::CardInPlay::new(
            find_library("Bowl of Convergence"),
            SeatId(1),
            Some(b),
            0,
        ));
        if barred {
            e.state.equipment_barred.push(b);
        }
        to_stealth_block(&mut e, a);
        assert_eq!(
            e.block_can_reach(SeatId(1), b),
            expected,
            "Bowl of Convergence aus={aus} blood={blood} barred={barred}"
        );
    }

    // 2. Grantor target filter and lock gate (Marciana Giovanni): non-Sabbat
    //    vampire with blood reaches +1 while Marciana is unlocked; a Sabbat
    //    vampire or a locked Marciana does not qualify.
    let sabbat_vamp = zvtes::crypt::CRYPT
        .iter()
        .enumerate()
        .position(|(i, c)| {
            c.sect == Some(zvtes::crypt::Sect::Sabbat) && zvtes::cards::vampire(i as u16).is_none()
        })
        .expect("textless Sabbat vampire") as u16;
    for (vamp_card, sabbat, locked, expected) in [
        (plain("Ventrue", 0), false, false, true),
        (plain("Ventrue", 0), false, true, false),
        (sabbat_vamp, true, false, false),
    ] {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), vamp_card, 2, false);
        assert_eq!(
            e.state.sect_of(b) == Some(zvtes::crypt::Sect::Sabbat),
            sabbat
        );
        let marciana = e.add_minion(
            SeatId(1),
            find_card("Marciana Giovanni, Investigator"),
            2,
            false,
        );
        e.state.minions[marciana.index()].locked = locked;
        to_stealth_block(&mut e, a);
        assert_eq!(
            e.block_can_reach(SeatId(1), b),
            expected,
            "Marciana grantor sabbat={sabbat} locked={locked}"
        );
    }

    // 3. Printed vampire ability (Maris Streck): respects HostBloodAtLeast(1)
    //    via shared `ability_gate_at` (and works while locked).
    for (blood, locked, expected) in [(1, false, true), (1, true, true), (0, false, false)] {
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let b = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        let maris = e.add_minion(SeatId(2), find_card("Maris Streck"), blood, false);
        e.state.minions[maris.index()].locked = locked;
        to_stealth_block(&mut e, a);
        assert_eq!(
            e.block_can_reach(SeatId(1), b),
            expected,
            "Maris Streck blood={blood} locked={locked}"
        );
    }
}

/// Between minion-phase actions on another Methuselah's turn (ANK 20210608;
/// spec §2.1.3), Smart Pass pauses non-active seats for `NoActionUnderway`
/// abilities (`Heidelberg Castle, Germany`) and active-minion locks (`The
/// Louvre, Paris`) while the active seat still has a ready unlocked minion,
/// and auto-passes siblings (`Dreams of the Sphinx`, `The Coven`), active's
/// own between-actions impulse, and when active has no unlocked minion left.
#[test]
fn between_actions_phase_impulse_smart_pass_for_heidelberg_louvre_and_siblings() {
    // 1. Active seat 0 bleeds with v1 while Toreador v2 stays ready unlocked.
    //    Seat 0's own Dreams auto-passes at PhaseImpulse; seat 1's Heidelberg
    //    Castle and Louvre(v2) are Relevant, while Dreams and Coven stay
    //    OutOfMomentAnyTime.
    {
        let mut e = Engine::bare(2);
        let v1 = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let v2 = e.add_minion(SeatId(0), find_card("Diana Iadanza"), 4, false);
        let b1 = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        let _b2 = e.add_minion(SeatId(1), plain("Ventrue", 1), 2, false);
        let dreams0 = in_play(&mut e, 0, "Dreams of the Sphinx", None);
        let castle = in_play(&mut e, 1, "Heidelberg Castle, Germany", None);
        let louvre = in_play(&mut e, 1, "Louvre, Paris, The", None);
        let coven = in_play(&mut e, 1, "Coven, The", None);
        pick(&mut e, bleed(v1));
        // Active seat 0's between-actions PhaseImpulse auto-passes.
        let req0 = until(&mut e, SeatId(0), WindowLabel::PhaseImpulse);
        assert!(e.is_between_actions());
        let d0_idx = req0
            .options
            .iter()
            .position(|o| matches!(o, Choice::UseAbility { source: AbilitySource::Card(c), .. } if *c == dreams0))
            .expect("seat 0 Dreams offered");
        let pass0 = req0
            .options
            .iter()
            .position(|o| *o == Choice::Pass)
            .unwrap();
        assert_eq!(
            e.classify_option(&req0, d0_idx),
            OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
        );
        assert_eq!(e.smart_filter(&req0), SmartDecision::AutoTake(pass0));
        e.choose(pass0);
        // Non-active seat 1's between-actions PhaseImpulse pauses for
        // Heidelberg Castle and Louvre(v2), not Coven.
        let req1 = expect(&mut e, SeatId(1), WindowLabel::PhaseImpulse);
        assert!(e.is_between_actions());
        let castle_idx = req1
            .options
            .iter()
            .position(|o| {
                *o == Choice::UseAbility {
                    source: AbilitySource::Card(castle),
                    ability: 0,
                    actor: None,
                    target: Target::Minion(b1),
                }
            })
            .expect("Heidelberg Castle offered");
        let louvre_idx = req1
            .options
            .iter()
            .position(|o| {
                *o == Choice::UseAbility {
                    source: AbilitySource::Card(louvre),
                    ability: 0,
                    actor: None,
                    target: Target::Minion(v2),
                }
            })
            .expect("Louvre targeting active unlocked Toreador offered");
        let coven_idx = req1
            .options
            .iter()
            .position(|o| matches!(o, Choice::UseAbility { source: AbilitySource::Card(c), .. } if *c == coven))
            .expect("Coven offered");
        assert_eq!(
            e.classify_option(&req1, castle_idx),
            OptionRelevance::Relevant
        );
        assert_eq!(
            e.classify_option(&req1, louvre_idx),
            OptionRelevance::Relevant
        );
        assert_eq!(
            e.classify_option(&req1, coven_idx),
            OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
        );
        assert!(matches!(e.smart_filter(&req1), SmartDecision::Ask(_)));
    }

    // 2. When active seat 0 has no ready unlocked minion left after Action 1,
    //    seat 1's Heidelberg Castle stays OutOfMomentAnyTime (auto-passes).
    {
        let mut e = Engine::bare(2);
        let v1 = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let b1 = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        let _b2 = e.add_minion(SeatId(1), plain("Ventrue", 1), 2, false);
        let castle = in_play(&mut e, 1, "Heidelberg Castle, Germany", None);
        pick(&mut e, bleed(v1));
        let req = until(&mut e, SeatId(1), WindowLabel::PhaseImpulse);
        let castle_idx = req
            .options
            .iter()
            .position(|o| {
                *o == Choice::UseAbility {
                    source: AbilitySource::Card(castle),
                    ability: 0,
                    actor: None,
                    target: Target::Minion(b1),
                }
            })
            .expect("Heidelberg Castle offered");
        let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
        assert_eq!(
            e.classify_option(&req, castle_idx),
            OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
        );
        assert_eq!(e.smart_filter(&req), SmartDecision::AutoTake(pass));
    }
}
