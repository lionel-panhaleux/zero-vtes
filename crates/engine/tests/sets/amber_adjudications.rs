//! Boundary tests for Batch 131 owner-adjudicated amber rulings and latent
//! engine bugs surfaced during the Stage 1 rulings/untested triage.

use zvtes::cards::{AbilitySource, Target};
use zvtes::crypt::{Title, CRYPT};
use zvtes::decision::{ActionKind, Choice, WindowLabel, Zone};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::{find_library, CardId, UncontrolledSlot};

use crate::common;
use common::*;

fn game(n: usize) -> Engine {
    let mut e = Engine::bare(n);
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    e.state.turn = 4;
    e
}

#[track_caller]
fn textless(f: impl Fn(&zvtes::crypt::CryptCard) -> bool, nth: usize) -> u16 {
    fixture_vampire(|c| f(c) && c.title == Title::None, nth)
}

#[track_caller]
fn of_clan(clan: &str, nth: usize) -> u16 {
    textless(|c| c.clan == clan, nth)
}

#[track_caller]
fn find_card(name: &str) -> u16 {
    CRYPT
        .iter()
        .position(|c| c.name == name && !c.adv)
        .unwrap_or_else(|| panic!("no {name}")) as u16
}

#[track_caller]
fn find_adv(name: &str) -> u16 {
    CRYPT
        .iter()
        .position(|c| c.name == name && c.adv)
        .unwrap_or_else(|| panic!("no adv {name}")) as u16
}

fn use_at(card: CardId, ability: u8, actor: Option<MinionId>, target: Target) -> Choice {
    Choice::UseAbility {
        source: AbilitySource::Card(card),
        ability,
        actor,
        target,
    }
}

fn play_at(card: u8, mode: u8, actor: MinionId, target: Target) -> Choice {
    Choice::Play {
        card,
        mode,
        actor: Some(actor),
        target,
    }
}

fn ash_has(e: &Engine, seat: usize, name: &str) -> bool {
    e.state.seats[seat].ash.contains(&find_library(name))
}

fn library(e: &mut Engine, seat: usize, cards: &[&str]) {
    e.state.seats[seat].library = cards
        .iter()
        .map(|n| find_library(n))
        .collect::<Vec<_>>()
        .into();
}

fn placed(e: &Engine, name: &str, host: MinionId) -> Vec<CardId> {
    let card = find_library(name);
    e.state
        .cards
        .iter()
        .enumerate()
        .filter(|(_, c)| c.card == card && c.in_play && !c.effect_only && c.host == Some(host))
        .map(|(i, _)| CardId(i as u32))
        .collect()
}

fn duel(a_discs: &[&'static str], x_discs: &[&'static str]) -> (Engine, MinionId, MinionId) {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), textless(|c| c.capacity >= 6, 0), 6, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    let x = e.add_minion(SeatId(1), textless(|c| c.capacity >= 6, 2), 6, false);
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 3), 4, false);
    e.state.minions[a.index()].gained_levels = a_discs.to_vec();
    e.state.minions[x.index()].gained_levels = x_discs.to_vec();
    (e, a, x)
}

fn fight(e: &mut Engine, a: MinionId, x: MinionId) {
    pick(e, bleed(a));
    let req = offering(e, Choice::DeclareBlock { minion: x });
    e.choose(index_of(&req, Choice::DeclareBlock { minion: x }));
}

// ---- Batch 131: Owner-adjudicated amber rulings ----------------------------

/// Children of Osiris: two copies beside Derange still require paying Derange
/// plus only one Osiris copy (1 blood for Osiris total, not 2; owner,
/// rules-qa 131.1).
#[test]
fn children_of_osiris_two_copies_with_derange_needs_one_osiris_plus_derange() {
    let mut e = game(2);
    let m = e.add_minion(SeatId(1), of_clan("Ministry", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    e.state.minions[m.index()].locked = true;
    let one = in_play(&mut e, 0, "Children of Osiris", None);
    let _two = in_play(&mut e, 0, "Children of Osiris", None);
    let derange = in_play(&mut e, 0, "Derange", Some(m));
    let req = until(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    e.choose(index_of(&req, use_at(derange, 0, None, Target::None)));
    let req = expect(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    assert!(
        e.state.minions[m.index()].locked,
        "Children of Osiris still holds after Derange"
    );
    e.choose(index_of(&req, use_at(one, 0, None, Target::Minion(m))));
    request(&mut e);
    assert!(!e.state.minions[m.index()].locked);
    assert_eq!(blood(&e, m), 4 - 3);
}

/// Card rescues take rescue surcharges as well as rescue discounts: free
/// Sense Vitality [val] costs 1 blood to rescue Mitchell, The Headhunter,
/// and 1 blood to rescue an older vampire under Torpid Blood (owner,
/// rules-qa 131.2, revising 124.204).
#[test]
fn sense_vitality_takes_mitchell_and_torpid_blood_rescue_surcharges() {
    // 1. Mitchell, The Headhunter (+1 blood printed Stat::RescueCost).
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), textless(|c| c.capacity >= 5, 0), 5, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    let mitch = e.add_minion(SeatId(0), find_card("Mitchell, The Headhunter"), 0, false);
    e.state.minions[mitch.index()].in_torpor = true;
    e.state.minions[a.index()].gained_levels = vec!["val"];
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 2), 4, true);
    hand(&mut e, 0, &["Sense Vitality"]);
    pick(&mut e, play_at(0, 1, a, Target::Minion(mitch)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[mitch.index()].in_torpor);
    assert_eq!(blood(&e, a), 5 - 1);

    // 2. Torpid Blood (+1 blood when rescuing an older vampire).
    let mut e = game(2);
    let young = e.add_minion(SeatId(0), textless(|c| c.capacity == 4, 0), 4, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    let old = e.add_minion(SeatId(0), textless(|c| c.capacity >= 7, 0), 0, false);
    e.state.minions[old.index()].in_torpor = true;
    e.state.minions[young.index()].gained_levels = vec!["val"];
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 2), 4, true);
    in_play(&mut e, 0, "Torpid Blood", None);
    hand(&mut e, 0, &["Sense Vitality"]);
    pick(&mut e, play_at(0, 1, young, Target::Minion(old)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[old.index()].in_torpor);
    assert_eq!(blood(&e, young), 4 - 1);
}

/// Shepherd's Innocence [ANI]: taking control of a non-equipment/non-retainer
/// card on another Methuselah's vampire keeps it attached there with
/// `card_controller` overridden to the thief (owner, rules-qa 131.3).
#[test]
fn shepherds_innocence_superior_overrides_hosted_card_control() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), textless(|c| c.capacity >= 5, 0), 5, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    let x = e.add_minion(SeatId(1), textless(|c| c.capacity >= 5, 2), 5, false);
    e.state.minions[x.index()].locked = true;
    e.state.minions[a.index()].gained_levels = vec!["ani", "ani"];
    let tier = in_play_mode(&mut e, 1, "Tier of Souls", Some(x), 1);
    hand(&mut e, 0, &["Shepherd's Innocence"]);
    pick(&mut e, play_at(0, 3, a, Target::None));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.cards[tier.index()].host, Some(x));
    assert_eq!(e.state.card_controller(tier), SeatId(0));
}

/// Master cards put in play by another card are played (not in the normal way)
/// and trigger Methuselah-keyed master triggers (Sascha Vykos draw,
/// Troglodytia hand peek; owner, rules-qa 131.4, revising 119.3). Rulebook
/// diablerie's Discipline search (119.4, played by no card) still does not.
#[test]
fn master_put_in_play_by_card_triggers_sascha_vykos_and_troglodytia() {
    let cel = find_library("Celerity");

    // 1. Childe of the Revolution putting a Master: Discipline card on the
    //    new vampire triggers both Sascha Vykos and Troglodytia.
    let mut e = game(2);
    e.notes = Some(Vec::new());
    let a = e.add_minion(
        SeatId(0),
        fixture_vampire(|c| matches!(c.title, Title::Baron(_)) && c.capacity >= 5, 0),
        5,
        false,
    );
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    let sv = e.add_minion(
        SeatId(1),
        find_adv("Sascha Vykos, The Angel of Caine"),
        5,
        false,
    );
    let tr = e.add_minion(SeatId(1), find_card("Troglodytia"), 5, false);
    e.state.minions[sv.index()].locked = true;
    e.state.minions[tr.index()].locked = true;
    hand(
        &mut e,
        0,
        &[
            "Childe of the Revolution",
            "Dodge",
            "Dodge",
            "Dodge",
            "Dodge",
            "Dodge",
            "Dodge",
        ],
    );
    library(&mut e, 0, &["Dodge", "Celerity", "Dodge"]);
    hand(
        &mut e,
        1,
        &[
            "Dodge", "Dodge", "Dodge", "Dodge", "Dodge", "Dodge", "Dodge",
        ],
    );
    library(&mut e, 1, &["Dodge", "Dodge", "Dodge"]);
    pick(&mut e, play_at(0, 0, a, Target::None));
    let req = expect(&mut e, SeatId(0), WindowLabel::LibrarySearch);
    e.choose(index_of(
        &req,
        Choice::TakeFrom {
            zone: Zone::Library,
            card: cel,
        },
    ));
    let req = expect(&mut e, SeatId(1), WindowLabel::Draw);
    assert!(
        req.options.contains(&Choice::DrawLibrary),
        "Sascha Vykos should be offered a draw: {:?}",
        req.options
    );
    e.choose(index_of(&req, Choice::DrawLibrary));
    let looks = noted_looks(&mut e)
        .into_iter()
        .filter(|l| l.viewer == SeatId(1) && l.seat == SeatId(0))
        .count();
    assert!(looks >= 1, "Troglodytia should peek at seat 0's hand");

    // 2. Rulebook diablerie's Discipline search (119.4: played by no card)
    //    must NOT trigger Sascha Vykos.
    let mut e = game(2);
    let young = e.add_minion(SeatId(0), textless(|c| c.capacity <= 4, 0), 4, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    let old = e.add_minion(SeatId(1), textless(|c| c.capacity >= 7, 0), 0, false);
    e.state.minions[old.index()].in_torpor = true;
    let sv2 = e.add_minion(
        SeatId(1),
        find_adv("Sascha Vykos, The Angel of Caine"),
        5,
        false,
    );
    e.state.minions[sv2.index()].locked = true;
    hand(
        &mut e,
        0,
        &[
            "Dodge", "Dodge", "Dodge", "Dodge", "Dodge", "Dodge", "Dodge",
        ],
    );
    library(&mut e, 0, &["Celerity", "Dodge", "Dodge"]);
    hand(
        &mut e,
        1,
        &[
            "Dodge", "Dodge", "Dodge", "Dodge", "Dodge", "Dodge", "Dodge",
        ],
    );
    library(&mut e, 1, &["Dodge", "Dodge", "Dodge"]);
    pick(
        &mut e,
        Choice::TakeAction {
            minion: young,
            action: ActionKind::Diablerie,
            target: Some(old),
        },
    );
    let req = expect(&mut e, SeatId(0), WindowLabel::LibrarySearch);
    e.choose(index_of(
        &req,
        Choice::TakeFrom {
            zone: Zone::Library,
            card: cel,
        },
    ));
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        Choice::DrawLibrary,
    );
}

/// Blood of the Cobra [QUI] (Concealed Weapon style; owner, rules-qa 131.5):
/// Cobra itself can be canceled as played (leaving the named Quietus strike
/// untouched in hand); if Cobra resolves, the chosen strike opens no
/// as-played cancel window.
#[test]
fn blood_of_the_cobra_cancels_outer_only_inner_has_no_cancel_window() {
    let st = find_library("Scorpion's Touch");

    // 1. Direct Intervention cancels Blood of the Cobra: Scorpion's Touch
    //    stays in hand.
    let (mut e, a, x) = duel(&["qui", "qui"], &[]);
    hand(
        &mut e,
        0,
        &["Fake Out", "Blood of the Cobra", "Scorpion's Touch"],
    );
    hand(&mut e, 1, &["Direct Intervention"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, a));
    let req = expect(&mut e, SeatId(0), WindowLabel::PlayTerms);
    e.choose(index_of(&req, Choice::EmployFromHand { card: st, mode: 0 }));
    let req = expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    e.choose(index_of(
        &req,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: None,
            target: Target::None,
        },
    ));
    assert!(
        e.state.seats[0].hand.contains(&st),
        "canceling Cobra leaves Scorpion's Touch in hand"
    );

    // 2. Direct Intervention passes on Cobra: Scorpion's Touch resolves with
    //    NO second CardAsPlayed cancel window.
    let (mut e, a, x) = duel(&["qui", "qui"], &[]);
    hand(
        &mut e,
        0,
        &["Fake Out", "Blood of the Cobra", "Scorpion's Touch"],
    );
    hand(&mut e, 1, &["Direct Intervention"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, a));
    let req = expect(&mut e, SeatId(0), WindowLabel::PlayTerms);
    e.choose(index_of(&req, Choice::EmployFromHand { card: st, mode: 0 }));
    let req = expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    e.choose(index_of(&req, Choice::Pass));
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: None,
            target: Target::None,
        },
    );
    assert_eq!(placed(&e, "Scorpion's Touch", x).len(), 1);
}

// ---- Latent engine bug regressions -----------------------------------------

/// Masquerade Enforcement: bringing a vampire from uncontrolled to controlled
/// via non-influence paths (`ChosenUncontrolledToReady` / Gather) burns 1
/// pool and ousts when pool hits 0 (rules-qa 126.124).
#[test]
fn masquerade_enforcement_ousts_on_non_influence_entry_paths() {
    let mut e = game(3);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 0), 4, false);
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 1), 4, false);
    e.add_minion(SeatId(2), textless(|c| c.capacity >= 4, 2), 4, false);
    in_play(&mut e, 1, "Masquerade Enforcement", None);
    let gangrel = textless(|c| c.clan == "Gangrel" && c.capacity >= 4, 0);
    e.state.seats[0].uncontrolled.push(UncontrolledSlot {
        card: gangrel,
        copy: Default::default(),
        counters: 0,
        banished: None,
    });
    let gather = in_play(&mut e, 0, "Gather", None);
    e.state.cards[gather.index()].chosen_crypt = Some(gangrel);
    e.state.seats[0].pool = 1;
    let req = until(&mut e, SeatId(0), WindowLabel::InfluenceTransfers);
    e.choose(index_of(&req, use_at(gather, 0, None, Target::None)));
    request(&mut e);
    assert!(
        e.state.seats[0].ousted,
        "seat 0 should be ousted when Masquerade Enforcement drops pool to 0 via Gather"
    );
}

/// Resilient Mind: immunity to a combat card also blocks non-damage strikes
/// (Coma's Torpor, Tongue of the Serpent's StealBlood, Autonomic Mastery's
/// BurnEquipment; rules-qa 126.157).
#[test]
fn resilient_mind_blocks_non_damage_strikes() {
    // 1. Coma [dem] (StrikeKind::Torpor with skip_unlock).
    let (mut e, a, x) = duel(&["dem"], &[]);
    let rm = in_play(&mut e, 1, "Resilient Mind", Some(x));
    hand(&mut e, 0, &["Coma"]);
    zvtes::copies::number_unnumbered(&mut e);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    let req = expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    e.choose(index_of(&req, use_at(rm, 0, None, Target::None)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(
        !e.state.minions[x.index()].in_torpor,
        "Coma must not torpor immune vampire"
    );
    assert!(!e.state.minions[x.index()].skip_unlock);
    assert_eq!(blood(&e, x), 5, "Resilient Mind burned 1 blood");

    // 2. Tongue of the Serpent [ser] (StrikeKind::StealBlood).
    let (mut e, a, x) = duel(&["ser"], &[]);
    let rm = in_play(&mut e, 1, "Resilient Mind", Some(x));
    hand(&mut e, 0, &["Tongue of the Serpent"]);
    zvtes::copies::number_unnumbered(&mut e);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    let req = expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    e.choose(index_of(&req, use_at(rm, 0, None, Target::None)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(
        blood(&e, x),
        5,
        "Tongue of the Serpent must steal 0 from immune vampire (only Resilient Mind's 1 blood)"
    );

    // 3. Autonomic Mastery [dom] (StrikeKind::BurnEquipment on a retainer).
    let (mut e, a, x) = duel(&["dom"], &[]);
    let rm = in_play(&mut e, 1, "Resilient Mind", Some(x));
    let ret = in_play(&mut e, 1, "Raven Spy", Some(x));
    hand(&mut e, 0, &["Autonomic Mastery"]);
    zvtes::copies::number_unnumbered(&mut e);
    fight(&mut e, a, x);
    pick_when(&mut e, play_at(0, 1, a, Target::Card(ret)));
    let req = expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    e.choose(index_of(&req, use_at(rm, 0, None, Target::None)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(
        e.state.cards[ret.index()].present(),
        "Autonomic Mastery must not burn retainer of immune vampire"
    );
    assert_eq!(blood(&e, x), 5, "Resilient Mind burned 1 blood");
}

/// Blood of the Cobra [QUI] enforces the named strike's play limit and
/// forwards announced cost reductions (Dagon's Call `Limit::PerCombat` and
/// The Shard, London for a 0-blood vampire; rules-qa 41.13, 119.2, 131.5).
#[test]
fn blood_of_the_cobra_records_inner_limit_and_spends_announced_reduction() {
    let dagon = find_library("Dagon's Call");

    // 1. Dagon's Call played through Cobra [QUI] uses its PerCombat limit:
    //    pressing into round 2 does not offer a second Dagon's Call.
    let (mut e, a, x) = duel(&["qui", "qui", "aus"], &[]);
    hand(
        &mut e,
        0,
        &[
            "Blood of the Cobra",
            "Dagon's Call",
            "Dagon's Call",
            "Telepathic Tracking",
            "Dodge",
        ],
    );
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    let req = expect(&mut e, SeatId(0), WindowLabel::PlayTerms);
    e.choose(index_of(
        &req,
        Choice::EmployFromHand {
            card: dagon,
            mode: 0,
        },
    ));
    // Press to continue with Telepathic Tracking [aus].
    let req = until(&mut e, SeatId(0), WindowLabel::CombatPress);
    let track_idx = e.state.seats[0]
        .hand
        .iter()
        .position(|&c| c == find_library("Telepathic Tracking"))
        .expect("Telepathic Tracking in hand") as u8;
    e.choose(index_of(&req, play(track_idx, 0, a)));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    let dagon_idx = e.state.seats[0]
        .hand
        .iter()
        .position(|&c| c == dagon)
        .expect("second Dagon's Call in hand") as u8;
    assert!(
        !req.options
            .iter()
            .any(|o| matches!(o, Choice::Play { card, .. } if *card == dagon_idx)),
        "second Dagon's Call must be barred by PerCombat limit: {:?}",
        req.options
    );

    // 2. 0-blood vampire (blocking, so not forced to hunt) with The Shard,
    //    London + Edge in play: naming 1-blood Dagon's Call via Cobra [QUI]
    //    cannot pass cost terms — locking The Shard is the sole legal choice
    //    (auto-applied by single-option elision), locking it and playing
    //    Dagon's Call.
    let (mut e, a, x) = duel(&["qui", "qui"], &[]);
    e.state.active = SeatId(1);
    e.state.minions[a.index()].blood = 0;
    e.state.seats[0].has_edge = true;
    let shard = in_play(&mut e, 0, "Shard, London, The", None);
    hand(&mut e, 0, &["Blood of the Cobra", "Dagon's Call"]);
    pick(&mut e, bleed(x));
    let req = offering(&mut e, Choice::DeclareBlock { minion: a });
    e.choose(index_of(&req, Choice::DeclareBlock { minion: a }));
    pick_when(&mut e, play(0, 1, a));
    let req = expect(&mut e, SeatId(0), WindowLabel::PlayTerms);
    e.choose(index_of(
        &req,
        Choice::EmployFromHand {
            card: dagon,
            mode: 0,
        },
    ));
    // If Pass were illegally offered on the 0-blood vampire, PlayTerms would
    // open here with 2 options instead of auto-locking The Shard.
    let req = expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
    let _ = req;
    assert!(
        e.state.cards[shard.index()].locked,
        "The Shard, London must be locked paying Dagon's Call"
    );
    assert!(
        ash_has(&e, 0, "Dagon's Call"),
        "Dagon's Call must have resolved"
    );

    // 3. Vampire with blood + The Shard, London + Edge: PlayTerms offers both
    //    Pass and locking The Shard for the named Dagon's Call.
    let (mut e, a, x) = duel(&["qui", "qui"], &[]);
    e.state.seats[0].has_edge = true;
    let shard = in_play(&mut e, 0, "Shard, London, The", None);
    hand(&mut e, 0, &["Blood of the Cobra", "Dagon's Call"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    let req = expect(&mut e, SeatId(0), WindowLabel::PlayTerms);
    e.choose(index_of(
        &req,
        Choice::EmployFromHand {
            card: dagon,
            mode: 0,
        },
    ));
    let req = expect(&mut e, SeatId(0), WindowLabel::PlayTerms);
    assert!(req.options.contains(&Choice::Pass));
    e.choose(index_of(&req, Choice::ResolveRider { card: shard.0 }));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.cards[shard.index()].locked);
    assert_eq!(
        blood(&e, a),
        6 - 1,
        "only x's 1 hand damage, Dagon's Call free via Shard"
    );
}

/// Goblinism [MYT] putting a Master: Haven from hand onto the vampire triggers
/// Sascha Vykos (ADV)'s draw (`put_found_on`; owner, rules-qa 131.4).
#[test]
fn goblinism_haven_put_in_play_triggers_sascha_vykos() {
    let haven = find_library("Secure Haven");
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), textless(|c| c.capacity >= 5, 0), 5, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["myt", "myt"];
    let sv = e.add_minion(
        SeatId(1),
        find_adv("Sascha Vykos, The Angel of Caine"),
        5,
        false,
    );
    e.state.minions[sv.index()].locked = true;
    hand(
        &mut e,
        0,
        &[
            "Goblinism",
            "Dodge",
            "Dodge",
            "Dodge",
            "Dodge",
            "Dodge",
            "Dodge",
        ],
    );
    library(&mut e, 0, &["Dodge", "Secure Haven", "Dodge"]);
    hand(
        &mut e,
        1,
        &[
            "Dodge", "Dodge", "Dodge", "Dodge", "Dodge", "Dodge", "Dodge",
        ],
    );
    library(&mut e, 1, &["Dodge", "Dodge", "Dodge"]);
    pick(&mut e, play_at(0, 2, a, Target::None));
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    e.choose(index_of(&req, Choice::FindCard(haven)));
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    e.choose(index_of(&req, Choice::FindCard(haven)));
    let req = expect(&mut e, SeatId(1), WindowLabel::Draw);
    assert!(
        req.options.contains(&Choice::DrawLibrary),
        "Sascha Vykos should be offered a draw for Goblinism's haven: {:?}",
        req.options
    );
}

/// Righteous Aura burns before its vampire leaves the ready region into a
/// contest ([ANK 20180511-1], rules-qa 80.20).
#[test]
fn righteous_aura_burns_when_vampire_enters_contest() {
    let mut e = game(2);
    let v_card = textless(|c| c.capacity == 4, 0);
    let v0 = e.add_minion(SeatId(0), v_card, 4, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 2), 4, false);
    let aura = in_play(&mut e, 0, "Righteous Aura", Some(v0));
    e.state.cards[aura.index()].by = Some(v0);
    e.state.seats[1].uncontrolled.push(UncontrolledSlot {
        card: v_card,
        copy: Default::default(),
        counters: 3,
        banished: None,
    });
    let req = until(&mut e, SeatId(1), WindowLabel::InfluenceTransfers);
    e.choose(index_of(&req, Choice::Transfer { slot: 0 }));
    let req = expect(&mut e, SeatId(1), WindowLabel::InfluenceTransfers);
    e.choose(index_of(&req, Choice::InfluenceOut { slot: 0 }));
    request(&mut e);
    assert!(e.state.minions[v0.index()].contested);
    assert!(
        !e.state.cards[aura.index()].in_play,
        "Righteous Aura must burn when its vampire leaves ready into a contest"
    );
    assert!(ash_has(&e, 0, "Righteous Aura"));
}

/// Visit from the Capuchin burning its last counter on a replacement must
/// not count as a drawn replacement for Infernal Pursuit [CEL] (rules-qa 8.3).
#[test]
fn visit_from_the_capuchin_last_counter_grants_no_infernal_pursuit_draw() {
    let (mut e, a, x) = duel(&["cel", "cel"], &[]);
    let visit = in_play(&mut e, 0, "Visit from the Capuchin", None);
    e.state.cards[visit.index()].counters = 1;
    // Full hand (7 + 1 from Visit's counter) so initial draw-up does not drain
    // the library before Infernal Pursuit is played.
    hand(
        &mut e,
        0,
        &[
            "Infernal Pursuit",
            "Minion Tap",
            "Minion Tap",
            "Minion Tap",
            "Minion Tap",
            "Minion Tap",
            "Minion Tap",
            "Minion Tap",
        ],
    );
    library(&mut e, 0, &["Dodge", "Dodge", "Dodge", "Dodge", "Dodge"]);
    let lib_before = e.state.seats[0].library.len();
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    request(&mut e);
    assert!(
        !e.state.cards[visit.index()].in_play,
        "Visit burned at 0 counters"
    );
    assert_eq!(
        e.state.seats[0].library.len(),
        lib_before,
        "Infernal Pursuit must not draw extra cards when Visit took the replacement"
    );
}

/// Steely Tenacity (RetakeFromAsh) + Development (research_holds) released
/// together at MinionPhaseEnd under The Meddling of Semsith: Development's
/// ReplaceFromResearch must still be offered after RetakeFromAsh (rules-qa
/// 106.14, 73.1).
#[test]
fn steely_tenacity_retake_preserves_development_research_hold() {
    let mut e = game(2);
    let hagar = e.add_minion(SeatId(0), find_card("Hagar Stone"), 5, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 5, 0), 5, false);
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 2), 4, true);
    e.state.minions[hagar.index()].sect_override = Some(zvtes::crypt::Sect::Anarch);
    e.state.minions[hagar.index()].gained_levels = vec!["dom"];
    let meddling = in_play(&mut e, 1, "Meddling of Semsith, The", None);
    e.state.cards[meddling.index()].against = zvtes::ids::SeatSet::single(SeatId(0));
    let res_card = find_library("Dodge");
    e.state.seats[0].research.put(res_card, Default::default());
    hand(
        &mut e,
        0,
        &[
            "Development",
            "Steely Tenacity",
            "Minion Tap",
            "Minion Tap",
            "Minion Tap",
            "Minion Tap",
            "Minion Tap",
        ],
    );
    library(
        &mut e,
        0,
        &["Wake with Evening's Freshness", "Minion Tap", "Minion Tap"],
    );
    // Master phase: play Development while Hagar Stone is unlocked -> held at
    // WhileUnlocked with research_holds.
    e.at_master_phase();
    pick(&mut e, master_play(0));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    // Minion phase: Hagar Stone plays Steely Tenacity (mode 2, Anarch bleed):
    // locking Hagar moves Development's hold to MinionPhaseEnd (Meddling), and
    // Steely Tenacity's EndOfAction retake also moves to MinionPhaseEnd.
    pick(&mut e, play(0, 2, hagar));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    pick(&mut e, Choice::Pass);
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    e.choose(index_of(&req, Choice::DrawLibrary));
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert!(
        req.options.contains(&Choice::FindCard(res_card)),
        "Development's ReplaceFromResearch must survive RetakeFromAsh: {:?}",
        req.options
    );
}

/// Cairo Int'l Airport: if the original prey is ousted mid-action, the action
/// must fizzle rather than retargeting to the new prey's uncontrolled region
/// (rules-qa 126.40).
#[test]
fn cairo_intl_airport_fizzles_when_prey_ousted_mid_action() {
    let mut e = game(3);
    let a = e.add_minion(SeatId(0), textless(|c| c.capacity >= 5, 0), 5, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 2), 4, true);
    e.add_minion(SeatId(2), textless(|c| c.capacity >= 4, 3), 4, true);
    let cairo = in_play(&mut e, 0, "Cairo Int'l Airport", None);
    let same_vamp = textless(|c| c.capacity == 5, 4);
    let other_vamp = textless(|c| c.capacity == 5, 5);
    e.state.seats[1].uncontrolled.push(UncontrolledSlot {
        card: same_vamp,
        copy: Default::default(),
        counters: 3,
        banished: None,
    });
    e.state.seats[1].uncontrolled.push(UncontrolledSlot {
        card: other_vamp,
        copy: Default::default(),
        counters: 3,
        banished: None,
    });
    e.state.seats[2].uncontrolled.push(UncontrolledSlot {
        card: same_vamp,
        copy: Default::default(),
        counters: 3,
        banished: None,
    });
    e.state.seats[1].pool = 1;
    hand(&mut e, 0, &["Daring the Dawn"]);
    hand(&mut e, 1, &["Direct Intervention"]);
    e.state.minions[a.index()].gained_levels = vec!["for"];
    let req = request(&mut e);
    let opt = req
        .options
        .iter()
        .find(|o| {
            matches!(
                o,
                Choice::UseAbility {
                    source: AbilitySource::Card(c),
                    target: Target::Seat(s),
                    ..
                } if *c == cairo && *s == SeatId(1)
            )
        })
        .copied()
        .expect("Cairo Int'l Airport ability");
    e.choose(index_of(&req, opt));
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    e.choose(index_of(&req, Choice::Slot(0)));
    pick_when(&mut e, play(0, 0, a));
    let req = expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    e.choose(index_of(
        &req,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: None,
            target: Target::None,
        },
    ));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(
        e.state.seats[1].ousted,
        "seat 1 ousted itself paying Direct Intervention"
    );
    assert_eq!(
        e.state.seats[2].uncontrolled[0].counters, 3,
        "Cairo Int'l Airport must fizzle, not burn blood from the new prey's uncontrolled slot"
    );
}
