//! Card behavior (DESIGN §4.5): AST containers (`CardDef`, `ModeDef`, `Rider`,
//! `VampireDef`, `PlayCtx`), vocabulary, queries (`query`), and live evaluators
//! (`eval`). Definitions live in `defs`/`vampires`; classifiers in
//! `families`/`slots`.

pub mod defs;
pub mod families;
pub mod slots;
pub mod vampires;

mod effect;
mod eval;
mod modifier;
mod query;
mod requirement;
mod vocab;

pub use effect::Effect;
pub use eval::{
    controls_ready_clan, has_disciplines, holds, holds_for_card, holds_for_card_target,
    holds_for_host, holds_for_minion, holds_for_seat, holds_for_uncontrolled, met_lending,
    met_lending_one_basic, paid_discipline_blood, paid_disciplines, plays_card_as_vampire,
    plays_hand_card_as_vampire, stored_use_source, uncontrolled_picks,
};
pub(crate) use eval::{holds_at, holds_for_card_at, holds_for_minion_at, is_requirement_tag};
pub use modifier::{Layer, Modifier, Scope, Trained};
#[cfg(feature = "export")]
pub(crate) use query::merged_def;
pub use query::{
    ability_disciplines, any_of_once_keys, ash_ally, became, becomes_weapon, blood_cost,
    borne_printable, burns_at_action_end, burns_at_combat_end, burns_without_counters, card_title,
    conviction_cost, discipline_key, equipment_or_conviction, gives_maneuver, gives_press,
    grants_intercept, hold_of, holds_stat, is_discipline, is_equipment_in_play, is_gun,
    is_investment, is_melee_weapon, is_ranged_weapon, is_trophy, is_weapon, library_mode, lookup,
    makes_unique_vampire, mask_capable, meets_as_if, meets_once, melee_strike, met_once_for_card,
    minion_stats, mode_redirects_bleed, mortal_hire, name_stats, once_keys, plain_equipment,
    played_action_card_at, played_action_card_targets, played_tags_require, plays_as_camarilla,
    plays_as_sect_or_title, pool_cost, printing, prints, puts_vampire_in_play,
    regular_strike_damage, removed_once_played, requires_imbued, requires_non_laibon_title,
    retainer_starting_life, searches_store, term_filter_holds, terms_x, title_dormant_as_camarilla,
    title_grant, trait_requirements, trait_target_requirements, trophy_blood, trophy_cap,
    uses_counters, vampire, vampire_of, weapon_damage_strike, widen, DISCIPLINE_KEYS,
};
pub use requirement::Requirement;
use vocab::SPECIFIC_TITLES;
pub use vocab::{
    recipients, seat_filter_holds, AbilitySource, Actor, AimHit, AllyBar, Ammo, Among, AsVampire,
    AshPick, Bearer, BlockRider, BornClan, CardFilter, CirclePick, CostSource, CryptBands,
    DamagePress, FirstRoundBar, Holder, Holding, Lasting, LibraryOf, Limit, MetKey, Moves, On,
    Penalized, PerMinion, Points, Recipient, RefEffect, ReferendumDef, ReferendumInfeasible,
    RetainerWhen, RpsStakes, SeatFilter, Stat, StoreFrom, StrikeKind, Target, TargetKind,
    TargetSpec, Term, Terms, TitleClass, Titled, VampireBar, VoteGrant, Voters, Window,
    CITY_TITLES,
};

use crate::ids::{MinionId, SeatId};
use crate::state::{CardId, GameState};

/// Trigger points where riders of cards in play
/// fire (mandatory effects in canonical order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Hook {
    /// Controller's vampire blocked, before block resolution; ordered with
    /// acting "if blocked" riders (ANK 20220116).
    OwnVampireBlocked,
    /// Chosen minion blocked, before block
    /// resolution; player may lock it to burn 1 blood.
    ChosenMinionBlocked,
    OwnVampireBurned,
    /// Referendum failed that bearer voted against, read at tally.
    BearerVotedAgainstFailed,
    /// Vampire enters play via influence, before contests.
    EntersPlay,
    LabelEntersPlay(crate::library::Label),
    /// Host plays a card, as played, before any cancel (LSJ 20100728).
    HostPlaysCard,
    /// Predator's or prey's vampire burned (ready or in torpor).
    NeighborVampireBurned,
    /// Active seat's unlock phase, ordered among
    /// unlock effects (spec §2.4.4; spec §1.1.2).
    UnlockPhase,
    /// Unlock phase end, condition read as active
    /// seat passes (spec §5.2.2; LSJ 20080106).
    UnlockPhaseEnd,
    /// Non-Anarch vampire's action as announced,
    /// including canceled ones (ANK 20210124).
    NonAnarchVampireActs,
    EndOfTurn,
    ClanActionSuccessful(&'static str),
    /// Host went to torpor, fired where the torpor happened (spec §2.1.3).
    HostToTorpor,
    /// Host recruits ally or employs retainer,
    /// by action or card (PIB 20150105-2).
    HostRecruitsOrEmploys,
    /// Action ends during which controller's corruption counters burned.
    CorruptionBurnedInAction,
    /// Active seat's discard phase (orderable mandatory dues; phase-end
    /// riders on pass).
    DiscardPhase,
    /// Any ready minion burned or torpored (excludes ousted, torpid, or
    /// contested; spec §1.10).
    ReadyMinionBurnedOrTorpor,
    /// Controller would replace a card, including delayed ones (spec §6.8.3).
    WouldReplace,
    /// Host blocked, at block resolution before combat/effects (ANK 20220116).
    HostBlocked,
    /// Controller would draw from library: one alternative per card while
    /// library is non-empty (ANK 20200905).
    WouldDraw,
    /// Action targeting this vampire announced, as as-announced closes.
    ActionAnnouncedAtTarget,
    /// Combat opponent left ready, fired with `ReadyMinionBurnedOrTorpor` even
    /// if both left (advanced rules §6.4.4).
    CombatOpponentLeftReady,
    /// Host left ready, fired with `ReadyMinionBurnedOrTorpor`.
    HostLeftReady,
    HostEntersCombat,
    /// Host's referendum canceled or failed, at action resolution.
    OwnReferendumFailed,
    /// Host's referendum passed, at action resolution.
    OwnReferendumPassed,
    /// Bearer burned, read before this card burns with it.
    BearerBurned,
    /// Any referendum passed (including blood hunts), read on host.
    AnyReferendumPassed,
    /// Host hunted successfully and gained blood (spec §3.7.2.1).
    SuccessfulHunt,
    /// Any vampire hunted successfully (LSJ 20050720-2).
    VampireHuntsSuccessfully,
    GehennaPlayed,
    /// Host blocked, before block resolution (reads acting/action).
    HostBlocks,
    HostAnnouncesAction,
    PreyOusted,
    /// Ally burned: replaces destination, still
    /// burned (ANK 20200813; RTR 20010711).
    SelfBurned,
    /// Minion with contract naming controller's vampire about to leave ready
    /// (optional; unlocks card).
    ContractHostLeaves,
    /// Each master phase start, ordered with copies played in it.
    MasterPhaseStart,
    CombatOpponentOfOwnClanLeft(&'static str),
    /// Opponent of an Anarch left ready in
    /// combat; that Anarch's controller acts.
    CombatOpponentOfAnarchLeft,
    /// Controller's non-Camarilla vampire
    /// torpored an opposing vampire in combat.
    OwnNonCamarillaSendsToTorpor,
    OwnVampireInfluenced,
    OwnAnarchCombatEnded,
    /// Controller's vampire influenced into play (`AddCounterForEnteringClan`).
    OwnVampireEntersInInfluence,
    OwnBleedSuccessful,
    /// Controller's bleed ends (resolved/blocked/failed),
    /// before after-resolution.
    OwnBleedEnds,
    OwnZombieBurned,
    /// Seat that did not hold the Edge gains it, read for them.
    GainsEdgeAnew,
    /// Minion that played this card (`CardInPlay::by`) leaves ready.
    ByLeavesReady,
    /// Anarch arrives under controller's control or becomes Anarch.
    OwnAnarchArrives,
    /// Host about to bleed remembered seat for >=1, after modifiers and
    /// reactions (LSJ 19980105; ANK 20200609).
    HostAboutToBleedRemembered,
    /// Any political referendum passed, read
    /// on ready vampire after its effects.
    PoliticalReferendumPassed,
    /// Controller's minion phase ended, read on ready and torpid vampires.
    MinionPhaseEnd,
    HostIncapacitated,
    /// Current action ends, after its combats.
    ActionEnds,
    /// Controller's prey lost pool on a third seat's turn
    /// (`settle_pool_losses`).
    PreyLosesPool,
    /// Bearer's successful action ends, including fizzled ones.
    HostActionSuccessful,
    MasterLocationEntersPlay,
    MasterPhaseEnd,
    /// Controller bled for >=1 after redirects, read
    /// on vampires at resolution (spec §3.7.1).
    BledSuccessfully,
    HostRescuesYours,
    UniqueMinionBurned,
    /// Vampire attempts to block, after toll paid (`pay_block_toll`).
    HostAttemptsBlock,
    /// Any seat played an investment card, canceled or not.
    InvestmentPlayed,
    /// Any seat put an ally/retainer of `label` in play, read on all vampires.
    AllyOrRetainerEntersPlay(crate::library::Label),
    /// Host about to burn or go to torpor, still in its current region.
    HostBurnedOrToTorpor,
    /// As `HostActionSuccessful`, directed actions only.
    HostDirectedActionSuccessful,
    /// Seat lost the Edge (`lose_edge`), read on every vampire vs. active seat.
    MethuselahLosesEdge,
    /// Any minion blocked, fired with "if blocked" effects.
    VampireBlocked,
    ByEntersCombat,
    HostCombatEnded,
    /// Controller played a master Discipline card (incl. trifle) onto host by
    /// MPA; excludes card-placed or canceled.
    MasterDisciplineOnHostByMpa,
    /// Combat opponent dodged or ended combat as a strike (`resolve_strikes`).
    CombatOpponentEvades,
    /// Bearer's referendum passed, after all its effects (LSJ 20090115-2).
    OwnReferendumPassedAfterEffects,
    /// Any minion burned from play; `RiderScope` checked against controller.
    MinionBurned,
    /// Vampire becomes effective holder of this title (rules-qa 3.1).
    HostGainsTitle(crate::crypt::Title),
    /// Vampire gains a title of this class,
    /// holding none of it before (LSJ 20031117).
    HostBecomesTitled(TitleClass),
    /// Active seat gained pool in their master phase, once per phase.
    PreyGainsPoolInMasterPhase,
    /// Any referendum held and failed (incl. forced fail), never canceled.
    AnyReferendumFailed,
    /// Combat opponent burned (not replaced); fires even if this minion left in
    /// the same event (advanced rules §6.4.4), or while bearer is ready.
    CombatOpponentBurned,
    /// Bearer's action announced, as as-announced closes (spec §3.5.2).
    HostActionAnnounced,
    HostLeavesTorpor,
    /// Active seat's minion phase starts, after master-phase end riders.
    MinionPhaseStart,
}

/// Whose turn a phase rider fires on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum RiderScope {
    Every,
    Controller,
    Others,
    Prey,
    PredatorOrPrey,
}

/// A mandatory effect of a card in play, fired at its hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct Rider {
    pub hook: Hook,
    pub scope: RiderScope,
    /// Host predicates read when collected and
    /// again at resolution; unmet riders drop.
    pub requires: &'static [Requirement],
    pub effects: &'static [Effect],
}

impl RiderScope {
    pub fn applies(self, st: &GameState, controller: SeatId, active: SeatId) -> bool {
        match self {
            RiderScope::Every => true,
            RiderScope::Controller => controller == active,
            RiderScope::Others => controller != active,
            RiderScope::Prey => controller != active && active == st.prey(controller),
            RiderScope::PredatorOrPrey => {
                controller != active
                    && (active == st.prey(controller) || active == st.predator(controller))
            }
        }
    }
}

impl Hook {
    /// Whether requirements read in action context (`holds`) vs. on card/host
    /// (`rider_holds`/`holds_for_host`). `printed`: a vampire's riders.
    pub fn reads_action(self, printed: bool) -> bool {
        match self {
            Hook::HostBlocks | Hook::HostBlocked | Hook::OwnBleedEnds | Hook::VampireBlocked => {
                !printed
            }
            Hook::ActionAnnouncedAtTarget | Hook::PoliticalReferendumPassed => printed,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct ModeDef {
    pub windows: &'static [Window],
    pub actor: Actor,
    pub requires: &'static [Requirement],
    pub target: Option<TargetSpec>,
    pub terms: Option<Terms>,
    /// "Even if stealth is not yet needed": waives `StealthNeeded`.
    pub waives_needed: bool,
    /// "A vampire can play only one X each …" (`Limit`).
    pub limit: Option<Limit>,
    pub effects: &'static [Effect],
}

/// When a card's replacement may take it back from the ash heap instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Retake {
    Always,
    /// Ready status of `Seat::retake_by` checked at replacement draw.
    IfMinionReady,
}

/// When a "do not replace until" card is replaced: the first moment the
/// condition is met, ahead of any other effect (spec §1.9.2); a canceled
/// card at once (§1.9.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Until {
    /// Before cards unlock.
    NextUnlockPhase,
    /// As the discard phase begins.
    NextDiscardPhase,
    /// At the action's end.
    EndOfAction,
    /// As combat ends.
    AfterCombat,
    MethuselahOusted,
    Diablerie,
    /// As this card leaves play.
    LeavesPlay,
    TitledToTorpor,
    SuccessfulHunt,
    LeavesTorpor,
    Liaison,
    PreyOusted,
    /// As the current turn ends.
    EndOfTurn,
    /// As your influence phase begins.
    InfluencePhase,
}

impl Until {
    /// The release moment of a card held by this clause; `LeavesPlay` waits on
    /// the card itself (`Seat::held_in_play`).
    pub fn release(self) -> Option<crate::state::Release> {
        use crate::state::Release;
        Some(match self {
            Until::NextUnlockPhase => Release::NextUnlockPhase,
            Until::NextDiscardPhase => Release::NextDiscardPhase,
            Until::EndOfAction => Release::EndOfAction,
            Until::AfterCombat => Release::AfterCombat,
            Until::MethuselahOusted => Release::MethuselahOusted,
            Until::Diablerie => Release::Diablerie,
            Until::TitledToTorpor => Release::TitledToTorpor,
            Until::SuccessfulHunt => Release::SuccessfulHunt,
            Until::LeavesTorpor => Release::LeavesTorpor,
            Until::Liaison => Release::Liaison,
            Until::PreyOusted => Release::PreyOusted,
            Until::EndOfTurn => Release::EndOfTurn,
            Until::InfluencePhase => Release::InfluencePhase,
            Until::LeavesPlay => return None,
        })
    }
}

/// A mode of `actor` in `windows`, no target, terms or limit (spread
/// `..mode_of(..)` under the fields that differ).
pub const fn mode_of(
    windows: &'static [Window],
    actor: Actor,
    requires: &'static [Requirement],
    effects: &'static [Effect],
) -> ModeDef {
    ModeDef {
        windows,
        actor,
        requires,
        target: None,
        terms: None,
        waives_needed: false,
        limit: None,
        effects,
    }
}

/// A target of `kind` passing `filter`.
pub const fn target(kind: TargetKind, filter: &'static [Requirement]) -> Option<TargetSpec> {
    Some(TargetSpec { kind, filter })
}

/// `+n bleed`, limited or not.
pub const fn bleed(n: u8, limited: bool) -> Effect {
    Effect::BleedMod { n, limited }
}

/// Made-up city name for "prince of a city of his choosing" (PIB 20150306).
pub const MADE_UP_CITY: &str = "a city of his choosing";

/// A card's defaults, spread as `..CARD` under its name and modes.
pub const CARD: CardDef = CardDef {
    name: "",
    trifle: false,
    out_of_turn: false,
    delayed_replacement: None,
    modes: &[],
    abilities: &[],
    riders: &[],
    cheaper_for: None,
    lines: &[],
    retake_from_ash: None,
    replace_from_research: false,
    x_counts: None,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct CardDef {
    /// Printed name; matched against `library::LIBRARY`.
    pub name: &'static str,
    /// Trifle: refunds a master phase action (rulebook "Trifle").
    pub trifle: bool,
    /// Out-of-turn master card (rulebook "Out-of-turn"; spec §6.7.1).
    pub out_of_turn: bool,
    pub delayed_replacement: Option<Until>,
    pub modes: &'static [ModeDef],
    pub abilities: &'static [ModeDef],
    pub riders: &'static [Rider],
    /// Clan-specific blood cost reduction.
    pub cheaper_for: Option<(&'static str, u8)>,
    /// Printed `LIBRARY` mode index per definition mode; empty means identity.
    pub lines: &'static [u8],
    pub retake_from_ash: Option<Retake>,
    /// May replace from research area (`Interrupt::ReplaceFromResearch`).
    pub replace_from_research: bool,
    /// State-counted X, beside the mode's terms (`terms_x`).
    pub x_counts: Option<XCount>,
}

/// An X a card counts from the state as its cost is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum XCount {
    CopiesInOwnAsh,
}

/// Whom a vampire's printed modifier applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum PrintedTo {
    Itself,
    Opponent,
    OthersControlled,
    /// Every other minion, any Methuselah's.
    Others,
}

/// A kind of counter printed text puts on a minion (`Minion::counters`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum MinionCounter {
    /// +1 vote each.
    Status,
    /// With any, a Banu Haqim counts as Camarilla.
    Allegiance,
    /// With at least capacity counters, the vampire is a Malkavian.
    Derangement,
    /// +1 intercept each.
    Trap,
    /// Triggers `Stat::TorporInsteadOfBurn`.
    Burn,
    Founder,
    /// +1 hand size each to controller.
    Research,
    /// Bars blocking host; burn one as an action.
    Seduction,
}

/// How many times a printed modifier counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Per {
    One,
    GehennaInPlay,
    /// Per unique uncontested equipment on it.
    UniqueEquipmentOn,
    ReadyTitledOfOthers,
    OtherOwnTitled(TitleClass),
    TitledOfTarget,
    /// Per uncontested location controller controls (LSJ 20080107).
    LocationsControlled,
    Held(Holding),
    /// Per ready unique infernal vampire controller controls (incl. self).
    OwnReadyUniqueInfernal,
    /// Per unique uncontested hunting ground in play.
    UniqueHuntingGroundsInPlay,
    Diableries,
    /// Per ready vampire of target seat with capacity > n, read live.
    TargetReadyVampiresCapacityAbove(u8),
    /// Per ready titled vampire controller
    /// controls, incl. self (rules-digest 3.15).
    OwnReadyTitled,
    /// Per vampire in target seat's ash heap (each copy; excludes imbued).
    VampiresInTargetAsh,
    Counters(MinionCounter),
}

/// A vampire's printed modifier, read live (`GameState::printed_mod`) while it
/// is in play, torpor included (LSJ 20011022), not while contested.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub struct Printed {
    pub stat: Stat,
    pub n: i8,
    pub to: PrintedTo,
    pub per: Per,
    pub requires: &'static [Requirement],
}

/// Plays cards requiring a clan as if of it; with `methuselah`, its
/// Methuselah's cards too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct PlaysAs {
    pub clans: &'static [&'static str],
    pub methuselah: bool,
}

/// Disciplines a vampire has superior while every requirement holds on it
/// (`GameState::granted_level`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct SuperiorWhile {
    pub disciplines: &'static [&'static str],
    pub requires: &'static [Requirement],
}

/// A vampire's defaults, spread as `..VAMP` under its name.
pub const VAMP: VampireDef = VampireDef {
    name: "",
    adv: false,
    group: None,
    printed: &[],
    abilities: &[],
    riders: &[],
    plays_as: None,
    recruits_as_if: None,
    incomplete: None,
    levels: &[],
    superior_while: None,
    pool_surcharge: &[],
    lends_basic: None,
    plays_as_title: None,
    merged_loses: MergedLoses {
        infernal: false,
        red_list: false,
    },
};

/// Behavior of a vampire's printed text (`crypt.rs` holds printed stats).
#[derive(Debug)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct VampireDef {
    /// Printed name; matched against `crypt::CRYPT`.
    pub name: &'static str,
    pub adv: bool,
    /// Group when versions share a name (`None` matches any; merged uses base).
    pub group: Option<u8>,
    pub printed: &'static [Printed],
    /// Printed abilities; `Actor::Host` is this vampire.
    pub abilities: &'static [ModeDef],
    /// Printed mandatory effects; host predicates read on the vampire.
    pub riders: &'static [Rider],
    pub plays_as: Option<PlaysAs>,
    /// Allies of this label recruited as if meeting clan/sect/title.
    pub recruits_as_if: Option<crate::library::Label>,
    /// Unimplemented printed text, if any (rules-qa 13.1).
    pub incomplete: Option<&'static str>,
    /// "+1 level of" these Disciplines.
    pub levels: &'static [&'static str],
    /// Disciplines granted at superior while conditions hold.
    pub superior_while: Option<SuperiorWhile>,
    /// Cards costing every Methuselah 1 more pool while ready.
    pub pool_surcharge: &'static [&'static str],
    /// Basic Discipline lent to controller's vampires for a blood surcharge
    /// (`GameState::grant_payers`).
    pub lends_basic: Option<LendsBasic>,
    /// Title-requiring action cards played as if, for a blood surcharge
    /// (`Engine::title_grant`).
    pub plays_as_title: Option<PlaysAsTitle>,
    /// Printed traits lost upon merging.
    pub merged_loses: MergedLoses,
}

/// `VampireDef::merged_loses`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct MergedLoses {
    pub infernal: bool,
    pub red_list: bool,
}

/// A Discipline lent at the basic level to its controller's vampires, its
/// cards' cost increased (`VampireDef::lends_basic`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct LendsBasic {
    pub discipline: &'static str,
    pub surcharge: u8,
}

/// Action cards requiring one of these titles played as if, for `blood` more
/// (`VampireDef::plays_as_title`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct PlaysAsTitle {
    pub classes: &'static [TitleClass],
    pub blood: u8,
}

/// A bit per `Stat`.
pub type StatSet = [u64; 4];

/// The Disciplines the Great Beast may take (rulebook "Disciplines"), superior.
pub const GREAT_BEAST_DISCIPLINES: &[&str] = &[
    "ABO", "ANI", "AUS", "CEL", "CHI", "DAI", "DEM", "DOM", "FOR", "MEL", "MYT", "NEC", "OBE",
    "OBF", "OBT", "POT", "PRE", "PRO", "QUI", "SAN", "SER", "SPI", "TEM", "THA", "THN", "VAL",
    "VIC", "VIS",
];

/// The card play under announcement / in its as-played window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlayCtx {
    pub seat: SeatId,
    pub card: u16,
    /// Card's copy (`copies`), out of every zone while played.
    pub copy: crate::copies::Untracked<crate::copies::CopyId>,
    pub mode: u8,
    pub actor: Option<MinionId>,
    pub target: Target,
    pub x: u8,
    pub burn: Option<CardId>,
    pub named: Option<(u16, u8)>,
    pub chosen: Option<MinionId>,
    pub chosen_card: Option<crate::state::CardId>,
    /// Ash card (`Terms::AnyAshAlly`, `u16::MAX` before card picked) or seat
    /// whose uncontrolled region was chosen (`Terms::UncontrolledSourceAny`).
    pub ash: Option<(SeatId, u16)>,
    /// `ash` names a crypt card among library ones.
    pub ash_crypt: bool,
    /// Cost reductions announced with the card: `(source_in_play, amount)`.
    pub discounts: [Option<(CardId, u8)>; 3],
    /// Vampire paying 1 blood toward cost, announced with reductions.
    pub blood_payer: Option<MinionId>,
    /// Card in play this card was played from (not replaced).
    pub from: Option<CardId>,
    /// Once-per-turn 1-blood reduction chosen for this card (spec §1.7.3).
    pub once_off: bool,
    /// Library cards named as played (ash names: LSJ 20050422, or any name).
    pub ash_names: [Option<u16>; 8],
    /// Minions chosen by `Terms::CirclePicks`, in order.
    pub picks: [Option<MinionId>; 8],
    /// Points allocated to `picks` by slot (`Terms::XPointsAmongMinions`).
    pub points: [u8; 8],
    /// Uncontrolled vampires named by `Terms::CommandPicks` `(slot, card)`.
    pub commanded: [Option<(u8, u16)>; 8],
    pub discipline: Option<&'static str>,
    /// Vampire locked for `Stat::LockForLocationDiscount`, announced with play.
    pub locker: Option<MinionId>,
    /// Ready vampire applying
    /// `Stat::SeatCostOffOncePerTurn`, announced with play.
    pub reducer: Option<MinionId>,
    /// Vampire buying +1 MPA via `Stat::PoolForNextMasterAction` on OOT master.
    pub action_buyer: Option<MinionId>,
    /// Played as a prince by burning a card; holds until resolution.
    pub as_prince: bool,
    pub named_ability: Option<(AbilitySource, u8)>,
    /// Vampire locked for `Stat::LockPaysLocationPoolWithBlood`,
    /// announced with play.
    pub blood_locker: Option<MinionId>,
    /// Start index in `Minion::met_once` for this
    /// play, plus vampire choosing alternative.
    pub met_from: Option<u16>,
    pub meeting: Option<MinionId>,
    /// Player choosing which card pays a lacking Discipline (`grant_payers`).
    pub paying: bool,
    /// Player choosing whether to pay for a title grant (`title_grant`).
    pub titling: bool,
    pub clan: Option<&'static str>,
    /// Player chose to pay frenzy toll in pool (`Stat::FrenzyPlayedOnToll`).
    pub toll_in_pool: bool,
    /// Blood cost surcharge for a lent Discipline (`GrantPayer::Printed`).
    pub grant_surcharge: u8,
    /// Half printed cost rounded down, before
    /// reductions (spec §1.7.3; spec §1.8.2).
    pub half_cost: bool,
}

impl PlayCtx {
    /// A play with no cost source, burn, name, chosen minion or found card.
    pub fn new(
        seat: SeatId,
        card: u16,
        mode: u8,
        actor: Option<MinionId>,
        target: Target,
        x: u8,
    ) -> Self {
        PlayCtx {
            seat,
            card,
            copy: crate::copies::Untracked(crate::copies::CopyId::NONE),
            mode,
            actor,
            target,
            x,
            burn: None,
            named: None,
            chosen: None,
            chosen_card: None,
            ash: None,
            ash_crypt: false,
            discounts: [None; 3],
            blood_payer: None,
            from: None,
            once_off: false,
            ash_names: [None; 8],
            picks: [None; 8],
            points: [0; 8],
            commanded: [None; 8],
            locker: None,
            reducer: None,
            action_buyer: None,
            blood_locker: None,
            discipline: None,
            as_prince: false,
            named_ability: None,
            met_from: None,
            meeting: None,
            paying: false,
            titling: false,
            clan: None,
            toll_in_pool: false,
            grant_surcharge: 0,
            half_cost: false,
        }
    }

    /// Named hand card if visible to `viewer` (own play or open hand).
    pub fn visible_named(&self, st: &crate::state::GameState, viewer: SeatId) -> Option<(u16, u8)> {
        self.named
            .filter(|_| viewer == self.seat || st.hand_visible_to(self.seat, viewer))
    }
}
