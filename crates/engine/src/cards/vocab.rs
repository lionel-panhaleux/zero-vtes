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

/// Play windows: the names of data/window-matrix-reviewed.csv, plus the
/// in-play ability hooks the engine opens (`UnlockPhaseAny`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Window {
    MasterPhase,
    CardAsPlayed,
    DiscardPhase,
    ActionDeclare,
    ActionDeclarePolitical,
    ActionDeclareEquip,
    /// An imbued's action to get a power (rulebook "Appendix: Imbued
    /// Rules" 3: +1 stealth, as equipment).
    ActionDeclarePower,
    /// The active Methuselah's unlock phase: a conviction played on one of
    /// their imbued, from hand or ash heap (rulebook "Appendix: Imbued
    /// Rules" 2).
    UnlockConviction,
    ActionDeclareRecruit,
    ActionDeclareEmploy,
    ActionAsAnnounced,
    /// As the action is announced, for a Methuselah other than the acting
    /// one, after the acting one's own as-announced effects (Screamer, LSJ
    /// 20081105).
    ReactionAsAnnounced,
    ActionDuring,
    ActionStealthIntercept,
    ActionBlockAttempt,
    ActionBlocked,
    ActionBlocksDeclined,
    ActionWouldBeSuccessful,
    ActionAfterResolution,
    ActionAfterCombat,
    /// After a diablerie, before its blood hunt (Slake the Thirst; ANK
    /// 20201228).
    ActionAfterDiablerie,
    /// Before a combat Psyche! queued with the acting vampire (Obedience;
    /// LSJ 19991025).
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
    /// After the preventions, damage about to send the opposing vampire to
    /// torpor (Decapitate [POT]).
    CombatGoingToTorpor,
    CombatPress,
    CombatEndOfRound,
    CombatWouldEnd,
    CombatUntimed,
    /// Both strikes chosen, before they resolve, for a card triggered by
    /// the opposing strike (Rötschreck; LSJ 19990217).
    CombatBeforeResolution,
    /// The first strike announced, before the second is chosen
    /// (`Step::BetweenStrikes`): Rötschreck, before or after the vampire's
    /// own strike (LSJ 19990217).
    CombatStrikeAnnounced,
    /// A Methuselah with no pool, before the oust applies (Life Boon).
    Ousting,
    /// Control of a minion about to change, before it does: its
    /// controller's (The Diamond Thunderbolt; `crate::control`).
    ControlAboutToChange,
    /// A passed blood hunt about to burn its vampire, before it does:
    /// another Methuselah's (Redline; `crate::control`).
    BloodHuntWouldBurn,
    /// A ready titled vampire about to be burned or sent to torpor
    /// (Leadership Vacuum; `Interrupt::ReadyTitledLeft`).
    ReadyTitledLeft,
    /// In-play ability hook: during any Methuselah's unlock phase.
    UnlockPhaseAny,
    /// In-play ability hook: during the host's controller's unlock phase
    /// (Vessel).
    UnlockPhaseOwn,
    /// The active Methuselah's discard phase, for an ability spending a
    /// discard phase action (Ayse Dhanial): no "during", not once per phase.
    DiscardPhaseAction,
    /// In-play ability hook: during the controller's influence phase, once
    /// per phase per copy (Arcane Library).
    InfluencePhaseOwn,
    /// The controller's influence phase, for an ability spending transfers
    /// (Wider View): no "during", as often as the transfers last.
    Transfers,
    /// In-play ability hook: any decision point where the controller holds
    /// the impulse (ANK 20200616), except the as-played window (rules-qa
    /// 2.4).
    AnyImpulse,
    /// In-play ability hook: another Methuselah's minion phase, as they
    /// declare its end (rules-qa 7.9; Enkil Cog, rules-qa 49.6).
    OthersMinionPhaseEnd,
    /// Another Methuselah's discard phase, once each per copy (Giotto
    /// Verducci; rules-qa 6.6).
    OthersDiscardPhase,
    /// Another Methuselah's influence phase, offered in the rotation that
    /// closes it (Gather; ANK 20240118).
    OthersInfluencePhase,
    /// A vampire about to go to torpor, before it does: another
    /// Methuselah's (Minor Boon; `crate::control`).
    GoingToTorpor,
    /// The active Methuselah's influence phase, after they moved a vampire
    /// to their ready region (Proxy Kissed): offered in the phase's own
    /// request.
    InfluencedOut,
    /// A block attempt about to succeed, before the blocker locks or any
    /// "if blocked" effect: its controller only (Lesser Boon;
    /// `Interrupt::BlockWouldSucceed`).
    BlockWouldSucceed,
    /// An ally about to be burned in combat, before it is: any
    /// Methuselah's answer (Left for Dead; `crate::control`).
    AllyWouldBurnInCombat,
    /// A vampire about to be burned, but by a blood hunt: its controller's
    /// card replacing the burn (Abandoning the Flesh; `BurnWait`).
    VampireWouldBurn,
    /// A minion about to be burned but by a diablerie or a blood hunt: any
    /// Methuselah's card replacing the burn (Consume the Dead; `BurnWait`;
    /// rules-qa 122.1).
    MinionWouldBurn,
    /// After the preventions, a hand or melee weapon strike's damage about
    /// to land, for its striker (Twisting the Knife; `Step::DamageLanding`).
    CombatDamageLanding,
}

impl Window {
    /// A phase window: an ability here is once per phase per copy
    /// (rules-qa 6.6).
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
            | ActionAfterCombat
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
            "ACTION_AFTER_COMBAT" => ActionAfterCombat,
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
    /// The Methuselah, no minion (masters, events).
    Methuselah,
    /// The acting minion (action modifiers).
    ActingMinion,
    /// A ready unlocked minion of another Methuselah (reactions); locked
    /// too with a wake or the mode's `LockedActor`.
    ReactingMinion,
    /// A ready unlocked minion of the active Methuselah acting with this
    /// card (actions, equipment, allies, retainers).
    ActingCandidate,
    /// The host minion of a card in play (in-play abilities).
    Host,
    /// The controller of a card in play, no minion: the ability picks a
    /// `target` (a hunting ground's vampire).
    Controller,
    /// The prey of a card in play's controller, no minion (419 Operation).
    ControllersPrey,
    /// The player's minion in combat; ready, but in the end-of-round window
    /// a minion being burned or sent to torpor may still play.
    Combatant,
    /// An ability's host, in combat or not, torpor included, used for its
    /// controller's combatant, to which the effects apply (Opikun).
    ForOwnCombatant,
    /// The acting minion for its controller, a reacting minion for others
    /// (Scalpel Tongue, Ominous Chorus).
    ActingOrReactingMinion,
    /// Another ready minion of the acting Methuselah, locked or not (Cloak
    /// the Gathering [OBF], Veil the Legions; LSJ 19990425).
    OtherOwnMinion,
    /// A ready minion out of the combat of another of its controller's
    /// minions, to which the effects apply (Touch of Valeren [FOR], Winged
    /// Second).
    OwnOutOfCombat,
    /// The controller of the card's chosen vampire, in play (The Rack; ANK
    /// 20200130-2).
    ChosenController,
    /// A master played for a ready unlocked minion of its player, which
    /// meets its requirements and pays its costs (Piper).
    MasterForMinion,
    /// Any ready vampire of the user (Carver's Meat Packing and Storage).
    AnyReadyVampire,
    /// The minion in combat with the card's bearer, the card the target
    /// (Kaymakli Fragment).
    OpposingCombatant,
    /// An unlocked vampire out of the combat, any Methuselah's (Martyr's
    /// Resilience; ANK 20181101), in torpor too (LSJ 20020416).
    UnlockedOutOfCombat,
    /// The vampire whose text it is, or a card's host, out of the combat,
    /// acting on it: any Methuselah's combat (Randall, Maman Boumba,
    /// Abjure; rules-qa 98.2).
    HostOutOfCombat,
    /// A card's host in the combat or out of it, acting on it with the
    /// others' prevention: any Methuselah's combat (Draeven Softfoot).
    HostAnyCombat,
    /// The prey of the controller of the vampire whose text it is, the
    /// vampire the host (Keith Moody).
    HostControllersPrey,
    /// The predator of the controller of the vampire whose text it is, the
    /// vampire the host (Jacob, The Glitch).
    HostControllersPredator,
    /// A ready unlocked minion of another Methuselah than the controller of
    /// the vampire whose text it is, acting with it, the vampire the host
    /// (Calebros).
    OtherMethuselahsMinion,
    /// As `OtherMethuselahsMinion`, its own Methuselah's minions included
    /// (Calvin Cleaver).
    AnyMethuselahsMinion,
    /// A vampire of another Methuselah than the controller of the vampire
    /// whose text it is, in torpor too, using it outside an action of its
    /// own, the vampire the host (Mustafa).
    OtherMethuselahsVampire,
    /// Any Methuselah's vampire out of the current combat, locked or in
    /// torpor too (Bliss; ANK 20181101, LSJ 20020416).
    OutOfCombatVampire,
    /// The Methuselah the vampire whose text it is bleeds, as the bleed
    /// resolved (after redirects), the vampire the host (Alex Wilkins).
    BledMethuselah,
    /// As `OtherMethuselahsVampire`, its own Methuselah's vampires included
    /// (Johan Wrede).
    AnyMethuselahsVampire,
    /// The vampire whose burn waits on its controller (`BurnWait`), in
    /// torpor too, if the card's type fits: a combatant, or during another
    /// Methuselah's action, unlocked or woken (Abandoning the Flesh; D18).
    BurningVampire,
    /// The vampire a passed blood hunt would burn, as its controller answers
    /// the burn (Lay Low; ANK 20170531).
    HuntedVampire,
    /// Any Methuselah but the vampire's controller, no minion; the vampire
    /// the ability's host (Chas Giovanni Tello: "any other Methuselah can").
    OtherMethuselahOfHost,
    /// As `OutOfCombatVampire`, an ally too (Nosferatu Putrescence: "you may
    /// play this card even if you are not involved"; ANK 20181101).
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
    /// The effective title of one of these classes (Carthage Remembered).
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
    /// The target Methuselah (Cold Amber's Hold).
    Target,
    /// The acting minion's controller (Chiram's, Elder Michaelis's Hold).
    ActingController,
    /// The Methuselah whose turn it is (Regarhagan's Hold).
    Active,
}

/// An ammo card's effect on a gun for the rest of a combat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Ammo {
    /// Once each round, striking with it, an optional additional strike
    /// (limited), only with it.
    CaselessRounds,
    /// +`close` damage at close range, +`long` at long (negative: less),
    /// each strike (Scattershot, Manstopper Rounds).
    DamageByRange { close: i8, long: i8 },
    /// +n aggravated damage beside the gun's own each strike, the gun burned
    /// once its strike resolved (Dragon's Breath Rounds; LSJ 20030419-2).
    AggravatedDamage { n: u8 },
}

/// What a minion may hold only one of (a vehicle, a Kevlar Vest).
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
    /// A melee weapon (Castiel: "does not have a melee weapon";
    /// `is_melee_weapon`).
    MeleeWeapon,
    /// A gun, printed or one in play (`is_gun`: Suppressing Fire's "with a
    /// gun").
    Gun,
}

/// A minion's permission to play cards "as a vampire": an ally's, a
/// vampire's from a card it bears (Bestow Vigor).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub struct AsVampire {
    /// The basic Disciplines it meets.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    pub disciplines: crate::StaticSlice<crate::StaticStr>,
    /// Its capacity for the cards it so plays (1 unless printed).
    pub capacity: u8,
    /// Only non-action cards (Spectral Servitor).
    pub non_action: bool,
    /// Only non-ally cards (Nocturn).
    pub non_ally: bool,
    /// The sect it plays them as: Independent (rulebook "Allies"), or the
    /// printed one ("as an Anarch vampire", Vivienne Géroux).
    pub sect: Sect,
    /// Only strike cards (Ghouled).
    pub strike_only: bool,
    /// Once each combat (Ghouled; `Minion::as_vampire_spent`).
    pub once_per_combat: bool,
    /// Only cards played as combat cards (Reanimated Corpse).
    pub combat_only: bool,
    /// Once each turn, any player's (Ananasi Vampirephile;
    /// `Minion::as_vampire_turn`; ANK 20180719-4).
    pub once_per_turn: bool,
    /// "X or Y": one of its Disciplines for a combo card, never both
    /// (Samuel Haight, Talaq, Grey Thorne; LSJ 20011217); "and/or" grants
    /// both (Herald of Topheth).
    pub one_of_combo: bool,
}

// A layer's hash: `combat_only`, `once_per_turn`, `one_of_combo` written
// only when set, the
// games' state hashes (the fuzz goldens) unchanged by the field
// (docs/hazards.md).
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

/// When a retainer's close-range damage applies: its employer meeting
/// `who`, against the acting minion only with `vs_acting`. Hashed only
/// when it is not `ALWAYS` (a `Modifier` field, `AsVampire`'s way).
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

/// The trait printed text names the bearer by ("this Ravnos"), read on the
/// current bearer: one without it gets nothing (rules-qa 9.1).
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
    /// While it has no title, read live (Bloodbath; LSJ 19970224).
    Untitled,
    /// While it holds a title of the class, Vlad Tepes meeting any (No
    /// Secrets From the Magaji; PIB 20150306).
    Title(TitleClass),
    /// An ally, never a vampire ("this ally": Orb of Ulain).
    Ally,
    /// Of the clan while it holds this very title, effective (Praxis
    /// Seizure: Barcelona; TOM 19960210, advanced rules §5.8.1).
    ClanTitled {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        title: crate::crypt::Title,
    },
    /// A vampire, never an ally ("this vampire": The Textbook Damnation;
    /// LSJ 20101230, rules-qa 121.179).
    Vampire,
    /// While its controller's prey controls a ready vampire of one of these
    /// clans, read live (Jackal).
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
    /// A library card whose printed disciplines name this one.
    Discipline(&'static str),
    /// A card of this type bearing this label ("a master archetype card").
    Labeled(CardType, crate::library::Label),
    /// An equipment bearing none of these labels, a locquipment not one
    /// (only a location once in play, spec §1.3.1).
    EquipmentWithout(&'static [crate::library::Label]),
    /// An equipment card bearing none of these labels, a locquipment
    /// included: read as played, for its cost (Marie Faucigny; LSJ
    /// 20080114, 20080109).
    EquipmentCardWithout(&'static [crate::library::Label]),
    /// A card requiring a Discipline, any one (Aniel).
    RequiresDiscipline,
    /// An ally or retainer card.
    AllyOrRetainer,
    /// A location (a locquipment in play included, spec §1.3.1).
    Location,
    /// A master location, not a locquipment (Danylo; LSJ 20080114).
    MasterLocation,
    /// A melee weapon (`is_melee_weapon`), Weighted Walking Stick included.
    MeleeWeapon,
    /// A non-unique equipment card.
    NonUniqueEquipment,
    /// A card costing at most n pool (a blood or no cost: 0 pool).
    PoolCostAtMost(u8),
    /// Any card bearing this label (a ghoul ally or retainer).
    HasLabel(crate::library::Label),
    /// A card requiring this clan ("an ally requiring Hecata").
    Clan(&'static str),
    /// A card of this name ("a card named Golconda: Inner Peace").
    Named(&'static str),
    /// A card of one of these names.
    NamedAny(&'static [&'static str]),
    /// A minion card: any library card but a master or an event (rules-qa
    /// 60.3).
    MinionCard,
    /// An action card: an action, political action, ally, equipment or
    /// retainer card (rules-qa 60.4; ANK 20200813-2).
    ActionCard,
    /// Concealed Weapon's: a non-unique weapon whose regular strike (at
    /// strength 1, LSJ 20020821) is neither aggravated nor 4 or more; its
    /// cost is checked against the state (`equippable_from_hand`).
    ConcealableWeapon,
    /// A card that requires an imbued, a creed or a virtue: a power or a
    /// conviction, a card of a creed or a virtue (the crypt's imbued's),
    /// or one a mode of which requires an imbued (Unity).
    RequiresImbued,
    /// A card of this type printing this Discipline requirement (Academia
    /// de Campeões: combat cards requiring Potence).
    TypeRequiring(CardType, &'static str),
    /// A card whose printed pool and blood costs are each at most n, free
    /// included, an X cost never (New Management, Bulscu).
    CostAtMost(u8),
    /// A minion card (rules-qa 60.3) printing this Discipline requirement
    /// (Spirit Summoning Chamber: "a minion card that requires [tha]").
    MinionCardRequiring(&'static str),
    /// A library card neither unique nor a master (Clio's Kiss [tem]).
    NonUniqueNonMaster,
    /// A weapon whose damaging strike is ranged (Projectile; LSJ
    /// 20050224-3).
    RangedWeapon,
    /// An action card one of whose modes bleeds (Scrying of Secrets: "action
    /// cards that can be used to bleed").
    BleedActionCard,
    /// A card not requiring this clan (Haunt [NEC]; the clan exactly,
    /// rules-qa 121.54).
    NotClan(&'static str),
    /// A card printing a clan requirement, any (Al-Ashrad: "a location
    /// requiring a clan").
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
    /// Its damage is aggravated (Petra, the opponent read by the
    /// requirements).
    AggravatedDamage,
    /// Its hand strikes' damage is aggravated (Nizzam al-Latif).
    AggravatedHandStrikes,
    /// Optional presses in the first round of each combat (Shaggydog).
    FirstRoundPress,
    /// Frenzy cards cannot be played on it (Laecanus).
    FrenzyImmune,
    /// Damage its melee weapon strikes inflict more (Nuriel).
    MeleeDamage,
    /// Environmental damage each opposing minion takes each round at close
    /// range (Mambo Jeanne).
    EnvironmentalClose,
    /// Prisci ballots, cast with its votes, titled or not (Gratiano; LSJ
    /// 20040519).
    Ballots,
    /// Any positive total bars its block attempts (Monçada).
    CannotBlock,
    /// Blood gained after any political action's referendum it cast no
    /// vote or ballot in (Alvaro, The Scion of Angelica).
    BloodIfAbstained,
    /// Pool a directed action at it costs more, paid by the acting
    /// Methuselah as it resolves (Ambrosio Luis Monçada).
    DirectedAtCostsPool,
    /// Blood burned by a vampire pressing to continue combat with it (Petra).
    ContinuePressToll,
    /// It cannot press to end combat (Don Michael Antonio Giovanni).
    NoPressToEnd,
    /// It cannot use presses to continue combat (Mukhtar Bey).
    NoPressToContinue,
    /// The controller of an older vampire it diablerizes burns n pool
    /// (Sandra White).
    PoolBurnAfterOlderDiablerie,
    /// Sent to torpor or burned in combat, it burns, the opposing minion's
    /// controller gaining n pool (Hector Trelane).
    PoolToOpponentIfBurnedInCombat,
    /// It cannot act once any minion has acted this turn (Gharston Roland).
    NoActionAfterAnother,
    /// Contracts cannot be placed on it (Iliana).
    NoContractsOn,
    /// Minions opposing it in combat cannot use weapons (Count Germaine).
    OpponentsNoWeapons,
    /// It cannot commit diablerie (Ferox).
    CannotDiablerize,
    /// Its damage-dealing strikes inflict +n damage (Harry Reese, against
    /// the opponent its requirements read; Reverend Blackwood, the strike
    /// card's Disciplines).
    StrikeDamage,
    /// It burns n blood when blocked, the blocker still ready at the end of
    /// the action (Spider).
    BurnsIfBlockerReady,
    /// It cannot rescue other vampires from torpor (Boss Callihan).
    CannotRescue,
    /// It cannot maneuver to long range (Pedro Cortez).
    NoManeuverToLong,
    /// While it is in play, any incapacitated imbued may leave the region
    /// for 2 conviction in any unlock phase (Jennie "Cassie247" Orne).
    GrantsImbuedRecovery,
    /// Other Methuselahs' actions targeting it cost n more blood or life,
    /// paid by the acting minion as they resolve (François "Warden" Loehr).
    TargetedCostsBlood,
    /// Other Methuselahs' actions directed at it cost n additional blood,
    /// as Chanjelin Ward's (`GameState::targeted_surcharge`): an ally
    /// never pays it (Étienne Fauberge; LSJ 20030815, rules-qa 73.5).
    DirectedCostsBlood,
    /// A card matching the requirements played on it by another than
    /// itself costs n less blood or pool (Guillermo Arsuaga's haven
    /// "played on" him; `GameState::played_on_cost_off`).
    CostOffPlayedOn,
    /// No equip action, no equipment taken (Enkidu, The Noah; LSJ
    /// 20050315), a location in play aside.
    NoEquipment,
    /// It unlocks at the end of the turn after a successful employ (Enkidu,
    /// The Noah).
    UnlockAfterEmploy,
    /// An extra draw on playing a card the requirements match (Ira Rivers).
    ExtraDrawOnPlay,
    /// After replacing such a card, its controller may draw 1 more (Duality).
    ExtraDrawOnReplace,
    /// After another Methuselah plays a master card, its controller may
    /// draw 1, discarding after (Sascha Vykos; ANK 20190606-2).
    DrawAfterOthersMaster,
    /// Each hand strike landing the round after one landed gives the
    /// opponent a pox counter (Smallpox Griet; PIB 20141210).
    PoxOnConsecutiveHandDamage,
    /// Once each combat, its damage landing gives the opponent 1 of its
    /// Methuselah's corruption counters (Elie Sansaricq).
    CorruptOnDamageOncePerCombat,
    /// Damage of its gun strikes at long range (Joaquin Murietta).
    GunDamageAtLong,
    /// Animal retainers lose their text while it acts or is in combat
    /// (Midget).
    AnimalRetainersLoseText,
    /// Blood it can gain after diablerizing an older vampire (Marta).
    BloodAfterOlderDiablerie,
    /// Burned once it has gone to torpor, its torpor riders fired (Julius).
    BurnedAfterTorpor,
    /// Of the bearer's bleeds.
    Bleed,
    /// Of the bearer's actions.
    Stealth,
    /// Of the bearer's block attempts.
    Intercept,
    /// Of the minion's strikes: added to its strength of 1 or to a strength
    /// an effect sets (spec §4.4.1).
    Strength,
    /// Votes the vampire can cast (only while ready).
    Votes,
    /// Votes once a Methuselah burned the Edge for a vote in the referendum
    /// (Tyler McGill).
    VotesAfterEdgeBurned,
    /// Damage the opposing minion inflicts is reduced to 0 (Saulot, The
    /// Wanderer, against Baali; `GameState::damage_reduction`).
    NoDamageFromOpponent,
    /// Immune to the damage the opposing minion inflicts: none lands, but
    /// it is inflicted (Carolina Vález: allies; Helena: demons;
    /// `GameState::damage_immune`).
    DamageImmuneFromOpponent,
    /// Its controller's hand size.
    HandSize,
    /// The damage of its ranged strikes, at either range (Noluthando).
    RangedStrikeDamage,
    /// The blood or life its ranged strikes steal, at either range (The
    /// Dracon).
    RangedStrikeSteal,
    /// Blood or life its stealing strikes steal more, at any range, the
    /// strike card read (`PrintedCtx::card`: Ardan Lane's [tha]).
    StrikeSteal,
    /// The combat cards it plays are not replaced until its controller's
    /// next unlock phase (Nedal, The Careless).
    CombatCardsHeldUntilUnlock,
    /// Its controller's discard phase actions, read as the discard phase
    /// begins (Sreelekha).
    DiscardPhaseActions,
    /// A press (mandatory) each combat, only usable to continue combat
    /// (Adrino Manauara).
    MandatoryContinuePress,
    /// Optional presses each combat (Serhat Gunde: "1 optional press each
    /// combat").
    CombatPress,
    /// Starting life of the zombies its controller recruits or employs
    /// (Ashur-uballit, while ready).
    ZombieStartingLife,
    /// Of its votes cast against a blood hunt referendum (Jason "Son"
    /// Newberry).
    VotesAgainstBloodHunt,
    /// Votes in favor of a blood hunt referendum called on it, counted as
    /// the referendum is called (Styles Margs).
    BloodHuntVotesInFavor,
    /// While it is ready, blocking a wraith or zombie ally costs the top
    /// library card (Parijat, the Dark Oracle).
    WraithZombieBlockToll,
    /// Any positive total bars strike: combat ends (Faruq Abd al-Qadir's
    /// corrupted opponents).
    NoCombatEnds,
    /// Each vampire casting votes or ballots against a referendum it calls
    /// burns this much blood once results are tallied (Hartmut Stover;
    /// rules-qa 49.2: not a cost).
    AgainstCastersBurnBlood,
    /// Each Methuselah voting against a referendum it calls, by a minion
    /// too, burns this much pool once each, after the tally (Marcos Belegrad).
    AgainstMethuselahsBurnPool,
    /// Its controller's transfers, read as the influence phase begins
    /// (Ingrid Rossler).
    Transfers,
    /// Allies cannot block it (Stanislava): any positive total bars them.
    AlliesCannotBlock,
    /// Vampires with capacity n or less cannot block it (Rexton: 3).
    SmallVampiresCannotBlock,
    /// Any positive total, read with the minion attempting to block as the
    /// opponent, bars its attempt (Aisling Sturbridge: younger Tremere).
    CannotBeBlockedBy,
    /// Votes it casts in a blood hunt referendum, either side (Karsh).
    VotesInBloodHunt,
    /// Votes its controller gets more for burning the Edge for a vote
    /// (Fiorenza Savona).
    EdgeVoteBonus,
    /// Votes its controller gets more for burning a political action card
    /// for a vote (Fiorenza Savona).
    BurnVoteBonus,
    /// Its controller's investment cards' counters may pay the pool cost of
    /// equipping (Alan Sovereign, advanced; `CostSource::Investment`).
    InvestmentsPayEquip,
    /// The retainers of a minion opposing it in combat lose their text for
    /// that combat (Stanislava; rules-qa 49.3): any positive total.
    OpposingRetainersLoseText,
    /// Blood off its rescue from torpor, the rescued one its opponent, off
    /// the action's cost whoever pays it (Adelino; PIB 20110918).
    RescueDiscount,
    /// Blood or life a minion, its opponent, burns to attempt to block it
    /// (Sergio).
    BlockToll,
    /// Blood a vampire, its opponent, burns to vote against a referendum it
    /// calls (Alexander).
    VoteAgainstToll,
    /// Pool off a card it plays or puts in play, the card read by the
    /// printed predicates (Anne-Marie).
    PoolCostOff,
    /// Blood off such a card (Roger).
    BloodCostOff,
    /// Blood or pool off such a card, whichever it costs (Kuyén).
    CostOff,
    /// Its blood may pay up to n of the cost of a card its Methuselah
    /// plays, read by the printed predicates (Regina).
    BloodPaysCost,
    /// Any positive total bars directed actions (The Guardian).
    NoDirectedActions,
    /// Any positive total bars political actions (Bela).
    NoPoliticalActions,
    /// Intercept of a minion blocking it, read with the blocker as the
    /// opponent (Rutor: "Tzimisce get -1 intercept against Rutor";
    /// Gavrylo's allies and younger vampires).
    InterceptAgainst,
    /// Any positive total: no damage from retainers (Carolina Vález).
    NoRetainerDamage,
    /// Blood more it pays to keep contesting a title (Vasily).
    TitleContestToll,
    /// Any positive total bars its votes and ballots against a blood hunt
    /// (Troius).
    NoVotesAgainstBloodHunt,
    /// Any positive total bars its votes and ballots against the
    /// referendum, its requirements read with the caller (Samira); printed
    /// to `Opponent` on the calling vampire, the voters it reaches
    /// (Khay'tall).
    NoVotesAgainst,
    /// Blood its actions cost more, by kind and directedness (Daria,
    /// Marcellus): payable at announcement, paid first at resolution.
    ActionCost,
    /// Blood, or an ally's life, the opposing minion's strike cards cost
    /// more (Djeneba; `Engine::combat_card_surcharge`).
    StrikeCardToll,
    /// Blood, or an ally's life, each strike of the opposing minion costs
    /// more, but one aimed at a card on this one; it may choose not to
    /// strike (Lucian, the Perfect; `Engine::printed_strike_toll`).
    StrikesAgainstToll,
    /// Any positive total: it cannot hunt as normal, a card's hunt left to
    /// it (Kyoko Shinsegawa; `GameState::cannot_hunt`).
    CannotHunt,
    /// Once each turn, it may burn this much blood instead of locking for a
    /// successful block (Lucas Halton; `Interrupt::MayBurnForBlock`).
    MayBurnInsteadOfBlockLock,
    /// Any positive total: it does not lock to recruit an ally, and
    /// recruits one each turn at most (Marlena).
    RecruitsUnlockedOncePerTurn,
    /// Any positive total: its strikes with a gun are first strikes (Ruth
    /// McGinley).
    GunFirstStrike,
    /// Blood or pool its recruit ally actions of the card cost less, the
    /// action's only as Charisma's (Erichtho; LSJ 20090115-1).
    ActionRecruitCostOff,
    /// As it diablerizes, it unlocks and gains this much blood from the bank
    /// (Tyler).
    UnlockAndBloodOnDiablerie,
    /// Any positive total: at the end of its controller's discard phase,
    /// the cards discarded in it may go to the library, shuffled (Rachel
    /// Brandywine; `Interrupt::MayReturnDiscards`).
    DiscardsToLibrary,
    /// Any positive total makes the become-Anarch action free (Brunhilde).
    BecomeAnarchFree,
    /// Any positive total: its strikes resolve first (Elimelech).
    FirstStrike,
    /// Any positive total bars blocking or rushing the opponent (Reginald
    /// Moore).
    NoBlockOrRush,
    /// Blood a card it plays costs more, read by the printed predicates
    /// (Scout Youngwood).
    BloodCostMore,
    /// The controller of the minion in combat with this vampire plays with
    /// an open hand (Harold Tanner).
    OpponentOpenHandInCombat,
    /// Any positive total: Gehenna events do not affect it (Karen Suadela).
    GehennaImmune,
    /// Any positive total: plays cards as a justicar (Karl Schrekt).
    PlaysAsJusticar,
    /// Any positive total: a strike card played with Blood Sorcery that is
    /// not usable in the first round is (Al-Ashrad).
    FirstRoundSorceryStrikes,
    /// Any positive total, ready: its controller looks at the hand of a
    /// predator or prey who used a discard phase action (Count Jocalo).
    LooksAfterDiscardAction,
    /// Any positive total: plays political action cards from other
    /// Methuselahs' ash heaps as if from hand, removed from the game
    /// instead of burned (Vestgeir).
    PlaysPoliticalFromOthersAsh,
    /// Printed on the vampire calling a referendum, to `Opponent`: the
    /// minions it reaches cast no votes or ballots in it (Legba).
    CastsNoVotesInCallersReferendum,
    /// Any positive total: it and its Methuselah play cards requiring a
    /// Camarilla vampire as if it were one (Victor Gerard).
    PlaysAsCamarilla,
    /// Any positive total: it and its Methuselah play cards requiring a
    /// prince as if it were one (Victor Gerard, while a baron).
    PlaysAsPrince,
    /// Blood a card it plays costs more once every reduction leaves blood
    /// to pay: its player orders them so (Jenna Cross; ANK 20200709).
    BloodCostMoreIfAny,
    /// Pool off a master card its Methuselah plays, read by the printed
    /// predicates (Salvador Garcia).
    SeatCostOff,
    /// Any positive total: it cannot play the card in the mode read
    /// (Nehemiah: cards requiring Celerity; LSJ 20050322-2).
    CannotPlay,
    /// Any positive total: other Methuselahs cannot play master cards
    /// targeting it (Mimir).
    NoOthersMasterTargeting,
    /// Any positive total: its controller's vampires' votes are doubled as
    /// a referendum is tallied (Orlando Oriundus).
    DoublesControllersVotes,
    /// Any positive total: meets every sect and title requirement of the
    /// cards it plays or uses, and is of that sect for them (Vlad Tepes).
    MeetsSectAndTitleRequirements,
    /// Any positive total: no blood hunt on it (Theo Bell G2).
    NoBloodHunt,
    /// Any positive total: a blood hunt passed on it sends it to torpor
    /// instead of burning it (Genina).
    TorporInsteadOfBloodHuntBurn,
    /// Blood more (fewer, negative) a rescue of it from torpor costs, read
    /// on the rescued vampire (Mitchell, The Headhunter; Ankla Hotep).
    RescueCost,
    /// Any positive total: a vampire blocking it does not lock for the
    /// block, the blocker its opponent (Reverend Adams: older ones).
    BlockerDoesNotLock,
    /// Any positive total: its title, as it would be contested, is yielded
    /// at once instead (Victor Pelletier).
    YieldsTitleInsteadOfContest,
    /// Any positive total: once each turn, it may take 1 blood or pool off a
    /// card its Methuselah plays, announced with it (Baldesar Rossellini:
    /// a location or an equipment, his requirements).
    SeatCostOffOncePerTurn,
    /// As `SeatCostOffOncePerTurn`, pool only, a card of its Methuselah's
    /// discarded at random for it (Kali).
    SeatPoolOffForRandomDiscard,
    /// Any positive total: it cannot have or use retainers (Angelo).
    NoRetainers,
    /// Any positive total: Blood Brothers play cards requiring Sanguinus as
    /// if it were of any circle (Angelo; `GameState::same_circle_for_play`).
    AnyCircleForSanguinus,
    /// Of its hunts, non-standard ones too (Ariadne; RTR 20030519).
    Hunt,
    /// It cannot play action cards (The Beast): any positive total.
    NoActionCards,
    /// Burned, it goes to the uncontrolled region for +n transfers next
    /// influence phase (The Capuchin).
    ToUncontrolledWhenBurned,
    /// Any positive total: never contested (Jimmy Dunn).
    NeverContested,
    /// It cannot have or use equipment or retainers (The Beast).
    NoEquipmentOrRetainers,
    /// Blood off one card it plays each turn, chosen at play
    /// (`PlayCtx::once_off`, Nergal).
    BloodCostOffOncePerTurn,
    /// Lock it for pool off a master location, announced with the card, in
    /// torpor too (Jack; LSJ 20011022).
    LockForLocationDiscount,
    /// Its opponent cannot dodge in the first round (Gabi).
    OpposingNoDodgeFirstRound,
    /// A canceled card it plays may return to the library
    /// (`PrintedCtx::card`, Victor Donaldson).
    RecyclesCanceled,
    /// Any positive total: two master phase actions, read live (Anson;
    /// `GameState::mpa_left`).
    TwoMasterPhaseActions,
    /// n more master phase actions, its requirements read as the master
    /// phase starts (Cybele: "if unlocked at the start").
    MasterPhaseActionAtStart,
    /// n pool from the bank as its controller's turn begins, its
    /// requirements read then, before any unlock (Bartholomew: "if
    /// unlocked at the beginning of your turn").
    PoolAtTurnStart,
    /// Master cards targeting it cost its controller n more pool (Walker
    /// Grimes; `GameState::master_surcharge_on`).
    MasterTargetingCostsYou,
    /// Acting, its controller's played cards are replaced at the end of the
    /// action (Skidmark).
    HoldsReplacementsWhileActing,
    /// Present and unlocked, its controller's cards played during their
    /// turn are replaced as it locks or the turn ends (Hagar Stone).
    HoldsReplacementsWhileUnlocked,
    /// Equipping from its controller's hand, it may look at their prey's
    /// hand and take an equipment instead of the one it played (Topaz).
    SwapsEquipmentFromPrey,
    /// A younger vampire its controller puts in play from the uncontrolled
    /// region may burn a blood to become Anarch (Jack Drake).
    YoungerEntrantsMayTurnAnarch,
    /// Burned, not sent to torpor, once more than n damage landed on it in
    /// one combat (Franciscus).
    BurnedOverCombatDamage,
    /// After combat with it, the opposing minion burns n blood or life
    /// (Amelia, The Blood Red Tears).
    AfterCombatOpponentBurns,
    /// Blocked, the blocking vampire burns n blood after the combat (Jason,
    /// The World's Voice).
    BlockerBurnsAfterBlockedCombat,
    /// A younger vampire failing to block it is locked as the action ends
    /// (Gracis Nostinus).
    LockFailedYoungerBlockers,
    /// Its controller gets n votes in a blood hunt referendum on it (Ilyana
    /// Ravidovich).
    OwnerVotesInOwnBloodHunt,
    /// Once each turn, a successful action of it requiring Animalism: it
    /// unlocks as the action ends (Cock Robin).
    UnlockAfterAniAction,
    /// Any positive total: its title rivals cannot pay to contest (Rafael).
    RivalsYieldTitle,
    /// Any positive total: it may block any Methuselah's vampire (Anneke).
    BlocksAnyVampire,
    /// Any positive total: one redraw each turn (Blackhorse Tanner;
    /// `Interrupt::Redraw`).
    RedrawOncePerTurn,
    /// One optional maneuver or press in the first round of each combat,
    /// used either way (Hanna Redmonds, to an older opponent).
    FirstRoundManeuverOrPress,
    /// Capacity +n while in play (Jacob, The Glitch: "while he is
    /// controlled"; `GameState::capacity_of`).
    Capacity,
    /// Blood the opposing vampire burns to announce a directed action at
    /// it or a card on it, unless canceled as played (Hazimel;
    /// `Engine::announce_toll`).
    DirectedAtAnnounceBlood,
    /// Any positive total: the vampire burns, checked as each step settles,
    /// read live (Al-Muntathir, Obaluaye; `Engine::settle_printed_burns`).
    BurnsWhile,
    /// Any positive total: it performs no action, leaving torpor included
    /// (Toy; `GameState::only_actions`).
    CannotAct,
    /// Any positive total: n of the blood its hunt would gain may go to
    /// another vampire its controller controls instead (Azrael;
    /// `Engine::hunt_gain`).
    HuntBloodElsewhere,
    /// n: the burn counters that remove it from the game. Any positive
    /// total: a burn of it, while controlled, puts 1 burn counter on it
    /// and moves it to torpor instead, a replacement (Byzar;
    /// `Engine::replace_burn`).
    TorporInsteadOfBurn,
    /// Any positive total: no blood hunt is called for its diablerie, read
    /// as the diablerie begins (Harlan Graves; `ActionCtx::no_blood_hunt`).
    NoBloodHuntIfDiablerized,
    /// Any positive total: after an action card it plays, a library copy may
    /// go to the ash heap, back to hand if the action succeeds (Lord Ephraim
    /// Wainwright; `Interrupt::MayMillCopy`).
    MillsPlayedActionCopy,
    /// Any positive total: its controller looks at the hand of another
    /// Methuselah who played a master card, after its replacement
    /// (Troglodytia; `Engine::others_master_draws`; ANK 20180512).
    LooksAfterMaster,
    /// Any positive total, ready: its controller sees the replacements other
    /// Methuselahs draw during a referendum (Slag; `Engine::replace`).
    ShowsReferendumReplacements,
    /// Any positive total: its only strikes are dodges and combat ends
    /// (Tanginé, against a Salubri; `GameState::strikes_only_dodge_or_ends`).
    StrikesOnlyDodgeOrCombatEnds,
    /// Any positive total for the card played (`PrintedCtx::card`): it
    /// plays that card from its player's ash heap as if from hand (Karsh:
    /// Blood Hunt; `state::ASH_GRANTED`).
    PlaysFromOwnAsh,
    /// Any positive total: once a referendum's results are tallied, it
    /// gains n blood for each Methuselah casting only votes against
    /// (Carlak).
    BloodPerOnlyAgainstMethuselah,
    /// Any positive total: it takes aggravated damage as normal in combat
    /// (Gotsdam; `Engine::apply_damage_now`).
    AggravatedAsNormal,
    /// Any positive total, read with the action: the younger vampires
    /// whose attempt to block it failed lock as its after-resolution
    /// window opens (Gwyedd).
    LockFailedYoungerBlockersAfterResolution,
    /// n: the Methuselah canceling its political action card as played,
    /// or the referendum it calls, burns n pool (Johannes Castelein).
    CancelerBurnsPool,
    /// Any positive total: a haven on it is burned as the step settles,
    /// however it came (Lynn Thompson; `Engine::settle_bound_burns`).
    BurnsHavensReceived,
    /// Any positive total: immune to damage from weapons, none landing — a
    /// weapon's strike, its additions, a weapon's own damage out of combat
    /// (Mictlantecuhtli; `GameState::weapon_damage_immune`).
    WeaponDamageImmune,
    /// After it commits diablerie, each other ready vampire of its
    /// controller gains n blood, before the blood hunt (Mictlantecuhtli;
    /// `Engine::diablerie_burns`).
    OwnReadyVampiresGainOnDiablerie,
    /// Any positive total: any Methuselah's master Discipline cards are
    /// played as trifles (Reiner Stoschka; `Engine::resolve_play`).
    MasterDisciplineTrifles,
    /// n more hand size for its controller's prey, its requirements read
    /// with that prey as the target (Tomaine; `GameState::hand_size`).
    PreyHandSize,
    /// Any positive total: its controller may lock it, unlocked, to pay a
    /// location's whole pool cost with its blood, announced with the card
    /// (Zelios; `Engine::location_blood_lockers`).
    LockPaysLocationPoolWithBlood,
    /// Any positive total: meets a clan, sect, title or vampire trait
    /// requirement to play a card it lacks, each once a game
    /// (Vidal Jarbeaux; `GameState::once_key`, `Minion::met_once`).
    MeetsRequirementsOncePerGame,
    /// Any positive total: it does not lock for blocking, its requirements
    /// read with the acting minion as its opponent (Durga Syn).
    NoLockForBlocking,
    /// Any positive total: the card of `PrintedCtx::card` cannot target it
    /// (Johann Matheson; `GameState::shuns_card`, `Engine::aimed_at_shunning`).
    UntargetableByCard,
    /// n environmental damage after resolution to the minion whose
    /// successful action was directed at its controller or a card they
    /// control, ordered among the after-resolution effects (Shemti; RTR
    /// 19970630, ANK 20180206; `ActionCtx::damage_after`).
    DamagesSuccessfulDirectedActors,
    /// n: after it is burned, its controller burns n pool (Sundervere;
    /// `Engine::burn_minion`).
    ControllerBurnsPoolWhenBurned,
    /// n: each minion its requirements read as the opposing one that
    /// attempted to block it and failed burns n blood or life as the action
    /// resolves (Ogwon; `Engine::succeed`).
    FailedBlockerBurns,
    /// Any positive total: the Discipline cards on it add no capacity
    /// (Seterpenre; `GameState::capacity_parts`).
    DisciplineCardsAddNoCapacity,
    /// Borne, any positive total: after it commits diablerie, each other
    /// ready vampire of its controller younger than the victim may receive
    /// a master Discipline card (Codex of the Damned;
    /// `Engine::diablerie_burns`).
    OwnYoungerVampiresMasterOnDiablerie,
    /// Any positive total: the minion opposing it cannot maneuver to close
    /// range, its requirements read with that minion as the opponent (Ysador
    /// the Foul; `Combat::may_maneuver`).
    OpponentsNoManeuverToClose,
    /// Any positive total: it does not unlock as normal, read as the unlock
    /// phase unlocks (Raphael Catarari; LSJ 20060911;
    /// `GameState::does_not_unlock`).
    DoesNotUnlock,
    /// n more hand size for every Methuselah, its requirements and count
    /// read with that Methuselah as the target (Servius Marius Pustula;
    /// `GameState::hand_size`).
    EachMethuselahHandSize,
    /// n damage it may inflict, burning 1 blood, on a ready vampire that
    /// cast votes against a referendum it called, at the tally (Terrifisto;
    /// rules-qa 51.1; `Interrupt::DamageVoterForBlood`).
    DamagesAgainstVoterForBlood,
    /// Any positive total: each minion attempting to block it, its
    /// requirements read with that minion as the opponent, may burn 1 blood
    /// for +1 intercept, once each action, while the attempt needs intercept
    /// (DeSalle; `ActionCtx::printed_burned`).
    AttemptingBurnsForIntercept,
    /// Any positive total: it unlocks at the end of its action after
    /// bleeding successfully (Luke Fellows; `ActionCtx::unlock_at_end`).
    UnlockAfterSuccessfulBleed,
    /// n optional maneuvers banked for the first round of each combat
    /// (Leo Washington's older opponent).
    FirstRoundManeuver,
    /// Any positive total: once each turn, as its block succeeds, its
    /// controller may discard a hand card matching its requirement's
    /// `HandHas` filter instead of locking (Lucubratio;
    /// `Interrupt::MayDiscardForBlock`).
    MayDiscardInsteadOfBlockLock,
    /// n more, blood or pool as its player chooses, for a frenzy card
    /// played on it (Lord Aaron Wesley Wilkshire, LSJ 20060831;
    /// `Engine::frenzy_toll`).
    FrenzyPlayedOnToll,
    /// Any positive total: an ally whose block of its action led to combat
    /// burns as the action ends, not burned by it, triggered as the combat
    /// begins (Kamiri wa Itherero; D33; `Engine::start_combat`).
    AllyBlockerBurnsAtActionEnd,
    /// n blood it burns as the action ends, once, if its action was
    /// blocked or failed or its attempt to block failed (Maskini;
    /// `Engine::end_action`).
    BurnsAfterUnsuccessfulAttempt,
    /// n pool its controller gains after it burns in combat (Mr. Noir;
    /// `Engine::burned_in_combat_gift`).
    ControllerGainsPoolIfBurnedInCombat,
    /// n pool its controller burns after it burns in combat (Angela Decker;
    /// `Engine::burned_in_combat_gift`).
    ControllerBurnsPoolIfBurnedInCombat,
    /// Any positive total: a location with vandal counters as many as its
    /// cost, or one without a cost, burns while it is in play (Dominique G2;
    /// `Engine::settle_bound_burns`).
    VandalBurns,
    /// n the damage one hand strike of its must successfully inflict on the
    /// opposing vampire for it to get -1 capacity as the combat ends, once a
    /// combat (Violet Tremain; `CombatCtx::shrink_at_end`).
    HandStrikeShrinksCapacity,
    /// n blood it moves to a bishop of its controller's predator not at
    /// full capacity once its attempt to block a Sabbat vampire failed, as
    /// blocks end (Rigby; `Engine::failed_block_feeds`).
    FailedBlockBloodToPredatorsBishop,
    /// Any positive total: its controller may pay each vampire's contest
    /// with 1 blood from that vampire or this one (Olugbenga;
    /// `Interrupt::ContestPayment`).
    ContestPaidWithBlood,
    /// The leave torpor action costs it n less blood (Zhara;
    /// `GameState::leave_torpor_cost`).
    LeaveTorporDiscount,
    /// Once each turn, a successful non-hunt action of it: it unlocks as
    /// the action ends, the once spent even if the action unlocked it (Eze;
    /// LSJ 20051211; `ActionCtx::unlock_at_end`).
    UnlockAfterNonHuntSuccess,
    /// Any positive total, read with a voting vampire as the opponent: at
    /// the tally, that vampire's standing votes and ballots count on this
    /// vampire's side, unless this one has none standing (Astrid Thomas;
    /// RTR 20001020; `ReferendumCtx::cast_with_leaders`).
    VotesCastWithIt,
    /// Any positive total: while it may diablerize an older torpid vampire,
    /// its diablerie actions are mandatory, again after an unlock, unless
    /// it must hunt; none offered, it is free (Phillipe Rigaud; LSJ
    /// 20050514, ANK 20211010; `Engine::mandatory_split`).
    MustDiablerizeOlder,
    /// Life every ally or retainer entering play gets, any Methuselah's,
    /// the entrant read by the printed requirements (`EntrantLabeled`;
    /// Carmine Giovanni: wraiths; `GameState::entrant_life_bonus`).
    EntrantLife,
    /// Pool more a Methuselah contesting a card with this vampire's
    /// controller pays to keep it; never a title's (Democritus; RTR
    /// 19950509; `GameState::card_contest_cost`).
    CardContestToll,
    /// Any positive total: it may block as an ally, the bars reading a
    /// blocker's status barring it only if they bar it as a vampire and as
    /// an ally; a vampire for all else (Sonja Blue; LSJ 20050224-1, LSJ
    /// 20090626; `Engine::blocker_barred`).
    BlocksAsAlly,
    /// Any positive total: removed from the game as it leaves play, burned
    /// (its burn's triggers fired first), contested in play, banished to
    /// the uncontrolled region or put out of play (Sonja Blue; advanced
    /// rules §1.10.1, §1.13.2; `Engine::removed_on_leaving`).
    RemovedOnLeavingPlay,
    /// Its strikes whose source is a melee weapon cannot be dodged (Elihu;
    /// `GameState::undodgeable`).
    MeleeWeaponStrikesUndodgeable,
    /// It gains no title, a baron's included (Lena Rowe;
    /// `GameState::may_gain_title`).
    CannotGainTitle,
    /// +n damage on its strikes whose source is a weapon, none on a strike
    /// dealing none (Janni; `CombatCtx::strike_hit`).
    WeaponStrikeDamage,
    /// Its controller may move the Edge's pool to it as blood (Heather
    /// Florent; `Interrupt::MayMoveEdgePool`).
    EdgePoolToHost,
    /// Its controller sees the top card of their crypt (Grendel;
    /// `GameState::crypt_top_seen_by`).
    SeesOwnCryptTop,
    /// Any positive total: a mandatory additional strike (limited) each
    /// round, after the normal pair (Lorrie Dunsirn; LSJ 20051016).
    AdditionalStrikeEachRound,
    /// Pool its actions cost its Methuselah more, its requirements read on
    /// the action: paid with the surcharges as the action resolves
    /// (Lorrie Dunsirn; rules-qa 117.4; `Engine::pay_surcharges`).
    ActionPoolCost,
    /// Any positive total: it, and its Methuselah, plays the cards requiring
    /// a sect or a clan as if it were of that sect and clan, by their
    /// requirements only (Mata Hari; `cards::plays_as_sect_or_title`,
    /// `GameState::meets_clan`).
    PlaysAsAnySectAndClan,
    /// n blood each time any Methuselah burns the Edge for a vote, in
    /// torpor too (Melissa Barton; `Choice::CastEdge`).
    BloodWhenEdgeBurnedForVote,
    /// n environmental damage on the minion opposing it before range in
    /// each round of combat after the first, staged with the round's other
    /// pre-range damage (Petaniqua; `Engine::new_round`).
    EnvironmentalBeforeRangeAfterFirstRound,
    /// Any positive total: it takes no undirected action but hunts, a
    /// card's hunt included (Pariah; ANK 20180202; `Engine::action_options`).
    NoUndirectedButHunt,
    /// Any positive total: it blocks only an action aimed at it or at a
    /// card on it (Rabbat; `ActionCtx::aims_at`).
    CannotBlockUnlessAimedAt,
    /// Up to n of the blood its hunt gains its controller may move to their
    /// pool instead, its capacity no bar (Rabbat; LSJ 20050331;
    /// `Interrupt::MayHuntBloodToPool`).
    HuntBloodToPool,
    /// Its controller sees the top card of their library (Tusk;
    /// `GameState::library_top_seen_by`).
    SeesOwnLibraryTop,
    /// Any positive total: its controller's prey takes control of it for
    /// good as its controller's unlock phase begins (Uriah Winter;
    /// `Engine::start_unlock_effects`).
    DefectsToRicherPrey,
    /// Any positive total, its requirements read on the strike card played
    /// (`PrintedCtx::card`): after striking with such a card, an optional
    /// additional strike (limited), only usable for another such card
    /// (Valerius Maior; `Side::additional_like`).
    StrikeGrantsLikeStrike,
    /// Plays cards requiring a basic Discipline it lacks as if it had it,
    /// nothing paid (Ian Forestal; `GameState::grant_payers`).
    PlaysMissingAsBasic,
    /// Each master: Discipline card on it gives the superior level (Ian
    /// Forestal; `granted_level_without_upgrade`).
    MasterDisciplineSuperior,
    /// Its damaging strikes inflict n less at long range, part of the
    /// strike's amount (Mateusz Gryzbowsky; LSJ 20040518).
    StrikeDamageLessAtLong,
    /// Any positive total: its controller may cancel each use of an ability
    /// of a hunting ground their prey controls, the use spent (Klaus van der
    /// Veken; `Interrupt::MayCancelHuntingGround`).
    CancelsPreyHuntingGround,
    /// Blood more each other vampire contesting this vampire's title pays to
    /// keep contesting (Wilhelm Waldburg).
    TitleRivalsContestToll,
    /// Burned in combat, the opposing minion takes n unpreventable damage,
    /// aggravated where the combat's damage is (Nakova; LSJ 19980427, LSJ
    /// 19980413).
    DamageToOpponentIfBurnedInCombat,
    /// Any positive total n: the minion's own intercept is at most n, any
    /// more it gains lost (Gaël Pilet; `ActionCtx::own_intercept`).
    InterceptCap,
    /// Once each turn, after a successful hunt of its own, the minion may
    /// unlock as the action ends (Blanche Hill; `end_action`).
    MayUnlockAfterSuccessfulHunt,
    /// A bearer's: aggravated damage done to it in combat is normal, out of
    /// combat not (Elemental Stoicism [FOR][obf]).
    AggravatedAsNormalInCombat,
    /// Any positive total: its controller may draw a played card's own
    /// replacement from their prey's library, face up (Agaitas;
    /// `Interrupt::PreyReplacement`).
    ReplacesFromPrey,
    /// Any positive total: it cannot use the weapons it holds, their strikes
    /// and abilities barred where they are offered (Howler; LSJ 20100321).
    CannotUseWeapons,
    /// Any positive total: its controller may burn 1 pool as they play an
    /// out-of-turn master, for +1 master phase action at their next master
    /// phase (Synesios; `PlayCtx::action_buyer`).
    PoolForNextMasterAction,
    /// Any positive total, read off its definition in the ash heap: burned
    /// from play, its owner may move it to the uncontrolled region during
    /// their next influence phase (Qufur am-Heru).
    ReturnsFromAshNextInfluence,
}

/// Whose library a look reads (`Requirement::LookedLibraryNotEmpty`,
/// `Effect::LookAtLibraryTop`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum LibraryOf {
    /// The player's own (Anna "Dictatrix11" Suljic).
    Own,
    /// The player's prey's (Tiberius).
    Prey,
    /// The active Methuselah's (Weirding Stone).
    Active,
    /// Any Methuselah's, the player's included (Sweeper).
    Any,
}

/// A reaction's gift to its minion in the combat a block begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum BlockRider {
    /// 1 optional maneuver in the resulting combat (Spirit's Touch).
    Maneuver,
    /// 1 optional maneuver in its first round (Mind of the Wilds).
    ManeuverFirstRound,
    /// The opposing minion (the blocker) gets 1 optional press in the first
    /// round (Dive Bomb).
    OpponentPressFirstRound,
    /// The blocker's "strike: combat ends" denied for the rest of the action,
    /// any round of any combat (Mind of the Wilds; LSJ 20100308).
    OpponentNoCombatEndsThisAction,
    /// Prevent n damage in the first round (Precognition).
    PreventFirstRound(u8),
    /// Strike: combat ends in the first round (Night Terrors [OBF][PRE]).
    CombatEndsFirstRound,
    /// Neither combatant strikes in the first round (One With the Land
    /// [PRO]).
    NoStrikesFirstRound,
    /// Its minion's equipment abilities are unusable in the combat (Form of
    /// the Bat).
    NoEquipment,
    /// Burn n blood to unlock, offered after the combat (Truth in Darkness
    /// [OBL]).
    UnlockAfterForBlood(u8),
    /// 1 optional press in that combat (Hunter's Mark).
    Press,
    /// At that combat's end, the only ready combatant gains blood equal to
    /// the opposing vampire's capacity (Games of Instinct).
    LoneReadyGainsCapacity,
    /// The opposing "strike: combat ends" denied in the first round
    /// (Hunter's Mark [CEL][THA]).
    OpponentNoCombatEndsFirstRound,
    /// +n strength for the combat, chosen before range in the first round
    /// (Show of Force).
    StrengthBeforeRange(u8),
    /// Prevent n damage in any round of the combat (Beast Meld [ani][pro]).
    PreventInCombat(u8),
    /// n environmental damage on the opposing minion in the first round's
    /// strike resolution (Bar Último Trago, given to both combatants).
    EnvironmentalFirstRound(u8),
    /// +n strength in that combat (Make the Misere [pot]).
    Strength(u8),
    /// Combat over with this vampire ready and the opponent not: n blood to
    /// an uncontrolled `clan` vampire, chosen then (Hunting the Beast [AUS]).
    UncontrolledBloodIfWon { clan: &'static str, n: u8 },
    /// 1 optional maneuver or press, one use (Mind Tricks [DEM]).
    ManeuverOrPress,
    /// The opposing minion cannot maneuver (Ni Dieu ni Maître [ani]).
    OpponentNoManeuver,
    /// 1 optional maneuver in that combat, only to get to long range
    /// (Repulsion [pre]).
    ManeuverToLong,
    /// 1 optional press in that combat, only to continue (Harass).
    ContinuePress,
    /// Its minion's controller's hand size +n in that combat (Rumble).
    HandSize(u8),
    /// Its minion cannot strike in the first round (Fast Reaction).
    NoStrikeFirstRound,
    /// Before block resolution, its player locks a younger non-blocking
    /// vampire the blocker's controller controls (Loose Cannon [dem]).
    LockYoungerOfBlockersSeat,
    /// Before block resolution, n blood from a non-blocking vampire the
    /// blocker's controller controls to its minion (Loose Cannon [tha]).
    BloodFromBlockersSeat(u8),
    /// Its minion's hand strikes aggravated in that combat (Loose Cannon
    /// [vic]).
    AggravatedHands,
    /// Before block resolution, its minion goes to torpor (Cry Wolf).
    ActingToTorpor,
    /// The first round's range is set, unless an earlier setter set it
    /// (Charge of the Buffalo, Asanbonsam Ghoul; RTR 19970630, PIB 20120214).
    RangeFirstRound(Range),
    /// Its minion's first-round initial strike is a hand strike at +n
    /// damage (Charge of the Buffalo; rules-qa 10.1).
    InitialHandStrikeFirstRound(u8),
    /// Its minion does not unlock as normal during its next unlock phase
    /// (Visionquest; LSJ 20050114).
    SkipNextUnlock,
    /// The opposing minion cannot play cards requiring these Disciplines
    /// in that combat, the mode played (Pseudo-Blindness [CHI]; D29).
    OpponentBarredDisciplines(&'static [&'static str]),
    /// Every round's range is set, unless an earlier setter set the first
    /// (Gang Tactics, Storm Sewers; PIB 20120214).
    RangeEachRound(Range),
    /// Its minion can strike: combat ends in any round of that combat,
    /// unlocking it before combat ends if the opposing minion is an ally or
    /// younger then and `unlock_vs_ally_or_younger` (Internal Recursion
    /// [pre]; RTR 20020501).
    CombatEndsStrike { unlock_vs_ally_or_younger: bool },
    /// n environmental damage on the opposing minion in strike resolution
    /// each round of that combat, at close range only if `close`
    /// (Conscripted Statue [vis]; RTR 19970630).
    Environmental { n: u8, close: bool },
    /// Before combat, the blocker burns n blood or life (Burning Touch
    /// [val]; an ally's last burning it: rules-qa 53.1).
    BlockerBurnsBloodOrLife(u8),
    /// Its minion can use this strike once in any round of that combat
    /// (Veiled Sight [CHI]; RTR 19960112).
    StrikeOnceInCombat(StrikeKind),
    /// First strike with its hand and melee weapon strikes in the first
    /// round (Veil of Silence).
    HandMeleeFirstStrikeFirstRound,
    /// The opposing minion cannot dodge in the first round (Veil of
    /// Silence [QUI]).
    OpponentNoDodgeFirstRound,
}

/// What the opposing minion cannot do in the first round of a combat a
/// coordinated attack begins (`Effect::CoordinateAttack`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum FirstRoundBar {
    /// Play strike cards (Coordinate Attacks).
    StrikeCards,
    /// Use maneuvers (Follow the Alpha).
    Maneuvers,
}

/// How a card in play reduces its controller's costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum CostSource {
    /// Lock: an action card a vampire plays costs 1 blood less (The Line).
    Line,
    /// With the Edge, lock: a card costs 2 pool or blood less (The Shard).
    Shard,
    /// Its counters pay the blood of an action card a vampire of this clan
    /// plays (Ravnos Carnival).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    Carnival(crate::StaticStr),
    /// Lock: its counters pay an equip's blood or pool (Ravnos Cache).
    Cache,
    /// An investment card, its controller's vampire printing
    /// `Stat::InvestmentsPayEquip`: its counters pay an equip's pool only,
    /// no lock (Alan Sovereign, advanced).
    Investment,
    /// Its counters pay an Anarch's equipment blood or pool, no lock
    /// (Hackerspace).
    Hackerspace,
    /// Its ally locks: an equipment or location costs 1 pool less
    /// (Eccentric Billionaire).
    Billionaire,
    /// Burned: a combat card its host plays costs 1 blood less (Focus the
    /// Blood).
    FocusBlood,
    /// Lock: recruiting a mortal ally or employing a mortal retainer costs
    /// 1 blood or pool less (Sunset Strip, Hollywood), as an action or not
    /// (ANK 20230824).
    SunsetStrip,
    /// Burned: recruiting an ally or employing a retainer requiring the
    /// clan costs up to n blood or pool less, as an action or not (Soul of
    /// the Earth: a Gargoyle; ANK 20210928).
    HireRequiringClan {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    /// Its counters pay some or all of the blood cost of the cards its host
    /// plays, requiring this Discipline if one is named (Fatuus Mastery;
    /// Masochism, X costs too: LSJ 20010723).
    HostCounters {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::opt_static_str::deserialize")
        )]
        discipline: Option<crate::StaticStr>,
    },
    /// Lock: a card its controller plays costs n pool less, minion cards
    /// too (Powerbase: Tshwane; ANK 20221102, advanced rules §1.7.3).
    LockPool(u8),
    /// Its counters pay some or all of the blood or pool cost of an
    /// equipment its host equips, no lock (Trophy: Wealth).
    BearerEquip,
    /// Burned: a card its host plays requiring the Discipline (the mode
    /// played) costs 1 blood less (Succulent Vitae; rules-digest D29).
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
    /// The minion playing the card.
    Actor,
    /// The acting minion.
    Acting,
}

/// How many points a referendum allocates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Points {
    Fixed(u8),
    /// The Methuselahs in the game (Conservative Agitation).
    Methuselahs,
    /// n points of the chosen Methuselah's pool; a shortfall at resolution
    /// is re-allocated by the caller (Parity Shift; LSJ 20010606).
    PoolOfChosen(u8),
    /// Half the acting vampire's capacity, rounded up, read as the terms
    /// are chosen (Free States Rant).
    HalfActorCapacity,
}

/// Which Methuselahs may receive points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Among {
    /// Any Methuselah, the caller included.
    Any,
    /// Other Methuselahs only.
    Others,
    /// Any Methuselah but the one chosen by the previous term.
    AnyNotChosen,
    /// Other Methuselahs, the chosen one excluded (Camarilla's Iron Fist).
    OthersNotChosen,
}

/// Which Methuselahs a `ChooseSeat` term may pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum SeatFilter {
    Any,
    /// One with more pool than the caller (Parity Shift).
    MorePoolThanCaller,
    /// Another Methuselah (The Meddling of Semsith).
    Other,
    /// One given points by the allocation before it (Information
    /// Exchange): read where the term is offered.
    Allocated,
    /// One controlling no vampire, in torpor too, of capacity above n
    /// (Tithings; rules-digest D28).
    NoVampireCapacityAbove(u8),
    /// One that received a victory point (two half points) since the
    /// caller's last turn, the current turn counting (Lextalionis; LSJ
    /// 20020429).
    ReceivedVpSinceCallersLastTurn,
    /// The Methuselah with the Edge (Code of Milan Suspended).
    HasEdge,
}

/// One term of a referendum, chosen stepwise by the caller once the action
/// succeeds (rulebook "The Referendum" step 1; rules-qa 3.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Term {
    /// Allocate points among at least `min_seats` Methuselahs (a point
    /// total may exceed a Methuselah's pool: KRC rulings).
    Allocate {
        points: Points,
        among: Among,
        min_seats: u8,
    },
    /// Choose between `min` and `max` Methuselahs.
    ChooseSeats { min: u8, max: u8 },
    /// Choose at least half of the Methuselahs in the game, rounded up
    /// (Finding the Path).
    ChooseSeatsHalfOrMore,
    /// Choose one Methuselah or more, up to `max`, no card of this name in
    /// play chose (Year of Fortune; Hand Intervention, Deploy the Hand).
    ChooseSeatsUnchosen { name: &'static str, max: u8 },
    /// Choose one Methuselah (the "chosen" one for later terms).
    ChooseSeat(SeatFilter),
    /// Choose between `min` and `max` minions meeting the filter.
    ChooseMinions {
        filter: &'static [Requirement],
        min: u8,
        max: u8,
    },
    /// Choose X minions meeting the filter, X the political card's, fewer
    /// if no more qualify (My Kin Against the World).
    ChooseMinionsX { filter: &'static [Requirement] },
    /// Choose a clan.
    ChooseClan,
    /// Choose a card in play matching the filter: a choice, never a target
    /// (Disputed Territory; rules-qa 38.6).
    ChooseCard(CardFilter),
    /// Name `n` cards of the caller's ash heap matching the filter, by name,
    /// a name twice for two copies (Undele; LSJ 20100917).
    ChooseAshCards { of: CardFilter, n: u8 },
    /// A Methuselah or a card, both with one of the `both` titles (Cold
    /// War).
    SeatOrCard {
        card: CardFilter,
        both: &'static [TitleClass],
    },
    /// Allocate `per` points per minion chosen by the previous term among
    /// Methuselahs, locations and equipment (Revolutionary Council).
    AllocatePerChosenWithCards { per: u8 },
    /// Distribute blood among vampires, one point a pick, a vampire picked
    /// at most `per_max` times if not 0 (Dmitra Ilyanova, Free States Rant).
    DistributeBlood {
        points: Points,
        per_max: u8,
        filter: &'static [Requirement],
    },
    /// Choose `n` cards in play matching the filter, up to `n + more` when
    /// the calling vampire holds one of `titles` (The Secret Must Be Kept).
    ChooseCardsTitledMore {
        filter: CardFilter,
        n: u8,
        more: u8,
        titles: &'static [TitleClass],
    },
    /// Choose a number from `min` to `max` (Political Flux; `SetX`).
    ChooseNumber { min: u8, max: u8 },
    /// For each contested card, by name, the Methuselah owning a copy who
    /// yields it, one step per card (Praxis Solomon; LSJ 20011002).
    ChooseYielderPerContest,
}

/// What `Effect::MoveBetweenVampires` moves, and between whom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct Moves {
    /// Retainers too, not only blood and equipment.
    pub retainers: bool,
    /// Both vampires of this sect (Communal Haven: Cathedral).
    pub sect: Option<Sect>,
}

/// What a passed referendum does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum RefEffect {
    /// The calling vampire takes this title (Horatio Ballard, Maxwell).
    CallerTitle(crate::crypt::Title),
    /// Each Methuselah burns 1 pool per point allocated.
    BurnAllocated,
    /// Each Methuselah burns `base` pool plus n per minion of theirs `of`
    /// names, counted when the effect applies (Treaty of Tyre Enforced).
    BurnPerMinion { of: PerMinion, n: u8, base: u8 },
    /// Every vampire in play, torpor too, of current bleed `n` or more is
    /// burned, read as it passes (Justicar Retribution).
    BurnVampiresBleedAtLeast(u8),
    /// The calling vampire and the chosen minions unlock (My Kin Against
    /// the World).
    UnlockCallerAndChosen,
    /// Each chosen Methuselah burns `base` pool, plus `young_bonus` if they
    /// control a ready vampire with capacity `young_cap` or less.
    BurnChosen {
        base: u8,
        young_bonus: u8,
        young_cap: u8,
    },
    /// As `BurnAllocated`, and the chosen Methuselah gains n pool.
    BurnAllocatedChosenGains(u8),
    /// As `BurnAllocated`, and the caller looks at the chosen Methuselah's
    /// hand and discards up to n cards of it (Information Exchange).
    BurnAllocatedChosenDiscardsUpTo(u8),
    /// The allocated points move from the chosen Methuselah's pool to the
    /// recipients (Parity Shift).
    MoveAllocatedFromChosen,
    /// Each Methuselah gains 1 pool per vampire of the chosen clan they
    /// control.
    GainPerClanVampire,
    /// Each Methuselah gains 1 pool per clan among their ready vampires
    /// (Diversity).
    GainPerReadyClan,
    /// Each chosen Methuselah burns n pool, each other one gains n
    /// (Finding the Path).
    ChosenBurnOthersGain(u8),
    /// Each ready Anarch gains 1 blood; each Methuselah controlling an
    /// Anarch gains 1 pool.
    AnarchSalon,
    /// The chosen vampire goes to its controller's uncontrolled region.
    Banish,
    /// The chosen minions cannot play reaction cards, block or cast votes
    /// or ballots this turn.
    Expel,
    /// Burn the card in play whose granted action called the referendum.
    BurnSource,
    /// The political action card is put on the chosen vampire, if still in
    /// play (Toreador Justicar: its title card); `equipment`: its caller
    /// may then search their library for an equipment to put on it,
    /// requirements ignored, for half its cost rounded down (Alastor;
    /// `Interrupt::SearchEquipFor`); `unlocks_caller`: the calling vampire
    /// unlocks once it is put on (Scourge).
    PutOnChosen {
        equipment: bool,
        unlocks_caller: bool,
        /// It gains this blood from the bank as the card goes on (Seraph).
        blood: u8,
        /// The chosen vampire loses its title first (Wrath of the Inner
        /// Circle).
        loses_title: bool,
    },
    /// The political action card put on the vampire who called it, still in
    /// play (Praxis Seizure: York); `unlocks_if`: of that clan at the next
    /// discard phase, it unlocks then (Crusade: Istanbul), its controller's
    /// choice with `may` (Crusade: Rome).
    PutOnCaller {
        unlocks_if: Option<&'static str>,
        may: bool,
        /// Unless the calling vampire is of this clan, every vampire of the
        /// clan in play locks, torpor too (Praxis Seizure: Istanbul).
        locks_clan_unless_of: Option<&'static str>,
        /// The card goes instead on the vampire of this name in play, if
        /// of this sect (Crusade: Aragon's Lucita).
        instead_on: Option<(&'static str, crate::crypt::Sect)>,
    },
    /// The political action card is put in play, its caller's (Raising the
    /// Portcullis).
    PutInPlay,
    /// As `PutInPlay`, locking every vampire with capacity below n (Snipe
    /// Hunt).
    PutInPlayLockBelow(u8),
    /// The vampire granting the action is burned (Theo Bell, advanced).
    BurnSourceVampire,
    /// n damage on each ready minion with any of the caller's corruption
    /// counters (Kahina the Sorceress).
    DamageYourCorrupted(u8),
    /// The chosen Methuselah takes the chosen card (Disputed Territory): one
    /// on a minion moves onto one of theirs (RTR 19960112), not when it
    /// stays with the same Methuselah (LSJ 19971002).
    ChosenTakesChosenCard,
    /// Lock each chosen minion, burn 1 pool per point allocated, burn each
    /// card allocated a point (Revolutionary Council).
    LockChosenBurnAllocated,
    /// Each Methuselah can choose a ready vampire (`RefStep::Choose`), gains
    /// its capacity in pool, burns n (Ancient Influence).
    GainChosenCapacityBurn(u8),
    /// Each Methuselah can choose a ready vampire of theirs, gains n pool,
    /// burns their predator's chosen capacity (Reins of Power).
    GainBurnPredatorsChosenCapacity(u8),
    /// Each Methuselah gains n pool per vampire of capacity `cap` or more
    /// (Political Stranglehold).
    GainPerVampireCapacityAtLeast { cap: u8, n: u8 },
    /// Each Methuselah gains n pool per minion, allies and torpor included
    /// (Autarkis Persecution).
    GainPerMinion(u8),
    /// The chosen minion is removed from the game (Permanent Vacation).
    RemoveChosen,
    /// The chosen card moves onto the chosen vampire (Confiscation).
    ChosenVampireTakesChosenCard,
    /// Each chosen Methuselah shuffles up to n ash heap library cards into
    /// their library (Reinforcements).
    ChosenShuffleFromAsh(u8),
    /// The chosen Methuselah burns n pool and the chosen card is burned
    /// (Cold War).
    ChosenBurnsPoolCardBurned(u8),
    /// The calling vampire's controller gains n pool (Black Forest Base).
    CallerGainsPool(u8),
    /// The chosen vampire takes as much damage as it cast votes in the
    /// previous referendum (Tribunal Judgment).
    ChosenDamagedByItsVotes,
    /// The chosen minion, still ready, takes n unpreventable damage
    /// (Mamadou Keita).
    DamageChosen(u8),
    /// The ash heap cards named (`Term::ChooseAshCards`), a copy of each
    /// still there, go to the caller's hand, discarded down after (Undele;
    /// LSJ 20100917).
    AshChosenToHand,
    /// Each Methuselah gains 1 pool per ready vampire of these sects they
    /// control (Exclusion Principle).
    PoolPerReadySect(&'static [Sect]),
    /// The caller gains 1 pool per ready vampire of the clan they control;
    /// each vampire of another clan with votes or ballots standing in favor
    /// gains 1 blood (Benefit Performance).
    CallerPoolPerReadyClanVotersBlood(&'static str),
    /// Each chosen vampire still in play gains n blood; `put_in_play`, the
    /// card enters play too (Fanfare for Elysium).
    ChosenGainBlood { n: u8, put_in_play: bool },
    /// Burn the Edge, if still the caller's controller's, to untitle the
    /// vampire and burn n of its controller's pool (Patsy).
    BurnEdgeToUntitle(u8),
    /// The `DistributeBlood` points, from the bank, to vampires still
    /// ready; what finds no room is lost.
    BloodToChosenEach,
    /// The `DistributeBlood` points moved from the first chosen vampire,
    /// still ready, to the vampires picked; short of blood, the caller
    /// picks which receive (Public Vilification; LSJ 20010606).
    MoveDistributedFromFirst,
    /// +n hand size for the game for the caller, per passed referendum
    /// (Benjamin Rose).
    CallerHandSizeForGame(u8),
    /// The calling vampire receives the chosen vampire's title and contests
    /// it with them (Zane): both still in play, the chosen still a prince.
    CallerContestsChosenTitle,
    /// Each chosen Methuselah burns `base` pool, plus `bonus` if they
    /// control a ready titled vampire (Eat the Rich).
    BurnChosenPlusIfTitled { base: u8, bonus: u8 },
    /// Each chosen Methuselah burns `base` pool, plus `bonus` if they
    /// control a ready vampire with capacity `cap` or more (Empires Fall).
    BurnChosenPlusIfBig { base: u8, bonus: u8, cap: u8 },
    /// Burn all allies; each Methuselah (`RefStep::Choose`) keeps theirs by
    /// repaying their pool cost, 0 for a blood cost or none (Kindred
    /// Segregation; RTR 20010711, LSJ 20060409; ANK 20190724).
    BurnAlliesUnlessKept,
    /// As `BurnAlliesUnlessKept`, the weapons on each Methuselah's minions
    /// (Peace Treaty; RTR 20010711: the pool cost only; ANK 20190724: one
    /// with no pool cost may be kept or burned).
    BurnWeaponsUnlessKept,
    /// Each vampire picked by `DistributeBlood` burns 1 blood per point
    /// (Free States Rant).
    BurnBloodPerPick,
    /// Each Methuselah gains `gain` pool, then burns 1 per card in play they
    /// control matching any filter, each card once (Can't Take it with You;
    /// LSJ 20071005-2).
    GainThenBurnPerControlled {
        gain: u8,
        cards: &'static [CardFilter],
    },
    /// Each ready vampire of capacity `cap` or more, and each vampire of
    /// that capacity in any uncontrolled region, gains n blood (Honor the
    /// Elders).
    BloodToCapacityAtLeast { cap: u8, n: u8 },
    /// As `BurnSource`, the source's counters a vote each in favor, counted
    /// as the polling opens (National Guard Support).
    BurnSourceCountersInFavor,
    /// A blood hunt referendum on the chosen minion: burned as a passed blood
    /// hunt burns, if still in play (Veles' Hunt, Bernard, the Scourge).
    BloodHuntChosen,
    /// The chosen card is burned, if still in play (Montecalme).
    BurnChosenCard,
    /// As `BurnWeaponsUnlessKept`, every location in play, on a minion or
    /// not (Jericho Founding).
    BurnLocationsUnlessKept,
    /// The caller steals n pool, as much as there is, from each other
    /// Methuselah `from` names, all read before any moves (Transfer of
    /// Power, Tithings).
    StealPoolFromEach { n: u8, from: SeatFilter },
    /// Every vampire in play, torpor too, of capacity below `cap` as it
    /// passes (every one with none) burns n blood (Rabble Razing, The Final
    /// Nights; rules-qa 59.9).
    BurnBloodCapacityBelow { cap: Option<u8>, n: u8 },
    /// The chosen vampire, still a legal choice, loses its title
    /// (Excommunication; a title card burned, rules-qa 19.6).
    ChosenLosesTitle,
    /// The chosen vampire's controller burns `from` minus its capacity in
    /// pool or burns it (Auto-da-fé; `Interrupt::PoolOrMinionBurned`).
    PoolOrBurnChosen { from: u8 },
    /// The card's lasting effect on the chosen vampire, still a legal
    /// choice: an effect-only stand-in, the card to the ash heap (Sabbat
    /// Priest; rules-qa 21.1, 68.12).
    LastingOnChosen,
    /// An effect-only stand-in against each chosen Methuselah, controlled
    /// by them (Deploy the Hand's target counters; rules-qa 21.1).
    LastingAgainstEachChosenSeat,
    /// The source vampire goes to the caller's Methuselah for good, if
    /// still in play (Kai Simmons).
    StealSourceVampire,
    /// The chosen cards still in play burn (an ally burned), each of their
    /// controllers burning n pool once (The Secret Must Be Kept).
    BurnChosenCardsControllersBurn(u8),
    /// The chosen vampire, still a legal choice, is burned (The Eldest
    /// Command Undeath; rules-digest D1).
    BurnChosenMinion,
    /// The chosen number is the next oust's pool, instead of 6 (Political
    /// Flux; `GameState::next_oust_pool`).
    NextOustPool,
    /// The card put in play; each Methuselah (`RefStep::Choose`) picks, one
    /// at a time, vampires of theirs of its `Modifier::ClanMayJoinSect`
    /// clan to join its sect (Ravnos Acceptance).
    PutInPlayClanMayJoinSect,
    /// Each Methuselah with an uncontrolled vampire burns one of them, of
    /// their choosing (`RefStep::Choose`; Might of the Camarilla).
    EachBurnsOwnUncontrolledVampire,
    /// A counter on each chosen Methuselah's effect-only stand-in of the
    /// card, one per Methuselah, at most `cap` (Sabbat Threat; rules-qa
    /// 21.1).
    CounterAgainstEachChosenSeat { cap: u8 },
    /// The ally whose card granted the action, still in play, becomes Red
    /// List (Samuel Haight).
    SourceAllyBecomesRedList,
    /// The chosen Methuselah locks all their minions, none unlocking as
    /// normal at their next unlock phase (Lextalionis).
    ChosenSeatLocksAllSkipUnlock,
    /// The direction of turns reverses, from the next turn (Reversal of
    /// Fortunes; LSJ 20001012).
    ReverseTurnOrder,
    /// The card in play that granted the action goes to the caller's
    /// Methuselah, if still in play (Powerbase: Berlin).
    StealSource,
    /// The second chosen vampire, a prince, loses its title; the card goes
    /// on the first as archbishop of that city, both still legal (Blood
    /// Siege).
    ChosenPrinceLosesCityToChosen,
    /// The chosen Methuselah burns n pool (Code of Milan Suspended; LSJ
    /// 19980623: chosen as the terms are set).
    ChosenBurnsPool(u8),
    /// Every vampire in play of the chosen clan locks, torpor too
    /// (Consanguineous Condemnation; rules-qa 59.9).
    LockClanVampires,
    /// Every vampire in play of the clan burns n blood, torpor too; each
    /// ready one left empty then goes to torpor (Corruption's Purge).
    ClanBurnsBloodThenEmptyToTorpor { clan: &'static str, n: u8 },
    /// Each Methuselah burns 1 pool per vampire in their prey's ash heap
    /// (Mark of the Damned).
    BurnPerPreyAshVampires,
    /// Each Methuselah burns `each` pool, the chosen one `more` besides
    /// (Screw the Masquerade!).
    BurnEachPlusChosen { each: u8, more: u8 },
    /// The chosen Methuselah gets the Edge (Regaining the Upper Hand; LSJ
    /// 19971002).
    ChosenGainsEdge,
    /// Each Methuselah chosen per contested card yields it at once (Praxis
    /// Solomon; LSJ 20011003).
    ChosenSeatsYield,
}

/// Whose minions `RefEffect::BurnPerMinion` counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum PerMinion {
    Any,
    Locked,
    /// Vampires in torpor (Perpetual Care).
    VampireInTorpor,
    /// Vampires of the clan, torpor too (Treaty of Tyre Enforced).
    VampireOfClan(&'static str),
}

impl RefEffect {
    /// Whom `PutOnCaller` puts its card on: the caller, or the vampire it
    /// goes to instead (Crusade: Aragon's Lucita).
    pub fn caller_recipient(self, st: &GameState, caller: MinionId) -> MinionId {
        match self {
            RefEffect::PutOnCaller {
                instead_on: Some((name, sect)),
                ..
            } => st.in_play_named_of_sect(name, sect).unwrap_or(caller),
            _ => caller,
        }
    }

    /// Burned unless each Methuselah repays its pool cost (`RefStep::Choose`
    /// one keep at a time).
    pub fn keeps_by_repaying(self) -> bool {
        matches!(
            self,
            RefEffect::BurnAlliesUnlessKept
                | RefEffect::BurnWeaponsUnlessKept
                | RefEffect::BurnLocationsUnlessKept
        )
    }

    /// Each Methuselah chooses among their own as it passes, not a ready
    /// vampire (Ravnos Acceptance, Might of the Camarilla).
    pub fn chooses_at_passage(self) -> bool {
        matches!(
            self,
            RefEffect::PutInPlayClanMayJoinSect | RefEffect::EachBurnsOwnUncontrolledVampire
        )
    }

    /// Each Methuselah chooses a ready vampire they control once the
    /// referendum passes (rules-qa 49.1).
    pub fn chooses_vampires(self) -> bool {
        matches!(
            self,
            RefEffect::GainChosenCapacityBurn(_) | RefEffect::GainBurnPredatorsChosenCapacity(_)
        )
    }
}

/// A political action card's referendum: its terms, its effect, and the
/// votes it grants while it lasts (Toreador Justicar).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct ReferendumDef {
    pub terms: &'static [Term],
    pub effect: RefEffect,
    pub grants: &'static [VoteGrant],
    /// Non-Anarch titles worth -1 vote (Fee Stake: Boston).
    pub non_anarch_titles_minus: bool,
    /// Priscus -1 ballot, other titled -1 vote, read live as votes are cast
    /// (Eat the Rich).
    pub titled_minus: bool,
    /// Burning the Edge worth n more votes (Eat the Rich).
    pub edge_bonus: u8,
    /// Only this sect's vampires vote (Cardinal Benediction).
    pub only_sect: Option<Sect>,
}

/// Whom a referendum's vote penalty reaches (`ReferendumCtx::penalties`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Penalized {
    /// Vampires not of the sect (Camarilla Conclave).
    NotSect(Sect),
    /// Vampires not following the path (Absolute Tyranny [POT][PRE]).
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

/// The vampires a vote grant reaches, read live while the referendum lasts
/// (one that has already cast adds them to its cast).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Voters {
    /// A clan's vampires (Toreador Justicar, Power Structure).
    Clan(&'static str),
    /// Titled vampires of the sect, effective title and sect (Elysium: The
    /// Palace of Versailles).
    TitledSect(Sect),
    /// Vampires of the clan and sect, effective (The Eldest Are Kholo).
    ClanSect(&'static str, Sect),
    /// Seraphs (Watchtower: Greatest Fall).
    Seraph,
    /// Vampires of the title class, effective (Investiture's cardinals).
    Title(TitleClass),
}

/// +n votes to each vampire `voters` names (of the granting Methuselah's
/// when the grant comes from a card in play).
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

impl ReferendumDef {
    /// Can the terms be met (LSJ 20100129)? A choice of Methuselah only if
    /// some choice leaves the following allocation feasible.
    /// `mode`: the card's or ability's, read for Vlad Tepes's as if.
    pub fn feasible(&self, st: &GameState, seat: SeatId, actor: MinionId, mode: &ModeDef) -> bool {
        if st.seats[seat.index()].ousted {
            return false;
        }
        // A title card naming a vampire that cannot gain its title (Persona
        // Non Grata): "prohibited by card text" (LSJ 20100129). A title
        // gained without a card (Horatio Ballard's) is a legal no-op as it
        // resolves, not masked (rules-qa 17.4).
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
            return false;
        }
        let on_chosen = matches!(self.effect, RefEffect::PutOnChosen { .. });
        // Vidal Jarbeaux: as of the sect or title he would meet once.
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
                    let ok = living.iter().any(|&c| {
                        seat_filter_holds(filter, st, seat, c)
                            && match next {
                                Some(Term::Allocate {
                                    among, min_seats, ..
                                }) => recipients(st, seat, among, Some(c)).len() as u8 >= min_seats,
                                _ => true,
                            }
                    });
                    if !ok {
                        return false;
                    }
                    if matches!(next, Some(Term::Allocate { .. })) {
                        i += 1;
                    }
                }
                Term::Allocate {
                    among, min_seats, ..
                } => {
                    if (recipients(st, seat, among, None).len() as u8) < min_seats {
                        return false;
                    }
                }
                Term::ChooseSeats { min, .. } => {
                    if (living.len() as u8) < min {
                        return false;
                    }
                }
                // At least half of them: always feasible.
                Term::ChooseSeatsHalfOrMore => {}
                // One no copy in play chose (LSJ 20100129, ANK 20191228).
                Term::ChooseSeatsUnchosen { name, .. } => {
                    let taken = |s: SeatId| {
                        st.cards.iter().any(|c| {
                            c.present()
                                && LIBRARY[c.card as usize].name == name
                                && c.against.contains(s)
                        })
                    };
                    if living.iter().all(|&s| taken(s)) {
                        return false;
                    }
                }
                Term::ChooseMinions { filter, .. } | Term::DistributeBlood { filter, .. } => {
                    // A distribution needs one recipient at least; capped
                    // per vampire, enough to take every point (Free States
                    // Rant; LSJ 20010810).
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
                        return false;
                    }
                }
                Term::ChooseAshCards { of, n } => {
                    let ash = &st.seats[seat.index()].ash;
                    if ash.iter().filter(|&&c| of.matches(c)).count() < n as usize {
                        return false;
                    }
                }
                // As many as qualify, up to X (none: the term is passed).
                Term::ChooseClan
                | Term::AllocatePerChosenWithCards { .. }
                | Term::ChooseMinionsX { .. } => {}
                // A Methuselah is always there to choose.
                Term::SeatOrCard { .. } => {}
                Term::ChooseCard(filter) | Term::ChooseCardsTitledMore { filter, .. } => {
                    if !(0..st.cards.len())
                        .any(|i| crate::referendum::chooseable_card(st, CardId(i as u32), filter))
                    {
                        return false;
                    }
                }
                Term::ChooseNumber { .. } => {}
                Term::ChooseYielderPerContest => {
                    if st.contested_groups().is_empty() {
                        return false;
                    }
                }
            }
            i += 1;
        }
        true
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
            Among::OthersNotChosen => s != caller && Some(s) != chosen,
        })
        .collect()
}

pub fn seat_filter_holds(filter: SeatFilter, st: &GameState, caller: SeatId, s: SeatId) -> bool {
    match filter {
        SeatFilter::Any => true,
        SeatFilter::MorePoolThanCaller => st.seats[s.index()].pool > st.seats[caller.index()].pool,
        SeatFilter::Other => s != caller,
        // Needs the allocation: filtered where the term is offered
        // (`ReferendumCtx` options), any other reader answered true.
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

/// A strike (rulebook "Strike Effects"), from the hands, a card or a weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum StrikeKind {
    /// Hand strike: strength (+bonus) damage at close range.
    Hand { bonus: u8 },
    /// A melee weapon's strength+n damage: close range, not a hand strike.
    Melee { bonus: u8, aggravated: bool },
    /// Defensive: the opposing strike has no effect on the dodging minion.
    Dodge,
    /// Combat ends before any other strike resolves; `unlock`: the striker
    /// unlocks first.
    CombatEnds { unlock: bool },
    /// Fixed damage; `ranged` works at any range.
    Damage {
        n: u8,
        ranged: bool,
        aggravated: bool,
    },
    /// Move up to n blood from the opposing minion to the striker, before
    /// damage is mended.
    StealBlood { n: u8, ranged: bool },
    /// Torpor a vampire (wounded, LSJ 20090622-2) or burn an ally, close
    /// range (rules-qa 21.1), unpreventable (Touch of Oblivion [OBL]).
    TorporOrBurn,
    /// Torpor a vampire (wounded, LSJ 20090622-2), an ally untouched, close
    /// range (Coma [dem]); `skip_unlock` ([DEM]): no next unlock.
    Torpor { skip_unlock: bool },
    /// A strike whose effect is its card's rider (Touch of Oblivion [obl]):
    /// no damage, close range unless `ranged` (rules-qa 21.1; Molotov
    /// Cocktail's "Ranged strike"), dodged like any strike.
    CardEffect { ranged: bool },
    /// Steal the equipment named with the strike (`Side.strike_weapon`),
    /// close range (rules-qa 21.1), if still there and holdable: a weapon
    /// by its target filter (Fast Hands, Spider), any (Durga Syn).
    StealEquipment,
    /// Ranged: burn the weapon named with the strike, if still there
    /// (Voracious Vermin [ANI]).
    BurnWeapon,
    /// Burn the equipment or retainer named with the strike, close range
    /// only (rules-qa 21.1), if still there (Heroic Might, Autonomic Mastery
    /// [dom]); `damage` normal points beside, a damaging strike (Fractured
    /// Armament [POT]; LSJ 19970225).
    BurnEquipment { damage: u8 },
    /// As `BurnEquipment`, at either range (Canine Horde [ANI], Morlock).
    RangedBurnEquipment,
    /// 1 corruption counter on the opponent, enough of them to steal it
    /// (Contagion [DAI]): close range, dodged like any strike (ANK 20200909).
    Corrupt,
    /// Strength (+bonus) damage at any range, not a hand strike
    /// (Earthshock).
    RangedStrength { bonus: u8 },
    /// Burn n life from the opposing ally, at any range: no damage, so no
    /// prevention (Argent Baton against a werewolf).
    BurnLife { n: u8 },
    /// Ranged n aggravated damage to the vampires, demon allies and demon
    /// retainers in combat, the striker included (normal on it if
    /// `self_normal`), a dodge sparing only the dodger's side (Eye of
    /// Unforgiving Heaven).
    Area { n: u8, self_normal: bool },
    /// Ranged normal damage: the striker's capacity minus the opposing
    /// minion's capacity or cost, minus `minus`, read as it resolves, none
    /// below 0, at most `cap` (Scourge of Alecto).
    CapacityGap { minus: u8, cap: u8 },
    /// Take the opposing minion for good, close range, dodged like any
    /// strike, if it is still a vampire of capacity or an ally of cost at
    /// most `at_most` as the round's damage is done (Pentweret).
    StealOpponent { at_most: u8 },
    /// Ranged normal damage: the regular strike damage of the opposing
    /// weapon named with the strike (`Side.strike_weapon`), plus `plus`,
    /// the weapon not used (Machine Blitz; RTR 19980623, LSJ 20010806-1).
    ChosenWeaponDamage { plus: u8 },
    /// Close range normal damage: the printed pool cost of the opposing
    /// weapon named with the strike (Up Yours!).
    ChosenWeaponPoolCost,
}

impl StrikeKind {
    /// Usable at long range (Shadowed Eyes' "ranged strikes"; a gun's).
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

/// "Only one X each round / combat / action": one play of the card name per
/// minion per scope, a canceled play counting (Immortal Grapple rulings).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Limit {
    PerRound,
    PerCombat,
    PerAction,
    /// Once each action per copy, the card's abilities so limited sharing
    /// the use (Camarilla Conclave; rules-qa 51.2).
    PerActionCard,
    /// Each mode of a "during X" clause its own once-per-phase use, not one
    /// per copy (Carfax Abbey; rules-qa 6.6).
    PerPhaseEach,
    /// Once per referendum, unlocking mid-vote not restoring it (advanced
    /// rules §1.2.1).
    PerReferendum,
    /// As `PerReferendum`, the source's abilities so limited sharing the
    /// use (Sean Rycek's lock or blood).
    PerReferendumCard,
    /// Once per referendum for each minion using it (Tegyrius' grant to
    /// each Camarilla Banu Haqim, Rant!'s to each ready anarch).
    PerReferendumEachUser,
    /// Once each Methuselah's turn per copy or vampire ability (advanced
    /// rules §1.2.1); on a card mode per minion and card (Forced March).
    PerTurn,
    /// One play of the card each action, by any minion (Veil the Legions).
    OnePerAction,
    /// Once each combat per minion and card mode (Terror Frenzy).
    PerCombatThisMode,
    /// Once each combat per copy, the card's abilities so limited sharing
    /// the use (Dance of the Dead).
    PerCombatCard,
    /// Once each Methuselah's turn, the source's abilities so limited
    /// sharing the use (Tyler: "+1 bleed or an additional vote").
    PerTurnCard,
    /// Once each game per copy or vampire ability (Qadir al-Asmai).
    PerGame,
    /// Twice each combat per copy (Deer Rifle).
    TwicePerCombat,
    /// Once per minion and card name until its controller's next unlock
    /// phase (On the Qui Vive).
    BetweenUnlockPhases,
    /// One play of the card in this mode each action, by any minion, a
    /// canceled one counted (Hide the Heart [val]; rules-qa 46.1).
    OnePerActionThisMode,
    /// Once each round for the card, whichever of its abilities (Tinglestripe:
    /// "used to strike only once each round").
    PerRoundCard,
    /// Not by a minion that played the card by name in the previous round of
    /// this combat (Haymaker; a canceled play counted).
    NotAfterLastRound,
    /// Once each strike exchange, an additional strikes' pair its own (Bundi:
    /// "from each melee weapon strike").
    PerExchange,
    /// Once per referendum for each Methuselah using it, the source's
    /// abilities so limited sharing the use (Vox Senis: "each Methuselah
    /// gets an additional vote").
    PerReferendumEachSeat,
    /// One play of the card each combat, by any minion (Save Face).
    OnePerCombat,
    /// Once each phase per copy and target minion (Children of Osiris:
    /// "each Ministry may … during each of his or her controller's unlock
    /// phases").
    PerPhaseEachTarget,
}

/// Which Blood Brothers of the actor's circle a `Terms::CirclePicks`
/// offers (all ready, controlled by the player).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum CirclePick {
    /// Others, unlocked: they lock (Shell Game).
    OthersUnlocked,
    /// Others (Coagulated Entity).
    Others,
    /// The actor included, with 1 blood or more: they burn it (Walk of
    /// Caine).
    WithBloodSelfIncluded,
    /// The actor included (Gestalt).
    SelfIncluded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum TargetKind {
    Minion,
    Seat,
    /// A vampire in the player's uncontrolled region (slot index).
    Uncontrolled,
    /// A library card in play (equipment to steal, a card to burn).
    Card,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct TargetSpec {
    pub kind: TargetKind,
    pub filter: &'static [Requirement],
}

/// A resolved target of a play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Target {
    #[default]
    None,
    Minion(MinionId),
    Seat(SeatId),
    /// A slot of the player's uncontrolled region.
    Uncontrolled(u8),
    /// A library card in play: the action is directed at its controller
    /// unless that is the acting Methuselah (rules-qa 17.1), not at the
    /// minion it is on (rulebook "Target").
    Card(CardId),
}

impl Target {
    /// The minion targeted, where the mode's target spec makes one.
    #[track_caller]
    pub fn minion(self) -> MinionId {
        match self {
            Target::Minion(m) => m,
            _ => unreachable!("{self:?}: no minion target"),
        }
    }

    /// The card in play targeted, where the mode's target spec makes one.
    #[track_caller]
    pub fn card(self) -> CardId {
        match self {
            Target::Card(c) => c,
            _ => unreachable!("{self:?}: no card target"),
        }
    }
}

/// Where an ability used with `Choice::UseAbility` is printed: a card in
/// play (arena index) or a vampire's own text (`cards::vampires`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum AbilitySource {
    Card(CardId),
    Vampire(MinionId),
}

impl AbilitySource {
    /// The Methuselah who played its card or vampire, whoever controls it
    /// now: the reader Orun compares with the Laibon's controller (vampires
    /// are played cards, LSJ 20090205; a card in play knows who played it,
    /// LSJ 20090626; a stolen minion's ability reads as its player's, LSJ
    /// 20090930).
    pub fn player(self, st: &GameState) -> SeatId {
        match self {
            AbilitySource::Card(c) => st.cards[c.index()].owner,
            AbilitySource::Vampire(m) => st.minions[m.index()].owner_seat(),
        }
    }

    /// The card in play of an ability whose effects act on that card.
    pub fn card(self) -> CardId {
        match self {
            AbilitySource::Card(c) => c,
            AbilitySource::Vampire(m) => {
                unreachable!("an effect on its card in play, used from vampire {m:?}")
            }
        }
    }

    /// The key an "each action / combat / round" limit counts by: per copy
    /// (Kevlar Vest, rules-qa 10.3), per vampire ability (Abaddon).
    pub fn use_key(self, ability: u8) -> (AbilitySource, u8) {
        match self {
            AbilitySource::Card(_) => (self, 0),
            AbilitySource::Vampire(_) => (self, ability),
        }
    }

    /// The key a "during an action" limit counts by: per ability of a copy
    /// (Bone Shambler, rules-qa 42.9).
    pub fn action_key(self, ability: u8) -> (AbilitySource, u8) {
        (self, ability)
    }

    /// The NRA identity of the action this ability grants (spec §3.8.1), one
    /// split by target kind keeping one (`Effect::SameActionAs`, Aniel).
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

    /// The definition of ability `ability`, wherever it is printed.
    pub fn mode(self, st: &crate::state::GameState, ability: u8) -> &'static ModeDef {
        &self.abilities(st)[ability as usize]
    }

    /// The abilities printed where this one is.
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

/// Numeric terms chosen as the card is played (rules-qa 3.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Terms {
    /// An integer in `min..=max`, what is taken at resolution capped by
    /// what is there (Villein rulings).
    BloodRange { min: u8, max: u8 },
    /// 0 up to the target's blood as played, what is left taken at
    /// resolution (Minion Tap; rules-qa 38.1).
    UpToTargetBlood,
    /// X blood, 0 up to the actor's, more than needed allowed (Hidden
    /// Strength); a vampire ability's X: 0 up to its host's blood, chosen
    /// with the use (Bela Kardoza).
    XBlood,
    /// X in `min..=max`, paid in blood, never above the actor's (Monkey
    /// Wrench).
    XBloodIn { min: u8, max: u8 },
    /// X convictions, 0 up to the actor's (Living Wood Staff; X never
    /// below 0, LSJ 20030502).
    XConvictions,
    /// X, 0 up to the actor's unlocked cards of this kind (Brutal
    /// Influence: Orun).
    XUnlockedHeld(Holding),
    /// X from half the target's capacity or cost, rounded up, to the
    /// actor's unlocked cards of this kind (Exile [PRE]: Orun).
    XHeldForTarget(Holding),
    /// Up to n of the votes the referendum passed by (Voter Captivation
    /// [PRE]).
    UpToMargin(u8),
    /// The copies of this card controlled, read as the cost is paid
    /// (Creeping Sabotage).
    CopiesControlled,
    /// X: the ready unlocked vampires of this clan the player controls,
    /// counted as the card is played (Ensemble).
    OwnReadyUnlockedOfClan(&'static str),
    /// A copy in play of the name, any controller's, or none, announced
    /// like a target, burned at resolution (Vessel; rules-qa 6.7).
    BurnNamedInPlay(&'static str),
    /// Discard n cards of `of`, one at a time as the use is announced
    /// (Tension in the Ranks, The Barrens, Kasim Bayar, Alexa Draper).
    Discard { n: u8, of: CardFilter },
    /// Discard X cards of `of`, one pick at a time, Pass ending after one;
    /// X the number discarded (Angelica, LSJ 19981005).
    DiscardAny { of: CardFilter },
    /// A count in `min..=max`, chosen as the ability is used (Heart of
    /// Nizchetus; rules-qa 11.1).
    Count { min: u8, max: u8 },
    /// Blood from the target to the host, 1 up to what both allow (the
    /// host's starting life; The Vozhd of Juiz de Fora).
    LifeFromTarget,
    /// A card in the user's ash heap, chosen by name as the ability is used
    /// (Mora, the Death Seer).
    AshCard,
    /// A card the host played in the combat just ended, still in the
    /// user's ash heap, named as the ability is used, to hand (Marthe
    /// Dizier; `ActionCtx::combat_played`).
    CombatPlayedAshCard,
    /// A card with two copies in the prey's ash heap, named as announced,
    /// both removed at resolution (Giovanni del Georgio).
    PreyAshPair,
    /// A card of the prey's ash heap named as played, in `PlayCtx::ash`
    /// (Victim of Habit).
    PreyAshCard,
    /// Another vampire able to hold the target card, which moves onto it:
    /// the user's, torpor too (Luciano Carvalho, rules-qa 41.7), or
    /// `anyone`'s, `ready` only (Jayne Jonestown).
    VampireToHoldTarget { anyone: bool, ready: bool },
    /// X pool, 1 to the user's pool (Oxford University, England).
    XPool,
    /// X counters, 1 to the card's counters (Alamut).
    XCounters,
    /// An ally in any ash heap, the ash heap then the ally, named as played
    /// (Psychophagia; rules-qa 32.12).
    AnyAshAlly,
    /// As `AnyAshAlly`, an ally burned from play (`Seat::burned_allies`;
    /// Pressing Flesh, LSJ 20100325-2).
    AnyAshBurnedAlly,
    /// A retainer from hand matching the filter to employ, card and version
    /// named as played (Pack Alpha [ani]: an animal; LSJ 20100130; Nosferatu
    /// Bestial: one requiring Animalism).
    EmployFromHand(CardFilter),
    /// As `EmployFromHand`, requirements ignored, the basic version always
    /// (Biothaumaturgic Experiment [tha]; LSJ 20080803).
    EmployFromHandIgnoring(CardFilter),
    /// An ally or retainer from hand to recruit or employ, named as played
    /// (Piper).
    RecruitOrEmployFromHand,
    /// A card of the directed-at Methuselah's hand, by name, the choice
    /// showing the hand; discarded at resolution (Richard de Worde).
    DirectedHandCard,
    /// Equipment from hand, named as played, outside an action (Angel's
    /// Gift, Contraband; LSJ 20100130); `blood_share`: up to half its pool
    /// cost paid in blood (Contraband [OBF]).
    EquipFromHand {
        filter: CardFilter,
        blood_share: bool,
    },
    /// A non-ranged strike card in hand requiring this Discipline, played
    /// as if ranged when this card resolves (Blood of the Cobra [QUI];
    /// owner, rules-qa 131.5).
    StrikeFromHand(&'static str),
    /// The prey's vampire is the target, the predator's `PlayCtx::picks[0]`,
    /// both targets (Taunt the Caged Beast [ANI]; rules-qa 71.21).
    TauntPair,
    /// "Up to two": a second minion meeting the mode's own target filter,
    /// or none (Pass), picked as played (`PlayCtx::picks[0]`, the action
    /// directed at its Methuselah too: Liberty Club Intrigue);
    /// `same_controller`: the first's controller's (Shattering Crescendo).
    OptionalSecondTarget { same_controller: bool },
    /// A ready vampire of the clan the user controls, as played; `other`:
    /// not the target (Priority Contract, Toreador Grand Ball; rules-qa 28.5).
    OwnOfClan { clan: &'static str, other: bool },
    /// An ally of these subtypes the user controls, the target too
    /// (`PlayCtx::chosen`: Funeral Wake [NEC]'s "up to two", the target
    /// again picking none more).
    OwnAllyOfSubtype(&'static [crate::library::Label]),
    /// X up to the animals in hand, chosen as the card is played (Call the
    /// Wild Hunt [ANI][PRO]).
    XAnimalsInHand,
    /// Any Methuselah's Black Hand vampire in play, chosen as the card is
    /// played (Hand Contract; rules-qa 28.5).
    AnyBlackHandVampire,
    /// X Blood Brothers of the actor's circle, picked one at a time as
    /// played, Pass stopping (`PlayCtx::picks`; Shell Game, Walk of Caine,
    /// Gestalt, Coagulated Entity).
    CirclePicks(CirclePick),
    /// Up to n other minions the player controls, torpid ones too (D28),
    /// picked one at a time as played, Pass stopping (`PlayCtx::picks`;
    /// Blessing of the Name).
    OwnOtherMinionsUpTo(u8),
    /// A superior Discipline of the actor's the target lacks at superior
    /// (Sanguine Instruction; `PlayCtx::discipline`).
    SuperiorDiscipline,
    /// Any superior Discipline of the actor's (Field Training: a target
    /// already superior gains nothing, a legal no-op).
    ActorSuperiorDiscipline,
    /// Any Discipline the target lacks at superior (Spontaneous Power;
    /// `PlayCtx::discipline`).
    AnyDiscipline,
    /// A Discipline the ability's host vampire has at inferior, chosen as
    /// the ability is used (Camarilla Vitae Slave).
    InferiorDiscipline,
    /// Which of the actor's recent blood gains the card answers, by amount
    /// (`PlayCtx::x`; Slake the Thirst, LSJ 20100203).
    ActorGain,
    /// How many cards of the filter in hand the card takes as it resolves,
    /// from none to all (`PlayCtx::x`; Gift of Proteus, PIB 20150428).
    HandCards(CardFilter),
    /// Life Boon's gift: from the target's debt plus 1 up to leaving its
    /// player 1 pool.
    BoonPool,
    /// X is the minion target's capacity, no decision (Chameleon).
    TargetCapacity,
    /// A burned vampire in the user's ash heap, by crypt card, chosen as
    /// the card is played (Redeem the Lost Soul; `PlayCtx::ash`).
    OwnAshVampire,
    /// `OwnAshVampire` burned from play, with these superior Disciplines
    /// printed (Blessed Resilience), as `Requirement::OwnAshBurnedVampire`.
    OwnAshBurnedVampire {
        superior: &'static [&'static str],
        yours_since_last_turn: bool,
    },
    /// A vampire of the player's uncontrolled region meeting the filter
    /// read against the minion target, by slot, chosen after the target as
    /// the card is played (`PlayCtx::commanded`'s first: Tend the Flock,
    /// Thicker than Blood).
    OwnUncontrolled(&'static [Requirement]),
    /// n ash heap library cards, named one at a time as played, a name
    /// again only for another copy (Sudario Refraction).
    AshCards(u8),
    /// X (+ `more`) younger uncontrolled vampires named one at a time as
    /// played, X paid in blood (`PlayCtx::commanded`; Chain of Command, D1).
    CommandPicks,
    /// The Hold's card of the target's ash heap, named as played
    /// (`PlayCtx::ash`; Cold Amber's Hold, D1, rules-qa 60.17).
    HoldCardOfTarget,
    /// X: the copies of this card already played in this combat, by either
    /// combatant, canceled ones too, no decision (Groaning Corpse).
    NamePlayedThisCombat,
    /// n copies of one card from hand, one at a time as the use is
    /// announced, the first pick naming the card (Specialization).
    DiscardSameName(u8),
    /// A card of the filter from the acting Methuselah's hand, by name, the
    /// choice showing those cards; discarded and replaced at resolution
    /// (Sergei Voshkov).
    ActingHandCard(CardFilter),
    /// A political action card's mode in hand (`PlayCtx::named`) or a
    /// political action a card in play grants (`PlayCtx::named_ability`),
    /// its referendum called at resolution (Charming Lobby).
    NamedReferendum,
    /// Any library card name (`FindCard`, one per name), kept in
    /// `PlayCtx::ash_names[0]` (Precision).
    AnyCardName,
    /// Minions of any Methuselah, picked one at a time as played
    /// (`PlayCtx::picks`), each meeting `filter` as a minion target; X, the
    /// blood cost, is the picks less `extra` or plus `fewer` (Bloodlust:
    /// X or X+1; Command the Legion: X-1); `one_exempt`: one vampire pick
    /// may fail `filter` (Command the Legion [DOM]'s "same age or older");
    /// `boost`: a vampire pick younger than the actor's capacity raised by
    /// points X also pays, as many as the oldest pick needs (Blessed
    /// Audience [MEL]).
    XMinionPicks {
        filter: &'static [Requirement],
        extra: u8,
        fewer: u8,
        one_exempt: bool,
        boost: bool,
    },
    /// A clan with a vampire in play younger than the actor, chosen as
    /// played (`PlayCtx::clan`; Condemn the Sins of the Father).
    ChooseYoungerClan,
    /// An ally or retainer of the player's ash heap burned from play since
    /// their last turn, named as played (`PlayCtx::ash`; Compel the Spirit,
    /// D1).
    OwnAshMinionCardBurnedSinceLastTurn,
    /// A card in play or in any ash heap, by name, as played: a library
    /// card's (`PlayCtx::ash_names[0]`) or a crypt card's (`PlayCtx::ash`)
    /// (Gramle, D1).
    NameInPlayOrAsh,
    /// A unique vampire of any ash heap, the heap then the vampire, then X
    /// up to the actor's blood less the card's cost, chosen as played
    /// (`PlayCtx::ash`, `PlayCtx::x`; The Eternal Mask, D1).
    AnyAshUniqueVampireWithBlood,
    /// X + `more` points allocated one at a time as played among minions of
    /// any Methuselah, a minion again for another point (`PlayCtx::picks`,
    /// `PlayCtx::points`); X, the blood cost, is the points less `more`
    /// (Will-o'-the-Wisp [chi]; X 0 allowed, LSJ 20030502).
    XPointsAmongMinions { more: u8 },
    /// Remove X cards of `of` from any ash heaps from the game, one pick
    /// at a time (the heap, then the card), Pass ending after one; X the
    /// number removed (Luna Giovanni; `Flow::AbilityTerms::heap`).
    RemoveFromAnyAsh { of: CardFilter },
    /// Any Discipline, one already superior a legal no-op (Infernal Pact;
    /// `PlayCtx::discipline`).
    Discipline,
    /// A Discipline another ready vampire of the actor's controller has at
    /// superior, named as the action is declared (Nickolai;
    /// `Interrupt::NameActionDiscipline`, rules-digest D1).
    OtherOwnReadySuperiorDiscipline,
    /// A second minion of the target filter, mandatory, distinct
    /// (`PlayCtx::picks`; Esbat's "each of two"); the mode masked with none;
    /// `paired`: of the first's clan and controller (Sires Command, Childer
    /// Inherit).
    SecondTarget { paired: bool },
    /// Any Methuselah's vampire of the clan in play, chosen as the card is
    /// played, or one of the player's playing as it for this card (Dirty
    /// Contract; rules-qa 28.5, ANK 20220816-2).
    AnyVampireOfClan(&'static str),
    /// A card of any ash heap the pick names, the heap then the card, as
    /// played (`PlayCtx::ash`, a crypt card with `ash_crypt`; D1).
    AnyAshPick(AshPick),
    /// The player's vampire the target seat contests, chosen as played
    /// (`PlayCtx::chosen`; Clio's Kiss [TEM]).
    OwnContestedVampire,
    /// A minion (`PlayCtx::chosen`) or library card (`chosen_card`) of the
    /// player's another Methuselah's copy contests, chosen as played, a
    /// title apart (Thanks for the Donation).
    OwnContestedCard,
    /// The minion the target card goes to, any Methuselah's, other than its
    /// host, as the holder admits, chosen as played (`PlayCtx::chosen`;
    /// Shadow of Taint; rules-digest D1).
    CardDestination(Holder),
    /// X from 0 to n, at most the cards left in hand, chosen as the card is
    /// played (The Death of My Conscience).
    XHandCardsUpTo(u8),
    /// X cards of `of` in the player's ash heap, named one at a time as
    /// played (`PlayCtx::ash_names`), Pass ending; X the names, paid in the
    /// actor's blood (Summon Spirit Beast; rules-digest D1).
    XOwnAshCards(CardFilter),
    /// X distinct-copy cards of `of` in the player's hand, named one at a
    /// time as played (`PlayCtx::ash_names`), Pass ending; X the names,
    /// paid in pool (Shock Troops; LSJ 20001103).
    XHandCards(CardFilter),
    /// One card of `of` in the user's prey's ash heap, removed from the game
    /// as picked; masked with none (Prejudice; `Flow::AbilityTerms::heap`).
    RemoveFromPreyAsh { of: CardFilter },
    /// Any clan, chosen as the card is played (`PlayCtx::clan`; Trophy:
    /// Clan Respect).
    Clan,
    /// `min` to `max` minions of any Methuselah, picked one at a time as
    /// played (`PlayCtx::picks`), each meeting `filter` as a minion
    /// target; fewer than `min` to pick, the card is not offered
    /// (Inquisition, Shared Nightmare). The action is directed at each
    /// pick's controller (D19).
    MinionPicks {
        filter: &'static [Requirement],
        min: u8,
        max: u8,
    },
    /// A political action card in another Methuselah's ash heap, the heap
    /// then the card, named as played (`PlayCtx::ash`), one whose
    /// referendum the actor could call with it from hand now
    /// (`Engine::others_ash_referendums`): its referendum called at
    /// resolution, the card removed from the game; none, not offered
    /// (Bujo; LSJ 20050308, LSJ 20100725).
    OthersAshReferendum,
    /// A vampire of any Methuselah's uncontrolled region but the target
    /// slot, the region then the vampire, named as played (`PlayCtx::ash`'s
    /// seat, `PlayCtx::commanded[0]`; Undue Influence [chi]): the action
    /// directed at that region's owner if another's.
    UncontrolledSourceAny,
    /// A card of the player's prey's uncontrolled region, by position,
    /// named as played (`PlayCtx::ash`'s seat, `PlayCtx::commanded[0]`;
    /// Brainwash, LSJ 20040728).
    PreySlot,
    /// X blood of the acting minion, 1 up to the stealth one above the
    /// attempting minion's intercept, chosen as used (Forest of Shadows).
    XBloodToOneAboveIntercept,
    /// A combat card the host played in any combat of the action just
    /// resolved, still in the user's ash heap, named (`FindCard`) and put
    /// on top of their library (Henry Taylor;
    /// `ActionCtx::action_combat_played`).
    ActionCombatPlayedAshCard,
    /// X pool, 0 up to n and the user's pool (Powerbase: Washington, D.C.).
    XPoolUpTo(u8),
    /// X counters, from one above the target's capacity up to the card's
    /// counters (Grand Temple of Set).
    XCountersAboveTargetCapacity,
    /// X blood, 0 up to the actor's after the fixed cost and the cards its
    /// player holds beside this one (Eruption of Vitae [QUI]: X discarded).
    XBloodWithinHand,
}

/// What `Terms::AnyAshPick` names in an ash heap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum AshPick {
    /// A mortal ally or retainer, or an imbued (rules-digest §3.6; ANK
    /// 20200203-2: a ghoul is none).
    Mortal,
    /// A minion or retainer burned from play since the player's last turn
    /// (LSJ 20020429; a vampire burned while controlled, ANK 20210813).
    BurnedSinceYourLastTurn,
    /// A non-unique equipment, a locquipment included.
    NonUniqueEquipment,
    /// A minion card (a crypt card, an ally) or a retainer (Vulture's
    /// Buffet).
    MinionOrRetainer,
    /// A card of this type burned from play since the player's last turn,
    /// library cards only (Resurrection [obe]/[OBE]; LSJ 20011216-1).
    BurnedSinceYourLastTurnOf(crate::library::CardType),
    /// A vampire: a crypt card, not an imbued; a created vampire is a
    /// library card there (LSJ 20020115; Lifeless Tongues).
    Vampire,
    /// A minion (a crypt card, an ally) burned from play since the
    /// player's last turn, in another Methuselah's ash heap (Daemonic
    /// Possession; LSJ 20020429).
    OthersMinionBurnedSinceYourLastTurn,
    /// A non-location equipment of another Methuselah's ash heap, unique
    /// ones too if set (Grasp the Ghostly).
    OthersNonLocationEquipment { unique: bool },
}

/// Who may receive the card `Effect::TargetCardToChosen` moves: one of the
/// player's ready minions (Arcane Appraiser) or vampires, torpid ones too
/// (Dauntain Black Magician; rules-digest D28).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Holder {
    ReadyMinion,
    Vampire,
    /// Any Methuselah's ally (Shadow of Taint [dom]).
    Ally,
    /// Any Methuselah's minion on whom the card could be played, not a
    /// vampire older than its host (Shadow of Taint [val];
    /// `Engine::card_destination_ok`).
    WherePlayable,
    /// A vampire of the player's, torpid too (Shepherd's Innocence [ani]:
    /// "any vampire you control"); the player's read where it is chosen.
    OwnVampire,
}

impl Holder {
    /// `v` may receive the card as this holder.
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

/// What a rock-paper-scissors game (`Effect::RockPaperScissors`) is played
/// for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum RpsStakes {
    /// A tie: each discards `tie_random` at random; else the loser
    /// discards their hand; all replaced (Cracking the Wall).
    Hands { tie_random: u8 },
    /// The winner steals `stake` pool; each tie plays again for `raise`
    /// more (Malkavian Game).
    Pool { stake: u8, raise: u8 },
}

/// A bonus lasting on a minion until an expiry (`Minion::timed`): Dive
/// into Madness [dem], Gear Up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Lasting {
    Stealth(i8),
    Strength(i8),
    /// Superior level in this Discipline (lower case).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    Superior(crate::StaticStr),
    /// Its hand strikes' damage is aggravated (Mantle of the Bestial
    /// Majesty).
    AggravatedHands,
    /// Bleed added (Andre LeRoux).
    Bleed(i8),
    /// Unlocks as `next_turn` sweeps it, pushed with `Expiry::EndOfTurn`
    /// only (`GameState::unlock_at_end_of_turn`: Enkidu, The Noah's
    /// employ, NRA PAC's equipping).
    UnlockAtEndOfTurn,
    /// May unlock as the minion phase ends, pushed with `Expiry::EndOfTurn`
    /// (Code of Samiel).
    MayUnlockAfterMinionPhase,
    /// Plays cards as a vampire by this grant (Leech: an ally or an
    /// imbued; `GameState::as_vampire_grants`).
    PlaysAsVampire(AsVampire),
    /// Maneuvers and presses only from cards played requiring one of these
    /// (Target Leg).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    Hobbled(crate::StaticSlice<crate::StaticStr>),
    /// After a successful action of its, once, while of `sect` (read
    /// then), may burn `blood` to unlock (Danse Macabre; spent on use,
    /// `ActionCtx::lasting_unlock`).
    MayUnlockForBloodAfterSuccess {
        blood: u8,
        sect: Sect,
    },
    /// +n votes, a bonus vote (Political Struggle; `GameState::lasting_votes`).
    Votes(i8),
    /// Cards played requiring any Discipline cost this minion n fewer blood
    /// (High Orun; rules-digest D29: the played mode).
    DisciplineBloodOff(u8),
    /// Cannot enter or be in combat, nor block, this turn
    /// (`GameState::sidelined`: Heaven's Gate).
    Sidelined,
    /// +n strength while it has `life` life or more, read live (Demdemeh's
    /// ally; `GameState::lasting`).
    StrengthWhileLifeAtLeast {
        life: u8,
        n: i8,
    },
    /// Plays cards requiring `discipline` as if it had its basic level,
    /// `superior` both, without having it (Shared Strength;
    /// `GameState::lasting_plays_as`).
    PlaysDisciplineAs {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        discipline: crate::StaticStr,
        superior: bool,
    },
    /// Cannot block (Shared Nightmare; `GameState::cannot_block`).
    CannotBlock,
    /// Casts no votes or ballots (Shared Nightmare;
    /// `ReferendumCtx::may_vote`).
    CastsNoVotes,
    /// +1 level of this Discipline (lower case), a vampire's, superior at
    /// most, no capacity (Vial of Elder Vitae).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    DisciplineLevel(crate::StaticStr),
    /// Plays the strikes requiring Blood Sorcery not usable in the first
    /// round in it (Shotgun Ritual; `GameState::sorcery_first_round`).
    FirstRoundSorceryStrikes,
    /// Attempts no bleed and no political action (Shock Troops' vampires).
    NoBleedOrPolitical,
    /// Immune to non-aggravated damage (Bloodform [VIC];
    /// `GameState::immune_non_aggravated`).
    ImmuneNonAggravated,
    /// Treated as a mortal ally for the action under way, its blood its life
    /// (The Grandest Trick; `Expiry::Action`).
    AsMortalAlly,
    /// Cannot play reaction cards, block, or cast votes or ballots this turn
    /// (Expulsion; `Expiry::EndOfTurn`).
    Expelled,
}

/// The zones a search onto a card takes from (`Effect::SearchStore`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum StoreFrom {
    /// Up to n, from the library (Black Market Cache).
    Library,
    /// Up to n, from the library and the ash heap (Mokolé Blood).
    LibraryAndAsh,
    /// Exactly n while there are any, from the hand (replaced), the ash heap
    /// and the library (Inceptor: "put three cards"; ANK 20220903).
    HandAshOrLibrary,
}

/// A created vampire's clan (`Effect::BecomesVampire`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum BornClan {
    Sire,
    Of(&'static str),
    Clanless,
}

/// The Portrait's printed bands, by the revealed crypt card's clan and
/// cost (`Effect::RevealPreyCryptTopBands`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub struct CryptBands {
    /// Of this clan, the actor burns `clan_burn` blood.
    pub clan: &'static str,
    pub clan_burn: u8,
    /// Below `low_below`, the actor gains `low_gain`.
    pub low_below: u8,
    pub low_gain: u8,
    /// Up to `high_above`, the actor unlocks and must bleed the target next,
    /// at +`bleed` bleed and +`stealth` stealth; above it, burns
    /// `high_burn`.
    pub high_above: u8,
    pub bleed: i8,
    pub stealth: u8,
    pub high_burn: u8,
}

/// The allies `Effect::CannotBlockThisAction` bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum AllyBar {
    None,
    All,
    NonMortal,
}

/// The vampires `Effect::CannotBlockThisAction` bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum VampireBar {
    None,
    YoungerThanActing,
    CapacityBelow(u8),
}

/// An aim's clause as its strike's damage is successfully inflicted
/// (`Effect::AimOnHit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum AimHit {
    /// No additional strikes nor presses this round (Target Head; LSJ
    /// 20011214-5).
    NoAdditionalNorPress,
    /// The aimer's player may set the next round's range (Target Head).
    MaySetNextRange,
    /// n strength for the rest of the action, or of the combat without
    /// one (Target Hand).
    StrengthThisAction(i8),
    /// The aimer's player may burn a weapon of the struck minion's (Target
    /// Hand).
    MayBurnWeapon,
    /// The rest of the action, maneuvers and presses only from cards
    /// played requiring one of these (Target Leg; `Lasting::Hobbled`).
    ManeuversPressesOnlyRequiring(&'static [&'static str]),
    /// A vampire struck does not unlock as normal at its next unlock phase
    /// (Spike-Thrower; LSJ 20050114).
    VampireSkipsNextUnlock,
}

/// Who gets the optional press of `Effect::RoundPressByDamage`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum DamagePress {
    /// The opposing minion, if its strikes successfully inflicted any damage
    /// on the actor this round (Backstep).
    OpposingIfHit,
    /// The combatant whose strikes inflicted more damage on the other this
    /// round, prevented or not (Haymaker; `Side::struck_round`).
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

/// A requirement to play a card that a vampire printing
/// `Stat::MeetsRequirementsOncePerGame` meets once each game (Vidal
/// Jarbeaux): a clan, a sect, a title, a vampire trait (LSJ 20081120-1;
/// a Sabbat path, slave and circle too: owner, 2026-11-12).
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
    /// The nondescript "X votes" title, meeting "titled" only, once
    /// whatever X (ANK 20211019).
    Votes,
    Slave,
    /// "A Blood Brother of the same circle as" the other one.
    Circle,
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_str"))]
    Path(crate::StaticStr),
    /// "Non-" requirements: vampire traits too (LSJ 20081120-1).
    Untitled,
    NotRedList,
    NotSterile,
}

/// Every specific title class: "a titled vampire" chooses one of them
/// (LSJ 20050128).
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
    /// The sect a title belongs to: one meeting it as if is of that sect
    /// (LSJ 20050128).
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
