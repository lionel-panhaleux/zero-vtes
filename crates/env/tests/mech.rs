//! Mechanical feature table (`zvtes_env::mech`) and `V5` observation additions
//! (`Minion::path`, dedicated `Choice::FollowPath` kind).

use zvtes::crypt::CRYPT;
use zvtes::decision::{Choice, DecisionRequest, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::SeatId;
use zvtes::state::{find_card, find_library, SABBAT_PATHS};
use zvtes_env::mech::{
    self, library_ability_mode_id, library_play_mode_id, mode_mech, vocab_mech, vocab_mech_v5,
    MECH_DIM, MECH_DIM_V5, MECH_IS_CRYPT, MECH_IS_LIBRARY,
};
use zvtes_env::obs::{encode, vocab_keys, Version, T_MINION, V_CRYPT, V_HIDDEN, V_LIBRARY};

fn lib_row(name: &str) -> &'static [f32; MECH_DIM_V5] {
    let i = find_library(name) as usize;
    &vocab_mech_v5()[V_LIBRARY as usize + i]
}

fn crypt_row(name: &str) -> &'static [f32; MECH_DIM_V5] {
    let i = find_card(name) as usize;
    &vocab_mech_v5()[V_CRYPT as usize + i]
}

fn lib_row_v6(name: &str) -> &'static [f32; MECH_DIM] {
    let i = find_library(name) as usize;
    &vocab_mech()[V_LIBRARY as usize + i]
}

#[test]
fn table_matches_vocab_and_is_finite() {
    let table = vocab_mech_v5();
    assert_eq!(table.len(), vocab_keys().len());
    assert!(table[0].iter().all(|&x| x == 0.0), "padding row is zero");
    assert!(
        table[V_HIDDEN as usize].iter().all(|&x| x == 0.0),
        "hidden row is zero"
    );
    for (i, row) in table.iter().enumerate() {
        for &x in row {
            assert!(x.is_finite() && x >= 0.0, "vocab_v5 {i}: bad feature {x}");
        }
    }
    let table6 = vocab_mech();
    assert_eq!(table6.len(), vocab_keys().len());
    assert!(
        table6[0].iter().all(|&x| x == 0.0),
        "v6 padding row is zero"
    );
    assert!(
        table6[V_HIDDEN as usize].iter().all(|&x| x == 0.0),
        "v6 hidden row is zero"
    );
    for (i, row) in table6.iter().enumerate() {
        for &x in row {
            assert!(x.is_finite() && x >= 0.0, "vocab_v6 {i}: bad feature {x}");
        }
    }
    let modes = mode_mech();
    assert!(
        modes.len() > 5000,
        "compile-time mode_mech populated: {}",
        modes.len()
    );
    assert!(modes[0].iter().all(|&x| x == 0.0), "mode pad 0 is zero");
    for (i, row) in modes.iter().enumerate() {
        for &x in row {
            assert!(x.is_finite() && x >= 0.0, "mode {i}: bad feature {x}");
        }
    }
}

#[test]
fn canonical_library_cards_expose_mechanics() {
    let govern = lib_row("Govern the Unaligned");
    assert_eq!(govern[MECH_IS_LIBRARY], 1.0);
    assert_eq!(govern[4 + 1], 1.0, "Action card type");
    assert_eq!(govern[44 + 2], 1.0, "superior DOM");
    assert_eq!(govern[80], 1.0, "bleed mechanic");

    let deflection = lib_row("Deflection");
    assert_eq!(deflection[4 + 3], 1.0, "Reaction card type");
    assert_eq!(deflection[83], 1.0, "bounce/reduce bleed");

    let wake = lib_row("Wake with Evening's Freshness");
    assert_eq!(wake[4 + 3], 1.0, "Reaction card type");
    assert_eq!(wake[84], 1.0, "wake/unlock");

    let rush = lib_row("Bum's Rush");
    assert_eq!(rush[4 + 1], 1.0, "Action card type");
    assert_eq!(rush[85], 1.0, "rush/enter combat");

    let majesty = lib_row("Majesty");
    assert_eq!(majesty[4 + 4], 1.0, "Combat card type");
    assert_eq!(majesty[87], 1.0, "strike defense (combat ends)");

    let magnum = lib_row(".44 Magnum");
    assert_eq!(magnum[4 + 7], 1.0, "Equipment card type");
    assert_eq!(magnum[19], 0.5, "pool cost 2 / 4");
    assert_eq!(magnum[42], 1.0, "weapon/gun");
    assert_eq!(magnum[86], 1.0, "strike damage");

    let krc = lib_row("Kine Resources Contested");
    assert_eq!(krc[4 + 5], 1.0, "PoliticalAction card type");
    assert_eq!(krc[89], 1.0, "political");

    let villein = lib_row("Villein");
    assert_eq!(villein[4], 1.0, "Master card type");
    assert_eq!(villein[30], 1.0, "trifle");
    assert_eq!(villein[90], 1.0, "pool econ");

    let ahg = lib_row("Academic Hunting Ground");
    assert_eq!(ahg[29], 1.0, "unique");
    assert_eq!(ahg[41], 1.0, "clan requirement");
    assert_eq!(ahg[43], 1.0, "location/hg");
    assert_eq!(ahg[91], 1.0, "blood/hunt");

    let bike = lib_row("Sport Bike");
    assert_eq!(bike[82], 1.0, "Sport Bike Bearer intercept");
    assert_eq!(bike[94], 1.0, "Sport Bike permanent");

    let raven = lib_row("Raven Spy");
    assert_eq!(raven[82], 1.0, "Raven Spy Bearer intercept");

    let laptop = lib_row("Laptop Computer");
    assert_eq!(laptop[80], 1.0, "Laptop Computer Bearer bleed");

    let elder_lib = lib_row("Elder Library");
    assert_eq!(elder_lib[92], 1.0, "Elder Library HandSize -> tutor/draw");

    let shroud = lib_row("Shroud of Absence");
    assert_eq!(shroud[81], 1.0, "Shroud stealth");
    assert_eq!(shroud[87], 1.0, "Shroud IfBlocks CombatEndsFirstRound");
    assert_eq!(shroud[82], 0.0, "IfBlocks must not set intercept");
    assert_eq!(shroud[94], 0.0, "action modifier is not permanent");

    let obedient = lib_row("Obedient Flesh");
    assert_eq!(obedient[94], 0.0, "ActionLayer is not permanent");

    let seduction = lib_row("Seduction");
    assert_eq!(seduction[81], 1.0, "Seduction CannotBlock -> stealth");
    assert_eq!(seduction[82], 0.0, "Seduction is not intercept");

    let veiled = lib_row("Veiled Sight");
    assert_eq!(veiled[81], 0.0, "Veiled Sight ReduceStealth is not stealth");
    assert_eq!(veiled[82], 1.0, "Veiled Sight ReduceStealth -> intercept");

    let rapid = lib_row("Rapid Healing");
    assert_eq!(rapid[91], 1.0, "LeavesTorpor -> blood/hunt");
    assert_eq!(rapid[93], 0.0, "LeavesTorpor is not removal");

    let sanguine = lib_row("Sanguine Entrapment");
    assert_eq!(sanguine[87], 0.0, "OpposingNoCombatEnds is not defense");
    assert_eq!(sanguine[86], 1.0, "OpposingNoCombatEnds -> combat offense");
}

#[test]
fn canonical_crypt_cards_expose_stats_disciplines_and_path() {
    let stanislava = crypt_row("Stanislava");
    assert_eq!(stanislava[MECH_IS_CRYPT], 1.0);
    assert_eq!(stanislava[16], 1.0, "capacity 11 / 11");
    assert_eq!(stanislava[27], 1.0, "4 votes / 4");
    assert_eq!(stanislava[28], 1.0, "titled");
    assert_eq!(stanislava[32], 1.0, "Camarilla");

    let ariane = crypt_row("Ariane");
    assert_eq!(
        ariane[81], 0.0,
        "Ariane -1 stealth drawback is not +stealth"
    );

    let neserian = crypt_row("Neserian");
    assert_eq!(
        neserian[80], 0.0,
        "Neserian -1 bleed drawback is not +bleed"
    );

    let (idx, card) = CRYPT
        .iter()
        .enumerate()
        .find(|(_, c)| c.path.is_some())
        .expect("pool has Sabbat path vampires");
    let p_idx = SABBAT_PATHS
        .iter()
        .position(|&s| s == card.path.unwrap())
        .unwrap();
    assert_eq!(vocab_mech_v5()[V_CRYPT as usize + idx][37 + p_idx], 1.0);
    assert_eq!(vocab_mech()[V_CRYPT as usize + idx][37 + p_idx], 1.0);
}

#[test]
fn v6_uncollapsed_axes_and_strict_mode_isolation() {
    // Bounce vs bleed reduction and continuous bleed magnitude.
    let defl = lib_row_v6("Deflection");
    assert_eq!(defl[mech::M_BOUNCE], 1.0);
    assert_eq!(defl[mech::M_BLEED_REDUCE], 0.0);

    let archon_cond = lib_row_v6("Conditioning");
    assert_eq!(archon_cond[mech::M_BLEED], 1.0);
    assert!(archon_cond[mech::M_BLEED_MAG] > 0.9, "+3 bleed -> 1.0");

    // Orthogonal combat axes.
    let magnum = lib_row_v6(".44 Magnum");
    assert_eq!(magnum[mech::M_RANGED_STRIKE], 1.0);
    assert_eq!(magnum[mech::M_MANEUVER], 1.0);

    let grapple = lib_row_v6("Immortal Grapple");
    assert_eq!(grapple[mech::M_NO_SCE_GRAPPLE], 1.0);
    assert_eq!(grapple[mech::M_PRESS], 1.0);

    let blur = lib_row_v6("Blur");
    assert_eq!(blur[mech::M_ADD_STRIKE], 1.0);

    let majesty = lib_row_v6("Majesty");
    assert_eq!(majesty[mech::M_SCE_DODGE], 1.0);

    let skin = lib_row_v6("Skin of Steel");
    assert_eq!(skin[mech::M_PREVENT], 1.0);
    assert_eq!(skin[mech::M_SCE_DODGE], 0.0);

    // Politics & bloat vs burn & cancel vs removal.
    let krc = lib_row_v6("Kine Resources Contested");
    assert_eq!(krc[mech::M_VOTE_POOL_BURN], 1.0);
    assert_eq!(krc[mech::M_POOL_BURN], 1.0);

    let bewitch = lib_row_v6("Bewitching Oration");
    assert_eq!(bewitch[mech::M_VOTE_PUSH], 1.0);

    let villein = lib_row_v6("Villein");
    assert_eq!(villein[mech::M_POOL_GAIN], 1.0);

    let sudden = lib_row_v6("Sudden Reversal");
    assert_eq!(sudden[mech::M_CANCEL], 1.0);

    // Mode isolation on Govern the Unaligned ([dom] bleed vs [DOM] pool).
    let gov_id = find_library("Govern the Unaligned");
    let m0 = &mode_mech()[library_play_mode_id(gov_id, 0) as usize];
    let m1 = &mode_mech()[library_play_mode_id(gov_id, 1) as usize];
    assert_eq!(m0[44 + 2], 0.5, "Govern mode 0 is inferior [dom]");
    assert_eq!(m1[44 + 2], 1.0, "Govern mode 1 is superior [DOM]");
    assert_eq!(m0[mech::M_BLEED], 1.0, "Govern [dom] bleeds");
    assert_eq!(m1[mech::M_BLEED], 0.0, "Govern [DOM] does not bleed");

    // Mode isolation on Telepathic Misdirection ([aus] +1 int vs [AUS] bounce).
    let tm_id = find_library("Telepathic Misdirection");
    let tm0 = &mode_mech()[library_play_mode_id(tm_id, 0) as usize];
    let tm1 = &mode_mech()[library_play_mode_id(tm_id, 1) as usize];
    assert_eq!(tm0[44 + 8], 0.5, "TM mode 0 is inferior [aus]");
    assert_eq!(tm1[44 + 8], 1.0, "TM mode 1 is superior [AUS]");
    assert_eq!(tm0[mech::M_BOUNCE], 0.0, "TM [aus] does not bounce");
    assert_eq!(tm1[mech::M_BOUNCE], 1.0, "TM [AUS] bounces");

    // CardDef.abilities never inherit play-mode windows (Blood Doll).
    let bd_id = find_library("Blood Doll");
    let bd_ab = &mode_mech()[library_ability_mode_id(bd_id, 0) as usize];
    assert!(library_ability_mode_id(bd_id, 0) > 0);
    assert_eq!(bd_ab[74], 0.0, "ability does not inherit ActionDeclare");
}

#[test]
fn v5_encodes_minion_path_and_follow_path_choice_kind() {
    let mut e = Engine::bare(2);
    let m = e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    e.state.minions[m.index()].path_override = Some(SABBAT_PATHS[2]);
    let req = DecisionRequest::new(
        SeatId(0),
        WindowLabel::InfluenceTransfers,
        vec![Choice::Pass, Choice::FollowPath { minion: m, path: 2 }],
    );
    let v4 = encode(&e, &req, Version::V4);
    let v5 = encode(&e, &req, Version::V5);
    let m_tok_v4 = v4.tok_ids.iter().position(|id| id[0] == T_MINION).unwrap();
    let m_tok_v5 = v5.tok_ids.iter().position(|id| id[0] == T_MINION).unwrap();
    assert_eq!(v4.tok_f[m_tok_v4][40 + 2], 0.0, "V4 leaves path slots zero");
    assert_eq!(v5.tok_f[m_tok_v5][40 + 2], 1.0, "V5 sets Minion::path");
    assert_eq!(v5.opt_ids[1][0], 65, "dedicated FollowPath choice kind");
    assert_eq!(v5.opt_f[1][2], 2.0, "FollowPath O_MODE = path");
    assert_eq!(v5.opt_f[1][5 + 2], 1.0, "FollowPath path one-hot");
}

#[test]
fn target_polarity_classifies_hostile_beneficial_and_dual_modes() {
    let pol = |name: &str, mode: u8| {
        mech::mode_id_target_polarity(library_play_mode_id(find_library(name), mode))
    };
    for hostile in [
        "Fame",
        "Pentex(TM) Subversion",
        "Haven Uncovered",
        "Misdirection",
        "Society of Leopold",
        "Rötschreck",
        "Seduction",
        "Scalpel Tongue",
        "Rewilding",
        "XTC-Laced Blood",
        "Antithesis",
    ] {
        assert_eq!(pol(hostile, 0), (false, true), "{hostile} must be hostile");
    }
    for beneficial in [
        "Dominate",
        "Protean",
        "Oblivion",
        "Auspex",
        "Fortitude",
        "Vessel",
        "Giant's Blood",
        "Life in the City",
        "Charisma",
        "Martyr's Resilience",
        "Blood Doll",
    ] {
        assert_eq!(
            pol(beneficial, 0),
            (true, false),
            "{beneficial} must be beneficial"
        );
    }
    assert_eq!(
        pol("Martyr's Resilience", 2),
        (true, false),
        "Martyr's Resilience superior minion prevent is beneficial"
    );
    assert_eq!(
        pol("CrimethInc.", 1),
        (true, false),
        "CrimethInc. unlock target is beneficial"
    );
    assert_eq!(
        mech::mode_id_target_polarity(library_ability_mode_id(find_library("Draeven Softfoot"), 0)),
        (true, false),
        "Draeven Softfoot prevent ability is beneficial"
    );
    let randall = zvtes::cards::vampire(find_card("Randall")).unwrap();
    assert_eq!(
        mech::mode_id_target_polarity(mech::vampire_ability_mode_id(randall, 0)),
        (true, false),
        "Randall prevent ability is beneficial"
    );
    assert_eq!(
        pol("Golconda: Inner Peace", 0),
        (true, true),
        "Golconda is dual-polarity"
    );
    assert_eq!(
        pol("Dreams of the Sphinx", 0),
        (false, false),
        "untargeted master has neutral polarity"
    );
}

#[test]
fn v10_scalar_magnitudes_and_controller_upkeep_separate_modes() {
    let mode_row = |name: &str, mode: u8| {
        &mode_mech()[library_play_mode_id(find_library(name), mode) as usize]
    };

    // Same-cost scalar discipline pairs now differ on normalized magnitude.
    let rwp0 = mode_row("Rolling with the Punches", 0);
    let rwp1 = mode_row("Rolling with the Punches", 1);
    assert!(rwp1[mech::M_PREVENT_MAG] > rwp0[mech::M_PREVENT_MAG]);

    let bo0 = mode_row("Bewitching Oration", 0);
    let bo1 = mode_row("Bewitching Oration", 1);
    assert!(bo1[mech::M_VOTE_PUSH_MAG] > bo0[mech::M_VOTE_PUSH_MAG]);

    let hm0 = mode_row("Hunger of Marduk", 0);
    let hm1 = mode_row("Hunger of Marduk", 1);
    assert!(hm1[mech::M_COMBAT_DMG_MAG] > hm0[mech::M_COMBAT_DMG_MAG]);

    let ec0 = mode_row("Earth Control", 0);
    let ec1 = mode_row("Earth Control", 1);
    assert!(ec1[mech::M_STEALTH_MAG] > ec0[mech::M_STEALTH_MAG]);

    let es0 = mode_row("Enhanced Senses", 0);
    let es1 = mode_row("Enhanced Senses", 1);
    assert!(es1[mech::M_INTERCEPT_MAG] > es0[mech::M_INTERCEPT_MAG]);

    let tc0 = mode_row("Telepathic Counter", 0);
    let tc1 = mode_row("Telepathic Counter", 1);
    assert!(tc1[mech::M_BLEED_REDUCE_MAG] > tc0[mech::M_BLEED_REDUCE_MAG]);

    // Mandatory controller-upkeep (PoolToCounter) flagged on Smiling Jack only.
    let jack = mode_row("Smiling Jack, The Anarch", 0);
    let dreams = mode_row("Dreams of the Sphinx", 0);
    assert_eq!(jack[mech::M_CTRL_UPKEEP], 1.0);
    assert_eq!(dreams[mech::M_CTRL_UPKEEP], 0.0);
    assert_eq!(
        lib_row_v6("Smiling Jack, The Anarch")[mech::M_CTRL_UPKEEP],
        1.0
    );
}
