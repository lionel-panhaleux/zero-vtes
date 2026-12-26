//! Compositional mechanical feature tables (`B1`, docs/bot-v2.md §7.2):
//! `vocab_mech()` (`MECH_DIM` card/vampire AST vectors) and `mode_mech()`
//! (`5,700 × MECH_DIM` per-mode / per-ability vectors indexed by `opt_ids[5]`).

use std::collections::HashMap;
use std::sync::OnceLock;

use zvtes::cards::vampires::{GREAT_BEAST, MERGED, RECRUITED_SLAVE, REPRESENTED_RUSH};
use zvtes::cards::{
    self, AbilitySource, Actor, BlockRider, CardDef, Effect, Hook, ModeDef, Modifier, Printed,
    PrintedTo, RefEffect, Requirement, RiderScope, Stat, StrikeKind, TargetKind, VampireDef,
    Window,
};
use zvtes::crypt::{CryptCard, Sect, Title, CRYPT};
use zvtes::decision::ActionKind;
use zvtes::library::{CardType, Cost, Label, LibraryCard, LIBRARY};
use zvtes::state::{title_votes, GameState, SABBAT_PATHS};

use crate::context::{DISCIPLINES, LATE_DISCIPLINES};
use crate::obs::{self, V_CLAN, V_CRYPT, V_HIDDEN, V_LIBRARY};

/// Width of each vocabulary/mode mechanical feature vector (`0..108` for `V7`,
/// `108..117` appended for `V8`).
pub const MECH_DIM: usize = 117;

/// Index of the `is_crypt` indicator (1.0 for crypt cards).
pub const MECH_IS_CRYPT: usize = 0;
/// Index of the `is_library` indicator (1.0 for library cards).
pub const MECH_IS_LIBRARY: usize = 1;

// Block A: kind & CardType (0..16)
const M_IMBUED: usize = 2;
const M_ADV: usize = 3;
/// Start of the 12 `CardType` indicators (`4..16`).
pub const M_TYPES: usize = 4;
pub const N_TYPES: usize = 12;

// Block B: costs, body, crypt stats (16..32)
const M_CAPACITY: usize = 16;
const M_INFERNAL: usize = 17;
const M_BLOOD_COST: usize = 18;
const M_POOL_COST: usize = 19;
const M_CONVICTION_COST: usize = 20;
const M_HAS_X_COST: usize = 21;
const M_BURN_OPTION: usize = 22;
const M_COMBO: usize = 23;
const M_BODY_LIFE: usize = 24;
const M_BODY_STRENGTH: usize = 25;
const M_BODY_BLEED: usize = 26;
const M_VOTES: usize = 27;
const M_TITLED: usize = 28;
const M_UNIQUE: usize = 29;
const M_TRIFLE: usize = 30;
const M_OUT_OF_TURN: usize = 31;

// Block C: sect, Sabbat path, traits (32..44)
const M_SECT: usize = 32; // 5 sects (32..37)
const M_PATH: usize = 37; // 4 SABBAT_PATHS (37..41)
const M_CLAN_REQ: usize = 41;
const M_WEAPON: usize = 42;
const M_LOCATION: usize = 43;

// Block D: disciplines (44..73) — 25 DISCIPLINES + 4 LATE_DISCIPLINES
const M_DISC: usize = 44;
const N_DISC: usize = DISCIPLINES.len() + LATE_DISCIPLINES.len();
const _: () = assert!(M_DISC + N_DISC == 73);

// Block E1: play windows (73..80)
const M_W_MASTER: usize = 73;
pub const M_W_ACTION_DECLARE: usize = 74;
const M_W_ACTION_MOD: usize = 75;
const M_W_REACTION: usize = 76;
const M_W_REFERENDUM: usize = 77;
const M_W_COMBAT_OFFENSE: usize = 78;
const M_W_COMBAT_DEFENSE: usize = 79;

// Block E2: 28 uncollapsed AST mechanics (80..108)
pub const M_AST_START: usize = 80;
pub const M_AST_LEN: usize = 28;
pub const M_BLEED: usize = 80;
pub const M_BLEED_MAG: usize = 81;
pub const M_STEALTH: usize = 82;
pub const M_INTERCEPT: usize = 83;
pub const M_BOUNCE: usize = 84;
pub const M_BLEED_REDUCE: usize = 85;
pub const M_WAKE_UNLOCK: usize = 86;
pub const M_RUSH_COMBAT: usize = 87;
pub const M_MELEE_DAMAGE: usize = 88;
pub const M_RANGED_STRIKE: usize = 89;
pub const M_AGGRAVATED: usize = 90;
pub const M_NO_SCE_GRAPPLE: usize = 91;
pub const M_ADD_STRIKE: usize = 92;
pub const M_MANEUVER: usize = 93;
pub const M_PRESS: usize = 94;
pub const M_SCE_DODGE: usize = 95;
pub const M_PREVENT: usize = 96;
pub const M_POLITICAL: usize = 97;
pub const M_VOTE_PUSH: usize = 98;
pub const M_VOTE_POOL_BURN: usize = 99;
pub const M_POOL_GAIN: usize = 100;
pub const M_POOL_BURN: usize = 101;
pub const M_BLOOD_HUNT: usize = 102;
pub const M_TUTOR_DRAW: usize = 103;
pub const M_CANCEL: usize = 104;
pub const M_REMOVAL: usize = 105;
pub const M_PERMANENT: usize = 106;
pub const M_COMPLEXITY: usize = 107;
/// Target-polarity columns (`108..110`, appended past `V7` width `108`).
pub const M_TARGET_BENEFICIAL: usize = 108;
pub const M_TARGET_HOSTILE: usize = 109;
/// Normalized scalar magnitudes and mandatory controller upkeep (`110..117`,
/// appended for `V8` past `108`).
pub const M_STEALTH_MAG: usize = 110;
pub const M_INTERCEPT_MAG: usize = 111;
pub const M_BLEED_REDUCE_MAG: usize = 112;
pub const M_PREVENT_MAG: usize = 113;
pub const M_VOTE_PUSH_MAG: usize = 114;
pub const M_COMBAT_DMG_MAG: usize = 115;
pub const M_CTRL_UPKEEP: usize = 116;
const _: () = assert!(M_COMPLEXITY + 1 == M_TARGET_BENEFICIAL);
const _: () = assert!(M_AST_START + M_AST_LEN == M_TARGET_BENEFICIAL);
const _: () = assert!(M_TARGET_HOSTILE + 1 == M_STEALTH_MAG);
const _: () = assert!(M_CTRL_UPKEEP + 1 == MECH_DIM);

/// Opponent unseen library tactical-role target dimension (`M_TYPES[12]` +
/// `28` AST mechanics = `40d`).
pub const OPP_DECK_DIM: usize = N_TYPES + M_AST_LEN;
const _: () = assert!(OPP_DECK_DIM == 40);

/// Opponent hand belief role bits (`8d`: S:CE, prevent, grapple, bounce, wake,
/// stealth, intercept, bleed).
pub const OPP_HAND_DIM: usize = 8;
pub const OPP_HAND_COLS: [usize; OPP_HAND_DIM] = [
    M_SCE_DODGE,
    M_PREVENT,
    M_NO_SCE_GRAPPLE,
    M_BOUNCE,
    M_WAKE_UNLOCK,
    M_STEALTH,
    M_INTERCEPT,
    M_BLEED,
];

/// Cached `MECH_DIM` mechanical table indexed by `obs` vocab id.
pub fn vocab_mech() -> &'static [[f32; MECH_DIM]] {
    static TABLE: OnceLock<Vec<[f32; MECH_DIM]>> = OnceLock::new();
    TABLE.get_or_init(build_vocab_table)
}

struct ModeTable {
    rows: Vec<[f32; MECH_DIM]>,
    lib_mode_base: Vec<i32>,
    lib_mode_len: Vec<u8>,
    lib_ability_base: Vec<i32>,
    lib_ability_len: Vec<u8>,
    vampire_ability_base: HashMap<usize, (i32, u8)>,
}

fn mode_table() -> &'static ModeTable {
    static TABLE: OnceLock<ModeTable> = OnceLock::new();
    TABLE.get_or_init(build_mode_table)
}

/// Compile-time per-mode / per-ability `MECH_DIM` feature table (`mode_id = 0`
/// is zero padding, denoting card-level `vocab_mech`).
pub fn mode_mech() -> &'static [[f32; MECH_DIM]] {
    &mode_table().rows
}

/// Target polarity `(beneficial, hostile)` of `mode_id` (`opt_ids[5]`).
pub fn mode_id_target_polarity(mode_id: i32) -> (bool, bool) {
    match mode_mech().get(mode_id.max(0) as usize) {
        Some(row) => (row[M_TARGET_BENEFICIAL] > 0.5, row[M_TARGET_HOSTILE] > 0.5),
        None => (false, false),
    }
}

/// `mode_id` (`opt_ids[5]`) for a library card's play mode (`Choice::Play`,
/// `Choice::EmployFromHand`, `Choice::Version`), or `0` if none.
pub fn library_play_mode_id(card: u16, mode: u8) -> i32 {
    let t = mode_table();
    let i = card as usize;
    if i < t.lib_mode_len.len() && mode < t.lib_mode_len[i] {
        t.lib_mode_base[i] + mode as i32
    } else {
        0
    }
}

/// `mode_id` (`opt_ids[5]`) for a library card's in-play ability.
pub fn library_ability_mode_id(card: u16, ability: u8) -> i32 {
    let t = mode_table();
    let i = card as usize;
    if i < t.lib_ability_len.len() && ability < t.lib_ability_len[i] {
        t.lib_ability_base[i] + ability as i32
    } else {
        0
    }
}

/// `mode_id` (`opt_ids[5]`) for a `VampireDef` ability (crypt, merged, or
/// synthetic `GREAT_BEAST` / `REPRESENTED_RUSH` / `RECRUITED_SLAVE`).
pub fn vampire_ability_mode_id(def: &'static VampireDef, ability: u8) -> i32 {
    let key = def as *const VampireDef as usize;
    match mode_table().vampire_ability_base.get(&key) {
        Some(&(base, len)) if ability < len => base + ability as i32,
        _ => 0,
    }
}

/// `mode_id` (`opt_ids[5]`) for `Choice::UseAbility`.
pub fn ability_mode_id(st: &GameState, source: AbilitySource, ability: u8) -> i32 {
    match source {
        AbilitySource::Card(c) => library_ability_mode_id(st.cards[c.index()].card, ability),
        AbilitySource::Vampire(m) => cards::vampire_of(&st.minions[m.index()])
            .map_or(0, |def| vampire_ability_mode_id(def, ability)),
    }
}

/// Copy-weighted `40d` tactical role profile (`M_TYPES[12]` + `28` AST
/// mechanics, scaled by `/ 10.0`) over unseen library cards (`library + hand`).
pub fn opp_deck_profile(cards: &[u16]) -> [f32; OPP_DECK_DIM] {
    let table = vocab_mech();
    let mut out = [0.0f32; OPP_DECK_DIM];
    for &c in cards {
        if (c as usize) >= LIBRARY.len() {
            continue;
        }
        let row = &table[V_LIBRARY as usize + c as usize];
        for j in 0..N_TYPES {
            out[j] += row[M_TYPES + j] / 10.0;
        }
        for j in 0..M_AST_LEN {
            out[N_TYPES + j] += row[M_AST_START + j] / 10.0;
        }
    }
    out
}

/// Binary `8d` role presence indicators for a seat's hand (`OPP_HAND_COLS`).
pub fn opp_hand_bits(hand: &[u16]) -> [f32; OPP_HAND_DIM] {
    let table = vocab_mech();
    let mut out = [0.0f32; OPP_HAND_DIM];
    for &c in hand {
        if (c as usize) >= LIBRARY.len() {
            continue;
        }
        let row = &table[V_LIBRARY as usize + c as usize];
        for (dst, &col) in out.iter_mut().zip(&OPP_HAND_COLS) {
            if row[col] > 0.0 {
                *dst = 1.0;
            }
        }
    }
    out
}

fn build_vocab_table() -> Vec<[f32; MECH_DIM]> {
    let keys = obs::vocab_keys();
    let mut table = vec![[0.0; MECH_DIM]; keys.len()];
    for (i, card) in CRYPT.iter().enumerate() {
        table[V_CRYPT as usize + i] = encode_crypt(i as u16, card);
    }
    for (i, card) in LIBRARY.iter().enumerate() {
        table[V_LIBRARY as usize + i] = encode_library(i as u16, card);
    }
    debug_assert_eq!(V_HIDDEN as usize, V_LIBRARY as usize + LIBRARY.len());
    let disc_base =
        V_CLAN as usize + zvtes::referendum::clans().len() + zvtes::state::circles().len();
    for (k, &d) in zvtes::state::disciplines().iter().enumerate() {
        if let Some(slot) = disc_index(d) {
            table[disc_base + k][M_DISC + slot] = 1.0;
        }
    }
    table
}

fn build_mode_table() -> ModeTable {
    let mut rows = vec![[0.0; MECH_DIM]];
    let mut lib_mode_base = vec![0i32; LIBRARY.len()];
    let mut lib_mode_len = vec![0u8; LIBRARY.len()];
    let mut lib_ability_base = vec![0i32; LIBRARY.len()];
    let mut lib_ability_len = vec![0u8; LIBRARY.len()];
    let mut vampire_ability_base = HashMap::new();

    for (i, card) in LIBRARY.iter().enumerate() {
        let Some(def) = cards::lookup(i as u16) else {
            continue;
        };
        if !def.modes.is_empty() {
            lib_mode_base[i] = rows.len() as i32;
            lib_mode_len[i] = def.modes.len() as u8;
            for (mi, m) in def.modes.iter().enumerate() {
                rows.push(encode_library_mode(i as u16, card, def, mi, m));
            }
        }
    }
    for (i, card) in LIBRARY.iter().enumerate() {
        let Some(def) = cards::lookup(i as u16) else {
            continue;
        };
        if !def.abilities.is_empty() {
            lib_ability_base[i] = rows.len() as i32;
            lib_ability_len[i] = def.abilities.len() as u8;
            for a in def.abilities {
                rows.push(encode_library_ability(card, a));
            }
        }
    }
    for (i, card) in CRYPT.iter().enumerate() {
        let Some(def) = cards::vampire(i as u16) else {
            continue;
        };
        if !def.abilities.is_empty() {
            let key = def as *const VampireDef as usize;
            if vampire_ability_base.contains_key(&key) {
                continue;
            }
            let base = rows.len() as i32;
            vampire_ability_base.insert(key, (base, def.abilities.len() as u8));
            for a in def.abilities {
                rows.push(encode_vampire_ability(Some(card), def, a));
            }
        }
    }
    for &def in &MERGED {
        if !def.abilities.is_empty() {
            let key = def as *const VampireDef as usize;
            if vampire_ability_base.contains_key(&key) {
                continue;
            }
            let base = rows.len() as i32;
            vampire_ability_base.insert(key, (base, def.abilities.len() as u8));
            let card = CRYPT
                .iter()
                .find(|c| c.name == def.name && def.group.is_none_or(|g| g == c.group));
            for a in def.abilities {
                rows.push(encode_vampire_ability(card, def, a));
            }
        }
    }
    for def in [&GREAT_BEAST, &REPRESENTED_RUSH, &RECRUITED_SLAVE] {
        if !def.abilities.is_empty() {
            let key = def as *const VampireDef as usize;
            if vampire_ability_base.contains_key(&key) {
                continue;
            }
            let base = rows.len() as i32;
            vampire_ability_base.insert(key, (base, def.abilities.len() as u8));
            for a in def.abilities {
                rows.push(encode_vampire_ability(None, def, a));
            }
        }
    }
    ModeTable {
        rows,
        lib_mode_base,
        lib_mode_len,
        lib_ability_base,
        lib_ability_len,
        vampire_ability_base,
    }
}

fn disc_index(tag: &str) -> Option<usize> {
    let lower = tag.to_ascii_lowercase();
    DISCIPLINES.iter().position(|&d| d == lower).or_else(|| {
        LATE_DISCIPLINES
            .iter()
            .position(|&d| d == lower)
            .map(|k| DISCIPLINES.len() + k)
    })
}

fn set_disc(v: &mut [f32; MECH_DIM], tag: &str) {
    if let Some(slot) = disc_index(tag) {
        let superior = tag.bytes().any(|b| b.is_ascii_uppercase());
        let level = if superior { 1.0 } else { 0.5 };
        if level > v[M_DISC + slot] {
            v[M_DISC + slot] = level;
        }
    }
}

fn set_max(slot: &mut f32, val: f32) {
    if val > *slot {
        *slot = val;
    }
}

fn sect_index(s: Sect) -> usize {
    match s {
        Sect::Camarilla => 0,
        Sect::Anarch => 1,
        Sect::Independent => 2,
        Sect::Sabbat => 3,
        Sect::Laibon => 4,
    }
}

fn path_index(p: &str) -> Option<usize> {
    SABBAT_PATHS.iter().position(|&s| s == p)
}

fn card_type_index(t: CardType) -> usize {
    match t {
        CardType::Master => 0,
        CardType::Action => 1,
        CardType::ActionModifier => 2,
        CardType::Reaction => 3,
        CardType::Combat => 4,
        CardType::PoliticalAction => 5,
        CardType::Ally => 6,
        CardType::Equipment => 7,
        CardType::Retainer => 8,
        CardType::Event => 9,
        CardType::Power => 10,
        CardType::Conviction => 11,
    }
}

fn cost_val(c: Cost, scale: f32) -> (f32, bool) {
    match c {
        Cost::None => (0.0, false),
        Cost::Fixed(n) => (n as f32 / scale, false),
        Cost::X => (0.5, true),
    }
}

fn encode_crypt_base(card: &CryptCard) -> [f32; MECH_DIM] {
    let mut v = [0.0; MECH_DIM];
    v[MECH_IS_CRYPT] = 1.0;
    if card.imbued {
        v[M_IMBUED] = 1.0;
    }
    if card.adv {
        v[M_ADV] = 1.0;
    }
    v[M_CAPACITY] = card.capacity as f32 / 11.0;
    if card.infernal {
        v[M_INFERNAL] = 1.0;
    }
    let votes = match card.title {
        Title::Priscus => 1.0,
        t => title_votes(t) as f32,
    };
    v[M_VOTES] = votes / 4.0;
    if card.title != Title::None {
        v[M_TITLED] = 1.0;
        v[M_POLITICAL] = 1.0;
    }
    if card.unique {
        v[M_UNIQUE] = 1.0;
    }
    if let Some(sect) = card.sect {
        v[M_SECT + sect_index(sect)] = 1.0;
    }
    if let Some(p) = card.path.and_then(path_index) {
        v[M_PATH + p] = 1.0;
    }
    for &d in card.disciplines {
        set_disc(&mut v, d);
    }
    v
}

fn encode_crypt(index: u16, card: &CryptCard) -> [f32; MECH_DIM] {
    let mut v = encode_crypt_base(card);
    if let Some(def) = cards::vampire(index) {
        encode_vampire_def(&mut v, def);
    }
    v
}

fn encode_vampire_def(v: &mut [f32; MECH_DIM], def: &VampireDef) {
    for p in def.printed {
        encode_printed(v, p);
    }
    for m in def.abilities {
        encode_mode_def(v, m);
        encode_target_polarity(v, m, None);
    }
    for r in def.riders {
        for e in r.effects {
            encode_effect(v, e);
        }
    }
    for &d in def.levels {
        set_disc(v, d);
    }
    let count = def.printed.len() + def.abilities.len() + def.riders.len();
    v[M_COMPLEXITY] = (count.min(6) as f32) / 6.0;
}

fn encode_vampire_ability(
    card: Option<&CryptCard>,
    def: &VampireDef,
    ability: &ModeDef,
) -> [f32; MECH_DIM] {
    let mut v = match card {
        Some(c) => encode_crypt_base(c),
        None => {
            let mut v = [0.0; MECH_DIM];
            v[MECH_IS_CRYPT] = 1.0;
            v
        }
    };
    for &d in def.levels {
        set_disc(&mut v, d);
    }
    encode_mode_def(&mut v, ability);
    encode_target_polarity(&mut v, ability, None);
    v
}

fn encode_printed(v: &mut [f32; MECH_DIM], p: &Printed) {
    if p.n >= 0 && matches!(p.to, PrintedTo::Itself | PrintedTo::OthersControlled) {
        encode_stat(v, p.stat, p.n);
    }
}

fn encode_library_static(card: &LibraryCard, include_card_mechanics: bool) -> [f32; MECH_DIM] {
    let mut v = [0.0; MECH_DIM];
    v[MECH_IS_LIBRARY] = 1.0;
    for &t in card.types {
        v[M_TYPES + card_type_index(t)] = 1.0;
        if t == CardType::PoliticalAction && include_card_mechanics {
            v[M_POLITICAL] = 1.0;
        }
        if matches!(
            t,
            CardType::Ally | CardType::Equipment | CardType::Retainer | CardType::Power
        ) {
            v[M_PERMANENT] = 1.0;
        }
    }
    let (bc, bx) = cost_val(card.blood_cost, 4.0);
    let (pc, px) = cost_val(card.pool_cost, 4.0);
    let (cc, cx) = cost_val(card.conviction_cost, 3.0);
    v[M_BLOOD_COST] = bc;
    v[M_POOL_COST] = pc;
    v[M_CONVICTION_COST] = cc;
    if bx || px || cx {
        v[M_HAS_X_COST] = 1.0;
    }
    if card.burn_option {
        v[M_BURN_OPTION] = 1.0;
    }
    if card.combo {
        v[M_COMBO] = 1.0;
    }
    if let Some(body) = card.body {
        v[M_BODY_LIFE] = body.life as f32 / 5.0;
        v[M_BODY_STRENGTH] = body.strength as f32 / 4.0;
        v[M_BODY_BLEED] = body.bleed as f32 / 3.0;
        if include_card_mechanics && body.bleed > 0 {
            v[M_BLEED] = 1.0;
            set_max(&mut v[M_BLEED_MAG], (body.bleed as f32 / 3.0).min(1.0));
        }
    }
    if !card.clans.is_empty() {
        v[M_CLAN_REQ] = 1.0;
    }
    if let Some(p) = card.path.and_then(path_index) {
        v[M_PATH + p] = 1.0;
    }
    for &label in card.labels {
        match label {
            Label::Unique => v[M_UNIQUE] = 1.0,
            Label::Trifle => v[M_TRIFLE] = 1.0,
            Label::OutOfTurn => v[M_OUT_OF_TURN] = 1.0,
            Label::Infernal => v[M_INFERNAL] = 1.0,
            Label::MultiDiscipline => v[M_COMBO] = 1.0,
            Label::RequiresAnarch | Label::MakesAnarch => {
                v[M_SECT + sect_index(Sect::Anarch)] = 1.0;
            }
            Label::Gun => {
                v[M_WEAPON] = 1.0;
                if include_card_mechanics {
                    v[M_RANGED_STRIKE] = 1.0;
                }
            }
            Label::Weapon | Label::Melee => {
                v[M_WEAPON] = 1.0;
                if include_card_mechanics {
                    v[M_MELEE_DAMAGE] = 1.0;
                }
            }
            Label::Location | Label::Haven | Label::Watchtower => {
                v[M_LOCATION] = 1.0;
                v[M_PERMANENT] = 1.0;
            }
            Label::HuntingGround => {
                v[M_LOCATION] = 1.0;
                v[M_PERMANENT] = 1.0;
                if include_card_mechanics {
                    v[M_BLOOD_HUNT] = 1.0;
                }
            }
            Label::Title => {
                v[M_TITLED] = 1.0;
                if include_card_mechanics {
                    v[M_POLITICAL] = 1.0;
                }
            }
            Label::Grapple if include_card_mechanics => {
                v[M_NO_SCE_GRAPPLE] = 1.0;
                v[M_MELEE_DAMAGE] = 1.0;
            }
            Label::Investment => {
                v[M_PERMANENT] = 1.0;
                if include_card_mechanics {
                    v[M_POOL_GAIN] = 1.0;
                }
            }
            Label::Boon if include_card_mechanics => v[M_POOL_GAIN] = 1.0,
            _ => {}
        }
    }
    v
}

fn encode_library(index: u16, card: &LibraryCard) -> [f32; MECH_DIM] {
    let mut v = encode_library_static(card, true);
    for &d in card.disciplines {
        set_disc(&mut v, d);
    }
    for m in card.modes {
        for &tag in m.tags {
            set_disc(&mut v, tag);
        }
    }
    if let Some(def) = cards::lookup(index) {
        encode_card_def(&mut v, index, def);
    }
    v
}

/// Strict per-mode encoding for `Choice::Play`, `Choice::EmployFromHand`, and
/// `Choice::Version`: `M_DISC` reads strictly `card.modes[library_mode].tags`,
/// and only `def.modes[mi]`'s windows/requirements/effects are encoded.
fn encode_library_mode(
    index: u16,
    card: &LibraryCard,
    def: &CardDef,
    mi: usize,
    m: &ModeDef,
) -> [f32; MECH_DIM] {
    let mut v = encode_library_static(card, false);
    if def.trifle {
        v[M_TRIFLE] = 1.0;
    }
    if def.out_of_turn {
        v[M_OUT_OF_TURN] = 1.0;
    }
    if def.delayed_replacement.is_some() {
        v[M_PERMANENT] = 1.0;
    }
    if let Some(lm) = card.modes.get(cards::library_mode(index, mi)) {
        for &tag in lm.tags {
            set_disc(&mut v, tag);
        }
    } else {
        for &d in card.disciplines {
            set_disc(&mut v, d);
        }
    }
    encode_mode_def(&mut v, m);
    encode_target_polarity(&mut v, m, Some(def));
    if mode_puts_in_play(m) {
        encode_ctrl_upkeep(&mut v, def);
    }
    if cards::mode_redirects_bleed(index, mi as u8) {
        v[M_BOUNCE] = 1.0;
    }
    let count = def.modes.len() + def.abilities.len() + def.riders.len();
    v[M_COMPLEXITY] = (count.min(6) as f32) / 6.0;
    v
}

/// Strict per-ability encoding for in-play `CardDef.abilities`: never inherits
/// play-mode windows or other modes' effects.
fn encode_library_ability(card: &LibraryCard, ability: &ModeDef) -> [f32; MECH_DIM] {
    let mut v = encode_library_static(card, false);
    encode_mode_def(&mut v, ability);
    encode_target_polarity(&mut v, ability, None);
    v
}

fn encode_card_def(v: &mut [f32; MECH_DIM], index: u16, def: &CardDef) {
    if def.trifle {
        v[M_TRIFLE] = 1.0;
    }
    if def.out_of_turn {
        v[M_OUT_OF_TURN] = 1.0;
    }
    if def.delayed_replacement.is_some() {
        v[M_PERMANENT] = 1.0;
    }
    for (mi, m) in def.modes.iter().enumerate() {
        encode_mode_def(v, m);
        encode_target_polarity(v, m, Some(def));
        if cards::mode_redirects_bleed(index, mi as u8) {
            v[M_BOUNCE] = 1.0;
        }
    }
    for a in def.abilities {
        encode_mode_def(v, a);
        encode_target_polarity(v, a, None);
    }
    for r in def.riders {
        for e in r.effects {
            encode_effect(v, e);
        }
    }
    encode_ctrl_upkeep(v, def);
    let count = def.modes.len() + def.abilities.len() + def.riders.len();
    v[M_COMPLEXITY] = (count.min(6) as f32) / 6.0;
}

fn encode_mode_def(v: &mut [f32; MECH_DIM], m: &ModeDef) {
    for &w in m.windows {
        encode_window(v, w);
    }
    for r in m.requires {
        encode_requirement(v, r);
    }
    if cards::gives_maneuver(m.effects) {
        v[M_MANEUVER] = 1.0;
    }
    if cards::gives_press(m.effects) {
        v[M_PRESS] = 1.0;
    }
    if cards::grants_intercept(m.effects) {
        v[M_INTERCEPT] = 1.0;
    }
    if cards::puts_vampire_in_play(m.effects) {
        v[M_PERMANENT] = 1.0;
    }
    for e in m.effects {
        encode_effect(v, e);
    }
}

fn encode_window(v: &mut [f32; MECH_DIM], w: Window) {
    match w {
        Window::MasterPhase
        | Window::DiscardPhase
        | Window::DiscardPhaseAction
        | Window::UnlockPhaseAny
        | Window::UnlockPhaseOwn
        | Window::UnlockConviction
        | Window::InfluencePhaseOwn
        | Window::Transfers
        | Window::OthersDiscardPhase
        | Window::OthersInfluencePhase => v[M_W_MASTER] = 1.0,
        Window::ActionDeclare
        | Window::ActionDeclarePolitical
        | Window::ActionDeclareEquip
        | Window::ActionDeclarePower
        | Window::ActionDeclareRecruit
        | Window::ActionDeclareEmploy => v[M_W_ACTION_DECLARE] = 1.0,
        Window::ActionAsAnnounced
        | Window::ActionDuring
        | Window::ActionStealthIntercept
        | Window::ActionBlocked
        | Window::ActionBlocksDeclined
        | Window::ActionWouldBeSuccessful
        | Window::ActionAfterResolution
        | Window::ActionAfterDiablerie
        | Window::ActionQueuedCombat => v[M_W_ACTION_MOD] = 1.0,
        Window::ReactionAsAnnounced
        | Window::ReactionDuringAction
        | Window::ReactionUnlock
        | Window::ReactionUnlockAttempt
        | Window::ActionBlockAttempt
        | Window::Wake => v[M_W_REACTION] = 1.0,
        Window::Referendum => {
            v[M_W_REFERENDUM] = 1.0;
            v[M_POLITICAL] = 1.0;
        }
        Window::CombatBeforeRange
        | Window::CombatDetermineRange
        | Window::CombatBeforeStrikes
        | Window::CombatStrikeDeclaration
        | Window::CombatAdditionalStrike
        | Window::CombatUntimed
        | Window::CombatStrikeAnnounced => v[M_W_COMBAT_OFFENSE] = 1.0,
        Window::CombatDamagePrevention
        | Window::CombatGoingToTorpor
        | Window::CombatPress
        | Window::CombatEndOfRound
        | Window::CombatWouldEnd
        | Window::CombatBeforeResolution => v[M_W_COMBAT_DEFENSE] = 1.0,
        Window::CardAsPlayed
        | Window::Ousting
        | Window::ControlAboutToChange
        | Window::BloodHuntWouldBurn
        | Window::ReadyTitledLeft
        | Window::AnyImpulse
        | Window::OthersMinionPhaseEnd
        | Window::GoingToTorpor => {}
        _ => {}
    }
}

fn encode_requirement(v: &mut [f32; MECH_DIM], r: &Requirement) {
    match *r {
        Requirement::ActorSectIn(sects) => {
            for &s in sects {
                v[M_SECT + sect_index(s)] = 1.0;
            }
        }
        Requirement::ControlsReadySect(sects) => {
            for &s in sects {
                v[M_SECT + sect_index(s)] = 1.0;
            }
        }
        Requirement::ControlsReadyOfSect(s, _) | Requirement::ActorAndTargetSect(s) => {
            v[M_SECT + sect_index(s)] = 1.0;
        }
        Requirement::ControlsReadyOnPath(p, _)
        | Requirement::ActingFollowsPath(p)
        | Requirement::ActionRequiresPath(p) => {
            if let Some(i) = path_index(p) {
                v[M_PATH + i] = 1.0;
            }
        }
        Requirement::ActorClan(_) | Requirement::ControlsReadyClan(_, _) => {
            v[M_CLAN_REQ] = 1.0;
        }
        Requirement::ControlsReadyTitled(_) | Requirement::ControlsReadyTitledOther(_) => {
            v[M_TITLED] = 1.0;
        }
        _ => {}
    }
}

fn encode_stat(v: &mut [f32; MECH_DIM], stat: Stat, n: i8) {
    match stat {
        Stat::Bleed => {
            v[M_BLEED] = 1.0;
            if n > 0 {
                set_max(&mut v[M_BLEED_MAG], (n as f32 / 3.0).min(1.0));
            }
        }
        Stat::Stealth => {
            v[M_STEALTH] = 1.0;
            if n > 0 {
                set_max(&mut v[M_STEALTH_MAG], (n as f32 / 3.0).min(1.0));
            }
        }
        Stat::Intercept | Stat::InterceptAgainst | Stat::BlocksAnyVampire => {
            v[M_INTERCEPT] = 1.0;
            if n > 0 {
                set_max(&mut v[M_INTERCEPT_MAG], (n as f32 / 3.0).min(1.0));
            }
        }
        Stat::Strength
        | Stat::StrikeDamage
        | Stat::WeaponStrikeDamage
        | Stat::FirstStrike
        | Stat::StrikeSteal => {
            v[M_MELEE_DAMAGE] = 1.0;
            if n > 0 {
                set_max(&mut v[M_COMBAT_DMG_MAG], (n as f32 / 4.0).min(1.0));
            }
        }
        Stat::RangedStrikeDamage
        | Stat::GunDamageAtLong
        | Stat::GunFirstStrike
        | Stat::RangedStrikeSteal => {
            v[M_RANGED_STRIKE] = 1.0;
            if n > 0 {
                set_max(&mut v[M_COMBAT_DMG_MAG], (n as f32 / 4.0).min(1.0));
            }
        }
        Stat::AdditionalStrikeEachRound => v[M_ADD_STRIKE] = 1.0,
        Stat::NoDamageFromOpponent | Stat::DamageImmuneFromOpponent | Stat::WeaponDamageImmune => {
            v[M_PREVENT] = 1.0;
            set_max(&mut v[M_PREVENT_MAG], 1.0);
        }
        Stat::AggravatedAsNormal | Stat::AggravatedAsNormalInCombat => v[M_PREVENT] = 1.0,
        Stat::CombatPress | Stat::MandatoryContinuePress => v[M_PRESS] = 1.0,
        Stat::FirstRoundManeuver => v[M_MANEUVER] = 1.0,
        Stat::FirstRoundManeuverOrPress => {
            v[M_MANEUVER] = 1.0;
            v[M_PRESS] = 1.0;
        }
        Stat::Votes
        | Stat::VotesAfterEdgeBurned
        | Stat::VotesInBloodHunt
        | Stat::DoublesControllersVotes
        | Stat::EdgeVoteBonus
        | Stat::BurnVoteBonus => {
            v[M_POLITICAL] = 1.0;
            v[M_VOTE_PUSH] = 1.0;
            if n > 0 {
                set_max(&mut v[M_VOTE_PUSH_MAG], (n as f32 / 5.0).min(1.0));
            }
        }
        Stat::Hunt | Stat::HuntBloodToPool => v[M_BLOOD_HUNT] = 1.0,
        Stat::HandSize
        | Stat::ExtraDrawOnPlay
        | Stat::ExtraDrawOnReplace
        | Stat::RedrawOncePerTurn => v[M_TUTOR_DRAW] = 1.0,
        Stat::PoolAtTurnStart | Stat::PoolCostOff | Stat::SeatCostOff | Stat::CostOff => {
            v[M_POOL_GAIN] = 1.0;
        }
        Stat::UnlockAfterSuccessfulBleed
        | Stat::MayUnlockAfterSuccessfulHunt
        | Stat::UnlockAfterNonHuntSuccess
        | Stat::UnlockAfterEmploy
        | Stat::BlockerDoesNotLock
        | Stat::NoLockForBlocking => v[M_WAKE_UNLOCK] = 1.0,
        _ => {}
    }
}

fn encode_strike(v: &mut [f32; MECH_DIM], k: StrikeKind) {
    match k {
        StrikeKind::Dodge | StrikeKind::CombatEnds { .. } => v[M_SCE_DODGE] = 1.0,
        StrikeKind::Hand { bonus } => {
            v[M_MELEE_DAMAGE] = 1.0;
            set_max(
                &mut v[M_COMBAT_DMG_MAG],
                ((1.0 + bonus as f32) / 4.0).min(1.0),
            );
        }
        StrikeKind::TorporOrBurn | StrikeKind::Torpor { .. } => {
            v[M_MELEE_DAMAGE] = 1.0;
            set_max(&mut v[M_COMBAT_DMG_MAG], 1.0);
        }
        StrikeKind::ChosenWeaponDamage { plus } => {
            v[M_MELEE_DAMAGE] = 1.0;
            set_max(
                &mut v[M_COMBAT_DMG_MAG],
                ((1.0 + plus as f32) / 4.0).min(1.0),
            );
        }
        StrikeKind::CapacityGap { .. } | StrikeKind::ChosenWeaponPoolCost => {
            v[M_MELEE_DAMAGE] = 1.0;
        }
        StrikeKind::Melee { bonus, aggravated } => {
            v[M_MELEE_DAMAGE] = 1.0;
            set_max(
                &mut v[M_COMBAT_DMG_MAG],
                ((1.0 + bonus as f32) / 4.0).min(1.0),
            );
            if aggravated {
                v[M_AGGRAVATED] = 1.0;
            }
        }
        StrikeKind::Damage {
            n,
            ranged,
            aggravated,
        } => {
            if ranged {
                v[M_RANGED_STRIKE] = 1.0;
            } else {
                v[M_MELEE_DAMAGE] = 1.0;
            }
            if aggravated {
                v[M_AGGRAVATED] = 1.0;
            }
            set_max(&mut v[M_COMBAT_DMG_MAG], (n as f32 / 4.0).min(1.0));
        }
        StrikeKind::StealBlood { n, ranged } => {
            if ranged {
                v[M_RANGED_STRIKE] = 1.0;
            } else {
                v[M_MELEE_DAMAGE] = 1.0;
            }
            set_max(&mut v[M_COMBAT_DMG_MAG], (n as f32 / 4.0).min(1.0));
        }
        StrikeKind::RangedStrength { bonus } => {
            v[M_RANGED_STRIKE] = 1.0;
            set_max(
                &mut v[M_COMBAT_DMG_MAG],
                ((1.0 + bonus as f32) / 4.0).min(1.0),
            );
        }
        StrikeKind::BurnLife { n } => {
            v[M_RANGED_STRIKE] = 1.0;
            set_max(&mut v[M_COMBAT_DMG_MAG], (n as f32 / 4.0).min(1.0));
        }
        StrikeKind::Area { n, .. } => {
            v[M_RANGED_STRIKE] = 1.0;
            v[M_AGGRAVATED] = 1.0;
            set_max(&mut v[M_COMBAT_DMG_MAG], (n as f32 / 4.0).min(1.0));
        }
        StrikeKind::BurnEquipment { damage } => {
            v[M_REMOVAL] = 1.0;
            if damage > 0 {
                set_max(&mut v[M_COMBAT_DMG_MAG], (damage as f32 / 4.0).min(1.0));
            }
        }
        StrikeKind::BurnWeapon
        | StrikeKind::RangedBurnEquipment
        | StrikeKind::StealEquipment
        | StrikeKind::StealOpponent { .. }
        | StrikeKind::Corrupt
        | StrikeKind::CardEffect { .. } => v[M_REMOVAL] = 1.0,
    }
}

fn encode_ref_effect(v: &mut [f32; MECH_DIM], eff: RefEffect) {
    v[M_POLITICAL] = 1.0;
    match eff {
        RefEffect::BurnAllocated | RefEffect::BurnAllocatedChosenDiscardsUpTo(_) => {
            v[M_VOTE_POOL_BURN] = 1.0;
            v[M_POOL_BURN] = 1.0;
        }
        RefEffect::BurnAllocatedChosenGains(_) | RefEffect::MoveAllocatedFromChosen => {
            v[M_VOTE_POOL_BURN] = 1.0;
            v[M_POOL_BURN] = 1.0;
            v[M_POOL_GAIN] = 1.0;
        }
        RefEffect::BurnPerMinion { .. }
        | RefEffect::GainChosenCapacityBurn(_)
        | RefEffect::GainBurnPredatorsChosenCapacity(_) => {
            v[M_VOTE_POOL_BURN] = 1.0;
            v[M_POOL_BURN] = 1.0;
            v[M_POOL_GAIN] = 1.0;
        }
        RefEffect::StealPoolFromEach { .. } => {
            v[M_VOTE_POOL_BURN] = 1.0;
            v[M_POOL_BURN] = 1.0;
            v[M_POOL_GAIN] = 1.0;
        }
        RefEffect::GainPerVampireCapacityAtLeast { .. }
        | RefEffect::GainPerMinion(_)
        | RefEffect::GainPerClanVampire => {
            v[M_POOL_GAIN] = 1.0;
        }
        RefEffect::Banish
        | RefEffect::Expel
        | RefEffect::RemoveChosen
        | RefEffect::BurnAlliesUnlessKept
        | RefEffect::LockChosenBurnAllocated => {
            v[M_REMOVAL] = 1.0;
            if matches!(eff, RefEffect::LockChosenBurnAllocated) {
                v[M_VOTE_POOL_BURN] = 1.0;
                v[M_POOL_BURN] = 1.0;
            }
        }
        _ => classify_tag(v, &format!("{eff:?}")),
    }
}

fn encode_action_kind(v: &mut [f32; MECH_DIM], kind: ActionKind) {
    match kind {
        ActionKind::Bleed => v[M_BLEED] = 1.0,
        ActionKind::Hunt | ActionKind::Rescue | ActionKind::LeaveTorpor => v[M_BLOOD_HUNT] = 1.0,
        ActionKind::Diablerie
        | ActionKind::BurnImbued
        | ActionKind::BurnCard
        | ActionKind::StealCard => v[M_REMOVAL] = 1.0,
        ActionKind::Employ
        | ActionKind::Recruit
        | ActionKind::Equip
        | ActionKind::EquipFrom
        | ActionKind::EquipFound
        | ActionKind::Power => v[M_PERMANENT] = 1.0,
        ActionKind::Political => v[M_POLITICAL] = 1.0,
        ActionKind::RedListHunt => v[M_RUSH_COMBAT] = 1.0,
        ActionKind::BecomeAnarch => v[M_SECT + sect_index(Sect::Anarch)] = 1.0,
        ActionKind::Card | ActionKind::Ability => {}
    }
}

fn encode_block_rider(v: &mut [f32; MECH_DIM], r: BlockRider) {
    match r {
        BlockRider::Maneuver | BlockRider::ManeuverFirstRound => v[M_MANEUVER] = 1.0,
        BlockRider::OpponentPressFirstRound | BlockRider::Press => v[M_PRESS] = 1.0,
        BlockRider::PreventFirstRound(n) => {
            v[M_PREVENT] = 1.0;
            set_max(&mut v[M_PREVENT_MAG], (n as f32 / 4.0).min(1.0));
        }
        BlockRider::CombatEndsFirstRound | BlockRider::NoStrikesFirstRound => v[M_SCE_DODGE] = 1.0,
        BlockRider::UnlockAfterForBlood(_) => v[M_WAKE_UNLOCK] = 1.0,
        _ => classify_tag(v, &format!("{r:?}")),
    }
}

fn encode_modifier(v: &mut [f32; MECH_DIM], m: &Modifier) {
    match *m {
        Modifier::Bearer { stat, n, .. }
        | Modifier::OwnMinionsStat { stat, n, .. }
        | Modifier::ClanStat { stat, n, .. }
        | Modifier::SectStat { stat, n, .. }
        | Modifier::SubtypeStat { stat, n, .. }
        | Modifier::ChosenStat { stat, n }
        | Modifier::BearerOnNonHunt { stat, n }
        | Modifier::TitleStat { stat, n, .. }
        | Modifier::EveryMinionStat { stat, n, .. } => {
            if n >= 0 {
                encode_stat(v, stat, n);
            }
        }
        Modifier::BearerPerCounter { stat, .. } => encode_stat(v, stat, 1),
        Modifier::InterceptMod { n, .. }
        | Modifier::CorruptedInterceptMod(n)
        | Modifier::MonsterInterceptMod(n)
        | Modifier::HostInterceptOnBleedAtYou(n) => {
            if n > 0 {
                v[M_INTERCEPT] = 1.0;
                set_max(&mut v[M_INTERCEPT_MAG], (n as f32 / 3.0).min(1.0));
            } else if n < 0 {
                v[M_STEALTH] = 1.0;
                set_max(&mut v[M_STEALTH_MAG], ((-n) as f32 / 3.0).min(1.0));
            }
        }
        Modifier::BearerPrints(prints) => {
            for p in prints {
                encode_printed(v, p);
            }
        }
        Modifier::HandSize(n) if n > 0 => v[M_TUTOR_DRAW] = 1.0,
        Modifier::HandSizeForChosen(n) if n > 0 => v[M_TUTOR_DRAW] = 1.0,
        Modifier::HandSize(_) | Modifier::HandSizeForChosen(_) => {}
        Modifier::HandSizePerVp(_)
        | Modifier::HandSizePerCounter
        | Modifier::HandSizeWhileBearer { .. }
        | Modifier::HandSizeInCombat(_)
        | Modifier::HandSizePerCounterWhileBearerReady => v[M_TUTOR_DRAW] = 1.0,
        Modifier::OpponentHandSizeInCombat(_) => {}
        _ => classify_tag(v, &format!("{m:?}")),
    }
}

fn encode_effect(v: &mut [f32; MECH_DIM], e: &Effect) {
    encode_effect_mag(v, e);
    if e.unlocks().is_some() {
        v[M_WAKE_UNLOCK] = 1.0;
    }
    match *e {
        Effect::Layer(modifier) => {
            v[M_PERMANENT] = 1.0;
            encode_modifier(v, &modifier);
            return;
        }
        Effect::ActionLayer(modifier) | Effect::DeclaredActionLayer(modifier) => {
            encode_modifier(v, &modifier);
            return;
        }
        Effect::DeclareAction(kind) => {
            encode_action_kind(v, kind);
            return;
        }
        Effect::CallReferendum(rdef) => {
            encode_ref_effect(v, rdef.effect);
            return;
        }
        Effect::If { then, .. } => {
            encode_effect(v, then);
            return;
        }
        Effect::IfBleedSuccessful(es) => {
            for x in es {
                encode_effect(v, x);
            }
            return;
        }
        Effect::IfBlocks(r)
        | Effect::IfAttemptingBlocks(r)
        | Effect::BlockRiderBoth(r)
        | Effect::BlockedCombatRider(r)
        | Effect::InResultingCombat(r) => {
            encode_block_rider(v, r);
            return;
        }
        Effect::Strike(k)
        | Effect::CommittedStrike(k)
        | Effect::RoundStrike(k)
        | Effect::CommitInitialStrike(k) => {
            encode_strike(v, k);
            return;
        }
        Effect::PutInPlay => {
            v[M_PERMANENT] = 1.0;
            return;
        }
        Effect::BleedMod { n, .. } => {
            v[M_BLEED] = 1.0;
            set_max(&mut v[M_BLEED_MAG], (n as f32 / 3.0).min(1.0));
            return;
        }
        Effect::BleedModX { .. } => {
            v[M_BLEED] = 1.0;
            set_max(&mut v[M_BLEED_MAG], 2.0 / 3.0);
            return;
        }
        Effect::AddStealth(_) => {
            v[M_STEALTH] = 1.0;
            return;
        }
        Effect::StealthForTitled(n) | Effect::StealthForClan { n, .. } => {
            if n > 0 {
                v[M_STEALTH] = 1.0;
            } else if n < 0 {
                v[M_INTERCEPT] = 1.0;
            }
            return;
        }
        Effect::ReduceStealth(_) | Effect::ReduceStealthToZero | Effect::ActionStealthMinus(_) => {
            v[M_INTERCEPT] = 1.0;
            return;
        }
        Effect::AddIntercept(_) => {
            v[M_INTERCEPT] = 1.0;
            return;
        }
        Effect::AttemptingIntercept(n) | Effect::AttemptingVampireIntercept(n) => {
            if n > 0 {
                v[M_INTERCEPT] = 1.0;
            } else if n < 0 {
                v[M_STEALTH] = 1.0;
            }
            return;
        }
        Effect::VampiresCannotBlock
        | Effect::AlliesCannotBlock
        | Effect::SmallMonstersCannotBlock { .. }
        | Effect::SmallNonInfernalCannotBlock(_)
        | Effect::TargetCannotBlock
        | Effect::TitledCannotBlock
        | Effect::PicksCannotBlockOrReact
        | Effect::AlliesCannotBlockUnless(_)
        | Effect::CannotBlockThisAction { .. }
        | Effect::HostCannotBlockThisAction
        | Effect::TargetCannotBlockClanThisTurn(_) => {
            v[M_STEALTH] = 1.0;
            return;
        }
        Effect::RedirectBleed | Effect::RedirectBleedToActingPrey => {
            v[M_BOUNCE] = 1.0;
            return;
        }
        Effect::ReduceBleedToZero => {
            v[M_BLEED_REDUCE] = 1.0;
            return;
        }
        Effect::Wake => {
            v[M_WAKE_UNLOCK] = 1.0;
            return;
        }
        Effect::EndCombat | Effect::MayCancelCombat | Effect::MayCancelCombatIfBlocked { .. } => {
            v[M_SCE_DODGE] = 1.0;
            return;
        }
        Effect::CancelPlayed { .. } | Effect::ActionFails | Effect::EndBlockedAction => {
            v[M_CANCEL] = 1.0;
            return;
        }
        _ => {}
    }
    classify_tag(v, &format!("{e:?}"));
}

/// Fallback AST variant-name classifier for single-card `Effect` / `Modifier`
/// variants so newly added card variants classify automatically.
fn classify_tag(v: &mut [f32; MECH_DIM], debug: &str) {
    let head = debug.split(['(', '{', ' ']).next().unwrap_or(debug);
    if head.contains("Bleed") {
        if head.contains("Redirect") {
            v[M_BOUNCE] = 1.0;
        } else if head.contains("Reduce") || head.contains("Minus") || head.contains("Prevent") {
            v[M_BLEED_REDUCE] = 1.0;
        } else {
            v[M_BLEED] = 1.0;
        }
    }
    if head.contains("ReduceStealth")
        || head.contains("StealthMinus")
        || head.contains("StealthLess")
    {
        v[M_INTERCEPT] = 1.0;
    } else if head.contains("Stealth") {
        v[M_STEALTH] = 1.0;
    }
    if head.contains("CannotBlock") || head.contains("BlockFail") {
        v[M_STEALTH] = 1.0;
    } else if head.contains("Intercept")
        && !head.contains("Minus")
        && !head.contains("Less")
        && !head.contains("NoIntercept")
    {
        v[M_INTERCEPT] = 1.0;
    }
    if head.contains("Wake") || head.contains("Unlock") {
        v[M_WAKE_UNLOCK] = 1.0;
    }
    if head.contains("EnterCombat") || head.contains("Rush") || head.contains("NewCombat") {
        v[M_RUSH_COMBAT] = 1.0;
    }
    let no_ce = head.contains("NoCombatEnds")
        || head.contains("OnlyHandStrikes")
        || head.contains("NoDodge");
    if no_ce || head.contains("Grapple") {
        v[M_NO_SCE_GRAPPLE] = 1.0;
    }
    if head.contains("AdditionalStrike") || head.contains("ExtraStrike") {
        v[M_ADD_STRIKE] = 1.0;
    }
    if head.contains("Aggravated") && !head.contains("AsNormal") {
        v[M_AGGRAVATED] = 1.0;
    }
    if head.contains("Prevent") || head.contains("ReduceDamage") || head.contains("Avoid") {
        v[M_PREVENT] = 1.0;
    }
    if (!no_ce && head.contains("CombatEnds"))
        || head.contains("EndCombat")
        || head.contains("CancelCombat")
        || (!no_ce && head.to_ascii_lowercase().contains("dodge"))
    {
        v[M_SCE_DODGE] = 1.0;
    }
    if head.contains("Ranged") {
        v[M_RANGED_STRIKE] = 1.0;
    } else if (head.contains("Strike") || head.contains("Damage") || head.contains("Strength"))
        && !head.contains("Prevent")
        && !head.contains("ReduceDamage")
        && !head.contains("Avoid")
        && !head.contains("AdditionalStrike")
    {
        v[M_MELEE_DAMAGE] = 1.0;
    }
    if head.contains("Maneuver") || head.contains("Range") {
        v[M_MANEUVER] = 1.0;
    }
    if head.contains("Press") {
        v[M_PRESS] = 1.0;
    }
    if head.contains("Vote") || head.contains("Referendum") || head.contains("Title") {
        v[M_POLITICAL] = 1.0;
        if head.contains("Vote")
            || head.contains("Passes")
            || head.contains("Ballot")
            || head.contains("Delay")
        {
            v[M_VOTE_PUSH] = 1.0;
        }
    }
    if head.contains("Pool") || head.contains("Transfer") {
        let burns = head.contains("Burn")
            || head.contains("Lose")
            || head.contains("Damage")
            || head.contains("Tax")
            || head.contains("Cost")
            || head.contains("Pay");
        let gains = head.contains("Gain")
            || head.contains("Move")
            || head.contains("Steal")
            || head.contains("Transfer")
            || head.contains("BloodToPool")
            || head.contains("Reclaim");
        if burns {
            v[M_POOL_BURN] = 1.0;
        }
        if gains || !burns {
            v[M_POOL_GAIN] = 1.0;
        }
    }
    let leaves_torpor = head.contains("LeavesTorpor") || head.contains("LeaveTorpor");
    if head.contains("Blood") || head.contains("Hunt") || head.contains("Life") || leaves_torpor {
        v[M_BLOOD_HUNT] = 1.0;
    }
    if head.contains("Search")
        || head.contains("Draw")
        || head.contains("Look")
        || head.contains("Ash")
        || head.contains("Tutor")
    {
        v[M_TUTOR_DRAW] = 1.0;
    }
    if head.contains("Cancel") || head.contains("Delay") || head.contains("Fail") {
        v[M_CANCEL] = 1.0;
    }
    if (!leaves_torpor && head.contains("Torpor"))
        || head.contains("Diabler")
        || head.contains("BurnMinion")
        || head.contains("BurnVampire")
        || head.contains("Banish")
        || head.contains("Expel")
        || head.contains("BurnEquipment")
        || head.contains("BurnWeapon")
        || head.contains("BurnLocation")
        || head.contains("BurnAlly")
    {
        v[M_REMOVAL] = 1.0;
    }
    if head.contains("Equip")
        || head.contains("Recruit")
        || head.contains("Employ")
        || head.contains("PutInPlay")
        || head.contains("PutOn")
    {
        v[M_PERMANENT] = 1.0;
    }
}

/// AST-derived `(beneficial, hostile)` target polarity for a targeted mode,
/// ability, or `PutOnChosen`/`PutInPlay` referendum; untargeted modes return
/// `(false, false)` and dual-polarity modes return `(true, true)`.
pub fn mode_target_polarity(m: &ModeDef, def: Option<&CardDef>) -> (bool, bool) {
    let ref_effect = m.effects.iter().find_map(|e| match *e {
        Effect::CallReferendum(r) => Some(r.effect),
        _ => None,
    });
    let is_targeted = m.target.is_some_and(|t| {
        matches!(
            t.kind,
            TargetKind::Minion | TargetKind::Card | TargetKind::Seat
        )
    }) || matches!(
        ref_effect,
        Some(zvtes::cards::RefEffect::PutOnChosen { .. } | zvtes::cards::RefEffect::PutInPlay)
    );
    if !is_targeted {
        return (false, false);
    }
    let (mut ben, mut hos) = (false, false);
    let mut attaches = matches!(
        ref_effect,
        Some(zvtes::cards::RefEffect::PutOnChosen { .. })
    );
    if matches!(
        ref_effect,
        Some(zvtes::cards::RefEffect::PutOnChosen {
            loses_title: true,
            ..
        })
    ) {
        hos = true;
    }
    for e in m.effects {
        if matches!(
            e,
            Effect::PutOnTarget
                | Effect::PutOnTargetCard
                | Effect::PutOnTargetCardStoring(_)
                | Effect::TargetSeatTakesCard
                | Effect::RememberTargetSeat
        ) {
            attaches = true;
        }
        let (b, h) = effect_polarity(e);
        ben |= b;
        hos |= h;
    }
    if attaches {
        if let Some(d) = def {
            for r in d.riders {
                for re in r.effects {
                    match *re {
                        Effect::BlockerControllerBurnsPool(_)
                        | Effect::BlockerBurnsBlood { .. }
                        | Effect::BlockerBurnsBloodOrLife(_)
                        | Effect::AddHostBlood(_)
                        | Effect::MayAddHostBlood(_)
                        | Effect::BearerBloodIfBledPrey(_) => ben = true,
                        Effect::TheirControllerBurnsPool(_)
                        | Effect::HostControllerBurnsPool(_)
                        | Effect::HostControllerBurnsLibraryTop(_)
                        | Effect::HostBurnBlood(_)
                        | Effect::BurnHostUnlessUnlockPaid
                        | Effect::BurnHostMinion
                        | Effect::BurnHostVampire
                        | Effect::HostBurnsBloodOrBurnedThenMoves(_)
                        | Effect::HostBurnsBloodOrIsBurned(_)
                        | Effect::HostBurnsBloodOrLifeElseTorpor(_)
                        | Effect::DamageHost(_)
                        | Effect::CoinFlipActionFails { .. }
                        | Effect::HostBloodToBy(_)
                        | Effect::CountersToVanquisher { .. } => hos = true,
                        Effect::BurnPool(_) if r.scope == RiderScope::Controller => hos = true,
                        _ => {}
                    }
                }
            }
            for a in d.abilities {
                let host_actor =
                    a.actor == Actor::Host || a.requires.contains(&Requirement::ActorIsHost);
                let escape_action = a.effects.iter().any(|ae| {
                    matches!(
                        ae,
                        Effect::DeclareAction(ActionKind::BurnCard)
                            | Effect::BurnSource
                            | Effect::MoveSourceToTarget
                    )
                });
                if host_actor && !escape_action {
                    for ae in a.effects {
                        match *ae {
                            Effect::HostBurnBloodToUnlock | Effect::MandatoryAction => hos = true,
                            Effect::HostBloodToPool(_)
                            | Effect::PoolToHostBlood(_)
                            | Effect::AddHostBlood(_)
                            | Effect::MayAddHostBlood(_)
                            | Effect::Prevent(_)
                            | Effect::Maneuver
                            | Effect::OptionalManeuver
                            | Effect::UnlockHost
                            | Effect::AggravatedAsNormalThisCombat
                            | Effect::BleedMod { .. }
                            | Effect::TargetVotes(_)
                            | Effect::HostVotes(_)
                            | Effect::AttemptingIntercept(_)
                            | Effect::AddStealth(_)
                            | Effect::EnterCombatWithTarget
                            | Effect::LockTarget
                            | Effect::LockTargetCard
                            | Effect::EquipFirstFound { .. } => ben = true,
                            _ => {}
                        }
                    }
                } else if !host_actor {
                    for ae in a.effects {
                        if matches!(
                            ae,
                            Effect::EnterCombatWithTarget | Effect::TakeControlOfHost
                        ) {
                            hos = true;
                        }
                    }
                }
            }
        }
    }
    (ben, hos)
}

/// Populates scalar magnitude columns `110..116` without altering frozen
/// `0..110` columns.
fn encode_effect_mag(v: &mut [f32; MECH_DIM], e: &Effect) {
    match *e {
        Effect::AddStealth(n)
        | Effect::StealthIfOwnTarget(n)
        | Effect::StealthOnNextAction(n)
        | Effect::HuntStealthUntilUnlock(n) => {
            set_max(&mut v[M_STEALTH_MAG], (n as f32 / 3.0).min(1.0));
        }
        Effect::StealthForTitled(n) | Effect::StealthForClan { n, .. } => {
            if n > 0 {
                set_max(&mut v[M_STEALTH_MAG], (n as f32 / 3.0).min(1.0));
            } else if n < 0 {
                set_max(&mut v[M_INTERCEPT_MAG], ((-n) as f32 / 3.0).min(1.0));
            }
        }
        Effect::AddIntercept(n) | Effect::ReduceStealth(n) | Effect::ActionStealthMinus(n) => {
            set_max(&mut v[M_INTERCEPT_MAG], (n as f32 / 3.0).min(1.0));
        }
        Effect::ReduceStealthToZero => set_max(&mut v[M_INTERCEPT_MAG], 1.0),
        Effect::AttemptingIntercept(n)
        | Effect::AttemptingVampireIntercept(n)
        | Effect::TargetInterceptThisAction(n)
        | Effect::SectInterceptThisAction(_, n)
        | Effect::PointsInterceptThisAction(n)
        | Effect::YoungerIntercept(n) => {
            if n > 0 {
                set_max(&mut v[M_INTERCEPT_MAG], (n as f32 / 3.0).min(1.0));
            } else if n < 0 {
                set_max(&mut v[M_STEALTH_MAG], ((-n) as f32 / 3.0).min(1.0));
            }
        }
        Effect::ReduceBleed(n) => {
            set_max(&mut v[M_BLEED_REDUCE_MAG], (n as f32 / 3.0).min(1.0));
        }
        Effect::ReduceBleedToZero => set_max(&mut v[M_BLEED_REDUCE_MAG], 1.0),
        Effect::ReduceBleedX | Effect::ReduceBleedByActingStealth => {
            set_max(&mut v[M_BLEED_REDUCE_MAG], 2.0 / 3.0);
        }
        Effect::Prevent(n)
        | Effect::PreventNonAggravated(n)
        | Effect::PreventAggravated(n)
        | Effect::PreventThisRound(n)
        | Effect::PreventEachRound(n)
        | Effect::PreventNonAggravatedEachRound(n)
        | Effect::PreventOnTarget(n)
        | Effect::PreventNonAggravatedOnTarget(n)
        | Effect::PreventGunStrikeAllowance(n)
        | Effect::PreventNonGun(n)
        | Effect::PreventEachCombatThisAction(n)
        | Effect::PreventMeleeWeaponStrike(n)
        | Effect::PreventRetainerDamageThisRound(n) => {
            set_max(&mut v[M_PREVENT_MAG], (n as f32 / 4.0).min(1.0));
        }
        Effect::PreventXPlus(n) | Effect::PreventOnTargetXPlus(n) => {
            set_max(&mut v[M_PREVENT_MAG], ((n as f32 + 1.0) / 4.0).min(1.0));
        }
        Effect::PreventStrikeDamage
        | Effect::PreventStrike { .. }
        | Effect::PreventOpposingStrikesThisRound => set_max(&mut v[M_PREVENT_MAG], 1.0),
        Effect::PreventHalfStrike => set_max(&mut v[M_PREVENT_MAG], 0.5),
        Effect::AddVotes(n)
        | Effect::AddVotesAgainst(n)
        | Effect::TargetVotes(n)
        | Effect::TargetGainsVotes(n)
        | Effect::HostVotes(n)
        | Effect::ActingVotesInReferendum(n)
        | Effect::BloodHuntVotesForDiablerist(n)
        | Effect::BloodHuntVotesForAnarchs(n)
        | Effect::MethuselahVotes { n, .. } => {
            set_max(&mut v[M_VOTE_PUSH_MAG], (n as f32 / 5.0).min(1.0));
        }
        Effect::AddVotesX | Effect::MethuselahVotesX { .. } => {
            set_max(&mut v[M_VOTE_PUSH_MAG], 0.6);
        }
        Effect::StrengthThisRound(n)
        | Effect::StrengthThisCombat(n)
        | Effect::StrengthThisAction(n)
        | Effect::HandStrikeDamageThisAction(n)
        | Effect::HandStrikeDamageThisCombat(n)
        | Effect::EnvironmentalDamageThisRound(n)
        | Effect::EnvironmentalDamageBeforeRange(n)
        | Effect::ResolutionDamageThisRound(n)
        | Effect::ResolutionDamageEachRoundIfClose(n)
        | Effect::PreRangeDamage(n)
        | Effect::DamageOpponentNow(n)
        | Effect::DamageAfterCombat(n)
        | Effect::DamageAfterCombatIfClose(n)
        | Effect::GrappleDamage(n)
        | Effect::BearerDamageOncePerCombat(n) => {
            set_max(&mut v[M_COMBAT_DMG_MAG], (n as f32 / 4.0).min(1.0));
        }
        _ => {}
    }
}

fn mode_puts_in_play(m: &ModeDef) -> bool {
    m.effects.iter().any(|e| {
        matches!(
            e,
            Effect::PutInPlay
                | Effect::PutOnTarget
                | Effect::PutOnTargetCard
                | Effect::PutOnTargetCardStoring(_)
                | Effect::TargetSeatTakesCard
        )
    })
}

fn encode_ctrl_upkeep(v: &mut [f32; MECH_DIM], def: &CardDef) {
    if def.riders.iter().any(|r| {
        matches!(r.hook, Hook::UnlockPhase | Hook::UnlockPhaseEnd)
            && r.scope == RiderScope::Controller
            && r.effects
                .iter()
                .any(|e| crate::context::ctrl_upkeep_drain(e, None).is_some())
    }) {
        v[M_CTRL_UPKEEP] = 1.0;
    }
}

fn encode_target_polarity(v: &mut [f32; MECH_DIM], m: &ModeDef, def: Option<&CardDef>) {
    let (ben, hos) = mode_target_polarity(m, def);
    if ben {
        v[M_TARGET_BENEFICIAL] = 1.0;
    }
    if hos {
        v[M_TARGET_HOSTILE] = 1.0;
    }
}

fn modifier_polarity(m: &Modifier) -> (bool, bool) {
    match *m {
        Modifier::Bearer { n, .. }
        | Modifier::BearerOnNonHunt { n, .. }
        | Modifier::ChosenStat { n, .. }
        | Modifier::HandSizeForChosen(n)
        | Modifier::HostInterceptVsChosen(n) => (n > 0, n < 0),
        Modifier::HostCapacity(n) | Modifier::HostBaseStrength(n) | Modifier::WeaponDamage(n) => {
            (n > 0, false)
        }
        Modifier::CostMod { pool, .. } => (pool < 0, pool > 0),
        Modifier::ByInterceptVsBearer(n) | Modifier::ByInterceptVsBearerBleedingYou(n) => {
            (n < 0, n > 0)
        }
        Modifier::DisciplineLevel(_)
        | Modifier::BearerDisciplineLevel(_)
        | Modifier::ChosenDisciplineLevel
        | Modifier::BearerClanDisciplineLevel { .. }
        | Modifier::BearerChosenDisciplineLevel
        | Modifier::BearerClanChosenDisciplineLevel(_)
        | Modifier::HostRecruitDiscount(_)
        | Modifier::RescueDiscount { .. }
        | Modifier::AlliesCannotBlockBearer
        | Modifier::ClanCannotBlockBearer(_)
        | Modifier::ChosenClanCannotBlockBearer
        | Modifier::BlockerPlaysSuperiorCombat
        | Modifier::VampireBlockersOfHostToll { .. }
        | Modifier::EquipmentPreventsMore(_)
        | Modifier::ImmuneToDirectedActions(_)
        | Modifier::AllyImmuneToDirectedActions(_)
        | Modifier::BearerPlaysStoredNamesAsIf
        | Modifier::HostVoteWhenCalling(_)
        | Modifier::ClanVotesUnlockedOrActing { .. }
        | Modifier::CastsNoVotesInBloodHuntOnBearer
        | Modifier::HostMayStayLocked
        | Modifier::BearerDamageAggravatedOnInfernal
        | Modifier::MeleeWeaponDamageImmune => (true, false),
        Modifier::HostCapacityDown(_)
        | Modifier::Anathema
        | Modifier::HostNoNonAnarchTitle
        | Modifier::HostRedList
        | Modifier::NoReplaceInMinionPhaseForChosen
        | Modifier::HostCannotBlock
        | Modifier::HostCannotBlockBy
        | Modifier::HostCannotBlockOlder
        | Modifier::HostCannotBlockCardController
        | Modifier::HostCannotBlockUndirected
        | Modifier::HostDoesNotUnlock
        | Modifier::CastsNoVotes
        | Modifier::OnlyActions(_)
        | Modifier::OnlyActionsBurningThis
        | Modifier::BearerNoActionCards
        | Modifier::HostCannotGainBlood
        | Modifier::HostMustHunt
        | Modifier::HostHuntsToTorpor { .. }
        | Modifier::HostSterile
        | Modifier::HostNoAdditionalStrikes
        | Modifier::HostBleedToll(_)
        | Modifier::HostBleedTollBloodOnly(_)
        | Modifier::HostCombatCardsCost(_)
        | Modifier::HostDisciplineCardsCost(_)
        | Modifier::HostUnlockToll(_)
        | Modifier::HostNoDirectedActions
        | Modifier::HostNoRangedStrikes
        | Modifier::HostNoMeleeWeapons
        | Modifier::HostCannotBleed
        | Modifier::BearerPlaysNoCards
        | Modifier::HostDirectedToll(_)
        | Modifier::BearerCannotPlayDisciplines
        | Modifier::HostBurnsBloodAfterSuccessfulBleed(_)
        | Modifier::HostDamagedOnUnlock { .. }
        | Modifier::HostBurnedAtCountersOverCapacity
        | Modifier::NoRangedWeaponsExcept(_)
        | Modifier::NoEquipmentOrRetainers
        | Modifier::HostBarredFromNewCombat
        | Modifier::HostForgottenWhenBurned
        | Modifier::BearerInfernal
        | Modifier::InfernalBound
        | Modifier::HostUnlockBound
        | Modifier::HostPlaysHeldUntil(_)
        | Modifier::VampiresInterceptVsBearer { .. } => (false, true),
        _ => (false, false),
    }
}

fn effect_polarity(e: &Effect) -> (bool, bool) {
    match *e {
        Effect::Layer(ref m) | Effect::ActionLayer(ref m) | Effect::DeclaredActionLayer(ref m) => {
            modifier_polarity(m)
        }
        Effect::If { then, .. } => effect_polarity(then),
        Effect::RemoveTargetForPool => (true, true),
        Effect::PreventOnTarget(_)
        | Effect::PreventOnTargetXPlus(_)
        | Effect::PreventNonAggravatedOnTarget(_)
        | Effect::BloodToTarget(_)
        | Effect::BloodToTargetX
        | Effect::BloodToTargetFull
        | Effect::BloodToTargetToStart(_)
        | Effect::ActorBloodToTarget(_)
        | Effect::ActorBloodToTargetX
        | Effect::HostBloodToTarget(_)
        | Effect::UncontrolledSourceBloodToTarget(_)
        | Effect::TargetGainsActorGain
        | Effect::TargetLeavesTorpor
        | Effect::RescueAction
        | Effect::UnlockTarget
        | Effect::UnlockTargetAtDiscard
        | Effect::UnlockTargetHostAtDiscard
        | Effect::SaveFromHuntBurn { .. }
        | Effect::SaveFromCombatBurn
        | Effect::TargetRoundStrikeOnce(_)
        | Effect::RepresentsTitle(_) => (true, false),
        Effect::TargetInterceptThisAction(n) => (n > 0, n < 0),
        Effect::EnterCombatWithTarget
        | Effect::FailsIntoCombatWithTarget
        | Effect::OpponentEntersCombatWithTarget
        | Effect::LockTarget
        | Effect::LockTargetCard
        | Effect::LockTargetCardHost
        | Effect::TargetCannotBlock
        | Effect::TargetCannotBlockClanThisTurn(_)
        | Effect::TargetNoReactions
        | Effect::TargetNoReactionsOrPowers
        | Effect::Abstain { .. }
        | Effect::BurnTargetMinion
        | Effect::BurnTargetCard
        | Effect::BurnRangedWeaponsOnTarget { .. }
        | Effect::BurnTargetCryptTop { .. }
        | Effect::TargetRetainerBurnsLife(_)
        | Effect::RemoveTargetFromGame
        | Effect::TargetToControllersUncontrolled
        | Effect::TargetToTorpor
        | Effect::UnpreventableDamageTarget(_)
        | Effect::UnpreventableDamageTargetCardHost(_)
        | Effect::TargetBurnsBlood(_)
        | Effect::TargetBurnsBloodUpTo(_)
        | Effect::StealBloodFromTarget(_)
        | Effect::DiseaseTarget
        | Effect::CorruptTarget
        | Effect::CorruptTargetMinion
        | Effect::CorruptTargetMayStealAtCapacity
        | Effect::TargetLosesTitle
        | Effect::TargetLosesHuntBlood
        | Effect::TargetDiscardsAllOf { .. }
        | Effect::TargetControllerBurnsPool(_)
        | Effect::TargetClanOverride(_)
        | Effect::StealTargetCard
        | Effect::StealTargetAlly
        | Effect::StealTargetVampire
        | Effect::StealLocation
        | Effect::TargetCardToActor
        | Effect::AuctionControlOfTarget
        | Effect::RedirectBleed
        | Effect::RedirectBleedToActingPrey => (false, true),
        Effect::DeclareAction(kind) => match kind {
            ActionKind::Bleed
            | ActionKind::Diablerie
            | ActionKind::BurnImbued
            | ActionKind::BurnCard
            | ActionKind::StealCard
            | ActionKind::RedListHunt => (false, true),
            ActionKind::Rescue => (true, false),
            _ => (false, false),
        },
        _ => (false, false),
    }
}
