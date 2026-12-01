//! Card behavior (DESIGN §4.5): AST container definitions (`CardDef`,
//! `ModeDef`, `Rider`, `VampireDef`, `PlayCtx`), vocabulary (`vocab`,
//! `requirement`, `modifier`, `effect`), static/live queries (`query`), and
//! requirement/Discipline evaluators (`eval`). Definitions live in `defs` and
//! `vampires`; exhaustiveness classifiers in `families` and `slots`.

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
pub use modifier::{Layer, Modifier, Scope, Trained};
#[cfg(feature = "export")]
pub(crate) use query::merged_def;
pub use query::{
    ability_disciplines, any_of_once_keys, ash_ally, became, becomes_weapon, blood_cost,
    borne_printable, burns_at_action_end, burns_at_combat_end, burns_empty_at_unlock_phase_end,
    burns_without_counters, card_title, conviction_cost, discipline_key, equipment_or_conviction,
    gives_maneuver, gives_press, grants_intercept, hold_of, holds_stat, is_discipline,
    is_equipment_in_play, is_gun, is_investment, is_melee_weapon, is_ranged_weapon, is_trophy,
    is_weapon, library_mode, lookup, makes_unique_vampire, mask_capable, meets_as_if, meets_once,
    melee_strike, met_once_for_card, minion_stats, mode_redirects_bleed, mortal_hire, name_stats,
    once_keys, plain_equipment, played_action_card_at, played_action_card_targets,
    played_tags_require, plays_as_camarilla, plays_as_sect_or_title, pool_cost, printing, prints,
    puts_vampire_in_play, regular_strike_damage, removed_once_played, requires_imbued,
    requires_non_laibon_title, retainer_starting_life, searches_store, term_filter_holds, terms_x,
    title_dormant_as_camarilla, title_grant, trait_requirements, trait_target_requirements,
    trophy_blood, trophy_cap, uses_counters, vampire, vampire_of, weapon_damage_strike, widen,
    DISCIPLINE_KEYS,
};
pub use requirement::Requirement;
use vocab::SPECIFIC_TITLES;
pub use vocab::{
    recipients, seat_filter_holds, AbilitySource, Actor, AimHit, AllyBar, Ammo, Among, AsVampire,
    AshPick, Bearer, BlockRider, BornClan, CardFilter, CirclePick, CostSource, CryptBands,
    DamagePress, FirstRoundBar, Holder, Holding, Lasting, LibraryOf, Limit, MetKey, Moves, On,
    Penalized, PerMinion, Points, Recipient, RefEffect, ReferendumDef, RetainerWhen, RpsStakes,
    SeatFilter, Stat, StoreFrom, StrikeKind, Target, TargetKind, TargetSpec, Term, Terms,
    TitleClass, Titled, VampireBar, VoteGrant, Voters, Window, CITY_TITLES,
};

use crate::ids::{MinionId, SeatId};
use crate::state::{CardId, GameState};

/// Trigger points where riders of cards in play fire (mandatory
/// effects in canonical order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Hook {
    /// A vampire of the controller's is blocked, before block resolution,
    /// ordered with the acting minion's "if blocked" riders (Millicent
    /// Smith; ANK 20220116).
    OwnVampireBlocked,
    /// The minion the card chose is blocked, before block resolution: its
    /// player may lock it for 1 blood on its vampire (Curmudgeon).
    ChosenMinionBlocked,
    /// A vampire the controller controls is burned (Virolax Facility).
    OwnVampireBurned,
    /// A referendum fails that the card's bearer cast votes or ballots
    /// against, read at the tally (Traditionalist).
    BearerVotedAgainstFailed,
    /// A vampire's own entry, influenced out, before its contests (Erlik).
    EntersPlay,
    /// Another card of this label enters play (Watchtower: Four Ride
    /// Forth burns).
    LabelEntersPlay(crate::library::Label),
    /// The host plays a card, as it is played, before any cancel (Andrew
    /// Stuart; LSJ 20100728).
    HostPlaysCard,
    /// A vampire of the controller's predator or prey is burned, ready or
    /// in torpor (Mina Grotius).
    NeighborVampireBurned,
    /// "During their unlock phase": ordered by the active Methuselah among
    /// their unlock effects (spec §2.4.4; rules-qa 6.1), its condition read
    /// as it resolves.
    UnlockPhase,
    /// "During their unlock phase", its condition read as the phase ends:
    /// resolved as the active Methuselah passes (Anarch Revolt; spec §5.2.2,
    /// rules-qa 88.5).
    UnlockPhaseEnd,
    /// Any non-Anarch vampire's action, as announced, a later-canceled one
    /// counted (Waiting Game; ANK 20210124).
    NonAnarchVampireActs,
    /// The turn ends (Loup).
    EndOfTurn,
    /// A minion of the clan's successful action, as it ends (Loup).
    ClanActionSuccessful(&'static str),
    /// The host went to torpor, fired where the torpor happened (Guardian
    /// Angel, Fame; rules-qa 6.4).
    HostToTorpor,
    /// The host successfully recruits an ally or employs a retainer, by an
    /// action or by another card (Baba Yaga; PIB 20150105-2).
    HostRecruitsOrEmploys,
    /// An action ends during which the card's controller's corruption
    /// counters were burned (Rise of the Fallen).
    CorruptionBurnedInAction,
    /// "During your discard phase", as the impulse leaves the active
    /// Methuselah at the phase's end (The Coven).
    DiscardPhase,
    /// A ready minion, anyone's, was burned or sent to torpor (Tension in
    /// the Ranks); not one removed with its ousted Methuselah (spec §1.10),
    /// nor one burned from torpor or a contest.
    ReadyMinionBurnedOrTorpor,
    /// The controller would replace a card: the rider's effects instead,
    /// for every replacement, a delayed one included (Visit from the
    /// Capuchin; spec §6.8.3).
    WouldReplace,
    /// The host was blocked, applied where the block resolves, before
    /// combat or any other effect (vehicles; ANK 20220116).
    HostBlocked,
    /// The controller would draw from their library: a draw alternative
    /// per card, while the library holds one (rules-qa 9.4).
    WouldDraw,
    /// An action at this vampire was announced, fired as the as-announced
    /// window closes, before any block (Evan Klein).
    ActionAnnouncedAtTarget,
    /// A minion in combat with this vampire left the ready region, fired
    /// with `ReadyMinionBurnedOrTorpor`, even if both left (Egidia Arrú;
    /// advanced rules §6.4.4).
    CombatOpponentLeftReady,
    /// This vampire left the ready region (burned or to torpor), fired
    /// with `ReadyMinionBurnedOrTorpor` (Bez Dunsirn).
    HostLeftReady,
    /// Its vampire enters combat (Michael Luther).
    HostEntersCombat,
    /// This vampire's political action's referendum was canceled or
    /// failed, as the action resolves (Cedrick Calhoun).
    OwnReferendumFailed,
    /// This vampire's referendum passed, as the action resolves (Juliet
    /// Parr).
    OwnReferendumPassed,
    /// Its bearer vampire is burned, read before the card burns with it
    /// (Soul Gem of Etrius).
    BearerBurned,
    /// Any referendum passed, a blood hunt included; the host read
    /// (Condemnation: Mute [DAI]).
    AnyReferendumPassed,
    /// This vampire hunted successfully: blood was gained (Adisa; spec
    /// §3.7.2.1).
    SuccessfulHunt,
    /// Any vampire hunted successfully, any card in play's (Hunger Moon;
    /// LSJ 20050720-2).
    VampireHuntsSuccessfully,
    /// Another Gehenna event was played (Wormwood, Fueled by Heart's
    /// Blood).
    GehennaPlayed,
    /// The host blocked, before block resolution; conditions read on the
    /// acting minion and the action (Rebel).
    HostBlocks,
    /// The host announces an action (Slaughtering the Herd [DOM]).
    HostAnnouncesAction,
    /// The controller's prey is ousted (Khabar: Glory).
    PreyOusted,
    /// This ally is burned: where its card goes is replaced, still burned
    /// (Saatet-ta; ANK 20200813), not a discard (RTR 20010711).
    SelfBurned,
    /// A minion with a contract choosing a vampire of the controller's is
    /// about to leave the ready region; optional, the card unlocked (The
    /// Black Throne).
    ContractHostLeaves,
    /// Each master phase, ordered among the phase's others, a copy played
    /// in it included (Brujah Debate; `Engine::master_dues`).
    MasterPhaseStart,
    /// A vampire in combat with one of `clan` of the controller's left the
    /// ready region (Dead Pool).
    CombatOpponentOfOwnClanLeft(&'static str),
    /// A minion opposing an Anarch in combat left the ready region; that
    /// Anarch's controller acts, whoever controls this card (Flames of
    /// Insurrection).
    CombatOpponentOfAnarchLeft,
    /// A non-Camarilla vampire of the controller's sent an opposing vampire
    /// to torpor in combat (The Path of Lilith).
    OwnNonCamarillaSendsToTorpor,
    /// A vampire from the controller's uncontrolled region entered play
    /// (Twilight Camp).
    OwnVampireInfluenced,
    /// A combat of another of the controller's vampires ends (Marie-Pierre).
    OwnClanCombatEnded,
    /// A combat of the controller's Anarch ends (Haven Hunting).
    OwnAnarchCombatEnded,
    /// A vampire its controller influences out enters play (Alvusia: of
    /// some clans, `Effect::AddCounterForEnteringClan`).
    OwnVampireEntersInInfluence,
    /// The controller's vampire successfully bled (Alamut).
    OwnBleedSuccessful,
    /// The controller's bleed is over (resolved, blocked or failed), before
    /// its after-resolution window, read on the acting minion (Forward
    /// Momentum).
    OwnBleedEnds,
    /// A zombie ally or retainer of the controller's is burned (Cursed
    /// Abattoir).
    OwnZombieBurned,
    /// A Methuselah who did not hold the Edge gets it, read for them (Form
    /// of Corruption, `RiderScope::Prey`).
    GainsEdgeAnew,
    /// The minion that played this card (`CardInPlay::by`) leaves the
    /// ready region (Slaughtering the Herd [DOM]).
    ByLeavesReady,
    /// An Anarch arrives under the controller's control, or one of theirs
    /// becomes Anarch (Hackerspace).
    OwnAnarchArrives,
    /// The host is about to bleed the remembered Methuselah for 1 or more,
    /// after every modifier and reaction (Spying Mission [OBF]; LSJ
    /// 19980105), each such card at once (ANK 20200609).
    HostAboutToBleedRemembered,
    /// Any political action's referendum passed, read on a ready vampire
    /// after all its effects (Lutz von Hohenzollern).
    PoliticalReferendumPassed,
    /// The controller's minion phase ended, read on their vampires in play,
    /// torpid ones included (Tupdog).
    MinionPhaseEnd,
    /// The host imbued goes to the incapacitated region (Illuminate's burn:
    /// "if this imbued leaves the ready region").
    HostIncapacitated,
    /// The action under way ends, its combats over (Surge's counters).
    ActionEnds,
    /// The controller's prey lost pool, any way, on neither's turn
    /// (Conniver; `Engine::settle_pool_losses`).
    PreyLosesPool,
    /// The bearer's successful action, as it ends, a fizzled one included
    /// (Journal of Hrorsh).
    HostActionSuccessful,
    /// Any Methuselah put a master location in play (Joseph DiGiaccomo).
    MasterLocationEntersPlay,
    /// The controller's master phase ends (Winchester Mansion).
    MasterPhaseEnd,
    /// The controller was successfully bled, for 1 or more after redirects
    /// (rules-qa 24.4), read on their vampires as the bleed resolves
    /// (Keller Thiel).
    BledSuccessfully,
    /// The bearer successfully rescued a vampire of this card's controller
    /// from torpor (Minor Boon).
    HostRescuesYours,
    /// Any Methuselah's unique minion in play was burned (Khazar's Diary).
    UniqueMinionBurned,
    /// The vampire attempts to block, its toll paid (Arnulf Jormungandrsson;
    /// `Engine::pay_block_toll`).
    HostAttemptsBlock,
    /// Any Methuselah played an investment card, canceled or not (Swiss
    /// Cut; `Label::Investment`).
    InvestmentPlayed,
    /// An ally or retainer of the label entered play, any Methuselah's,
    /// read on every vampire in play (Paolo Sardenzo; `Engine::enter_play`).
    AllyOrRetainerEntersPlay(crate::library::Label),
    /// The host is about to be burned or sent to torpor, still where it was
    /// (Political Struggle; `Engine::host_burned_or_to_torpor`).
    HostBurnedOrToTorpor,
    /// As `HostActionSuccessful`, a directed action only (Blood of the
    /// Sabbat).
    HostDirectedActionSuccessful,
    /// A Methuselah lost the Edge (`Engine::lose_edge`), read on every
    /// vampire in play, `RiderScope` against the active Methuselah
    /// (Sennadurek).
    MethuselahLosesEdge,
    /// Any Methuselah's minion is blocked, with the "if blocked" effects
    /// (`Engine::host_blocked_riders`; Dr. Marisa Fletcher, CDC).
    VampireBlocked,
    /// The minion that played this card (`CardInPlay::by`) enters combat
    /// (Consignment to Duat).
    ByEntersCombat,
    /// A combat its host was in ended (Mind of a Killer).
    HostCombatEnded,
    /// Its controller, in their master phase, played a master Discipline
    /// card (a master phase action) that went on this vampire (Basir): a
    /// trifle's too; never a card another card puts (Codex of the Damned,
    /// The Becoming) nor one canceled.
    MasterDisciplineOnHostByMpa,
    /// A minion opposing the bearer in combat dodged or ended the combat as
    /// a strike, the strike resolved (Creep Show; `Engine::resolve_strikes`).
    CombatOpponentEvades,
    /// A referendum its bearer called passed, after all its effects (Guru;
    /// LSJ 20090115-2; `own_referendum_failed_riders`).
    OwnReferendumPassedAfterEffects,
    /// Any minion was burned from play, `RiderScope` read against its
    /// controller (Path of Death and the Soul; `Engine::burn_minion_now`).
    MinionBurned,
    /// The vampire becomes the effective holder of this title: gained
    /// uncontested, or its contest resolved to it (Damaskenos; rules-qa
    /// 76.3; `Engine::title_became_effective`).
    HostGainsTitle(crate::crypt::Title),
    /// The vampire becomes the effective holder of a title of this class,
    /// holding none of it just before (Sela G2: LSJ 20031117;
    /// `Engine::title_became_effective`).
    HostBecomesTitled(TitleClass),
    /// The active Methuselah gained pool in their master phase, once that
    /// phase; `RiderScope` read against them (The Realm of the Black Sun;
    /// `Engine::settle_master_pool_gain`).
    PreyGainsPoolInMasterPhase,
    /// Any referendum held and failed, a forced fail too, never one
    /// canceled (merged Enzo Giovanni; the tally in `referendum_advance_now`).
    AnyReferendumFailed,
    /// A minion in combat with this one was burned (not replaced): a
    /// vampire's printed rider fires as it burns, even if this one left in
    /// the same event (Aziz, Unre; advanced rules §6.4.4;
    /// `burned_in_combat_gift`); a card's rider on the bearer, the bearer
    /// still ready (Amam the Devourer; `Engine::leave_riders`).
    CombatOpponentBurned,
    /// The bearer's action is announced, as the as-announced window closes
    /// (Alternate Personality; Evan Klein's moment, rules-qa 16.6).
    HostActionAnnounced,
    /// The host leaves torpor, by any means (Mummify; `Engine::leave_torpor`).
    HostLeavesTorpor,
    /// The active Methuselah's minion phase begins, after the master phase's
    /// end riders (Faithful Servant; `Engine::minion_phase_start_riders`).
    MinionPhaseStart,
}

/// Whose turn a phase rider fires on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum RiderScope {
    /// Every Methuselah's (Anarch Revolt).
    Every,
    /// The controller's only (Creeping Sabotage).
    Controller,
    /// Every other Methuselah's (Smiling Jack).
    Others,
    /// The controller's prey's (The Gate of Acheron).
    Prey,
    /// The controller's predator's and prey's (Arcanum Chapterhouse,
    /// Alexandria).
    PredatorOrPrey,
}

/// A mandatory effect of a card in play, fired at its hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct Rider {
    pub hook: Hook,
    pub scope: RiderScope,
    /// Host predicates read when the rider is collected and again when it
    /// resolves (Fame); an unmet rider is not pending.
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
    /// Whether this hook's rider requirements are read in the action's
    /// context (`holds`), else on the card and host
    /// (`GameState::rider_holds`) or the vampire (`holds_for_host`).
    /// `printed`: a vampire's riders.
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
    /// Steely Tenacity.
    Always,
    /// "If this minion is still ready when you would draw to replace this
    /// card" (Roll): the minion that played it, read then
    /// (`Seat::retake_by`).
    IfMinionReady,
}

/// When a "do not replace until" card is replaced: the first moment the
/// condition is met, ahead of any other effect (spec §1.9.2); a canceled
/// card at once (§1.9.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Until {
    /// "Until your next unlock phase": before cards unlock.
    NextUnlockPhase,
    /// "Until your next discard phase": as the phase begins.
    NextDiscardPhase,
    /// "Until after this action", at its end (Elder Intervention).
    EndOfAction,
    /// "Until after combat" (Lam Into): as the combat ends.
    AfterCombat,
    /// "Until a Methuselah is ousted" (Absimiliard's Army).
    MethuselahOusted,
    /// "Until a vampire commits diablerie".
    Diablerie,
    /// "As long as this card is in play": as it leaves play.
    LeavesPlay,
    /// "Until a titled vampire goes to torpor" (The New Inquisition).
    TitledToTorpor,
    /// "Until a vampire successfully hunts" (Restricted Vitae).
    SuccessfulHunt,
    /// "Until a vampire moves from torpor to the ready region" (Torpid
    /// Blood).
    LeavesTorpor,
    /// "Until a vampire becomes a liaison" (Rise of the Nephtali).
    Liaison,
    /// "Until your prey is ousted" (The Rising).
    PreyOusted,
    /// "Until after the current turn" (Sonar): as the turn ends.
    EndOfTurn,
    /// "Until your influence phase" (Lupine Assault): as it begins.
    InfluencePhase,
}

impl Until {
    /// The release moment of a card held by this clause; `LeavesPlay`
    /// waits on the card itself (`Seat::held_in_play`).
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

/// The city Vlad Tepes names playing Anarch Secession as a prince of a
/// made-up city (PIB 20150306): no crypt card is its prince.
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
    /// Out-of-turn master card (rulebook "Out-of-turn"; rules-qa 3.3).
    pub out_of_turn: bool,
    /// "Do not replace until …" (Old Friends, Mirror Walk).
    pub delayed_replacement: Option<Until>,
    /// Playable modes (from hand).
    pub modes: &'static [ModeDef],
    /// In-play abilities (the host's, or a granted action's).
    pub abilities: &'static [ModeDef],
    /// Riders of the card in play: mandatory effects fired at a hook.
    pub riders: &'static [Rider],
    /// A clan's blood cost reduction (Mental Maze).
    pub cheaper_for: Option<(&'static str, u8)>,
    /// The printed line (`LIBRARY` mode) of each mode, where the definition
    /// splits a printed choice; empty: the same index.
    pub lines: &'static [u8],
    /// "If you would replace this card, instead you can take this card from
    /// your ash heap" (`Seat::retakes`).
    pub retake_from_ash: Option<Retake>,
    /// "When drawing to replace this card, you may take … from your
    /// research area instead" (Development; `Interrupt::ReplaceFromResearch`).
    pub replace_from_research: bool,
    /// X counted from the state, beside the mode's terms (`terms_x`).
    pub x_counts: Option<XCount>,
}

/// An X a card counts from the state as its cost is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum XCount {
    /// The copies of the card in its player's ash heap (Sibyl's Tongue).
    CopiesInOwnAsh,
}

/// Whom a vampire's printed modifier applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum PrintedTo {
    /// The vampire itself.
    Itself,
    /// The minion opposing it.
    Opponent,
    /// The other minions its controller controls.
    OthersControlled,
    /// Every other minion, any Methuselah's (Mary Anne Blaire).
    Others,
}

/// A kind of counter printed text puts on a minion (`Minion::counters`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum MinionCounter {
    /// Aziz, Dammar of Istanbul: +1 vote each.
    Status,
    /// Tegyrius, Vizier (G2): a Banu Haqim with any is considered Camarilla.
    Allegiance,
    /// Theron: as many as its capacity, the vampire is a Malkavian.
    Derangement,
    /// Unre, Keeper of Golgotha: +1 intercept each.
    Trap,
    /// Byzar (`Stat::TorporInsteadOfBurn`).
    Burn,
    /// Gwen Brand.
    Founder,
    /// Nahir, Kanimana Belghazi: +1 hand size each to its controller.
    Research,
    /// Makarios: cannot block him; burn one as an action.
    Seduction,
}

/// How many times a printed modifier counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Per {
    One,
    /// The Gehenna cards in play (Beckett advanced, Emergency Powers).
    GehennaInPlay,
    /// Per unique equipment on it (uncontested).
    UniqueEquipmentOn,
    /// Per ready titled vampire of other Methuselahs (Gerald Windham).
    ReadyTitledOfOthers,
    /// Per other vampire its controller controls with a title of this class
    /// (Carter Vanderweyden: each other primogen).
    OtherOwnTitled(TitleClass),
    /// Per titled vampire of the target Methuselah (Appolonius, advanced).
    TitledOfTarget,
    /// Per location its controller controls, uncontested (Guillaume
    /// Giovanni; LSJ 20080107).
    LocationsControlled,
    /// Per card of the holding on it (Luanda Magere: "each Orun he has").
    Held(Holding),
    /// Per ready unique infernal vampire its controller controls, itself
    /// included (Xeper, Sultan of Lepers).
    OwnReadyUniqueInfernal,
    /// Per unique hunting ground in play, any Methuselah's, uncontested
    /// (Santaleous).
    UniqueHuntingGroundsInPlay,
    /// Per diablerie it committed (Mugur Sabau; `Minion::diableries`).
    Diableries,
    /// Per ready vampire of the target Methuselah with capacity above n,
    /// read live (Servius Marius Pustula).
    TargetReadyVampiresCapacityAbove(u8),
    /// Per ready titled vampire its controller controls, itself included,
    /// the title read live (Ayo Igoli; rules-digest 3.15).
    OwnReadyTitled,
    /// Per vampire in the target Methuselah's ash heap, each copy, imbued
    /// not (Yong-Sun, Harmonist).
    VampiresInTargetAsh,
    /// Per counter of this kind on it (`Minion::counters`: Aziz, Unre, Nahir).
    Counters(MinionCounter),
}

/// A vampire's printed modifier, read live (`GameState::printed_mod`) while
/// it is in play, torpor included (LSJ 20011022), not while contested.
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

/// Plays cards requiring a clan as if of it (Abraham Mellon); with
/// `methuselah`, its Methuselah's cards too (Lady Scarlett Churchill).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct PlaysAs {
    /// The clans it plays as (Lisandro Giovanni: two).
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

/// Behavior of a vampire's printed text (`crypt.rs` stays the generated
/// printed data: sect, title, disciplines).
#[derive(Debug)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct VampireDef {
    /// Printed name; matched against `crypt::CRYPT`.
    pub name: &'static str,
    /// The advanced card of the name (`CryptCard::adv`).
    pub adv: bool,
    /// The group, when versions share the name (Theo Bell G2, G6); `None`
    /// matches any. A merged definition's: its base card's.
    pub group: Option<u8>,
    pub printed: &'static [Printed],
    /// Printed abilities; the actor `Host` is the vampire.
    pub abilities: &'static [ModeDef],
    /// Printed mandatory effects; host predicates read on the vampire.
    pub riders: &'static [Rider],
    /// The clan it plays cards requiring as if it were of it.
    pub plays_as: Option<PlaysAs>,
    /// The allies of this label it recruits as if it met their
    /// requirements, clan, sect and title (Winterlich's changelings,
    /// Petaniqua's werewolves).
    pub recruits_as_if: Option<crate::library::Label>,
    /// The printed text not implemented yet, if any (rules-qa 13.1).
    pub incomplete: Option<&'static str>,
    /// "+1 level of" these Disciplines (merged Helena).
    pub levels: &'static [&'static str],
    /// "While …, she gets [ANI][AUS]…": superior while it holds (Gwen
    /// Brand).
    pub superior_while: Option<SuperiorWhile>,
    /// Cards of these names cost every Methuselah 1 more pool while it is
    /// ready (Tarautas).
    pub pool_surcharge: &'static [&'static str],
    /// "Any vampire you control may play cards that require <d> at the
    /// basic level, with the cost increased by n blood" (Phagian): read by
    /// a scan of the controller's vampires (`GameState::grant_payers`).
    pub lends_basic: Option<LendsBasic>,
    /// "May burn n additional blood to play an action card that requires an
    /// <class>" (Matteus): a requirement naming one of these titles met,
    /// the blood burned as the card is played (`Engine::title_grant`).
    pub plays_as_title: Option<PlaysAsTitle>,
    /// The printed traits a merged definition's vampire loses as it merges
    /// ("becomes non-infernal and non-Red List", Valerius Maior).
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

/// Action cards requiring one of these titles played as if, for `blood`
/// more (`VampireDef::plays_as_title`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct PlaysAsTitle {
    pub classes: &'static [TitleClass],
    pub blood: u8,
}

/// A bit per `Stat`.
pub type StatSet = [u64; 4];

/// The Disciplines the Great Beast may take (rulebook "Disciplines"),
/// superior.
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
    /// The card's copy (`copies`), out of every zone while it is played.
    pub copy: crate::copies::Untracked<crate::copies::CopyId>,
    pub mode: u8,
    /// The minion playing the card (modifiers, reactions, action cards).
    pub actor: Option<MinionId>,
    pub target: Target,
    pub x: u8,
    /// The card in play chosen by `Terms::BurnNamedInPlay`.
    pub burn: Option<CardId>,
    /// A card in hand and the mode it is used with, named by the terms
    /// (`Terms::EmployFromHand`).
    pub named: Option<(u16, u8)>,
    /// A vampire the card chooses as it is played (`Terms::OwnOfClan`:
    /// Priority Contract, Toreador Grand Ball).
    pub chosen: Option<MinionId>,
    /// A card in play it chooses as it is played (`Terms::OwnContestedCard`).
    pub chosen_card: Option<crate::state::CardId>,
    /// A card in a Methuselah's ash heap named as the card is played
    /// (`Terms::AnyAshAlly`, Psychophagia); the card `u16::MAX` while only
    /// the ash heap is chosen. Also the seat whose uncontrolled region
    /// Undue Influence [chi] chose (`Terms::UncontrolledSourceAny`).
    pub ash: Option<(SeatId, u16)>,
    /// `ash` names a crypt card among library ones (Pressing Flesh's
    /// imbued).
    pub ash_crypt: bool,
    /// The cost reductions announced with the card: the source in play and
    /// the amount (The Line, The Shard, Ravnos Carnival, Ravnos Cache).
    pub discounts: [Option<(CardId, u8)>; 3],
    /// The vampire whose blood pays 1 of the card's cost, announced with the
    /// reductions (Regina Blake).
    pub blood_payer: Option<MinionId>,
    /// The card in play the card was played from, not the hand (Fleshforge
    /// Chamber): it is not replaced.
    pub from: Option<CardId>,
    /// Nergal's once-each-turn blood off, chosen for this card (rules-qa
    /// 60.7).
    pub once_off: bool,
    /// The library cards named as the card is played: of the ash heap
    /// (Sudario Refraction's three; LSJ 20050422), any name (Precision).
    pub ash_names: [Option<u16>; 8],
    /// The Blood Brothers chosen by `Terms::CirclePicks`, in order.
    pub picks: [Option<MinionId>; 8],
    /// The points allocated to each of `picks`, by slot
    /// (`Terms::XPointsAmongMinions`).
    pub points: [u8; 8],
    /// The uncontrolled vampires named by `Terms::CommandPicks`, by slot
    /// and card.
    pub commanded: [Option<(u8, u16)>; 8],
    /// The Discipline chosen as the card is played
    /// (`Terms::SuperiorDiscipline`).
    pub discipline: Option<&'static str>,
    /// The vampire locked to take pool off the card (Jack:
    /// `Stat::LockForLocationDiscount`), announced with it.
    pub locker: Option<MinionId>,
    /// The ready vampire taking 1 blood or pool off the card once each
    /// turn (Baldesar Rossellini: `Stat::SeatCostOffOncePerTurn`),
    /// announced with it.
    pub reducer: Option<MinionId>,
    /// The vampire whose text buys +1 master phase action for 1 pool with
    /// this out-of-turn master (Synesios: `Stat::PoolForNextMasterAction`),
    /// announced with it.
    pub action_buyer: Option<MinionId>,
    /// Played as a prince by burning a card for it (Will of the Council):
    /// the requirement met for this play, to its resolution.
    pub as_prince: bool,
    /// The in-play political action named by `Terms::NamedReferendum`.
    pub named_ability: Option<(AbilitySource, u8)>,
    /// The vampire locked to pay the location's pool cost with its blood
    /// instead (Zelios: `Stat::LockPaysLocationPoolWithBlood`), announced
    /// with it.
    pub blood_locker: Option<MinionId>,
    /// Where this play's requirements met once start in its vampire's
    /// `Minion::met_once` (Vidal Jarbeaux: `Engine::spend_once_keys`), and
    /// that vampire while its player chooses which alternative of the next
    /// one it meets.
    pub met_from: Option<u16>,
    pub meeting: Option<MinionId>,
    /// Its player choosing which card pays the Discipline its vampire lacks
    /// (`Engine::grant_payers`: two Infernal Familiars, a Familiar and an
    /// Amulet of Temporal Perception, Phagian).
    pub paying: bool,
    /// Its player choosing whether its vampire pays for a title it meets
    /// otherwise (Matteus; `Engine::title_grant`).
    pub titling: bool,
    /// The clan chosen as the card is played (`Terms::ChooseYoungerClan`).
    pub clan: Option<&'static str>,
    /// The frenzy toll paid in pool, its player's choice (Lord Aaron Wesley
    /// Wilkshire: `Stat::FrenzyPlayedOnToll`).
    pub toll_in_pool: bool,
    /// Blood the card's cost is increased by, the Discipline its vampire
    /// lacks lent so (Phagian; `GrantPayer::Printed`).
    pub grant_surcharge: u8,
    /// Half its printed cost, rounded down, before its reductions (Kiss of
    /// Lachesis [TEM] from its player's ash heap; rules-qa 36.5, 41.13).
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
}
