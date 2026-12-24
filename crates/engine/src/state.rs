use crate::cards::{
    self, AbilitySource, AshPick, Holding, Layer, Modifier, Requirement, Scope, Stat,
};
use crate::copies::{CopyCounter, CopyId, Pile, Untracked};
use crate::crypt::{CryptCard, Sect, Title, CRYPT};
use crate::decision::ActionKind;
use crate::ids::{MinionId, SeatId};
use crate::library::{Body, CardType, Label, LIBRARY};

pub const START_POOL: i32 = 30;
pub const UNCONTROLLED_START: usize = 4;
pub const HAND_SIZE: usize = 7;

/// CRYPT index for this printed name (test helper).
pub fn find_card(name: &str) -> u16 {
    CRYPT
        .iter()
        .position(|c| c.name == name)
        .unwrap_or_else(|| panic!("no V5 crypt card named {name:?}")) as u16
}

/// LIBRARY index for this printed name (test helper).
pub fn find_library(name: &str) -> u16 {
    LIBRARY
        .iter()
        .position(|c| c.name == name)
        .unwrap_or_else(|| panic!("no V5 library card named {name:?}")) as u16
}

/// `turn_uses` key for a minion's once-each-turn cost reduction, spent by its
/// first blood-costing card.
pub fn once_cost_off_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX)
}

pub fn once_redraw_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 2)
}

pub fn once_unlock_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 3)
}

pub fn once_seat_cost_off_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 5)
}

pub fn once_hand_size_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 4)
}

pub fn once_corrupt_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 7)
}

pub fn once_block_burn_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 6)
}

pub fn once_block_discard_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 8)
}

/// Distinct elements of `cards` matching `keep`, in card order.
pub fn distinct(cards: &[u16], keep: impl Fn(u16) -> bool) -> Vec<u16> {
    let mut out: Vec<u16> = cards.iter().copied().filter(|&c| keep(c)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether `i` is the first copy of its card in `cards` (copies are alike,
/// owner 2026-10-04).
pub fn first_copy(cards: &[u16], i: usize) -> bool {
    !cards[..i].contains(&cards[i])
}

/// Title contest identity (rulebook "Contested Titles" / "Vampiric
/// Sects"): city titles contest each other; justicar/Inner Circle do not;
/// primogen is not unique.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TitleKey {
    City(&'static str),
    Justicar(&'static str),
    InnerCircle(&'static str),
    Named(&'static str),
}

pub fn title_key(t: Title) -> Option<TitleKey> {
    match t {
        Title::Prince(c) | Title::Baron(c) | Title::Archbishop(c) => Some(TitleKey::City(c)),
        Title::Justicar(k) => Some(TitleKey::Justicar(k)),
        Title::InnerCircle(k) => Some(TitleKey::InnerCircle(k)),
        // Regent is unique; bishops, cardinals, and prisci are not.
        Title::Regent => Some(TitleKey::Named("Regent")),
        // Nor is the Laibon magaji (rulebook "Laibon").
        Title::Bishop | Title::Cardinal | Title::Priscus | Title::Magaji | Title::Votes(_) => None,
        Title::Independent { name, .. }
        | Title::Laibon { name, .. }
        | Title::Camarilla { name, .. } => Some(TitleKey::Named(name)),
        Title::None | Title::Primogen => None,
    }
}

pub fn title_votes(t: Title) -> u8 {
    match t {
        Title::None => 0,
        Title::Primogen => 1,
        Title::Prince(_) | Title::Baron(_) | Title::Archbishop(_) => 2,
        Title::Justicar(_) => 3,
        Title::InnerCircle(_) => 4,
        Title::Bishop => 1,
        Title::Cardinal => 3,
        Title::Regent => 4,
        Title::Magaji => 2,
        // A priscus votes in the prisci block (its ballot), not with votes.
        Title::Priscus => 0,
        Title::Independent { votes, .. }
        | Title::Laibon { votes, .. }
        | Title::Camarilla { votes, .. }
        | Title::Votes(votes) => votes,
    }
}

/// Source paying to play a card requiring a basic Discipline its vampire lacks
/// (`GameState::grant_payers`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GrantPayer {
    Card(CardId),
    Printed(MinionId),
}

/// Context read by a vampire's printed modifiers (`GameState::printed_mod`).
#[derive(Clone, Copy, Debug, Default)]
pub struct PrintedCtx {
    pub kind: Option<ActionKind>,
    /// Action made into a hunt by a card (`ActionCtx::card_hunt`).
    pub card_hunt: bool,
    pub directed: Option<bool>,
    pub opponent: Option<MinionId>,
    pub card: Option<(u16, u8)>,
    pub target: Option<SeatId>,
    /// Every Methuselah the action is directed at, `target` among
    /// them (PIB 20150526).
    pub targets: crate::ids::SeatSet,
    /// Not acting: dual-type card played as a reaction (PIB 20150924-2).
    pub reacting: bool,
    /// Combat round strength is read in; 0 out of combat.
    pub round: u8,
    /// Action granted by the modified vampire's own text.
    pub own_printed: bool,
    pub equip_weapon: bool,
    pub equip_action: bool,
    pub employ_action: bool,
    pub recruit_action: bool,
    pub enters_combat: bool,
    pub puts_vampire_in_play: bool,
    /// LIBRARY index of the in-play card the action targets.
    pub target_card: Option<u16>,
    pub burned_card: Option<CardId>,
    /// Vampire calling the referendum votes are read in.
    pub calling: Option<MinionId>,
    pub referendum_title: Option<crate::crypt::Title>,
    pub target_minions: [Option<MinionId>; 2],
    pub master_phase_of: Option<SeatId>,
    /// Action library card and mode played; `None` for a granted action.
    pub action_card: Option<(u16, u8)>,
    /// Granted ability declaring the action.
    pub action_ability: Option<(cards::AbilitySource, u8)>,
    /// Labels of the ally or retainer entering play.
    pub entrant: crate::StaticSlice<Label>,
}

impl PrintedCtx {
    pub fn is_hunt(&self) -> bool {
        self.kind
            .is_some_and(|k| crate::actions::is_hunt(k, self.card_hunt))
    }
}

/// Printed card-cost reductions (`GameState::printed_cost_off`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
pub struct CostOff {
    pub pool: u8,
    pub blood: u8,
    pub either: u8,
    /// Blood surcharge added instead (negative `Stat::BloodCostOff`).
    pub blood_extra: u8,
}

impl CostOff {
    pub fn apply(self, pool: &mut i32, blood: &mut u8) {
        *pool = (*pool - self.pool as i32).max(0);
        *blood = blood.saturating_sub(self.blood) + self.blood_extra;
        crate::plays::reduce(pool, blood, self.either);
    }
}

/// Ally is a library card in play (`id`, `CardInPlay::body`) with its entering
/// type line (`body`; rulebook "Ally cards", advanced rules 5.5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
pub enum MinionKind {
    Vampire(u16),
    /// Imbued (CRYPT index): mortal ally from crypt, blood as life
    /// (rulebook "Appendix: Imbued Rules" 1).
    Imbued(u16),
    /// Temporary 9-capacity clanless Independent infernal vampire (4 strength,
    /// 3 bleed, `beast_disciplines`).
    GreatBeast {
        card: u16,
        id: CardId,
    },
    /// Block-only 9-capacity infernal vampire with +2 intercept during
    /// the attempt, 0 blood.
    Fury {
        card: u16,
        id: CardId,
    },
    Ally {
        card: u16,
        id: CardId,
        body: Body,
    },
    /// Library card in play as a vampire: only `born` applies; card's own name,
    /// type, and text are inert (advanced rules 1.4, 5.1.3).
    Created {
        card: u16,
        id: CardId,
        /// `None` when copying a clanless vampire.
        #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
        clan: Option<crate::StaticStr>,
        sect: Sect,
        #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_ref"))]
        born: crate::StaticRef<Born>,
    },
    /// Nameless, textless ghoul ally (`source`): no card in play, no contest
    /// (LSJ 20040623); removed on leave.
    Token {
        card: u16,
        body: Body,
        source: CardId,
    },
    /// Imbued (CRYPT index) raised as an ally (LSJ 20100211): keeps card/text,
    /// not imbued (no creed/virtue/conviction), 1 strength, 1 bleed.
    CryptAlly(u16),
    /// Minion card in play representing an ally (`of`), own text inert: `card`
    /// is CRYPT if `crypt`, else LIBRARY.
    Represented {
        card: u16,
        crypt: bool,
        body: Body,
        #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_ref"))]
        of: crate::StaticRef<Represent>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub struct Represent {
    pub subtype: crate::library::Label,
    /// `None` uses the represented card's capacity.
    pub life: Option<u8>,
    pub strength: u8,
    pub bleed: u8,
    pub stealth: u8,
    /// Unique: card's name is in play and contested (LSJ 20070928-2).
    pub named: bool,
    /// Can enter combat with a minion as a Ⓓ action.
    pub rush: bool,
}

#[cfg(feature = "snapshot")]
impl Default for Represent {
    fn default() -> Self {
        Represent {
            subtype: Label::Mortal,
            life: None,
            strength: 0,
            bleed: 0,
            stealth: 0,
            named: false,
            rush: false,
        }
    }
}

/// Traits of a created vampire beyond clan and sect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub struct Born {
    pub capacity: u8,
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    pub disciplines: crate::StaticSlice<crate::StaticStr>,
    pub blood_cursed: bool,
    pub unique: bool,
}

#[cfg(feature = "snapshot")]
impl Default for Born {
    fn default() -> Self {
        NEWBORN
    }
}

/// `unique` hashed only when set to preserve fuzz golden hashes.
impl std::hash::Hash for Born {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.capacity.hash(h);
        self.disciplines.hash(h);
        self.blood_cursed.hash(h);
        if self.unique {
            self.unique.hash(h);
        }
    }
}

/// 1-capacity vampire with no Disciplines.
pub const NEWBORN: Born = Born {
    capacity: 1,
    disciplines: &[],
    blood_cursed: false,
    unique: false,
};

pub fn master_disciplines(pile: &[u16]) -> Vec<u16> {
    distinct(pile, |c| {
        let l = &LIBRARY[c as usize];
        l.types.contains(&CardType::Master) && l.labels.contains(&Label::Discipline)
    })
}

/// Gargoyle templates: Fortitude, Potence, Visceratika, flight, indexed
/// by `capacity - 1`.
pub static RECRUITED_GARGOYLES: [Born; 11] = {
    let mut out = [NEWBORN; 11];
    let mut i = 0;
    while i < 11 {
        out[i] = Born {
            capacity: i as u8 + 1,
            disciplines: &["for", "pot", "vis", "FLIGHT"],
            blood_cursed: false,
            unique: false,
        };
        i += 1;
    }
    out
};

/// 1-capacity vampires with 1 level of a Discipline, indexed by
/// `cards::DISCIPLINE_KEYS`.
pub static FLEDGLINGS: [Born; 34] = {
    let mut out = [NEWBORN; 34];
    let mut i = 0;
    while i < 34 {
        out[i] = Born {
            capacity: 1,
            disciplines: std::slice::from_ref(&FLEDGLING_KEYS[i]),
            blood_cursed: false,
            unique: false,
        };
        i += 1;
    }
    out
};

static FLEDGLING_KEYS: [&str; 34] = crate::cards::DISCIPLINE_KEYS;

pub fn fledgling(tag: &str) -> &'static Born {
    crate::cards::DISCIPLINE_KEYS
        .iter()
        .position(|k| k.eq_ignore_ascii_case(tag))
        .map_or(&NEWBORN, |i| &FLEDGLINGS[i])
}

impl MinionKind {
    pub fn ally_card(self) -> Option<u16> {
        match self {
            MinionKind::Ally { card, .. } => Some(card),
            MinionKind::Vampire(_)
            | MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Represented { .. }
            | MinionKind::Created { .. }
            | MinionKind::Token { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }
}

/// Scheduled discard-phase unlock: clan, blood, and granting card/copy
/// (untracked cause, outside game identity).
pub type DiscardUnlock = (crate::StaticStr, u8, Untracked<Option<(u16, CopyId)>>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
pub enum PendingDiscardUnlock {
    Always,
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_str"))]
    IfClan(crate::StaticStr),
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_str"))]
    MayIfClan(crate::StaticStr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum TempUntil {
    /// End of controller's turn, skipping `u8` extra turn ends.
    EndOfTurn(u8),
    Unlock,
    /// Giver's next unlock phase (LSJ 20010622).
    GiversUnlock,
    MinionPhaseEnd,
    /// End of next action, any minion's (`2` if taken mid-action, `1` after;
    /// rules-qa 124.218), else end of turn.
    ActionEnd(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct TempControl {
    pub from: SeatId,
    pub until: TempUntil,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
pub struct Minion {
    /// `GameState::entry_clock` at last entry (0 out of play); merges and
    /// control changes do not update it.
    pub entered_at: u32,
    pub owner: SeatId,
    /// Card copy for vampires and tokens; others use `GameState::minion_copy`.
    pub copy: Untracked<CopyId>,
    pub kind: MinionKind,
    /// Vampire blood or ally life (advanced rules 5.5.1: allies have life,
    /// never pay blood costs).
    pub blood: u8,
    /// Blood or life lost since current action declared, from any cause.
    pub blood_lost_action: Sparse,
    pub locked: bool,
    pub in_torpor: bool,
    /// Imbued at 0 life in incapacitated region: controlled, not ready
    /// (rulebook "Appendix: Imbued Rules" 5).
    pub incapacitated: bool,
    /// Conviction played on this imbued this unlock phase (one each,
    /// rulebook "Appendix: Imbued Rules" 2).
    pub conviction_played: bool,
    pub in_play: bool,
    /// Face down and out of play, blood kept (rulebook "Contested Cards").
    pub contested: bool,
    /// Contested yet in play and usable (`Format::TwoPlayer` crypt card);
    /// upkeep due each unlock phase.
    pub contested_in_play: bool,
    /// Out of play with cards/counters, keeping effects. `in_play` stays true:
    /// callers must also exclude this or use `present()`.
    pub out_of_play: bool,
    pub title_contested: bool,
    /// Disease counter (at most one).
    pub disease: bool,
    pub pox: u8,
    /// Printed title permanently lost: yielded, stolen, or replaced
    /// (rulebook "Vampiric Sects": one title per vampire).
    pub title_lost: bool,
    /// Title gained without a card; title cards represent their own
    /// (`GameState::claimed_title`).
    pub granted_title: Option<Title>,
    /// NRA bleed cap (spec §3.5.2).
    pub bled_this_turn: bool,
    pub attempted_this_turn: bool,
    /// Action succeeded this turn, including fizzles (LSJ 20070411).
    pub succeeded_this_turn: bool,
    /// Extra bleeds allowed this turn beyond the NRA cap.
    pub extra_bleeds: u8,
    pub referendum_passed_turn: bool,
    /// One political action per minion per turn (rulebook "Political Action";
    /// NRA on resolution, spec §3.5.2).
    pub political_this_turn: bool,
    pub recruited_ally_this_turn: bool,
    pub hunting_ground_fed: bool,
    /// Skips normal unlock on its next unlock phase; cleared then.
    pub skip_unlock: bool,
    pub torpor_after_combat: bool,
    /// Actions performed this turn that reached resolution (NRA, spec §3.5.2).
    pub acted: Vec<ActionId>,
    /// Action cards repeatable this turn, one entry per granted repeat.
    pub repeats: Vec<u16>,
    /// Targets where a two-action ability has completed one action, with turn.
    pub progress: Vec<(MinionId, u32)>,
    /// Cannot act this turn: recruited (rulebook "Recruit Ally"; otherwise put
    /// in play can, advanced rules 5.5.4) or barred by a card.
    pub recruited: bool,
    pub recruits_this_turn: u8,
    /// Once-each-combat "play as a vampire" grant spent this combat.
    pub as_vampire_spent: bool,
    /// Turn its once-each-turn "play as a vampire" grant was spent.
    pub as_vampire_turn: SparseOption<u32>,
    /// Card names played under `Limit::BetweenUnlockPhases`.
    pub played_since_unlock: Vec<u16>,
    /// Cannot gain life; any life it would gain goes to the blood bank.
    pub no_life_gain: bool,
    /// Unlock scheduled for the next discard phase; cleared by that phase.
    pub pending_discard_unlock: Option<PendingDiscardUnlock>,
    pub gained_black_hand: bool,
    /// Lasting modifiers until `Expiry`, paired with the seat whose
    /// phase expires them.
    pub timed: Vec<(crate::cards::Lasting, Expiry, SeatId)>,
    /// Stealth granted to its next action this turn, consumed on declaration.
    pub next_action_stealth: u8,
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub chosen_circle: Option<crate::StaticStr>,
    /// Scheduled discard-phase unlock: required clan, blood cost (0 if
    /// unconditional), and granting card/copy.
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::opt_discard_unlock")
    )]
    pub discard_unlock: Option<DiscardUnlock>,
    /// Corruption counters by owning Methuselah; preserved if banished
    /// (owner, 2026-09-26: spec §5.1.1).
    pub corruption: Vec<(SeatId, u8)>,
    /// Graft counters: any count >= 1 counts once (LSJ 20070306).
    pub grafts: u8,
    /// Committed diablerie: ignores Gehenna-event penalties until another
    /// Gehenna event is played.
    pub diablerie_shield: bool,
    /// Successful bleeds: `(turn, target_seat, amount)`.
    pub bleeds: Vec<(u32, SeatId, u8)>,
    pub made_red_list: bool,
    pub red_list_lifted: Sparse,
    /// Committed diableries: `(turn, victim_clan_at_diablerie)`.
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_vec_u32_opt_str")
    )]
    pub diableries: SparseVec<(u32, Option<crate::StaticStr>)>,
    /// Non-Red List vampires burned: `(turn, controller_then)` (LSJ 20090923:
    /// in combat, opposing minion).
    pub burned_vampires: Unhashed<Vec<(u32, SeatId)>>,
    /// Turn of last successful hunt
    /// (`Engine::successful_hunt_riders`, rules-qa 89.1).
    pub hunted_turn: Option<u32>,
    /// `GameState::action_serial` of last successful hunt.
    pub hunted_action: Unhashed<u32>,
    /// Turn it last played a card requiring a Discipline.
    pub discipline_card_turn: Option<u32>,
    pub diablerized_older: bool,
    pub hunted: bool,
    /// Cannot act, block, or play cards while this vampire is not ready.
    pub tethered_to: Option<MinionId>,
    /// Clan a created vampire is enslaved to; crypt vampires use
    /// `CryptCard::slave`.
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub slave_of: Option<crate::StaticStr>,
    pub freed_slave: bool,
    pub temp: Option<TempControl>,
    /// Minion's owner after a permanent control change (`take_for_good`):
    /// ash heap destination.
    pub origin: Option<SeatId>,
    pub sect_override: Option<Sect>,
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::vec_static_str"))]
    pub gained_levels: Vec<crate::StaticStr>,
    /// Clot counters: send to torpor or burn each unlock phase.
    pub clots: u8,
    /// Methuselah whose effect moved the last clot here (sets capacity reader
    /// for "older" rescuers).
    pub clots_by: Option<SeatId>,
    /// Clan/sect override while attached: overrides underlying clan/sect
    /// (LSJ 20100811), fixed at play and moving with card (LSJ 20070707).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::opt_str_sect_card")
    )]
    pub deranged: Option<(crate::StaticStr, Sect, CardId)>,
    /// Sect overrides in arrival order, latest wins
    /// (`GameState::considered_sect`; LSJ 20100811, ANK 20190619).
    pub considered: SparseVec<(Sect, CardId)>,
    /// Clan overrides in arrival order once a clan-only override joins, latest
    /// wins (LSJ 20021209, adv. §5.9.2; `Engine::clan_override`).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_vec_str_card")
    )]
    pub clan_overrides: SparseVec<(crate::StaticStr, CardId)>,
    /// Taint counters: at 2, burned and vampire becomes infernal.
    pub taint: u8,
    /// Permanent clan change; temporary overrides still layer over it while
    /// attached (advanced rules §5.9).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub clan_change: Option<crate::StaticStr>,
    pub pact: u8,
    /// Permanent capacity loss; never drops below 1 (RTR 19990712).
    pub capacity_less: u8,
    /// Copied vampire's capacity and Discipline levels
    /// (`cards::DISCIPLINE_KEYS`), snapshotted on resolution (ANK 20170226).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_copy_of"))]
    pub copy_of: Option<(u8, [u8; crate::cards::DISCIPLINE_KEYS.len()])>,
    /// Original vampire this copy came from: if any leaves the ready region,
    /// the others burn (LSJ 20050117).
    pub dual_of: Option<MinionId>,
    pub made_infernal: bool,
    pub made_sterile: Sparse,
    /// Merged base crypt card (rulebook "Advanced"); its text still applies
    /// (`cards::vampire_of`).
    pub merged: Option<u16>,
    pub merged_copy: Untracked<CopyId>,
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::arr3_opt_static_str")
    )]
    pub beast_disciplines: [Option<crate::StaticStr>; 3],
    /// Sabbat path followed instead of printed path (Black Chantry, 2025-06-12:
    /// one at a time, `Choice::FollowPath`).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub path_override: Option<crate::StaticStr>,
    /// Must hunt this turn (as a 0-blood vampire) until it hunts or turn ends.
    pub must_hunt: bool,
    pub hostage: u8,
    pub torture: u8,
    pub nightmare: u8,
    /// Location bound as it entered play (`Effect::BindLocationOnEntry`).
    pub bound_location: SparseOption<CardId>,
    pub oaths: SparseVec<(MinionId, u8)>,
    /// 1: does not unlock normally while in torpor (LSJ 19980831); cleared
    /// on leaving torpor.
    pub no_unlock_in_torpor: Sparse,
    /// Once-per-game requirement tokens spent, paired with the card each paid
    /// for (`Stat::MeetsRequirementsOncePerGame`).
    pub met_once: SparseVec<(cards::MetKey, u16)>,
    /// `GameState::turn` at last entry, stamped alongside `entered_at`.
    pub entered_turn: Unhashed<u32>,
    /// Card was contested since last entry, including two-player contests.
    pub was_contested: Unhashed<bool>,
    /// Face-down cards moved onto it from controller's hand, playable only by
    /// it (`Effect::StorePickedOnHost`).
    pub stored: SparsePile,
    /// Pool controller burned for scarce penalty on leaving
    /// uncontrolled region.
    pub scarce_paid: Sparse,
    pub transfusion: SparseVec<(SeatId, u8)>,
    /// Recruit or employ action succeeded this turn.
    pub hired_this_turn: Unhashed<bool>,
    /// Printed-text counters on this minion, by kind.
    pub counters: SparseVec<(cards::MinionCounter, u8)>,
    /// Clan set by derangement counters as last settled against live capacity
    /// (`GameState::settle_counter_clans`).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_opt_static_str")
    )]
    pub counter_clan: SparseOption<&'static str>,
    /// Equipment cards equipped by successful equip actions this turn.
    pub equipped_this_turn: Unhashed<Vec<u16>>,
    /// Equip action succeeded this turn (even if nothing was equipped).
    pub equip_action_this_turn: Unhashed<bool>,
}

#[cfg(feature = "snapshot")]
impl Default for Minion {
    fn default() -> Self {
        Minion::new(SeatId(0), MinionKind::Vampire(0), 0)
    }
}

/// Identity of an action for the no-repeat-action rule (spec §3.5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum ActionId {
    /// Action card played from hand, keyed by printed name.
    Card(u16),
    /// Action granted by a card in play: same copy and ability
    /// index (LSJ 20100909).
    InPlay(CardId, u8),
    /// Vampire's printed action by minion and ability index (spec §3.8.1).
    Printed(MinionId, u8),
    /// Rulebook action and target, recorded only where barred from repeat;
    /// otherwise repeatable (LSJ 20060522).
    Rulebook(ActionKind, Option<MinionId>),
}

impl ActionId {
    pub fn same(self, other: ActionId) -> bool {
        match (self, other) {
            (ActionId::Card(a), ActionId::Card(b)) => {
                LIBRARY[a as usize].name == LIBRARY[b as usize].name
            }
            (ActionId::InPlay(a, i), ActionId::InPlay(b, j)) => a == b && i == j,
            (ActionId::Printed(m, a), ActionId::Printed(n, b)) => m == n && a == b,
            (ActionId::Rulebook(k, a), ActionId::Rulebook(l, b)) => k == l && a == b,
            _ => false,
        }
    }
}

impl Minion {
    pub fn temp_from(&self) -> Option<SeatId> {
        self.temp.map(|t| t.from)
    }

    /// Owner's seat (ash heap destination), regardless of current controller.
    pub fn owner_seat(&self) -> SeatId {
        self.origin.or(self.temp_from()).unwrap_or(self.owner)
    }

    /// Permanent control change to `s`: preserves `origin` (owner) and ends
    /// temporary control.
    pub fn take_for_good(&mut self, s: SeatId) {
        let origin = self.owner_seat();
        self.origin = (origin != s).then_some(origin);
        self.temp = None;
        self.owner = s;
    }

    pub fn is_expelled(&self) -> bool {
        self.timed
            .iter()
            .any(|&(l, ..)| l == crate::cards::Lasting::Expelled)
    }

    pub fn is_as_mortal_ally(&self) -> bool {
        self.timed
            .iter()
            .any(|&(l, ..)| l == crate::cards::Lasting::AsMortalAlly)
    }

    /// Whether it may bleed this turn under the NRA cap and extra-bleed
    /// grants (spec §3.5.2).
    pub fn may_bleed(&self) -> bool {
        !self.bled_this_turn || self.extra_bleeds > 0
    }

    pub fn mark_bled(&mut self) {
        if self.bled_this_turn {
            self.extra_bleeds = self.extra_bleeds.saturating_sub(1);
        }
        self.bled_this_turn = true;
    }

    pub fn oaths_from(&self, giver: MinionId) -> u8 {
        self.oaths
            .0
            .iter()
            .find(|&&(g, _)| g == giver)
            .map_or(0, |&(_, n)| n)
    }

    pub fn add_oath(&mut self, giver: MinionId) {
        match self.oaths.0.iter_mut().find(|(g, _)| *g == giver) {
            Some((_, n)) => *n = n.saturating_add(1),
            None => self.oaths.0.push((giver, 1)),
        }
    }

    pub fn corruption_of(&self, seat: SeatId) -> u8 {
        self.corruption
            .iter()
            .find(|(s, _)| *s == seat)
            .map_or(0, |&(_, n)| n)
    }

    pub fn add_corruption(&mut self, seat: SeatId, n: u8) {
        match self.corruption.iter_mut().find(|(s, _)| *s == seat) {
            Some((_, k)) => *k += n,
            None => self.corruption.push((seat, n)),
        }
    }

    fn burn_corruption(&mut self, seat: SeatId, n: u8) {
        if let Some((_, k)) = self.corruption.iter_mut().find(|(s, _)| *s == seat) {
            *k = k.saturating_sub(n);
        }
        self.corruption.retain(|&(_, k)| k > 0);
    }

    pub fn new(owner: SeatId, kind: MinionKind, blood: u8) -> Minion {
        Minion {
            owner,
            copy: Untracked(CopyId::NONE),
            kind,
            blood,
            blood_lost_action: Sparse(0),
            locked: false,
            in_torpor: false,
            incapacitated: false,
            conviction_played: false,
            in_play: true,
            contested: false,
            contested_in_play: false,
            out_of_play: false,
            title_contested: false,
            disease: false,
            pox: 0,
            title_lost: false,
            granted_title: None,
            bled_this_turn: false,
            attempted_this_turn: false,
            succeeded_this_turn: false,
            extra_bleeds: 0,
            referendum_passed_turn: false,
            political_this_turn: false,
            recruited_ally_this_turn: false,
            hunting_ground_fed: false,
            skip_unlock: false,
            torpor_after_combat: false,
            acted: Vec::new(),
            repeats: Vec::new(),
            progress: Vec::new(),
            recruited: false,
            recruits_this_turn: 0,
            as_vampire_spent: false,
            as_vampire_turn: SparseOption(None),
            played_since_unlock: Vec::new(),
            pending_discard_unlock: None,
            gained_black_hand: false,
            timed: Vec::new(),
            next_action_stealth: 0,
            chosen_circle: None,
            discard_unlock: None,
            corruption: Vec::new(),
            grafts: 0,
            diablerie_shield: false,
            diableries: SparseVec::default(),
            burned_vampires: Unhashed(Vec::new()),
            hunted_turn: None,
            hunted_action: Unhashed(0),
            discipline_card_turn: None,
            diablerized_older: false,
            bleeds: Vec::new(),
            made_red_list: false,
            red_list_lifted: Sparse(0),
            hunted: false,
            gained_levels: Vec::new(),
            clots: 0,
            clots_by: None,
            tethered_to: None,
            slave_of: None,
            freed_slave: false,
            temp: None,
            origin: None,
            capacity_less: 0,
            copy_of: None,
            dual_of: None,
            pact: 0,
            made_infernal: false,
            made_sterile: Sparse(0),
            taint: 0,
            clan_change: None,
            deranged: None,
            considered: SparseVec::default(),
            clan_overrides: SparseVec::default(),
            sect_override: None,
            merged: None,
            merged_copy: Untracked(CopyId::NONE),
            beast_disciplines: [None; 3],
            path_override: None,
            no_life_gain: false,
            must_hunt: false,
            hostage: 0,
            torture: 0,
            nightmare: 0,
            bound_location: SparseOption(None),
            oaths: SparseVec(Vec::new()),
            no_unlock_in_torpor: Sparse(0),
            met_once: SparseVec(Vec::new()),
            entered_at: 0,
            entered_turn: Unhashed(0),
            was_contested: Unhashed(false),
            stored: SparsePile::default(),
            scarce_paid: Sparse(0),
            transfusion: SparseVec::default(),
            hired_this_turn: Unhashed(false),
            counters: SparseVec::default(),
            counter_clan: SparseOption(None),
            equipped_this_turn: Unhashed(Vec::new()),
            equip_action_this_turn: Unhashed(false),
        }
    }

    pub fn counter(&self, k: cards::MinionCounter) -> u8 {
        self.counters
            .0
            .iter()
            .find(|&&(c, _)| c == k)
            .map_or(0, |&(_, n)| n)
    }

    pub fn add_counter(&mut self, k: cards::MinionCounter, n: u8) {
        if n == 0 {
            return;
        }
        match self.counters.0.iter_mut().find(|(c, _)| *c == k) {
            Some((_, m)) => *m = m.saturating_add(n),
            None => self.counters.0.push((k, n)),
        }
    }

    pub fn sub_counter(&mut self, k: cards::MinionCounter, n: u8) {
        if let Some((_, m)) = self.counters.0.iter_mut().find(|(c, _)| *c == k) {
            *m = m.saturating_sub(n);
        }
        self.counters.0.retain(|&(_, m)| m > 0);
    }

    /// Vampire's crypt card; `None` for allies (no clan, sect, Disciplines,
    /// capacity, or title).
    pub fn vampire(&self) -> Option<&'static CryptCard> {
        match self.kind {
            MinionKind::Vampire(c) => Some(&CRYPT[c as usize]),
            MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Represented { .. }
            | MinionKind::Ally { .. }
            | MinionKind::Created { .. }
            | MinionKind::Token { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// CRYPT index for printed text (vampire, imbued, or raised imbued); `None`
    /// for library/represented/created.
    pub fn crypt_card(&self) -> Option<u16> {
        match self.kind {
            MinionKind::Vampire(c) | MinionKind::Imbued(c) | MinionKind::CryptAlly(c) => Some(c),
            MinionKind::Ally { .. }
            | MinionKind::Represented { .. }
            | MinionKind::Created { .. }
            | MinionKind::Token { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// Ally check: library ally, token, imbued
    /// (rulebook "Appendix: Imbued Rules" 1), raised, represented, or
    /// treated as mortal ally.
    pub fn is_ally(&self) -> bool {
        matches!(
            self.kind,
            MinionKind::Ally { .. }
                | MinionKind::Token { .. }
                | MinionKind::Imbued(_)
                | MinionKind::CryptAlly(_)
                | MinionKind::Represented { .. }
        ) || self.is_as_mortal_ally()
    }

    /// Imbued check (rulebook "Appendix: Imbued Rules").
    pub fn is_imbued(&self) -> bool {
        matches!(self.kind, MinionKind::Imbued(_))
    }

    /// Returns blood to bank on leaving play without triggering
    /// loss (rules-qa 90.9).
    pub fn clear_blood(&mut self) {
        self.blood = 0;
    }

    /// Sets blood/life to at least `b` without noting a gain
    /// (`GameState::set_blood` notes gains).
    pub fn raise_blood(&mut self, b: u8) {
        debug_assert!(
            b >= self.blood,
            "raise_blood lowering {} to {b}",
            self.blood
        );
        self.blood = b;
    }

    pub fn is_vampire(&self) -> bool {
        !self.is_ally()
    }

    pub fn ally_id(&self) -> Option<CardId> {
        match self.kind {
            MinionKind::Ally { id, .. } => Some(id),
            MinionKind::Vampire(_)
            | MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Represented { .. }
            | MinionKind::Created { .. }
            | MinionKind::Token { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// Printed contest name; a created vampire's name is for display only
    /// (advanced rules 5.1.3).
    pub fn name(&self) -> &'static str {
        match self.kind {
            MinionKind::Vampire(c) | MinionKind::Imbued(c) | MinionKind::CryptAlly(c) => {
                CRYPT[c as usize].name
            }
            MinionKind::Ally { card, .. }
            | MinionKind::Created { card, .. }
            | MinionKind::GreatBeast { card, .. }
            | MinionKind::Fury { card, .. } => LIBRARY[card as usize].name,
            // Nameless: card name is ignored (LSJ 20040623).
            MinionKind::Token { .. } => "",
            MinionKind::Represented {
                card, crypt, of, ..
            } => match (of.named, crypt) {
                (false, _) => "",
                (true, true) => CRYPT[card as usize].name,
                (true, false) => LIBRARY[card as usize].name,
            },
        }
    }

    /// Printed or chosen circle; `None` is a circle of one (LSJ 20020609).
    pub fn circle(&self) -> Option<&'static str> {
        match self.kind {
            MinionKind::Vampire(c) => CRYPT[c as usize].circle.or(self.chosen_circle),
            _ => None,
        }
    }

    /// Clan set by an effect; a printed title of another clan remains.
    pub fn overridden_clan(&self) -> Option<&'static str> {
        if self.is_ally() {
            return None;
        }
        self.clan_overrides
            .0
            .last()
            .map(|o| o.0)
            .or(self.deranged.map(|d| d.0))
            .or(self.clan_change)
    }

    pub fn clan(&self) -> Option<&'static str> {
        if let Some(&(clan, _)) = self.clan_overrides.0.last().filter(|_| !self.is_ally()) {
            return Some(clan);
        }
        if let Some((clan, ..)) = self.deranged.filter(|_| !self.is_ally()) {
            return Some(clan);
        }
        // Derangement counters, under card clan overrides (owner, 2026-11-20).
        if let Some(clan) = self.counter_clan.0.filter(|_| !self.is_ally()) {
            return Some(clan);
        }
        if let Some(clan) = self.clan_change.filter(|_| !self.is_ally()) {
            return Some(clan);
        }
        match self.kind {
            MinionKind::Vampire(c) => Some(CRYPT[c as usize].clan),
            MinionKind::Created { clan, .. } => clan,
            // Clanless; imbued creed is `GameState::creed` (matched
            // by `clan_or_creed`).
            MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Ally { .. }
            | MinionKind::Token { .. }
            | MinionKind::Represented { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// Followed path, before sect benefits (`GameState::follows` checks sect).
    pub fn path(&self) -> Option<&'static str> {
        match self.kind {
            MinionKind::Vampire(c) => self.path_override.or(CRYPT[c as usize].path),
            _ if self.is_vampire() => self.path_override,
            _ => None,
        }
    }

    /// Actual sect under any override: what a sect change modifies
    /// (LSJ 20100811, ANK 20190619); `None` for allies.
    pub fn actual_sect(&self) -> Option<Sect> {
        if self.sect_override.is_some() && !self.is_ally() {
            return self.sect_override;
        }
        match self.kind {
            // Merged: uses [MERGED] sect text (ANK 20180524).
            MinionKind::Vampire(c) => self
                .merged
                .and(CRYPT[c as usize].merged_sect)
                .or(CRYPT[c as usize].sect),
            MinionKind::Created { sect, .. } => Some(sect),
            MinionKind::GreatBeast { .. } => Some(Sect::Independent),
            MinionKind::Ally { .. }
            | MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Token { .. }
            | MinionKind::Represented { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// Own sect before global effects (`GameState::sect_of`): card override
    /// else `actual_sect`; `None` for allies.
    pub fn underlying_sect(&self) -> Option<Sect> {
        if let Some((_, sect, _)) = self.deranged.filter(|_| !self.is_ally()) {
            return Some(sect);
        }
        self.actual_sect()
    }

    /// Printed Disciplines (lowercase inferior, uppercase superior); allies
    /// only print Flight (`Label::Flight`).
    pub fn printed_disciplines(&self) -> &'static [&'static str] {
        match self.kind {
            MinionKind::Created { born, .. } => born.disciplines,
            MinionKind::Ally { card, .. }
                if LIBRARY[card as usize]
                    .labels
                    .contains(&crate::library::Label::Flight) =>
            {
                &["FLIGHT"]
            }
            // An imbued's virtues.
            MinionKind::Imbued(c) => CRYPT[c as usize].disciplines,
            _ => self.vampire().map_or(&[], |v| v.disciplines),
        }
    }

    /// Printed title; if merged, advanced card ([MERGED]) takes precedence
    /// (rulebook "Advanced").
    pub fn printed_title(&self) -> Title {
        let printed = self.vampire().map_or(Title::None, |v| v.title);
        match (self.merged, self.vampire()) {
            (Some(base), Some(v)) => v.merged_title.unwrap_or(if printed == Title::None {
                CRYPT[base as usize].title
            } else {
                printed
            }),
            _ => printed,
        }
    }

    /// Capacity before in-play modifiers (`GameState::capacity_of`); `None` for
    /// allies (life uncapped, advanced rules 5.5.2).
    pub fn printed_capacity(&self) -> Option<u8> {
        if let Some((cap, _)) = self.copy_of {
            return Some(cap.saturating_sub(self.capacity_less).max(1));
        }
        let printed = match self.kind {
            MinionKind::Vampire(c) => Some(CRYPT[c as usize].capacity),
            MinionKind::Created { born, .. } => Some(born.capacity),
            MinionKind::GreatBeast { .. } | MinionKind::Fury { .. } => Some(9),
            MinionKind::Ally { .. }
            | MinionKind::Token { .. }
            | MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Represented { .. } => None,
        };
        // Only capacity reductions floor at 1; 0-capacity created stay 0.
        printed.map(|c| {
            if self.capacity_less == 0 {
                c
            } else {
                c.saturating_sub(self.capacity_less).max(1)
            }
        })
    }

    /// In play and uncontested.
    pub fn present(&self) -> bool {
        self.in_play && !self.contested && !self.out_of_play
    }

    pub fn ready(&self) -> bool {
        self.present() && !self.in_torpor && !self.incapacitated
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
pub struct CardInPlay {
    pub card: u16,
    /// Uncontrolled slot `(seat, idx)` (shifted on `take_slot`), moving to host
    /// when vampire enters play. Two copies occupy two slots.
    pub on_slot: Option<(SeatId, u8)>,
    pub copy: Untracked<CopyId>,
    /// Owning Methuselah (ash heap destination on leaving play).
    pub owner: SeatId,
    /// Controlling Methuselah (for minion cards on a minion, use
    /// `card_controller`).
    pub controller: SeatId,
    /// Stolen while attached to another's minion (owner, rules-qa 131.3): 1
    /// overrides host-derived control.
    pub controller_override: Sparse,
    pub host: Option<MinionId>,
    /// Ally minion this card represents (distinct from `host`; controller
    /// follows the minion).
    pub body: Option<MinionId>,
    /// Mode/version chosen at entry (decided by Discipline level
    /// used, RTR 19941109).
    pub mode: u8,
    /// Minion that played this card when its text refers to it.
    pub by: Option<MinionId>,
    pub in_play: bool,
    /// Contested: out of play with layers suspended
    /// (rulebook "Contested Cards"; spec §1.13.3).
    pub contested: bool,
    /// Out of play alongside its host minion (`Engine::cards_out_with`).
    pub out_of_play: bool,
    pub locked: bool,
    /// 1 until controller's next unlock phase clears it (skips normal unlock).
    pub skip_unlock: Sparse,
    pub counters: u8,
    /// Stored library cards, top last; burned with the card (LSJ 20021128).
    pub stored: Pile,
    /// Lasting effect of a card in the ash heap: burning moves no card
    /// (owner, 2026-09-26: rules-qa 21.1).
    pub effect_only: bool,
    /// Methuselahs its action targeted; retained if one is ousted.
    pub against: crate::ids::SeatSet,
    /// Game turn this card entered play.
    pub entered: u32,
    /// `GameState::action_serial` at entry, or when equipped via steal (no
    /// counter on equip, LSJ 20100207-2).
    pub entered_action: u32,
    /// Removed from game whenever it would burn.
    pub removed_when_burned: bool,
    /// Owner of the card stored on this card, if not controller.
    pub stored_owner: Option<SeatId>,
    /// Vampire held face up and out of play on this card, with owner.
    pub held_vampire: Option<(u16, Untracked<CopyId>, SeatId)>,
    /// Fixed X value chosen as the card was played (advanced rules §2.5.3).
    pub fixed_x: u8,
    /// Discipline chosen when played (`Modifier::ChosenDisciplineLevel`).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub discipline: Option<crate::StaticStr>,
    /// Host's prior sect and new sect; reverts when card leaves unless replaced
    /// since (owner, 2026-10-28: rules-qa 104.3).
    pub sect_change: Option<(Option<crate::crypt::Sect>, crate::crypt::Sect)>,
    /// Chosen vampires, remembered across leaving and re-entering play
    /// (advanced rules 6.4.3).
    pub chosen: Vec<MinionId>,
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub chosen_circle: Option<crate::StaticStr>,
    /// In uncontrolled region with training counters (out of play).
    pub training: bool,
    /// Turn once-each-turn effect was spent (0 if never).
    pub spent_turn: u32,
    /// Card's own delayed-replacement hold in `Seat::held`.
    pub hold: Option<(SeatId, Release)>,
    /// Card in play it is attached to: burns if host card leaves.
    pub on_card: Option<CardId>,
    /// Chosen crypt card in its player's uncontrolled region.
    pub chosen_crypt: Option<u16>,
    /// Copy of `chosen_crypt` to distinguish duplicate slots
    /// (`GameState::chosen_slot`).
    pub chosen_copy: Untracked<CopyId>,
    /// Pathos counters, distinct from retainer life (`Engine::wane_pathos`).
    pub pathos: Sparse,
    /// Methuselah whose unlock phase burns pathos counters, if not controller
    /// (D11; rules-qa 17.4).
    pub pathos_seat: SparseOption<SeatId>,
    pub named: SparseOption<u16>,
    /// Pool controller burned by this card's effect.
    pub tally: Sparse,
    /// Retainer subtype gained on another minion.
    pub became: SparseOption<crate::library::Label>,
    /// In-play card chosen on resolution.
    pub chosen_card: SparseOption<CardId>,
    /// Starting life gained above its mode's printed life.
    pub extra_life: Sparse,
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_opt_static_str")
    )]
    pub chosen_clan: SparseOption<&'static str>,
    /// Host's prior and new clan; reverts on leave unless replaced since (as
    /// `sect_change`, rules-qa 104.3).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_opt_opt_str_str")
    )]
    pub clan_change: SparseOption<(Option<&'static str>, &'static str)>,
    /// Title computed at entry, overriding `cards::card_title`.
    pub title: SparseOption<Title>,
    /// Vandal counters, distinct from own counters (LSJ 20011126: counter type
    /// is game state; `Engine::settle_bound_burns`).
    pub vandal: Sparse,
    /// Card it contests as (regardless of uniqueness, LSJ 20010613).
    pub contests_as: SparseOption<CardId>,
    /// Seat whose card took its last counter, attributing the
    /// empty-burn (LSJ 20001121).
    pub emptied_by: SparseOption<SeatId>,
}

impl CardInPlay {
    /// Test fixture: enters play with no copy (`entering`).
    #[cfg(feature = "fixtures")]
    pub fn new(card: u16, owner: SeatId, host: Option<MinionId>, mode: u8) -> Self {
        Self::entering(card, CopyId::NONE, owner, host, mode)
    }

    pub fn entering(
        card: u16,
        copy: CopyId,
        owner: SeatId,
        host: Option<MinionId>,
        mode: u8,
    ) -> Self {
        CardInPlay {
            card,
            on_slot: None,
            copy: Untracked(copy),
            owner,
            controller: owner,
            controller_override: Sparse(0),
            host,
            body: None,
            mode,
            by: None,
            in_play: true,
            out_of_play: false,
            contested: false,
            locked: false,
            skip_unlock: Sparse(0),
            counters: 0,
            stored: Pile::new(),
            effect_only: false,
            against: Default::default(),
            entered: 0,
            entered_action: 0,
            removed_when_burned: false,
            stored_owner: None,
            held_vampire: None,
            fixed_x: 0,
            spent_turn: 0,
            hold: None,
            on_card: None,
            chosen_crypt: None,
            chosen_copy: Untracked(CopyId::NONE),
            pathos: Sparse(0),
            pathos_seat: SparseOption(None),
            discipline: None,
            sect_change: None,
            chosen: Vec::new(),
            chosen_circle: None,
            training: false,
            named: SparseOption(None),
            tally: Sparse(0),
            became: SparseOption(None),
            chosen_card: SparseOption(None),
            extra_life: Sparse(0),
            chosen_clan: SparseOption(None),
            clan_change: SparseOption(None),
            title: SparseOption(None),
            vandal: Sparse(0),
            contests_as: SparseOption(None),
            emptied_by: SparseOption(None),
        }
    }

    /// Computed title if set, else card's printed title.
    pub fn represented_title(&self) -> Option<Title> {
        self.title.0.or_else(|| cards::card_title(self.card))
    }

    /// In play and uncontested.
    pub fn present(&self) -> bool {
        self.in_play && !self.contested && !self.out_of_play
    }

    /// Minion bearing this card's `Actor::Host` abilities (host or ally body).
    pub fn bearer(&self) -> Option<MinionId> {
        self.host.or(self.body)
    }
}

#[cfg(feature = "snapshot")]
impl Default for CardInPlay {
    fn default() -> Self {
        CardInPlay::entering(0, CopyId::NONE, SeatId(0), None, 0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "snapshot",
    derive(Default, serde::Serialize, serde::Deserialize)
)]
pub struct CardId(pub u32);

/// Virtual-hand source for a combat card played from ash heap as from hand.
pub const ASH_PLAY: CardId = CardId(u32::MAX);

/// Virtual-hand source for a conviction played from ash heap in unlock phase
/// (rulebook "Appendix: Imbued Rules" 2): not removed on burn.
pub const ASH_UNLOCK: CardId = CardId(u32::MAX - 1);

/// Virtual-hand source for an ash-heap action played as next action
/// (`Seat::next_from_ash`).
pub const ASH_NEXT_ACTION: CardId = CardId(u32::MAX - 18);

/// Virtual-hand source for an aim card played from library
/// (`Side::library_aim`).
pub const LIBRARY_PLAY: CardId = CardId(u32::MAX - 19);

/// Virtual-hand source for a minion's granted play from its player's ash heap
/// (`Stat::PlaysFromOwnAsh`).
pub const ASH_GRANTED: CardId = CardId(u32::MAX - 20);

/// Synthetic `Minion::considered` ID for allegiance counters
/// (`GameState::considered_sect`).
pub const ALLEGIANCE: CardId = CardId(u32::MAX - 40);

/// Crypt card that is a vampire, not imbued
/// (rulebook "Appendix: Imbued Rules").
pub fn vampire_card(c: u16) -> bool {
    !CRYPT[c as usize].imbued
}

/// Distinct `(card, crypt)` minion cards in `s`'s ash heap (excludes retainers
/// and created vampires' library cards, LSJ 20020115).
pub fn ash_minions(s: &Seat) -> Vec<(u16, bool)> {
    let crypt = distinct(&s.ash_crypt, |_| true)
        .into_iter()
        .map(|c| (c, true));
    let allies = distinct(&s.ash, |c| {
        LIBRARY[c as usize]
            .types
            .contains(&crate::library::CardType::Ally)
    })
    .into_iter()
    .map(|c| (c, false));
    crypt.chain(allies).collect()
}

/// Virtual-hand source for playing from another seat's ash heap.
pub fn ash_of(seat: SeatId) -> CardId {
    CardId(u32::MAX - 2 - u32::from(seat.0))
}

pub fn others_ash(from: CardId) -> Option<SeatId> {
    let k = (u32::MAX - 2).checked_sub(from.0)?;
    (k < 16).then_some(SeatId(k as u8))
}

/// Virtual-hand source for opposing minion's combat card mirrored from `seat`'s
/// ash heap; not removed on burn.
pub fn mirror_of(seat: SeatId) -> CardId {
    CardId(u32::MAX - 21 - u32::from(seat.0))
}

pub fn mirrored_ash(from: CardId) -> Option<SeatId> {
    let k = (u32::MAX - 21).checked_sub(from.0)?;
    (k < 16).then_some(SeatId(k as u8))
}

pub fn from_ash(from: CardId) -> bool {
    from == ASH_PLAY
        || from == ASH_UNLOCK
        || from == ASH_NEXT_ACTION
        || from == ASH_GRANTED
        || others_ash(from).is_some()
        || mirrored_ash(from).is_some()
}

/// Combat-card virtual source played immediately from an ash heap
/// (`Engine::ash_play_due`).
pub fn ash_play_source(from: CardId) -> bool {
    from == ASH_PLAY || mirrored_ash(from).is_some()
}

/// Virtual-hand source for cards stored on minion `m` (`Minion::stored`).
pub fn minion_store(m: MinionId) -> CardId {
    CardId(u32::MAX - 64 - m.0)
}

pub fn minion_store_of(from: CardId) -> Option<MinionId> {
    let k = (u32::MAX - 64).checked_sub(from.0)?;
    (k < 1 << 20).then_some(MinionId(k))
}

/// Virtual source without a card in play (ash heap, library, or store).
pub fn virtual_source(from: CardId) -> bool {
    from_ash(from) || from == LIBRARY_PLAY || minion_store_of(from).is_some()
}

impl CardId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// `UncontrolledSlot::card` sentinel for a banished created vampire
/// (identity in `banished`).
pub const CREATED: u16 = u16::MAX;

/// Hidden card sentinel (`GameState::legal_view`): neither LIBRARY,
/// CRYPT, nor `CREATED`.
pub const HIDDEN: u16 = u16::MAX - 1;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "snapshot",
    derive(Default, serde::Serialize, serde::Deserialize)
)]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct UncontrolledSlot {
    pub card: u16,
    pub copy: Untracked<CopyId>,
    pub counters: u8,
    /// Banished vampire's arena state, with attached cards face
    /// down (ANK 20200408-2).
    pub banished: Option<Banished>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "snapshot",
    derive(Default, serde::Serialize, serde::Deserialize)
)]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct Banished {
    pub minion: MinionId,
    pub cards: Vec<CardId>,
}

/// Out-of-turn master played since the seat's last master phase
/// (rulebook "Out-of-turn"; spec §6.7.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "snapshot",
    derive(Default, serde::Serialize, serde::Deserialize)
)]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct OutOfTurn {
    pub trifle: bool,
}

/// When cards held back by a delayed replacement are replaced
/// (`Until::release`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Release {
    NextUnlockPhase,
    NextDiscardPhase,
    EndOfAction,
    AfterCombat,
    /// Replaced at end of action or when hand empties.
    Weakens,
    MethuselahOusted,
    Diablerie,
    TitledToTorpor,
    SuccessfulHunt,
    LeavesTorpor,
    Liaison,
    /// Replaced at start of controller's master phase.
    MasterPhase,
    /// Held during minion phases; replaced as the phase ends.
    MinionPhaseEnd,
    /// Held while an eligible vampire remains unlocked, or until turn end.
    WhileUnlocked,
    /// Played in another card's as-played window; replaced when the stack's
    /// last as-played window closes (rules-qa 110.1).
    AsPlayedWindow,
    /// Held until predator's prey is ousted.
    PreyOusted,
    /// Held until the discard phase of any current turn.
    TurnDiscardPhase,
    /// Held until the end of any current turn.
    EndOfTurn,
    /// Held until its player's influence phase begins.
    InfluencePhase,
}

impl Release {
    pub(crate) const COUNT: usize = Release::InfluencePhase as usize + 1;
    const ALL: [Release; Release::COUNT] = [
        Release::NextUnlockPhase,
        Release::NextDiscardPhase,
        Release::EndOfAction,
        Release::AfterCombat,
        Release::Weakens,
        Release::MethuselahOusted,
        Release::Diablerie,
        Release::TitledToTorpor,
        Release::SuccessfulHunt,
        Release::LeavesTorpor,
        Release::Liaison,
        Release::MasterPhase,
        Release::MinionPhaseEnd,
        Release::WhileUnlocked,
        Release::AsPlayedWindow,
        Release::PreyOusted,
        Release::TurnDiscardPhase,
        Release::EndOfTurn,
        Release::InfluencePhase,
    ];
}

/// Cards played but awaiting replacement, keyed by `Release` (spec §1.9.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Held(
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::held_arr"))]
    [u8; Release::COUNT],
);

/// Hashes counters in order as `u8` fields to preserve fuzz golden hashes.
impl std::hash::Hash for Held {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        for (i, &n) in self.0.iter().enumerate() {
            // Post-golden releases hash only when non-zero.
            if i <= Release::AsPlayedWindow as usize || n > 0 {
                h.write_u8(n);
            }
        }
    }
}

/// Vec hashed only when non-empty (like `Sparse`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct SparseVec<T>(pub Vec<T>);

impl<T> Default for SparseVec<T> {
    fn default() -> Self {
        SparseVec(Vec::new())
    }
}

impl<T: std::hash::Hash> std::hash::Hash for SparseVec<T> {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        if !self.0.is_empty() {
            self.0.hash(h);
        }
    }
}

/// `u8` hashed only when non-zero to preserve fuzz golden hashes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Sparse(pub u8);

impl std::hash::Hash for Sparse {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        if self.0 > 0 {
            h.write_u8(self.0);
        }
    }
}

/// Pile hashed only when non-empty (like `Sparse`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct SparsePile(pub Pile);

impl std::hash::Hash for SparsePile {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        if !self.0.is_empty() {
            self.0.hash(h);
        }
    }
}

/// Compared for equality but omitted from state hashing (post-golden history).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Unhashed<T>(pub T);

impl<T> std::hash::Hash for Unhashed<T> {
    fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}

/// Option hashed only when `Some` (like `Sparse`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct SparseOption<T>(pub Option<T>);

impl<T> Default for SparseOption<T> {
    fn default() -> Self {
        SparseOption(None)
    }
}

impl<T: std::hash::Hash> std::hash::Hash for SparseOption<T> {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        if let Some(t) = &self.0 {
            t.hash(h);
        }
    }
}

impl std::ops::Index<Release> for Held {
    type Output = u8;
    fn index(&self, r: Release) -> &u8 {
        &self.0[r as usize]
    }
}

impl std::ops::IndexMut<Release> for Held {
    fn index_mut(&mut self, r: Release) -> &mut u8 {
        &mut self.0[r as usize]
    }
}

impl Held {
    pub fn rose_from(self, before: Held) -> Option<Release> {
        Release::ALL.into_iter().find(|&r| self[r] > before[r])
    }

    pub fn total(self) -> usize {
        self.0.iter().map(|&n| n as usize).sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum TimedStat {
    /// Hand-size delta from rulebook base 7.
    HandSize,
    HuntStealth,
    /// Extra cards drawn per replacement, then discarded down to hand size.
    ExtraDraws,
    MinionActionStealth,
    VampireActionStealth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum UnlockMark {
    /// On bleed attempt, transfers 1 blood to the marking vampire.
    BleedToll,
    /// Uses the marking vampire's printed intercept to block.
    Blocks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Expiry {
    EndOfTurn,
    DiscardPhase,
    UnlockPhase,
    MasterPhase,
    Combat,
    Round,
    /// End of current action, including its combats.
    Action,
    Never,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Timed(
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::timed_arr"))]
    [[i8; Expiry::Never as usize + 1]; TimedStat::VampireActionStealth as usize + 1],
);

/// Stats before `MinionActionStealth` always hash; later ones hash only when
/// non-zero to preserve fuzz golden hashes.
const TIMED_HASHED: usize = TimedStat::ExtraDraws as usize + 1;

impl std::hash::Hash for Timed {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0[..TIMED_HASHED].hash(h);
        let later = &self.0[TIMED_HASHED..];
        if later.iter().flatten().any(|&n| n != 0) {
            later.hash(h);
        }
    }
}

impl Timed {
    pub fn add(&mut self, stat: TimedStat, until: Expiry, n: i8) {
        self.0[stat as usize][until as usize] += n;
    }

    pub fn of(&self, stat: TimedStat, until: Expiry) -> i8 {
        self.0[stat as usize][until as usize]
    }

    pub fn total(&self, stat: TimedStat) -> i32 {
        self.0[stat as usize].iter().map(|&n| n as i32).sum()
    }

    pub fn expire(&mut self, until: Expiry) {
        for row in &mut self.0 {
            row[until as usize] = 0;
        }
    }
}

/// Sabbat paths (Black Chantry, "New Sabbat rules, terms and errata",
/// 2025-06-12) as named in crypt.
pub const SABBAT_PATHS: [&str; 4] = [
    "Caine",
    "Cathari",
    "Death and the Soul",
    "Power and the Inner Voice",
];

/// Withdrawal from the game (rulebook "Withdrawing from the Game"): ends game
/// for seat at next unlock unless broken by pool/blood loss or combat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Withdrawal {
    #[default]
    None,
    Announced,
    Broken,
}

impl Withdrawal {
    /// Condition failed: a later gain does not restore it (ANK 20180813).
    pub fn r#break(&mut self) {
        if *self == Withdrawal::Announced {
            *self = Withdrawal::Broken;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
pub struct Seat {
    pub pool: i32,
    pub withdrawal: Withdrawal,
    /// Out of the game via withdrawal (`ousted` is also set).
    pub withdrew: bool,
    /// Turn began with exhausted library and short hand
    /// (rulebook "Withdrawing from the Game").
    pub began_short: bool,
    /// Forced withdrawal; if broken, the Methuselah is ousted.
    pub withdrawal_forced: bool,
    pub ousted: bool,
    /// Victory points in half-point units (tournament rules 3.7: 0.5 VP for
    /// surviving at time limit).
    pub half_vps: u32,
    pub has_edge: bool,
    /// Training counters burned this unlock phase (max 2 per unlock phase).
    pub training_burned: u8,
    /// Remaining crypt cards (CRYPT indices), top at end.
    pub crypt: Pile,
    pub uncontrolled: Vec<UncontrolledSlot>,
    /// Library (LIBRARY indices), top at end.
    pub library: Pile,
    pub hand: Pile,
    pub ash: Pile,
    /// Removed-from-game cards (public, spec §1.10).
    pub removed: Pile,
    pub ash_crypt: Pile,
    /// Copies in `ash_crypt` burned from play while controlled: `(copy, turn,
    /// controller)` (LSJ 20020429, 20081014, ANK 20210813).
    pub burned_from_play: Untracked<Vec<(CopyId, u32, SeatId)>>,
    /// Copies in `burned_from_play` whose "next influence phase" return
    /// window has passed.
    pub ash_return_spent: Untracked<Vec<CopyId>>,
    /// Hand cards drawn from prey's library, visible to all
    /// (`GameState::foreign` tracks owner).
    pub face_up: Untracked<Vec<CopyId>>,
    /// Cards played with `Requirement::NotPlayedByYouLastTurn`, with turn.
    pub played_at: SparseVec<(u16, u32)>,
    /// Discard-down cards may go on library top (`top_discards`).
    pub discards_may_top: Sparse,
    /// Copies discarded eligible for `Interrupt::AshToLibraryTop`.
    pub top_discards: SparseVec<CopyId>,
    /// Card names protected from burning during this turn's influence phase.
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_opt_str_u32")
    )]
    pub spared_at_influence: SparseOption<(&'static str, u32)>,
    /// Copies in `ash` burned from play as allies (`Seat::to_ash`
    /// clears; LSJ 20100325-2).
    pub burned_allies: Untracked<Vec<CopyId>>,
    /// Copies in `ash` burned as allies/retainers with turn and controller
    /// (`Seat::to_ash` clears; RTR 19980928).
    pub burned_minion_cards: Untracked<Vec<(CopyId, u32, SeatId)>>,
    /// Face-down research area, visible only to owner.
    pub research: Pile,
    /// Pool burned each unlock phase; outlasts giver (LSJ 20100206-2).
    pub shattered: Sparse,
    /// Link counters naming the recruiting vampire (+1 bleed/stealth bleeding
    /// this seat); outlasts giver (D33).
    pub links: SparseVec<MinionId>,
    /// Minion and action card playable from ash heap as next action; cleared on
    /// declaration (LSJ 20081126).
    pub next_from_ash: SparseOption<(MinionId, u16)>,
    pub removed_crypt: Pile,
    /// Remaining master phase actions (excluding live extra grants;
    /// `GameState::mpa_left`).
    pub mpa: u8,
    /// Printed second master phase action spent this master phase.
    pub second_mpa_spent: bool,
    pub timed: Timed,
    /// Next decision may play a combat card from ash heap (`ASH_PLAY`).
    pub ash_combat_play: bool,
    /// Next decision may play a combat card from this seat's ash
    /// heap (`mirror_of`).
    pub mirror_play: SparseOption<SeatId>,
    /// Extra transfers added at start of next influence phase.
    pub transfers_next: u8,
    /// Hand revealed for the current combat.
    pub combat_open_hand: bool,
    /// Whether the once-per-master-phase trifle bonus MPA was used.
    pub trifle_used: bool,
    /// First referendum called by a Sabbat vampire of this seat this turn
    /// passes automatically.
    pub auto_pass_pending: bool,
    /// Next referendum called by a vampire of this seat this turn
    /// passes automatically.
    pub auto_pass_next: bool,
    /// Next referendum called by a vampire of this seat passes
    /// automatically (any turn).
    pub auto_pass_lasting: bool,
    pub sabbat_referendum_called: bool,
    /// Burn-option discard used this unlock phase (rulebook, advanced: one
    /// per unlock phase).
    pub burn_option_used: bool,
    pub out_of_turn: Option<OutOfTurn>,
    /// Master phase actions added at start of next master phase.
    pub mpa_next: u8,
    /// Remaining actions of this seat's minions this turn getting +1 stealth.
    pub veil_left: u8,
    /// One of this seat's minions announced an action this turn,
    /// regardless of outcome.
    pub acted_this_turn: bool,
    pub dpa: u8,
    /// Subset of `dpa` granted by cards in play and not yet used.
    pub granted_dpa: u8,
    pub master_played: bool,
    pub turns_taken: u32,
    /// About to be ousted, awaiting a Life Boon (`Engine::ousting`).
    pub oust_pending: bool,
    /// Current (or latest) game turn of this seat, and previous turn
    /// ("since your last turn").
    pub this_turn: u32,
    pub previous_turn: u32,
    /// Half VPs received by game turn.
    pub vps_received: SparseVec<(u32, u32)>,
    /// Turn of this seat's last blocked or failed bleed action.
    pub failed_bleed_turn: SparseOption<u32>,
    /// `GameState::entry_clock` when this seat's last minion phase ended.
    pub minion_phase_end: u32,
    pub no_transfers_next: bool,
    /// `GameState::entry_clock` when this seat's last influence phase ended.
    pub influence_end: u32,
    /// Cards played awaiting replacement, counted against hand size
    /// (rulebook "Drawing Cards"; spec §6.8.1).
    pub held: Held,
    /// Extra draws queued with `held` cards, keyed by `Release` (PIB 20110718).
    pub held_draws: Vec<(Release, crate::draws::DrawSource, u32)>,
    /// Next card ID in `held_draws` / `Interrupt::MayDrawExtra`: draws per
    /// card stay grouped.
    pub draw_group: u32,
    /// `held` cards whose replacement may retake them from ash heap
    /// (`Interrupt::RetakeFromAsh`).
    pub retakes: Vec<(Release, u16, crate::copies::CopyId)>,
    /// Minion that played a `retakes` card only retakable while ready
    /// (`cards::Retake::IfMinionReady`).
    pub retake_by: SparseVec<(crate::copies::CopyId, crate::ids::MinionId)>,
    /// `held` slots replaceable from the research area instead (PIB 20110718).
    pub research_holds: SparseVec<Release>,
    /// Hand copies present before an action card's replacement was
    /// drawn (PIB 20150428).
    pub earmarked: Vec<crate::copies::CopyId>,
    /// Cards not replaced while in play; replaced on leaving, even if
    /// burned (LSJ 20080805).
    pub held_in_play: Vec<CardId>,
    /// Hand cards mid-resolution, awaiting replacement or hold (spec §6.8.1).
    pub resolving: Sparse,
    /// Last settled hand size (`Engine::settle_hand_rises`); unhashed
    /// memory of a live read.
    pub settled_hand_size: crate::copies::Untracked<Option<usize>>,
    /// Event put in play this discard phase (rulebook: at most one per phase).
    pub event_played: bool,
    pub gehenna_put: bool,
    /// Burned a 6+ capacity vampire to ignore this Gehenna effect for the game.
    pub recalled_ignored: bool,
    /// Cards whose mandatory discard-phase effect resolved this phase (newly
    /// played ones still due, spec §1.1.2).
    pub discard_resolved: Vec<CardId>,
    pub discard_resolved_minions: SparseVec<MinionId>,
    /// Cards discarded so far in own discard phase (cleared after phase).
    pub phase_discards: Option<Vec<u16>>,
    /// Cards whose mandatory master-phase effect resolved this phase (newly
    /// played ones still due, spec §1.1.2).
    pub master_resolved: Vec<CardId>,
    pub master_resolved_minions: SparseVec<MinionId>,
    /// Political actions this seat's minions cannot repeat this
    /// turn (LSJ 20020201).
    pub forbidden_political: Vec<ActionId>,
    /// Pool lost since last settle (`Engine::settle_pool_losses`).
    pub lost_pool: bool,
}

pub fn keep_cards(due: &mut Vec<(crate::draws::DrawSource, u32)>, n: usize) {
    let mut cards = Vec::new();
    due.retain(|&(_, g)| {
        if !cards.contains(&g) {
            cards.push(g);
        }
        cards.iter().position(|&c| c == g).is_some_and(|i| i < n)
    });
}

fn marked_cards(pile: &Pile, marked: &[CopyId], keep: impl Fn(u16) -> bool) -> Vec<u16> {
    let mut out: Vec<u16> = pile
        .pairs()
        .filter(|&(c, copy)| marked.contains(&copy) && keep(c))
        .map(|(c, _)| c)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

impl Seat {
    pub(crate) fn push_retake(
        &mut self,
        at: Release,
        card: u16,
        copy: crate::copies::CopyId,
        retake: crate::cards::Retake,
        by: Option<crate::ids::MinionId>,
    ) {
        self.retakes.push((at, card, copy));
        if let (crate::cards::Retake::IfMinionReady, Some(m)) = (retake, by) {
            self.retake_by.0.retain(|&(c, _)| c != copy);
            self.retake_by.0.push((copy, m));
        }
    }

    /// Moves vampire card to ash heap; `from_play` records turn/controller if
    /// controlled in play (ANK 20210813).
    pub fn burn_vampire(&mut self, card: u16, copy: CopyId, from_play: Option<(u32, SeatId)>) {
        self.ash_crypt.put(card, copy);
        self.unmark_burned(copy);
        if let Some((turn, controller)) = from_play {
            self.burned_from_play.0.push((copy, turn, controller));
        }
    }

    pub fn burned_since(
        burned: &[(CopyId, u32, SeatId)],
        since: u32,
        by: impl Fn(SeatId) -> bool,
    ) -> Vec<CopyId> {
        burned
            .iter()
            .filter(|&&(_, t, c)| t > since && by(c))
            .map(|&(c, _, _)| c)
            .collect()
    }

    pub fn unmark_burned(&mut self, copy: CopyId) {
        self.burned_from_play.0.retain(|&(c, _, _)| c != copy);
        self.ash_return_spent.0.retain(|&c| c != copy);
    }

    pub fn was_burned_from_play(&self, copy: CopyId) -> bool {
        self.burned_from_play.0.iter().any(|&(c, _, _)| c == copy)
    }

    fn burned_copies(&self) -> Vec<CopyId> {
        self.burned_from_play.0.iter().map(|&(c, _, _)| c).collect()
    }

    /// Moves library card to ash heap, clearing
    /// `burned_allies`/`burned_minion_cards` (burn marks after).
    pub fn to_ash(&mut self, card: u16, copy: CopyId) {
        self.ash.put(card, copy);
        self.burned_allies.0.retain(|&c| c != copy);
        self.burned_minion_cards.0.retain(|&(c, _, _)| c != copy);
    }

    pub fn to_ash_all(&mut self, cards: impl IntoIterator<Item = (u16, CopyId)>) {
        for (card, copy) in cards {
            self.to_ash(card, copy);
        }
    }

    /// Extra draws due at `at` by card; draws for cards past `n` lapse.
    pub fn take_held_draws(
        &mut self,
        at: Release,
        n: usize,
    ) -> Vec<(crate::draws::DrawSource, u32)> {
        let mut due = Vec::new();
        self.held_draws.retain(|&(r, d, g)| {
            if r == at {
                due.push((d, g));
            }
            r != at
        });
        keep_cards(&mut due, n);
        due
    }

    /// Single mutator for decreasing pool (`tests/lint.rs`; negative `n`
    /// gains): breaks withdrawal and flags `lost_pool`.
    pub fn lose_pool(&mut self, n: i32) {
        self.pool -= n;
        if n > 0 {
            self.lost_pool = true;
            self.withdrawal.r#break();
        }
    }

    pub fn set_pool(&mut self, v: i32) {
        self.lose_pool(self.pool - v);
    }
}

/// Uncontrolled vampires forced into play to bleed; all remaining return to
/// crypt bottom once one succeeds or all have bled (LSJ 20040616).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "snapshot",
    derive(Default, serde::Serialize, serde::Deserialize)
)]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct Command {
    pub seat: SeatId,
    pub members: Vec<MinionId>,
    pub done: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
pub struct GameState {
    /// Turn-long bleed bonuses per clan, applying to later arrivals
    /// too (LSJ 20030811).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::vec_str_i8"))]
    pub clan_bleed_this_turn: Vec<(crate::StaticStr, i8)>,
    /// Seat-wide bleed bonuses until turn end or blocked bleed, applying to
    /// later arrivals too.
    pub seat_bleed_this_turn: SparseVec<(SeatId, i8)>,
    pub no_bleed_this_turn: SparseVec<SeatId>,
    /// Each seat's half VPs when the current action was declared.
    pub action_vps: Vec<u32>,
    pub end_bonus_paid: bool,
    /// Recursion guard for linked copies leaving the ready region
    /// (LSJ 20050117); empty between decisions.
    pub linked_leaving: Vec<MinionId>,
    pub seats: Vec<Seat>,
    /// Next copy number (`copies`); dealt cards took the first ones.
    pub copy_counter: Untracked<CopyCounter>,
    /// Stats crypt texts in play may print, widened on entry (`cards::widen`);
    /// `None` gates nothing.
    // Recomputed in `Engine::from_snapshot`: raw `Stat` bits shift across
    // versions (`docs/hazards.md`).
    #[cfg_attr(feature = "snapshot", serde(skip))]
    pub printable: Untracked<Option<cards::StatSet>>,
    /// Arena: minions are never removed, only marked out of play.
    pub minions: Vec<Minion>,
    pub cards: Vec<CardInPlay>,
    /// Abilities used this phase, once per phase per copy (rules-qa 6.6);
    /// cleared each phase.
    pub phase_uses: Vec<(AbilitySource, u8)>,
    /// Phase uses keyed by target minion (`Limit::PerPhaseEachTarget`).
    pub phase_uses_on: SparseVec<(AbilitySource, MinionId)>,
    /// Abilities used this turn (`Limit::PerTurn`), cleared at turn start.
    pub turn_uses: Vec<(AbilitySource, u8)>,
    pub game_uses: Vec<(AbilitySource, u8)>,
    pub action_serial: u32,
    /// Library cards taken from another seat's ash heap (tracked for fuzz
    /// conservation check).
    pub taken_across: u32,
    /// Superior turn-limited stealth card played this turn by anyone
    /// (owner, 2026-09-26: spec §3.1.1).
    pub veil_superior: bool,
    /// Actions announced this minion phase; cards canceled as played never
    /// counted (LSJ 20100505).
    pub phase_actions: u8,
    /// Active seat's minion phase is under way regardless of sub-flow.
    pub in_minion_phase: bool,
    /// Active seat's influence phase is under way regardless of sub-flow.
    pub in_influence_phase: Unhashed<bool>,
    /// 1 while active seat's master phase is under way regardless of sub-flow.
    pub in_master_phase: Sparse,
    /// Active seat gained pool this master phase: 1 until settled, then 2
    /// (`Engine::settle_master_pool_gain`).
    pub master_pool_gain: Unhashed<u8>,
    /// End-of-influence moves already offered
    /// (`Engine::offer_influence_end_moves`).
    pub influence_end_asked: Unhashed<bool>,
    /// Ticks on minion entry and minion-phase end to order the two.
    pub entry_clock: u32,
    /// Non-mandatory action performed this turn.
    pub optional_action: bool,
    /// Once-per-game cards played this game, by LIBRARY index.
    pub once_played: Vec<u16>,
    /// Seats whose ready titled vampire left the ready region this turn,
    /// with its votes then.
    pub titled_left: Vec<(SeatId, u8)>,
    /// Once-per-game-per-Methuselah cards played, by `(SeatId, LIBRARY)`.
    pub once_played_by: Vec<(SeatId, u16)>,
    /// Clans whose blood cursed vampires may commit diablerie (D33).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_vec_static_str")
    )]
    pub curse_lifted: SparseVec<crate::StaticStr>,
    /// Once-per-turn cards played this turn, by LIBRARY index;
    /// cleared at turn start.
    pub turn_played: Vec<u16>,
    /// Cards barred from being played again this turn, by LIBRARY index.
    pub barred_this_turn: Vec<u16>,
    /// Cards each minion cannot play again this turn.
    pub barred_for_minion: Vec<(MinionId, u16)>,
    /// Cards each minion played this turn under `Limit::PerTurn`.
    pub turn_plays: Vec<(MinionId, u16)>,
    /// Minions whose action succeeded or fizzled this turn.
    pub turn_successes: Vec<MinionId>,
    /// Active seat's unlock phase is under way (ash-heap convictions,
    /// `Engine::virtual_hand`).
    pub unlock_phase: bool,
    /// Reacting vampire and chosen Blood Brother lending Disciplines
    /// until action ends.
    pub lent_disciplines: Vec<(MinionId, MinionId)>,
    /// Acting vampire's temporary capacity bonus until action ends.
    pub action_capacity: Option<(MinionId, u8)>,
    /// Blood gains since last check (`GameState::set_blood`,
    /// `Engine::note_blood_gains`).
    pub gains_pending: Vec<(MinionId, u8)>,
    /// Usable blood gains, tagged with the first real decision's `WindowLabel`.
    pub blood_gains: Vec<(MinionId, u8, Option<crate::decision::WindowLabel>)>,
    /// Blood taken from another vampire since last check: `(gainer, victim)`.
    pub taken_pending: SparseVec<(MinionId, MinionId)>,
    /// Minions equipped from hand outside an action this phase, with
    /// card (PIB 20150105-2).
    pub equipped_off_action: SparseVec<(MinionId, u16)>,
    /// Usable blood takings, retained like `blood_gains`.
    pub blood_taken: SparseVec<(MinionId, MinionId, Option<crate::decision::WindowLabel>)>,
    /// Continuous effects (DESIGN §4.5 scope layers).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::layers"))]
    pub layers: Vec<Layer>,
    pub active: SeatId,
    /// Game turn counter (1-based once first turn starts).
    pub turn: u32,
    /// Turn of latest combat between an acting vampire and blocking vampire.
    pub vampire_block_combat_turn: Option<u32>,
    /// Minions in current combat, acting side first.
    pub combatants: Option<[MinionId; 2]>,
    /// Ally using a stored card while announced (grant outlasts
    /// card leaving store).
    pub stored_use: SparseOption<(MinionId, u16)>,
    pub control_change: Option<crate::control::ControlChange>,
    /// Queued control changes `(minion, taker, term)`, resolved one at a
    /// time (LSJ 20040518).
    pub control_queue: Vec<(MinionId, SeatId, crate::control::ControlTerm)>,
    pub hunt_burn: Option<crate::control::HuntBurn>,
    pub torpor_wait: SparseOption<crate::control::TorporWait>,
    /// Active seat's cards unlocked at turn start
    /// (`Requirement::CardUnlockedAtTurnStart`).
    pub unlocked_at_turn_start: SparseVec<CardId>,
    /// Active seat's vampires unlocked at turn start
    /// (`Requirement::HostUnlockedAtTurnStart`).
    pub vampires_unlocked_at_turn_start: SparseVec<MinionId>,
    /// Current blocker, tracked only while bearing a card reading it.
    pub block_combatant: SparseOption<MinionId>,
    pub combat_burn_wait: SparseOption<crate::control::CombatBurnWait>,
    pub burn_wait: SparseOption<crate::control::BurnWait>,
    /// Cards in play that neither contest nor are contested.
    pub uncontesting: SparseVec<CardId>,
    /// Minions contesting nothing, considered distinct for all
    /// purposes (LSJ 20100213).
    pub illusions: SparseVec<MinionId>,
    /// `(acting_vampire, clan)`: no vampire of `clan` may block it this turn.
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_vec_minion_str")
    )]
    pub clan_block_bans: SparseVec<(MinionId, crate::StaticStr)>,
    /// `(minion, clan)`: cannot block a vampire of `clan` this turn.
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_vec_minion_str")
    )]
    pub blocker_clan_bans: SparseVec<(MinionId, crate::StaticStr)>,
    /// Next referendum called by any vampire passes automatically (any turn).
    pub auto_pass_any: Sparse,
    pub commands: Vec<Command>,
    /// Minions that must bleed taker's prey first unless forced to hunt
    /// (LSJ 20011216-2); cleared on action, control change, or turn end.
    pub forced_bleeds: SparseVec<(MinionId, SeatId)>,
    /// Forced cardless bleed with `(+bleed, +stealth)` (LSJ 20020221,
    /// 20030922); consumed on any action or with `forced_bleeds`.
    pub cardless_bleeds: SparseVec<(MinionId, i8, u8)>,
    /// Combatants barred from using equipment this combat; equipment
    /// Disciplines are also lost (RTR 20010711).
    pub equipment_barred: Vec<MinionId>,
    /// Combatants whose retainers lose text this combat; cleared at combat end.
    pub retainers_silenced: SparseVec<MinionId>,
    /// Minions unlocked since last settle, drained by
    /// `Engine::settle_bound_burns`.
    pub unlocked_now: SparseVec<MinionId>,
    /// Marked in-play cards for a turn: `(marker, marked, turn)`.
    pub marked_cards: SparseVec<(CardId, CardId, u32)>,
    /// Cards with a control toll and last seen controller (`None` while
    /// contested; `Engine::settle_control_tolls`).
    pub control_tolls: SparseVec<(CardId, Option<SeatId>)>,
    /// `(watcher, hunter, turn)`: vampire hunted successfully while watcher was
    /// ready and unlocked.
    pub hunt_marks: SparseVec<(MinionId, MinionId, u32)>,
    /// Open hand peeks until current action ends: `(viewer, seat)`.
    pub peeks: Vec<(SeatId, SeatId)>,
    /// Open hand peeks until turn ends: `(viewer, seat)`.
    pub turn_peeks: SparseVec<(SeatId, SeatId)>,
    /// While `.0` acts this turn, `.1` cannot block or play reaction cards.
    pub blind_spots: Vec<(MinionId, MinionId)>,
    /// Acting and reacting vampires splitting a blood gain this action.
    pub gain_split: Option<(MinionId, MinionId)>,
    /// Equipment just put on by an action card, read at action end.
    pub equipped_named: Option<(u16, u8)>,
    /// Capacity of the latest diablerized vampire.
    pub victim_capacity: u8,
    /// Latest diablerist's capacity when diablerie began, before taking
    /// Disciplines (LSJ 20090415).
    pub diablerist_capacity: Unhashed<u8>,
    /// Blood on latest diablerized vampire before it was taken (LSJ 20020411).
    pub victim_blood: Unhashed<u8>,
    /// Latest referendum votes `(turn, [(minion, votes)])`; holds prior
    /// referendum while one resolves.
    pub cast_votes: (u32, Vec<(MinionId, u8)>),
    pub cast_votes_before: (u32, Vec<(MinionId, u8)>),
    /// Seats that used a discard phase action; replacement waits until
    /// phase rotation returns.
    pub discard_actions_used: Vec<SeatId>,
    /// Minions marked until controller's next unlock phase:
    /// `(mark, target, source)`.
    pub unlock_marks: Vec<(UnlockMark, MinionId, MinionId)>,
    pub red_list_marks: Vec<(SeatId, MinionId)>,
    /// Vampires chosen this turn by an ability: `(user_seat, chooser, chosen)`.
    pub chosen_this_turn: Vec<(SeatId, MinionId, MinionId)>,
    /// Methuselahs who burned corruption counters during this
    /// action.
    pub corruption_burned: Vec<SeatId>,
    /// Foreign hand cards `(copy, owner)`: out of hand, routed back to owner
    /// (`settle_foreign_cards`; LSJ 20001031, PIB 20121220;
    /// owner, 2026-10-25).
    pub foreign: Vec<(crate::copies::Untracked<CopyId>, SeatId)>,
    /// Face-up `foreign` cards that left hand: return face up only if
    /// back in owner's hand.
    pub left_face_up: Untracked<Vec<CopyId>>,
    /// Minions woken in an action card's as-played window: apply on
    /// declaration, else dropped (LSJ 20021011; rules-qa 2.4, 96.4).
    pub pre_woken: Vec<MinionId>,
    pub acting: Option<MinionId>,
    pub format: Format,
    /// Override for next oust's predator pool reward (instead of
    /// 6), consumed once.
    pub next_oust_pool: SparseOption<u8>,
    /// Current turn ends once no action is under way; this seat takes next turn
    /// (`Engine::settle_turn_cut`).
    pub turn_cut: SparseOption<SeatId>,
    /// Turn order reversed to the right (toggled per copy; prey
    /// remains to the left).
    pub turn_reversed: Sparse,
    /// Card copies with no effect on a minion (skips effects and strikes).
    pub immune_to: SparseVec<(crate::copies::CopyId, MinionId)>,
    pub handed_off: SparseVec<HandOff>,
    /// Temporary retainers: `(card, seat_whose_minion_phases_count, remaining)`
    /// (`Engine::summoned_phase_end`).
    pub summoned: SparseVec<(CardId, SeatId, u8)>,
}

/// Blocked action handed off to another minion: same kind, target, and source;
/// card burns when it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct HandOff {
    pub card: CardId,
    pub minion: MinionId,
    pub kind: crate::decision::ActionKind,
    pub torpor_target: Option<MinionId>,
    pub target: crate::cards::Target,
    pub action_card: Option<u16>,
    pub ability: Option<(crate::cards::AbilitySource, u8)>,
    pub begun: bool,
}

#[cfg(feature = "snapshot")]
impl Default for HandOff {
    fn default() -> Self {
        HandOff {
            card: CardId(0),
            minion: MinionId(0),
            kind: ActionKind::Bleed,
            torpor_target: None,
            target: crate::cards::Target::None,
            action_card: None,
            ability: None,
            begun: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Format {
    #[default]
    Standard,
    /// VEKN two-player variant (2025): contested crypt cards stay in play (1
    /// pool upkeep), contested titles uncontested, 3 then 4 first transfers.
    TwoPlayer,
}

impl GameState {
    /// Game win (tournament rules 3.7; rules-qa 90.9): 2+ VP and strictly most
    /// VPs (ousted or not); `None` on draw.
    pub fn game_win(&self) -> Option<SeatId> {
        let best = self.seats.iter().map(|s| s.half_vps).max()?;
        if best < 4 {
            return None;
        }
        let mut leaders = self
            .seats
            .iter()
            .enumerate()
            .filter(|(_, s)| s.half_vps == best);
        let (i, _) = leaders.next()?;
        leaders.next().is_none().then_some(SeatId(i as u8))
    }

    pub fn living(&self) -> usize {
        self.seats.iter().filter(|s| !s.ousted).count()
    }

    pub fn clockwise_from(&self, from: SeatId) -> Vec<SeatId> {
        let n = self.seats.len();
        (0..n)
            .map(|k| SeatId(((from.index() + k) % n) as u8))
            .filter(|s| !self.seats[s.index()].ousted)
            .collect()
    }

    /// Next unousted seat clockwise; returns `s` if sole survivor.
    pub fn prey(&self, s: SeatId) -> SeatId {
        let n = self.seats.len();
        let mut i = (s.index() + 1) % n;
        while self.seats[i].ousted && i != s.index() {
            i = (i + 1) % n;
        }
        SeatId(i as u8)
    }

    pub fn prey_counting(&self, s: SeatId, seated: SeatId) -> SeatId {
        let n = self.seats.len();
        let mut i = (s.index() + 1) % n;
        while self.seats[i].ousted && i != seated.index() && i != s.index() {
            i = (i + 1) % n;
        }
        SeatId(i as u8)
    }

    /// Seat whose turn follows `s` (prey normally, predator when turn
    /// order is reversed).
    pub fn next_in_turn(&self, s: SeatId) -> SeatId {
        if self.turn_reversed.0 > 0 {
            self.predator(s)
        } else {
            self.prey(s)
        }
    }

    pub fn predator(&self, s: SeatId) -> SeatId {
        self.predator_keeping(s, s)
    }

    pub fn predator_keeping(&self, s: SeatId, keep: SeatId) -> SeatId {
        let n = self.seats.len();
        let mut i = (s.index() + n - 1) % n;
        while self.seats[i].ousted && i != s.index() && i != keep.index() {
            i = (i + n - 1) % n;
        }
        SeatId(i as u8)
    }

    /// Present (in-play, uncontested) minions of `s`, in arena order.
    pub fn minions_of(&self, s: SeatId) -> impl Iterator<Item = MinionId> + '_ {
        self.minions
            .iter()
            .enumerate()
            .filter(move |(_, m)| m.owner == s && m.present())
            .map(|(i, _)| MinionId(i as u32))
    }

    pub(crate) fn lock_unless_discard_targets(
        &self,
        seat: SeatId,
        source: CardId,
    ) -> Vec<MinionId> {
        let n = self.gehenna_in_play();
        let owner = self.cards[source.index()].owner;
        self.minions_of(seat)
            .filter(|&m| {
                let v = &self.minions[m.index()];
                let mortal = self.is_mortal(m);
                let big =
                    v.is_vampire() && self.capacity_by(m, owner).is_some_and(|c| c as usize > n);
                !mortal && !big
            })
            .collect()
    }

    pub fn ready_unlocked(&self, s: SeatId) -> Vec<MinionId> {
        self.minions_of(s)
            .filter(|m| {
                let m = &self.minions[m.index()];
                !m.locked && !m.in_torpor && !m.incapacitated
            })
            .collect()
    }

    /// Conviction cards on imbued `m` (rulebook "Appendix: Imbued Rules" 2).
    pub fn convictions(&self, m: MinionId) -> Vec<CardId> {
        self.cards
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c.present()
                    && c.host == Some(m)
                    && LIBRARY[c.card as usize]
                        .types
                        .contains(&CardType::Conviction)
            })
            .map(|(i, _)| CardId(i as u32))
            .collect()
    }

    /// Mortal check: imbued, ally with Mortal type
    /// (rulebook "Appendix: Imbued Rules" 4), or vampire
    /// treated as mortal ally.
    pub fn is_mortal(&self, m: MinionId) -> bool {
        if let Some(only) = self.only_subtype(m) {
            return only == Label::Mortal;
        }
        let v = &self.minions[m.index()];
        v.is_imbued()
            || v.is_as_mortal_ally()
            || v.kind
                .ally_card()
                .is_some_and(|c| LIBRARY[c as usize].labels.contains(&Label::Mortal))
    }

    /// Ally matching `labels`, or imbued matching Mortal
    /// (rulebook "Appendix: Imbued Rules" 1).
    pub fn ally_of(&self, m: MinionId, labels: &[Label]) -> bool {
        let v = &self.minions[m.index()];
        if v.is_imbued() || v.is_as_mortal_ally() {
            return labels.contains(&Label::Mortal);
        }
        // Subtypes reflect cards attached to it (can override
        // printed subtypes).
        (v.kind.ally_card().is_some() || matches!(v.kind, MinionKind::Represented { .. }))
            && labels.iter().any(|&l| self.has_subtype(m, l))
    }

    /// Monster: vampire, or ally neither mortal nor animal
    /// (rulebook "Appendix: Imbued Rules" 4).
    pub fn is_monster(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.is_vampire()
            || (!self.is_mortal(m)
                && !v
                    .kind
                    .ally_card()
                    .is_some_and(|c| LIBRARY[c as usize].labels.contains(&Label::Animal)))
    }

    /// Ally cost: printed pool/blood, imbued life (ANK 20220528), represented
    /// crypt cap, or represented library cost.
    pub fn ally_cost(&self, m: MinionId) -> u8 {
        use crate::library::Cost;
        let library = |card: u16| {
            let c = &crate::library::LIBRARY[card as usize];
            match (c.pool_cost, c.blood_cost) {
                // Non-ally card animated as an ally has cost 0 (LSJ 20080804).
                _ if !c.types.contains(&crate::library::CardType::Ally) => 0,
                (Cost::Fixed(n), _) | (_, Cost::Fixed(n)) => n,
                _ => 0,
            }
        };
        match self.minions[m.index()].kind {
            MinionKind::Imbued(c)
            | MinionKind::CryptAlly(c)
            | MinionKind::Represented {
                card: c,
                crypt: true,
                ..
            } => CRYPT[c as usize].capacity,
            MinionKind::Represented { card, .. } | MinionKind::Ally { card, .. } => library(card),
            _ => u8::MAX,
        }
    }

    /// Ally's entering type line; `None` for vampires.
    pub fn ally_body(&self, m: MinionId) -> Option<Body> {
        match self.minions[m.index()].kind {
            MinionKind::Ally { body, .. }
            | MinionKind::Token { body, .. }
            | MinionKind::Represented { body, .. } => Some(body),
            // Cost is starting life; 1 strength, 1 bleed
            // (rulebook "Appendix: Imbued Rules" 1).
            MinionKind::Imbued(c) | MinionKind::CryptAlly(c) => Some(Body {
                life: CRYPT[c as usize].capacity,
                strength: 1,
                bleed: 1,
            }),
            MinionKind::Vampire(_)
            | MinionKind::Created { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// Disciplines granted by master Discipline cards on `m`; none out of play
    /// (advanced rules 5.1.1).
    fn discipline_grants(&self, m: MinionId) -> impl Iterator<Item = &'static str> + '_ {
        // On an ally, grants no Discipline level (LSJ 19980303).
        let vampire = self.minions[m.index()].is_vampire();
        self.layers.iter().filter_map(move |l| {
            self.layer_discipline(l)
                .filter(|_| vampire && self.cards[l.source.index()].host == Some(m))
        })
    }

    fn layer_discipline(&self, l: &Layer) -> Option<&'static str> {
        match l.modifier {
            Modifier::DisciplineLevel(d) if self.layer_active(l) => Some(d),
            Modifier::ChosenDisciplineLevel if self.layer_active(l) => {
                self.cards[l.source.index()].discipline
            }
            _ => None,
        }
    }

    pub fn card_discipline(&self, id: CardId) -> Option<&'static str> {
        self.layers
            .iter()
            .filter(|l| l.source == id)
            .find_map(|l| self.layer_discipline(l))
    }

    pub fn sect_in(&self, m: MinionId, sects: &[Sect]) -> bool {
        self.sect_of(m).is_some_and(|s| sects.contains(&s))
    }

    /// Damage added to `m`'s melee weapon strikes by cards in play.
    pub fn melee_damage_bonus(&self, m: MinionId, weapon: Option<CardId>) -> u8 {
        self.in_play_layers()
            .map(|l| match l.modifier {
                Modifier::ChosenStat {
                    stat: Stat::MeleeDamage,
                    n,
                } if self.cards[l.source.index()].chosen.contains(&m) => n.max(0) as u8,
                Modifier::WeaponDamage(n)
                    if weapon.is_some() && self.cards[l.source.index()].on_card == weapon =>
                {
                    n
                }
                _ => 0,
            })
            .sum()
    }

    /// Prevention effect `e` of `source` plus bonuses from cards
    /// on that equipment.
    pub fn tempered_prevention(&self, source: AbilitySource, e: cards::Effect) -> cards::Effect {
        use cards::Effect as E;
        let AbilitySource::Card(id) = source else {
            return e;
        };
        let more: u8 = self
            .in_play_layers()
            .map(|l| match l.modifier {
                Modifier::EquipmentPreventsMore(n)
                    if self.cards[l.source.index()].on_card == Some(id) =>
                {
                    n
                }
                _ => 0,
            })
            .sum();
        match e {
            _ if more == 0 => e,
            E::Prevent(n) => E::Prevent(n + more),
            E::PreventNonGun(n) => E::PreventNonGun(n + more),
            E::PreventNonAggravated(n) => E::PreventNonAggravated(n + more),
            E::PreventAggravated(n) => E::PreventAggravated(n + more),
            E::PreventGunStrikeAllowance(n) => E::PreventGunStrikeAllowance(n + more),
            _ => e,
        }
    }

    /// Extra blood/life each press costs `m`.
    pub fn press_tax(&self, m: MinionId) -> u8 {
        self.hosted(m)
            .map(|l| match l.modifier {
                Modifier::HostPressCost(n) => n,
                _ => 0,
            })
            .sum()
    }

    pub fn is_sterile(&self, m: MinionId) -> bool {
        self.minions[m.index()]
            .crypt_card()
            .is_some_and(|c| CRYPT[c as usize].sterile)
            || self.minions[m.index()].made_sterile.0 > 0
            || self.bears(m, Modifier::HostSterile)
    }

    /// Vampire's live capacity: printed + Discipline masters, minimum 1
    /// (advanced rules 5.1.1); `None` for allies.
    pub fn capacity_of(&self, m: MinionId) -> Option<u8> {
        self.capacity_parts(m).map(|(cap, _)| cap)
    }

    /// `capacity_of` plus padding from the floor of 1 (filled first by capacity
    /// gains, ANK 20180719-1).
    fn capacity_parts(&self, m: MinionId) -> Option<(u8, u8)> {
        let printed = self.minions[m.index()].printed_capacity()?;
        let raised: u8 = self
            .hosted(m)
            .map(|l| match l.modifier {
                Modifier::HostCapacity(n) => n,
                Modifier::BearerCapacity { n, who } if who.is(self, m) => n,
                _ => 0,
            })
            .sum();
        // Printed capacity mods apply while in play; reductions
        // hit the floor of 1.
        let own = if self.prints_capacity(m) {
            self.printed_mod(m, Stat::Capacity, PrintedCtx::default())
        } else {
            0
        };
        let lowered: u8 = self
            .hosted(m)
            .map(|l| match l.modifier {
                Modifier::HostCapacityDown(n) => n,
                _ => 0,
            })
            .sum::<u8>()
            + (-own).max(0) as u8;
        let own = own.max(0) as u8;
        // Printed capacity additions apply while in play.
        let cards_add =
            !(cards::vampire_of(&self.minions[m.index()]).is_some_and(|d| {
                d.printed
                    .iter()
                    .any(|p| p.stat == Stat::DisciplineCardsAddNoCapacity)
            }) && self.printed_mod(m, Stat::DisciplineCardsAddNoCapacity, PrintedCtx::default())
                > 0);
        let grants = if cards_add {
            self.discipline_grants(m).count() as u8
        } else {
            0
        };
        let sum = printed + grants + raised + own;
        let lift = (lowered + 1).saturating_sub(sum);
        let cap = sum.saturating_sub(lowered).max(1)
            + self
                .action_capacity
                .filter(|&(v, _)| v == m)
                .map_or(0, |(_, n)| n);
        // Global capacity ceiling applies after other modifiers (LSJ 20051205);
        // skipped if Gehenna-immune.
        let cap = match self.capacity_ceiling() {
            Some(x) if !self.gehenna_immune(m) => cap.min(x),
            _ => cap,
        };
        Some((cap, lift))
    }

    fn prints_capacity(&self, m: MinionId) -> bool {
        cards::vampire_of(&self.minions[m.index()])
            .is_some_and(|d| d.printed.iter().any(|p| p.stat == Stat::Capacity))
    }

    /// Global vampire capacity ceiling (minimum 1), if active.
    pub fn capacity_ceiling(&self) -> Option<u8> {
        self.in_play_layers()
            .filter(|l| l.modifier == Modifier::CapacityCapByCounters)
            .map(|l| self.cards[l.source.index()].counters.max(1))
            .min()
    }

    /// Extra blood to leave torpor (`rescuer` none) or rescue an older vampire.
    pub fn torpid_surcharge(&self, rescuer: Option<MinionId>, target: MinionId) -> u8 {
        let Some(card) = self.global(Modifier::TorpidBlood) else {
            return 0;
        };
        // Skipped if Gehenna-immune (actor or rescuer); "older" is
        // read by controller.
        match rescuer {
            None => u8::from(!self.gehenna_immune(target)),
            Some(r) => u8::from(
                self.younger_by(r, target, self.cards[card.index()].owner)
                    && !self.gehenna_immune(r),
            ),
        }
    }

    /// Blood cost for `m` to leave torpor: 2 + surcharges - printed discounts.
    pub fn leave_torpor_cost(&self, m: MinionId) -> u8 {
        let off = self.printed_mod(m, Stat::LeaveTorporDiscount, PrintedCtx::default());
        (2 + self.torpid_surcharge(None, m)).saturating_sub(off.max(0) as u8)
    }

    pub fn ready_imbued_in_play(&self) -> bool {
        self.minions.iter().any(|v| v.ready() && v.is_imbued())
    }

    /// In-play card taxing vampire creation while a ready imbued is in play.
    pub fn vampire_making_taxed(&self) -> Option<CardId> {
        self.global(Modifier::VampireMakingTaxed)
            .filter(|_| self.ready_imbued_in_play())
    }

    pub fn global(&self, modifier: Modifier) -> Option<CardId> {
        self.in_play_layers()
            .find(|l| l.modifier == modifier)
            .map(|l| l.source)
    }

    /// Active global card burning allies in combat with acting vampires:
    /// `(card, dmg, threshold)`.
    pub fn ally_burned_in_combat(&self) -> Option<(CardId, u8, u8)> {
        self.in_play_layers().find_map(|l| match l.modifier {
            Modifier::AllyBurnedInCombat { damage, burn_at } => Some((l.source, damage, burn_at)),
            _ => None,
        })
    }

    /// `m`'s level in Discipline `d` (lowercase), including temporary lenders.
    pub fn discipline_level(&self, m: MinionId, d: &str) -> u8 {
        let own = self.own_discipline_level(m, d);
        self.lent_disciplines
            .iter()
            .filter(|&&(b, _)| b == m)
            .map(|&(_, l)| self.own_discipline_level(l, d))
            .fold(own, u8::max)
    }

    /// `m`'s printed level in Discipline `d` (what diablerie can take).
    pub fn printed_discipline_level(&self, m: MinionId, d: &str) -> u8 {
        self.own_printed_level(m, d)
    }

    /// `m`'s own level in `d` (0 none, 1 inferior, 2 superior).
    fn own_discipline_level(&self, m: MinionId, d: &str) -> u8 {
        // No Disciplines while treated as a mortal ally.
        if self.minions[m.index()].is_as_mortal_ally() {
            return 0;
        }
        // Clan's level of another Discipline, including lower (LSJ 20080205);
        // single clan prevents loops.
        let mirrored = self.in_play_layers().find_map(|l| match l.modifier {
            Modifier::ClanDisciplineAs {
                clan,
                discipline,
                from,
            } if discipline.eq_ignore_ascii_case(d)
                && self.minions[m.index()].is_vampire()
                && self.clan_or_creed(m) == Some(clan) =>
            {
                Some(from)
            }
            _ => None,
        });
        if let Some(from) = mirrored {
            return self.own_discipline_level(m, from);
        }
        let copied = self.minions[m.index()].copy_of.map(|(_, levels)| {
            cards::DISCIPLINE_KEYS
                .iter()
                .position(|k| k.eq_ignore_ascii_case(d))
                .map_or(0, |i| levels[i])
        });
        let printed = copied.unwrap_or_else(|| self.own_printed_level(m, d));
        let gained = self.minions[m.index()]
            .gained_levels
            .iter()
            .filter(|g| g.eq_ignore_ascii_case(d))
            .count() as u8;
        let printed = (printed + gained).min(2);
        if printed == 2 {
            return 2;
        }
        self.granted_level(m, d, printed)
    }

    fn own_printed_level(&self, m: MinionId, d: &str) -> u8 {
        self.minions[m.index()]
            .printed_disciplines()
            .iter()
            .find(|p| p.eq_ignore_ascii_case(d))
            .map_or(0, |p| {
                if p.chars().all(|c| c.is_ascii_uppercase()) {
                    2
                } else {
                    1
                }
            })
    }

    fn granted_level(&self, m: MinionId, d: &str, printed: u8) -> u8 {
        let level = self.granted_level_without_upgrade(m, d, printed);
        let upgraded =
            level == 1 && self.minions[m.index()].is_vampire() && self.layers.iter().any(|l| {
                matches!(l.modifier, Modifier::BearerSuperiorIfHas(g) if g.eq_ignore_ascii_case(d))
                    && self.layer_active(l)
                    && self.cards[l.source.index()].host == Some(m)
            });
        if upgraded {
            2
        } else {
            level
        }
    }

    fn granted_level_without_upgrade(&self, m: MinionId, d: &str, printed: u8) -> u8 {
        if self.minions[m.index()]
            .beast_disciplines
            .iter()
            .flatten()
            .any(|g| g.eq_ignore_ascii_case(d))
        {
            return 2;
        }
        if self.minions[m.index()].timed.iter().any(
            |&(l, ..)| matches!(l, crate::cards::Lasting::Superior(g) if g.eq_ignore_ascii_case(d)),
        ) {
            return 2;
        }
        // Applies to every vampire of the clan, any controller (D11).
        let clan = self.minions[m.index()].clan();
        if clan.is_some() && self.layers.iter().any(|l| {
            matches!(l.modifier, Modifier::ClanSuperiorAtCounters { clan: c, discipline, counters }
                    if discipline.eq_ignore_ascii_case(d)
                        && clan == Some(c)
                        && self.layer_active(l)
                        && self.cards[l.source.index()].counters >= counters)
        }) {
            return 2;
        }
        if self.minions[m.index()].is_vampire()
            && self.layers.iter().any(|l| {
                let g = match l.modifier {
                    Modifier::BearerSuperiorDiscipline(g) => Some(g),
                    Modifier::BearerChosenSuperiorDiscipline => {
                        self.cards[l.source.index()].discipline
                    }
                    _ => None,
                };
                g.is_some_and(|g| g.eq_ignore_ascii_case(d))
                    && self.layer_active(l)
                    && self.cards[l.source.index()].host == Some(m)
            })
        {
            return 2;
        }
        // Master Discipline cards on host count as superior while
        // in play (read live).
        if self.printed_in_play(Stat::MasterDisciplineSuperior)
            && self.printed_mod(m, Stat::MasterDisciplineSuperior, PrintedCtx::default()) > 0
            && (0..self.cards.len()).any(|i| {
                let c = &self.cards[i];
                c.present()
                    && c.host == Some(m)
                    && self.card_in_play_matches(
                        CardId(i as u32),
                        cards::CardFilter::Labeled(CardType::Master, Label::Discipline),
                    )
                    && self
                        .card_discipline(CardId(i as u32))
                        .is_some_and(|g| g.eq_ignore_ascii_case(d))
            })
        {
            return 2;
        }
        let granted = self
            .discipline_grants(m)
            .filter(|g| g.eq_ignore_ascii_case(d))
            .count() as u8;
        // Level-granting cards on bearer do not raise capacity and do
        // not apply to allies.
        let borne = self
            .layers
            .iter()
            .filter(|l| {
                let g = match l.modifier {
                    Modifier::BearerDisciplineLevel(g) => Some(g),
                    Modifier::BearerClanDisciplineLevel { clan, discipline } => self.cards
                        [l.source.index()]
                    .host
                    .filter(|&h| self.minions[h.index()].clan() == Some(clan))
                    .map(|_| discipline),
                    Modifier::BearerChosenDisciplineLevel => {
                        self.cards[l.source.index()].discipline
                    }
                    Modifier::BearerClanChosenDisciplineLevel(clan) => self.cards[l.source.index()]
                        .host
                        .filter(|&h| self.minions[h.index()].clan() == Some(clan))
                        .and(self.cards[l.source.index()].discipline),
                    _ => None,
                };
                g.is_some_and(|g| {
                    self.layer_active(l)
                        && g.eq_ignore_ascii_case(d)
                        && self.cards[l.source.index()].host == Some(m)
                        && self.minions[m.index()].is_vampire()
                })
            })
            .count() as u8;
        // Superior while printed-counter threshold holds, read live.
        let superior = cards::vampire_of(&self.minions[m.index()])
            .and_then(|v| v.superior_while)
            .is_some_and(|w| {
                w.disciplines.iter().any(|g| g.eq_ignore_ascii_case(d))
                    && w.requires
                        .iter()
                        .all(|&r| self.printed_holds(r, m, m, PrintedCtx::default()))
            });
        if superior {
            return 2;
        }
        let levels = cards::vampire_of(&self.minions[m.index()]).map_or(0, |v| {
            v.levels
                .iter()
                .filter(|g| g.eq_ignore_ascii_case(d))
                .count()
        }) as u8;
        // Grants one level per counter, in order.
        let counted = self
            .layers
            .iter()
            .map(|l| match l.modifier {
                Modifier::BearerCounterLevels(order)
                    if self.layer_active(l)
                        && self.cards[l.source.index()].host == Some(m)
                        && self.minions[m.index()].is_vampire() =>
                {
                    let n = self.cards[l.source.index()].counters as usize;
                    order
                        .iter()
                        .take(n)
                        .filter(|g| g.eq_ignore_ascii_case(d))
                        .count() as u8
                }
                _ => 0,
            })
            .sum::<u8>();
        let lasting = if self.minions[m.index()].is_vampire() {
            self.minions[m.index()]
                .timed
                .iter()
                .filter(|&&(l, ..)| {
                    matches!(l, crate::cards::Lasting::DisciplineLevel(g) if g.eq_ignore_ascii_case(d))
                })
                .count() as u8
        } else {
            0
        };
        let granted = granted + borne + levels + counted + lasting;
        (printed + granted).min(2)
    }

    /// Lowercase `tag` matches any level; uppercase matches superior only.
    pub fn has_discipline(&self, m: MinionId, tag: &str) -> bool {
        let level = self.discipline_level(m, tag);
        if tag.chars().all(|c| c.is_ascii_uppercase()) {
            level == 2
        } else {
            level >= 1
        }
    }

    /// Capacity and clan of uncontrolled slot `i`; cards on banished ones give
    /// nothing (advanced rules 5.1.1).
    pub fn slot_vampire(&self, seat: SeatId, i: usize) -> (u8, &'static str) {
        let slot = &self.seats[seat.index()].uncontrolled[i];
        match slot.banished {
            Some(ref b) => {
                let v = &self.minions[b.minion.index()];
                // Created 1-capacity vampire in uncontrolled
                // region (LSJ 20090625).
                (
                    v.printed_capacity().unwrap_or(1).max(1),
                    v.clan().unwrap_or(""),
                )
            }
            None => {
                let c = &CRYPT[slot.card as usize];
                (c.capacity, c.clan)
            }
        }
    }

    pub fn slot_sect(&self, seat: SeatId, i: usize) -> Option<Sect> {
        let slot = &self.seats[seat.index()].uncontrolled[i];
        match slot.banished {
            Some(ref b) => self.minions[b.minion.index()].underlying_sect(),
            None => CRYPT[slot.card as usize].sect,
        }
    }

    pub fn slot_title(&self, seat: SeatId, i: usize) -> Title {
        let slot = &self.seats[seat.index()].uncontrolled[i];
        match slot.banished {
            Some(ref b) => self.minions[b.minion.index()].printed_title(),
            None => CRYPT[slot.card as usize].title,
        }
    }

    /// Adds `n` blood to uncontrolled slot `i`, even over capacity
    /// (owner, 2026-09-26: spec §5.1.1).
    pub fn add_uncontrolled_blood(&mut self, seat: SeatId, i: usize, n: u8) {
        let slot = &mut self.seats[seat.index()].uncontrolled[i];
        slot.counters = slot.counters.saturating_add(n);
    }

    /// Vampires in play (any seat, including torpor) of `clan` younger than
    /// `than` as `by` reads capacities.
    pub fn younger_of_clan(&self, clan: &str, than: MinionId, by: SeatId) -> Vec<MinionId> {
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &self.minions[m.index()];
                v.present()
                    && v.is_vampire()
                    && v.clan() == Some(clan)
                    && self.younger_by(m, than, by)
            })
            .collect()
    }

    /// Borne or printed frenzy immunity (combat's own is on combat); barred
    /// equipment layers are suppressed in `layer_active` (LSJ 20030607).
    pub fn frenzy_immune(&self, m: MinionId) -> bool {
        self.borne(m).any(|l| match l.modifier {
            Modifier::BearerFrenzyImmune { capacity_at_least } => {
                self.capacity_of(m).unwrap_or(0) >= capacity_at_least
            }
            _ => false,
        }) || self.printed_mod(m, Stat::FrenzyImmune, PrintedCtx::default()) > 0
    }

    pub fn younger_than(&self, a: MinionId, b: MinionId) -> bool {
        matches!((self.capacity_of(a), self.capacity_of(b)), (Some(x), Some(y)) if x < y)
    }

    /// `m`'s capacity as `by`'s cards read it, counting `CapacityToOthers`
    /// layers for opponents (LSJ 20051110, 20051204; ANK 20221208).
    pub fn capacity_by(&self, m: MinionId, by: SeatId) -> Option<u8> {
        let (cap, lift) = self.capacity_parts(m)?;
        if self.minions[m.index()].owner == by {
            return Some(cap);
        }
        let more: u8 = self
            .hosted(m)
            .map(|l| match l.modifier {
                Modifier::CapacityToOthers(n, sect) if self.sect_of(m) == Some(sect) => n,
                _ => 0,
            })
            .sum();
        // Added before the floor of 1 (ANK 20180719-1), above global
        // ceiling (LSJ 20051205).
        Some(cap + more - lift.min(more))
    }

    /// Vampire's capacity or ally/imbued cost as `by`'s cards read it.
    pub fn capacity_or_cost_by(&self, m: MinionId, by: SeatId) -> Option<u8> {
        match self.minions[m.index()].kind {
            MinionKind::Imbued(c) | MinionKind::CryptAlly(c) => Some(CRYPT[c as usize].capacity),
            MinionKind::Ally { .. } | MinionKind::Represented { .. } => Some(self.ally_cost(m)),
            _ => self.capacity_by(m, by),
        }
    }

    /// Updates seats' card-owned holds matching `at` to `to` (or
    /// drops them if `None`).
    pub fn move_card_holds(&mut self, s: SeatId, at: Release, to: Option<Release>) {
        for c in self.cards.iter_mut().filter(|c| c.hold == Some((s, at))) {
            c.hold = to.map(|t| (s, t));
        }
    }

    pub fn younger_by(&self, a: MinionId, b: MinionId, by: SeatId) -> bool {
        matches!((self.capacity_by(a, by), self.capacity_by(b, by)), (Some(x), Some(y)) if x < y)
    }

    /// True for allies, or vampires with capacity below `than` as
    /// `by` reads capacities.
    pub fn ally_or_younger(&self, m: MinionId, than: u8, by: SeatId) -> bool {
        self.capacity_by(m, by).is_none_or(|c| c < than)
    }

    /// Cannot gain blood or life (including moved blood); `set_blood` drops
    /// gains to the bank.
    pub fn cannot_gain_blood(&self, m: MinionId) -> bool {
        self.minions[m.index()].no_life_gain
            || self.bears(m, Modifier::HostCannotGainBlood)
            || self.acting == Some(m)
                && self.layers.iter().any(|l| {
                    l.scope == Scope::Action && l.modifier == Modifier::ActingCannotGainBlood
                })
    }

    /// Caps `blood` at capacity for vampires; unlimited for allies.
    pub fn cap_blood(&self, m: MinionId, blood: u8) -> u8 {
        match self.capacity_of(m) {
            Some(c) => blood.min(c),
            None => blood,
        }
    }

    /// Caps gain at starting life without reducing current life.
    pub fn cap_starting(&self, m: MinionId, blood: u8) -> u8 {
        let v = &self.minions[m.index()];
        let start = match v.kind {
            MinionKind::Ally { body, .. } => body.life,
            _ => self.capacity_of(m).unwrap_or(0),
        };
        blood.min(start.max(v.blood))
    }

    pub fn gain_blood(&mut self, m: MinionId, n: u8) {
        let b = self.cap_blood(m, self.minions[m.index()].blood.saturating_add(n));
        self.set_blood(m, b);
    }

    /// Sets `m`'s blood/life to `b`, recording gains and losses.
    pub fn set_blood(&mut self, m: MinionId, b: u8) {
        let old = self.minions[m.index()].blood;
        if b < old {
            self.lose_blood(m, old - b);
            return;
        }
        if b > old && self.cannot_gain_blood(m) {
            return;
        }
        // Split gain: each vampire gains 1 instead.
        let split = self.gain_split.filter(|s| s.0 == m && b > old);
        let b = if split.is_some() { old + 1 } else { b };
        self.minions[m.index()].blood = b;
        if b > old {
            self.gains_pending.push((m, b - old));
        }
        if let Some((_, reacting)) = split {
            self.gain_split = None;
            if self.minions[reacting.index()].present() {
                self.gain_blood(reacting, 1);
            }
        }
    }

    /// Single mutator for blood/life loss (`tests/lint.rs`): vampire loss
    /// breaks withdrawal (allies have life, advanced rules 5.5.1).
    pub fn lose_blood(&mut self, m: MinionId, n: u8) {
        let v = &mut self.minions[m.index()];
        v.blood -= n;
        v.blood_lost_action.0 = v.blood_lost_action.0.saturating_add(n);
        if n > 0 && v.is_vampire() {
            let owner = v.owner;
            self.seats[owner.index()].withdrawal.r#break();
        }
    }

    pub fn burn_blood(&mut self, m: MinionId, n: u8) {
        self.lose_blood(m, n.min(self.minions[m.index()].blood));
    }

    /// Burns up to `n` blood/life; true if an in-play ally reaches 0 life for
    /// caller to burn (owner, rules-qa 73.5).
    #[must_use]
    pub fn burn_blood_or_life(&mut self, m: MinionId, n: u8) -> bool {
        self.burn_blood(m, n);
        let v = &self.minions[m.index()];
        v.is_ally() && v.blood == 0 && v.in_play
    }

    /// Clears torture counters once no granting card remains in play.
    pub fn release_torture(&mut self) {
        if !self.minions.iter().any(|m| m.torture > 0) {
            return;
        }
        let held = self.cards.iter().any(|c| {
            c.present()
                && cards::lookup(c.card).is_some_and(|d| {
                    d.riders
                        .iter()
                        .any(|r| r.hook == cards::Hook::OwnNonCamarillaSendsToTorpor)
                })
        });
        if !held {
            for m in &mut self.minions {
                m.torture = 0;
            }
        }
    }

    /// Clears hostage counters once no granting card remains in play.
    pub fn release_hostages(&mut self) {
        if !self.minions.iter().any(|m| m.hostage > 0) {
            return;
        }
        let held = self.cards.iter().any(|c| {
            c.present()
                && cards::lookup(c.card).is_some_and(|d| {
                    d.riders.iter().any(|r| {
                        r.effects
                            .iter()
                            .any(|e| matches!(e, cards::Effect::HostageOnTorpor(_)))
                    })
                })
        });
        if !held {
            for m in &mut self.minions {
                m.hostage = 0;
            }
        }
    }

    /// Records up to capacity counters per point of inflicted damage.
    pub fn damage_counters(&mut self, m: MinionId, n: u8) {
        if n == 0 {
            return;
        }
        let ids: Vec<CardId> = self
            .in_play_layers()
            .filter(|l| {
                l.modifier == Modifier::CountersPerDamageTaken
                    && self.cards[l.source.index()].host == Some(m)
            })
            .map(|l| l.source)
            .collect();
        for id in ids {
            self.cards[id.index()].counters = self.cards[id.index()].counters.saturating_add(n);
        }
        self.trim_damage_counters();
    }

    /// Removes rush counters above live vampire capacity (LSJ 20000208).
    pub fn trim_damage_counters(&mut self) {
        let capped: Vec<(CardId, u8)> = self
            .in_play_layers()
            .filter(|l| l.modifier == Modifier::CountersPerDamageTaken)
            .filter_map(|l| {
                let host = self.cards[l.source.index()].host?;
                Some((l.source, self.capacity_of(host)?))
            })
            .collect();
        for (id, cap) in capped {
            let k = &mut self.cards[id.index()].counters;
            *k = (*k).min(cap);
        }
    }

    /// Drains blood above capacity from in-play vampires; out-of-play vampires
    /// keep excess (advanced rules 5.1.1; spec §5.1.1).
    pub fn drain_all_excess(&mut self) {
        self.trim_damage_counters();
        for i in 0..self.minions.len() {
            let m = MinionId(i as u32);
            let v = &self.minions[i];
            // Fast-path: skip capacity scan if at or below printed capacity
            // unless ceiling or capacity reduction applies (ANK 20180719-1).
            let read = self.capacity_ceiling().is_some_and(|x| v.blood > x)
                && !self.gehenna_immune(m)
                || self.prints_capacity(m)
                || self
                    .hosted(m)
                    .any(|l| matches!(l.modifier, Modifier::HostCapacityDown(_)));
            if !v.present() || v.printed_capacity().is_none_or(|p| v.blood <= p) && !read {
                continue;
            }
            if let Some(c) = self.capacity_of(m) {
                self.burn_blood(m, self.minions[i].blood.saturating_sub(c));
            }
        }
    }

    /// Base bleed before modifiers (rulebook "Bleed": 1 for vampires; printed
    /// bleed for allies).
    pub fn base_bleed(&self, m: MinionId) -> u8 {
        if matches!(self.minions[m.index()].kind, MinionKind::GreatBeast { .. }) {
            return 3;
        }
        let life = self.minions[m.index()].blood;
        let extra: u8 = self
            .borne(m)
            .map(|l| match l.modifier {
                Modifier::BleedPerLifeAbove(n) => life.saturating_sub(n),
                _ => 0,
            })
            .sum();
        self.ally_body(m).map_or(1, |b| b.bleed) + extra
    }

    /// Whether `m`'s hunt can succeed: no disease, can gain blood
    /// (LSJ 20090411; LSJ 20010809-1; rules-qa 89.1).
    pub fn hunt_gains(&self, m: MinionId) -> bool {
        !self.minions[m.index()].disease && !self.cannot_gain_blood(m)
    }

    /// Grants `n` hunt blood from bank if `hunt_gains`; spends once-per-turn
    /// hunt bonus on success.
    pub fn hunt_blood(&mut self, m: MinionId, n: u8) -> bool {
        if !self.hunt_gains(m) {
            return false;
        }
        self.gain_blood(m, n);
        self.spend_once_hunt(m);
        true
    }

    /// Spends `m`'s once-per-turn hunt bonus on successful hunt, even at
    /// capacity (owner, rules-qa 89.1).
    pub fn spend_once_hunt(&mut self, m: MinionId) {
        let spent: Vec<CardId> = self
            .borne(m)
            .filter(|l| matches!(l.modifier, Modifier::BearerHuntOncePerTurn(_)))
            .map(|l| l.source)
            .collect();
        for c in spent {
            self.cards[c.index()].spent_turn = self.turn;
        }
    }

    /// Infernal for unlock phase (rulebook "Infernal"): printed/made infernal
    /// vampire or infernal ally.
    pub fn unlocks_as_infernal(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.made_infernal
            || v.vampire().is_some_and(|c| c.infernal) && !merged_loses(v).infernal
            || v.is_vampire() && self.bears(m, Modifier::BearerInfernal)
            || v.kind.ally_card().is_some_and(|c| {
                crate::library::LIBRARY[c as usize]
                    .labels
                    .contains(&crate::library::Label::Infernal)
            })
    }

    /// Prisci ballots: priscus title plus printed bonus ballots (even if
    /// untitled, LSJ 20040519).
    pub fn ballots(&self, m: MinionId) -> u8 {
        let priscus = u8::from(self.title_of(m) == Title::Priscus);
        priscus
            + self
                .printed_mod(m, cards::Stat::Ballots, PrintedCtx::default())
                .max(0) as u8
    }

    /// Inferior Disciplines of `m` that another ready vampire of its controller
    /// has at superior, read live.
    pub fn others_superior_disciplines(&self, m: MinionId) -> Vec<&'static str> {
        let owner = self.minions[m.index()].owner;
        disciplines()
            .into_iter()
            .filter(|d| {
                self.minions_of(owner).any(|o| {
                    let v = &self.minions[o.index()];
                    o != m && v.ready() && v.is_vampire() && self.discipline_level(o, d) == 2
                })
            })
            .collect()
    }

    pub fn inferior_disciplines(&self, m: MinionId) -> Vec<&'static str> {
        disciplines()
            .into_iter()
            .filter(|d| self.discipline_level(m, d) == 1)
            .collect()
    }

    /// Clears combat state and combat-scoped equipment bars.
    pub(crate) fn leave_combat(&mut self) {
        self.combatants = None;
        self.block_combatant = SparseOption(None);
        self.equipment_barred.clear();
        self.retainers_silenced.0.clear();
        // Round/combat bonuses never carry into a subsequent combat.
        for m in &mut self.minions {
            m.timed
                .retain(|&(_, until, _)| !matches!(until, Expiry::Round | Expiry::Combat));
        }
    }

    pub fn cannot_act_politically(&self, m: MinionId) -> bool {
        self.printed_mod(m, Stat::NoPoliticalActions, PrintedCtx::default()) > 0
            || self.in_play_layers().any(|l| {
                matches!(l.modifier, Modifier::TitleStat {
                    stat: Stat::NoPoliticalActions, titled, ..
                } if titled.reaches(self.title_of(m)))
            })
            || self.minions[m.index()]
                .timed
                .iter()
                .any(|t| t.0 == crate::cards::Lasting::NoBleedOrPolitical)
    }

    /// True for allies (even playing as vampires: RTR 19970630, LSJ 20080717),
    /// Blood Cursed, or barred by attached card.
    pub fn cannot_diablerize(&self, m: MinionId) -> bool {
        self.minions[m.index()].is_ally()
            || self.blood_cursed(m)
                && !self.minions[m.index()]
                    .clan()
                    .is_some_and(|c| self.curse_lifted.0.contains(&c))
            || self.bears(m, Modifier::HostCannotDiablerize)
            || self.printed_mod(m, Stat::CannotDiablerize, PrintedCtx::default()) > 0
    }

    /// Blood cursed (rulebook "Traits"): cannot commit or be compelled to
    /// commit diablerie (advanced rules §3.7.8.4).
    pub fn blood_cursed(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        match v.kind {
            MinionKind::Created { born, .. } => born.blood_cursed,
            _ => v.vampire().is_some_and(|c| c.blood_cursed),
        }
    }

    pub fn is_infernal(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        matches!(
            v.kind,
            MinionKind::GreatBeast { .. } | MinionKind::Fury { .. }
        ) || v.vampire().is_some_and(|c| c.infernal) && !merged_loses(v).infernal
            || v.made_infernal
            || v.is_vampire() && self.bears(m, Modifier::BearerInfernal)
    }

    /// Unlocks `m` (ANK 20221210-2: disease; ANK 20170227, LSJ 20060213: no-op
    /// if unlocked/entering). Use `Engine::unlock_minion`.
    pub fn unlock(&mut self, m: MinionId) {
        let v = &mut self.minions[m.index()];
        if !v.locked {
            return;
        }
        v.locked = false;
        self.unlocked_now.0.push(m);
        let v = &mut self.minions[m.index()];
        if v.disease {
            if v.blood > 0 {
                self.lose_blood(m, 1);
            } else {
                v.disease = false;
            }
        }
    }

    /// Sabbat vampire in play with no path and >= 1 blood (Black Chantry
    /// 2025-06-12; rules-qa 49.7).
    pub fn may_follow_path(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.present()
            && v.is_vampire()
            && !self.follows_a_path(m)
            && v.blood > 0
            && self.sect_of(m) == Some(crate::crypt::Sect::Sabbat)
    }

    /// Follows a path (printed, chosen, or borne; max one per
    /// vampire, RTR 20250612).
    pub fn follows_a_path(&self, m: MinionId) -> bool {
        self.minions[m.index()].path().is_some() || self.bears(m, Modifier::PathCard)
    }

    /// True if turn began with exhausted library and short hand, none announced
    /// yet (rulebook "Withdrawing from the Game").
    pub fn may_announce_withdrawal(&self, s: SeatId) -> bool {
        let seat = &self.seats[s.index()];
        seat.began_short && seat.library.is_empty() && seat.withdrawal == Withdrawal::None
    }

    /// Bleed value outside a bleed action against prey, without action
    /// modifiers (RTR 19980623).
    pub fn current_bleed(&self, m: MinionId) -> u8 {
        let prey = self.prey(self.minions[m.index()].owner);
        let ctx = PrintedCtx {
            kind: Some(ActionKind::Bleed),
            directed: Some(true),
            target: Some(prey),
            ..PrintedCtx::default()
        };
        (self.base_bleed(m) as i32
            + self.lasting_bleed(m)
            + self.bleed_against_mod(m, prey)
            + self.bearer_mod(m, Stat::Bleed, ActionKind::Bleed)
            + self.printed_mod(m, Stat::Bleed, ctx))
        .max(0) as u8
    }

    /// Allies in `seat`'s ash heap burned from play as themselves, one per
    /// card (LSJ 20100325-2).
    pub fn ash_burned_allies(&self, seat: SeatId) -> Vec<u16> {
        let s = &self.seats[seat.index()];
        marked_cards(&s.ash, &s.burned_allies.0, |c| {
            LIBRARY[c as usize].types.contains(&CardType::Ally)
        })
    }

    /// Allies/retainers in `seat`'s ash heap burned from play since its last
    /// turn ended (LSJ 20020429).
    pub fn ash_minion_cards_burned_since_last_turn(&self, seat: SeatId) -> Vec<u16> {
        let s = &self.seats[seat.index()];
        let since = Seat::burned_since(&s.burned_minion_cards.0, s.previous_turn, |_| true);
        marked_cards(&s.ash, &since, |_| true)
    }

    /// Cards in `heap`'s ash heap matching `pick` for `user`:
    /// `(library, crypt)`.
    pub fn ash_picks(&self, user: SeatId, heap: SeatId, pick: AshPick) -> (Vec<u16>, Vec<u16>) {
        let s = &self.seats[heap.index()];
        let others = matches!(pick, AshPick::OthersNonLocationEquipment { .. });
        if s.ousted || others && heap == user {
            return (Vec::new(), Vec::new());
        }
        let since = self.seats[user.index()].previous_turn;
        let recent = |burned: &[(CopyId, u32, SeatId)]| Seat::burned_since(burned, since, |_| true);
        // Controlled by another Methuselah when burned, in any ash heap
        // including own (LSJ 20010717, 20081014, ANK 20220922).
        let by_others =
            |burned: &[(CopyId, u32, SeatId)]| Seat::burned_since(burned, since, |c| c != user);
        let minion = |c: u16| {
            let t = LIBRARY[c as usize].types;
            t.contains(&CardType::Ally) || t.contains(&CardType::Retainer)
        };
        let mut library: Vec<u16> = match pick {
            AshPick::Mortal => s
                .ash
                .iter()
                .copied()
                .filter(|&c| minion(c) && LIBRARY[c as usize].labels.contains(&Label::Mortal))
                .collect(),
            AshPick::BurnedSinceYourLastTurn => {
                marked_cards(&s.ash, &recent(&s.burned_minion_cards.0), |_| true)
            }
            AshPick::NonUniqueEquipment => s
                .ash
                .iter()
                .copied()
                .filter(|&c| cards::CardFilter::NonUniqueEquipment.matches(c))
                .collect(),
            AshPick::MinionOrRetainer => s.ash.iter().copied().filter(|&c| minion(c)).collect(),
            AshPick::BurnedSinceYourLastTurnOf(of) => {
                marked_cards(&s.ash, &recent(&s.burned_minion_cards.0), |c| {
                    LIBRARY[c as usize].types.contains(&of)
                })
            }
            AshPick::Vampire => Vec::new(),
            AshPick::OthersMinionBurnedSinceYourLastTurn => {
                marked_cards(&s.ash, &by_others(&s.burned_minion_cards.0), |c| {
                    LIBRARY[c as usize].types.contains(&CardType::Ally)
                })
            }
            AshPick::OthersNonLocationEquipment { unique } => s
                .ash
                .iter()
                .copied()
                .filter(|&c| {
                    let lib = &LIBRARY[c as usize];
                    lib.types.contains(&CardType::Equipment)
                        && !lib.labels.contains(&Label::Location)
                        && (unique || !lib.labels.contains(&Label::Unique))
                })
                .collect(),
        };
        library.sort_unstable();
        library.dedup();
        let crypt = match pick {
            AshPick::Mortal => {
                let mut v: Vec<u16> = s
                    .ash_crypt
                    .iter()
                    .copied()
                    .filter(|&c| CRYPT[c as usize].imbued)
                    .collect();
                v.sort_unstable();
                v.dedup();
                v
            }
            AshPick::BurnedSinceYourLastTurn => {
                marked_cards(&s.ash_crypt, &recent(&s.burned_from_play.0), |_| true)
            }
            AshPick::MinionOrRetainer => {
                let mut v: Vec<u16> = s.ash_crypt.iter().copied().collect();
                v.sort_unstable();
                v.dedup();
                v
            }
            AshPick::Vampire => {
                let mut v: Vec<u16> = s
                    .ash_crypt
                    .iter()
                    .copied()
                    .filter(|&c| !CRYPT[c as usize].imbued)
                    .collect();
                v.sort_unstable();
                v.dedup();
                v
            }
            AshPick::OthersMinionBurnedSinceYourLastTurn => {
                marked_cards(&s.ash_crypt, &by_others(&s.burned_from_play.0), |_| true)
            }
            AshPick::NonUniqueEquipment
            | AshPick::BurnedSinceYourLastTurnOf(_)
            | AshPick::OthersNonLocationEquipment { .. } => Vec::new(),
        };
        (library, crypt)
    }

    /// True if `seat`'s minions/cards contest a copy controlled by `rival`.
    pub fn contested_with(&self, seat: SeatId, rival: SeatId, vampire_only: bool) -> bool {
        self.contested_vampires_with(seat, rival, vampire_only)
            .next()
            .is_some()
            || !vampire_only
                && (0..self.cards.len()).any(|i| {
                    let id = CardId(i as u32);
                    let c = &self.cards[i];
                    c.in_play
                        && c.body.is_none()
                        && self.card_controller(id) == seat
                        && self
                            .library_rivals(id)
                            .iter()
                            .any(|&r| self.card_controller(r) == rival)
                })
    }

    pub fn contested_vampires_with(
        &self,
        seat: SeatId,
        rival: SeatId,
        vampire_only: bool,
    ) -> impl Iterator<Item = MinionId> + '_ {
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(move |&m| {
                let v = &self.minions[m.index()];
                v.owner == seat
                    && v.in_play
                    && (!vampire_only || v.is_vampire())
                    && self
                        .card_rivals(m)
                        .iter()
                        .any(|&r| self.minions[r.index()].owner == rival)
            })
    }

    /// Imbued in `seat`'s ash heap burned from play, one per
    /// card (LSJ 20100211).
    pub fn ash_burned_imbued(&self, seat: SeatId) -> Vec<u16> {
        let s = &self.seats[seat.index()];
        marked_cards(&s.ash_crypt, &s.burned_copies(), |c| {
            CRYPT[c as usize].imbued
        })
    }

    /// Adds counter `k` to `m`: allegiance enters `considered` in arrival order
    /// (ANK 20190619); derangement settles clan at once.
    pub fn add_minion_counter(&mut self, m: MinionId, k: cards::MinionCounter) {
        let writs: Vec<(Sect, CardId)> = self
            .borne(m)
            .filter_map(|l| match l.modifier {
                Modifier::BearerConsideredSect(s) => Some((s, l.source)),
                _ => None,
            })
            .collect();
        let v = &mut self.minions[m.index()];
        v.add_counter(k, 1);
        let entry = (Sect::Camarilla, ALLEGIANCE);
        if k == cards::MinionCounter::Allegiance && !v.considered.0.contains(&entry) {
            // Existing sect-override cards arrived earlier
            // (`Engine::consider`).
            for w in writs {
                if !v.considered.0.contains(&w) {
                    v.considered.0.push(w);
                }
            }
            v.considered.0.push(entry);
        }
        self.settle_counter_clans();
    }

    /// Derangement counters >= live capacity sets clan override (LSJ 20060209,
    /// PIB 20110918); cached since capacity reads clan.
    pub fn settle_counter_clans(&mut self) {
        for i in 0..self.minions.len() {
            let m = MinionId(i as u32);
            let n = self.minions[i].counter(cards::MinionCounter::Derangement);
            if n == 0 || !self.minions[i].in_play {
                continue;
            }
            let deranged = self.capacity_of(m).is_some_and(|cap| n >= cap);
            self.minions[i].counter_clan =
                SparseOption(deranged.then_some(cards::vampires::DERANGED_CLAN));
        }
    }

    /// Vampires in `s`'s ash heap returnable this influence phase
    /// (`Stat::ReturnsFromAshNextInfluence`, once).
    pub fn ash_returns(&self, s: SeatId) -> Vec<u16> {
        let seat = &self.seats[s.index()];
        marked_cards(&seat.ash_crypt, &self.ash_return_copies(s), |_| true)
    }

    pub(crate) fn ash_return_copies(&self, s: SeatId) -> Vec<CopyId> {
        let seat = &self.seats[s.index()];
        seat.ash_crypt
            .pairs()
            .filter(|&(c, copy)| {
                seat.was_burned_from_play(copy)
                    && !seat.ash_return_spent.0.contains(&copy)
                    && cards::vampire(c).is_some_and(|d| {
                        d.printed
                            .iter()
                            .any(|p| p.stat == Stat::ReturnsFromAshNextInfluence)
                    })
            })
            .map(|(_, copy)| copy)
            .collect()
    }

    pub fn bears_contract(&self, m: MinionId) -> bool {
        self.cards.iter().any(|c| {
            c.in_play
                && c.host == Some(m)
                && LIBRARY[c.card as usize].labels.contains(&Label::Contract)
        })
    }

    pub fn no_directed_actions(&self, m: MinionId) -> bool {
        self.printed_mod(m, Stat::NoDirectedActions, PrintedCtx::default()) > 0
            || self.bears(m, Modifier::HostNoDirectedActions)
    }

    /// Forced single subtype from an attached card or represented
    /// minion definition.
    fn only_subtype(&self, m: MinionId) -> Option<Label> {
        if let MinionKind::Represented { of, .. } = self.minions[m.index()].kind {
            return Some(of.subtype);
        }
        self.borne(m).find_map(|l| match l.modifier {
            Modifier::BearerSubtypeOnly(label) => Some(label),
            _ => None,
        })
    }

    /// Crypt vampires in `seat`'s ash heap burned from play having `superior`
    /// printed at superior, no copy in play.
    pub fn ash_burned_vampires(
        &self,
        seat: SeatId,
        superior: &[&str],
        yours_since_last_turn: bool,
    ) -> Vec<u16> {
        let s = &self.seats[seat.index()];
        let burned = if yours_since_last_turn {
            Seat::burned_since(&s.burned_from_play.0, s.previous_turn, |c| c == seat)
        } else {
            s.burned_copies()
        };
        marked_cards(&s.ash_crypt, &burned, |c| {
            superior
                .iter()
                .all(|d| CRYPT[c as usize].disciplines.contains(d))
                && !self.controls_copy(seat, c)
        })
    }

    /// Can play round-restricted Blood Sorcery strikes in round 1.
    pub fn sorcery_first_round(&self, m: MinionId) -> bool {
        self.printed_mod(
            m,
            crate::cards::Stat::FirstRoundSorceryStrikes,
            Default::default(),
        ) > 0
            || self.minions[m.index()]
                .timed
                .iter()
                .any(|t| t.0 == crate::cards::Lasting::FirstRoundSorceryStrikes)
    }

    /// Lasting `(stealth, strength)` bonuses, including
    /// represented minion stealth.
    pub fn lasting(&self, m: MinionId) -> (i32, i32) {
        let carried = match self.minions[m.index()].kind {
            MinionKind::Represented { of, .. } => of.stealth as i32,
            _ => 0,
        };
        self.minions[m.index()]
            .timed
            .iter()
            .fold((carried, 0), |(st, sg), &(l, ..)| match l {
                crate::cards::Lasting::Stealth(n) => (st + n as i32, sg),
                crate::cards::Lasting::Strength(n) => (st, sg + n as i32),
                crate::cards::Lasting::Superior(_)
                | crate::cards::Lasting::AggravatedHands
                | crate::cards::Lasting::Bleed(_)
                | crate::cards::Lasting::UnlockAtEndOfTurn
                | crate::cards::Lasting::MayUnlockAfterMinionPhase
                | crate::cards::Lasting::PlaysAsVampire(_)
                | crate::cards::Lasting::Hobbled(_)
                | crate::cards::Lasting::MayUnlockForBloodAfterSuccess { .. } => (st, sg),
                crate::cards::Lasting::Votes(_)
                | crate::cards::Lasting::DisciplineBloodOff(_)
                | crate::cards::Lasting::Sidelined
                | crate::cards::Lasting::PlaysDisciplineAs { .. }
                | crate::cards::Lasting::CannotBlock
                | crate::cards::Lasting::DisciplineLevel(_)
                | crate::cards::Lasting::CastsNoVotes
                | crate::cards::Lasting::FirstRoundSorceryStrikes
                | crate::cards::Lasting::NoBleedOrPolitical
                | crate::cards::Lasting::ImmuneNonAggravated
                | crate::cards::Lasting::AsMortalAlly
                | crate::cards::Lasting::Expelled => (st, sg),
                crate::cards::Lasting::StrengthWhileLifeAtLeast { life, n } => {
                    if self.minions[m.index()].blood >= life {
                        (st, sg + n as i32)
                    } else {
                        (st, sg)
                    }
                }
            })
    }

    /// Lasting bleed bonuses plus turn-long clan and seat bleed bonuses.
    pub fn lasting_bleed(&self, m: MinionId) -> i32 {
        let clan = self.minions[m.index()].clan();
        self.minions[m.index()]
            .timed
            .iter()
            .map(|&(l, ..)| match l {
                crate::cards::Lasting::Bleed(n) => n as i32,
                _ => 0,
            })
            .sum::<i32>()
            + self
                .clan_bleed_this_turn
                .iter()
                .filter(|&&(c, _)| clan == Some(c) && self.minions[m.index()].is_vampire())
                .map(|&(_, n)| n as i32)
                .sum::<i32>()
            + self
                .seat_bleed_this_turn
                .0
                .iter()
                .filter(|&&(s, _)| s == self.minions[m.index()].owner)
                .map(|&(_, n)| n as i32)
                .sum::<i32>()
    }

    pub fn unlock_at_end_of_turn(&mut self, m: MinionId) {
        let seat = self.active;
        let timed = &mut self.minions[m.index()].timed;
        let entry = (
            crate::cards::Lasting::UnlockAtEndOfTurn,
            Expiry::EndOfTurn,
            seat,
        );
        if !timed.contains(&entry) {
            timed.push(entry);
        }
    }

    /// Base strength before modifiers (rulebook "Hand Strike": 1 for vampires;
    /// printed strength for allies).
    pub fn base_strength(&self, m: MinionId) -> u8 {
        // Overrides base strength to `n`, mods on top (LSJ 19971211-2).
        if let Some(n) = self.borne(m).find_map(|l| match l.modifier {
            Modifier::HostBaseStrength(n) => Some(n),
            _ => None,
        }) {
            return n;
        }
        if matches!(self.minions[m.index()].kind, MinionKind::GreatBeast { .. }) {
            return 4;
        }
        let life = if self.bears(m, Modifier::StrengthPerLife) {
            self.minions[m.index()].blood
        } else {
            0
        };
        self.ally_body(m).map_or(1, |b| b.strength) + life
    }

    pub fn damage_cap(&self, m: MinionId) -> Option<u8> {
        self.borne(m)
            .filter_map(|l| match l.modifier {
                Modifier::DamageCapPerEffect(n) => Some(n),
                _ => None,
            })
            .min()
    }

    /// Whether `seat`'s hand can pay the discards required by `terms`.
    pub fn discard_terms_met(&self, seat: SeatId, terms: Option<cards::Terms>) -> bool {
        let hand = &self.seats[seat.index()].hand;
        match terms {
            Some(cards::Terms::Discard { n, of }) => self.hand_picks(seat, of).len() >= n as usize,
            Some(cards::Terms::DiscardAny { of }) => !self.hand_picks(seat, of).is_empty(),
            Some(cards::Terms::DiscardSameName(n)) => hand
                .iter()
                .any(|&c| hand.iter().filter(|&&d| d == c).count() >= n as usize),
            _ => true,
        }
    }

    pub fn hand_picks(&self, seat: SeatId, of: cards::CardFilter) -> Vec<u8> {
        self.seats[seat.index()]
            .hand
            .iter()
            .enumerate()
            .filter(|(_, &c)| of.matches(c))
            .map(|(i, _)| i as u8)
            .collect()
    }

    /// Controller of card in play (spec §1.12.1; rulebook "Trophy";
    /// owner, 2026-09-06): minion cards and trophies follow their
    /// host's controller.
    pub fn card_controller(&self, id: CardId) -> SeatId {
        let c = &self.cards[id.index()];
        if let Some(m) = c.body {
            return self.minions[m.index()].owner;
        }
        let master = LIBRARY[c.card as usize].types.contains(&CardType::Master);
        // Cards that retain original controller even when on another's minion.
        let still_yours = cards::lookup(c.card).is_some_and(|d| {
            d.modes
                .get(c.mode as usize)
                .is_some_and(|m| m.effects.contains(&cards::Effect::StillYours))
        });
        // Follows user's controller (RTR 19960708), staying with last
        // controller once user leaves (RTR 19960112, `users_last_controller`).
        let follows = cards::lookup(c.card).is_some_and(|d| {
            d.modes
                .get(c.mode as usize)
                .is_some_and(|m| m.effects.contains(&cards::Effect::ControllerFollowsUser))
        });
        if follows {
            return match c.by.filter(|b| self.minions[b.index()].in_play) {
                Some(b) => self.minions[b.index()].owner,
                None => c.controller,
            };
        }
        // Trophies follow host vampire's controller (rulebook "Trophy").
        match c.host {
            Some(h)
                if (!master || cards::is_trophy(c.card))
                    && !still_yours
                    && c.controller_override.0 == 0 =>
            {
                self.minions[h.index()].owner
            }
            _ => c.controller,
        }
    }

    /// Copy of unique `card` is in play under `seat`, contested or not: no
    /// self-contest (rulebook "Contested Cards"; spec §1.13.1).
    pub fn controls_unique_copy(&self, seat: SeatId, card: u16) -> bool {
        (LIBRARY[card as usize].labels.contains(&Label::Unique)
            || cards::makes_unique_vampire(card))
            && self.cards.iter().enumerate().any(|(i, c)| {
                c.in_play
                    && self.card_controller(CardId(i as u32)) == seat
                    && LIBRARY[c.card as usize].name == LIBRARY[card as usize].name
            })
    }

    /// Rival minion `m` shares a unique copy held by `seat`
    /// (spec §1.13; LSJ 20030304; RTR 19980928).
    pub fn controls_vampire_copy(&self, seat: SeatId, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.owner != seat
            && (v.crypt_card().is_some_and(|c| self.controls_copy(seat, c))
                || v.kind
                    .ally_card()
                    .is_some_and(|c| self.controls_unique_copy(seat, c)))
    }

    fn printers(
        &self,
        stat: Stat,
    ) -> impl Iterator<Item = (MinionId, &Minion, &'static cards::VampireDef)> {
        let none = self
            .printable
            .is_some_and(|set| !cards::holds_stat(&set, stat));
        let scanned = if none { 0 } else { self.minions.len() };
        self.minions[..scanned]
            .iter()
            .enumerate()
            .filter_map(move |(i, v)| {
                (v.present() && v.crypt_card().is_some())
                    .then(|| cards::printing(v, stat))
                    .flatten()
                    .map(|def| (MinionId(i as u32), v, def))
            })
    }

    /// True if any in-play minion or `Modifier::BearerPrints` prints `stat`;
    /// fast-path guard before `printed_mod`.
    pub fn printed_in_play(&self, stat: Stat) -> bool {
        self.printers(stat).next().is_some() || self.borne_prints(stat).next().is_some()
    }

    /// `Modifier::BearerPrints` layers; checks `present()` directly because
    /// `layer_active` reads printed text (avoids loop).
    fn borne_prints(
        &self,
        stat: Stat,
    ) -> impl Iterator<Item = (MinionId, &'static cards::Printed)> + '_ {
        let layers = if cards::borne_printable(stat) {
            &self.layers[..]
        } else {
            &[]
        };
        layers.iter().flat_map(move |l| {
            let (text, bearer) = match l.modifier {
                Modifier::BearerPrints(t)
                    if l.scope == Scope::InPlay && self.cards[l.source.index()].present() =>
                {
                    (t, self.cards[l.source.index()].bearer())
                }
                _ => (&[][..], None),
            };
            text.iter()
                .filter(move |p| p.stat == stat && p.to == cards::PrintedTo::Itself)
                .filter_map(move |p| bearer.map(|b| (b, p)))
        })
    }

    /// Live printed modifiers to `m`'s `stat` from in-play vampires (including
    /// torpor, LSJ 20011022).
    pub fn printed_mod(&self, m: MinionId, stat: Stat, ctx: PrintedCtx) -> i32 {
        self.printed_mod_of(m, stat, ctx, false)
    }

    /// Part of `printed_mod` scaled by `Per` other than `One` (re-read by
    /// `LiveCount` vote sources).
    pub fn printed_per_count(&self, m: MinionId, stat: Stat, ctx: PrintedCtx) -> i32 {
        self.printed_mod_of(m, stat, ctx, true)
    }

    fn printed_mod_of(&self, m: MinionId, stat: Stat, ctx: PrintedCtx, per_count: bool) -> i32 {
        use crate::cards::PrintedTo;
        let owner = self.minions[m.index()].owner;
        let mut total = 0;
        for (source, v, def) in self.printers(stat) {
            for p in def
                .printed
                .iter()
                .filter(|p| p.stat == stat && (!per_count || p.per != crate::cards::Per::One))
            {
                let applies = match p.to {
                    PrintedTo::Itself => source == m,
                    PrintedTo::Opponent => ctx.opponent == Some(source),
                    PrintedTo::OthersControlled => source != m && v.owner == owner,
                    PrintedTo::Others => source != m,
                };
                if applies
                    && p.requires
                        .iter()
                        .all(|&r| self.printed_holds(r, source, m, ctx))
                {
                    total += p.n as i32 * self.printed_count(p.per, source, ctx);
                }
            }
        }
        for (bearer, p) in self.borne_prints(stat) {
            if bearer == m
                && (!per_count || p.per != crate::cards::Per::One)
                && p.requires.iter().all(|&r| self.printed_holds(r, m, m, ctx))
            {
                total += p.n as i32 * self.printed_count(p.per, m, ctx);
            }
        }
        total
    }

    /// Imbued's creed, stored in its clan field (spec §5.5; ANK 20180719-3).
    pub fn creed(&self, m: MinionId) -> Option<&'static str> {
        match self.minions[m.index()].kind {
            MinionKind::Imbued(c) => Some(CRYPT[c as usize].clan),
            _ => None,
        }
    }

    pub fn clan_or_creed(&self, m: MinionId) -> Option<&'static str> {
        self.minions[m.index()].clan().or_else(|| self.creed(m))
    }

    /// Meets clan requirement to play a card, including printed "as if" grants
    /// (plays only: LSJ 20050119, 20101013).
    pub fn meets_clan(&self, m: MinionId, clans: &[&str], by_methuselah: bool) -> bool {
        let v = &self.minions[m.index()];
        self.clan_or_creed(m).is_some_and(|c| clans.contains(&c))
            || v.present()
                && cards::vampire_of(v)
                    .and_then(|d| d.plays_as)
                    .is_some_and(|p| {
                        p.clans.iter().any(|c| clans.contains(c))
                            && (p.methuselah || !by_methuselah)
                    })
            || v.present()
                && self.printed_mod(m, Stat::PlaysAsAnySectAndClan, PrintedCtx::default()) > 0
    }

    /// Recruits ally `card` ignoring clan/sect/title requirements (including
    /// via another card, LSJ 20100413; never burn option, LSJ 20050225).
    pub fn recruits_as_if(&self, m: MinionId, card: u16) -> bool {
        let v = &self.minions[m.index()];
        let lib = &LIBRARY[card as usize];
        v.present()
            && cards::vampire_of(v)
                .and_then(|d| d.recruits_as_if)
                .is_some_and(|l| lib.types.contains(&CardType::Ally) && lib.labels.contains(&l))
    }

    /// Minion itself is of `card`'s required clan (for effects in play; "as if"
    /// plays excluded, ANK 20220816-2).
    pub fn of_card_clan(&self, m: MinionId, card: u16) -> bool {
        let clans = LIBRARY[card as usize].clans;
        clans.is_empty() || self.clan_or_creed(m).is_some_and(|c| clans.contains(&c))
    }

    /// Printed cost reduction for `card` in `mode`, including when put in play
    /// by another card (ANK 20210913; spec §1.7.3).
    pub fn printed_cost_off(&self, m: MinionId, card: u16, mode: u8) -> CostOff {
        self.printed_cost_off_x(m, card, mode, 0)
    }

    /// Blood/pool reduction on a card played on `target` by
    /// another card/minion.
    pub fn played_on_cost_off(
        &self,
        target: cards::Target,
        actor: Option<MinionId>,
        card: u16,
        mode: u8,
    ) -> u8 {
        let cards::Target::Minion(t) = target else {
            return 0;
        };
        if actor == Some(t) {
            return 0;
        }
        let ctx = PrintedCtx {
            card: Some((card, mode)),
            ..PrintedCtx::default()
        };
        self.printed_mod(t, Stat::CostOffPlayedOn, ctx).max(0) as u8
    }

    /// Effective card type for playing `card` in `mode` by `m`
    /// (rules-digest D18).
    pub fn played_as(&self, m: Option<MinionId>, card: u16, mode: u8) -> Option<CardType> {
        let lib = &LIBRARY[card as usize];
        if lib.types.len() == 1 {
            return lib.types.first().copied();
        }
        let combat = cards::lookup(card)
            .and_then(|d| d.modes.get(mode as usize))
            .is_some_and(|md| md.windows.iter().all(|w| w.is_combat()));
        if combat && lib.types.contains(&CardType::Combat) {
            Some(CardType::Combat)
        } else if lib.types.contains(&CardType::ActionModifier) && m.is_some() && self.acting == m {
            Some(CardType::ActionModifier)
        } else if lib.types.contains(&CardType::Reaction) {
            Some(CardType::Reaction)
        } else {
            lib.types
                .iter()
                .copied()
                .find(|&t| t != CardType::Combat || combat)
        }
    }

    /// Unconditional minion cost modifiers for `card` in `mode`, excluding
    /// play-only or action-limited discounts (LSJ 20040701, ANK 20181215).
    fn unconditional_cost_off(&self, m: MinionId, card: u16, mode: u8) -> CostOff {
        let ctx = PrintedCtx {
            card: Some((card, mode)),
            ..PrintedCtx::default()
        };
        let n = |stat| self.printed_mod(m, stat, ctx).max(0) as u8;
        let lib = &LIBRARY[card as usize];
        let clan_off = cards::lookup(card)
            .and_then(|d| d.cheaper_for)
            .filter(|(clan, _)| self.minions[m.index()].clan() == Some(*clan))
            .map_or(0, |(_, n)| n);
        // Discipline-specific discount applies only to played mode on matching
        // clan (spec §1.12.2).
        let tags = lib.modes.get(mode as usize).map_or(&[][..], |md| md.tags);
        let clan = self.minions[m.index()].clan();
        let path_off: u8 = self
            .in_play_layers()
            .map(|l| match l.modifier {
                Modifier::HostDisciplineBloodOff { discipline, n, who }
                    if self.cards[l.source.index()].host == Some(m)
                        && who.is(self, m)
                        && tags.iter().any(|t| t.eq_ignore_ascii_case(discipline)) =>
                {
                    n
                }
                Modifier::ClanDisciplineBloodOff {
                    clan: c,
                    discipline,
                    n,
                    slave,
                } if clan == Some(c)
                    && tags.iter().any(|t| t.eq_ignore_ascii_case(discipline))
                    && (!slave || self.slave_clan(m).is_some()) =>
                {
                    n
                }
                _ => 0,
            })
            .sum();
        let any_discipline = lib
            .modes
            .get(cards::library_mode(card, mode as usize))
            .is_some_and(|md| md.tags.iter().any(|t| cards::is_discipline(t)));
        let lasting_off: u8 = if any_discipline {
            self.minions[m.index()]
                .timed
                .iter()
                .map(|&(l, ..)| match l {
                    crate::cards::Lasting::DisciplineBloodOff(n) => n,
                    _ => 0,
                })
                .sum()
        } else {
            0
        };
        CostOff {
            pool: n(Stat::PoolCostOff),
            blood: n(Stat::BloodCostOff) + clan_off + path_off + lasting_off,
            either: n(Stat::CostOff),
            blood_extra: (-self.printed_mod(m, Stat::BloodCostOff, ctx)).max(0) as u8,
        }
    }

    /// Effective `(pool, blood)` cost of `card` in `mode` for cost checks and
    /// readers (LSJ 20040701, ANK 20181215, RTR 19941109, LSJ 20091124).
    pub fn effective_card_cost(
        &self,
        payer: SeatId,
        minion: Option<MinionId>,
        card: u16,
        mode: u8,
    ) -> (i32, u8) {
        let target = minion.map_or(cards::Target::None, cards::Target::Minion);
        let mut pool = cards::pool_cost(self, payer, card, target);
        let mut blood = cards::blood_cost(self, card, 0);
        if let Some(m) = minion {
            self.unconditional_cost_off(m, card, mode)
                .apply(&mut pool, &mut blood);
        }
        let lib = &LIBRARY[card as usize];
        // `cards::pool_cost` already discounts master locations' pool cost.
        if lib.labels.contains(&Label::Location) {
            let off = self.location_discount(payer);
            if !lib.types.contains(&CardType::Master) {
                crate::plays::reduce(&mut pool, &mut blood, off);
            } else if lib.pool_cost == crate::library::Cost::None {
                blood = blood.saturating_sub(off);
            }
        }
        (pool, blood)
    }

    /// Effective `(pool, blood)` cost of a card in play (or after leaving).
    pub fn effective_card_cost_in_play(&self, id: CardId) -> (i32, u8) {
        let c = &self.cards[id.index()];
        self.effective_card_cost(
            self.card_controller(id),
            c.host.filter(|_| c.present()),
            c.card,
            c.mode,
        )
    }

    /// Like `printed_cost_off` with chosen X cost (halved after choosing if
    /// applicable; owner, 2026-10-14: rules-qa 70.17).
    pub fn printed_cost_off_x(&self, m: MinionId, card: u16, mode: u8, x: u8) -> CostOff {
        let mut off = self.unconditional_cost_off(m, card, mode);
        // Halved (rounded down) unless played as an action modifier
        // (owner, 2026-10-14: rules-qa 70.17).
        let lib = &LIBRARY[card as usize];
        let as_modifier = lib.types.contains(&CardType::ActionModifier)
            && (lib.types.len() == 1
                || self.acting == Some(m)
                    && !cards::lookup(card)
                        .and_then(|d| d.modes.get(mode as usize))
                        .is_some_and(|md| md.windows.iter().all(|w| w.is_combat())));
        let base = match lib.blood_cost {
            crate::library::Cost::Fixed(c) => c,
            crate::library::Cost::X => x,
            crate::library::Cost::None => 0,
        };
        // Doubled first (`card_surcharge`), then halved (PIB 20150917).
        let base = if self.bears(m, Modifier::DoublesBloodCosts) {
            2 * base
        } else {
            base
        };
        let half = if !as_modifier && self.hosts(m, Modifier::HalvesBloodCosts) {
            base - base / 2
        } else {
            0
        };
        // Combat-card blood discount applies only to vampires
        // with usable equipment.
        let as_combat = lib.types.contains(&CardType::Combat)
            && (lib.types.len() == 1
                || cards::lookup(card)
                    .and_then(|d| d.modes.get(mode as usize))
                    .is_some_and(|md| md.windows.iter().all(|w| w.is_combat())));
        let equip_off: u8 = if as_combat && self.minions[m.index()].is_vampire() {
            self.borne(m)
                .map(|l| match l.modifier {
                    Modifier::BearerCombatCostOff(k) => k,
                    _ => 0,
                })
                .sum()
        } else {
            0
        };
        off.blood += half + equip_off;
        off
    }

    /// Single mutator for gaining pool (`Seat::lose_pool` decreases);
    /// redirected to bank if turn-gain withheld (ANK 20181105).
    pub fn gain_pool(&mut self, seat: SeatId, n: i32) {
        if n <= 0 || seat == self.active && self.pool_gain_withheld(seat) {
            return;
        }
        self.seats[seat.index()].pool += n;
        if seat == self.active && self.in_master_phase.0 > 0 && self.master_pool_gain.0 == 0 {
            self.master_pool_gain = Unhashed(1);
        }
    }

    fn pool_gain_withheld(&self, seat: SeatId) -> bool {
        let s = &self.seats[seat.index()];
        !s.has_edge
            && s.half_vps < 2
            && self
                .in_play_layers()
                .any(|l| l.modifier == Modifier::PoolGainNeedsEdgeOrVp)
    }

    /// Present vampire of another seat that crypt card `c` would contest.
    pub fn copy_controlled_by_other(&self, c: u16, seat: SeatId) -> Option<MinionId> {
        let name = crate::crypt::CRYPT[c as usize].name;
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .find(|&m| {
                let v = &self.minions[m.index()];
                v.present()
                    && v.owner != seat
                    && v.crypt_card()
                        .is_some_and(|k| crate::crypt::CRYPT[k as usize].name == name)
            })
    }

    /// True if any vampire of `c`'s name is in play (ANK 20240118).
    pub fn name_in_play(&self, c: u16) -> bool {
        let name = crate::crypt::CRYPT[c as usize].name;
        self.minions.iter().any(|v| {
            v.in_play
                && v.crypt_card()
                    .is_some_and(|k| crate::crypt::CRYPT[k as usize].name == name)
        })
    }

    /// In-play unique vampire of `name` and `sect` (including torpor).
    pub fn in_play_named_of_sect(&self, name: &str, sect: crate::crypt::Sect) -> Option<MinionId> {
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .find(|&m| {
                let v = &self.minions[m.index()];
                v.present() && v.is_vampire() && v.name() == name && self.sect_of(m) == Some(sect)
            })
    }

    /// True if a unique minion of `name` is ready (LSJ 20070928-2: named
    /// represented allies count; ANK 20221102: not created vampires).
    pub fn ready_named(&self, name: &str, of: Option<SeatId>) -> bool {
        self.minions.iter().any(|o| {
            o.ready()
                && (o.is_vampire()
                    || matches!(o.kind, MinionKind::Represented { of: r, .. } if r.named))
                && o.name() == name
                && of.is_none_or(|s| o.owner == s)
        })
    }

    fn printed_holds(
        &self,
        r: Requirement,
        source: MinionId,
        actor: MinionId,
        ctx: PrintedCtx,
    ) -> bool {
        use crate::cards::Requirement as R;
        let src = &self.minions[source.index()];
        let me = &self.minions[actor.index()];
        let opp = ctx.opponent.map(|o| &self.minions[o.index()]);
        match r {
            R::ThisVampireReady => src.ready(),
            R::InOwnMasterPhase => ctx.master_phase_of == Some(src.owner),
            R::SourceSectIn(sects) => self.sect_of(source).is_some_and(|s| sects.contains(&s)),
            R::TargetSeatHasEdge => ctx.target.is_some_and(|t| self.seats[t.index()].has_edge),
            R::SourceHoldsNone(h) => self.holds_count(source, h) == 0,
            R::OtherReadyTitled(classes) => self.minions.iter().enumerate().any(|(i, v)| {
                i != source.index()
                    && v.ready()
                    && classes
                        .iter()
                        .any(|c| c.matches(self.title_of(MinionId(i as u32))))
            }),
            R::ActorGraftedAlly => me.is_ally() && me.grafts > 0,
            // Applies in torpor too (LSJ 20011022).
            R::HostLocked => src.locked,
            R::HostUnlocked => !src.locked,
            R::SourceActing => self.acting == Some(source),
            R::ActorClaimsTitleIn(classes) => {
                let t = self.title_of_ignoring_gehenna(actor);
                classes.iter().any(|c| c.matches(t))
            }
            // Dual-type card played as a reaction counts (PIB 20150924-2).
            R::PlayedAsReaction => ctx.card.is_some_and(|(c, _)| {
                let types = crate::library::LIBRARY[c as usize].types;
                types.contains(&crate::library::CardType::Reaction)
                    && (!types.contains(&crate::library::CardType::ActionModifier) || ctx.reacting)
            }),
            R::PlayedAsCombat => ctx.card.is_some_and(|(c, mode)| played_as_combat(c, mode)),
            R::PlayedNotAsCombat => ctx.card.is_some_and(|(c, mode)| !played_as_combat(c, mode)),
            R::HandHas(f, n) => self.hand_picks(src.owner, f).len() >= n as usize,
            R::PlayedInStrikeMode => ctx
                .card
                .is_some_and(|(c, mode)| crate::plays::is_strike_mode(c, mode)),
            R::DiablerizedOlder => src.diablerized_older,
            R::ActionDirected => ctx.directed == Some(true),
            R::ActionUndirected => ctx.directed == Some(false),
            R::IsBleed => ctx.kind == Some(ActionKind::Bleed),
            R::NotBleed => ctx.kind.is_some_and(|k| k != ActionKind::Bleed),
            R::IsHunt => ctx.is_hunt(),
            R::RulebookHunt => ctx.kind == Some(ActionKind::Hunt),
            R::IsDiablerie => ctx.kind == Some(ActionKind::Diablerie),
            R::IsEmploy => ctx.employ_action || ctx.kind == Some(ActionKind::Employ),
            R::IsRecruitOrEmploy => {
                ctx.employ_action
                    || ctx.recruit_action
                    || matches!(ctx.kind, Some(ActionKind::Recruit | ActionKind::Employ))
            }
            R::IsEquipWeaponFromHand => ctx.equip_weapon,
            R::IsEquipAction => ctx.equip_action,
            R::ActionEntersCombat => ctx.enters_combat,
            R::ActionNotEnteringCombat => ctx.kind.is_some() && !ctx.enters_combat,
            R::ActionPutsVampireInPlay => ctx.puts_vampire_in_play,
            R::PlayedPutsVampireInPlay => ctx.card.is_some_and(|(c, mode)| {
                cards::lookup(c)
                    .and_then(|d| d.modes.get(mode as usize))
                    .is_some_and(|m| cards::puts_vampire_in_play(m.effects))
            }),
            R::OpponentAlly => opp.is_some_and(|o| o.is_ally()),
            R::OpponentNonMortalAlly => ctx
                .opponent
                .is_some_and(|o| self.minions[o.index()].is_ally() && !self.is_mortal(o)),
            R::OpponentInfernal => ctx.opponent.is_some_and(|o| self.is_infernal(o)),
            R::PreyControlsReadyTitled(classes) => {
                let prey = self.prey(src.owner);
                self.minions_of(prey).any(|m| {
                    self.minions[m.index()].ready()
                        && classes.iter().any(|c| c.matches(self.title_of(m)))
                })
            }
            R::DirectedAtCard(filters) => {
                ctx.directed == Some(true)
                    && ctx
                        .target_card
                        .is_some_and(|c| filters.iter().any(|f| f.matches(c)))
            }
            R::SourceCalledReferendum => ctx.calling == Some(source),
            R::OtherCalledReferendum => ctx.calling.is_some_and(|c| c != source),
            R::ReferendumGrantsTitle(classes) => ctx
                .referendum_title
                .is_some_and(|t| classes.iter().any(|c| c.matches(t))),
            R::OpponentMarkedForBlocks => ctx
                .opponent
                .is_some_and(|o| self.unlock_marks.contains(&(UnlockMark::Blocks, o, source))),
            R::NoEdge => !self.seats[src.owner.index()].has_edge,
            R::HasEdge => self.seats[src.owner.index()].has_edge,
            R::TargetSeatControlsClan(clans) => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    self.minions[m.index()]
                        .clan()
                        .is_some_and(|c| clans.contains(&c))
                })
            }),
            // Read against the bleed target.
            R::TargetSeatControlsReadyClan { clans, not } => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    let v = &self.minions[m.index()];
                    v.ready() && v.clan().is_some_and(|c| clans.contains(&c))
                }) != not
            }),
            R::TargetSeatControlsYoungerReadyClan(clan) => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    let v = &self.minions[m.index()];
                    v.ready() && v.clan() == Some(clan) && self.younger_than(m, source)
                })
            }),
            R::TargetSeatControlsReadyAlly => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    let v = &self.minions[m.index()];
                    v.ready() && v.is_ally()
                })
            }),
            R::TargetSeatControlsReadyMinion => ctx
                .target
                .is_some_and(|s| self.minions_of(s).any(|m| self.minions[m.index()].ready())),
            R::TargetSeatNoReadyCapacityAbove(n) => ctx.target.is_some_and(|s| {
                !self.minions_of(s).any(|m| {
                    self.minions[m.index()].ready() && self.capacity_of(m).is_some_and(|c| c > n)
                })
            }),
            R::SourceInTorpor => src.in_play && src.in_torpor,
            R::ActorOfSourcesPredator => {
                self.minions[actor.index()].owner == self.predator(src.owner)
            }
            R::ActorOfSourcesPreyOrPredator => {
                let o = self.minions[actor.index()].owner;
                o != src.owner && (o == self.predator(src.owner) || o == self.prey(src.owner))
            }
            R::ActorCapacityAtMost(n) => {
                me.is_vampire() && self.capacity_of(actor).is_some_and(|c| c <= n)
            }
            R::OpponentTitleIn(classes) => ctx
                .opponent
                .is_some_and(|o| classes.iter().any(|c| c.matches(self.title_of(o)))),
            R::OpponentTitleNotIn(classes) => ctx
                .opponent
                .is_some_and(|o| !classes.iter().any(|c| c.matches(self.title_of(o)))),
            R::ActorHasDiscipline(d) => self.has_discipline(actor, d),
            R::TargetIsSourceController => ctx.target == Some(src.owner),
            R::TargetSeatControlsReadySect { sect, not } => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    let v = &self.minions[m.index()];
                    v.ready() && v.is_vampire() && (self.sect_of(m) == Some(sect)) != not
                })
            }),
            R::TargetSeatControlsTitledOutside(sects) => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    self.minions[m.index()].is_vampire()
                        && self.title_of(m) != crate::crypt::Title::None
                        && !self.sect_of(m).is_some_and(|x| sects.contains(&x))
                })
            }),
            R::ControllersPreyHasMorePool => {
                self.seats[self.prey(src.owner).index()].pool > self.seats[src.owner.index()].pool
            }
            R::HostInCombat => self.combatants.is_some_and(|p| p.contains(&source)),
            // Any Methuselah the action is directed at (PIB 20150526).
            R::TargetSeatControlsReadyTitled(classes) => (0..self.seats.len())
                .map(|i| SeatId(i as u8))
                .filter(|&s| ctx.targets.contains(s) || ctx.target == Some(s))
                .any(|s| {
                    self.minions_of(s).any(|m| {
                        self.minions[m.index()].ready()
                            && classes.iter().any(|c| c.matches(self.title_of(m)))
                    })
                }),
            // Any Methuselah the action is directed at (PIB 20150526).
            R::TargetSeatControlsNoReadySect(sect) => (0..self.seats.len())
                .map(|i| SeatId(i as u8))
                .filter(|&s| ctx.targets.contains(s) || ctx.target == Some(s))
                .any(|s| {
                    !self.minions_of(s).any(|m| {
                        let v = &self.minions[m.index()];
                        v.ready() && v.is_vampire() && self.sect_of(m) == Some(sect)
                    })
                }),
            R::SourceTitleIn(classes) => {
                let t = self.title_of(source);
                classes.iter().any(|c| c.matches(t))
            }
            R::ActorSectIn(sects) => self.sect_of(actor).is_some_and(|s| sects.contains(&s)),
            R::OpponentSectIn(sects) => ctx.opponent.is_some_and(|o| self.sect_in(o, sects)),
            // Opposing controller has an uncontested Gehenna
            // event or card in play.
            R::OpponentControllerHasGehenna => opp.is_some_and(|o| {
                self.cards.iter().enumerate().any(|(i, c)| {
                    c.present()
                        && self.card_controller(CardId(i as u32)) == o.owner
                        && LIBRARY[c.card as usize].labels.contains(&Label::Gehenna)
                })
            }),
            R::NotFirstRound => ctx.round > 1,
            R::GehennaInPlay(n) => self.gehenna_in_play() >= n as usize,
            R::NamedInPlay(name) => self.named_in_play(name),
            R::NoneNamedInPlay(name) => !self.named_in_play(name),
            R::SourceBloodOdd => src.blood % 2 == 1,
            R::ActorYoungerThanSource => me.is_vampire() && self.younger_than(actor, source),
            R::PreyControlsNoReadySect(sect) => {
                let prey = self.prey(src.owner);
                !self.minions_of(prey).any(|v| {
                    let x = &self.minions[v.index()];
                    x.ready() && x.is_vampire() && self.sect_of(v) == Some(sect)
                })
            }
            // Any Methuselah the action is directed at (PIB 20150526).
            R::TargetSeatControlsNoReadyTitled(classes) => (0..self.seats.len())
                .map(|i| SeatId(i as u8))
                .filter(|&s| ctx.targets.contains(s) || ctx.target == Some(s))
                .any(|s| {
                    !self.minions_of(s).any(|m| {
                        self.minions[m.index()].ready()
                            && classes.iter().any(|c| c.matches(self.title_of(m)))
                    })
                }),
            R::OpponentNotInfernal => ctx.opponent.is_some_and(|o| !self.is_infernal(o)),
            R::OpponentNotSubtype(l) => ctx.opponent.is_some_and(|o| !self.ally_of(o, &[l])),
            R::SourceFounderCountersAtLeast(n) => src.counter(cards::MinionCounter::Founder) >= n,
            R::NoGehennaInPlay => self.gehenna_in_play() == 0,
            R::FirstRound => ctx.round == 1,
            R::OtherNonHuntAction => ctx.kind.is_some() && !ctx.is_hunt() && !ctx.own_printed,
            R::ReadyNamed(name) => self.ready_named(name, None),
            R::OwnReadyNamed(name) => self.ready_named(name, Some(src.owner)),
            R::IsPolitical => ctx.kind == Some(ActionKind::Political),
            R::OpponentClan(c) => opp.and_then(|o| o.clan()) == Some(c),
            R::OpponentNotClan(c) => opp.is_some_and(|o| o.clan() != Some(c)),
            R::OpponentVampire => opp.is_some_and(|o| o.is_vampire()),
            R::OpponentCapacityAtMost(n) => ctx
                .opponent
                .and_then(|o| self.capacity_of(o))
                .is_some_and(|c| c <= n),
            R::OpponentCapacityAtLeast(n) => ctx
                .opponent
                .and_then(|o| self.capacity_of(o))
                .is_some_and(|c| c >= n),
            R::ActionRequiresDiscipline(d) => crate::actions::action_requires_discipline(
                self,
                ctx.action_card,
                ctx.action_ability,
                d,
            ),
            R::ActionCardRequiresDiscipline(d) => ctx.action_card.is_some_and(|(c, mode)| {
                crate::plays::played_disciplines(c, mode)
                    .iter()
                    .any(|t| cards::discipline_key(t) == d)
            }),
            R::OpponentNamed(n) => opp.is_some_and(|o| o.name() == n),
            R::ActorOfOtherMethuselah => me.owner != src.owner,
            R::DirectedAtYourMinion => {
                ctx.directed == Some(true)
                    && ctx
                        .target_minions
                        .iter()
                        .flatten()
                        .any(|&m| self.minions[m.index()].owner == src.owner)
            }
            // Action targeting a card is directed at its
            // controller (spec §3.1.4).
            R::DirectedAtYourCard(filters) => {
                ctx.targets.contains(src.owner)
                    && ctx
                        .target_card
                        .is_some_and(|c| filters.iter().any(|f| f.matches(c)))
            }
            R::DirectedAtThisVampire => {
                ctx.directed == Some(true) && ctx.target_minions.contains(&Some(source))
            }
            R::DirectedAtYourOtherMinion => {
                ctx.directed == Some(true)
                    && ctx
                        .target_minions
                        .iter()
                        .flatten()
                        .any(|&m| m != source && self.minions[m.index()].owner == src.owner)
            }
            R::DirectedAtYourClan(clan) => {
                ctx.directed == Some(true)
                    && ctx.target_minions.iter().flatten().any(|&m| {
                        let v = &self.minions[m.index()];
                        v.owner == src.owner && v.clan() == Some(clan)
                    })
            }
            R::OpponentRedList => ctx.opponent.is_some_and(|o| self.is_red_list(o)),
            R::CallerTitleIn(classes) => ctx
                .calling
                .is_some_and(|c| classes.iter().any(|k| k.matches(self.title_of(c)))),
            R::OpponentSubtype(l) => opp
                .and_then(|o| o.kind.ally_card())
                .is_some_and(|card| LIBRARY[card as usize].labels.contains(&l)),
            R::ActorSubtype(l) => me
                .kind
                .ally_card()
                .is_some_and(|card| LIBRARY[card as usize].labels.contains(&l)),
            // Younger/older compares vampires only (allies have no capacity).
            R::OpponentYounger => ctx.opponent.is_some_and(|o| self.younger_than(o, actor)),
            R::OpponentAllyOrYounger => {
                opp.is_some_and(|o| o.is_ally())
                    || ctx.opponent.is_some_and(|o| self.younger_than(o, actor))
            }
            R::OpponentOlder => ctx.opponent.is_some_and(|o| self.younger_than(actor, o)),
            R::ActorCorruptedBySource => me.corruption_of(src.owner) > 0,
            R::ActorCorrupted => me.corruption.iter().any(|&(_, n)| n > 0),
            R::OpponentCorruptedBySource => opp.is_some_and(|o| o.corruption_of(src.owner) > 0),
            R::OpponentSeduced => {
                opp.is_some_and(|o| o.counter(cards::MinionCounter::Seduction) > 0)
            }
            R::OpponentTitled => ctx
                .opponent
                .is_some_and(|o| self.title_of(o) != Title::None),
            R::ActorClan(c) => me.clan() == Some(c),
            R::ActorVampire => me.is_vampire(),
            R::ActorTitleIn(classes) => classes.iter().any(|c| c.matches(self.title_of(actor))),
            R::ActorUntitled => self.title_of(actor) == crate::crypt::Title::None,
            R::PoolAtMost(n) => self.seats[src.owner.index()].pool <= n as i32,
            R::ControlsLocation | R::ControlsNoLocation => {
                (self.locations_controlled(src.owner) > 0) == (r == R::ControlsLocation)
            }
            R::BurnsLocationYouControl => ctx
                .burned_card
                .is_some_and(|c| self.controls_location(src.owner, c)),
            R::TargetSeatControlsLocation => {
                ctx.target.is_some_and(|s| self.locations_controlled(s) > 0)
            }
            // "Requiring" means played using that Discipline in the chosen
            // mode (spec §1.12.2).
            R::PlayedCard(f) => ctx.card.is_some_and(|(c, _)| f.matches(c)),
            R::EntrantLabeled(l) => ctx.entrant.contains(&l),
            R::PlayedRequiresDiscipline(d) => ctx.card.is_some_and(|(c, mode)| {
                crate::plays::played_disciplines(c, mode)
                    .iter()
                    .any(|t| cards::discipline_key(t) == d)
            }),
            // None of these Disciplines required in the played
            // mode (spec §1.12.2).
            R::PlayedRequiresNone(ds) => ctx.card.is_some_and(|(c, mode)| {
                !crate::plays::played_disciplines(c, mode)
                    .iter()
                    .any(|t| ds.contains(&cards::discipline_key(t)))
            }),
            R::AnyOf(alternatives) => alternatives.iter().any(|reqs| {
                reqs.iter()
                    .all(|&q| self.printed_holds(q, source, actor, ctx))
            }),
            // Unique crypt names only, not created vampires (ANK 20221102).
            R::NoReadyNamed(name) => !self.ready_named(name, None),
            R::ControlsNoReadyOlderOfClan(clan) => !self.minions_of(src.owner).any(|o| {
                let w = &self.minions[o.index()];
                matches!(w.kind, MinionKind::Vampire(_))
                    && w.ready()
                    && w.clan() == Some(clan)
                    && self.younger_than(source, o)
            }),
            R::ControlsOfClan(clan, n) => {
                self.minions_of(src.owner)
                    .filter(|&o| {
                        let w = &self.minions[o.index()];
                        w.is_vampire() && w.clan() == Some(clan)
                    })
                    .count()
                    >= n as usize
            }
            R::ControlsNoReadyTitled(classes) => !self.minions_of(src.owner).any(|o| {
                self.minions[o.index()].ready()
                    && classes.iter().any(|c| c.matches(self.title_of(o)))
            }),
            R::ControlsReadyTitledOther(classes) => self.minions_of(src.owner).any(|o| {
                o != source
                    && self.minions[o.index()].ready()
                    && classes.iter().any(|c| c.matches(self.title_of(o)))
            }),
            R::PredatorMoreReadyMinions => {
                let ready = |s: SeatId| {
                    self.minions_of(s)
                        .filter(|&o| self.minions[o.index()].ready())
                        .count()
                };
                let predator = self.predator(src.owner);
                predator != src.owner && ready(predator) > ready(src.owner)
            }
            R::PreyPoolAtMost(n) => {
                let prey = self.prey(src.owner);
                prey != src.owner && self.seats[prey.index()].pool <= n as i32
            }
            R::PreyControlsVampireNotOfSect(sect) => {
                let prey = self.prey(src.owner);
                prey != src.owner
                    && self.minions_of(prey).any(|v| {
                        self.minions[v.index()].is_vampire() && self.sect_of(v) != Some(sect)
                    })
            }
            R::ControlsVampireNamed(name) => self
                .minions
                .iter()
                .any(|v| v.owner == src.owner && v.present() && v.name() == name),
            _ => unreachable!("{r:?} is not a printed-modifier predicate"),
        }
    }

    fn printed_count(&self, per: cards::Per, source: MinionId, ctx: PrintedCtx) -> i32 {
        match per {
            cards::Per::One => 1,
            cards::Per::GehennaInPlay => self.gehenna_in_play() as i32,
            cards::Per::Diableries => self.minions[source.index()].diableries.0.len() as i32,
            cards::Per::Counters(k) => self.minions[source.index()].counter(k) as i32,
            cards::Per::VampiresInTargetAsh => ctx.target.map_or(0, |t| {
                self.seats[t.index()]
                    .ash_crypt
                    .iter()
                    .filter(|&&c| !CRYPT[c as usize].imbued)
                    .count() as i32
            }),
            cards::Per::TargetReadyVampiresCapacityAbove(n) => ctx.target.map_or(0, |t| {
                self.minions_of(t)
                    .filter(|&m| {
                        let v = &self.minions[m.index()];
                        v.ready() && v.is_vampire() && self.capacity_of(m).is_some_and(|c| c > n)
                    })
                    .count() as i32
            }),
            cards::Per::Held(h) => self.holds_count(source, h) as i32,
            cards::Per::LocationsControlled => {
                self.locations_controlled(self.minions[source.index()].owner) as i32
            }
            cards::Per::UniqueEquipmentOn => self
                .cards
                .iter()
                .filter(|c| {
                    let l = &LIBRARY[c.card as usize];
                    c.present()
                        && c.host == Some(source)
                        && l.types.contains(&CardType::Equipment)
                        && l.labels.contains(&Label::Unique)
                })
                .count() as i32,
            // Includes titled vampires in torpor (controlled).
            cards::Per::TitledOfTarget => ctx.target.map_or(0, |t| {
                self.minions_of(t)
                    .filter(|&m| {
                        self.minions[m.index()].is_vampire()
                            && self.title_of(m) != crate::crypt::Title::None
                    })
                    .count() as i32
            }),
            cards::Per::OtherOwnTitled(class) => {
                let owner = self.minions[source.index()].owner;
                self.minions_of(owner)
                    .filter(|&m| {
                        m != source
                            && self.minions[m.index()].is_vampire()
                            && class.matches(self.title_of(m))
                    })
                    .count() as i32
            }
            // Created vampires are non-unique (rules-digest D5).
            cards::Per::OwnReadyUniqueInfernal => {
                let owner = self.minions[source.index()].owner;
                self.minions_of(owner)
                    .filter(|&m| {
                        let v = &self.minions[m.index()];
                        v.ready() && v.vampire().is_some_and(|c| c.unique) && self.is_infernal(m)
                    })
                    .count() as i32
            }
            cards::Per::OwnReadyTitled => {
                let owner = self.minions[source.index()].owner;
                self.minions_of(owner)
                    .filter(|&m| {
                        let v = &self.minions[m.index()];
                        v.ready() && v.is_vampire() && self.title_of(m) != crate::crypt::Title::None
                    })
                    .count() as i32
            }
            // Excludes contested cards (out of play).
            cards::Per::UniqueHuntingGroundsInPlay => self
                .cards
                .iter()
                .filter(|c| {
                    let l = &LIBRARY[c.card as usize];
                    c.present()
                        && !c.effect_only
                        && l.labels.contains(&Label::HuntingGround)
                        && l.labels.contains(&Label::Unique)
                })
                .count() as i32,
            cards::Per::ReadyTitledOfOthers => {
                let owner = self.minions[source.index()].owner;
                (0..self.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&m| {
                        let v = &self.minions[m.index()];
                        v.owner != owner
                            && v.ready()
                            && v.is_vampire()
                            && self.title_of(m) != crate::crypt::Title::None
                    })
                    .count() as i32
            }
        }
    }

    /// Remaining MPAs for `s`: `Seat::mpa` plus live extra-MPA grants ("instead
    /// of one", spec §6.7.1).
    pub fn mpa_left(&self, s: SeatId) -> u8 {
        let seat = &self.seats[s.index()];
        let rumors = self.in_play_layers().any(|l| {
            l.modifier == Modifier::TwoMasterPhaseActionsForChosen
                && self.cards[l.source.index()].against.contains(s)
        });
        let two = !seat.second_mpa_spent
            && (rumors
                || self.minions_of(s).any(|m| {
                    self.printed_mod(m, Stat::TwoMasterPhaseActions, PrintedCtx::default()) > 0
                }));
        seat.mpa + u8::from(two)
    }

    /// Stamps newly entered minions; clears `entered_at` when out of play.
    pub fn settle_entries(&mut self) {
        for i in 0..self.minions.len() {
            let v = &self.minions[i];
            if !v.in_play {
                self.minions[i].entered_at = 0;
                self.minions[i].was_contested = Unhashed(false);
            } else if v.entered_at == 0 {
                self.entry_clock += 1;
                self.minions[i].entered_at = self.entry_clock;
                self.minions[i].entered_turn = Unhashed(self.turn);
            }
        }
    }

    /// Pool tolls per card in play to discard via a discard phase action.
    pub fn discard_tolls(&self) -> Vec<(CardId, u8)> {
        self.in_play_layers()
            .filter_map(|l| match l.modifier {
                Modifier::DiscardActionCostsPool(n) if n > 0 => Some((l.source, n)),
                _ => None,
            })
            .collect()
    }

    /// True if `s` is barred from replacing cards during minion phases.
    pub fn meddled(&self, s: SeatId) -> bool {
        self.in_play_layers().any(|l| {
            l.modifier == Modifier::NoReplaceInMinionPhaseForChosen
                && self.cards[l.source.index()].against.contains(s)
        })
    }

    pub fn bleed_burn_cap(&self, s: SeatId) -> Option<u8> {
        // Action-scoped cap applies regardless of bleed target.
        let action = self.layers.iter().filter(|l| l.scope == Scope::Action);
        self.controlled_layers(s)
            .chain(action)
            .filter_map(|l| match l.modifier {
                Modifier::BleedBurnCap(n) => Some(n),
                _ => None,
            })
            .min()
    }

    /// Spends an MPA of `s`: ordinary MPAs first, live printed bonus last.
    pub fn spend_mpa(&mut self, s: SeatId) {
        let seat = &mut self.seats[s.index()];
        if seat.mpa > 0 {
            seat.mpa -= 1;
        } else {
            seat.second_mpa_spent = true;
        }
    }

    /// Bonus discard actions from vampires and cards, read at phase start.
    pub fn printed_discard_actions(&self, s: SeatId) -> i32 {
        let cards: i32 = self
            .in_play_layers()
            .filter_map(|l| match l.modifier {
                Modifier::ControllerDiscardPhaseActions(n)
                    if self.card_controller(l.source) == s =>
                {
                    Some(n as i32)
                }
                _ => None,
            })
            .sum();
        self.minions_of(s)
            .map(|m| self.printed_mod(m, Stat::DiscardPhaseActions, PrintedCtx::default()))
            .sum::<i32>()
            + cards
    }

    /// Card of `s` receiving pool paid for infernal unlocks.
    pub fn collects_infernal_unlock_pool(&self, s: SeatId) -> Option<CardId> {
        self.in_play_layers()
            .find(|l| {
                l.modifier == Modifier::CollectsInfernalUnlockPool
                    && self.card_controller(l.source) == s
                    && self.cards[l.source.index()].present()
            })
            .map(|l| l.source)
    }

    pub fn ready_of_clan(
        &self,
        s: SeatId,
        clan: Option<&'static str>,
    ) -> impl Iterator<Item = &Minion> {
        self.minions
            .iter()
            .filter(move |v| v.owner == s && v.ready() && v.is_vampire() && v.clan() == clan)
    }

    /// Votes `m` cast in latest referendum if since active seat's last
    /// turn (LSJ 20020429).
    pub fn cast_votes_lately(&self, m: MinionId) -> u8 {
        let live = self.seats.iter().filter(|s| !s.ousted).count() as u32;
        let (turn, votes) = &self.cast_votes;
        if self.turn.saturating_sub(*turn) >= live {
            return 0;
        }
        votes.iter().find(|v| v.0 == m).map_or(0, |v| v.1)
    }

    /// Blood cost to attempt an action (base, directed, or bleed tolls).
    pub fn card_action_toll(&self, m: MinionId, directed: bool, bleed: bool) -> u8 {
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::HostActionToll(n) => n,
                Modifier::HostDirectedToll(n) if directed => n,
                Modifier::HostBleedToll(n) | Modifier::HostBleedTollBloodOnly(n) if bleed => n,
                _ => 0,
            })
            .sum()
    }

    /// Uncontrolled slot `i` bars blood transfers (including on banished
    /// vampires, LSJ 20010211).
    pub fn slot_transfers_barred(&self, seat: SeatId, i: usize) -> bool {
        let banished = self.seats[seat.index()].uncontrolled[i]
            .banished
            .as_ref()
            .map_or(&[][..], |b| &b.cards[..]);
        self.layers.iter().any(|l| {
            l.modifier == Modifier::NoTransfersOnSlot && {
                let c = &self.cards[l.source.index()];
                c.in_play && c.on_slot == Some((seat, i as u8)) || banished.contains(&l.source)
            }
        })
    }

    pub fn slot_gives_blood(&self, seat: SeatId, i: usize, transfers: bool) -> bool {
        self.seats[seat.index()].uncontrolled[i].counters > 0
            && !(transfers && self.slot_transfers_barred(seat, i))
    }

    /// Removes uncontrolled slot `i`, unhosting its cards; later slots shift
    /// down so attachments must go through this.
    pub fn take_slot(&mut self, seat: SeatId, i: usize) -> (UncontrolledSlot, Vec<CardId>) {
        let slot = self.seats[seat.index()].uncontrolled.remove(i);
        let mut on = Vec::new();
        for (k, c) in self.cards.iter_mut().enumerate() {
            match c.on_slot {
                Some((r, j)) if c.in_play && r == seat && j as usize == i => {
                    c.on_slot = None;
                    on.push(CardId(k as u32));
                }
                Some((r, j)) if c.in_play && r == seat && j as usize > i => {
                    c.on_slot = Some((r, j - 1));
                }
                _ => {}
            }
        }
        (slot, on)
    }

    pub fn has_unlocked_holder(&self, s: SeatId) -> bool {
        self.minions.iter().enumerate().any(|(i, v)| {
            v.owner == s
                && v.present()
                && !v.locked
                && self.printed_mod(
                    MinionId(i as u32),
                    Stat::HoldsReplacementsWhileUnlocked,
                    PrintedCtx::default(),
                ) > 0
        })
    }

    /// Hand size (rulebook "Drawing Cards"; spec §1.13.3: contested locations
    /// give none): base 7 + timed, printed, and in-play layers.
    pub fn hand_size(&self, s: SeatId) -> usize {
        // Single pass for `PrintedTo::Itself` (hot path read on every request).
        let printed: i32 = self
            .minions
            .iter()
            .enumerate()
            .filter(|(_, v)| v.owner == s && v.present())
            .filter_map(|(i, v)| cards::vampire_of(v).map(|d| (MinionId(i as u32), d)))
            .flat_map(|(m, d)| {
                d.printed
                    .iter()
                    .filter(|p| p.stat == Stat::HandSize)
                    .map(move |p| (m, p))
            })
            .filter(|(m, p)| {
                p.requires
                    .iter()
                    .all(|&r| self.printed_holds(r, *m, *m, PrintedCtx::default()))
            })
            .map(|(m, p)| p.n as i32 * self.printed_count(p.per, m, PrintedCtx::default()))
            .sum();
        // Predator's vampires checking prey as target.
        let prey_ctx = PrintedCtx {
            target: Some(s),
            ..PrintedCtx::default()
        };
        let as_prey: i32 = (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &self.minions[m.index()];
                v.owner != s
                    && v.present()
                    && cards::vampire_of(v)
                        .is_some_and(|d| d.printed.iter().any(|p| p.stat == Stat::PreyHandSize))
                    && self.prey(v.owner) == s
            })
            .map(|m| self.printed_mod(m, Stat::PreyHandSize, prey_ctx))
            .sum();
        // Printed modifier checking each Methuselah as target.
        let each: i32 = self
            .printers(Stat::EachMethuselahHandSize)
            .map(|(m, _, _)| self.printed_mod(m, Stat::EachMethuselahHandSize, prey_ctx))
            .sum();
        let seat = &self.seats[s.index()];
        let mut size =
            HAND_SIZE as i32 + seat.timed.total(TimedStat::HandSize) + printed + as_prey + each;
        if let Some(pair) = self.combatants {
            for (i, &m) in pair.iter().enumerate() {
                if self.minions[pair[1 - i].index()].owner == s {
                    size -= self.combat_hand_penalty(m) as i32;
                }
                if self.minions[m.index()].owner == s {
                    let n: u8 = sum_n!(self.hosted(m), Modifier::HandSizeInCombat);
                    size += n as i32;
                }
            }
        }
        for l in self.in_play_layers() {
            if let Modifier::HandSizeForChosen(n) = l.modifier {
                if self.cards[l.source.index()].against.contains(s) {
                    size += n as i32;
                }
            }
        }
        for l in self.controlled_layers(s) {
            match l.modifier {
                Modifier::HandSize(n) => size += n as i32,
                Modifier::HandSizeWhileBearer { n, who } => {
                    let ready = self.cards[l.source.index()]
                        .bearer()
                        .is_some_and(|m| self.minions[m.index()].ready() && who.is(self, m));
                    if ready {
                        size += n as i32;
                    }
                }
                Modifier::HandSizePerCounter => {
                    size += self.cards[l.source.index()].counters as i32
                }
                Modifier::HandSizePerCounterWhileBearerReady => {
                    let c = &self.cards[l.source.index()];
                    if c.bearer().is_some_and(|m| self.minions[m.index()].ready()) {
                        size += c.counters as i32
                    }
                }
                _ => {}
            }
        }
        // Per whole VP for every Methuselah.
        let vps = (seat.half_vps / 2) as i32;
        for l in self.in_play_layers() {
            if let Modifier::HandSizePerVp(n) = l.modifier {
                size += n as i32 * vps;
            }
        }
        size.max(0) as usize
    }

    pub fn transfer_bonus(&self, s: SeatId) -> u8 {
        let printed: i32 = self
            .minions_of(s)
            .map(|m| self.printed_mod(m, Stat::Transfers, PrintedCtx::default()))
            .sum();
        let layers: u8 = sum_n!(self.controlled_layers(s), Modifier::Transfers);
        layers + printed.max(0) as u8
    }

    /// Total hunt blood from `base` plus modifiers, clamped at 0.
    pub fn hunt_amount(&self, m: MinionId, base: u8) -> u8 {
        (base as i16 + self.hunt_bonus(m) as i16).clamp(0, u8::MAX as i16) as u8
    }

    pub fn hunt_bonus(&self, m: MinionId) -> i8 {
        let owner = self.minions[m.index()].owner;
        let action: i8 = self
            .layers
            .iter()
            .filter(|l| l.scope == Scope::Action)
            .map(|l| match l.modifier {
                Modifier::ActionHunt(n) => n,
                _ => 0,
            })
            .sum();
        action
            + (self
                .in_play_layers()
                .map(|l| match l.modifier {
                    Modifier::OwnSectHunt(sect, n)
                        if self.card_controller(l.source) == owner
                            && self.sect_of(m) == Some(sect) =>
                    {
                        n
                    }
                    Modifier::SectHuntPerHeld { sect, held } if self.sect_of(m) == Some(sect) => {
                        self.holds_count(m, held) + 1
                    }
                    Modifier::BearerHunt(n) if self.cards[l.source.index()].bearer() == Some(m) => {
                        n
                    }
                    // Trait read live on current bearer (ANK 20180719-3).
                    Modifier::Bearer {
                        stat: Stat::Hunt,
                        n,
                        who,
                        ..
                    } if self.cards[l.source.index()].bearer() == Some(m) && who.is(self, m) => {
                        n.max(0) as u8
                    }
                    Modifier::BearerHuntOncePerTurn(n)
                        if self.cards[l.source.index()].bearer() == Some(m)
                            && self.cards[l.source.index()].spent_turn != self.turn =>
                    {
                        n
                    }
                    _ => 0,
                })
                .sum::<u8>()
                + self
                    .printed_mod(m, Stat::Hunt, PrintedCtx::default())
                    .max(0) as u8) as i8
    }

    /// Cards above hand size, discarded down at once
    /// (rulebook "Drawing Cards"; spec §6.8.1).
    pub fn hand_excess(&self, s: SeatId) -> usize {
        self.hand_load(s).saturating_sub(self.hand_size(s))
    }

    /// Cards counted against hand size: hand plus unreplaced held
    /// and still-resolving cards (spec §6.8.1).
    pub fn hand_load(&self, s: SeatId) -> usize {
        let seat = &self.seats[s.index()];
        seat.hand.len() + seat.held.total() + seat.held_in_play.len() + seat.resolving.0 as usize
    }

    /// Rider's card and host predicates hold (hostless cards pass host checks).
    pub fn rider_holds(&self, r: &cards::Rider, id: CardId) -> bool {
        let c = &self.cards[id.index()];
        !self.text_suppressed(id)
            && r.requires.iter().all(|&req| {
                self.rider_card_holds(req, id).unwrap_or_else(|| {
                    c.bearer()
                        .is_none_or(|h| cards::holds_for_host(req, self, h))
                })
            })
    }

    pub fn rider_card_holds(&self, req: Requirement, id: CardId) -> Option<bool> {
        let c = &self.cards[id.index()];
        Some(match req {
            Requirement::CountersAtLeast(n) => c.counters >= n,
            Requirement::CountersAtLeastHostBlood => c
                .host
                .is_some_and(|h| c.counters >= self.minions[h.index()].blood),
            Requirement::CopiesInPlayAtLeast(n) => self.copies_in_play(c.card).len() >= n as usize,
            Requirement::CountersAtMost(n) => c.counters <= n,
            Requirement::SuperiorVersion => c.mode > 0,
            Requirement::BasicVersion => c.mode == 0,
            Requirement::CardMode(n) => c.mode == n,
            Requirement::OneCopyPerTurn => true,
            // Excludes the action that brought the card into play.
            Requirement::EnteredBeforeThisAction => c.entered_action != self.action_serial,
            Requirement::ActiveIsAgainst => c.against.contains(self.active),
            Requirement::OwnCopiesOutnumberOwnBlackHand => {
                let s = self.card_controller(id);
                let copies = self
                    .minions_of(s)
                    .filter(|&m| self.minions[m.index()].kind.ally_card() == Some(c.card))
                    .count();
                let black_hand = self
                    .minions_of(s)
                    .filter(|&m| self.minions[m.index()].is_vampire() && self.is_black_hand(m))
                    .count();
                copies > black_hand
            }
            Requirement::CardUnlockedAtTurnStart => self.unlocked_at_turn_start.0.contains(&id),
            Requirement::HasEdge => self.seats[self.card_controller(id).index()].has_edge,
            Requirement::EnteredBeforeThisTurn => c.entered < self.turn,
            // X read as the block is made.
            Requirement::ActingCapacityBelowCounters => self
                .acting
                .and_then(|m| self.capacity_by(m, self.card_controller(id)))
                .is_some_and(|cap| cap < c.counters),
            Requirement::NoMasterCardPlayed => {
                !self.seats[self.card_controller(id).index()].master_played
            }
            Requirement::ActiveControlsNonSect(sect) => self
                .minions_of(self.active)
                .any(|m| self.minions[m.index()].is_vampire() && self.sect_of(m) != Some(sect)),
            _ => return None,
        })
    }

    /// Riders on `hook` across all cards in the arena; caller
    /// checks play state.
    pub fn card_riders(&self, hook: cards::Hook) -> Vec<(CardId, &'static cards::Rider)> {
        self.cards
            .iter()
            .enumerate()
            .filter_map(|(i, c)| Some((CardId(i as u32), cards::lookup(c.card)?)))
            .flat_map(|(id, d)| {
                d.riders
                    .iter()
                    .filter(move |r| r.hook == hook)
                    .map(move |r| (id, r))
            })
            .collect()
    }

    pub fn holds_a(&self, m: MinionId, h: Holding) -> bool {
        // Turned-down weapons are out of play.
        self.cards
            .iter()
            .any(|c| c.in_play && !c.out_of_play && c.host == Some(m) && holding_matches(c.card, h))
    }

    pub fn holds_unlocked(&self, m: MinionId, h: Holding) -> u8 {
        self.cards
            .iter()
            .filter(|c| {
                c.in_play
                    && !c.out_of_play
                    && c.host == Some(m)
                    && !c.locked
                    && holding_matches(c.card, h)
            })
            .count() as u8
    }

    pub fn holds_count(&self, m: MinionId, h: Holding) -> u8 {
        self.cards
            .iter()
            .filter(|c| {
                c.in_play && !c.out_of_play && c.host == Some(m) && holding_matches(c.card, h)
            })
            .count() as u8
    }

    /// Contract `card` (in play or not) targets `m`, evaluated live.
    pub fn chosen_for_contract(&self, card: CardId, m: MinionId) -> bool {
        let c = &self.cards[card.index()];
        let v = &self.minions[m.index()];
        c.chosen.contains(&m)
            || cards::lookup(c.card).is_some_and(|d| {
                d.modes.iter().flat_map(|md| md.effects).any(|e| match *e {
                    cards::Effect::BlackHandChosenForContract => self.is_black_hand(m),
                    cards::Effect::ClanSectChosenForContract { clan, sects } => {
                        v.is_vampire()
                            && v.clan() == Some(clan)
                            && self.sect_of(m).is_some_and(|s| sects.contains(&s))
                    }
                    _ => false,
                })
            })
    }

    /// Disciplines/Flight a card must require for `m` to use its
    /// maneuver/press while hobbled.
    pub fn hobbled(&self, m: MinionId) -> Option<&'static [&'static str]> {
        self.minions[m.index()]
            .timed
            .iter()
            .find_map(|&(l, ..)| match l {
                cards::Lasting::Hobbled(tags) => Some(tags),
                _ => None,
            })
    }

    /// True if `m` already has a copy of `card` ("only one" per vampire limit).
    pub fn holds_its_name(&self, m: MinionId, card: u16) -> bool {
        self.holds_a(
            m,
            Holding::Named(crate::library::LIBRARY[card as usize].name),
        )
    }

    /// True if `m` can take `card` (per-vampire limits, `with`, barred
    /// superior); locquipments stay locations (LSJ 20050315; rules-qa 81.1).
    pub fn can_hold(&self, m: MinionId, card: u16, with: &[u16]) -> bool {
        if (self.no_equipment(m) && cards::is_equipment_in_play(card))
            || (self.no_retainers(m) && LIBRARY[card as usize].types.contains(&CardType::Retainer))
            || self.ranged_barred(m, card)
        {
            return false;
        }
        let Some(def) = cards::lookup(card) else {
            return true;
        };
        // Superior-Discipline bar applies on moves too (rules-qa 81.1).
        let superior_barred = def
            .modes
            .iter()
            .filter_map(|mode| mode.target)
            .flat_map(|t| t.filter.iter())
            .any(|r| matches!(*r, Requirement::TargetNotSuperior(d) if self.discipline_level(m, d) >= 2));
        let retainer = LIBRARY[card as usize].types.contains(&CardType::Retainer);
        let without = |h| !self.holds_a(m, h) && !with.iter().any(|&w| holding_matches(w, h));
        !superior_barred
            && def
                .modes
                .iter()
                .flat_map(|mode| mode.requires.iter())
                .all(|r| match *r {
                    Requirement::ActorWithout(h) => without(h),
                    _ => true,
                })
            && (!retainer
                || def
                    .modes
                    .iter()
                    .filter_map(|mode| mode.target)
                    .flat_map(|t| t.filter.iter())
                    .all(|r| match *r {
                        Requirement::TargetWithout(h) => without(h),
                        _ => true,
                    }))
    }

    pub fn equipped_off_action_with(&self, m: MinionId, l: crate::library::Label) -> bool {
        self.equipped_off_action
            .0
            .iter()
            .any(|&(x, c)| x == m && LIBRARY[c as usize].labels.contains(&l))
    }

    /// Unique card `id` entering `to`'s control while `to` controls a copy
    /// burns instead (rulebook "Contested Cards").
    pub fn contests_itself(&self, id: CardId, to: SeatId) -> bool {
        let card = self.cards[id.index()].card;
        LIBRARY[card as usize]
            .labels
            .contains(&crate::library::Label::Unique)
            && self.cards.iter().enumerate().any(|(j, o)| {
                j != id.index()
                    && o.present()
                    && LIBRARY[o.card as usize].name == LIBRARY[card as usize].name
                    && self.card_controller(CardId(j as u32)) == to
            })
    }

    /// Uncontested equipment on `m` (locquipments in play are locations
    /// only, spec §1.3.1).
    pub fn equipment_on(&self, m: MinionId) -> Vec<CardId> {
        self.cards
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c.present()
                    && c.host == Some(m)
                    && !cards::became(c.card, c.mode)
                    && (cards::CardFilter::EquipmentWithout(&[]).matches(c.card)
                        || cards::becomes_weapon(c.card))
            })
            .map(|(i, _)| CardId(i as u32))
            .collect()
    }

    pub fn cost_source_of(&self, c: CardId) -> Option<cards::CostSource> {
        self.in_play_layers()
            .filter(|l| l.source == c)
            .find_map(|l| match l.modifier {
                Modifier::CostSource(k) => Some(k),
                _ => None,
            })
            .or_else(|| {
                (cards::is_investment(self.cards[c.index()].card)
                    && self.seat_printed(self.card_controller(c), Stat::InvestmentsPayEquip) > 0)
                    .then_some(cards::CostSource::Investment)
            })
    }

    /// Extra cost for master cards targeting `m`: Havens for anyone
    /// (TOM 19951208-1) and controller-only surcharges (LSJ 20081124-1).
    pub fn master_surcharge_on(&self, m: MinionId, payer: SeatId) -> i32 {
        let own = if self.minions[m.index()].owner == payer {
            self.printed_mod(m, Stat::MasterTargetingCostsYou, PrintedCtx::default())
        } else {
            0
        };
        self.havens_on(m) as i32 + own.max(0)
    }

    /// Cumulative pool toll to unlock `m` (or block as unlocked) outside
    /// controller's turn.
    pub fn unlock_toll_on(&self, m: MinionId) -> i32 {
        if self.active == self.minions[m.index()].owner {
            return 0;
        }
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::HostUnlockToll(n) => i32::from(n),
                _ => 0,
            })
            .sum()
    }

    pub fn havens_on(&self, m: MinionId) -> u8 {
        self.borne(m)
            .filter(|l| l.modifier == Modifier::Haven)
            .count() as u8
    }

    pub fn equip_discount(&self, m: MinionId, card: u16) -> u8 {
        self.seat_equip_discount(self.minions[m.index()].owner, card)
    }

    pub fn seat_equip_discount(&self, owner: SeatId, card: u16) -> u8 {
        // Equipment that is also a location counts (LSJ 20080107).
        let location = if LIBRARY[card as usize].labels.contains(&Label::Location) {
            self.location_discount(owner)
        } else {
            0
        };
        if !cards::plain_equipment(card) {
            return location;
        }
        let plain: u8 = sum_n!(self.controlled_layers(owner), Modifier::PlainEquipDiscount);
        location + plain
    }

    pub fn location_discount(&self, s: SeatId) -> u8 {
        sum_n!(self.controlled_layers(s), Modifier::LocationDiscount)
    }

    /// Cost of `c` less controller's standing location discount (LSJ 20091124);
    /// 0 if no fixed cost (LSJ 2009-11-24).
    pub fn location_cost(&self, c: CardId) -> u8 {
        let (pool, blood) = self.effective_card_cost_in_play(c);
        (pool + blood as i32) as u8
    }

    pub fn mithraic_member(&self, m: MinionId) -> bool {
        self.bears(m, Modifier::MithraicMember)
    }

    pub fn is_mithraic(&self, m: MinionId) -> bool {
        self.minions[m.index()].name() == "Mithras" || self.mithraic_member(m)
    }

    pub fn host_votes(&self, m: MinionId) -> i32 {
        let owner = self.minions[m.index()].owner;
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::HostVotesWhileControlling { name, n }
                    if self
                        .minions_of(owner)
                        .any(|o| self.minions[o.index()].name() == name) =>
                {
                    n as i32
                }
                Modifier::HostVotesPerOwnBlackHand => self
                    .minions_of(owner)
                    .filter(|&o| self.minions[o.index()].ready() && self.is_black_hand(o))
                    .count() as i32,
                // Trait/title checks on bearer read live (LSJ 19970224).
                Modifier::Bearer {
                    stat: Stat::Votes,
                    n,
                    who,
                    ..
                } if who.is(self, m) => n as i32,
                _ => 0,
            })
            .sum::<i32>()
            + self
                .borne(m)
                .filter(|l| {
                    matches!(l.modifier, Modifier::HostVotePerThree(s) if self.sect_of(m) == Some(s))
                })
                .count() as i32
                / 3
    }

    pub fn recruit_discount(&self, m: MinionId, card: u16, mode: u8) -> u8 {
        let ctx = PrintedCtx {
            card: Some((card, mode)),
            ..PrintedCtx::default()
        };
        let printed = self.printed_mod(m, Stat::ActionRecruitCostOff, ctx).max(0) as u8;
        let charisma: u8 = sum_n!(self.borne(m), Modifier::HostRecruitDiscount);
        charisma + printed
    }

    pub fn clan_combat_maneuvers(&self, m: MinionId) -> u8 {
        let clan = self.minions[m.index()].clan();
        self.in_play_layers()
            .filter(|l| matches!(l.modifier, Modifier::ClanCombatManeuver(c) if clan == Some(c)))
            .count() as u8
    }

    /// Recomputes `m`'s clan/sect override after `gone` leaves (falls back to
    /// latest remaining Feral override, not play-time ones).
    pub(crate) fn override_without(
        &self,
        m: MinionId,
        gone: CardId,
    ) -> Option<(&'static str, Sect, CardId)> {
        (0..self.cards.len()).rev().find_map(|o| {
            let x = &self.cards[o];
            if o == gone.index() || !x.in_play || x.host != Some(m) {
                return None;
            }
            let mode = cards::lookup(x.card)?.modes.get(x.mode as usize)?;
            mode.effects.iter().find_map(|e| match *e {
                cards::Effect::TargetClanAndSect { clan, sect } => {
                    Some((clan, sect, CardId(o as u32)))
                }
                _ => None,
            })
        })
    }

    /// Normal damage healed per blood (1 or best rate from cards on `m`).
    pub fn heal_per_blood(&self, m: MinionId) -> u8 {
        self.borne(m)
            .filter_map(|l| match l.modifier {
                Modifier::HostHealsPerBlood { n, who } if who.is(self, m) => Some(n),
                _ => None,
            })
            .fold(1, u8::max)
    }

    /// Bonus votes on referendums `m` calls while its traits
    /// match (ANK 20180719-3).
    pub fn calling_votes(&self, m: MinionId) -> i32 {
        self.borne(m)
            .filter(|l| {
                matches!(l.modifier, Modifier::HostVoteWhenCalling(bs)
                    if bs.iter().any(|b| b.is(self, m)))
            })
            .count() as i32
    }

    /// Bonus votes in referendums called by a same-clan vampire
    /// while `m` is untitled.
    pub fn caller_clan_votes(&self, m: MinionId, caller: Option<MinionId>) -> i32 {
        let clan = self.minions[m.index()].clan();
        let caller_clan = caller.and_then(|c| self.minions[c.index()].clan());
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::HostVotesWhenCallerOfClan { clan: c, n }
                    if clan == Some(c)
                        && caller_clan == Some(c)
                        && self.title_of(m) == crate::crypt::Title::None =>
                {
                    i32::from(n)
                }
                Modifier::HostVotesPerGehennaInPolitics if caller.is_some() => {
                    self.gehenna_in_play() as i32
                }
                Modifier::HostVotesPerCounterWhenCalling if caller == Some(m) => {
                    i32::from(self.cards[l.source.index()].counters)
                }
                Modifier::HostVotesWhenCallerYounger(n)
                    if caller.is_some_and(|c| {
                        self.minions[c.index()].is_vampire() && self.younger_than(c, m)
                    }) =>
                {
                    i32::from(n)
                }
                _ => 0,
            })
            .sum()
    }

    /// Bleed modifiers and link counters for `m` bleeding `target`.
    pub fn bleed_against_mod(&self, m: MinionId, target: SeatId) -> i32 {
        self.in_play_layers()
            .map(|l| {
                let c = &self.cards[l.source.index()];
                let controller = self.card_controller(l.source);
                match l.modifier {
                    Modifier::HostBleedAgainstPrey(n)
                        if c.bearer() == Some(m) && target == self.prey(controller) =>
                    {
                        n as i32
                    }
                    Modifier::HostBleedAgainstRemembered(n)
                        if c.bearer() == Some(m) && c.against.contains(target) =>
                    {
                        n as i32
                    }
                    Modifier::HostBleedAgainstController(n)
                        if c.bearer() == Some(m) && target == controller =>
                    {
                        n as i32
                    }
                    Modifier::VampiresBleedAgainstHostController { n, who }
                        if self.minions[m.index()].is_vampire()
                            && who.is(self, m)
                            && c.host
                                .is_some_and(|h| self.minions[h.index()].owner == target) =>
                    {
                        n as i32
                    }
                    Modifier::HostBleedAgainstSeatWithReadySect { sect, n, who }
                        if c.bearer() == Some(m)
                            && who.is(self, m)
                            && self.minions_of(target).any(|t| {
                                let v = &self.minions[t.index()];
                                v.ready() && v.is_vampire() && self.sect_of(t) == Some(sect)
                            }) =>
                    {
                        n as i32
                    }
                    Modifier::BearerBleedAgainstByController(n)
                        if c.bearer() == Some(m)
                            && c.by.is_some_and(|b| {
                                let v = &self.minions[b.index()];
                                v.in_play && v.owner == target
                            }) =>
                    {
                        n as i32
                    }
                    Modifier::OwnBleedWhilePreyTorpor(n)
                        if self.minions[m.index()].owner == controller
                            && self.minions[m.index()].is_vampire()
                            && self.minions_of(self.prey(controller)).any(|t| {
                                self.minions[t.index()].is_vampire()
                                    && self.minions[t.index()].in_torpor
                            }) =>
                    {
                        n as i32
                    }
                    Modifier::CircleBleedWhileHostTorpid
                        if c.host.is_some_and(|h| {
                            self.minions[h.index()].in_torpor
                                && self.minions[h.index()].owner == target
                        }) && c.chosen_circle.is_some()
                            && self.minions[m.index()].clan() == Some("Blood Brother")
                            && self.minions[m.index()].circle() == c.chosen_circle =>
                    {
                        1
                    }
                    Modifier::ClanBleedPerPreyTorpor { clan, min }
                        if self.minions[m.index()].owner == controller
                            && target == self.prey(controller)
                            && self.minions[m.index()].clan() == Some(clan)
                            && self.capacity_of(m).is_some_and(|cap| cap >= min) =>
                    {
                        self.minions_of(target)
                            .filter(|&t| {
                                self.minions[t.index()].is_vampire()
                                    && self.minions[t.index()].in_torpor
                            })
                            .count() as i32
                    }
                    // Striking vampire's bleed bonus against attached
                    // minion's controller.
                    Modifier::ByBleedAgainstHostController(n)
                        if c.by == Some(m)
                            && self.minions[m.index()].is_vampire()
                            && c.host
                                .is_some_and(|h| self.minions[h.index()].owner == target) =>
                    {
                        n as i32
                    }
                    Modifier::YoungBleedAgainstController { max, n }
                        if !c.locked
                            && target == controller
                            && self.minions[m.index()].is_vampire()
                            // Capacity read by card's controller
                            // (LSJ 20051110).
                            && self.capacity_by(m, controller).is_some_and(|cap| cap <= max) =>
                    {
                        n as i32
                    }
                    _ => 0,
                }
            })
            .sum::<i32>()
            + self.link_bonus(m, target)
    }

    /// Link counters on `target` naming `m` (+1 bleed and +1 stealth each).
    pub fn link_bonus(&self, m: MinionId, target: SeatId) -> i32 {
        self.seats[target.index()]
            .links
            .0
            .iter()
            .filter(|&&x| x == m)
            .count() as i32
    }

    /// Live bleed stealth from cards on `m` against `target` (checked
    /// per card's player).
    pub fn bleed_stealth_against(&self, m: MinionId, target: SeatId) -> i32 {
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::BearerStealthBleedingPlayer(n)
                    if self.cards[l.source.index()].by.is_some_and(|b| {
                        let v = &self.minions[b.index()];
                        v.in_play && v.owner == target
                    }) =>
                {
                    n as i32
                }
                _ => 0,
            })
            .sum()
    }

    pub fn bearer_mod(&self, m: MinionId, stat: Stat, kind: ActionKind) -> i32 {
        self.bearer_mod_in(m, stat, kind, false)
    }

    /// Like `bearer_mod`, treating card-made hunts as hunts (LSJ 20050720-2).
    pub fn bearer_mod_in(&self, m: MinionId, stat: Stat, kind: ActionKind, card_hunt: bool) -> i32 {
        self.bearer_mods(m, stat, kind, card_hunt)
            .map(|(_, n)| n)
            .sum()
    }

    /// Extra blood other seats' actions targeting `m` cost.
    pub fn targeted_surcharge(&self, m: MinionId, seat: SeatId) -> u8 {
        let printed = if self.minions[m.index()].owner != seat {
            self.printed_mod(m, Stat::DirectedCostsBlood, PrintedCtx::default())
                .max(0) as u8
        } else {
            0
        };
        printed
            + self
                .borne(m)
                .map(|l| match l.modifier {
                    Modifier::TargetedCostsBlood(n) if self.card_controller(l.source) != seat => n,
                    _ => 0,
                })
                .sum::<u8>()
    }

    /// Extra blood/life other seats' monsters' actions targeting `m`
    /// cost, with source card.
    pub fn targeted_monster_surcharge(&self, m: MinionId, seat: SeatId) -> Option<(u8, CardId)> {
        self.borne(m).find_map(|l| match l.modifier {
            Modifier::TargetedCostsMonsters(n) if self.card_controller(l.source) != seat => {
                Some((n, l.source))
            }
            _ => None,
        })
    }

    /// Burn tolls when `m` attempts an action or block: `(amount,
    /// card, monsters_only)`.
    pub fn attempt_burn(&self, m: MinionId) -> Vec<(u8, CardId, bool)> {
        self.borne(m)
            .filter_map(|l| match l.modifier {
                Modifier::HostBurnsToAttempt(n) => Some((n, l.source, true)),
                Modifier::HostBurnsOnAttempt(n) => Some((n, l.source, false)),
                _ => None,
            })
            .collect()
    }

    pub fn may_direct_at(&self, actor: MinionId, m: MinionId) -> bool {
        // Caller only checks other Methuselahs' minions.
        if self.havens_on(m) > 0
            && self.minions[actor.index()].owner != self.minions[m.index()].owner
        {
            return false;
        }
        // Allies pay no blood, and unavailable payments are not offered
        // (D3; rules-qa 73.5).
        if self.minions[actor.index()].is_ally()
            && self.targeted_surcharge(m, self.minions[actor.index()].owner) > 0
        {
            return false;
        }
        self.borne(m).all(|l| match l.modifier {
            Modifier::NotDirectedAt => false,
            Modifier::DirectedOnlyBy(ds) => ds.iter().any(|d| self.has_discipline(actor, d)),
            Modifier::UntargetableByOthersWhileReady => {
                !self.minions[m.index()].ready()
                    || self.minions[actor.index()].owner == self.minions[m.index()].owner
            }
            Modifier::NotDirectedByAllyOrCapacityAtMost(n) => {
                !self.minions[actor.index()].is_ally()
                    && self
                        .capacity_by(actor, self.card_controller(l.source))
                        .is_none_or(|c| c > n)
            }
            _ => true,
        })
    }

    pub fn counter_instead_of_unlock(&self, m: MinionId) -> Vec<CardId> {
        self.borne(m)
            .filter(|l| l.modifier == Modifier::CounterInsteadOfUnlock)
            .map(|l| l.source)
            .collect()
    }

    /// `(blood_discount, blood_gained_on_success)` for `rescuer`
    /// rescuing `target`.
    pub fn rescue_discount(&self, rescuer: MinionId, target: MinionId) -> (u8, u8) {
        let clan = self.minions[target.index()].clan();
        let printed = self
            .printed_mod(
                rescuer,
                Stat::RescueDiscount,
                PrintedCtx {
                    opponent: Some(target),
                    ..PrintedCtx::default()
                },
            )
            .max(0) as u8;
        self.borne(rescuer)
            .fold((printed, 0), |(d, g), l| match l.modifier {
                Modifier::RescueDiscount { not_clan, n, gain }
                    if not_clan.is_none() || clan != not_clan =>
                {
                    (d + n, g + gain)
                }
                _ => (d, g),
            })
    }

    /// Like `bearer_mod`, ignoring positive equipment bonuses
    /// (reductions still apply).
    pub fn bearer_mod_without_equipment_increase(
        &self,
        m: MinionId,
        stat: Stat,
        kind: ActionKind,
    ) -> i32 {
        self.bearer_mods(m, stat, kind, false)
            .map(|(card, n)| {
                let equipment = cards::is_equipment_in_play(card);
                if equipment {
                    n.min(0)
                } else {
                    n
                }
            })
            .sum()
    }

    fn clan_stat_reaches(
        &self,
        source: CardId,
        m: MinionId,
        clan: &str,
        own: bool,
        titled: crate::cards::Titled,
    ) -> bool {
        self.minions[m.index()].clan() == Some(clan)
            && (!own || self.minions[m.index()].owner == self.card_controller(source))
            && titled.reaches(self.title_of(m))
    }

    /// Clan-wide vote modifiers for `m` outside political-action referendums.
    pub fn clan_votes(&self, m: MinionId) -> i32 {
        self.clan_votes_in(m, false)
    }

    /// `clan_votes` in a referendum (`political` marks
    /// political-action referendums).
    pub fn clan_votes_in(&self, m: MinionId, political: bool) -> i32 {
        // Fixed vote sets do not stack across copies (LSJ 20010819).
        let set = self
            .in_play_layers()
            .filter_map(|l| match l.modifier {
                Modifier::ClanVotesSet { clan, n, titled }
                    if self.minions[m.index()].clan() == Some(clan)
                        && titled.reaches(self.title_of(m)) =>
                {
                    Some(n as i32)
                }
                _ => None,
            })
            .max()
            .unwrap_or(0);
        set + self
            .in_play_layers()
            .map(|l| match l.modifier {
                // Netted with other votes (LSJ 20020507); political-action
                // referendums only (LSJ 20040518).
                Modifier::TitleStat {
                    titled,
                    stat: Stat::Votes,
                    n,
                    during,
                } if (during.is_empty()
                    || political && during.contains(&crate::decision::ActionKind::Political))
                    && self.minions[m.index()].is_vampire()
                    && titled.reaches(self.title_of(m)) =>
                {
                    n as i32
                }
                // Political-action referendums only.
                Modifier::ClanStat {
                    clan,
                    stat: Stat::Votes,
                    n,
                    own,
                    titled,
                    during,
                } if (during.is_empty()
                    || political && during.contains(&crate::decision::ActionKind::Political))
                    && self.clan_stat_reaches(l.source, m, clan, own, titled) =>
                {
                    n as i32
                }
                Modifier::ClanVotesUnlockedOrActing { clan, n } => {
                    let up =
                        |x: MinionId| !self.minions[x.index()].locked || self.acting == Some(x);
                    let host = self.cards[l.source.index()].host;
                    // Host clan read live (ANK 20180719-3).
                    let on = host.is_some_and(|h| {
                        let v = &self.minions[h.index()];
                        v.present() && up(h) && v.clan() == Some(clan)
                    });
                    if on && self.minions[m.index()].clan() == Some(clan) && up(m) {
                        n as i32
                    } else {
                        0
                    }
                }
                _ => 0,
            })
            .sum::<i32>()
    }

    /// True if no effect may start a new combat with `m` (LSJ 20020509).
    pub fn barred_from_new_combat(&self, m: MinionId) -> bool {
        self.bears(m, Modifier::HostBarredFromNewCombat) || self.sidelined(m)
    }

    /// True if `m` cannot block or enter/be in combat this turn.
    pub fn sidelined(&self, m: MinionId) -> bool {
        self.minions[m.index()]
            .timed
            .iter()
            .any(|&(l, ..)| l == crate::cards::Lasting::Sidelined)
    }

    /// Blocker plays combat cards at superior in the combat its block started.
    pub fn blocker_plays_superior_combat(&self, m: MinionId) -> bool {
        self.block_combatant.0 == Some(m)
            && self.combatants.is_some()
            && self.bears(m, Modifier::BlockerPlaysSuperiorCombat)
    }

    /// Plays cards requiring `t` (either level) as superior via a
    /// naming card on `m`.
    pub fn plays_chosen_as_superior(&self, m: MinionId, t: &str) -> bool {
        self.borne(m).any(|l| {
            l.modifier == Modifier::BearerPlaysChosenAsSuperior
                && self.cards[l.source.index()]
                    .discipline
                    .is_some_and(|d| d.eq_ignore_ascii_case(t))
        })
    }

    /// Playing `via` lets `m` meet Discipline requirements on `card`'s mode
    /// `mi` using `via`'s Disciplines (LSJ 20080205-2).
    pub fn stored_name_brings(&self, m: MinionId, via: u16, card: u16, mi: usize) -> bool {
        let tags: Vec<&str> = LIBRARY[card as usize].modes[cards::library_mode(card, mi)]
            .tags
            .iter()
            .copied()
            .filter(|&t| cards::is_requirement_tag(t))
            .collect();
        self.plays_stored_name(m, via)
            && !tags.is_empty()
            && tags.iter().all(|t| {
                LIBRARY[via as usize]
                    .modes
                    .iter()
                    .any(|md| md.tags.iter().any(|v| v.eq_ignore_ascii_case(t)))
            })
    }

    /// Acting minion of `to`'s current action (a control change to `to`
    /// counts as stealing).
    pub fn stealing_action(&self, to: SeatId) -> Option<MinionId> {
        self.acting.filter(|&a| self.minions[a.index()].owner == to)
    }

    pub fn plays_stored_name(&self, m: MinionId, card: u16) -> bool {
        let name = LIBRARY[card as usize].name;
        self.borne(m).any(|l| {
            l.modifier == Modifier::BearerPlaysStoredNamesAsIf
                && self.cards[l.source.index()]
                    .stored
                    .iter()
                    .any(|&c| LIBRARY[c as usize].name == name)
        })
    }

    /// Plays cards requiring `t` as if `m` had that level (not seen
    /// by other readers).
    pub fn lasting_plays_as(&self, m: MinionId, t: &str) -> bool {
        self.minions[m.index()].timed.iter().any(|&(l, ..)| {
            matches!(l, crate::cards::Lasting::PlaysDisciplineAs { discipline, superior }
                if discipline.eq_ignore_ascii_case(t)
                    && (superior || t.chars().all(|c| c.is_ascii_lowercase())))
        })
    }

    pub fn basic_plays_superior_combat(&self, d: &str) -> bool {
        self.in_play_layers().any(|l| {
            matches!(l.modifier, Modifier::BasicPlaysSuperiorCombat(g) if g.eq_ignore_ascii_case(d))
        })
    }

    /// Action stealth from cards requiring Discipline `req`.
    pub fn discipline_action_stealth(&self, m: MinionId, req: impl Fn(&str) -> bool) -> i32 {
        self.in_play_layers()
            .map(|l| match l.modifier {
                Modifier::ClanStealthOnActionsRequiring {
                    clan,
                    discipline,
                    n,
                } if self.minions[m.index()].is_vampire()
                    && self.minions[m.index()].clan() == Some(clan)
                    && req(discipline) =>
                {
                    n as i32
                }
                Modifier::BearerStealthOnActionsRequiring {
                    disciplines,
                    n,
                    who,
                } if self.cards[l.source.index()].bearer() == Some(m)
                    && who.is(self, m)
                    && disciplines.iter().any(|d| req(d)) =>
                {
                    n as i32
                }
                _ => 0,
            })
            .sum()
    }

    /// Remaining counters `id` can hold before its printed cap
    /// (unlimited if none).
    pub fn counter_room(&self, id: CardId) -> u8 {
        let c = &self.cards[id.index()];
        cards::lookup(c.card)
            .and_then(|d| {
                d.modes
                    .iter()
                    .flat_map(|m| m.effects)
                    .find_map(|e| match e {
                        cards::Effect::CountersCap(n) => Some(n.saturating_sub(c.counters)),
                        _ => None,
                    })
            })
            .unwrap_or(u8::MAX)
    }

    pub fn black_hand_stealth(&self, m: MinionId) -> i32 {
        if !self.is_black_hand(m) {
            return 0;
        }
        self.in_play_layers()
            .map(|l| match l.modifier {
                Modifier::BlackHandStealth(n) => n as i32,
                _ => 0,
            })
            .sum()
    }

    pub fn anarch_action_stealth(&self, m: MinionId) -> i32 {
        if self.sect_of(m) != Some(crate::crypt::Sect::Anarch) {
            return 0;
        }
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::StealthOnAnarchActions(n) => n as i32,
                _ => 0,
            })
            .sum()
    }

    /// Strength bonus against `foe` from cards `foe` bears and `m`'s own
    /// against `foe`'s sect.
    pub fn strength_against(&self, m: MinionId, foe: MinionId) -> i32 {
        let v = &self.minions[m.index()];
        // Opponent sect read live.
        let vs_sect: i32 = if self.minions[foe.index()].is_vampire() {
            self.borne(m)
                .map(|l| match l.modifier {
                    Modifier::BearerStrengthVsSect { sect, n } if self.sect_in(foe, &[sect]) => {
                        n as i32
                    }
                    _ => 0,
                })
                .sum()
        } else {
            0
        };
        let vs_bearer: i32 = if v.is_vampire() {
            self.borne(foe)
                .map(|l| match l.modifier {
                    Modifier::ClanStrengthVsBearer { clan, n } if v.clan() == Some(clan) => {
                        n as i32
                    }
                    _ => 0,
                })
                .sum()
        } else {
            0
        };
        let vs_marked: i32 = self
            .borne(foe)
            .map(|l| match l.modifier {
                Modifier::BearersOpponents { strength, .. } => strength as i32,
                _ => 0,
            })
            .sum();
        let vs_sect = vs_sect + vs_bearer + vs_marked;
        if !v.is_vampire()
            || self.title_of(m) == crate::crypt::Title::None
            || self.sect_of(m) == Some(crate::crypt::Sect::Anarch)
        {
            return vs_sect;
        }
        vs_sect
            + self
                .borne(foe)
                .map(|l| match l.modifier {
                    Modifier::TitledNonAnarchStrengthVsBearer(n) => n as i32,
                    _ => 0,
                })
                .sum::<i32>()
    }

    /// Unconditional bearer modifiers for `m` (including allies'
    /// own combat traits).
    pub fn bearer_always(&self, m: MinionId, stat: Stat) -> i32 {
        self.in_play_layers()
            .filter_map(|l| match l.modifier {
                Modifier::Bearer {
                    stat: s,
                    n,
                    during: &[],
                    who,
                } if s == stat
                    && self.cards[l.source.index()].bearer() == Some(m)
                    && who.is(self, m) =>
                {
                    Some(n as i32)
                }
                _ => None,
            })
            .sum()
    }

    pub(crate) fn bearer_mods(
        &self,
        m: MinionId,
        stat: Stat,
        kind: ActionKind,
        card_hunt: bool,
    ) -> impl Iterator<Item = (u16, i32)> + '_ {
        let during_reads = move |during: &[ActionKind]| {
            during.is_empty()
                || during.contains(&kind)
                || crate::actions::is_hunt(kind, card_hunt) && during.contains(&ActionKind::Hunt)
        };
        self.in_play_layers().filter_map(move |l| match l.modifier {
            Modifier::Bearer {
                stat: s,
                n,
                during,
                who,
            } if s == stat
                && self.cards[l.source.index()].bearer() == Some(m)
                && during_reads(during)
                && who.is(self, m) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::SectHuntPerHeld { sect, held }
                if stat == Stat::Stealth
                    && crate::actions::is_hunt(kind, card_hunt)
                    && self.sect_of(m) == Some(sect) =>
            {
                Some((
                    self.cards[l.source.index()].card,
                    self.holds_count(m, held) as i32,
                ))
            }
            // Card hunts count as hunts (rules-digest D17).
            Modifier::BearerOnNonHunt { stat: s, n }
                if s == stat
                    && self.cards[l.source.index()].bearer() == Some(m)
                    && !crate::actions::is_hunt(kind, card_hunt) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::ChosenStat { stat: s, n }
                if s == stat && self.cards[l.source.index()].chosen.contains(&m) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::BearerPerCounter { stat: s, who }
                if s == stat
                    && self.cards[l.source.index()].bearer() == Some(m)
                    && who.is(self, m) =>
            {
                let c = &self.cards[l.source.index()];
                Some((c.card, c.counters as i32))
            }
            Modifier::SubtypeStat { label, stat: s, n }
                if s == stat && self.has_subtype(m, label) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::OwnMinionsStat {
                stat: s,
                n,
                vampires,
                during,
            } if s == stat
                && self.minions[m.index()].owner == self.card_controller(l.source)
                && (!vampires || self.minions[m.index()].is_vampire())
                && during_reads(during) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::SectStat {
                sect,
                stat: s,
                n,
                during,
            } if s == stat
                && self.minions[m.index()].is_vampire()
                && self.sect_of(m) == Some(sect)
                && during_reads(during) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::EveryMinionStat { stat: s, n, during }
                if s == stat && during_reads(during) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::ClanStat {
                clan,
                stat: s,
                n,
                own,
                titled,
                during,
            } if s == stat
                && self.clan_stat_reaches(l.source, m, clan, own, titled)
                && during_reads(during) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            _ => None,
        })
    }

    /// Damage `m`'s retainers inflict each round during normal
    /// strike resolution.
    pub fn retainer_damage(&self, m: MinionId) -> u8 {
        self.hosted(m)
            .map(|l| match l.modifier {
                cards::Modifier::RetainerDamage(n) => n,
                cards::Modifier::RetainerDamageWhen { n, who } if who.is(self, m) => n,
                _ => 0,
            })
            .sum()
    }

    /// Bonus starting life for recruited/employed zombies from
    /// `seat`'s ready vampires.
    pub fn zombie_life_bonus(&self, seat: SeatId) -> u8 {
        self.minions_of(seat)
            .map(|m| self.printed_mod(m, Stat::ZombieStartingLife, PrintedCtx::default()))
            .sum::<i32>()
            .max(0) as u8
    }

    /// Starting-life bonus for entering allies/retainers matching `entrant`
    /// (works in torpor, LSJ 20011022).
    pub fn entrant_life_bonus(&self, entrant: &'static [Label]) -> u8 {
        let ctx = PrintedCtx {
            entrant,
            ..PrintedCtx::default()
        };
        self.printers(Stat::EntrantLife)
            .map(|(m, _, _)| self.printed_mod(m, Stat::EntrantLife, ctx))
            .sum::<i32>()
            .max(0) as u8
    }

    pub fn cannot_recruit_or_employ(&self, m: MinionId) -> bool {
        self.borne(m)
            .any(|l| matches!(l.modifier, Modifier::HostCannotRecruitOrEmploy))
    }

    /// Live conditional close-range damage of retainer layer `l`.
    pub fn retainer_damage_close(&self, l: &Layer, m: MinionId, opposing: MinionId) -> u8 {
        match l.modifier {
            Modifier::RetainerDamageClose { n, when }
                if when.who.is(self, m) && (!when.vs_acting || self.acting == Some(opposing)) =>
            {
                n
            }
            _ => 0,
        }
    }

    /// Optional non-equipment presses for `m` against `opponent` (printed,
    /// borne, and choosing); equipment presses are read live.
    pub fn combat_presses_of(&self, m: MinionId, opponent: MinionId) -> u8 {
        let ctx = PrintedCtx {
            opponent: Some(opponent),
            ..PrintedCtx::default()
        };
        let printed = self.printed_mod(m, Stat::CombatPress, ctx).max(0) as u8;
        let hosted: u8 = self
            .borne(m)
            .map(|l| match l.modifier {
                Modifier::HostCombatPress(n)
                    if !cards::is_equipment_in_play(self.cards[l.source.index()].card) =>
                {
                    n
                }
                _ => 0,
            })
            .sum();
        let chosen: u8 = self
            .in_play_layers()
            .map(|l| match l.modifier {
                Modifier::ChosenStat {
                    stat: Stat::CombatPress,
                    n,
                } if self.cards[l.source.index()].chosen.contains(&m) => n.max(0) as u8,
                _ => 0,
            })
            .sum();
        let sect = self.sect_of(opponent);
        let vs = self
            .borne(m)
            .filter(|l| matches!(l.modifier, Modifier::HostCombatPressVsSect(s) if Some(s) == sect))
            .count() as u8;
        printed + hosted + vs + chosen
    }

    /// Optional presses from borne equipment, read live so mid-combat bars
    /// suppress them immediately (LSJ 20050204).
    pub fn equipment_combat_presses_of(&self, m: MinionId) -> u8 {
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::HostCombatPress(n)
                    if cards::is_equipment_in_play(self.cards[l.source.index()].card) =>
                {
                    n
                }
                _ => 0,
            })
            .sum()
    }

    pub fn continue_presses_vs(&self, opponent: MinionId) -> u8 {
        self.borne(opponent)
            .map(|l| match l.modifier {
                Modifier::BearersOpponents {
                    continue_presses, ..
                } => continue_presses,
                _ => 0,
            })
            .sum()
    }

    /// Mandatory presses usable only to continue in round 1.
    pub fn first_round_presses_of(&self, m: MinionId) -> u8 {
        sum_n!(self.hosted(m), Modifier::HostFirstRoundMandatoryPress)
    }

    /// Optional end presses usable only in round 1.
    pub fn first_round_end_presses_of(&self, m: MinionId) -> u8 {
        self.borne(m)
            .filter(|l| l.modifier == Modifier::BearerFirstRoundEndPress)
            .count() as u8
    }

    /// Legal view for `viewer` (DESIGN §5): hides private zones with `HIDDEN`,
    /// keeping visible tops/open/face-up cards (rulebook "Setup"; adv. 1.14.2).
    pub fn legal_view(&self, viewer: SeatId) -> GameState {
        let mut v = self.clone();
        // Foreign hand copies only stay visible when face up.
        v.foreign.retain(|(c, _)| {
            v.seats[viewer.index()].hand.copies().contains(&c.0)
                || v.seats.iter().any(|s| s.face_up.0.contains(&c.0))
        });
        // Hidden cards strip CopyId so card identity cannot leak.
        let hide = |cards: &mut Pile| {
            for i in 0..cards.len() {
                cards.set_card(i, HIDDEN);
            }
            cards.set_copies(CopyId::NONE);
        };
        for (i, seat) in v.seats.iter_mut().enumerate() {
            let s = SeatId(i as u8);
            if s == viewer {
                // Keep visible crypt top with its copy.
                let top = self
                    .crypt_top_seen_by(s, viewer)
                    .then(|| seat.crypt.take_top())
                    .flatten();
                let library_top = self
                    .library_top_seen_by(s, viewer)
                    .then(|| seat.library.take_top())
                    .flatten();
                seat.library.sort_by_key(|c| c);
                seat.crypt.sort_by_key(|c| c);
                seat.library.set_copies(CopyId::NONE);
                seat.crypt.set_copies(CopyId::NONE);
                if let Some((card, copy)) = top {
                    seat.crypt.put(card, copy);
                }
                if let Some((card, copy)) = library_top {
                    seat.library.put(card, copy);
                }
            } else {
                hide(&mut seat.library);
                hide(&mut seat.crypt);
            }
            if !self.hand_visible_to(s, viewer) {
                // Keep face-up cards visible to all.
                let cards = seat.hand.take_all();
                for (card, copy) in cards {
                    if seat.face_up.0.contains(&copy) {
                        seat.hand.put(card, copy);
                    } else {
                        seat.hand.put(HIDDEN, CopyId::NONE);
                    }
                }
            }
            if s != viewer {
                hide(&mut seat.research);
            }
            if s != viewer {
                for slot in &mut seat.uncontrolled {
                    if slot.banished.is_none() {
                        slot.card = HIDDEN;
                        slot.copy = Untracked(CopyId::NONE);
                    }
                }
            }
        }
        for (i, c) in v.cards.iter_mut().enumerate() {
            if !self.stored_seen_by(CardId(i as u32), viewer) {
                hide(&mut c.stored);
            }
            if !self.chosen_seen_by(CardId(i as u32), viewer) {
                c.chosen.clear();
            }
        }
        // Stored cards on minion remain visible to controller.
        for m in &mut v.minions {
            if m.owner != viewer {
                hide(&mut m.stored.0);
            }
        }
        v
    }

    /// Public spectator view with all seats' private zones hidden.
    pub fn public_view(&self) -> GameState {
        let mut v = self.clone();
        let n_seats = self.seats.len();
        let open_hands: Vec<bool> = (0..n_seats)
            .map(|i| {
                let s = SeatId(i as u8);
                (0..n_seats).all(|other| self.hand_visible_to(s, SeatId(other as u8)))
            })
            .collect();
        v.foreign.retain(|(c, _)| {
            v.seats.iter().enumerate().any(|(i, s)| {
                s.face_up.0.contains(&c.0) || (open_hands[i] && s.hand.copies().contains(&c.0))
            })
        });
        let hide = |cards: &mut Pile| {
            for i in 0..cards.len() {
                cards.set_card(i, HIDDEN);
            }
            cards.set_copies(CopyId::NONE);
        };
        for (i, seat) in v.seats.iter_mut().enumerate() {
            hide(&mut seat.library);
            hide(&mut seat.crypt);
            hide(&mut seat.research);
            if !open_hands[i] {
                let cards = seat.hand.take_all();
                for (card, copy) in cards {
                    if seat.face_up.0.contains(&copy) {
                        seat.hand.put(card, copy);
                    } else {
                        seat.hand.put(HIDDEN, CopyId::NONE);
                    }
                }
            }
            for slot in &mut seat.uncontrolled {
                if slot.banished.is_none() {
                    slot.card = HIDDEN;
                    slot.copy = Untracked(CopyId::NONE);
                }
            }
        }
        for (i, c) in v.cards.iter_mut().enumerate() {
            let cid = CardId(i as u32);
            if !self.stored_face_up(cid) {
                hide(&mut c.stored);
            }
            if self
                .layers
                .iter()
                .any(|l| l.source == cid && l.modifier == Modifier::ChosenHidden)
            {
                c.chosen.clear();
            }
        }
        for m in &mut v.minions {
            hide(&mut m.stored.0);
        }
        v
    }

    pub fn stored_face_up(&self, c: CardId) -> bool {
        !cards::lookup(self.cards[c.index()].card).is_some_and(|d| {
            d.modes.iter().chain(d.abilities).any(|m| {
                m.effects.iter().any(|e| {
                    matches!(
                        e,
                        cards::Effect::StoreTopCards(_) | cards::Effect::StoreFromOwnHand
                    )
                })
            })
        })
    }

    /// Whether `viewer` sees `c`'s chosen minion (controller-only if hidden).
    pub fn chosen_seen_by(&self, c: CardId, viewer: SeatId) -> bool {
        self.card_controller(c) == viewer
            || !self
                .layers
                .iter()
                .any(|l| l.source == c && l.modifier == Modifier::ChosenHidden)
    }

    pub fn crypt_top_seen_by(&self, seat: SeatId, viewer: SeatId) -> bool {
        seat == viewer
            && self.printed_in_play(Stat::SeesOwnCryptTop)
            && self
                .minions_of(viewer)
                .any(|m| self.printed_mod(m, Stat::SeesOwnCryptTop, PrintedCtx::default()) > 0)
    }

    pub fn library_top_seen_by(&self, seat: SeatId, viewer: SeatId) -> bool {
        seat == viewer
            && self.printed_in_play(Stat::SeesOwnLibraryTop)
            && self
                .minions_of(viewer)
                .any(|m| self.printed_mod(m, Stat::SeesOwnLibraryTop, PrintedCtx::default()) > 0)
    }

    pub fn stored_seen_by(&self, c: CardId, viewer: SeatId) -> bool {
        self.stored_face_up(c) || self.card_controller(c) == viewer
    }

    pub fn hand_visible_to(&self, seat: SeatId, viewer: SeatId) -> bool {
        viewer == seat
            || self.peeks.contains(&(viewer, seat))
            || self.turn_peeks.0.contains(&(viewer, seat))
            || self.seats[seat.index()].combat_open_hand
            || self.in_play_layers().any(|l| {
                l.modifier == Modifier::PreyOpenHand
                    && self.prey(self.card_controller(l.source)) == seat
            })
            || self.combatants.is_some_and(|pair| {
                (0..2).any(|i| {
                    self.minions[pair[1 - i].index()].owner == seat
                        && (self.hosts(pair[i], Modifier::OpponentOpenHandInCombat)
                            || self.printed_mod(
                                pair[i],
                                Stat::OpponentOpenHandInCombat,
                                PrintedCtx::default(),
                            ) > 0)
                })
            })
    }

    /// Hand-size penalty `m`'s retainers inflict on opponent during combat.
    pub fn combat_hand_penalty(&self, m: MinionId) -> u8 {
        sum_n!(self.hosted(m), Modifier::OpponentHandSizeInCombat)
    }

    /// Combatants in resolution order (`acting` second if `acting` alone has
    /// reversed combat order, ANK 20211022).
    pub fn combat_order(&self, acting: MinionId, opposing: MinionId) -> [MinionId; 2] {
        let gives = |m: MinionId| {
            self.hosted(m)
                .any(|l| l.modifier == Modifier::OpponentActsInCombat)
        };
        if gives(acting) && !gives(opposing) {
            [opposing, acting]
        } else {
            [acting, opposing]
        }
    }

    /// `m` cannot have or use equipment or retainers by any means.
    pub fn no_equipment_or_retainers(&self, m: MinionId) -> bool {
        self.bears(m, Modifier::NoEquipmentOrRetainers)
            || self.printed_mod(m, Stat::NoEquipmentOrRetainers, PrintedCtx::default()) > 0
    }

    pub fn no_retainers(&self, m: MinionId) -> bool {
        self.no_equipment_or_retainers(m)
            || self.bears(m, Modifier::NoRetainersHeld)
            || self.printed_mod(m, Stat::NoRetainers, PrintedCtx::default()) > 0
    }

    pub fn no_equipment(&self, m: MinionId) -> bool {
        self.no_equipment_or_retainers(m)
            || self.bears(m, Modifier::NoEquipmentHeld)
            || self.printed_mod(m, Stat::NoEquipment, PrintedCtx::default()) > 0
    }

    pub fn shielded_from_master(&self, m: MinionId, seat: SeatId, card: u16) -> bool {
        crate::library::LIBRARY[card as usize]
            .types
            .contains(&crate::library::CardType::Master)
            && self.minions[m.index()].owner != seat
            && self.printed_mod(
                m,
                crate::cards::Stat::NoOthersMasterTargeting,
                PrintedCtx::default(),
            ) > 0
    }

    /// Payers for missing basic Discipline `tag` (LSJ 19980303: no Discipline
    /// granted; owner, rules-qa 122.85: player picks).
    pub fn grant_payers(&self, m: MinionId, tag: &str) -> Vec<(GrantPayer, u8)> {
        let v = &self.minions[m.index()];
        if !v.is_vampire() || self.has_discipline(m, tag) {
            return Vec::new();
        }
        let basic = tag.len() == 3 && tag.chars().all(|c| c.is_ascii_lowercase());
        let borne = self.borne(m).filter_map(|l| match l.modifier {
            Modifier::BearerPlaysMissingAsBasic if basic => Some((GrantPayer::Card(l.source), 0)),
            Modifier::BearerPaysToPlayAsBasic { discipline, blood }
                if discipline == tag && self.cards[l.source.index()].spent_turn != self.turn =>
            {
                Some((GrantPayer::Card(l.source), blood))
            }
            _ => None,
        });
        // Works in torpor too (no "while ready"); contested lenders excluded.
        let lenders = self.minions_of(v.owner).filter_map(|o| {
            let w = &self.minions[o.index()];
            cards::vampire_of(w)
                .and_then(|d| d.lends_basic)
                .filter(|l| basic && w.present() && l.discipline == tag)
                .map(|l| (GrantPayer::Printed(o), l.surcharge))
        });
        let own = (basic
            && self.printed_in_play(Stat::PlaysMissingAsBasic)
            && self.printed_mod(m, Stat::PlaysMissingAsBasic, PrintedCtx::default()) > 0)
            .then_some((GrantPayer::Printed(m), 0));
        borne.chain(lenders).chain(own).collect()
    }

    pub fn shuns_discipline(&self, m: MinionId, tags: &[&str]) -> bool {
        self.borne(m).any(|l| {
            matches!(l.modifier, Modifier::ShunsDiscipline(ds)
                if tags.iter().any(|t| ds.contains(&t.to_ascii_lowercase().as_str())))
        })
    }

    pub fn shuns_held(&self, m: MinionId, card: u16) -> bool {
        let c = &LIBRARY[card as usize];
        self.borne(m).any(|l| match l.modifier {
            Modifier::BearerShunsRequiring { disciplines, clans } => {
                c.disciplines
                    .iter()
                    .any(|t| disciplines.contains(&t.to_ascii_lowercase().as_str()))
                    || c.clans.iter().any(|k| clans.contains(k))
            }
            _ => false,
        })
    }

    /// True if `card` cannot target `m` (printed Discipline shun, `shuns_held`,
    /// or named-card shun).
    pub fn shuns_card(&self, m: MinionId, card: u16) -> bool {
        self.shuns_discipline(m, LIBRARY[card as usize].disciplines)
            || self.shuns_held(m, card)
            || self.printed_in_play(Stat::UntargetableByCard)
                && self.printed_mod(
                    m,
                    Stat::UntargetableByCard,
                    PrintedCtx {
                        card: Some((card, 0)),
                        ..PrintedCtx::default()
                    },
                ) > 0
    }

    pub(crate) fn spares(
        &self,
        copy: crate::copies::CopyId,
        target: cards::Target,
        e: cards::Effect,
    ) -> bool {
        matches!(target, cards::Target::Minion(t)
            if e.acts_on_target() && self.immune_to.0.contains(&(copy, t)))
    }

    pub fn immune_to_directed(&self, m: MinionId, tags: &[&str]) -> bool {
        self.borne(m).any(|l| {
            let ds = match l.modifier {
                Modifier::ImmuneToDirectedActions(ds) => ds,
                Modifier::AllyImmuneToDirectedActions(ds) if self.minions[m.index()].is_ally() => {
                    ds
                }
                _ => return false,
            };
            tags.iter()
                .any(|t| ds.contains(&t.to_ascii_lowercase().as_str()))
        })
    }

    /// Moves `id` onto `m`, clearing counters that reset on minion change.
    pub fn set_host(&mut self, id: CardId, m: MinionId) {
        let c = &mut self.cards[id.index()];
        let clears = cards::lookup(c.card).is_some_and(|d| {
            d.modes.get(c.mode as usize).is_some_and(|md| {
                md.effects
                    .contains(&cards::Effect::CountersClearOnNewBearer)
            })
        });
        if clears && c.host.is_some_and(|h| h != m) {
            c.counters = 0;
        }
        c.host = Some(m);
    }

    /// `to` steals `c`; master cards change controller to `to`'s controller
    /// (advanced rules §6.3.3; LSJ 19990709).
    pub fn take_card(&mut self, c: CardId, to: MinionId) {
        self.set_host(c, to);
        if LIBRARY[self.cards[c.index()].card as usize]
            .types
            .contains(&CardType::Master)
        {
            self.cards[c.index()].controller = self.minions[to.index()].owner;
        }
    }

    pub fn only_actions(&self, m: MinionId) -> Option<&'static [ActionKind]> {
        if self.printed_mod(m, cards::Stat::CannotAct, PrintedCtx::default()) > 0 {
            return Some(&[]);
        }
        self.borne(m).find_map(|l| match l.modifier {
            Modifier::OnlyActions(kinds) => Some(kinds),
            _ => None,
        })
    }

    /// "As a vampire" play grants for `m`: borne, action-scoped, lasting, and
    /// per Discipline master card.
    pub fn as_vampire_grants(&self, m: MinionId) -> impl Iterator<Item = cards::AsVampire> + '_ {
        let borne = self.borne(m).filter_map(|l| match l.modifier {
            Modifier::PlaysAsVampire(g) => Some(g),
            _ => None,
        });
        let acting = self
            .layers
            .iter()
            .filter(move |l| l.scope == cards::Scope::Action && self.acting == Some(m))
            .filter_map(|l| match l.modifier {
                Modifier::ActingPlaysAsVampire(g) => Some(g),
                _ => None,
            });
        let lasting = self.minions[m.index()]
            .timed
            .iter()
            .filter_map(|&(l, ..)| match l {
                cards::Lasting::PlaysAsVampire(g) => Some(g),
                _ => None,
            });
        let of_card = self
            .borne(m)
            .any(|l| l.modifier == Modifier::PlaysAsVampireOfCardOn)
            .then(|| {
                (0..self.cards.len()).filter_map(move |i| {
                    let id = CardId(i as u32);
                    let c = &self.cards[i];
                    if !c.present() || c.host != Some(m) {
                        return None;
                    }
                    let d = self
                        .layers
                        .iter()
                        .filter(|l| l.source == id)
                        .find_map(|l| match l.modifier {
                            Modifier::DisciplineLevel(d) if self.layer_active(l) => Some(d),
                            Modifier::ChosenDisciplineLevel if self.layer_active(l) => c.discipline,
                            _ => None,
                        })?;
                    let k = FLEDGLING_KEYS
                        .iter()
                        .position(|k| k.eq_ignore_ascii_case(d))?;
                    Some(cards::AsVampire {
                        disciplines: std::slice::from_ref(&FLEDGLING_KEYS[k]),
                        capacity: 1,
                        non_action: false,
                        non_ally: false,
                        sect: Sect::Independent,
                        strike_only: false,
                        once_per_combat: false,
                        combat_only: false,
                        once_per_turn: false,
                        one_of_combo: false,
                    })
                })
            })
            .into_iter()
            .flatten();
        borne.chain(acting).chain(lasting).chain(of_card)
    }

    pub fn plays_from_own_ash(&self, m: MinionId, card: u16) -> bool {
        self.printed_mod(
            m,
            cards::Stat::PlaysFromOwnAsh,
            PrintedCtx {
                card: Some((card, 0)),
                ..Default::default()
            },
        ) > 0
    }

    pub fn has_discipline_cards(&self, m: MinionId) -> bool {
        self.discipline_grants(m).next().is_some()
    }

    pub fn lasting_grant(&self, m: MinionId, g: &cards::AsVampire) -> bool {
        self.minions[m.index()]
            .timed
            .iter()
            .any(|&(l, ..)| l == cards::Lasting::PlaysAsVampire(*g))
    }

    /// Times `m` performed `card`'s action this turn (NRA).
    pub fn performed_this_turn(&self, m: MinionId, card: u16) -> u8 {
        self.minions[m.index()]
            .acted
            .iter()
            .filter(|a| a.same(ActionId::Card(card)))
            .count() as u8
    }

    pub fn repeats_of(&self, m: MinionId, card: u16) -> u8 {
        self.minions[m.index()]
            .repeats
            .iter()
            .filter(|&&c| ActionId::Card(c).same(ActionId::Card(card)))
            .count() as u8
    }

    pub fn has_subtype(&self, m: MinionId, label: Label) -> bool {
        if let Some(only) = self.only_subtype(m) {
            return label == only;
        }
        // Borne subtype overrides replace printed subtypes.
        for l in self.borne(m) {
            if let Modifier::BearerSubtypeInstead { is, not } = l.modifier {
                if label == is {
                    return true;
                }
                if label == not {
                    return false;
                }
            }
        }
        self.minions[m.index()]
            .kind
            .ally_card()
            .is_some_and(|card| LIBRARY[card as usize].labels.contains(&label))
    }

    pub fn only_subtype_blocks_undirected_hunts(&self, m: MinionId) -> Option<Label> {
        self.borne(m).find_map(|l| match l.modifier {
            Modifier::OnlySubtypeBlocksUndirectedHunts(label) => Some(label),
            _ => None,
        })
    }

    pub fn allies_cannot_block(&self, m: MinionId) -> bool {
        // Vampire bearers only.
        self.minions[m.index()].is_vampire() && self.hosts(m, Modifier::AlliesCannotBlockBearer)
            || self.printed_mod(m, Stat::AlliesCannotBlock, PrintedCtx::default()) > 0
    }

    /// Card text lost: silenced retainers (spec §5.6: still retainers
    /// taking damage) or Discipline cards serving as created bodies.
    pub fn text_suppressed(&self, id: CardId) -> bool {
        let c = &self.cards[id.index()];
        // Discipline card standing for a created vampire: text
        // inert (LSJ 20071001-1).
        if c.body
            .is_some_and(|m| matches!(self.minions[m.index()].kind, MinionKind::Created { .. }))
            && LIBRARY[c.card as usize].labels.contains(&Label::Discipline)
        {
            return true;
        }
        // Acting or in combat suppresses animal retainers' text.
        if self.card_in_play_matches(
            id,
            cards::CardFilter::Labeled(CardType::Retainer, Label::Animal),
        ) {
            let midget = |m: MinionId| {
                self.minions[m.index()].present()
                    && self.printed_mod(m, Stat::AnimalRetainersLoseText, PrintedCtx::default()) > 0
            };
            if self.acting.is_some_and(midget)
                || self
                    .combatants
                    .is_some_and(|p| p.iter().any(|&m| midget(m)))
            {
                return true;
            }
            let busy = |m: MinionId| {
                self.acting == Some(m) || self.combatants.is_some_and(|p| p.contains(&m))
            };
            // Read layers directly because `in_play_layers` calls back here.
            if self.layers.iter().any(|l| {
                l.modifier == Modifier::OthersAnimalRetainersLoseTextAround
                    && self.cards[l.source.index()].present()
                    && self.cards[l.source.index()]
                        .host
                        .is_some_and(|b| busy(b) && c.host != Some(b))
            }) {
                return true;
            }
        }
        let Some(pair) = self.combatants else {
            return false;
        };
        let Some(host) = c.host else {
            return false;
        };
        let Some(i) = pair.iter().position(|&m| m == host) else {
            return false;
        };
        self.is_retainer(id)
            && (self.printed_mod(
                pair[1 - i],
                Stat::OpposingRetainersLoseText,
                PrintedCtx::default(),
            ) > 0
                || self.retainers_silenced.0.contains(&host))
    }

    pub fn undodgeable(&self, m: MinionId, source: Option<CardId>) -> bool {
        self.bears(m, Modifier::UndodgeableStrikes)
            || source.is_some_and(|w| self.melee_weapon(w))
                && self.printed_mod(
                    m,
                    Stat::MeleeWeaponStrikesUndodgeable,
                    PrintedCtx::default(),
                ) > 0
    }

    /// `m` takes no out-of-combat damage from `by` (ANK 20210228).
    pub fn spared_damage_by(&self, m: MinionId, by: MinionId) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(by),
            ..Default::default()
        };
        self.printed_mod(m, Stat::NoDamageFromOpponent, ctx) > 0 || self.damage_immune(m, by)
    }

    /// True if `w` is a weapon with a melee strike (including
    /// hand-strike melee weapons).
    pub fn melee_weapon(&self, w: CardId) -> bool {
        cards::is_melee_weapon(self.cards[w.index()].card)
    }

    /// Made to hunt, `m` goes to torpor instead; `Some(true)` locks first.
    pub fn hunts_to_torpor(&self, m: MinionId) -> Option<bool> {
        self.borne(m)
            .filter_map(|l| match l.modifier {
                Modifier::HostHuntsToTorpor { lock } => Some(lock),
                _ => None,
            })
            .max()
    }

    pub fn cannot_hunt(&self, m: MinionId) -> bool {
        let clan = self.minions[m.index()].clan();
        self.hunts_to_torpor(m).is_some()
            || self.bears(m, Modifier::HostCannotHunt)
            || self.printed_mod(m, cards::Stat::CannotHunt, PrintedCtx::default()) > 0
            || self.in_play_layers().any(|l| match l.modifier {
                Modifier::ClanCannotHunt(c) => Some(c) == clan,
                Modifier::OnlyMustHunt => !self.must_hunt(m) && !self.gehenna_immune(m),
                _ => false,
            })
    }

    pub fn ready_untitled(
        &self,
        clan: &'static str,
        sect: Sect,
    ) -> impl Iterator<Item = MinionId> + '_ {
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(move |&o| {
                let v = &self.minions[o.index()];
                v.ready()
                    && v.is_vampire()
                    && v.clan() == Some(clan)
                    && self.sect_of(o) == Some(sect)
                    && self.title_of(o) == Title::None
            })
    }

    /// Ready untitled vampires older than `m` as `by` reads capacities.
    pub fn older_ready_untitled(
        &self,
        clan: &'static str,
        sect: Sect,
        m: MinionId,
        by: SeatId,
    ) -> impl Iterator<Item = MinionId> + '_ {
        self.ready_untitled(clan, sect)
            .filter(move |&o| o != m && self.younger_by(m, o, by))
    }

    pub fn burn_corruption(&mut self, m: MinionId, seat: SeatId, n: u8, by: SeatId) {
        self.minions[m.index()].burn_corruption(seat, n);
        if n > 0 && !self.corruption_burned.contains(&by) {
            self.corruption_burned.push(by);
        }
    }

    /// True if `card` is a master Discipline card made a trifle by
    /// an in-play vampire.
    pub fn master_discipline_trifle(&self, card: u16) -> bool {
        let lib = &LIBRARY[card as usize];
        lib.types.contains(&CardType::Master)
            && lib.labels.contains(&Label::Discipline)
            && (0..self.minions.len()).any(|i| {
                let m = MinionId(i as u32);
                self.minions[i].present()
                    && self.printed_mod(m, Stat::MasterDisciplineTrifles, PrintedCtx::default()) > 0
            })
    }

    /// Fast-path check for `Stat::MeetsRequirementsOncePerGame`
    /// on every play offer.
    pub fn meets_once_at_all(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.present()
            && cards::vampire_of(v).is_some_and(|d| {
                d.printed
                    .iter()
                    .any(|p| p.stat == Stat::MeetsRequirementsOncePerGame)
            })
            && self.printed_mod(m, Stat::MeetsRequirementsOncePerGame, PrintedCtx::default()) > 0
    }

    /// First unused `MetKey` in `keys` `m` can spend once per game.
    pub fn once_key(&self, m: MinionId, keys: &[cards::MetKey]) -> Option<cards::MetKey> {
        let v = &self.minions[m.index()];
        if keys.is_empty() || !self.meets_once_at_all(m) {
            return None;
        }
        keys.iter()
            .copied()
            .find(|k| !v.met_once.0.iter().any(|(s, _)| s == k))
    }

    /// Meets all sect and title requirements of cards played/used
    /// (ANK 20201028, PIB 20150306).
    pub fn meets_sect_and_title_requirements(&self, m: MinionId) -> bool {
        self.printed_mod(
            m,
            crate::cards::Stat::MeetsSectAndTitleRequirements,
            PrintedCtx::default(),
        ) > 0
    }

    pub fn immune_non_aggravated(&self, m: MinionId) -> bool {
        self.bears(m, Modifier::BearerImmuneNonAggravated)
            || self.minions[m.index()]
                .timed
                .iter()
                .any(|(l, ..)| *l == cards::Lasting::ImmuneNonAggravated)
            || self.minions[m.index()].kind.ally_card().is_some_and(|c| {
                cards::lookup(c).is_some_and(|d| {
                    d.modes
                        .iter()
                        .any(|md| md.effects.contains(&cards::Effect::ImmuneNonAggravated))
                })
            })
    }

    /// Card `id` cannot be moved or stolen while its bearer is ready.
    pub fn pinned(&self, id: CardId) -> bool {
        let c = &self.cards[id.index()];
        let has = |e| {
            cards::lookup(c.card).is_some_and(|d| d.modes.iter().any(|md| md.effects.contains(&e)))
        };
        c.host.is_some()
            && (has(cards::Effect::PinnedAlways)
                || c.host.is_some_and(|h| self.minions[h.index()].ready())
                    && has(cards::Effect::PinnedWhileBearerReady))
    }

    pub fn acts_out_of_turn(&self, m: MinionId) -> bool {
        let clan = self.minions[m.index()].clan();
        self.cards.iter().any(|c| {
            c.present()
                && cards::lookup(c.card).is_some_and(|d| {
                    d.abilities.iter().any(|ab| {
                        ab.effects.contains(&cards::Effect::ActorTakesAnyAction)
                            && ab
                                .requires
                                .iter()
                                .any(|r| matches!(r, Requirement::ActorClan(k) if Some(*k) == clan))
                    })
                })
        })
    }

    pub fn is_seraph(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        self.bears(m, Modifier::HostSeraph)
            || v.vampire().is_some_and(|c| c.seraph)
            // Merged vampires inherit base card's Seraph trait (ANK 20180524).
            || v.merged.is_some_and(|b| CRYPT[b as usize].seraph)
    }

    pub fn is_black_hand(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.gained_black_hand
            || self.bears(m, Modifier::HostBlackHand)
            || v.vampire().is_some_and(|c| c.black_hand)
            || self.sect_of(m) == Some(crate::crypt::Sect::Sabbat)
                && self.bears(m, Modifier::HostBlackHandWhileSabbat)
    }

    pub fn is_red_list(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        let by_card = |own: bool| {
            self.borne(m).any(|l| {
                l.modifier == Modifier::HostRedList
                    && (self.cards[l.source.index()].body == Some(m)) == own
            })
        };
        v.made_red_list
            || by_card(false)
            || v.red_list_lifted.0 == 0
                && (v.vampire().is_some_and(|c| c.red_list) && !merged_loses(v).red_list
                    || by_card(true))
    }

    pub fn hunt_marked(&self, by: MinionId, hunter: MinionId) -> bool {
        self.hunt_marks
            .0
            .iter()
            .any(|&(b, h, turn)| (b, h, turn) == (by, hunter, self.turn))
    }

    pub fn must_hunt(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.is_vampire()
            && (v.blood == 0
                || v.must_hunt
                // Applies until it has hunted this turn.
                || (!v.hunted && self.hosts(m, Modifier::HostMustHunt)))
    }

    /// Sums printed `stat` across `seat`'s minions, including torpor
    /// (rules-digest D25).
    pub fn seat_printed(&self, seat: SeatId, stat: Stat) -> i32 {
        self.minions_of(seat)
            .map(|m| self.printed_mod(m, stat, PrintedCtx::default()))
            .sum()
    }

    /// Block bars; `directed` is the action's own directedness across all
    /// seats (LSJ 20080809).
    pub fn cannot_block(&self, m: MinionId, acting: MinionId, directed: bool) -> bool {
        if self.blind_spots.contains(&(acting, m)) {
            return true;
        }
        // Acting vampire's clan read live.
        let actor = &self.minions[acting.index()];
        if actor.is_vampire()
            && self
                .blocker_clan_bans
                .0
                .iter()
                .any(|&(b, c)| b == m && actor.clan() == Some(c))
        {
            return true;
        }
        // Attempting vampire's clan read live.
        let v = &self.minions[m.index()];
        if v.is_vampire()
            && self
                .clan_block_bans
                .0
                .iter()
                .any(|&(a, c)| a == acting && v.clan() == Some(c))
        {
            return true;
        }
        let ctx = PrintedCtx {
            opponent: Some(acting),
            directed: Some(directed),
            ..PrintedCtx::default()
        };
        let against = PrintedCtx {
            opponent: Some(m),
            ..PrintedCtx::default()
        };
        self.hosts(m, Modifier::HostCannotBlock)
            || !directed && self.hosts(m, Modifier::HostCannotBlockUndirected)
            || self.in_play_layers().any(|l| {
                l.modifier == Modifier::ChosenCannotBlockChosen
                    && self.cards[l.source.index()].chosen[..] == [acting, m]
            })
            || self.sidelined(m)
            || self.borne(acting).any(|l| {
                l.modifier == Modifier::ChosenCannotBlockBearer
                    && self.cards[l.source.index()].chosen.first() == Some(&m)
            })
            || self.borne(acting).any(|l| {
                l.modifier == Modifier::ChosenClanCannotBlockBearer
                    && self.minions[m.index()].is_vampire()
                    && self.cards[l.source.index()].chosen_clan.0.is_some()
                    && self.minions[m.index()].clan() == self.cards[l.source.index()].chosen_clan.0
            })
            || self.borne(acting).any(|l| {
                matches!(l.modifier, Modifier::ClanCannotBlockBearer(c)
                    if self.minions[m.index()].is_vampire()
                        && self.minions[m.index()].clan() == Some(c))
            })
            || self.is_infernal(m)
                && self.bears(acting, Modifier::InfernalCannotBlockOrStrikeBearer)
            || self.minions[m.index()]
                .timed
                .iter()
                .any(|&(l, ..)| l == crate::cards::Lasting::CannotBlock)
            || self.hosted(m).any(|l| {
                l.modifier == Modifier::HostCannotBlockBy && self.cards[l.source.index()].by == Some(acting)
            })
            || self.hosted(m).any(|l| {
                l.modifier == Modifier::HostCannotBlockCardController
                    && self.card_controller(l.source) == self.minions[acting.index()].owner
            })
            // "Older" read by card's player.
            || self.hosted(m).any(|l| {
                l.modifier == Modifier::HostCannotBlockOlder
                    && self.younger_by(m, acting, self.cards[l.source.index()].owner)
            })
            || self.printed_mod(m, cards::Stat::CannotBlock, ctx) > 0
            || self.printed_mod(acting, cards::Stat::CannotBeBlockedBy, against) > 0
    }

    /// Non-bleed actions cannot be blocked (even after bleeding, LSJ 19970814).
    pub fn unblockable(&self, m: MinionId, kind: ActionKind) -> bool {
        kind != ActionKind::Bleed
            && self.in_play_layers().any(|l| {
                l.modifier == Modifier::SecondChosenUnblockable
                    && self.cards[l.source.index()].chosen.get(1) == Some(&m)
                    && self.of_card_clan(m, self.cards[l.source.index()].card)
            })
    }

    /// Slot of `id`'s chosen vampire in its controller's uncontrolled region.
    pub fn chosen_slot(&self, id: CardId) -> Option<usize> {
        let c = &self.cards[id.index()];
        let card = c.chosen_crypt?;
        self.seats[self.card_controller(id).index()]
            .uncontrolled
            .iter()
            .position(|u| u.card == card && *u.copy == *c.chosen_copy)
    }

    /// Cannot strike in combat against `opponent` (traits read live).
    pub fn cannot_strike_against(&self, m: MinionId, opponent: MinionId) -> bool {
        self.is_infernal(m) && self.bears(opponent, Modifier::InfernalCannotBlockOrStrikeBearer)
    }

    /// Damage from `from` to `to` is aggravated (printed, or borne in
    /// combat: ANK 20210620).
    pub fn inflicts_aggravated_on(&self, from: MinionId, to: MinionId, in_combat: bool) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(to),
            ..PrintedCtx::default()
        };
        self.printed_mod(from, Stat::AggravatedDamage, ctx) > 0
            || in_combat
                && self.borne(from).any(|l| match l.modifier {
                    Modifier::BearerDamageAggravatedOnInfernal => self.is_infernal(to),
                    Modifier::BearerAggravatedVsClan(c) => {
                        self.minions[to.index()].clan() == Some(c)
                    }
                    _ => false,
                })
    }

    pub fn cannot_block_vampires(&self, m: MinionId) -> bool {
        self.bears(m, Modifier::CannotBlockVampires)
    }

    /// Does not unlock as normal (printed, attached, or chosen).
    pub fn does_not_unlock(&self, m: MinionId) -> bool {
        // Read live at unlock time (LSJ 20060911).
        if self.printed_mod(m, Stat::DoesNotUnlock, PrintedCtx::default()) > 0 {
            return true;
        }
        self.in_play_layers().any(|l| {
            let c = &self.cards[l.source.index()];
            match l.modifier {
                Modifier::HostDoesNotUnlock => c.bearer() == Some(m),
                Modifier::CapacityBelowDoesNotUnlock(n) => {
                    self.minions[m.index()].is_vampire()
                        && self.capacity_of(m).is_some_and(|k| k < n)
                }
                Modifier::FirstChosenDoesNotUnlock => {
                    c.chosen.first() == Some(&m) && self.of_card_clan(m, c.card)
                }
                Modifier::ClanDoesNotUnlock(clan) => {
                    self.minions[m.index()].is_vampire()
                        && self.minions[m.index()].clan() == Some(clan)
                }
                _ => false,
            }
        })
    }

    pub fn bars_playing(&self, m: MinionId, card: u16) -> bool {
        let name = LIBRARY[card as usize].name;
        self.bears(m, Modifier::BearerCannotPlay(name))
    }

    pub fn strikes_only_dodge_or_ends(&self, striker: MinionId, m: MinionId) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(m),
            ..PrintedCtx::default()
        };
        self.printed_mod(striker, Stat::StrikesOnlyDodgeOrCombatEnds, ctx) > 0
    }

    pub fn combat_ends_barred(&self, striker: MinionId, m: MinionId) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(m),
            ..PrintedCtx::default()
        };
        self.printed_mod(striker, Stat::NoCombatEnds, ctx) > 0
            || self.hosts(m, Modifier::NoCombatEndsAgainstHost)
    }

    pub fn in_torpor(&self) -> Vec<MinionId> {
        self.minions
            .iter()
            .enumerate()
            .filter(|(_, m)| m.present() && m.in_torpor)
            .map(|(i, _)| MinionId(i as u32))
            .collect()
    }

    pub fn other_events(&self, but: CardId) -> usize {
        (0..self.cards.len())
            .filter(|&i| {
                let c = &self.cards[i];
                i != but.index()
                    && c.present()
                    && !c.effect_only
                    && LIBRARY[c.card as usize].types.contains(&CardType::Event)
            })
            .count()
    }

    pub fn same_clan_and_controller(&self, a: MinionId, b: MinionId) -> bool {
        let (x, y) = (&self.minions[a.index()], &self.minions[b.index()]);
        x.owner == y.owner && x.clan().is_some() && x.clan() == y.clan()
    }

    pub fn slave_clan(&self, m: MinionId) -> Option<&'static str> {
        let v = &self.minions[m.index()];
        if v.freed_slave {
            return None;
        }
        v.slave_of.or_else(|| v.vampire().and_then(|c| c.slave))
    }

    /// True if `m` may act, block, and play cards (untethered or
    /// tether vampire ready).
    pub fn tether_holds(&self, m: MinionId) -> bool {
        self.minions[m.index()]
            .tethered_to
            .is_none_or(|t| self.minions[t.index()].ready())
    }

    /// Uncontested locations controlled by `s` (including those on minions).
    pub fn locations_controlled(&self, s: SeatId) -> usize {
        (0..self.cards.len())
            .filter(|&i| self.controls_location(s, CardId(i as u32)))
            .count()
    }

    pub fn controls_location(&self, s: SeatId, id: CardId) -> bool {
        let c = &self.cards[id.index()];
        c.present()
            && self.card_controller(id) == s
            && LIBRARY[c.card as usize].labels.contains(&Label::Location)
    }

    /// Controlled locations not already bound to another present
    /// vampire of `m`'s name.
    pub fn bindable_locations(&self, m: MinionId) -> Vec<CardId> {
        let v = &self.minions[m.index()];
        (0..self.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&c| {
                self.controls_location(v.owner, c)
                    && !self.minions.iter().any(|o| {
                        o.present() && o.name() == v.name() && o.bound_location.0 == Some(c)
                    })
            })
            .collect()
    }

    /// Index of `card` in `seat`'s ash heap (exact copy if
    /// tracked, else any copy).
    pub fn ash_index(&self, seat: SeatId, card: u16, copy: crate::copies::CopyId) -> Option<usize> {
        let ash = &self.seats[seat.index()].ash;
        let cards: Vec<u16> = ash.iter().copied().collect();
        (0..cards.len()).rev().find(|&k| {
            cards[k] == card && (copy == crate::copies::CopyId::NONE || ash.copy(k) == copy)
        })
    }

    pub fn library_top_is(&self, seat: SeatId, t: CardType) -> bool {
        self.seats[seat.index()]
            .library
            .last()
            .is_some_and(|&c| crate::library::LIBRARY[c as usize].types.contains(&t))
    }

    pub fn gehenna_in_play(&self) -> usize {
        self.gehenna_cards().count()
    }

    /// Uncontested card named `name` in play under any seat.
    pub fn named_in_play(&self, name: &str) -> bool {
        self.cards
            .iter()
            .any(|c| c.present() && !c.effect_only && LIBRARY[c.card as usize].name == name)
    }

    pub fn gehenna_of_others(&self, s: SeatId) -> usize {
        self.gehenna_cards()
            .filter(|&id| self.card_controller(id) != s)
            .count()
    }

    fn gehenna_cards(&self) -> impl Iterator<Item = CardId> + '_ {
        (0..self.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&id| {
                let c = &self.cards[id.index()];
                c.present()
                    && !c.effect_only
                    && LIBRARY[c.card as usize].labels.contains(&Label::Gehenna)
            })
    }

    pub fn gehenna_barred(&self) -> bool {
        self.global(Modifier::NoGehennaEvents).is_some()
    }

    /// No more boons can be put in play (boons still can be
    /// played, LSJ 20040531-2).
    pub fn boons_barred(&self) -> bool {
        self.global(Modifier::NoBoons).is_some()
    }

    pub fn shuns(&self, m: MinionId, other: MinionId) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(other),
            ..Default::default()
        };
        self.printed_mod(m, Stat::NoBlockOrRush, ctx) > 0
            || self.minions[m.index()].oaths_from(other) >= 2
    }

    /// Combat barred if either has 2 oath counters from the other
    /// (LSJ 20090210: "Combat takes two").
    pub fn sworn_apart(&self, a: MinionId, b: MinionId) -> bool {
        self.minions[a.index()].oaths_from(b) >= 2 || self.minions[b.index()].oaths_from(a) >= 2
    }

    pub fn may_rush(&self, m: MinionId, other: MinionId) -> bool {
        !self.shuns(m, other)
            && !self.sworn_apart(m, other)
            && !self.barred_from_new_combat(m)
            && !self.barred_from_new_combat(other)
    }

    /// Records blood taken from `from` by `taker` (steal or post-loss gain).
    pub fn note_taken(&mut self, taker: MinionId, from: MinionId, n: u8) {
        if n > 0 && self.minions[taker.index()].is_vampire() {
            self.taken_pending.0.push((taker, from));
        }
    }

    pub fn may_become_anarch(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.is_vampire()
            && v.ready()
            && self.title_of(m) == crate::crypt::Title::None
            && self.sect_of(m) != Some(Sect::Anarch)
    }

    /// Blood cost to become Anarch: 2, 1 with another ready Anarch, 0 if free
    /// (advanced rules "Become Anarch").
    pub fn become_anarch_cost(&self, m: MinionId) -> u8 {
        if self.printed_mod(m, Stat::BecomeAnarchFree, PrintedCtx::default()) > 0 {
            return 0;
        }
        let owner = self.minions[m.index()].owner;
        let other = self.minions_of(owner).any(|o| {
            o != m
                && self.minions[o.index()].ready()
                && self.minions[o.index()].is_vampire()
                && self.sect_of(o) == Some(Sect::Anarch)
        });
        if other {
            1
        } else {
            2
        }
    }

    /// Unaffected by Gehenna events even when chosen (LSJ 20081120-2).
    pub fn gehenna_immune(&self, m: MinionId) -> bool {
        self.minions[m.index()].is_vampire()
            && self.printed_mod(m, Stat::GehennaImmune, PrintedCtx::default()) > 0
    }

    pub fn blood_gained(&self, m: MinionId) -> u8 {
        self.blood_gains
            .iter()
            .filter(|&&(g, _, _)| g == m)
            .map(|&(_, n, _)| n)
            .sum()
    }

    pub fn dual_set(&self, root: MinionId) -> Vec<MinionId> {
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&o| {
                (o == root || self.minions[o.index()].dual_of == Some(root))
                    && self.minions[o.index()].present()
            })
            .collect()
    }

    /// True if `a` and `b` share a circle (none = circle of one, LSJ 20020609).
    pub fn same_circle(&self, a: MinionId, b: MinionId) -> bool {
        let (x, y) = (&self.minions[a.index()], &self.minions[b.index()]);
        a != b
            && x.clan() == Some("Blood Brother")
            && y.clan() == Some("Blood Brother")
            && x.circle().is_some()
            && x.circle() == y.circle()
    }

    /// Like `same_circle` for playing Discipline cards: "any circle" counts as
    /// actor's (LSJ 20101013).
    pub fn same_circle_for_play(&self, actor: MinionId, other: MinionId) -> bool {
        self.same_circle(actor, other)
            || (actor != other
                && self.minions[actor.index()].clan() == Some("Blood Brother")
                && self.minions[other.index()].clan() == Some("Blood Brother")
                && self.printed_mod(other, Stat::AnyCircleForSanguinus, PrintedCtx::default()) > 0)
    }

    /// Effective sect: own or `considered_sect`, overridden by sect-fall
    /// Gehenna events (LSJ 20080510).
    pub fn sect_of(&self, m: MinionId) -> Option<Sect> {
        self.sect_of_inner(m, false)
    }

    fn sect_of_inner(&self, m: MinionId, ignore_gehenna: bool) -> Option<Sect> {
        let s = self
            .considered_sect(m)
            .or_else(|| self.minions[m.index()].underlying_sect())?;
        // Gehenna-immune keeps its sect and title (LSJ 20100121).
        let fallen = !ignore_gehenna
            && matches!(s, Sect::Camarilla | Sect::Sabbat)
            && self.global(Modifier::SectFallen(s)).is_some()
            && !self.gehenna_immune(m);
        Some(if fallen { Sect::Independent } else { s })
    }

    /// Latest active sect override (LSJ 20100811, ANK 20190619); `None` for
    /// allies (rules-digest D16).
    pub fn considered_sect(&self, m: MinionId) -> Option<Sect> {
        let v = &self.minions[m.index()];
        if v.is_ally() {
            return None;
        }
        let listed = |id: CardId| v.considered.0.iter().any(|&(_, c)| c == id);
        self.borne(m)
            .find_map(|l| match l.modifier {
                Modifier::BearerConsideredSect(s) if self.layer_active(l) && !listed(l.source) => {
                    Some(s)
                }
                _ => None,
            })
            .or_else(|| {
                v.considered.0.iter().rev().find_map(|&(s, id)| {
                    // Allegiance counters require matching clan, read live
                    // (ANK 20180626-2: survives sect change).
                    if id == ALLEGIANCE {
                        return (v.counter(cards::MinionCounter::Allegiance) > 0
                            && v.clan() == Some("Banu Haqim"))
                        .then_some(s);
                    }
                    let c = &self.cards[id.index()];
                    (c.present()
                        && c.bearer() == Some(m)
                        && !self.text_suppressed(id)
                        && !(cards::is_equipment_in_play(c.card) && self.equipment_unusable(m)))
                    .then_some(s)
                })
            })
    }

    pub fn blockers_of_burn(&self, m: MinionId) -> u8 {
        sum_n!(self.hosted(m), Modifier::BlockersOfHostBurn)
    }

    pub fn small_blockers_of_burn(&self, m: MinionId, blocker: MinionId) -> u8 {
        self.hosted(m)
            .filter(|l| self.ally_or_younger_for(blocker, m, l.source))
            .map(|l| match l.modifier {
                Modifier::SmallBlockersOfHostBurn { n, who } if who.is(self, m) => n,
                _ => 0,
            })
            .sum()
    }

    /// Block blood toll on small-capacity vampires, capacity read by card's
    /// owner (LSJ 20090930).
    pub fn small_vampire_block_toll(&self, m: MinionId, blocker: MinionId) -> u8 {
        if !self.minions[blocker.index()].is_vampire() {
            return 0;
        }
        self.hosted(m)
            .map(|l| match l.modifier {
                Modifier::SmallVampireBlockersOfHostBurn { below, n }
                    if self
                        .capacity_by(blocker, self.cards[l.source.index()].owner)
                        .is_some_and(|c| c < below) =>
                {
                    n
                }
                Modifier::VampireBlockersOfHostToll { n, black_hand }
                    if !black_hand || self.is_black_hand(m) =>
                {
                    n
                }
                _ => 0,
            })
            .sum()
    }

    /// Ally or vampire younger than `than`, capacity read by `card`'s
    /// controller (LSJ 20051110).
    fn ally_or_younger_for(&self, m: MinionId, than: MinionId, card: CardId) -> bool {
        self.minions[m.index()].is_ally()
            || self.younger_by(m, than, self.cards[card.index()].owner)
    }

    pub fn small_targeters_cost(&self, m: MinionId, actor: MinionId) -> u8 {
        self.hosted(m)
            .filter(|l| self.ally_or_younger_for(actor, m, l.source))
            .map(|l| match l.modifier {
                Modifier::SmallTargetersCost { n, who } if who.is(self, m) => n,
                _ => 0,
            })
            .sum()
    }

    pub fn blood_hunt_barred(&self, m: MinionId) -> bool {
        self.hosts(m, Modifier::NoBloodHuntOnHost)
            || self.printed_mod(m, Stat::NoBloodHunt, PrintedCtx::default()) > 0
    }

    /// True if `s` holds no copy of `card` and has a matching card in ash heap
    /// (D14; spec §3.1.1).
    pub fn may_take_hold(&self, s: SeatId, card: u16, mode: &crate::cards::ModeDef) -> bool {
        !self.controls_card_copy(s, card)
            && crate::cards::hold_of(mode).is_none_or(|of| {
                self.seats[s.index()]
                    .ash
                    .iter()
                    .any(|&c| crate::library::LIBRARY[c as usize].types.contains(&of))
            })
    }

    pub fn directed_action_stealth(&self, m: MinionId) -> i32 {
        self.in_play_layers()
            .map(|l| match l.modifier {
                Modifier::DirectedActionStealth { n, host_only }
                    if !host_only || self.cards[l.source.index()].bearer() == Some(m) =>
                {
                    n as i32
                }
                _ => 0,
            })
            .sum()
    }

    /// Stealth for actions directed at `at` when `seat`'s prey is among them.
    pub fn prey_directed_stealth(&self, seat: SeatId, at: crate::ids::SeatSet, bleed: bool) -> i32 {
        if !at.contains(self.prey(seat)) {
            return 0;
        }
        self.in_play_layers()
            .map(|l| match l.modifier {
                Modifier::StealthDirectedAtPrey { n, bleeds }
                    if (bleeds || !bleed) && self.card_controller(l.source) == seat =>
                {
                    n as i32
                }
                _ => 0,
            })
            .sum()
    }

    pub fn may_gain_title(&self, m: MinionId, title: Title) -> bool {
        (matches!(title, Title::Baron(_)) || !self.bears(m, Modifier::HostNoNonAnarchTitle))
            && self.printed_mod(m, Stat::CannotGainTitle, PrintedCtx::default()) == 0
    }

    pub fn card_copy_in_play(&self, card: u16) -> bool {
        self.cards
            .iter()
            .any(|c| c.in_play && !c.effect_only && c.card == card)
    }

    pub fn controls_card_copy(&self, s: SeatId, card: u16) -> bool {
        (0..self.cards.len()).any(|i| {
            let c = &self.cards[i];
            c.in_play
                && !c.effect_only
                && c.card == card
                && self.card_controller(CardId(i as u32)) == s
        })
    }

    /// True if `s` already has a copy in play (rulebook: no
    /// voluntary self-contest).
    pub fn controls_copy(&self, s: SeatId, card: u16) -> bool {
        // Non-unique or never-contested vampires can enter alongside own
        // copy (RTR 20180303).
        if !CRYPT[card as usize].unique || cards::prints(card, Stat::NeverContested) {
            return false;
        }
        let name = CRYPT[card as usize].name;
        self.minions
            .iter()
            .any(|m| m.owner == s && m.in_play && m.name() == name)
    }

    /// Contested card groups (with a rival), arena order; titles/title cards
    /// excluded (LSJ 20011004, TRW 19950509).
    pub fn contested_groups(&self) -> Vec<Vec<crate::game::Contest>> {
        use crate::game::Contest;
        let mut groups: Vec<(bool, &str, Vec<Contest>)> = Vec::new();
        let mut add = |minion: bool, name: &'static str, item: Contest| match groups
            .iter_mut()
            .find(|g| g.0 == minion && g.1 == name)
        {
            Some(g) => g.2.push(item),
            None => groups.push((minion, name, vec![item])),
        };
        for (i, m) in self.minions.iter().enumerate() {
            let id = MinionId(i as u32);
            if (m.contested || m.contested_in_play)
                && m.in_play
                && !m.out_of_play
                && !self.card_rivals(id).is_empty()
            {
                add(true, m.name(), Contest::Card(id));
            }
        }
        for (i, c) in self.cards.iter().enumerate() {
            let id = CardId(i as u32);
            // Title card contests follow their title (TRW 19950509).
            if c.in_play
                && c.contested
                && crate::contests::contests_as_card(c)
                && c.represented_title().is_none()
                && !self.library_rivals(id).is_empty()
            {
                add(false, LIBRARY[c.card as usize].name, Contest::Library(id));
            }
        }
        groups.into_iter().map(|g| g.2).collect()
    }

    pub fn contest_owner(&self, item: crate::game::Contest) -> SeatId {
        use crate::game::Contest;
        match item {
            Contest::Card(m) | Contest::Title(m) => self.minions[m.index()].owner,
            Contest::Library(c) => self.card_controller(c),
        }
    }

    /// True if `s` still holds `item` and a rival still contests it
    /// (rules-digest D1).
    pub fn contest_still_owned_by(&self, item: crate::game::Contest, s: SeatId) -> bool {
        self.contested_groups().iter().flatten().any(|&i| i == item)
            && self.contest_owner(item) == s
            && !self.seats[s.index()].ousted
    }

    /// Other seats' in-play copies of `m`'s name across minion types
    /// (advanced rules 5.1.3).
    pub fn card_rivals(&self, m: MinionId) -> Vec<MinionId> {
        let me = &self.minions[m.index()];
        // Created and "Non-unique." vampires are non-unique
        // (advanced rules 5.1.3).
        if !self.is_unique_minion(m) || self.illusions.0.contains(&m) {
            return Vec::new();
        }
        self.minions
            .iter()
            .enumerate()
            .filter(|(i, o)| {
                *i != m.index()
                    && !self.illusions.0.contains(&MinionId(*i as u32))
                    && o.owner != me.owner
                    && o.in_play
                    && !o.out_of_play
                    && !self.seats[o.owner.index()].ousted
                    && o.name() == me.name()
                    // Represented unique allies contest no non-unique
                    // vampires (LSJ 20070928-2).
                    && self.is_unique_minion(MinionId(*i as u32))
            })
            .map(|(i, _)| MinionId(i as u32))
            .collect()
    }

    pub fn library_rivals(&self, id: CardId) -> Vec<CardId> {
        let me = &self.cards[id.index()];
        let name = LIBRARY[me.card as usize].name;
        let mine = self.card_controller(id);
        if self.uncontesting.0.contains(&id) {
            return Vec::new();
        }
        let rival = |i: usize, o: &CardInPlay| {
            i != id.index()
                && !self.uncontesting.0.contains(&CardId(i as u32))
                && o.in_play
                && !o.out_of_play
                && self.card_controller(CardId(i as u32)) != mine
        };
        // Contest-alias cards target/rival only their chosen card (regardless
        // of own uniqueness).
        if let Some(x) = me.contests_as.0 {
            let o = &self.cards[x.index()];
            return if rival(x.index(), o) {
                vec![x]
            } else {
                Vec::new()
            };
        }
        let seized = self.cards.iter().any(|o| o.contests_as.0 == Some(id));
        let unique = LIBRARY[me.card as usize].labels.contains(&Label::Unique);
        self.cards
            .iter()
            .enumerate()
            .filter(|(i, o)| {
                rival(*i, o)
                    && (o.contests_as.0 == Some(id)
                        || o.contests_as.0.is_none()
                            && (unique || !seized)
                            && LIBRARY[o.card as usize].name == name)
            })
            .map(|(i, _)| CardId(i as u32))
            .collect()
    }

    /// Active if action-scoped, or uncontested, not an unusable weapon, and not
    /// a passive benefit of barred equipment (RTR 20010711; LSJ 20050204).
    pub fn layer_active(&self, l: &Layer) -> bool {
        l.scope == Scope::Action
            || (self.cards[l.source.index()].present()
                && !self.text_suppressed(l.source)
                && !self.weapon_unusable(l.source)
                && !self.equipment_layer_suppressed(l))
    }

    /// Suppresses passive benefits on barred equipment while keeping
    /// drawbacks, restrictions, and non-bearer effects active (LSJ 20050204).
    fn equipment_layer_suppressed(&self, l: &Layer) -> bool {
        let c = &self.cards[l.source.index()];
        if !(cards::is_equipment_in_play(c.card) || cards::becomes_weapon(c.card))
            || cards::became(c.card, c.mode)
        {
            return false;
        }
        let Some(m) = c.bearer() else {
            return false;
        };
        if matches!(l.modifier, Modifier::Bearer { n, .. } if n < 0)
            || matches!(
                l.modifier,
                Modifier::YoungerInterceptAgainstBearer { n, .. } if n > 0
            )
            || matches!(
                l.modifier,
                Modifier::HostCannotHunt
                    | Modifier::HostDoesNotUnlock
                    | Modifier::HostCapacityDown(_)
                    | Modifier::BearerInfernal
                    | Modifier::BearerNoManeuverToLong
                    | Modifier::BearerBlocksAndReactsOnlyWhenTargeted
                    | Modifier::BearerShunsRequiring { .. }
                    | Modifier::BackfiresAtLong(_)
                    | Modifier::ByInterceptVsBearer(_)
                    | Modifier::TitledNonAnarchStrengthVsBearer(_)
                    | Modifier::MendingCost(_)
                    | Modifier::HandSize(_)
                    | Modifier::HandSizeWhileBearer { .. }
                    | Modifier::ExtraDrawOnReplace
                    | Modifier::LabelPoolSurcharge { .. }
            )
        {
            return false;
        }
        self.equipment_unusable(m)
    }

    /// Cannot use equipment (combat bar, borne bar, or no-equipment; RTR
    /// 20010711, LSJ 20050204). Scans `layers` directly to avoid recursing.
    pub fn equipment_unusable(&self, m: MinionId) -> bool {
        self.equipment_barred.contains(&m)
            || self.layers.iter().any(|l| {
                matches!(
                    l.modifier,
                    Modifier::BearerCannotUseEquipment
                        | Modifier::NoEquipmentHeld
                        | Modifier::NoEquipmentOrRetainers
                ) && l.scope == Scope::InPlay
                    && self.cards[l.source.index()].present()
                    && self.cards[l.source.index()].bearer() == Some(m)
                    && !self.text_suppressed(l.source)
            })
            || self.printed_mod(m, Stat::NoEquipment, PrintedCtx::default()) > 0
            || self.printed_mod(m, Stat::NoEquipmentOrRetainers, PrintedCtx::default()) > 0
    }

    /// Unusable weapon: strikes/abilities/layers disabled, riders still fire
    /// (LSJ 20040608, PIB 20110928; RTR 20010711).
    pub fn weapon_unusable(&self, id: CardId) -> bool {
        let c = &self.cards[id.index()];
        let lib = &LIBRARY[c.card as usize];
        if !(cards::is_weapon(c.card) || lib.labels.contains(&Label::Gun)) {
            return false;
        }
        let Some(m) = c.bearer() else {
            return false;
        };
        // Avoids `bears` -> `in_play_layers` -> `layer_active` recursion.
        let borne = |modifier| {
            self.layers.iter().any(|l| {
                l.modifier == modifier
                    && l.scope == Scope::InPlay
                    && self.cards[l.source.index()].present()
                    && self.cards[l.source.index()].bearer() == Some(m)
                    && !self.text_suppressed(l.source)
            })
        };
        let no_melee = || cards::is_melee_weapon(c.card) && borne(Modifier::HostNoMeleeWeapons);
        let no_ranged = || cards::is_ranged_weapon(c.card) && borne(Modifier::HostNoRangedWeapons);
        self.printed_mod(m, Stat::CannotUseWeapons, PrintedCtx::default()) > 0
            || self.combatants.is_some_and(|pair| {
                pair.contains(&m)
                    && pair.iter().any(|&o| {
                        o != m
                            && self.printed_mod(o, Stat::OpponentsNoWeapons, PrintedCtx::default())
                                > 0
                    })
            })
            || no_melee()
            || no_ranged()
    }

    pub fn in_play_layers(&self) -> impl Iterator<Item = &Layer> + '_ {
        self.layers
            .iter()
            .filter(|l| l.scope == Scope::InPlay && self.layer_active(l))
    }

    pub fn controlled_layers(&self, s: SeatId) -> impl Iterator<Item = &Layer> + '_ {
        self.in_play_layers()
            .filter(move |l| self.card_controller(l.source) == s)
    }

    /// Pool upkeep to contest a card: 1 plus rival vampire tolls (titles use
    /// `title_contest_cost`).
    pub fn card_contest_cost(&self, item: crate::game::Contest) -> u8 {
        use crate::game::Contest;
        let rivals: Vec<SeatId> = match item {
            Contest::Card(m) => self
                .card_rivals(m)
                .into_iter()
                .map(|r| self.minions[r.index()].owner)
                .collect(),
            Contest::Library(c) => self
                .library_rivals(c)
                .into_iter()
                .map(|r| self.card_controller(r))
                .collect(),
            Contest::Title(_) => Vec::new(),
        };
        let toll: i32 = self
            .printers(Stat::CardContestToll)
            .filter(|(_, v, _)| rivals.contains(&v.owner))
            .map(|(m, _, _)| self.printed_mod(m, Stat::CardContestToll, PrintedCtx::default()))
            .sum();
        (1 + toll.max(0)) as u8
    }

    /// Blood upkeep to contest a title: 1 plus printed/rival tolls.
    pub fn title_contest_cost(&self, m: MinionId) -> u8 {
        let rivals: i32 = if self.printed_in_play(Stat::TitleRivalsContestToll) {
            self.title_rivals(m)
                .into_iter()
                .map(|r| self.printed_mod(r, Stat::TitleRivalsContestToll, PrintedCtx::default()))
                .sum()
        } else {
            0
        };
        (1 + self.printed_mod(m, Stat::TitleContestToll, PrintedCtx::default()) + rivals).max(0)
            as u8
    }

    /// Immune to weapon damage (even unpreventable/out-of-combat,
    /// LSJ 20010627): still "inflicted", not successfully (owner, 2026-11-12).
    pub fn weapon_damage_immune(&self, m: MinionId, weapon: Option<u16>) -> bool {
        self.printed_mod(m, Stat::WeaponDamageImmune, PrintedCtx::default()) > 0
            // Includes weapons printed "melee weapon" (rules-qa 127.236).
            || weapon.is_some_and(cards::is_melee_weapon)
                && self.bears(m, Modifier::MeleeWeaponDamageImmune)
    }

    /// Immune to damage from `from`: inflicted, never successfully.
    pub fn damage_immune(&self, m: MinionId, from: MinionId) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(from),
            ..PrintedCtx::default()
        };
        self.printed_mod(m, Stat::DamageImmuneFromOpponent, ctx) > 0
    }

    /// Reduces damage `from` inflicts on `m` (not environmental
    /// damage; all on immunity).
    pub fn damage_reduction(&self, m: MinionId, from: MinionId) -> u8 {
        if self.damage_immune(m, from) {
            return u8::MAX;
        }
        self.damage_reduced(m, from)
    }

    /// Like `damage_reduction` excluding immunity: reduced damage is never
    /// inflicted (rules-qa 116.138).
    pub fn damage_reduced(&self, m: MinionId, from: MinionId) -> u8 {
        let ctx = PrintedCtx {
            opponent: Some(from),
            ..PrintedCtx::default()
        };
        if self.printed_mod(m, Stat::NoDamageFromOpponent, ctx) > 0
            || self.bears(from, Modifier::BearerInflictsNoCombatDamage)
        {
            return u8::MAX;
        }
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::OpposingDamageLess(n) | Modifier::DamageLessFromEach(n) => n,
                _ => 0,
            })
            .sum()
    }

    /// Damage reduction per damaging effect against `m` (ANK 20220409).
    pub fn damage_less_each(&self, m: MinionId) -> u8 {
        sum_n!(self.borne(m), Modifier::DamageLessFromEach)
    }

    pub fn borne(&self, m: MinionId) -> impl Iterator<Item = &Layer> + '_ {
        self.in_play_layers()
            .filter(move |l| self.cards[l.source.index()].bearer() == Some(m))
    }

    pub fn card_in_play_matches(&self, id: CardId, filter: cards::CardFilter) -> bool {
        use cards::CardFilter as F;
        let c = &self.cards[id.index()];
        filter.matches(c.card)
            || (matches!(
                filter,
                F::Labeled(CardType::Master, Label::Discipline) | F::HasLabel(Label::Discipline)
            ) && self.in_play_layers().any(|l| {
                l.source == id && matches!(l.modifier, Modifier::CountsAsMasterDiscipline)
            }))
            || c.became.0.is_some_and(|label| match filter {
                F::Type(t) => t == crate::library::CardType::Retainer,
                F::Labeled(t, l) => t == crate::library::CardType::Retainer && l == label,
                F::HasLabel(l) => l == label,
                F::AllyOrRetainer | F::MinionCard => true,
                _ => false,
            })
            || c.body
                .filter(|&m| matches!(self.minions[m.index()].kind, MinionKind::Ally { .. }))
                .is_some_and(|m| match filter {
                    F::Type(CardType::Ally) | F::AllyOrRetainer | F::MinionCard => true,
                    F::Labeled(CardType::Ally, l) => {
                        self.has_subtype(m, l) || LIBRARY[c.card as usize].labels.contains(&l)
                    }
                    F::HasLabel(l) => self.has_subtype(m, l),
                    _ => false,
                })
    }

    /// Retainer in play (printed or became one); out-of-play zones
    /// read printed type.
    pub fn is_retainer(&self, id: CardId) -> bool {
        self.card_in_play_matches(id, cards::CardFilter::Type(CardType::Retainer))
    }

    pub fn copies_in_play(&self, card: u16) -> Vec<CardId> {
        let name = LIBRARY[card as usize].name;
        (0..self.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&id| {
                let c = &self.cards[id.index()];
                c.present() && !c.effect_only && LIBRARY[c.card as usize].name == name
            })
            .collect()
    }

    /// Non-aggravated damage is not inflicted on retainer `r` (LSJ 20010627,
    /// advanced rules §4.5.5).
    pub fn retainer_immune_non_aggravated(&self, r: CardId) -> bool {
        self.in_play_layers()
            .any(|l| l.source == r && l.modifier == cards::Modifier::RetainerImmuneNonAggravated)
    }

    /// On `m` leaving play, cards following its control stay with its last
    /// controller (RTR 19960112).
    pub fn users_last_controller(&mut self, m: MinionId) {
        let owner = self.minions[m.index()].owner;
        for c in &mut self.cards {
            let follows = c.by == Some(m)
                && cards::lookup(c.card).is_some_and(|d| {
                    d.modes.get(c.mode as usize).is_some_and(|md| {
                        md.effects.contains(&cards::Effect::ControllerFollowsUser)
                    })
                });
            if follows {
                c.controller = owner;
                c.by = None;
            }
        }
    }

    /// Retainer `r` takes no damage from its employer `by` (RTR 19941109).
    pub fn immune_to_employer(&self, r: CardId, by: MinionId) -> bool {
        let c = &self.cards[r.index()];
        c.host == Some(by)
            && cards::lookup(c.card).is_some_and(|d| {
                d.modes[c.mode as usize]
                    .effects
                    .contains(&cards::Effect::ImmuneToHostDamage)
            })
    }

    pub fn is_unique_minion(&self, m: MinionId) -> bool {
        let me = &self.minions[m.index()];
        if let MinionKind::Represented { of, .. } = me.kind {
            return of.named;
        }
        !(matches!(me.kind, MinionKind::Created { born, .. } if !born.unique)
            || me.vampire().is_some_and(|v| !v.unique)
            || me
                .kind
                .ally_card()
                .is_some_and(|c| !LIBRARY[c as usize].labels.contains(&Label::Unique)))
    }

    /// Blood `m` spent on `card` in `mode` moves to a keeping card on it
    /// (rules-digest D29; controller picks if multiple, rules-qa 121.127).
    pub fn keep_spent_blood(
        &mut self,
        m: MinionId,
        card: u16,
        mode: u8,
        n: u8,
    ) -> Option<crate::draws::Interrupt> {
        if n == 0 {
            return None;
        }
        match self.spent_blood_keepers(m, card, mode)[..] {
            [] => None,
            [id] => {
                self.cards[id.index()].counters += n;
                None
            }
            _ => Some(crate::draws::Interrupt::KeepSpentBlood {
                seat: self.minions[m.index()].owner,
                minion: m,
                card,
                mode,
                n,
            }),
        }
    }

    pub fn spent_blood_keepers(&self, m: MinionId, card: u16, mode: u8) -> Vec<CardId> {
        let tags = crate::library::LIBRARY[card as usize].modes
            [cards::library_mode(card, mode as usize)]
        .tags;
        self.borne(m)
            .filter_map(|l| match l.modifier {
                cards::Modifier::SpentBloodToCard(ds)
                    if tags
                        .iter()
                        .any(|t| ds.iter().any(|d| t.eq_ignore_ascii_case(d))) =>
                {
                    Some(l.source)
                }
                _ => None,
            })
            .collect()
    }

    pub fn may_bleed_now(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.may_bleed()
            && !self.no_bleed_this_turn.0.contains(&v.owner)
            && !self.bears(m, Modifier::BearerCannotBleed)
            && !v
                .timed
                .iter()
                .any(|t| t.0 == crate::cards::Lasting::NoBleedOrPolitical)
    }

    /// `m` cannot bleed `t` or have a bleed redirected to `t` (PIB 20130711).
    pub fn bleed_barred(&self, m: MinionId, t: SeatId) -> bool {
        self.borne(m).any(|l| {
            l.modifier == cards::Modifier::HostCannotBleed && self.card_controller(l.source) == t
        })
    }

    pub fn hosted(&self, m: MinionId) -> impl Iterator<Item = &Layer> + '_ {
        self.in_play_layers()
            .filter(move |l| self.cards[l.source.index()].host == Some(m))
    }

    /// Minimum capacity from which vampires cannot block `m`.
    pub fn big_cannot_block(&self, m: MinionId, blocker: MinionId) -> bool {
        self.borne(m).any(|l| match l.modifier {
            // Capacity read by the card's player (LSJ 20090930).
            Modifier::BigVampiresCannotBlockBearer(n) => self
                .capacity_by(blocker, self.cards[l.source.index()].owner)
                .is_some_and(|c| c >= n),
            _ => false,
        })
    }

    pub fn bears(&self, m: MinionId, modifier: Modifier) -> bool {
        self.borne(m).any(|l| l.modifier == modifier)
    }

    /// Burnable card letting `m` play a card as a prince while keeping its
    /// named title (read live, rules-digest D31).
    pub fn prince_by_burn(&self, m: MinionId) -> Option<CardId> {
        let t = self.title_of(m);
        self.borne(m)
            .find(|l| {
                matches!(l.modifier,
                    Modifier::BurnToPlayAsPrince { bearer } if bearer.matches(t))
            })
            .map(|l| l.source)
    }

    /// Whether `card`'s bearer may burn it to take a torpid prince's title
    /// while keeping its named title (D31).
    pub fn may_take_princes_title(&self, card: CardId) -> bool {
        let c = &self.cards[card.index()];
        c.present()
            && c.host.is_some_and(|h| {
                self.minions[h.index()].present()
                    && self.layers.iter().any(|l| {
                        l.source == card
                            && self.layer_active(l)
                            && matches!(l.modifier, Modifier::MayTakeTorporedPrinceTitle { bearer }
                                if bearer.matches(self.title_of(h)))
                    })
            })
    }

    pub fn ranged_barred(&self, m: MinionId, card: u16) -> bool {
        cards::is_ranged_weapon(card)
            && self.hosted(m).any(|l| {
                matches!(l.modifier, Modifier::NoRangedWeaponsExcept(name)
                    if LIBRARY[card as usize].name != name)
            })
    }

    pub fn hosts(&self, m: MinionId, modifier: Modifier) -> bool {
        self.hosted(m).any(|l| l.modifier == modifier)
    }

    /// Minion card `c` is or was (temporary block-only forms lack
    /// `CardInPlay::body`).
    pub fn card_minion(&self, c: CardId) -> Option<MinionId> {
        self.minions
            .iter()
            .position(|m| {
                matches!(m.kind, MinionKind::Ally { id, .. }
                    | MinionKind::Created { id, .. }
                    | MinionKind::GreatBeast { id, .. }
                    | MinionKind::Fury { id, .. } if id == c)
            })
            .map(|i| MinionId(i as u32))
    }

    pub fn minion_of_card(&self, c: CardId) -> Option<MinionId> {
        self.card_minion(c)
            .filter(|m| self.minions[m.index()].in_play)
    }

    /// Title card on `m` and its title (applies under title contest, not card
    /// contest, rules-qa 19.1).
    pub fn title_card_on(&self, m: MinionId) -> Option<(CardId, Title)> {
        let title_contested = self.minions[m.index()].title_contested;
        self.cards.iter().enumerate().find_map(|(i, c)| {
            (c.in_play && c.host == Some(m) && (!c.contested || title_contested))
                .then(|| c.represented_title())
                .flatten()
                .map(|t| (CardId(i as u32), t))
        })
    }

    /// Claimed title (contested or not): title card, cardless gain, or
    /// unlost printed title.
    pub fn claimed_title(&self, m: MinionId) -> Title {
        let v = &self.minions[m.index()];
        if v.is_ally() {
            return Title::None;
        }
        let printed = v.printed_title();
        if let Some((_, t)) = self.title_card_on(m) {
            return t;
        }
        match v.granted_title {
            Some(t) => t,
            None if !v.title_lost => printed,
            None => Title::None,
        }
    }

    /// Under two penalty counters: no votes, untitled, and yields title if
    /// contested (LSJ 20080602).
    pub fn title_benefit_lost(&self, m: MinionId) -> bool {
        self.hosted(m)
            .filter(|l| l.modifier == Modifier::NoConfidence)
            .count()
            >= 2
    }

    /// Live title: none if contested/out of play/off-sect
    /// (rulebook "Vampiric Sects") or off-clan for clan titles
    /// (LSJ 20021209).
    pub fn title_of(&self, m: MinionId) -> Title {
        self.title_of_inner(m, false)
    }

    /// Live title excluding Gehenna sect-fall effects (breaks `gehenna_immune`
    /// recursion; LSJ 20100121).
    pub fn title_of_ignoring_gehenna(&self, m: MinionId) -> Title {
        self.title_of_inner(m, true)
    }

    fn title_of_inner(&self, m: MinionId, ignore_gehenna: bool) -> Title {
        let v = &self.minions[m.index()];
        if v.title_contested || !v.present() {
            return Title::None;
        }
        if self.title_benefit_lost(m) {
            return Title::None;
        }
        let t = self.claimed_title(m);
        let Some(sect) = self.sect_of_inner(m, ignore_gehenna) else {
            return Title::None;
        };
        let fits = match t {
            Title::None => true,
            // Clan title idle when clan is overridden
            // (RTR 20201130, LSJ 20060904).
            Title::Justicar(c) | Title::InnerCircle(c) => {
                sect == Sect::Camarilla && v.overridden_clan().is_none_or(|o| o == c)
            }
            Title::Primogen | Title::Prince(_) | Title::Camarilla { .. } => sect == Sect::Camarilla,
            Title::Baron(_) => sect == Sect::Anarch,
            Title::Archbishop(_)
            | Title::Bishop
            | Title::Cardinal
            | Title::Priscus
            | Title::Regent => sect == Sect::Sabbat,
            Title::Magaji | Title::Laibon { .. } => sect == Sect::Laibon,
            Title::Independent { .. } => sect == Sect::Independent,
            // Personal title kept through sect changes (LSJ 20010714).
            Title::Votes(_) => true,
        };
        if fits {
            t
        } else {
            Title::None
        }
    }

    /// True if `m` follows Sabbat `path` (Black Chantry, 2025-06-12).
    pub fn follows(&self, m: MinionId, path: &str) -> bool {
        let v = &self.minions[m.index()];
        v.present() && self.sect_of(m) == Some(Sect::Sabbat) && v.path() == Some(path)
    }

    /// Votes castable right now from `m`'s title (rulebook "Gaining Votes").
    pub fn title_votes_of(&self, m: MinionId) -> u8 {
        if self.minions[m.index()].ready() {
            title_votes(self.title_of(m))
        } else {
            0
        }
    }

    pub fn votes_held(&self, m: MinionId) -> u8 {
        let printed = self.printed_mod(m, Stat::Votes, PrintedCtx::default());
        (i32::from(self.title_votes_of(m))
            + printed
            + self.host_votes(m)
            + self.clan_votes(m)
            + self.lasting_votes(m))
        .clamp(0, 255) as u8
    }

    pub fn lasting_votes(&self, m: MinionId) -> i32 {
        self.minions[m.index()]
            .timed
            .iter()
            .map(|&(l, ..)| match l {
                crate::cards::Lasting::Votes(n) => n as i32,
                _ => 0,
            })
            .sum()
    }

    pub fn title_rivals(&self, m: MinionId) -> Vec<MinionId> {
        let Some(key) = title_key(self.claimed_title(m)) else {
            return Vec::new();
        };
        let me = &self.minions[m.index()];
        if self.illusions.0.contains(&m) {
            return Vec::new();
        }
        self.minions
            .iter()
            .enumerate()
            .filter(|(i, o)| {
                *i != m.index()
                    && o.present()
                    && !self.illusions.0.contains(&MinionId(*i as u32))
                    // Two-player: contested copies do not contest
                    // each other's title.
                    && !(me.contested_in_play && o.contested_in_play && o.name() == me.name())
                    && !self.seats[o.owner.index()].ousted
                    && title_key(self.claimed_title(MinionId(*i as u32))) == Some(key)
            })
            .map(|(i, _)| MinionId(i as u32))
            .collect()
    }

    /// Routes `foreign` cards back to owner if they leave hand/store/flight
    /// into another zone.
    pub fn settle_foreign_cards(&mut self) {
        if self.foreign.is_empty() {
            return;
        }
        // Face-up cards leaving hand turn face down; return face up only in
        // owner's hand (RTR 19970425, LSJ 20060921).
        for s in &mut self.seats {
            let hand = s.hand.copies().to_vec();
            let gone: Vec<CopyId> = s
                .face_up
                .0
                .iter()
                .copied()
                .filter(|c| !hand.contains(c))
                .collect();
            s.face_up.0.retain(|c| hand.contains(c));
            self.left_face_up.0.extend(gone);
        }
        let entries = std::mem::take(&mut self.foreign);
        for (copy, owner) in entries {
            let copy = copy.0;
            if self.left_face_up.0.contains(&copy) {
                let at = (0..self.seats.len()).find_map(|s| {
                    let i = self.seats[s]
                        .hand
                        .copies()
                        .iter()
                        .position(|&c| c == copy)?;
                    (s != owner.index()).then_some((s, i))
                });
                if let Some((s, i)) = at {
                    let (card, copy) = self.seats[s].hand.take(i);
                    self.seats[owner.index()].hand.put(card, copy);
                    self.left_face_up.0.retain(|&c| c != copy);
                    continue;
                }
            }
            let held = self.seats.iter().any(|s| s.hand.copies().contains(&copy))
                || self.cards.iter().any(|c| c.stored.copies().contains(&copy))
                || self
                    .minions
                    .iter()
                    .any(|m| m.stored.0.copies().contains(&copy));
            let mut found = false;
            for s in 0..self.seats.len() {
                let seat = &self.seats[s];
                if let Some(i) = seat.ash.copies().iter().position(|&c| c == copy) {
                    found = true;
                    if s != owner.index() {
                        let (card, copy) = self.seats[s].ash.take(i);
                        self.seats[owner.index()].to_ash(card, copy);
                    }
                } else if let Some(i) = seat.library.copies().iter().position(|&c| c == copy) {
                    found = true;
                    if s != owner.index() {
                        let (card, copy) = self.seats[s].library.take(i);
                        let at = i.min(self.seats[owner.index()].library.len());
                        self.seats[owner.index()].library.put_at(at, card, copy);
                    }
                } else if let Some(i) = seat.removed.copies().iter().position(|&c| c == copy) {
                    found = true;
                    if s != owner.index() {
                        let (card, copy) = self.seats[s].removed.take(i);
                        self.seats[owner.index()].removed.put(card, copy);
                    }
                }
            }
            for c in &mut self.cards {
                if c.in_play && *c.copy == copy {
                    c.owner = owner;
                    found = true;
                }
            }
            if held || !found {
                self.foreign.push((crate::copies::Untracked(copy), owner));
            }
        }
    }

    /// FNV-1a over every field for replay equivalence.
    pub fn hash(&self) -> u64 {
        let mut h = Fnv(0xcbf2_9ce4_8422_2325);
        std::hash::Hash::hash(self, &mut h);
        h.0
    }
}

/// FNV-1a hash, stable across runs and builds.
struct Fnv(u64);

impl std::hash::Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

pub(crate) fn holding_matches(card: u16, h: Holding) -> bool {
    match h {
        Holding::Label(l) => LIBRARY[card as usize].labels.contains(&l),
        Holding::Named(n) => LIBRARY[card as usize].name == n,
        Holding::MeleeWeapon => cards::CardFilter::MeleeWeapon.matches(card),
        Holding::Gun => cards::is_gun(card),
    }
}

/// Crypt circles in crypt order.
pub fn circles() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for c in CRYPT.iter().filter_map(|c| c.circle) {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// Basic Disciplines in crypt order, excluding Flight (superior-only Trait)
/// and virtues.
pub fn disciplines() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for d in CRYPT
        .iter()
        .filter(|c| !c.imbued)
        .flat_map(|c| c.disciplines.iter())
    {
        if d.chars().all(|c| c.is_ascii_lowercase()) && !out.contains(d) {
            out.push(d);
        }
    }
    out
}

/// Combat card or dual-type card played in a combat window.
fn played_as_combat(c: u16, mode: u8) -> bool {
    let types = crate::library::LIBRARY[c as usize].types;
    types.contains(&crate::library::CardType::Combat)
        && (types.len() == 1
            || cards::lookup(c)
                .and_then(|d| d.modes.get(mode as usize))
                .is_some_and(|m| m.windows.iter().all(|w| w.is_combat())))
}

fn merged_loses(v: &Minion) -> cards::MergedLoses {
    v.merged
        .and_then(|_| cards::vampire_of(v))
        .map(|d| d.merged_loses)
        .unwrap_or_default()
}
