//! Mechanical feature table (`zvtes_env::mech`) and `V5` observation additions
//! (`Minion::path`, dedicated `Choice::FollowPath` kind).

use zvtes::crypt::CRYPT;
use zvtes::decision::{Choice, DecisionRequest, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::SeatId;
use zvtes::state::{find_card, find_library, SABBAT_PATHS};
use zvtes_env::mech::{vocab_mech, MECH_DIM, MECH_IS_CRYPT, MECH_IS_LIBRARY};
use zvtes_env::obs::{encode, vocab_keys, Version, T_MINION, V_CRYPT, V_HIDDEN, V_LIBRARY};

fn lib_row(name: &str) -> &'static [f32; MECH_DIM] {
    let i = find_library(name) as usize;
    &vocab_mech()[V_LIBRARY as usize + i]
}

fn crypt_row(name: &str) -> &'static [f32; MECH_DIM] {
    let i = find_card(name) as usize;
    &vocab_mech()[V_CRYPT as usize + i]
}

#[test]
fn table_matches_vocab_and_is_finite() {
    let table = vocab_mech();
    assert_eq!(table.len(), vocab_keys().len());
    assert!(table[0].iter().all(|&x| x == 0.0), "padding row is zero");
    assert!(
        table[V_HIDDEN as usize].iter().all(|&x| x == 0.0),
        "hidden row is zero"
    );
    for (i, row) in table.iter().enumerate() {
        for &x in row {
            assert!(x.is_finite() && x >= 0.0, "vocab {i}: bad feature {x}");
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
    assert_eq!(vocab_mech()[V_CRYPT as usize + idx][37 + p_idx], 1.0);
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
