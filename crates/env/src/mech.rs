//! Compositional mechanical feature table (`B1`, docs/bot-v2.md §2): a fixed
//! `MECH_DIM`-dimensional feature vector per vocabulary entry derived directly
//! from `CRYPT`, `LIBRARY`, `CardDef`, and `VampireDef`. Cached once per
//! process so Rust inference (`zvtes-policy`) and Python training (`zvtes_py`)
//! share one exact table with zero runtime file dependencies.

use std::sync::OnceLock;

use zvtes::cards::{
    self, BlockRider, CardDef, Effect, ModeDef, Modifier, Printed, PrintedTo, Requirement, Stat,
    StrikeKind, VampireDef, Window,
};
use zvtes::crypt::{CryptCard, Sect, Title, CRYPT};
use zvtes::decision::ActionKind;
use zvtes::library::{CardType, Cost, Label, LibraryCard, LIBRARY};
use zvtes::state::{title_votes, SABBAT_PATHS};

use crate::context::{DISCIPLINES, LATE_DISCIPLINES};
use crate::obs::{self, V_CLAN, V_CRYPT, V_HIDDEN, V_LIBRARY};

/// Width of each vocabulary entry's mechanical feature vector.
pub const MECH_DIM: usize = 96;

/// Index of the `is_crypt` indicator (1.0 for crypt cards).
pub const MECH_IS_CRYPT: usize = 0;
/// Index of the `is_library` indicator (1.0 for library cards).
pub const MECH_IS_LIBRARY: usize = 1;

// Block A: kind & CardType (0..16)
const M_IMBUED: usize = 2;
const M_ADV: usize = 3;
const M_TYPES: usize = 4; // 12 CardType variants (4..16)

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

// Block E: play windows (73..80) & AST mechanics (80..96)
const M_W_MASTER: usize = 73;
const M_W_ACTION_DECLARE: usize = 74;
const M_W_ACTION_MOD: usize = 75;
const M_W_REACTION: usize = 76;
const M_W_REFERENDUM: usize = 77;
const M_W_COMBAT_OFFENSE: usize = 78;
const M_W_COMBAT_DEFENSE: usize = 79;

const M_BLEED: usize = 80;
const M_STEALTH: usize = 81;
const M_INTERCEPT: usize = 82;
const M_BOUNCE_REDUCE: usize = 83;
const M_WAKE_UNLOCK: usize = 84;
const M_RUSH_COMBAT: usize = 85;
const M_STRIKE_DAMAGE: usize = 86;
const M_STRIKE_DEFENSE: usize = 87;
const M_MANEUVER_PRESS: usize = 88;
const M_POLITICAL: usize = 89;
const M_POOL_ECON: usize = 90;
const M_BLOOD_HUNT: usize = 91;
const M_TUTOR_DRAW: usize = 92;
const M_CANCEL_REMOVAL: usize = 93;
const M_PERMANENT: usize = 94;
const M_COMPLEXITY: usize = 95;
const _: () = assert!(M_COMPLEXITY + 1 == MECH_DIM);

/// Cached mechanical feature table indexed by `obs` vocabulary id.
pub fn vocab_mech() -> &'static [[f32; MECH_DIM]] {
    static TABLE: OnceLock<Vec<[f32; MECH_DIM]>> = OnceLock::new();
    TABLE.get_or_init(build_table)
}

fn build_table() -> Vec<[f32; MECH_DIM]> {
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

fn encode_crypt(index: u16, card: &CryptCard) -> [f32; MECH_DIM] {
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

fn encode_printed(v: &mut [f32; MECH_DIM], p: &Printed) {
    if p.n >= 0 && matches!(p.to, PrintedTo::Itself | PrintedTo::OthersControlled) {
        encode_stat(v, p.stat);
    }
}

fn encode_library(index: u16, card: &LibraryCard) -> [f32; MECH_DIM] {
    let mut v = [0.0; MECH_DIM];
    v[MECH_IS_LIBRARY] = 1.0;
    for &t in card.types {
        v[M_TYPES + card_type_index(t)] = 1.0;
        if t == CardType::PoliticalAction {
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
        if body.bleed > 0 {
            v[M_BLEED] = 1.0;
        }
    }
    if !card.clans.is_empty() {
        v[M_CLAN_REQ] = 1.0;
    }
    if let Some(p) = card.path.and_then(path_index) {
        v[M_PATH + p] = 1.0;
    }
    for &d in card.disciplines {
        set_disc(&mut v, d);
    }
    for m in card.modes {
        for &tag in m.tags {
            set_disc(&mut v, tag);
        }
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
            Label::Weapon | Label::Gun | Label::Melee => {
                v[M_WEAPON] = 1.0;
                v[M_STRIKE_DAMAGE] = 1.0;
            }
            Label::Location | Label::Haven | Label::Watchtower => {
                v[M_LOCATION] = 1.0;
                v[M_PERMANENT] = 1.0;
            }
            Label::HuntingGround => {
                v[M_LOCATION] = 1.0;
                v[M_PERMANENT] = 1.0;
                v[M_BLOOD_HUNT] = 1.0;
            }
            Label::Title => {
                v[M_TITLED] = 1.0;
                v[M_POLITICAL] = 1.0;
            }
            Label::Grapple => {
                v[M_STRIKE_DAMAGE] = 1.0;
                v[M_MANEUVER_PRESS] = 1.0;
            }
            Label::Investment => {
                v[M_PERMANENT] = 1.0;
                v[M_POOL_ECON] = 1.0;
            }
            Label::Boon => v[M_POOL_ECON] = 1.0,
            _ => {}
        }
    }
    if let Some(def) = cards::lookup(index) {
        encode_card_def(&mut v, index, def);
    }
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
        if cards::mode_redirects_bleed(index, mi as u8) {
            v[M_BOUNCE_REDUCE] = 1.0;
        }
    }
    for a in def.abilities {
        encode_mode_def(v, a);
    }
    for r in def.riders {
        for e in r.effects {
            encode_effect(v, e);
        }
    }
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
    if cards::gives_maneuver(m.effects) || cards::gives_press(m.effects) {
        v[M_MANEUVER_PRESS] = 1.0;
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
        | Window::ActionAfterCombat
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

fn encode_stat(v: &mut [f32; MECH_DIM], stat: Stat) {
    match stat {
        Stat::Bleed => v[M_BLEED] = 1.0,
        Stat::Stealth => v[M_STEALTH] = 1.0,
        Stat::Intercept | Stat::InterceptAgainst | Stat::BlocksAnyVampire => v[M_INTERCEPT] = 1.0,
        Stat::Strength
        | Stat::StrikeDamage
        | Stat::WeaponStrikeDamage
        | Stat::RangedStrikeDamage
        | Stat::GunDamageAtLong
        | Stat::FirstStrike
        | Stat::GunFirstStrike
        | Stat::AdditionalStrikeEachRound
        | Stat::StrikeSteal
        | Stat::RangedStrikeSteal => v[M_STRIKE_DAMAGE] = 1.0,
        Stat::NoDamageFromOpponent
        | Stat::DamageImmuneFromOpponent
        | Stat::WeaponDamageImmune
        | Stat::AggravatedAsNormal
        | Stat::AggravatedAsNormalInCombat => v[M_STRIKE_DEFENSE] = 1.0,
        Stat::CombatPress
        | Stat::MandatoryContinuePress
        | Stat::FirstRoundManeuver
        | Stat::FirstRoundManeuverOrPress => v[M_MANEUVER_PRESS] = 1.0,
        Stat::Votes
        | Stat::VotesAfterEdgeBurned
        | Stat::VotesInBloodHunt
        | Stat::DoublesControllersVotes
        | Stat::EdgeVoteBonus
        | Stat::BurnVoteBonus => v[M_POLITICAL] = 1.0,
        Stat::Hunt | Stat::HuntBloodToPool => v[M_BLOOD_HUNT] = 1.0,
        Stat::HandSize
        | Stat::ExtraDrawOnPlay
        | Stat::ExtraDrawOnReplace
        | Stat::RedrawOncePerTurn => v[M_TUTOR_DRAW] = 1.0,
        Stat::PoolAtTurnStart | Stat::PoolCostOff | Stat::SeatCostOff | Stat::CostOff => {
            v[M_POOL_ECON] = 1.0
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
        StrikeKind::Dodge | StrikeKind::CombatEnds { .. } => v[M_STRIKE_DEFENSE] = 1.0,
        StrikeKind::Hand { .. }
        | StrikeKind::Melee { .. }
        | StrikeKind::Damage { .. }
        | StrikeKind::StealBlood { .. }
        | StrikeKind::TorporOrBurn
        | StrikeKind::Torpor { .. }
        | StrikeKind::BurnLife { .. }
        | StrikeKind::Area { .. }
        | StrikeKind::RangedStrength { .. }
        | StrikeKind::CapacityGap { .. }
        | StrikeKind::ChosenWeaponDamage { .. }
        | StrikeKind::ChosenWeaponPoolCost => v[M_STRIKE_DAMAGE] = 1.0,
        StrikeKind::BurnWeapon
        | StrikeKind::BurnEquipment { .. }
        | StrikeKind::RangedBurnEquipment
        | StrikeKind::StealEquipment
        | StrikeKind::StealOpponent { .. }
        | StrikeKind::Corrupt
        | StrikeKind::CardEffect { .. } => v[M_CANCEL_REMOVAL] = 1.0,
    }
}

fn encode_action_kind(v: &mut [f32; MECH_DIM], kind: ActionKind) {
    match kind {
        ActionKind::Bleed => v[M_BLEED] = 1.0,
        ActionKind::Hunt | ActionKind::Rescue | ActionKind::LeaveTorpor => v[M_BLOOD_HUNT] = 1.0,
        ActionKind::Diablerie
        | ActionKind::BurnImbued
        | ActionKind::BurnCard
        | ActionKind::StealCard => v[M_CANCEL_REMOVAL] = 1.0,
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
        BlockRider::Maneuver
        | BlockRider::ManeuverFirstRound
        | BlockRider::OpponentPressFirstRound
        | BlockRider::Press => v[M_MANEUVER_PRESS] = 1.0,
        BlockRider::PreventFirstRound(_)
        | BlockRider::CombatEndsFirstRound
        | BlockRider::NoStrikesFirstRound => v[M_STRIKE_DEFENSE] = 1.0,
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
                encode_stat(v, stat);
            }
        }
        Modifier::BearerPerCounter { stat, .. } => encode_stat(v, stat),
        Modifier::InterceptMod { n, .. }
        | Modifier::CorruptedInterceptMod(n)
        | Modifier::MonsterInterceptMod(n)
        | Modifier::HostInterceptOnBleedAtYou(n) => {
            if n > 0 {
                v[M_INTERCEPT] = 1.0;
            } else if n < 0 {
                v[M_STEALTH] = 1.0;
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
        Effect::BleedMod { .. } => {
            v[M_BLEED] = 1.0;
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
        Effect::RedirectBleed | Effect::RedirectBleedToActingPrey | Effect::ReduceBleedToZero => {
            v[M_BOUNCE_REDUCE] = 1.0;
            return;
        }
        Effect::Wake => {
            v[M_WAKE_UNLOCK] = 1.0;
            return;
        }
        Effect::EndCombat | Effect::MayCancelCombat | Effect::MayCancelCombatIfBlocked { .. } => {
            v[M_STRIKE_DEFENSE] = 1.0;
            return;
        }
        Effect::CancelPlayed { .. } | Effect::ActionFails | Effect::EndBlockedAction => {
            v[M_CANCEL_REMOVAL] = 1.0;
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
        if head.contains("Redirect") || head.contains("Reduce") {
            v[M_BOUNCE_REDUCE] = 1.0;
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
    let no_ce = head.contains("NoCombatEnds");
    if no_ce {
        v[M_STRIKE_DAMAGE] = 1.0;
    }
    if head.contains("Strike")
        || head.contains("Damage")
        || head.contains("Strength")
        || head.contains("Aggravated")
    {
        if head.contains("Prevent")
            || (!no_ce && head.contains("CombatEnds"))
            || head.contains("ReduceDamage")
            || head.contains("Avoid")
        {
            v[M_STRIKE_DEFENSE] = 1.0;
        } else {
            v[M_STRIKE_DAMAGE] = 1.0;
        }
    }
    if head.contains("Prevent")
        || (!no_ce && head.contains("CombatEnds"))
        || head.contains("EndCombat")
        || head.contains("CancelCombat")
        || head.contains("Avoid")
    {
        v[M_STRIKE_DEFENSE] = 1.0;
    }
    if head.contains("Maneuver") || head.contains("Press") || head.contains("Range") {
        v[M_MANEUVER_PRESS] = 1.0;
    }
    if head.contains("Vote") || head.contains("Referendum") || head.contains("Title") {
        v[M_POLITICAL] = 1.0;
    }
    if head.contains("Pool") || head.contains("Transfer") {
        v[M_POOL_ECON] = 1.0;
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
    if head.contains("Cancel")
        || (!leaves_torpor && head.contains("Torpor"))
        || head.contains("Diabler")
        || head.contains("BurnMinion")
        || head.contains("BurnVampire")
    {
        v[M_CANCEL_REMOVAL] = 1.0;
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
