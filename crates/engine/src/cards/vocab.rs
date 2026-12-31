//! Supporting card vocabulary: timing windows, actors, titles, filters, stats,
//! referendums, strikes, limits, targets, terms, and combat/card markers.

use super::{
    is_melee_weapon, lookup, meets_as_if, meets_once, regular_strike_damage, requires_imbued,
    term_filter_holds, vampire_of, weapon_damage_strike, Effect, ModeDef, Requirement,
};
use crate::combat::Range;
use crate::crypt::{Sect, Title};
use crate::decision::ActionKind;
use crate::ids::{MinionId, SeatId};
use crate::library::{CardType, LIBRARY};
use crate::state::{CardId, GameState};

/// Play windows: `data/window-matrix-reviewed.csv` names plus in-play ability
/// hooks (`UnlockPhaseAny`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Window {
    MasterPhase,
    CardAsPlayed,
    DiscardPhase,
    ActionDeclare,
    ActionDeclarePolitical,
    ActionDeclareEquip,
    /// Imbued action to gain a power (rulebook "Appendix: Imbued Rules" 3).
    ActionDeclarePower,
    /// Active seat's unlock phase: conviction played on their imbued from hand
    /// or ash (rulebook "Appendix: Imbued Rules" 2).
    UnlockConviction,
    ActionDeclareRecruit,
    ActionDeclareEmploy,
    ActionAsAnnounced,
    /// As action is announced, for non-acting
    /// seats after acting's effects (LSJ 20081105).
    ReactionAsAnnounced,
    ActionDuring,
    ActionStealthIntercept,
    ActionBlockAttempt,
    ActionBlocked,
    ActionBlocksDeclined,
    ActionWouldBeSuccessful,
    ActionAfterResolution,
    /// After a diablerie, before its blood hunt (ANK 20201228).
    ActionAfterDiablerie,
    /// Before a queued combat with the acting vampire (LSJ 19991025).
    ActionQueuedCombat,
    ReactionDuringAction,
    ReactionUnlock,
    ReactionUnlockAttempt,
    Wake,
    Referendum,
    CombatBeforeRange,
    CombatDetermineRange,
    CombatBeforeStrikes,
    CombatStrikeDeclaration,
    CombatAdditionalStrike,
    CombatDamagePrevention,
    /// After preventions, damage about to send the opposing vampire to torpor.
    CombatGoingToTorpor,
    CombatPress,
    CombatEndOfRound,
    CombatWouldEnd,
    CombatUntimed,
    /// Both strikes chosen, before resolution,
    /// triggered by opposing strike (LSJ 19990217).
    CombatBeforeResolution,
    /// First strike announced, before second is
    /// chosen (`Step::BetweenStrikes`; LSJ 19990217).
    CombatStrikeAnnounced,
    /// Seat at <=0 pool, before the oust applies.
    Ousting,
    /// Minion control about to change, for its controller (`crate::control`).
    ControlAboutToChange,
    /// Passed blood hunt about to burn vampire,
    /// for other seats (`crate::control`).
    BloodHuntWouldBurn,
    /// Ready titled vampire about to burn or enter torpor
    /// (`Interrupt::ReadyTitledLeft`).
    ReadyTitledLeft,
    UnlockPhaseAny,
    UnlockPhaseOwn,
    /// Active seat's discard phase, spending
    /// a DPA (no "during", not once/phase).
    DiscardPhaseAction,
    InfluencePhaseOwn,
    /// Controller's influence phase, spending transfers (no "during").
    Transfers,
    /// Any decision point where controller holds impulse (ANK 20200616), except
    /// as-played (rules-qa 2.4).
    AnyImpulse,
    /// Another seat's minion phase as they
    /// declare its end (rules-qa 7.9, 49.6).
    OthersMinionPhaseEnd,
    /// Another seat's discard phase, once per copy (rules-qa 6.6).
    OthersDiscardPhase,
    /// Another seat's influence phase, in the
    /// rotation closing it (ANK 20240118).
    OthersInfluencePhase,
    /// Vampire about to go to torpor, for other seats (`crate::control`).
    GoingToTorpor,
    /// Active seat's influence phase after moving a vampire to ready.
    InfluencedOut,
    /// Block attempt about to succeed, before lock or "if blocked" effects
    /// (`Interrupt::BlockWouldSucceed`).
    BlockWouldSucceed,
    /// Ally about to burn in combat, for any seat (`crate::control`).
    AllyWouldBurnInCombat,
    /// Vampire about to burn (except blood
    /// hunt), controller replaces (`BurnWait`).
    VampireWouldBurn,
    /// Minion about to burn (except diablerie/blood hunt), any seat replaces
    /// (`BurnWait`; LSJ 20070417).
    MinionWouldBurn,
    /// After preventions, hand or melee weapon strike damage about to land
    /// (`Step::DamageLanding`).
    CombatDamageLanding,
}

impl Window {
    /// A phase window: an ability here is
    /// once per phase per copy (rules-qa 6.6).
    pub fn is_phase(self) -> bool {
        matches!(
            self,
            Window::MasterPhase
                | Window::UnlockPhaseAny
                | Window::UnlockPhaseOwn
                | Window::InfluencePhaseOwn
                | Window::DiscardPhase
                | Window::OthersDiscardPhase
                | Window::OthersInfluencePhase
        )
    }
}

impl Window {
    /// A combat window; every window listed, a new one placed as added.
    pub fn is_combat(self) -> bool {
        use Window::*;
        match self {
            CombatBeforeRange
            | CombatDetermineRange
            | CombatBeforeStrikes
            | CombatStrikeDeclaration
            | CombatAdditionalStrike
            | CombatDamagePrevention
            | CombatGoingToTorpor
            | CombatPress
            | CombatEndOfRound
            | CombatWouldEnd
            | CombatUntimed
            | CombatBeforeResolution
            | CombatStrikeAnnounced
            | CombatDamageLanding => true,
            MasterPhase
            | CardAsPlayed
            | DiscardPhase
            | ActionDeclare
            | ActionDeclarePolitical
            | ActionDeclareEquip
            | ActionDeclarePower
            | UnlockConviction
            | ActionDeclareRecruit
            | ActionDeclareEmploy
            | ActionAsAnnounced
            | ReactionAsAnnounced
            | ActionDuring
            | ActionStealthIntercept
            | ActionBlockAttempt
            | ActionBlocked
            | ActionBlocksDeclined
            | ActionWouldBeSuccessful
            | ActionAfterResolution
            | ActionAfterDiablerie
            | ActionQueuedCombat
            | ReactionDuringAction
            | ReactionUnlock
            | ReactionUnlockAttempt
            | Wake
            | Referendum
            | Ousting
            | ControlAboutToChange
            | BloodHuntWouldBurn
            | ReadyTitledLeft
            | UnlockPhaseAny
            | UnlockPhaseOwn
            | DiscardPhaseAction
            | InfluencePhaseOwn
            | Transfers
            | AnyImpulse
            | OthersMinionPhaseEnd
            | OthersDiscardPhase
            | OthersInfluencePhase
            | GoingToTorpor
            | InfluencedOut
            | BlockWouldSucceed
            | AllyWouldBurnInCombat
            | VampireWouldBurn
            | MinionWouldBurn => false,
        }
    }

    pub fn from_name(name: &str) -> Option<Window> {
        use Window::*;
        Some(match name {
            "MASTER_PHASE" => MasterPhase,
            "CARD_AS_PLAYED" => CardAsPlayed,
            "DISCARD_PHASE" => DiscardPhase,
            "ACTION_DECLARE" => ActionDeclare,
            "ACTION_DECLARE_POLITICAL" => ActionDeclarePolitical,
            "ACTION_DECLARE_EQUIP" => ActionDeclareEquip,
            "ACTION_DECLARE_POWER" => ActionDeclarePower,
            "UNLOCK_CONVICTION" => UnlockConviction,
            "ACTION_DECLARE_RECRUIT" => ActionDeclareRecruit,
            "ACTION_DECLARE_EMPLOY" => ActionDeclareEmploy,
            "ACTION_AS_ANNOUNCED" => ActionAsAnnounced,
            "REACTION_AS_ANNOUNCED" => ReactionAsAnnounced,
            "CONTROL_ABOUT_TO_CHANGE" => ControlAboutToChange,
            "BLOOD_HUNT_WOULD_BURN" => BloodHuntWouldBurn,
            "UNLOCK_PHASE_ANY" => UnlockPhaseAny,
            "ACTION_DURING" => ActionDuring,
            "ACTION_STEALTH_INTERCEPT" => ActionStealthIntercept,
            "ACTION_BLOCK_ATTEMPT" => ActionBlockAttempt,
            "ACTION_BLOCKED" => ActionBlocked,
            "ACTION_BLOCKS_DECLINED" => ActionBlocksDeclined,
            "ACTION_WOULD_BE_SUCCESSFUL" => ActionWouldBeSuccessful,
            "ACTION_AFTER_RESOLUTION" => ActionAfterResolution,
            "ACTION_AFTER_DIABLERIE" => ActionAfterDiablerie,
            "ACTION_QUEUED_COMBAT" => ActionQueuedCombat,
            "REACTION_DURING_ACTION" => ReactionDuringAction,
            "REACTION_UNLOCK" => ReactionUnlock,
            "REACTION_UNLOCK_ATTEMPT" => ReactionUnlockAttempt,
            "WAKE" => Wake,
            "REFERENDUM" => Referendum,
            "COMBAT_BEFORE_RANGE" => CombatBeforeRange,
            "COMBAT_DETERMINE_RANGE" => CombatDetermineRange,
            "COMBAT_BEFORE_STRIKES" => CombatBeforeStrikes,
            "COMBAT_STRIKE_DECLARATION" => CombatStrikeDeclaration,
            "COMBAT_ADDITIONAL_STRIKE" => CombatAdditionalStrike,
            "COMBAT_DAMAGE_PREVENTION" => CombatDamagePrevention,
            "COMBAT_GOING_TO_TORPOR" => CombatGoingToTorpor,
            "COMBAT_DAMAGE_LANDING" => CombatDamageLanding,
            "COMBAT_PRESS" => CombatPress,
            "COMBAT_END_OF_ROUND" => CombatEndOfRound,
            "COMBAT_WOULD_END" => CombatWouldEnd,
            "COMBAT_UNTIMED" => CombatUntimed,
            "COMBAT_BEFORE_RESOLUTION" => CombatBeforeResolution,
            "COMBAT_STRIKE_ANNOUNCED" => CombatStrikeAnnounced,
            "OUSTING" => Ousting,
            "READY_TITLED_LEFT" => ReadyTitledLeft,
            "GOING_TO_TORPOR" => GoingToTorpor,
            "ANY_IMPULSE" => AnyImpulse,
            "INFLUENCED_OUT" => InfluencedOut,
            "INFLUENCE_PHASE_OWN" => InfluencePhaseOwn,
            "BLOCK_WOULD_SUCCEED" => BlockWouldSucceed,
            "ALLY_WOULD_BURN_IN_COMBAT" => AllyWouldBurnInCombat,
            "VAMPIRE_WOULD_BURN" => VampireWouldBurn,
            "MINION_WOULD_BURN" => MinionWouldBurn,
            _ => return None,
        })
    }
}

/// Who may use a mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Actor {
    Methuselah,
    ActingMinion,
    /// Ready unlocked minion of another seat
    /// (locked too with wake or `LockedActor`).
    ReactingMinion,
    /// Ready unlocked minion of active seat acting with this card.
    ActingCandidate,
    Host,
    /// Card controller (no minion); ability picks a `target`.
    Controller,
    ControllersPrey,
    /// Player's minion in combat (end-of-round
    /// allows minions being burned/torpored).
    Combatant,
    /// Ability's host (even in torpor/out of
    /// combat) acting for controller's combatant.
    ForOwnCombatant,
    ActingOrReactingMinion,
    /// Another ready minion of acting seat, locked or not (LSJ 19990425).
    OtherOwnMinion,
    /// Ready minion out of combat, acting for
    /// another of its controller's combatants.
    OwnOutOfCombat,
    /// Controller of the card's chosen vampire, in play (ANK 20200130-2).
    ChosenController,
    /// Master played for a ready unlocked own
    /// minion (meets requirements, pays costs).
    MasterForMinion,
    AnyReadyVampire,
    /// Minion in combat with the card's bearer; card is the target.
    OpposingCombatant,
    /// Unlocked vampire out of combat, any seat's (ANK 20181101, LSJ 20020416).
    UnlockedOutOfCombat,
    /// Host out of combat acting in any seat's combat (spec §2.1.1).
    HostOutOfCombat,
    /// Host in or out of combat acting in any
    /// seat's combat (with others' prevention).
    HostAnyCombat,
    HostControllersPrey,
    HostControllersPredator,
    /// Ready unlocked minion of another seat than host's controller.
    OtherMethuselahsMinion,
    /// Ready unlocked minion of any seat (acting for host).
    AnyMethuselahsMinion,
    /// Vampire of another seat than host's
    /// controller, incl. torpor, outside own action.
    OtherMethuselahsVampire,
    /// Any seat's vampire out of combat, incl.
    /// locked/torpor (ANK 20181101, LSJ 20020416).
    OutOfCombatVampire,
    /// Seat bled by host as bleed resolved after redirects.
    BledMethuselah,
    /// Any seat's vampire, incl. torpor, outside own action.
    AnyMethuselahsVampire,
    /// Vampire whose burn waits on its controller
    /// (`BurnWait`, incl. torpor; D18).
    BurningVampire,
    /// Vampire a passed blood hunt would burn (ANK 20170531).
    HuntedVampire,
    /// Any seat except host's controller (no minion).
    OtherMethuselahOfHost,
    /// Any seat's minion out of combat, incl. locked/torpor (ANK 20181101).
    OutOfCombatMinion,
}

/// The city titles: prince, baron and archbishop (rules-qa 112.21).
pub const CITY_TITLES: &[TitleClass] = &[
    TitleClass::Prince,
    TitleClass::Baron,
    TitleClass::Archbishop,
];

/// Which titles a clan-wide modifier reaches (`Modifier::ClanStat`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Titled {
    Any,
    Titled,
    Untitled,
    /// Effective title of one of these classes.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
    )]
    In(&'static [TitleClass]),
}

impl Titled {
    pub fn reaches(self, t: crate::crypt::Title) -> bool {
        match self {
            Titled::Any => true,
            Titled::Titled => t != crate::crypt::Title::None,
            Titled::Untitled => t == crate::crypt::Title::None,
            Titled::In(cs) => cs.iter().any(|c| c.matches(t)),
        }
    }
}

// Hashed as the `Option<bool>` it replaced: the fuzz goldens' hashes kept.
impl std::hash::Hash for Titled {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        match self {
            Titled::Any => None::<bool>.hash(h),
            Titled::Titled => Some(true).hash(h),
            Titled::Untitled => Some(false).hash(h),
            Titled::In(cs) => {
                2u8.hash(h);
                cs.hash(h);
            }
        }
    }
}

/// A class of printed title, for title requirements.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum TitleClass {
    Any,
    Primogen,
    Prince,
    Baron,
    Justicar,
    InnerCircle,
    Archbishop,
    Bishop,
    Priscus,
    Cardinal,
    Regent,
    Magaji,
}

impl TitleClass {
    pub fn matches(self, t: Title) -> bool {
        match (self, t) {
            (_, Title::None) => false,
            (TitleClass::Any, _) => true,
            (TitleClass::Primogen, Title::Primogen) => true,
            (TitleClass::Prince, Title::Prince(_)) => true,
            (TitleClass::Baron, Title::Baron(_)) => true,
            (TitleClass::Justicar, Title::Justicar(_)) => true,
            (TitleClass::InnerCircle, Title::InnerCircle(_)) => true,
            (TitleClass::Archbishop, Title::Archbishop(_)) => true,
            (TitleClass::Bishop, Title::Bishop) => true,
            (TitleClass::Priscus, Title::Priscus) => true,
            (TitleClass::Cardinal, Title::Cardinal) => true,
            (TitleClass::Regent, Title::Regent) => true,
            (TitleClass::Magaji, Title::Magaji) => true,
            _ => false,
        }
    }
}

/// The Methuselah a Hold is given to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Recipient {
    Target,
    ActingController,
    Active,
}

/// An ammo card's effect on a gun for the rest of a combat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Ammo {
    /// Once each round, striking with it, an optional additional strike
    /// (limited), only with it.
    CaselessRounds,
    /// +`close` damage at close, +`long` at long (negative: less) each strike.
    DamageByRange { close: i8, long: i8 },
    /// +n aggravated damage each strike; gun burns
    /// once strike resolves (LSJ 20030419-2).
    AggravatedDamage { n: u8 },
}

/// What a minion may hold only one of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Holding {
    Label(crate::library::Label),
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    Named(crate::StaticStr),
    MeleeWeapon,
    Gun,
}

/// Permission to play cards "as a vampire" (ally, or vampire via card).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub struct AsVampire {
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    pub disciplines: crate::StaticSlice<crate::StaticStr>,
    pub capacity: u8,
    pub non_action: bool,
    pub non_ally: bool,
    /// Sect played as: Independent (rulebook "Allies") or printed sect.
    pub sect: Sect,
    pub strike_only: bool,
    pub once_per_combat: bool,
    pub combat_only: bool,
    /// Once each turn, any player's
    /// (`Minion::as_vampire_turn`; ANK 20180719-4).
    pub once_per_turn: bool,
    /// "X or Y": one Discipline for a combo card,
    /// never both (LSJ 20011217); "and/or" grants both.
    pub one_of_combo: bool,
}

// Hash `combat_only`/`once_per_turn`/`one_of_combo` only when set so fuzz state
// hashes remain unchanged (docs/hazards.md).
impl std::hash::Hash for AsVampire {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.disciplines.hash(h);
        self.capacity.hash(h);
        self.non_action.hash(h);
        self.non_ally.hash(h);
        self.sect.hash(h);
        self.strike_only.hash(h);
        self.once_per_combat.hash(h);
        if self.combat_only {
            true.hash(h);
        }
        if self.once_per_turn {
            2u8.hash(h);
        }
        if self.one_of_combo {
            3u8.hash(h);
        }
    }
}

/// When a retainer's close-range damage applies: its employer meeting `who`,
/// against the acting minion only with `vs_acting`. Hashed only when it is not
/// `ALWAYS` (a `Modifier` field, `AsVampire`'s way).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub struct RetainerWhen {
    pub who: Bearer,
    pub vs_acting: bool,
}

impl RetainerWhen {
    pub const ALWAYS: RetainerWhen = RetainerWhen {
        who: Bearer::Any,
        vs_acting: false,
    };
}

impl std::hash::Hash for RetainerWhen {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        if *self != Self::ALWAYS {
            self.who.hash(h);
            self.vs_acting.hash(h);
        }
    }
}

/// Trait printed text names the bearer by, read
/// live on the current bearer (ANK 20180719-3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Bearer {
    Any,
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    Clan(crate::StaticStr),
    Sect(Sect),
    /// Lower case at any level, upper case superior only.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    Discipline(crate::StaticStr),
    /// While it has no title, read live (LSJ 19970224).
    Untitled,
    /// Holds a title of the class, including "plays as" grants (PIB 20150306).
    Title(TitleClass),
    /// Ally only, never a vampire.
    Ally,
    /// Of the clan while holding this effective title (TOM 19960210;
    /// advanced rules §5.8.1).
    ClanTitled {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        title: crate::crypt::Title,
    },
    /// Vampire only, never an ally (LSJ 20101230; spec §5.5.4).
    Vampire,
    /// While controller's prey controls a ready vampire of one of these clans.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    PreyControlsReadyClan(crate::StaticSlice<crate::StaticStr>),
}

impl Bearer {
    pub fn is(self, st: &GameState, m: MinionId) -> bool {
        let v = &st.minions[m.index()];
        match self {
            Bearer::Any => true,
            Bearer::Clan(c) => v.clan() == Some(c),
            Bearer::Sect(s) => st.sect_of(m) == Some(s),
            Bearer::Discipline(d) => st.has_discipline(m, d),
            Bearer::Untitled => st.title_of(m) == crate::crypt::Title::None,
            Bearer::Title(class) => {
                class.matches(st.title_of(m)) || st.meets_sect_and_title_requirements(m)
            }
            Bearer::ClanTitled { clan, title } => v.clan() == Some(clan) && st.title_of(m) == title,
            Bearer::Ally => v.is_ally(),
            Bearer::Vampire => v.is_vampire(),
            Bearer::PreyControlsReadyClan(clans) => st.minions_of(st.prey(v.owner)).any(|o| {
                let o = &st.minions[o.index()];
                o.ready() && o.clan().is_some_and(|c| clans.contains(&c))
            }),
        }
    }
}

/// The cards a cost or a requirement names ("a card requiring Dominate").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum CardFilter {
    Any,
    Type(CardType),
    Discipline(&'static str),
    Labeled(CardType, crate::library::Label),
    /// Equipment without these labels; excludes locquipment (spec §1.3.1).
    EquipmentWithout(&'static [crate::library::Label]),
    /// Equipment without these labels, incl. locquipment as played
    /// (LSJ 20080114, 20080109).
    EquipmentCardWithout(&'static [crate::library::Label]),
    RequiresDiscipline,
    AllyOrRetainer,
    /// Location (incl. locquipment in play, spec §1.3.1).
    Location,
    /// Master location, excluding locquipment (LSJ 20080114).
    MasterLocation,
    MeleeWeapon,
    NonUniqueEquipment,
    /// Pool cost at most n (blood/no cost = 0 pool).
    PoolCostAtMost(u8),
    HasLabel(crate::library::Label),
    Clan(&'static str),
    Named(&'static str),
    NamedAny(&'static [&'static str]),
    /// Any library card except master or event (spec §1.4).
    MinionCard,
    /// Action, political action, ally, equipment, retainer, or power
    /// (ANK 20200813-2; spec §1.4).
    ActionCard,
    /// Non-unique weapon with regular strike neither aggravated nor >=4 damage
    /// (LSJ 20020821); cost checked in `equippable_from_hand`.
    ConcealableWeapon,
    /// Requires imbued, creed, or virtue (power,
    /// conviction, creed/virtue, or imbued mode req).
    RequiresImbued,
    TypeRequiring(CardType, &'static str),
    /// Printed pool and blood costs each <= n (X never matches).
    CostAtMost(u8),
    /// Minion card (spec §1.4) printing this Discipline requirement.
    MinionCardRequiring(&'static str),
    NonUniqueNonMaster,
    /// Weapon with a ranged damaging strike (LSJ 20050224-3).
    RangedWeapon,
    /// Action card with at least one bleed mode.
    BleedActionCard,
    /// Card not requiring this exact clan.
    NotClan(&'static str),
    RequiresClan,
}

impl CardFilter {
    pub fn matches(self, card: u16) -> bool {
        let c = &LIBRARY[card as usize];
        match self {
            CardFilter::Any => true,
            CardFilter::Type(t) => c.types.contains(&t),
            CardFilter::Discipline(d) => c.disciplines.contains(&d),
            CardFilter::TypeRequiring(t, d) => c.types.contains(&t) && c.disciplines.contains(&d),
            CardFilter::Labeled(t, l) => c.types.contains(&t) && c.labels.contains(&l),
            CardFilter::EquipmentWithout(ls) => {
                c.types.contains(&CardType::Equipment)
                    && !c.labels.contains(&crate::library::Label::Location)
                    && !ls.iter().any(|l| c.labels.contains(l))
            }
            CardFilter::PoolCostAtMost(n) => match c.pool_cost {
                crate::library::Cost::Fixed(k) => k <= n,
                crate::library::Cost::None => true,
                crate::library::Cost::X => false,
            },
            CardFilter::CostAtMost(n) => [c.pool_cost, c.blood_cost].iter().all(|k| match k {
                crate::library::Cost::Fixed(k) => *k <= n,
                crate::library::Cost::None => true,
                crate::library::Cost::X => false,
            }),
            CardFilter::EquipmentCardWithout(ls) => {
                c.types.contains(&CardType::Equipment) && !ls.iter().any(|l| c.labels.contains(l))
            }
            CardFilter::RequiresDiscipline => !c.disciplines.is_empty(),
            CardFilter::AllyOrRetainer => {
                c.types.contains(&CardType::Ally) || c.types.contains(&CardType::Retainer)
            }
            CardFilter::Location => c.labels.contains(&crate::library::Label::Location),
            CardFilter::MasterLocation => {
                c.types.contains(&CardType::Master)
                    && c.labels.contains(&crate::library::Label::Location)
            }
            CardFilter::MeleeWeapon => is_melee_weapon(card),
            CardFilter::RangedWeapon => weapon_damage_strike(card).is_some_and(|(_, k)| k.ranged()),
            CardFilter::BleedActionCard => {
                c.types.contains(&CardType::Action)
                    && lookup(card).is_some_and(|d| {
                        d.modes.iter().any(|m| {
                            m.effects
                                .contains(&Effect::DeclareAction(ActionKind::Bleed))
                        })
                    })
            }
            CardFilter::RequiresImbued => requires_imbued(card),
            CardFilter::HasLabel(l) => c.labels.contains(&l),
            CardFilter::Clan(k) => c.clans.contains(&k),
            CardFilter::Named(n) => c.name == n,
            CardFilter::NamedAny(ns) => ns.contains(&c.name),
            CardFilter::MinionCard => !c
                .types
                .iter()
                .any(|t| matches!(t, CardType::Master | CardType::Event)),
            CardFilter::MinionCardRequiring(d) => {
                CardFilter::MinionCard.matches(card) && c.disciplines.contains(&d)
            }
            CardFilter::ActionCard => c.types.iter().any(|t| {
                matches!(
                    t,
                    CardType::Action
                        | CardType::PoliticalAction
                        | CardType::Ally
                        | CardType::Equipment
                        | CardType::Retainer
                        | CardType::Power
                )
            }),
            CardFilter::ConcealableWeapon => {
                c.labels.contains(&crate::library::Label::Weapon)
                    && !c.labels.contains(&crate::library::Label::Unique)
                    && regular_strike_damage(card)
                        .is_some_and(|(n, aggravated)| !aggravated && n < 4)
            }
            CardFilter::NotClan(k) => !LIBRARY[card as usize].clans.contains(&k),
            CardFilter::NonUniqueEquipment => {
                c.types.contains(&CardType::Equipment)
                    && !c.labels.contains(&crate::library::Label::Unique)
            }
            CardFilter::NonUniqueNonMaster => {
                !c.types.contains(&CardType::Master)
                    && !c.labels.contains(&crate::library::Label::Unique)
            }
            CardFilter::RequiresClan => !c.clans.is_empty(),
        }
    }
}

/// A minion statistic a card in play modifies on its bearer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Stat {
    AggravatedDamage,
    AggravatedHandStrikes,
    FirstRoundPress,
    FrenzyImmune,
    MeleeDamage,
    EnvironmentalClose,
    /// Prisci ballots cast with its votes, titled or not (LSJ 20040519).
    Ballots,
    CannotBlock,
    BloodIfAbstained,
    /// Pool a directed action at it costs
    /// more, paid by acting seat at resolution.
    DirectedAtCostsPool,
    ContinuePressToll,
    NoPressToEnd,
    NoPressToContinue,
    PoolBurnAfterOlderDiablerie,
    PoolToOpponentIfBurnedInCombat,
    NoActionAfterAnother,
    NoContractsOn,
    OpponentsNoWeapons,
    CannotDiablerize,
    /// +n damage on its damage-dealing strikes matching requirements.
    StrikeDamage,
    /// Burns n blood if blocked and blocker stays ready at action end.
    BurnsIfBlockerReady,
    CannotRescue,
    NoManeuverToLong,
    /// While in play, any incapacitated imbued may
    /// recover for 2 conviction in any unlock phase.
    GrantsImbuedRecovery,
    /// Other seats' actions targeting it cost n more blood/life at resolution.
    TargetedCostsBlood,
    /// Other seats' directed actions cost n more blood (`targeted_surcharge`);
    /// allies never pay (LSJ 20030815; rules-qa 73.5).
    DirectedCostsBlood,
    /// Matching cards played on it by others cost n less
    /// (`played_on_cost_off`).
    CostOffPlayedOn,
    /// No equip action and no equipment taken, locations aside (LSJ 20050315).
    NoEquipment,
    UnlockAfterEmploy,
    ExtraDrawOnPlay,
    ExtraDrawOnReplace,
    /// After another seat's master, controller
    /// may draw 1 and discard 1 (ANK 20190606-2).
    DrawAfterOthersMaster,
    /// Consecutive hand strikes give opponent a pox counter (PIB 20141210).
    PoxOnConsecutiveHandDamage,
    /// Once/combat, landing damage gives opponent 1 corruption counter.
    CorruptOnDamageOncePerCombat,
    GunDamageAtLong,
    AnimalRetainersLoseText,
    BloodAfterOlderDiablerie,
    BurnedAfterTorpor,
    Bleed,
    Stealth,
    Intercept,
    /// Added to base strength 1 or an effect-set strength (spec §4.4.1).
    Strength,
    /// Votes castable (only while ready).
    Votes,
    VotesAfterEdgeBurned,
    /// Opposing strike/retainer damage reduced to 0 (`damage_reduction`).
    NoDamageFromOpponent,
    /// Immune to opposing damage: none lands,
    /// still inflicted (`damage_immune`).
    DamageImmuneFromOpponent,
    HandSize,
    RangedStrikeDamage,
    RangedStrikeSteal,
    /// Extra blood/life stolen by stealing strikes (`PrintedCtx::card`).
    StrikeSteal,
    CombatCardsHeldUntilUnlock,
    /// Controller's discard phase actions, read at discard phase start.
    DiscardPhaseActions,
    MandatoryContinuePress,
    CombatPress,
    ZombieStartingLife,
    VotesAgainstBloodHunt,
    /// Votes in favor of its own blood hunt, read when called.
    BloodHuntVotesInFavor,
    /// While ready, blocking a wraith/zombie ally mills 1 card.
    WraithZombieBlockToll,
    NoCombatEnds,
    /// Against-voters burn n blood at tally (spec §3.7.6: not a cost).
    AgainstCastersBurnBlood,
    /// Against-voting seats burn n pool once each after tally.
    AgainstMethuselahsBurnPool,
    /// Controller's transfers, read at influence phase start.
    Transfers,
    AlliesCannotBlock,
    SmallVampiresCannotBlock,
    /// Positive when read with candidate blocker as opponent bars block.
    CannotBeBlockedBy,
    VotesInBloodHunt,
    EdgeVoteBonus,
    BurnVoteBonus,
    /// Investment counters pay equip pool cost, no lock
    /// (`CostSource::Investment`).
    InvestmentsPayEquip,
    /// Opposing retainers lose text for that combat (spec §5.6).
    OpposingRetainersLoseText,
    /// Blood off rescue from torpor (rescued is
    /// opponent), whoever pays (PIB 20110918).
    RescueDiscount,
    BlockToll,
    VoteAgainstToll,
    PoolCostOff,
    BloodCostOff,
    CostOff,
    /// Own blood may pay up to n of controller's card cost.
    BloodPaysCost,
    NoDirectedActions,
    NoPoliticalActions,
    /// Intercept modifier for blocker (read with blocker as opponent).
    InterceptAgainst,
    NoRetainerDamage,
    TitleContestToll,
    NoVotesAgainstBloodHunt,
    /// Bars votes/ballots against referendum (on caller: `Opponent` scope).
    NoVotesAgainst,
    /// Action blood surcharge; payable at
    /// announcement, paid first at resolution.
    ActionCost,
    /// Opposing strike card blood/life surcharge (`combat_card_surcharge`).
    StrikeCardToll,
    /// Opposing strike blood/life surcharge unless aimed at a card on it
    /// (`printed_strike_toll`).
    StrikesAgainstToll,
    /// Bars standard hunt; card hunts still allowed (`cannot_hunt`).
    CannotHunt,
    /// Once/turn, may burn n blood instead of locking on successful block.
    MayBurnInsteadOfBlockLock,
    RecruitsUnlockedOncePerTurn,
    GunFirstStrike,
    /// Cost reduction for recruit-ally actions
    /// of the card only (LSJ 20090115-1).
    ActionRecruitCostOff,
    UnlockAndBloodOnDiablerie,
    /// At controller's discard phase end, discards may shuffle into library
    /// (`Interrupt::MayReturnDiscards`).
    DiscardsToLibrary,
    BecomeAnarchFree,
    FirstStrike,
    NoBlockOrRush,
    BloodCostMore,
    OpponentOpenHandInCombat,
    GehennaImmune,
    PlaysAsJusticar,
    FirstRoundSorceryStrikes,
    LooksAfterDiscardAction,
    /// Plays others' ash political cards from hand-like, RFG instead of burned.
    PlaysPoliticalFromOthersAsh,
    CastsNoVotesInCallersReferendum,
    PlaysAsCamarilla,
    PlaysAsPrince,
    /// Blood surcharge after reductions if any
    /// blood remains to pay (ANK 20200709).
    BloodCostMoreIfAny,
    SeatCostOff,
    /// Bars playing the card in the evaluated mode (LSJ 20050322-2).
    CannotPlay,
    NoOthersMasterTargeting,
    DoublesControllersVotes,
    /// Meets all sect/title requirements and counts as that sect for the play.
    MeetsSectAndTitleRequirements,
    NoBloodHunt,
    TorporInsteadOfBloodHuntBurn,
    /// Rescue blood cost modifier (read on rescued vampire).
    RescueCost,
    /// Blocker (read as opponent) does not lock for blocking it.
    BlockerDoesNotLock,
    YieldsTitleInsteadOfContest,
    /// Once/turn, takes 1 blood/pool off controller's played card.
    SeatCostOffOncePerTurn,
    /// Like `SeatCostOffOncePerTurn`, pool only, via random discard.
    SeatPoolOffForRandomDiscard,
    NoRetainers,
    /// Blood Brothers play Sanguinus as if any circle (`same_circle_for_play`).
    AnyCircleForSanguinus,
    /// Applies to all hunts, incl. non-standard (RTR 20030519).
    Hunt,
    NoActionCards,
    /// Burned: moves to uncontrolled for +n transfers next influence phase.
    ToUncontrolledWhenBurned,
    NeverContested,
    NoEquipmentOrRetainers,
    BloodCostOffOncePerTurn,
    /// Lock (even in torpor, LSJ 20011022) for master location pool discount.
    LockForLocationDiscount,
    OpposingNoDodgeFirstRound,
    /// Canceled card played by it may return to library (`PrintedCtx::card`).
    RecyclesCanceled,
    TwoMasterPhaseActions,
    /// Extra MPA if conditions hold at master phase start.
    MasterPhaseActionAtStart,
    /// Pool gained at turn start if conditions hold before any unlock.
    PoolAtTurnStart,
    MasterTargetingCostsYou,
    HoldsReplacementsWhileActing,
    HoldsReplacementsWhileUnlocked,
    /// Equipping from hand, may swap with an equipment in prey's hand.
    SwapsEquipmentFromPrey,
    YoungerEntrantsMayTurnAnarch,
    BurnedOverCombatDamage,
    AfterCombatOpponentBurns,
    BlockerBurnsAfterBlockedCombat,
    LockFailedYoungerBlockers,
    OwnerVotesInOwnBloodHunt,
    UnlockAfterAniAction,
    RivalsYieldTitle,
    BlocksAnyVampire,
    RedrawOncePerTurn,
    FirstRoundManeuverOrPress,
    /// Capacity +n while in play (`GameState::capacity_of`).
    Capacity,
    /// Opponent blood toll to announce directed action (`announce_toll`).
    DirectedAtAnnounceBlood,
    /// Vampire burns when positive, checked as each step settles.
    BurnsWhile,
    /// Performs no action, incl. leaving torpor (`only_actions`).
    CannotAct,
    HuntBloodElsewhere,
    /// n: burn cap removing it; >0: burn puts 1 burn
    /// counter & torpors instead (`replace_burn`).
    TorporInsteadOfBurn,
    /// No blood hunt for its diablerie (`ActionCtx::no_blood_hunt`).
    NoBloodHuntIfDiablerized,
    MillsPlayedActionCopy,
    /// Controller sees others' hands after
    /// their master replacement (ANK 20180512).
    LooksAfterMaster,
    ShowsReferendumReplacements,
    StrikesOnlyDodgeOrCombatEnds,
    /// Plays `PrintedCtx::card` from own ash (`state::ASH_GRANTED`).
    PlaysFromOwnAsh,
    BloodPerOnlyAgainstMethuselah,
    AggravatedAsNormal,
    LockFailedYoungerBlockersAfterResolution,
    CancelerBurnsPool,
    BurnsHavensReceived,
    WeaponDamageImmune,
    /// On diablerie, other own ready vampires gain n blood before blood hunt.
    OwnReadyVampiresGainOnDiablerie,
    MasterDisciplineTrifles,
    PreyHandSize,
    LockPaysLocationPoolWithBlood,
    /// Meets one missing clan/sect/title/trait once/game (`once_key`).
    MeetsRequirementsOncePerGame,
    NoLockForBlocking,
    UntargetableByCard,
    /// n environmental damage after resolution to successful directed actor
    /// (RTR 19970630, ANK 20180206).
    DamagesSuccessfulDirectedActors,
    ControllerBurnsPoolWhenBurned,
    FailedBlockerBurns,
    DisciplineCardsAddNoCapacity,
    OwnYoungerVampiresMasterOnDiablerie,
    OpponentsNoManeuverToClose,
    /// Does not unlock as normal in unlock phase (LSJ 20060911).
    DoesNotUnlock,
    EachMethuselahHandSize,
    /// May burn 1 blood for n damage to against-voter at tally (spec §3.7.6).
    DamagesAgainstVoterForBlood,
    AttemptingBurnsForIntercept,
    UnlockAfterSuccessfulBleed,
    FirstRoundManeuver,
    MayDiscardInsteadOfBlockLock,
    /// Frenzy surcharge in blood or pool, player's choice (LSJ 20060831).
    FrenzyPlayedOnToll,
    /// Ally blocker burns at action end, triggered at combat start (D33).
    AllyBlockerBurnsAtActionEnd,
    BurnsAfterUnsuccessfulAttempt,
    ControllerGainsPoolIfBurnedInCombat,
    ControllerBurnsPoolIfBurnedInCombat,
    VandalBurns,
    HandStrikeShrinksCapacity,
    FailedBlockBloodToPredatorsBishop,
    ContestPaidWithBlood,
    LeaveTorporDiscount,
    /// Once/turn, unlocks after non-hunt success
    /// even if unlocked mid-action (LSJ 20051211).
    UnlockAfterNonHuntSuccess,
    /// Opponent's standing votes count with this
    /// vampire's side if it has any (RTR 20001020).
    VotesCastWithIt,
    /// Must diablerize older torpid vampire
    /// if able (LSJ 20050514, ANK 20211010).
    MustDiablerizeOlder,
    EntrantLife,
    /// Contest surcharge on non-title card contests (RTR 19950509).
    CardContestToll,
    /// Blocks as ally too; barred only if barred
    /// as both (LSJ 20050224-1, LSJ 20090626).
    BlocksAsAlly,
    /// Removed from game on leaving play, burn triggers first
    /// (advanced rules §1.10.1, §1.13.2).
    RemovedOnLeavingPlay,
    MeleeWeaponStrikesUndodgeable,
    CannotGainTitle,
    WeaponStrikeDamage,
    EdgePoolToHost,
    SeesOwnCryptTop,
    /// Mandatory limited additional strike each round (LSJ 20051016).
    AdditionalStrikeEachRound,
    /// Action pool surcharge paid with
    /// surcharges at resolution (ANK 20210124).
    ActionPoolCost,
    PlaysAsAnySectAndClan,
    BloodWhenEdgeBurnedForVote,
    EnvironmentalBeforeRangeAfterFirstRound,
    /// No undirected action except hunts, incl. card hunts (ANK 20180202).
    NoUndirectedButHunt,
    CannotBlockUnlessAimedAt,
    /// Up to n hunt blood to pool, ignoring capacity (LSJ 20050331).
    HuntBloodToPool,
    SeesOwnLibraryTop,
    DefectsToRicherPrey,
    StrikeGrantsLikeStrike,
    PlaysMissingAsBasic,
    MasterDisciplineSuperior,
    /// Reduces damaging strike damage at long range (LSJ 20040518).
    StrikeDamageLessAtLong,
    CancelsPreyHuntingGround,
    TitleRivalsContestToll,
    /// Unpreventable combat burn damage; aggravated
    /// if combat is (LSJ 19980427, LSJ 19980413).
    DamageToOpponentIfBurnedInCombat,
    InterceptCap,
    MayUnlockAfterSuccessfulHunt,
    /// Combat aggravated damage treated as normal (out of combat stays agg).
    AggravatedAsNormalInCombat,
    ReplacesFromPrey,
    /// Cannot use equipped weapons or their abilities (LSJ 20100321).
    CannotUseWeapons,
    PoolForNextMasterAction,
    /// Read in ash: owner may move it to uncontrolled in next influence.
    ReturnsFromAshNextInfluence,
}

/// Whose library a look reads (`Requirement::LookedLibraryNotEmpty`,
/// `Effect::LookAtLibraryTop`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum LibraryOf {
    Own,
    Prey,
    Active,
    /// Any Methuselah's, player's included.
    Any,
}

/// A reaction's gift to its minion in the combat a block begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum BlockRider {
    Maneuver,
    ManeuverFirstRound,
    OpponentPressFirstRound,
    /// Blocker's "strike: combat ends" barred
    /// for rest of action (LSJ 20100308).
    OpponentNoCombatEndsThisAction,
    PreventFirstRound(u8),
    CombatEndsFirstRound,
    NoStrikesFirstRound,
    /// Minion's equipment abilities unusable in that combat.
    NoEquipment,
    UnlockAfterForBlood(u8),
    Press,
    /// At combat end, lone ready combatant gains opponent's capacity in blood.
    LoneReadyGainsCapacity,
    OpponentNoCombatEndsFirstRound,
    StrengthBeforeRange(u8),
    PreventInCombat(u8),
    EnvironmentalFirstRound(u8),
    Strength(u8),
    /// If ready and opponent isn't at combat end,
    /// n blood to uncontrolled `clan` vampire.
    UncontrolledBloodIfWon {
        clan: &'static str,
        n: u8,
    },
    ManeuverOrPress,
    OpponentNoManeuver,
    ManeuverToLong,
    ContinuePress,
    HandSize(u8),
    NoStrikeFirstRound,
    /// Before block resolution, lock younger
    /// non-blocking vampire of blocker's seat.
    LockYoungerOfBlockersSeat,
    /// Before block resolution, steal n blood from
    /// non-blocking vampire of blocker's seat.
    BloodFromBlockersSeat(u8),
    AggravatedHands,
    /// Before block resolution, minion goes to torpor.
    ActingToTorpor,
    /// Sets round 1 range unless an earlier
    /// setter did (RTR 19970630, PIB 20120214).
    RangeFirstRound(Range),
    /// First-round initial strike is a hand
    /// strike at +n damage (LSJ 20090528-2-2).
    InitialHandStrikeFirstRound(u8),
    /// Minion skips normal unlock during its next unlock phase (LSJ 20050114).
    SkipNextUnlock,
    /// Opposing minion cannot play cards requiring these Disciplines (D29).
    OpponentBarredDisciplines(&'static [&'static str]),
    /// Sets every round's range unless an
    /// earlier setter set round 1 (PIB 20120214).
    RangeEachRound(Range),
    /// Grants `strike: combat ends`, unlocking if opponent is ally/younger when
    /// `unlock_vs_ally_or_younger` (RTR 20020501).
    CombatEndsStrike {
        unlock_vs_ally_or_younger: bool,
    },
    /// n environmental damage each round at strike resolution, close only if
    /// `close` (RTR 19970630).
    Environmental {
        n: u8,
        close: bool,
    },
    /// Before combat, blocker burns n blood or
    /// life (last life burns ally: spec §6.5.2).
    BlockerBurnsBloodOrLife(u8),
    /// Minion may use this strike once in any round of combat (RTR 19960112).
    StrikeOnceInCombat(StrikeKind),
    HandMeleeFirstStrikeFirstRound,
    OpponentNoDodgeFirstRound,
}

/// What the opposing minion cannot do in the first round of a combat a
/// coordinated attack begins (`Effect::CoordinateAttack`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum FirstRoundBar {
    StrikeCards,
    Maneuvers,
}

/// How a card in play reduces its controller's costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum CostSource {
    /// Lock: action card costs 1 blood less.
    Line,
    /// With Edge, lock: card costs 2 pool or blood less.
    Shard,
    /// Counters pay blood of an action card played by this clan.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    Carnival(crate::StaticStr),
    /// Lock: counters pay equip's blood or pool.
    Cache,
    /// Investment counters pay equip's pool only, no lock (via
    /// `Stat::InvestmentsPayEquip`).
    Investment,
    /// Counters pay an Anarch's equipment blood or pool, no lock.
    Hackerspace,
    /// Ally locks: equipment or location costs 1 pool less.
    Billionaire,
    /// Burned: combat card host plays costs 1 blood less.
    FocusBlood,
    /// Lock: mortal ally/retainer costs 1 blood/pool
    /// less, action or not (ANK 20230824).
    SunsetStrip,
    /// Burned: ally/retainer requiring `clan` costs
    /// up to n less, action or not (ANK 20210928).
    HireRequiringClan {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    /// Counters pay blood (incl. X costs, LSJ 20010723) of host's cards
    /// requiring `discipline`.
    HostCounters {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::opt_static_str::deserialize")
        )]
        discipline: Option<crate::StaticStr>,
    },
    /// Lock: card costs n pool less, incl. minion cards (ANK 20221102;
    /// advanced rules §1.7.3).
    LockPool(u8),
    /// Counters pay equip blood/pool on host, no lock.
    BearerEquip,
    /// Burned: host's card requiring Discipline (played mode) costs 1 blood
    /// less (rules-digest D29).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    HostBurnedForDiscipline(crate::StaticStr),
}

/// Whom a conditional bonus reads its condition on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum On {
    Actor,
    Acting,
}

/// How many points a referendum allocates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Points {
    Fixed(u8),
    Methuselahs,
    /// n points of chosen seat's pool; shortfall at resolution re-allocated by
    /// caller (LSJ 20010606).
    PoolOfChosen(u8),
    /// Half acting vampire's capacity rounded up, read as terms are chosen.
    HalfActorCapacity,
}

/// Which Methuselahs may receive points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Among {
    Any,
    Others,
    AnyNotChosen,
}

/// Which Methuselahs a `ChooseSeat` term may pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum SeatFilter {
    Any,
    MorePoolThanCaller,
    Other,
    /// Given points by the preceding allocation (read where term is offered).
    Allocated,
    /// Controls no vampire (incl. torpor) of capacity > n (rules-digest D28).
    NoVampireCapacityAbove(u8),
    /// Received >= 1 VP since caller's last
    /// turn, incl. this turn (LSJ 20020429).
    ReceivedVpSinceCallersLastTurn,
    HasEdge,
}

/// Referendum term chosen stepwise by caller at action success (rulebook "The
/// Referendum" step 1; spec §3.1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Term {
    /// Allocate points among >= `min_seats` seats
    /// (total may exceed a seat's pool: KRC rulings).
    Allocate {
        points: Points,
        among: Among,
        min_seats: u8,
    },
    ChooseSeats {
        min: u8,
        max: u8,
    },
    ChooseSeatsHalfOrMore,
    /// Choose 1..=`max` seats not chosen by any copy of `name` in play.
    ChooseSeatsUnchosen {
        name: &'static str,
        max: u8,
    },
    /// Choose one seat ("chosen" for later terms).
    ChooseSeat(SeatFilter),
    ChooseMinions {
        filter: &'static [Requirement],
        min: u8,
        max: u8,
    },
    /// Choose X minions meeting `filter` (fewer if fewer qualify).
    ChooseMinionsX {
        filter: &'static [Requirement],
    },
    ChooseClan,
    /// Choose a card in play matching filter (a
    /// choice, never a target: spec §3.1.4).
    ChooseCard(CardFilter),
    /// Name `n` cards in caller's ash matching
    /// `of` (twice for 2 copies; LSJ 20100917).
    ChooseAshCards {
        of: CardFilter,
        n: u8,
    },
    /// One seat and one card, both with one of `both` titles.
    SeatOrCard {
        card: CardFilter,
        both: &'static [TitleClass],
    },
    /// Allocate `per` points per minion chosen in previous term among seats,
    /// locations, and equipment.
    AllocatePerChosenWithCards {
        per: u8,
    },
    /// Distribute blood among vampires, 1/pick,
    /// at most `per_max` per vampire if nonzero.
    DistributeBlood {
        points: Points,
        per_max: u8,
        filter: &'static [Requirement],
    },
    /// Choose `n` matching cards in play, up to `n
    /// + more` if caller holds a title in `titles`.
    ChooseCardsTitledMore {
        filter: CardFilter,
        n: u8,
        more: u8,
        titles: &'static [TitleClass],
    },
    ChooseNumber {
        min: u8,
        max: u8,
    },
    /// For each contested card by name, pick
    /// which owning seat yields it (LSJ 20011002).
    ChooseYielderPerContest,
}

/// What `Effect::MoveBetweenVampires` moves, and between whom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct Moves {
    /// Retainers too, not only blood and equipment.
    pub retainers: bool,
    pub sect: Option<Sect>,
}

/// What a passed referendum does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum RefEffect {
    CallerTitle(crate::crypt::Title),
    BurnAllocated,
    /// Each seat burns `base` + n per matching minion, counted at resolution.
    BurnPerMinion {
        of: PerMinion,
        n: u8,
        base: u8,
    },
    /// Every vampire (incl. torpor) with current bleed >= `n` burns.
    BurnVampiresBleedAtLeast(u8),
    UnlockCallerAndChosen,
    /// Chosen seats burn `base` + `young_bonus` if controlling ready vampire
    /// with capacity <= `young_cap`.
    BurnChosen {
        base: u8,
        young_bonus: u8,
        young_cap: u8,
    },
    BurnAllocatedChosenGains(u8),
    /// Burns allocated pool; caller peeks chosen
    /// seat's hand and discards up to n cards.
    BurnAllocatedChosenDiscardsUpTo(u8),
    MoveAllocatedFromChosen,
    GainPerClanVampire,
    GainPerReadyClan,
    ChosenBurnOthersGain(u8),
    /// Each ready Anarch gains 1 blood; seats
    /// controlling an Anarch gain 1 pool.
    AnarchSalon,
    /// Chosen vampire moves to controller's uncontrolled region.
    Banish,
    /// Chosen minions cannot play reactions,
    /// block, or cast votes/ballots this turn.
    Expel,
    BurnSource,
    /// Puts political card on chosen vampire if still in play (`equipment`:
    /// search library for equip at half cost rounded down).
    PutOnChosen {
        equipment: bool,
        unlocks_caller: bool,
        blood: u8,
        loses_title: bool,
    },
    /// Puts card on caller (`unlocks_if`: clan unlocks at next discard).
    PutOnCaller {
        unlocks_if: Option<&'static str>,
        may: bool,
        /// Unless caller is this clan, all vampires of the clan lock.
        locks_clan_unless_of: Option<&'static str>,
        /// Goes instead on named vampire in play if of this sect.
        instead_on: Option<(&'static str, crate::crypt::Sect)>,
    },
    PutInPlay,
    PutInPlayLockBelow(u8),
    BurnSourceVampire,
    DamageYourCorrupted(u8),
    /// Chosen seat takes chosen card; moves host if owner changes
    /// (RTR 19960112, LSJ 19971002).
    ChosenTakesChosenCard,
    LockChosenBurnAllocated,
    GainChosenCapacityBurn(u8),
    GainBurnPredatorsChosenCapacity(u8),
    GainPerVampireCapacityAtLeast {
        cap: u8,
        n: u8,
    },
    GainPerMinion(u8),
    RemoveChosen,
    ChosenVampireTakesChosenCard,
    ChosenShuffleFromAsh(u8),
    ChosenBurnsPoolCardBurned(u8),
    CallerGainsPool(u8),
    ChosenDamagedByItsVotes,
    DamageChosen(u8),
    /// Named ash cards still present move to caller's
    /// hand, then discard down (LSJ 20100917).
    AshChosenToHand,
    PoolPerReadySect(&'static [Sect]),
    /// Caller gains 1 pool per ready `clan` vampire;
    /// other-clan favorable voters gain 1 blood.
    CallerPoolPerReadyClanVotersBlood(&'static str),
    ChosenGainBlood {
        n: u8,
        put_in_play: bool,
    },
    BurnEdgeToUntitle(u8),
    /// `DistributeBlood` points from bank to ready picks (overflow lost).
    BloodToChosenEach,
    /// `DistributeBlood` points moved from first pick; caller picks on
    /// shortfall (LSJ 20010606).
    MoveDistributedFromFirst,
    CallerHandSizeForGame(u8),
    /// Caller receives chosen prince's title and contests it.
    CallerContestsChosenTitle,
    BurnChosenPlusIfTitled {
        base: u8,
        bonus: u8,
    },
    BurnChosenPlusIfBig {
        base: u8,
        bonus: u8,
        cap: u8,
    },
    /// Burn all allies unless controller repays pool cost (RTR 20010711,
    /// LSJ 20060409, ANK 20190724).
    BurnAlliesUnlessKept,
    /// Burn all weapons unless controller repays
    /// pool cost (RTR 20010711, ANK 20190724).
    BurnWeaponsUnlessKept,
    BurnBloodPerPick,
    /// Each seat gains `gain` pool, then burns 1 per
    /// controlled matching card (LSJ 20071005-2).
    GainThenBurnPerControlled {
        gain: u8,
        cards: &'static [CardFilter],
    },
    /// Ready and uncontrolled vampires of capacity >= `cap` gain n blood.
    BloodToCapacityAtLeast {
        cap: u8,
        n: u8,
    },
    BurnSourceCountersInFavor,
    BloodHuntChosen,
    BurnChosenCard,
    BurnLocationsUnlessKept,
    StealPoolFromEach {
        n: u8,
        from: SeatFilter,
    },
    /// Vampires (incl. torpor) of capacity < `cap`
    /// (all if `None`) burn n blood (spec §5.3.2).
    BurnBloodCapacityBelow {
        cap: Option<u8>,
        n: u8,
    },
    /// Chosen vampire loses its title (title card burns, spec §5.8.1).
    ChosenLosesTitle,
    /// Chosen vampire's controller burns `from - capacity` pool or burns it
    /// (`Interrupt::PoolOrMinionBurned`).
    PoolOrBurnChosen {
        from: u8,
    },
    /// Effect-only stand-in on chosen vampire;
    /// card goes to ash (rules-qa 21.1, 68.12).
    LastingOnChosen,
    /// Effect-only stand-in against each chosen seat (rules-qa 21.1).
    LastingAgainstEachChosenSeat,
    StealSourceVampire,
    BurnChosenCardsControllersBurn(u8),
    /// Chosen vampire is burned (rules-digest D1).
    BurnChosenMinion,
    /// Chosen number sets next oust pool instead of 6 (`next_oust_pool`).
    NextOustPool,
    PutInPlayClanMayJoinSect,
    EachBurnsOwnUncontrolledVampire,
    /// Counter on each chosen seat's effect-only
    /// stand-in, up to `cap` (rules-qa 21.1).
    CounterAgainstEachChosenSeat {
        cap: u8,
    },
    SourceAllyBecomesRedList,
    ChosenSeatLocksAllSkipUnlock,
    /// Reverses turn order starting next turn (LSJ 20001012).
    ReverseTurnOrder,
    StealSource,
    /// Second chosen prince loses title; card goes on first as archbishop.
    ChosenPrinceLosesCityToChosen,
    /// Chosen seat burns n pool (LSJ 19980623: chosen as terms are set).
    ChosenBurnsPool(u8),
    /// All vampires of chosen clan (incl. torpor) lock (spec §5.3.2).
    LockClanVampires,
    ClanBurnsBloodThenEmptyToTorpor {
        clan: &'static str,
        n: u8,
    },
    BurnPerPreyAshVampires,
    BurnEachPlusChosen {
        each: u8,
        more: u8,
    },
    /// Chosen seat gets the Edge (LSJ 19971002).
    ChosenGainsEdge,
    /// Each seat chosen per contested card yields it at once (LSJ 20011003).
    ChosenSeatsYield,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum PerMinion {
    Any,
    Locked,
    VampireInTorpor,
    VampireOfClan(&'static str),
}

impl RefEffect {
    pub fn caller_recipient(self, st: &GameState, caller: MinionId) -> MinionId {
        match self {
            RefEffect::PutOnCaller {
                instead_on: Some((name, sect)),
                ..
            } => st.in_play_named_of_sect(name, sect).unwrap_or(caller),
            _ => caller,
        }
    }

    pub fn keeps_by_repaying(self) -> bool {
        matches!(
            self,
            RefEffect::BurnAlliesUnlessKept
                | RefEffect::BurnWeaponsUnlessKept
                | RefEffect::BurnLocationsUnlessKept
        )
    }

    pub fn chooses_at_passage(self) -> bool {
        matches!(
            self,
            RefEffect::PutInPlayClanMayJoinSect | RefEffect::EachBurnsOwnUncontrolledVampire
        )
    }

    /// Each seat picks a ready vampire they control at passage (spec §3.7.6).
    pub fn chooses_vampires(self) -> bool {
        matches!(
            self,
            RefEffect::GainChosenCapacityBurn(_) | RefEffect::GainBurnPredatorsChosenCapacity(_)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct ReferendumDef {
    pub terms: &'static [Term],
    pub effect: RefEffect,
    pub grants: &'static [VoteGrant],
    pub non_anarch_titles_minus: bool,
    /// Priscus -1 ballot, other titled -1 vote, read live as votes are cast.
    pub titled_minus: bool,
    pub edge_bonus: u8,
    pub only_sect: Option<Sect>,
}

/// Whom a referendum's vote penalty reaches (`ReferendumCtx::penalties`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Penalized {
    NotSect(Sect),
    NotPath(&'static str),
}

impl Penalized {
    pub fn reaches(self, st: &GameState, m: MinionId) -> bool {
        match self {
            Penalized::NotSect(sect) => st.sect_of(m) != Some(sect),
            Penalized::NotPath(path) => !st.follows(m, path),
        }
    }
}

/// Vampires a vote grant reaches, read live
/// (already-cast vampires gain them too).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Voters {
    Clan(&'static str),
    TitledSect(Sect),
    ClanSect(&'static str, Sect),
    Seraph,
    Title(TitleClass),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct VoteGrant {
    pub voters: Voters,
    pub n: u8,
}

impl Voters {
    pub fn reach(self, st: &GameState, m: MinionId) -> bool {
        let v = &st.minions[m.index()];
        match self {
            Voters::Clan(c) => v.clan() == Some(c),
            Voters::Seraph => st.is_seraph(m),
            Voters::TitledSect(sect) => {
                st.sect_of(m) == Some(sect) && st.title_of(m) != Title::None
            }
            Voters::ClanSect(c, sect) => v.clan() == Some(c) && st.sect_of(m) == Some(sect),
            Voters::Title(c) => c.matches(st.title_of(m)),
        }
    }
}

/// Public reason why a referendum's terms cannot be met
/// (`ReferendumDef::infeasible_reason`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferendumInfeasible {
    CannotGainTitle,
    SeatFilter(SeatFilter),
    NotEnoughOtherMethuselahs(u8),
    NotEnoughMethuselahs(u8),
    NoUnchosenMethuselah,
    NotEnoughEligibleMinions(u8),
    NotEnoughAshCards(u8, CardFilter),
    NoEligibleCardInPlay(CardFilter),
    NoContestedCard,
}

impl ReferendumDef {
    /// Can terms be met (LSJ 20100129)? Seat pick
    /// must leave any following allocation feasible.
    pub fn feasible(&self, st: &GameState, seat: SeatId, actor: MinionId, mode: &ModeDef) -> bool {
        self.infeasible_reason(st, seat, actor, mode).is_none()
    }

    /// First public reason why this referendum's terms cannot be met, or `None`
    /// when feasible.
    pub fn infeasible_reason(
        &self,
        st: &GameState,
        seat: SeatId,
        actor: MinionId,
        mode: &ModeDef,
    ) -> Option<ReferendumInfeasible> {
        if st.seats[seat.index()].ousted {
            return Some(ReferendumInfeasible::NotEnoughMethuselahs(1));
        }
        // Title card on prohibited vampire is barred (LSJ 20100129); non-card
        // title gain is a legal no-op (rules-qa 17.4).
        let title = match self.effect {
            RefEffect::PutOnCaller { .. } | RefEffect::PutOnChosen { .. } => {
                mode.effects.iter().find_map(|e| match e {
                    Effect::RepresentsTitle(t) => Some(*t),
                    _ => None,
                })
            }
            _ => None,
        };
        let may_gain = |m: MinionId| title.is_none_or(|t| st.may_gain_title(m, t));
        let recipient = self.effect.caller_recipient(st, actor);
        if matches!(self.effect, RefEffect::PutOnCaller { .. }) && !may_gain(recipient) {
            return Some(ReferendumInfeasible::CannotGainTitle);
        }
        let on_chosen = matches!(self.effect, RefEffect::PutOnChosen { .. });
        // Includes sect/title met once for this play.
        let as_if = meets_as_if(st, actor, mode)
            || mode.requires.iter().any(|&r| {
                matches!(
                    r,
                    Requirement::ActorSectIn(_) | Requirement::ActorTitleIn(_)
                ) && meets_once(st, actor, mode, r)
            });
        let living = st.clockwise_from(seat);
        let mut i = 0;
        while i < self.terms.len() {
            match self.terms[i] {
                Term::ChooseSeat(filter) => {
                    let next = self.terms.get(i + 1).copied();
                    let matching: Vec<SeatId> = living
                        .iter()
                        .copied()
                        .filter(|&c| seat_filter_holds(filter, st, seat, c))
                        .collect();
                    if matching.is_empty() {
                        return Some(ReferendumInfeasible::SeatFilter(filter));
                    }
                    if let Some(Term::Allocate {
                        among, min_seats, ..
                    }) = next
                    {
                        let ok = matching.iter().any(|&c| {
                            recipients(st, seat, among, Some(c)).len() as u8 >= min_seats
                        });
                        if !ok {
                            return Some(match among {
                                Among::Others | Among::AnyNotChosen => {
                                    ReferendumInfeasible::NotEnoughOtherMethuselahs(min_seats)
                                }
                                Among::Any => ReferendumInfeasible::NotEnoughMethuselahs(min_seats),
                            });
                        }
                        i += 1;
                    }
                }
                Term::Allocate {
                    among, min_seats, ..
                } => {
                    if (recipients(st, seat, among, None).len() as u8) < min_seats {
                        return Some(match among {
                            Among::Others | Among::AnyNotChosen => {
                                ReferendumInfeasible::NotEnoughOtherMethuselahs(min_seats)
                            }
                            Among::Any => ReferendumInfeasible::NotEnoughMethuselahs(min_seats),
                        });
                    }
                }
                Term::ChooseSeats { min, .. } => {
                    if (living.len() as u8) < min {
                        return Some(ReferendumInfeasible::NotEnoughMethuselahs(min));
                    }
                }
                Term::ChooseSeatsHalfOrMore => {}
                // Seat not chosen by any copy in
                // play (LSJ 20100129, ANK 20191228).
                Term::ChooseSeatsUnchosen { name, .. } => {
                    let taken = |s: SeatId| {
                        st.cards.iter().any(|c| {
                            c.present()
                                && LIBRARY[c.card as usize].name == name
                                && c.against.contains(s)
                        })
                    };
                    if living.iter().all(|&s| taken(s)) {
                        return Some(ReferendumInfeasible::NoUnchosenMethuselah);
                    }
                }
                Term::ChooseMinions { filter, .. } | Term::DistributeBlood { filter, .. } => {
                    // Needs enough distinct recipients
                    // under per-target cap (LSJ 20010810).
                    let min = match self.terms[i] {
                        Term::ChooseMinions { min, .. } => min,
                        Term::DistributeBlood {
                            points, per_max, ..
                        } => {
                            let x = match points {
                                Points::HalfActorCapacity => {
                                    st.capacity_of(actor).unwrap_or(0).div_ceil(2)
                                }
                                Points::Fixed(n) | Points::PoolOfChosen(n) => n,
                                Points::Methuselahs => st.living() as u8,
                            };
                            if per_max > 0 {
                                x.div_ceil(per_max).max(1)
                            } else {
                                1
                            }
                        }
                        _ => unreachable!("a minion term"),
                    };
                    let n = (0..st.minions.len())
                        .map(|i| MinionId(i as u32))
                        .filter(|&m| {
                            st.minions[m.index()].present()
                                && (!on_chosen || may_gain(m))
                                && filter.iter().all(|&r| {
                                    term_filter_holds(
                                        r,
                                        st,
                                        seat,
                                        None,
                                        Some(actor),
                                        m,
                                        None,
                                        as_if,
                                    )
                                })
                        })
                        .count();
                    if (n as u8) < min {
                        return Some(ReferendumInfeasible::NotEnoughEligibleMinions(min));
                    }
                }
                Term::ChooseAshCards { of, n } => {
                    let ash = &st.seats[seat.index()].ash;
                    if ash.iter().filter(|&&c| of.matches(c)).count() < n as usize {
                        return Some(ReferendumInfeasible::NotEnoughAshCards(n, of));
                    }
                }
                // As many as qualify, up to X.
                Term::ChooseClan
                | Term::AllocatePerChosenWithCards { .. }
                | Term::ChooseMinionsX { .. } => {}
                Term::SeatOrCard { .. } => {}
                Term::ChooseCard(filter) | Term::ChooseCardsTitledMore { filter, .. } => {
                    if !(0..st.cards.len())
                        .any(|i| crate::referendum::chooseable_card(st, CardId(i as u32), filter))
                    {
                        return Some(ReferendumInfeasible::NoEligibleCardInPlay(filter));
                    }
                }
                Term::ChooseNumber { .. } => {}
                Term::ChooseYielderPerContest => {
                    if st.contested_groups().is_empty() {
                        return Some(ReferendumInfeasible::NoContestedCard);
                    }
                }
            }
            i += 1;
        }
        None
    }
}

/// Methuselahs eligible to receive points, clockwise from the caller.
pub fn recipients(
    st: &GameState,
    caller: SeatId,
    among: Among,
    chosen: Option<SeatId>,
) -> Vec<SeatId> {
    st.clockwise_from(caller)
        .into_iter()
        .filter(|&s| match among {
            Among::Any => true,
            Among::Others => s != caller,
            Among::AnyNotChosen => Some(s) != chosen,
        })
        .collect()
}

pub fn seat_filter_holds(filter: SeatFilter, st: &GameState, caller: SeatId, s: SeatId) -> bool {
    match filter {
        SeatFilter::Any => true,
        SeatFilter::MorePoolThanCaller => st.seats[s.index()].pool > st.seats[caller.index()].pool,
        SeatFilter::Other => s != caller,
        // Checked where the term is offered (`ReferendumCtx` options).
        SeatFilter::Allocated => true,
        SeatFilter::NoVampireCapacityAbove(cap) => !st.minions_of(s).any(|m| {
            st.minions[m.index()].is_vampire() && st.capacity_by(m, caller).is_some_and(|c| c > cap)
        }),
        SeatFilter::HasEdge => st.seats[s.index()].has_edge,
        SeatFilter::ReceivedVpSinceCallersLastTurn => {
            let since = st.seats[caller.index()].previous_turn;
            st.seats[s.index()]
                .vps_received
                .0
                .iter()
                .filter(|&&(t, _)| t > since)
                .map(|&(_, h)| h)
                .sum::<u32>()
                >= 2
        }
    }
}

/// Strike (rulebook "Strike Effects"), from hands, card, or weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum StrikeKind {
    Hand {
        bonus: u8,
    },
    /// Melee weapon's strength+n damage: close range, not a hand strike.
    Melee {
        bonus: u8,
        aggravated: bool,
    },
    Dodge,
    CombatEnds {
        unlock: bool,
    },
    Damage {
        n: u8,
        ranged: bool,
        aggravated: bool,
    },
    /// Steals up to n blood from opponent before damage is mended.
    StealBlood {
        n: u8,
        ranged: bool,
    },
    /// Torpors vampire (wounded, LSJ 20090622-2) or burns ally, close,
    /// unpreventable (rules-qa 21.1).
    TorporOrBurn,
    /// Torpors vampire (wounded, LSJ 20090622-2),
    /// close; `skip_unlock` skips next unlock.
    Torpor {
        skip_unlock: bool,
    },
    /// Effect is its card's rider; no damage,
    /// close unless `ranged` (rules-qa 21.1).
    CardEffect {
        ranged: bool,
    },
    /// Steals `Side.strike_weapon` if still
    /// present and holdable, close (rules-qa 21.1).
    StealEquipment,
    BurnWeapon,
    /// Burns `Side.strike_weapon` close only (rules-qa 21.1), plus `damage`
    /// normal (LSJ 19970225).
    BurnEquipment {
        damage: u8,
    },
    RangedBurnEquipment,
    /// +1 corruption counter; close, dodged like any strike (ANK 20200909).
    Corrupt,
    /// Strength (+bonus) damage at any range, not a hand strike.
    RangedStrength {
        bonus: u8,
    },
    /// Burns n life from opposing ally at any range (no damage, no prevent).
    BurnLife {
        n: u8,
    },
    /// Ranged n agg to vampires and demon
    /// minions in combat (dodger's side spared).
    Area {
        n: u8,
        self_normal: bool,
    },
    CapacityGap {
        minus: u8,
        cap: u8,
    },
    /// Steals opponent if capacity/cost <= `at_most` at damage resolution.
    StealOpponent {
        at_most: u8,
    },
    /// Ranged normal damage: opposing `Side.strike_weapon` regular damage +
    /// `plus` (RTR 19980623, LSJ 20010806-1).
    ChosenWeaponDamage {
        plus: u8,
    },
    ChosenWeaponPoolCost,
}

impl StrikeKind {
    pub fn ranged(self) -> bool {
        match self {
            StrikeKind::Damage { ranged, .. }
            | StrikeKind::StealBlood { ranged, .. }
            | StrikeKind::CardEffect { ranged } => ranged,
            StrikeKind::BurnWeapon
            | StrikeKind::RangedBurnEquipment
            | StrikeKind::RangedStrength { .. }
            | StrikeKind::BurnLife { .. }
            | StrikeKind::Area { .. }
            | StrikeKind::CapacityGap { .. }
            | StrikeKind::ChosenWeaponDamage { .. } => true,
            StrikeKind::ChosenWeaponPoolCost
            | StrikeKind::Hand { .. }
            | StrikeKind::Melee { .. }
            | StrikeKind::Dodge
            | StrikeKind::CombatEnds { .. }
            | StrikeKind::TorporOrBurn
            | StrikeKind::Torpor { .. }
            | StrikeKind::StealEquipment
            | StrikeKind::BurnEquipment { .. }
            | StrikeKind::Corrupt
            | StrikeKind::StealOpponent { .. } => false,
        }
    }
}

/// "Only one X each round / combat / action": one play per minion per scope
/// (canceled plays count).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Limit {
    PerRound,
    PerCombat,
    PerAction,
    /// Once/action per copy; card's so-limited
    /// abilities share the use (ANK 20251125).
    PerActionCard,
    /// Each mode of a "during X" clause has
    /// its own once/phase use (rules-qa 6.6).
    PerPhaseEach,
    /// Once/referendum; unlocking mid-vote does not restore it
    /// (advanced rules §1.2.1).
    PerReferendum,
    /// Once/referendum per copy; source's abilities share the use.
    PerReferendumCard,
    /// Once/referendum for each using minion.
    PerReferendumEachUser,
    /// Once/turn per copy or vampire ability (advanced rules §1.2.1); on a
    /// mode, per minion and card.
    PerTurn,
    /// One play of the card each action, by any minion.
    OnePerAction,
    /// Once/combat per minion and card mode.
    PerCombatThisMode,
    /// Once/combat per copy; card's so-limited abilities share the use.
    PerCombatCard,
    /// Once/turn per source; source's so-limited abilities share the use.
    PerTurnCard,
    PerGame,
    TwicePerCombat,
    /// Once per minion and card name until controller's next unlock phase.
    BetweenUnlockPhases,
    /// One play of this mode each action by any
    /// minion, incl. canceled (ANK 20190104).
    OnePerActionThisMode,
    /// Once/round for the card across all its abilities.
    PerRoundCard,
    /// Barred if minion played this card name
    /// in previous round (incl. canceled).
    NotAfterLastRound,
    /// Once per strike exchange (each additional strike's pair is its own).
    PerExchange,
    /// Once/referendum per seat; source's abilities share the use.
    PerReferendumEachSeat,
    /// One play of the card each combat, by any minion.
    OnePerCombat,
    /// Once/phase per copy and target minion.
    PerPhaseEachTarget,
}

/// Which Blood Brothers of actor's circle
/// `Terms::CirclePicks` offers (own, ready).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum CirclePick {
    OthersUnlocked,
    Others,
    WithBloodSelfIncluded,
    SelfIncluded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum TargetKind {
    Minion,
    Seat,
    /// Vampire in player's uncontrolled region (slot index).
    Uncontrolled,
    Card,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct TargetSpec {
    pub kind: TargetKind,
    pub filter: &'static [Requirement],
}

/// Resolved target of a play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Target {
    #[default]
    None,
    Minion(MinionId),
    Seat(SeatId),
    /// Slot in player's uncontrolled region.
    Uncontrolled(u8),
    /// Card in play: directed at its controller unless acting seat
    /// (rulebook "Target"; spec §3.9).
    Card(CardId),
}

impl Target {
    #[track_caller]
    pub fn minion(self) -> MinionId {
        match self {
            Target::Minion(m) => m,
            _ => unreachable!("{self:?}: no minion target"),
        }
    }

    #[track_caller]
    pub fn card(self) -> CardId {
        match self {
            Target::Card(c) => c,
            _ => unreachable!("{self:?}: no card target"),
        }
    }
}

/// Source of an ability used with `Choice::UseAbility`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum AbilitySource {
    Card(CardId),
    Vampire(MinionId),
}

impl AbilitySource {
    /// Methuselah who played the card or vampire, regardless of current
    /// controller (LSJ 20090205, LSJ 20090626, LSJ 20090930).
    pub fn player(self, st: &GameState) -> SeatId {
        match self {
            AbilitySource::Card(c) => st.cards[c.index()].owner,
            AbilitySource::Vampire(m) => st.minions[m.index()].owner_seat(),
        }
    }

    pub fn card(self) -> CardId {
        match self {
            AbilitySource::Card(c) => c,
            AbilitySource::Vampire(m) => {
                unreachable!("an effect on its card in play, used from vampire {m:?}")
            }
        }
    }

    /// Limit key per copy (`ANK 20200318`) or per vampire ability.
    pub fn use_key(self, ability: u8) -> (AbilitySource, u8) {
        match self {
            AbilitySource::Card(_) => (self, 0),
            AbilitySource::Vampire(_) => (self, ability),
        }
    }

    /// Limit key per ability of a copy (rules-qa 6.6).
    pub fn action_key(self, ability: u8) -> (AbilitySource, u8) {
        (self, ability)
    }

    /// NRA identity of the granted action (spec §3.8.1; split actions share one
    /// via `Effect::SameActionAs`).
    pub fn action_id(self, st: &crate::state::GameState, ability: u8) -> crate::state::ActionId {
        let same = self.mode(st, ability).effects.iter().find_map(|e| match e {
            Effect::SameActionAs(n) => Some(*n),
            _ => None,
        });
        match self {
            AbilitySource::Card(c) => crate::state::ActionId::InPlay(c, same.unwrap_or(ability)),
            AbilitySource::Vampire(m) => {
                crate::state::ActionId::Printed(m, same.unwrap_or(ability))
            }
        }
    }

    pub fn mode(self, st: &crate::state::GameState, ability: u8) -> &'static ModeDef {
        &self.abilities(st)[ability as usize]
    }

    pub fn abilities(self, st: &crate::state::GameState) -> &'static [ModeDef] {
        match self {
            AbilitySource::Card(c) => {
                lookup(st.cards[c.index()].card)
                    .expect("definition")
                    .abilities
            }
            AbilitySource::Vampire(m) => {
                vampire_of(&st.minions[m.index()])
                    .expect("vampire definition")
                    .abilities
            }
        }
    }
}

/// Terms chosen as the card is played (spec §3.1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Terms {
    /// Integer in `min..=max`; amount taken capped at resolution.
    BloodRange {
        min: u8,
        max: u8,
    },
    /// 0 up to target's blood as played; capped at resolution (LSJ 20100216).
    UpToTargetBlood,
    /// X blood from 0 up to actor's (or ability host's), excess allowed.
    XBlood,
    XBloodIn {
        min: u8,
        max: u8,
    },
    /// X convictions from 0 up to actor's (never below 0, LSJ 20030502).
    XConvictions,
    /// X from 0 up to actor's unlocked holdings of this kind.
    XUnlockedHeld(Holding),
    /// X from ceil(target capacity or cost
    /// / 2) up to actor's unlocked holdings.
    XHeldForTarget(Holding),
    /// Up to n of the referendum's passing margin.
    UpToMargin(u8),
    CopiesControlled,
    OwnReadyUnlockedOfClan(&'static str),
    /// Any copy in play of `name` (or none), announced as target, burned at
    /// resolution (spec §3.1.1).
    BurnNamedInPlay(&'static str),
    Discard {
        n: u8,
        of: CardFilter,
    },
    /// Discard X cards of `of`, Pass ending after 1+ (LSJ 19981005).
    DiscardAny {
        of: CardFilter,
    },
    /// Count in `min..=max` chosen as ability is used.
    Count {
        min: u8,
        max: u8,
    },
    LifeFromTarget,
    AshCard,
    /// Card host played in just-ended combat, still in user's ash, to hand.
    CombatPlayedAshCard,
    PreyAshPair,
    PreyAshCard,
    /// Another vampire able to hold target card (own incl. torpor,
    /// spec §3.1.1, or `anyone`'s `ready`).
    VampireToHoldTarget {
        anyone: bool,
        ready: bool,
    },
    XPool,
    XCounters,
    /// Ally in any ash heap (heap then ally), named as played (spec §3.1.1).
    AnyAshAlly,
    /// Like `AnyAshAlly`, for allies burned from
    /// play (`burned_allies`; LSJ 20100325-2).
    AnyAshBurnedAlly,
    /// Matching retainer from hand to employ, named as played (LSJ 20100130).
    EmployFromHand(CardFilter),
    /// Like `EmployFromHand`, ignoring
    /// requirements, basic version (LSJ 20080803).
    EmployFromHandIgnoring(CardFilter),
    RecruitOrEmployFromHand,
    DirectedHandCard,
    /// Equipment from hand named as played outside action (LSJ 20100130);
    /// `blood_share` pays up to half in blood.
    EquipFromHand {
        filter: CardFilter,
        blood_share: bool,
    },
    /// Non-ranged strike card in hand requiring this Discipline, played as
    /// ranged (rules-qa 131.5).
    StrikeFromHand(&'static str),
    /// Prey's and predator's vampires
    /// (`PlayCtx::picks[0]`), both targets (spec §3.1.4).
    TauntPair,
    /// Optional second minion target
    /// (`PlayCtx::picks[0]`), also directed if chosen.
    OptionalSecondTarget {
        same_controller: bool,
    },
    /// Own ready `clan` vampire chosen as played;
    /// `other` excludes target (spec §1.1.1).
    OwnOfClan {
        clan: &'static str,
        other: bool,
    },
    OwnAllyOfSubtype(&'static [crate::library::Label]),
    XAnimalsInHand,
    /// Any seat's Black Hand vampire in play, chosen as played (spec §1.1.1).
    AnyBlackHandVampire,
    CirclePicks(CirclePick),
    /// Up to n own other minions (incl. torpor, D28), Pass stopping.
    OwnOtherMinionsUpTo(u8),
    SuperiorDiscipline,
    /// Any superior Discipline of actor (legal no-op if target already has it).
    ActorSuperiorDiscipline,
    AnyDiscipline,
    InferiorDiscipline,
    /// Actor's recent blood gain answered by
    /// amount (`PlayCtx::x`; LSJ 20100203).
    ActorGain,
    /// Matching cards in hand taken at resolution,
    /// 0..=all (`PlayCtx::x`; PIB 20150428).
    HandCards(CardFilter),
    /// Life Boon transfer: target's debt + 1 up to leaving payer 1 pool.
    BoonPool,
    TargetCapacity,
    OwnAshVampire,
    OwnAshBurnedVampire {
        superior: &'static [&'static str],
        yours_since_last_turn: bool,
    },
    /// Own uncontrolled vampire matching `filter` vs. minion target.
    OwnUncontrolled(&'static [Requirement]),
    AshCards(u8),
    /// X (+ `more`) younger uncontrolled vampires named as played
    /// (`PlayCtx::commanded`; D1).
    CommandPicks,
    /// Hold card in target's ash (`PlayCtx::ash`; D1, spec §3.1.1).
    HoldCardOfTarget,
    NamePlayedThisCombat,
    DiscardSameName(u8),
    ActingHandCard(CardFilter),
    NamedReferendum,
    AnyCardName,
    /// Minions of any seat (`PlayCtx::picks`); X = picks - `extra` + `fewer`;
    /// `one_exempt` skips filter once; `boost` raises younger capacity.
    XMinionPicks {
        filter: &'static [Requirement],
        extra: u8,
        fewer: u8,
        one_exempt: bool,
        boost: bool,
    },
    ChooseYoungerClan,
    /// Own ash ally/retainer burned from play
    /// since last turn (`PlayCtx::ash`; D1).
    OwnAshMinionCardBurnedSinceLastTurn,
    /// Library or crypt card name in play or any ash (D1).
    NameInPlayOrAsh,
    /// Unique vampire in any ash + X blood (`PlayCtx::ash`, `PlayCtx::x`; D1).
    AnyAshUniqueVampireWithBlood,
    /// X + `more` points allocated among minions; X >= 0 (LSJ 20030502).
    XPointsAmongMinions {
        more: u8,
    },
    RemoveFromAnyAsh {
        of: CardFilter,
    },
    /// Any Discipline (legal no-op if already superior).
    Discipline,
    /// Superior Discipline on another own ready vampire (rules-digest D1).
    OtherOwnReadySuperiorDiscipline,
    /// Mandatory distinct second target (`PlayCtx::picks`); masked if none.
    SecondTarget {
        paired: bool,
    },
    /// Any seat's `clan` vampire (or own playing
    /// as `clan`; ANK 20220816-2; spec §1.1.1).
    AnyVampireOfClan(&'static str),
    /// Card in any ash (`PlayCtx::ash`, crypt if `ash_crypt`; D1).
    AnyAshPick(AshPick),
    OwnContestedVampire,
    OwnContestedCard,
    /// Target card's destination minion per `Holder` (rules-digest D1).
    CardDestination(Holder),
    XHandCardsUpTo(u8),
    /// X matching cards in own ash, Pass
    /// ending, paid in blood (rules-digest D1).
    XOwnAshCards(CardFilter),
    /// X distinct matching cards in hand, Pass
    /// ending, paid in pool (LSJ 20001103).
    XHandCards(CardFilter),
    RemoveFromPreyAsh {
        of: CardFilter,
    },
    Clan,
    /// `min..=max` minions of any seat; masked if
    /// < `min`; directed at each pick's seat (D19).
    MinionPicks {
        filter: &'static [Requirement],
        min: u8,
        max: u8,
    },
    /// Political card in another seat's ash callable from hand now, RFG on
    /// resolution (LSJ 20050308, LSJ 20100725).
    OthersAshReferendum,
    /// Vampire in any uncontrolled region except
    /// target slot; directed at its owner if another's.
    UncontrolledSourceAny,
    /// Card in prey's uncontrolled region by slot (LSJ 20040728).
    PreySlot,
    XBloodToOneAboveIntercept,
    ActionCombatPlayedAshCard,
    XPoolUpTo(u8),
    XCountersAboveTargetCapacity,
    /// X blood up to actor's after fixed cost and cards held in hand.
    XBloodWithinHand,
}

impl Terms {
    /// Whether this term records a player-chosen amount in `PlayCtx::x`.
    pub const fn uses_x(self) -> bool {
        match self {
            Self::BloodRange { .. }
            | Self::UpToTargetBlood
            | Self::XBlood
            | Self::XBloodIn { .. }
            | Self::XBloodWithinHand
            | Self::XBloodToOneAboveIntercept
            | Self::XConvictions
            | Self::XUnlockedHeld(_)
            | Self::XHeldForTarget(_)
            | Self::UpToMargin(_)
            | Self::CopiesControlled
            | Self::XPool
            | Self::XPoolUpTo(_)
            | Self::XCounters
            | Self::XCountersAboveTargetCapacity
            | Self::XAnimalsInHand
            | Self::ActorGain
            | Self::HandCards(_)
            | Self::BoonPool
            | Self::TargetCapacity
            | Self::CommandPicks
            | Self::XMinionPicks { .. }
            | Self::AnyAshUniqueVampireWithBlood
            | Self::XPointsAmongMinions { .. }
            | Self::XHandCardsUpTo(_)
            | Self::XHandCards(_)
            | Self::XOwnAshCards(_)
            | Self::Count { .. }
            | Self::LifeFromTarget => true,
            Self::OwnReadyUnlockedOfClan(_)
            | Self::BurnNamedInPlay(_)
            | Self::Discard { .. }
            | Self::DiscardAny { .. }
            | Self::AshCard
            | Self::CombatPlayedAshCard
            | Self::ActionCombatPlayedAshCard
            | Self::PreyAshPair
            | Self::PreyAshCard
            | Self::VampireToHoldTarget { .. }
            | Self::AnyAshAlly
            | Self::AnyAshBurnedAlly
            | Self::EmployFromHand(_)
            | Self::EmployFromHandIgnoring(_)
            | Self::RecruitOrEmployFromHand
            | Self::DirectedHandCard
            | Self::EquipFromHand { .. }
            | Self::StrikeFromHand(_)
            | Self::TauntPair
            | Self::OptionalSecondTarget { .. }
            | Self::OwnOfClan { .. }
            | Self::OwnAllyOfSubtype(_)
            | Self::AnyBlackHandVampire
            | Self::CirclePicks(_)
            | Self::OwnOtherMinionsUpTo(_)
            | Self::SuperiorDiscipline
            | Self::ActorSuperiorDiscipline
            | Self::AnyDiscipline
            | Self::InferiorDiscipline
            | Self::OwnAshVampire
            | Self::OwnAshBurnedVampire { .. }
            | Self::OwnUncontrolled(_)
            | Self::AshCards(_)
            | Self::HoldCardOfTarget
            | Self::NamePlayedThisCombat
            | Self::DiscardSameName(_)
            | Self::ActingHandCard(_)
            | Self::NamedReferendum
            | Self::AnyCardName
            | Self::ChooseYoungerClan
            | Self::OwnAshMinionCardBurnedSinceLastTurn
            | Self::NameInPlayOrAsh
            | Self::RemoveFromAnyAsh { .. }
            | Self::Discipline
            | Self::OtherOwnReadySuperiorDiscipline
            | Self::SecondTarget { .. }
            | Self::AnyVampireOfClan(_)
            | Self::AnyAshPick(_)
            | Self::OwnContestedVampire
            | Self::OwnContestedCard
            | Self::CardDestination(_)
            | Self::RemoveFromPreyAsh { .. }
            | Self::Clan
            | Self::MinionPicks { .. }
            | Self::OthersAshReferendum
            | Self::UncontrolledSourceAny
            | Self::PreySlot => false,
        }
    }

    /// Whether `PlayCtx::ash` names a crypt card (`ash_crypt` breaks ties for
    /// terms that accept either library or crypt ash cards).
    pub const fn ash_is_crypt(self, ash_crypt: bool) -> bool {
        match self {
            Self::OwnAshVampire
            | Self::OwnAshBurnedVampire { .. }
            | Self::AnyAshUniqueVampireWithBlood
            | Self::NameInPlayOrAsh => true,
            Self::AnyAshBurnedAlly | Self::AnyAshPick(_) | Self::PreyAshCard => ash_crypt,
            Self::BloodRange { .. }
            | Self::UpToTargetBlood
            | Self::XBlood
            | Self::XBloodIn { .. }
            | Self::XConvictions
            | Self::XUnlockedHeld(_)
            | Self::XHeldForTarget(_)
            | Self::UpToMargin(_)
            | Self::CopiesControlled
            | Self::OwnReadyUnlockedOfClan(_)
            | Self::BurnNamedInPlay(_)
            | Self::Discard { .. }
            | Self::DiscardAny { .. }
            | Self::Count { .. }
            | Self::LifeFromTarget
            | Self::AshCard
            | Self::CombatPlayedAshCard
            | Self::PreyAshPair
            | Self::VampireToHoldTarget { .. }
            | Self::XPool
            | Self::XCounters
            | Self::AnyAshAlly
            | Self::EmployFromHand(_)
            | Self::EmployFromHandIgnoring(_)
            | Self::RecruitOrEmployFromHand
            | Self::DirectedHandCard
            | Self::EquipFromHand { .. }
            | Self::StrikeFromHand(_)
            | Self::TauntPair
            | Self::OptionalSecondTarget { .. }
            | Self::OwnOfClan { .. }
            | Self::OwnAllyOfSubtype(_)
            | Self::XAnimalsInHand
            | Self::AnyBlackHandVampire
            | Self::CirclePicks(_)
            | Self::OwnOtherMinionsUpTo(_)
            | Self::SuperiorDiscipline
            | Self::ActorSuperiorDiscipline
            | Self::AnyDiscipline
            | Self::InferiorDiscipline
            | Self::ActorGain
            | Self::HandCards(_)
            | Self::BoonPool
            | Self::TargetCapacity
            | Self::OwnUncontrolled(_)
            | Self::AshCards(_)
            | Self::CommandPicks
            | Self::HoldCardOfTarget
            | Self::NamePlayedThisCombat
            | Self::DiscardSameName(_)
            | Self::ActingHandCard(_)
            | Self::NamedReferendum
            | Self::AnyCardName
            | Self::XMinionPicks { .. }
            | Self::ChooseYoungerClan
            | Self::OwnAshMinionCardBurnedSinceLastTurn
            | Self::XPointsAmongMinions { .. }
            | Self::RemoveFromAnyAsh { .. }
            | Self::Discipline
            | Self::OtherOwnReadySuperiorDiscipline
            | Self::SecondTarget { .. }
            | Self::AnyVampireOfClan(_)
            | Self::OwnContestedVampire
            | Self::OwnContestedCard
            | Self::CardDestination(_)
            | Self::XHandCardsUpTo(_)
            | Self::XOwnAshCards(_)
            | Self::XHandCards(_)
            | Self::RemoveFromPreyAsh { .. }
            | Self::Clan
            | Self::MinionPicks { .. }
            | Self::OthersAshReferendum
            | Self::UncontrolledSourceAny
            | Self::PreySlot
            | Self::XBloodToOneAboveIntercept
            | Self::ActionCombatPlayedAshCard
            | Self::XPoolUpTo(_)
            | Self::XCountersAboveTargetCapacity
            | Self::XBloodWithinHand => false,
        }
    }
}

/// What `Terms::AnyAshPick` names in an ash heap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum AshPick {
    /// Mortal ally, retainer, or imbued
    /// (rules-digest §3.6; ANK 20200203-2: ghouls are not).
    Mortal,
    /// Minion or retainer burned from play since player's last turn
    /// (LSJ 20020429, ANK 20210813).
    BurnedSinceYourLastTurn,
    /// Non-unique equipment, including locquipment.
    NonUniqueEquipment,
    MinionOrRetainer,
    /// Library card of this type burned from
    /// play since last turn (LSJ 20011216-1).
    BurnedSinceYourLastTurnOf(crate::library::CardType),
    /// Crypt vampire (not imbued); created
    /// vampires are library cards (LSJ 20020115).
    Vampire,
    /// Minion burned from play since last turn
    /// in another seat's ash (LSJ 20020429).
    OthersMinionBurnedSinceYourLastTurn,
    OthersNonLocationEquipment {
        unique: bool,
    },
}

/// Who may receive the card `Effect::TargetCardToChosen`
/// moves (rules-digest D28).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Holder {
    ReadyMinion,
    Vampire,
    Ally,
    /// Any seat's minion on whom the card is playable, not older vampire.
    WherePlayable,
    /// Own vampire (incl. torpor); controller checked where chosen.
    OwnVampire,
}

impl Holder {
    pub fn admits(self, v: &crate::state::Minion) -> bool {
        match self {
            Holder::ReadyMinion => v.ready(),
            Holder::Vampire => v.is_vampire() && v.in_play,
            Holder::Ally => v.is_ally() && v.in_play,
            Holder::WherePlayable => v.in_play,
            Holder::OwnVampire => v.is_vampire() && v.in_play,
        }
    }
}

/// Stakes for `Effect::RockPaperScissors`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum RpsStakes {
    /// Tie: each discards `tie_random` at random;
    /// else loser discards hand (all replaced).
    Hands { tie_random: u8 },
    /// Winner steals `stake` pool; each tie raises by `raise`.
    Pool { stake: u8, raise: u8 },
}

/// Bonus lasting on a minion until an expiry (`Minion::timed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Lasting {
    Stealth(i8),
    Strength(i8),
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    Superior(crate::StaticStr),
    AggravatedHands,
    Bleed(i8),
    /// Unlocks in `next_turn` (`Expiry::EndOfTurn` only;
    /// `unlock_at_end_of_turn`).
    UnlockAtEndOfTurn,
    MayUnlockAfterMinionPhase,
    PlaysAsVampire(AsVampire),
    /// Maneuvers/presses only from cards requiring one of these.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    Hobbled(crate::StaticSlice<crate::StaticStr>),
    /// Once after successful action while of
    /// `sect`, may burn `blood` to unlock.
    MayUnlockForBloodAfterSuccess {
        blood: u8,
        sect: Sect,
    },
    Votes(i8),
    /// Cards requiring any Discipline cost n fewer
    /// blood (D29: played mode; rules-digest D29).
    DisciplineBloodOff(u8),
    Sidelined,
    /// +n strength while life >= `life`, read live.
    StrengthWhileLifeAtLeast {
        life: u8,
        n: i8,
    },
    PlaysDisciplineAs {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        discipline: crate::StaticStr,
        superior: bool,
    },
    CannotBlock,
    CastsNoVotes,
    /// +1 Discipline level (lower case), capped at superior, no capacity.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    DisciplineLevel(crate::StaticStr),
    FirstRoundSorceryStrikes,
    NoBleedOrPolitical,
    ImmuneNonAggravated,
    /// Treated as a mortal ally for the current action (blood = life).
    AsMortalAlly,
    Expelled,
}

/// Zones a search onto a card takes from (`Effect::SearchStore`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum StoreFrom {
    Library,
    LibraryAndAsh,
    /// Exactly n while any exist, from hand
    /// (replaced), ash, and library (ANK 20220903).
    HandAshOrLibrary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum BornClan {
    Sire,
    Of(&'static str),
    Clanless,
}

/// Printed bands by revealed crypt card's clan and cost
/// (`RevealPreyCryptTopBands`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct CryptBands {
    pub clan: &'static str,
    pub clan_burn: u8,
    pub low_below: u8,
    pub low_gain: u8,
    pub high_above: u8,
    pub bleed: i8,
    pub stealth: u8,
    pub high_burn: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum AllyBar {
    None,
    All,
    NonMortal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum VampireBar {
    None,
    YoungerThanActing,
    CapacityBelow(u8),
}

/// Aim clause triggered when strike damage is inflicted (`Effect::AimOnHit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum AimHit {
    /// No additional strikes or presses this round (LSJ 20011214-5).
    NoAdditionalNorPress,
    MaySetNextRange,
    StrengthThisAction(i8),
    MayBurnWeapon,
    ManeuversPressesOnlyRequiring(&'static [&'static str]),
    /// Struck vampire skips normal unlock at next unlock phase (LSJ 20050114).
    VampireSkipsNextUnlock,
}

/// Who gets the optional press of `Effect::RoundPressByDamage`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum DamagePress {
    OpposingIfHit,
    /// Combatant whose strikes inflicted more damage (prevented or not).
    MoreDamage,
}

impl From<Option<MinionId>> for Target {
    fn from(m: Option<MinionId>) -> Target {
        match m {
            Some(m) => Target::Minion(m),
            None => Target::None,
        }
    }
}

/// Requirement met once/game via
/// `Stat::MeetsRequirementsOncePerGame`: clan, sect, title, trait
/// (LSJ 20081120-1), or path/slave/circle (owner, 2026-11-12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
pub enum MetKey {
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_str"))]
    Clan(crate::StaticStr),
    Sect(Sect),
    Title(TitleClass),
    BlackHand,
    Seraph,
    Flight,
    /// Nondescript "X votes" title; meets "titled" only (ANK 20211019).
    Votes,
    Slave,
    Circle,
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_str"))]
    Path(crate::StaticStr),
    /// "Non-" requirements count as vampire traits (LSJ 20081120-1).
    Untitled,
    NotRedList,
    NotSterile,
}

/// Specific title classes for "a titled vampire" (LSJ 20050128).
pub(super) const SPECIFIC_TITLES: &[TitleClass] = &[
    TitleClass::Primogen,
    TitleClass::Prince,
    TitleClass::Baron,
    TitleClass::Justicar,
    TitleClass::InnerCircle,
    TitleClass::Archbishop,
    TitleClass::Bishop,
    TitleClass::Priscus,
    TitleClass::Cardinal,
    TitleClass::Regent,
    TitleClass::Magaji,
];

impl TitleClass {
    /// Sect a title implies when met as if (LSJ 20050128).
    pub fn sect(self) -> Option<Sect> {
        match self {
            TitleClass::Primogen
            | TitleClass::Prince
            | TitleClass::Justicar
            | TitleClass::InnerCircle => Some(Sect::Camarilla),
            TitleClass::Baron => Some(Sect::Anarch),
            TitleClass::Archbishop
            | TitleClass::Bishop
            | TitleClass::Priscus
            | TitleClass::Cardinal
            | TitleClass::Regent => Some(Sect::Sabbat),
            TitleClass::Magaji => Some(Sect::Laibon),
            TitleClass::Any => None,
        }
    }
}
