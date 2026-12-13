//! Where each requirement is read, and the requirement each ability cost
//! implies: conventions of the definitions, checked over every
//! definition by the tests below.

use super::{Actor, Effect, Hook, ModeDef, Requirement};

/// An evaluator of requirements: which positions of a definition really read a
/// requirement depends on the evaluator the engine runs there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    /// `holds`: play context (seat, actor, card, action, combat, referendum).
    Play,
    /// `holds_for_host`: host of the card in play, or the vampire itself.
    Host,
    /// `holds_for_card`: the card in play itself.
    Card,
    /// `holds_for_minion`: target minion, term choice, or live `Effect::If`.
    MinionTarget,
    /// `holds_for_uncontrolled`: uncontrolled vampire.
    UncontrolledTarget,
    /// `holds_for_seat`: target Methuselah.
    SeatTarget,
    /// `holds_for_card_target`: targeted card in play.
    CardTarget,
    /// `GameState::printed_holds`: printed modifier on a vampire.
    Printed,
    /// `GameState::rider_holds`: rider's card predicates.
    Rider,
    /// Checked directly by engine code; `holds` passes it as `true`.
    Engine(Site),
}

/// The engine site reading an engine-checked requirement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Site {
    PlayOptions,
    PlayTarget,
    CardTargetQualifies,
    AbilityTargets,
    AbilityWindow,
    /// `Engine::ability_holds`, every in-play ability: read by name.
    AbilityGate,
    /// `Engine::ability_holds`, card abilities only (host/bearer/chosen/lock).
    AbilityGateCard,
    /// `Engine::ability_options`, `Actor::Controller` minion target.
    ControllerTarget,
    VampireAbility,
    /// `Engine::as_played_request` in `Window::CardAsPlayed`.
    AsPlayed,
    CardRider(Hook),
    VampireRider(Hook),
}

impl Requirement {
    /// Reads a minion's capacity or age (affected by reader-dependent capacity
    /// modifiers), not its seat's combat side; an ability's reader is
    /// `AbilitySource::player`.
    pub fn reads_capacity(self) -> bool {
        use Requirement as R;
        matches!(
            self,
            R::FoughtByYoungerActing
                | R::BlockingYoungerActing
                | R::ActingCapacityAtLeast(_)
                | R::ActingCapacityAtMost(_)
                | R::ActingYounger
                | R::ActingAllyOrYounger
                | R::ActorCapacityAtLeast(_)
                | R::AttemptingAllyOrYounger
                | R::AttemptingYoungerVampire
                | R::AttemptingCapacityAtLeast(_)
                | R::PlayedByAllyOrCapacityAtMost(_)
                | R::PlayedByVampireCapacityAtMost(_)
                | R::PlayedByYoungerVampire
                | R::CombatOpponentYounger
                | R::Younger
                | R::YoungerThanPlayer
                | R::TargetOlder
                | R::AllyOrYounger
                | R::TargetAllyOrCapacityAtMost(_)
                | R::TargetCapacityAtLeast(_)
                | R::TargetCapacityAtMost(_)
                | R::TargetCapacityBelowX
                | R::TargetCapacityAtMostTwiceHeld(_)
                | R::TargetCapacityAtMostActorTimes(_)
        )
    }

    /// The evaluators that really read this requirement (any other passes it as
    /// `true`): it belongs in a position whose evaluators meet these.
    pub fn slots(self) -> &'static [Slot] {
        use Requirement as R;
        use Slot as S;
        match self {
            R::ActorNotClan(..)
            | R::AttemptingCapacityAtLeast(..)
            | R::AttemptingAllyOrYounger
            | R::AttemptingYoungerVampire
            | R::OwnMinionInCombat
            | R::AnyAttemptNeedsIntercept
            | R::StrikeNormalDamagePending
            | R::StrikeAggravatedDamagePending
            | R::ChoosesStrikeFirst
            | R::EffectNormalDamagePending
            | R::ActorAllyCard(..)
            | R::ActionRequiresClanOrDiscipline(..)
            | R::NoVampireNamedButInCrypt(..)
            | R::DirectedAtYourReadyClan(..)
            | R::DirectedAtYourOtherOfSect(..)
            | R::TermsChoseYourReadyClan(..)
            | R::PlainEquipFromHandOncePerTurn
            | R::OwnActionCardCosts(..)
            | R::OwnActionCardToAsh
            | R::NoOptionalActionThisTurn
            | R::AllyInAnyAsh
            | R::MinionInAnyAsh
            | R::BurnedAllyInAnyAsh
            | R::OwnAshMinionCardBurnedSinceLastTurn
            | R::UniqueVampireInAnyAsh
            | R::AshPickInAnyAsh(..)
            | R::AshHasAlly(..)
            | R::PlayedCardIsMaster
            | R::PlayedByOtherSeat
            | R::NotOwnTurn
            | R::DirectedAtYou
            | R::ActingNotYourPredator
            | R::BleedSuccessful
            | R::BledSeatInGame
            | R::BledLibraryNotEmpty
            | R::BledCryptNotEmpty
            | R::BleedAmountAtLeast(..)
            | R::BlocksDeclined
            | R::AfterBlocksDeclined
            | R::StealthNeeded
            | R::InterceptNeeded
            | R::LockedActor
            | R::ActorInTorpor
            | R::ActorSucceededThisTurn
            | R::NoOtherOwnAttemptedThisTurn
            | R::ControlsReadyTitled(..)
            | R::ControlsReadySectCapacityAtLeast(..)
            | R::ControlsReadySect(..)
            | R::ControlsReadyOfSect(..)
            | R::MasterPhaseActionLeft
            | R::PreyBurnedPool
            | R::ControlsReadyOnPath(..)
            | R::ActingFollowsPath(..)
            | R::NoQueuedCombat
            | R::ActingAllyOrYounger
            | R::ActorNotActing
            | R::ActionRequiresPath(..)
            | R::ActingAllyOf(..)
            | R::ActingHoldsNone(..)
            | R::ActingHolds(..)
            | R::BlockingYoungerActing
            | R::FoughtByYoungerActing
            | R::BlockingActingOfSect(..)
            | R::FoughtByActingOfSect(..)
            | R::BlockingActingAlly
            | R::FoughtByActingAlly
            | R::FightsAlly
            | R::ActorUnlockedToLock
            | R::ActorAttempting
            | R::AttemptingOfActorsMasterClan
            | R::BlockerAllyOrCapacityAtMost(..)
            | R::ActionCombatRoundsAtMost(..)
            | R::ActorBloodLostThisActionBelow(..)
            | R::ActorEndedNoCombatEarly
            | R::PlayedPutsOnUncontrolledWith(..)
            | R::TargetOfActingOfSect(..)
            | R::TermsChoseActor
            | R::BlockedByVampireOfSect(..)
            | R::ActorAllyOf(..)
            | R::AttemptingAllyOf(..)
            | R::NoAimYet
            | R::HandNotEmpty
            | R::CryptNotEmpty
            | R::ActorBurnedPreyMinion
            | R::ActorBurnedMinion
            | R::ActorBurnedTitled { .. }
            | R::ActorBurnedContracted
            | R::OpponentCapacityOrCostAtMost(..)
            | R::ControlsReadyClan(..)
            | R::OwnReadyClanWithBlood(..)
            | R::ActingVampire
            | R::ActingCapacityAtLeast(..)
            | R::ActingCapacityAtMost(..)
            | R::OthersAttemptNeedsIntercept
            | R::ActingClan(..)
            | R::NotFirstActionOfPhase
            | R::AnarchCardInAshAndHand
            | R::SectCombatWithYours(..)
            | R::PoolAtLeast(..)
            | R::OutOfTurnMasterLeft
            | R::RangeClose
            | R::RangeLong
            | R::ActorBeingBurned
            | R::ActorBlockedThisCombat
            | R::OpposingStrikingWithRangedWeapon
            | R::OwnCombatantDamagePending { .. }
            | R::InflictedThisRound
            | R::OpponentJustLostToDamage
            | R::BothCombatantsReady
            | R::BothCombatantsSect(..)
            | R::BothCombatantsOthersVampires
            | R::CombatWouldEnd
            | R::DamagePending
            | R::OpponentGoingToTorpor
            | R::ActorGoingToTorpor
            | R::ActorNotGoingDown
            | R::NonAggravatedDamagePending
            | R::AggravatedDamagePending
            | R::GunStrikeDamagePending
            | R::MeleeWeaponStrikeDamagePending
            | R::NonGunDamagePending
            | R::NoContinuePress
            | R::ActorHasBlocked
            | R::ActorCapacityAtLeast(..)
            | R::ActorCanDiablerize
            | R::DiablerieStrikeRound
            | R::CombatOpponentYounger
            | R::ActorCryptVampire
            | R::DiablerizedCapacityAtLeast(_)
            | R::DiablerizedAboveTwiceDiablerist
            | R::ActorUnmergedBase
            | R::DirectedAtOwnClan(_)
            | R::ActingIsAlly
            | R::ControlsOtherUnlockedAnarch
            | R::HandStrikeInflicted
            | R::PollingStep
            | R::ActorNotForcedYet
            | R::AnyPollingStep
            | R::ActorCalledReferendum
            | R::ActorActing
            | R::ActionSuccessful
            | R::ActionNotFizzled
            | R::ActionHadCombat
            | R::ActionDuringOrHadCombat
            | R::RescuedFromTorpor
            | R::ActorDiablerised
            | R::ActingOtherController
            | R::OtherActingControlled
            | R::OwnActing
            | R::ActingNamed(..)
            | R::NoActionUnderway
            | R::ActionUnderway
            | R::ControlsReadyVampires(..)
            | R::ControlsReadyImbued
            | R::ReadyImbuedInPlay
            | R::ActingSectIn(..)
            | R::ActingTitleIn(..)
            | R::ActingUntitled
            | R::ControlsCardWith(..)
            | R::ActingSectNot(..)
            | R::ActingLacksDiscipline(..)
            | R::ActingHasDiscipline(..)
            | R::ActingBlackHand
            | R::ActingNotBlackHand
            | R::ActingNotSeraph
            | R::AttemptingBlackHand
            | R::DirectedHandNotEmpty
            | R::YourAttemptNeedsIntercept
            | R::OtherActingClan(..)
            | R::OtherActingInfernal
            | R::OwnTurn
            | R::ActorMustHunt
            | R::DiscardPhaseActionLeft
            | R::NoActionAnnouncedThisTurn
            | R::MasterCardPlayed
            | R::ActionRequiresAnarch
            | R::LibraryAtLeast(..)
            | R::LookedLibraryNotEmpty(..)
            | R::AshAtLeast(..)
            | R::NoVotesCast
            | R::CallerTitledOfSect(..)
            | R::ReferendumPassed
            | R::ActorNotVotingFor
            | R::ActorWithout(..)
            | R::ActorHoldsFewer(..)
            | R::ActorHoldsUnlocked(..)
            | R::ActorHoldsAtLeast(..)
            | R::GainedVpThisAction
            | R::VictoryPointsAtLeast(..)
            | R::PreyAshHasPair
            | R::ActorInfernal
            | R::ActorSeraph
            | R::LastCombatantsReady
            | R::OtherOwnClanFoughtLastCombat(..)
            | R::NotPlayedThisAction(..)
            | R::ActorNotPlayedThisAction(..)
            | R::UncontrolledAtLeast(..)
            | R::OwnAshNotEmpty
            | R::PreyAshNotEmpty
            | R::PreyAshAnyNotEmpty
            | R::NoGreatBeastControlled
            | R::ManeuverToClose
            | R::ManeuverToLong
            | R::ContinuePressStands
            | R::InitialStrike
            | R::OpposingWeapon
            | R::ActorUnlocked
            | R::ActorMayUseEquipment
            | R::InflictedMoreThisRound
            | R::ActingYounger
            | R::RecruitingSubtype(..)
            | R::OpponentWithout(..)
            | R::PlayedCardType(..)
            | R::PlayedNotCardType(..)
            | R::NoCryptEmpty
            | R::PredatorAndPreyReadyVampires
            | R::ActionBlocked
            | R::NoSuperiorVeilThisTurn
            | R::StrikeDamagePending
            | R::NoReactionPlayed
            | R::BlockerOwnAnarch
            | R::BlockerYours
            | R::BlockerOwn
            | R::BlockerReadyAfterItsCombat
            | R::ActorNotBlocker
            | R::SameCircleAsActing
            | R::SameCircleAsOwnCombatant { .. }
            | R::OwnCombatantsOpponentReady
            | R::BoonableBleed
            | R::BleedAtYouUnboonedForOne
            | R::ControlsOtherReadyUnlockedSameCircle
            | R::ActorUnprintedCircle
            | R::ActorGainedBlood
            | R::NoSlaveInstead
            | R::MaskCapable
            | R::NoReadyBlackHand
            | R::BlackHandVampireInPlay
            | R::ControlsLockedMinion
            | R::ControlsLockedInfernal
            | R::BlockCombatRound(..)
            | R::DirectedAtYourAlly
            | R::ActingByPredatorOrPrey
            | R::ActorUnmergedAdvanced
            | R::ActorPassedReferendumThisTurn
            | R::ActorHiredByActionThisTurn
            | R::ActorEquippedByActionThisTurn(..)
            | R::ActorEquipActionThisTurn
            | R::OwnUncontrolledVampire
            | R::PlayedByAllyOrCapacityAtMost(..)
            | R::PlayedByVampireCapacityAtMost(..)
            | R::PlayedByYoungerVampire
            | R::PlayedActionCardTargetsYou
            | R::OwnAshVampire
            | R::OwnAshBurnedVampire { .. }
            | R::ActionCostBlood
            | R::OpposingAllyBurned
            | R::OpposingVampireBurned
            | R::BeingDiablerized
            | R::ActorBurnedPreyVampire
            | R::ActorBurnedVampireByAction
            | R::BlockerVampireOfActingClan
            | R::ActorMayBlockActing
            | R::ActorCouldPlayBlockersReactions
            | R::OwnAshHas(..)
            | R::ContestsACard
            | R::ControlsPrinceOf(..)
            | R::NotInCombat
            | R::ActorInCombat
            | R::NotContinued
            | R::ActingReady
            | R::NotInDamageResolution
            | R::ActorNotBlocking
            | R::RecruitingTzimisceGhoul
            | R::NoBlockAttempt
            | R::OpponentLacksDiscipline(..)
            | R::OpponentVampireNotOlder
            | R::OpponentNotReady
            | R::OpponentPresent
            | R::CombatantFacesAggravatedStrike
            | R::ActingCombatantYourVampire
            | R::ActingByPredator
            | R::MoreThanTwoLeft
            | R::AttemptingSectIn(..)
            | R::AttemptingClan(..)
            | R::ActionUnsuccessful
            | R::NoWatchDamageThisAction
            | R::NoCombatQueued
            | R::AttemptingVampireWithout(..)
            | R::AttemptingVampire
            | R::AttemptingAlly
            | R::BledAtLeast(..)
            | R::IsRecruit
            | R::NotVampireWithInterceptAbove(..)
            | R::PlayedCardIsMinionCard
            | R::PlayedByPredatorOrPrey
            | R::PlayedByPredatorsVampire
            | R::PlayedByMonster
            | R::ActorBloodAtLeast(..)
            | R::ActorNotSterile
            | R::ActiveIsPrey
            | R::ActionNotFailed
            | R::PlayedNotOutOfTurn
            | R::BlockerNotReady
            | R::NoCombatEndsStrike
            | R::CombatFromBlock
            | R::NoSlaveTookCombat
            | R::ActorStayedReady
            | R::OthersHuntingGroundsAtLeast(..)
            | R::PreyUncontrolledHasBlood { .. }
            | R::PreyHasUncontrolled
            | R::BleedTargetAshAtLeast(..)
            | R::NoOlderReadyUntitled { .. }
            | R::IsEquipLabeledFromHand(..)
            | R::ControlsReadyBlackHand
            | R::ControlsReadySeraph
            | R::OpponentHoldsNoCard(..)
            | R::ActionBurnsBloodOrInflictsDamage => &[S::Play],
            R::OpponentVampire => &[
                S::Play,
                S::Printed,
                S::Engine(Site::VampireRider(Hook::CombatOpponentBurned)),
            ],
            R::OpponentCapacityAtMost(..)
            | R::OpponentSectIn(..)
            | R::OpponentClan(..)
            | R::ActionRequiresDiscipline(..) => &[S::Play, S::Printed],
            R::ActorBlackHand | R::ActorSlave | R::ActorNotSlave | R::ActorTitleNotIn(..) => {
                &[S::Play, S::MinionTarget]
            }
            R::HostControllerPoolAtLeast(..)
            | R::HostBloodAtLeast(..)
            | R::HostHoldsUnlocked(..)
            | R::HostBelowStartingLife
            | R::HostBloodAtMost(..)
            | R::HostInTorpor
            | R::HostDidNotHunt
            | R::HostAnnouncedNoAction
            | R::HostControllerActive
            | R::HostControllersPreyActive
            | R::HostControllerPutNoGehenna
            | R::HostControllerHasEdge
            | R::OwnCombatantOtherCopy
            | R::ActivePoxed
            | R::ActiveControlsReadyClan(_)
            | R::HostAlly
            | R::HostVampire => &[S::Host],
            R::HostCombatOpposingVampireNotReady
            | R::HostUsedDisciplines(..)
            | R::FewerCopiesUsedThisPhase(..)
            | R::CountersWithBleedGainAtLeast(..)
            | R::ControllerControlsHost
            | R::DirectedAtRemembered
            | R::StoreEmpty
            | R::StoreNotEmpty
            | R::HostOutOfPlay
            | R::LifeAtLeast(..)
            | R::ChosenInPlay
            | R::ChosenCardInPlay
            | R::DirectedAtChosenCardYouControl
            | R::HostInterceptWouldBeNeeded
            | R::ChosenCardBearerNotYours
            | R::BoonTargetActive
            | R::FewerCopiesThanReadyOfClan(..)
            | R::CardControllerActive => &[S::Card],
            R::TargetCapacityAtMost(..)
            | R::TargetCapacityBelowX
            | R::TargetCapacityAtMostTwiceHeld(..)
            | R::TargetCapacityAtMostActorTimes(..)
            | R::TargetEnteredSinceYourLastTurn
            | R::TargetNeverContested
            | R::TargetHoldsAtLeast(..)
            | R::TargetAllyCard(..)
            | R::TargetMithraic
            | R::TargetAnarch
            | R::TargetSectNot(..)
            | R::BloodAtLeast(..)
            | R::NotHuntingGroundFed
            | R::TargetFollowsPath(..)
            | R::TargetAllyOf(..)
            | R::TargetAllyNotOf(..)
            | R::TargetOtherCopyControlled
            | R::TargetInTorpor
            | R::TargetIncapacitated
            | R::TargetConvictionAtLeast(..)
            | R::TargetRedList
            | R::TargetNotBlackHand
            | R::TargetNotSeraph
            | R::TargetScarce
            | R::TargetUnmerged
            | R::TargetNotRedList
            | R::TargetNotBlocker
            | R::TargetIsBlocker
            | R::TargetNotActing
            | R::TargetCouldTakeAction
            | R::TargetNotAttempting
            | R::TargetHostage
            | R::ControlledByPrey
            | R::NotAbstaining
            | R::ControlledByDirectedSeat
            | R::TargetHoldsActionEquipment
            | R::DirectedSeatHuntedSinceYourLastTurn
            | R::HasCastVotes
            | R::TargetWithout(..)
            | R::TargetTitleContested
            | R::TargetClanNotIn(..)
            | R::TargetNotOfClan(..)
            | R::TargetTookBloodFromActor
            | R::TargetHasOathFromActor
            | R::TargetNotSuperior(..)
            | R::OtherThanActor
            | R::ControlledByPredatorOrPrey
            | R::TargetCorrupted
            | R::TargetLacksActorSuperior
            | R::NotGehennaImmune
            | R::TargetVampire
            | R::TargetHasNoCardInPlay
            | R::TargetMonster
            | R::TargetConvictionUnplayed
            | R::TargetEnteredSinceYourLastMinionPhase
            | R::TargetEnteredInYourLastInfluencePhase
            | R::TargetAllyOrCapacityAtMost(..)
            | R::TargetControllerPoolAtMost(..)
            | R::ControlledByPredator
            | R::ControlledByActive
            | R::TargetOtherCopy
            | R::TargetAlly
            | R::TargetAllyHurt
            | R::TargetTakesContracts
            | R::TargetHasYourCorruption
            | R::AllyOrYounger
            | R::TargetCombatant
            | R::TargetIsActionTargetNeedingIntercept
            | R::TargetControlAboutToChange
            | R::TargetHuntedToBurn
            | R::TargetAllyWouldBurn
            | R::TargetGoingToTorpor
            | R::TargetAboutToEnterCombat
            | R::TargetFacesAggravatedStrike
            | R::BloodAtMost(..)
            | R::TargetDiablerieSinceYourLastTurn
            | R::TargetDiablerizedActorClanSinceYourLastTurn
            | R::TargetBurnedYourVampireSinceYourLastTurn
            | R::TargetStolenByAction
            | R::TargetFollowsNoPath
            | R::TargetBledSinceYourLastTurn { .. }
            | R::TargetUntitled
            | R::TargetSubtypeNotIn(..)
            | R::TargetUniqueMinion
            | R::TargetNotOfPredator
            | R::TargetNotOfOpposingController
            | R::TargetNotOfActingController => &[S::MinionTarget],
            R::YoungerThanPlayer | R::SameSectAsPlayer | R::SameClanAsPlayer => {
                &[S::Engine(Site::PlayTarget)]
            }
            R::TargetCirclelessBloodBrother
            | R::TargetUnique
            | R::TargetWouldNotContest
            | R::TargetCopyControlledByOther => &[S::UncontrolledTarget],
            R::TargetImbued => &[S::MinionTarget, S::UncontrolledTarget],
            R::NotActingController
            | R::NotSelf
            | R::NotPrey
            | R::TargetSeatFailedBleedSinceYourLastTurn
            | R::TargetPoolMoreThanYours
            | R::TargetSeatOusting
            | R::TargetSeatLostTitled
            | R::CanSaveTarget
            | R::TargetPrey
            | R::TargetSeatContestsWithYou { .. }
            | R::TargetPredator
            | R::TargetPredatorOrPrey
            | R::TargetAshAtLeast(..)
            | R::TargetAshHasLibraryCard
            | R::TargetHasUncontrolled
            | R::TargetSeatHasEdgeAsDeclared
            | R::TargetSelf
            | R::TargetLibraryNotEmpty
            | R::TargetCryptNotEmpty
            | R::PredatorsPredator => &[S::SeatTarget],
            R::CardControlledByPrey
            | R::CardControllerMoreLocations
            | R::CardControlledByPredatorOrPrey
            | R::TargetOnPreyMinion
            | R::TargetOnActor
            | R::TargetCard(..)
            | R::TargetUsesCounters
            | R::TargetCounterRoom
            | R::TargetCardCountersAtLeast(..)
            | R::TargetOnReadyMinion
            | R::ActorMayHoldTarget
            | R::TargetWeapon
            | R::TargetOnVampire
            | R::TargetOnClan(..)
            | R::TargetOnAlly
            | R::TargetOnTorpidVampire
            | R::TargetOnLockedMinion
            | R::TargetOnAllyOrYounger
            | R::TargetOnMinionNotOfSect(..)
            | R::TargetOnPredatorOrPreyMinion
            | R::TargetCardNot(..)
            | R::TargetOnOwnMinion
            | R::TargetCardPlayedByOther
            | R::TargetCardWithout(..)
            | R::TargetDisciplineNotSuperiorOnActor
            | R::TargetOnSameCircle { .. }
            | R::TargetWeaponSeizable { .. } => &[S::CardTarget],
            R::ControlsReadyTitledOther(..) => &[S::Printed, S::Host],
            R::OtherReadyTitled(..)
            | R::ActorOfSourcesPreyOrPredator
            | R::OpponentTitleIn(..)
            | R::OpponentTitleNotIn(..)
            | R::SourceHoldsNone(..)
            | R::PredatorMoreReadyMinions
            | R::PreyPoolAtMost(..)
            | R::PreyControlsVampireNotOfSect(..)
            | R::TargetSeatControlsClan(..)
            | R::ThisVampireReady
            | R::ActorGraftedAlly
            | R::OpponentNotClan(..)
            | R::OpponentNamed(..)
            | R::ActorOfOtherMethuselah
            | R::DirectedAtYourClan(..)
            | R::DirectedAtYourOtherMinion
            | R::DirectedAtThisVampire
            | R::CallerTitleIn(..)
            | R::OpponentYounger
            | R::OpponentOlder
            | R::OpponentAllyOrYounger
            | R::OpponentTitled
            | R::ActorCorruptedBySource
            | R::ActorCorrupted
            | R::OpponentCorruptedBySource
            | R::OpponentSeduced
            | R::ControlsLocation
            | R::ControlsNoLocation
            | R::ControlsVampireNamed(..)
            | R::ControlsNoReadyOlderOfClan(..)
            | R::ControlsOfClan(..)
            | R::SourceActing
            | R::ActorClaimsTitleIn(..)
            | R::PlayedAsReaction
            | R::PlayedInStrikeMode
            | R::DiablerizedOlder
            | R::PlayedAsCombat
            | R::PlayedNotAsCombat
            | R::NoReadyNamed(..)
            | R::OpponentControllerHasGehenna
            | R::OtherNonHuntAction
            | R::TargetSeatControlsReadyClan { .. }
            | R::TargetSeatControlsYoungerReadyClan(..)
            | R::TargetSeatControlsReadySect { .. }
            | R::TargetSeatControlsReadyTitled(..)
            | R::TargetSeatControlsTitledOutside(..)
            | R::ControllersPreyHasMorePool
            | R::TargetIsSourceController
            | R::TargetSeatControlsReadyAlly
            | R::TargetSeatControlsReadyMinion
            | R::TargetSeatNoReadyCapacityAbove(..)
            | R::SourceInTorpor
            | R::ActorOfSourcesPredator
            | R::OpponentInfernal
            | R::OpponentRedList
            | R::TargetSeatControlsNoReadySect(..)
            | R::TargetSeatControlsLocation
            | R::BurnsLocationYouControl
            | R::PreyControlsReadyTitled(..)
            | R::SourceCalledReferendum
            | R::OtherCalledReferendum
            | R::ReferendumGrantsTitle(..)
            | R::OpponentMarkedForBlocks
            | R::ControlsNoReadyTitled(..)
            | R::SourceTitleIn(..)
            | R::SourceSectIn(..)
            | R::OpponentCapacityAtLeast(..)
            | R::ActionCardRequiresDiscipline(..)
            | R::PlayedPutsVampireInPlay
            | R::EntrantLabeled(..)
            | R::InOwnMasterPhase => &[S::Printed],
            R::PlayedRequiresNone(..) => &[S::Play, S::Printed],
            R::EquippedOffActionLabeled(_) => &[S::Host, S::MinionTarget],
            R::ActiveControlsNonSect(..)
            | R::ActiveIsAgainst
            | R::OwnCopiesOutnumberOwnBlackHand
            | R::NoMasterCardPlayed
            | R::CardUnlockedAtTurnStart => &[S::Rider],
            R::ActorReady | R::BleedTargetPoolAtMost(..) | R::BleedTargetControlsReadySect(..) => {
                &[S::Play, S::MinionTarget]
            }
            R::PoolAtMost(..) | R::FirstRound => &[S::Play, S::Printed],
            R::HandHas(..) => &[S::Play, S::Printed],
            R::DirectedAtYourMinion | R::DirectedAtYourCard(_) | R::DirectedAtCard(_) => {
                &[S::Play, S::Printed]
            }
            R::ActorDamagedThisRound
            | R::ActorSeduced
            | R::UsedWeaponThisRound
            | R::StrikingWithUnloadedGun
            | R::StrikingWeaponUsedBefore
            | R::StrikingWithGun
            | R::StrikingWithMeleeWeapon
            | R::ActorChosenForContractOnOpponent
            | R::OpponentInflictedThisRound { .. }
            | R::OpponentIsActing
            | R::ActorMoreBloodThanOpponent
            | R::StrikeInflictsAtLeast(..)
            | R::ActorActingInCombat
            | R::PreviousRoundLong
            | R::ActorUndamagedLastRound
            | R::EquipFromHand(..)
            | R::EdgeUncontrolled => &[S::Play],
            R::AnyOf(..) => &[
                S::Play,
                S::MinionTarget,
                S::CardTarget,
                S::UncontrolledTarget,
                S::Printed,
            ],
            R::ActorTitleIn(..) | R::ActorClan(..) => &[S::Play, S::MinionTarget, S::Printed],
            R::ActorSubtype(..) => &[S::Play, S::Printed],
            R::ActorSectIn(..) => &[S::Play, S::MinionTarget, S::UncontrolledTarget, S::Printed],
            R::NotBleed
            | R::ActorVampire
            | R::ActorHasSuperior
            | R::ActorImbued
            | R::ActorConvictionAtLeast(..)
            | R::RulebookHunt
            | R::IsDiablerie
            | R::IsRecruitOrEmploy
            | R::IsEmploy
            | R::IsEquipWeaponFromHand
            | R::ActionEntersCombat
            | R::ActionPutsVampireInPlay
            | R::OpponentAlly
            | R::OpponentNonMortalAlly
            | R::NoEdge
            | R::ActionUndirected
            | R::NotFirstRound
            | R::NotPolitical
            | R::ActionDirected
            | R::PlayedByOtherMinion
            | R::PlayedRequiresAnyDiscipline
            | R::PlayedRequiresAnyDisciplineOrVirtue
            | R::PlayedCard(..)
            | R::PlayedByMinionWithout(..)
            | R::ActorUntitled
            | R::ActorFollowsNoPath
            | R::ActorNotRedList
            | R::ActorFoughtItsContractsMinion
            | R::OpponentSubtype(..)
            | R::IsEquipAction
            | R::ActingGotEquipment
            | R::OwnReadyNamed(..) => &[S::Play, S::Printed],
            R::HostLocked | R::HostUnlocked => &[S::Host, S::Printed],
            R::ActingMonster | R::ActingImbued => &[S::Play],
            R::HostConvictionAtLeast(..)
            | R::HostIncapacitated
            | R::HostUnlockedAtTurnStart
            | R::HostControllerReadyImbuedAtLeast(..)
            | R::ImbuedRecoveryGranted => &[S::Host],
            R::OpponentMonster
            | R::CombatMonsterVsMortal
            | R::CombatBothMonsters
            | R::ActorMonster
            | R::ActorHolds(..)
            | R::ActionTargetsImbued
            | R::CombatFromSuccess
            | R::PlayedTargetsActor
            | R::PlayedTakesControlOfActor => &[S::Play],
            R::HostNameUnusedThisAction => &[S::Engine(Site::AbilityGate)],
            R::HostInCombat => &[S::Engine(Site::AbilityGate), S::Printed],
            R::ActionNotEnteringCombat => &[S::Printed],
            R::HostMayReactLocked => &[S::Engine(Site::AbilityGate)],
            R::HostMayReact => &[S::Engine(Site::AbilityGate)],
            R::HostClan(..) | R::HostSect(..) | R::HostDiscipline(..) | R::HostReady => {
                &[S::Card, S::Host]
            }
            R::ActorHasDiscipline(..) => &[S::Printed, S::Card, S::Play],
            R::CountersAtLeast(..) => &[S::Card, S::Rider, S::Engine(Site::AbilityGateCard)],
            R::CountersAtMost(..) => &[S::Card, S::Rider, S::Engine(Site::AbilityGateCard)],
            R::CountersAtLeastHostBlood
            | R::CopiesInPlayAtLeast(..)
            | R::BasicVersion
            | R::EnteredBeforeThisAction => &[S::Card, S::Rider],
            // Any user's ability of a card in play.
            R::CardMode(..) => &[S::Card, S::Rider, S::Engine(Site::AbilityGateCard)],
            R::TargetBelowCapacity => &[S::MinionTarget],
            R::TargetNotNamed(..)
            | R::Controlled
            | R::NotControlled
            | R::TargetUnlocked
            | R::TargetLocked => &[S::MinionTarget, S::CardTarget],
            R::ActorAndTargetSect(..)
            | R::SameSectAsActor
            | R::TargetBloodHuntable
            | R::TargetSlave
            | R::TargetNotInfernal
            | R::TargetSlaveOfActorClan => &[S::MinionTarget],
            R::TargetCapacityAtLeast(..)
            | R::SameClanAsActor
            | R::Younger
            | R::TargetAtActionsEnd
            | R::TargetCastVotes
            | R::TargetSect(_)
            | R::TargetOlder
            | R::TargetTitleIn(..)
            | R::TargetTitle(..)
            | R::TargetSameCircle { .. }
            | R::TargetInfernal
            | R::TargetClan(..)
            | R::TargetDiscipline(..) => &[S::MinionTarget, S::UncontrolledTarget],
            R::TargetTitleNotIn(..) | R::TargetIsActing => &[S::MinionTarget],
            R::TargetMarkedThisTurn => &[S::CardTarget],
            R::EnteredBeforeThisTurn => &[S::Card, S::Rider],
            R::PreyHasEdgeOrNoneHas
            | R::PlayedCardRedirectsBleed
            | R::ActionHuntSucceeded
            | R::ActingLacksSuperior(..)
            | R::ActingNotClan(..)
            | R::ActingNotAllyOf(..)
            | R::HuntWouldSucceed
            | R::ActorChosenForContractOnActing
            | R::ActorBloodAtMost(..)
            | R::AttemptingNotAllyOf(..)
            | R::DirectedAtActorOrItsCard
            | R::PlayedNotByActing
            | R::PlayedByLacksDiscipline(..)
            | R::MultiplierAllowedOnActing
            | R::IsWeaponEquip
            | R::ActionAllyCouldTake
            | R::NotActingMethuselah
            | R::DirectedAtActor
            | R::ActingNotOlder
            | R::BlockerNotOlder
            | R::ControlsNoReadyVampireNotOfSect(..)
            | R::PlayedRedirectsBleedToYou
            | R::PlayedByNotOfSect(..)
            | R::ActorInflictedInLastCombat
            | R::OpponentWithoutFlight
            | R::OwnCombatantClan(..)
            | R::OwnCombatantVampire
            | R::OwnCombatant
            | R::PreyMinionsWithout(..)
            | R::PreySlotAffordable
            | R::BlockerAllyOrYounger
            | R::ActorRedList
            | R::OwnResolvedModifierInAsh(..)
            | R::ActionCardInPlayRequiring(..) => &[S::Play],
            R::ActingCapacityBelowCounters => &[S::Rider],
            // Read on the action's or bleed's target seats.
            R::TargetSeatHasEdge => &[S::Play, S::Printed, S::SeatTarget],
            R::ActionWeaponEquippable | R::PoliticalCardToAsh => &[S::Engine(Site::PlayOptions)],
            R::TargetOnActing => &[S::Engine(Site::CardTargetQualifies)],
            R::CanAttemptBlockLocked => &[S::Engine(Site::PlayOptions)],
            R::HoldRecipient(..) => &[S::Engine(Site::PlayOptions)],
            // A card's host or a vampire's own.
            R::ActorOlderThanHost
            | R::ActorOlderThanHostControllersReadyClan(..)
            | R::ActorOlderThanChosen
            | R::StrikingWithItsGun
            | R::StrikingWithSource
            | R::HandHasStoredCopy
            | R::OwnActingAllyOrYounger
            | R::HostMayWake => &[S::Engine(Site::AbilityGate)],
            R::ActingOfHostsMasterClan => &[S::Engine(Site::AbilityGate)],
            R::ActorSlaveOfHostClan | R::InitialStrikeIsOrMayBeThis => {
                &[S::Engine(Site::AbilityGateCard)]
            }
            R::ActorNotBlackHand => &[S::Play, S::MinionTarget, S::UncontrolledTarget],
            R::TargetBlackHand => &[S::MinionTarget, S::UncontrolledTarget],
            R::ActorCapacityAtMost(..) => &[S::Printed, S::Play],
            R::TargetActedSuccessfully => &[S::MinionTarget],
            R::SlotWithout(..) => &[S::UncontrolledTarget],
            R::ActingIsHost | R::HostNotInvolved => &[
                S::Engine(Site::AbilityGateCard),
                S::Engine(Site::AbilityGate),
            ],
            R::ActionTargetsHost => &[S::Card, S::Engine(Site::AbilityGate)],
            R::DirectedAtCardItIsOn => &[S::Card],
            R::ActorIsChosen
            | R::ActingIsChosen
            | R::HostActing
            | R::ActorChosenForThisAction
            | R::ActorAmongChosen
            | R::ActorOfByCircle
            | R::ActorIsBysMaster
            | R::ActingIsBy
            | R::BleedAgainstHostController
            | R::ActorIsHost
            | R::CardControllersTurn
            | R::YouControlThisCard
            | R::ActorMayEquipStored(..)
            | R::OthersControlThisCard
            | R::UserIsAgainst
            | R::WeaponBurnedOpponent
            | R::NotPlacedThisRound
            | R::SourceHeldWhenBlocking => &[S::Engine(Site::AbilityGateCard)],
            R::TargetCapacityBelowCounters | R::TargetBloodAtMostCounters => {
                &[S::Engine(Site::ControllerTarget)]
            }
            R::TargetIsHost
            | R::TargetChosenByHostThisTurn
            | R::TargetMarkedByHost
            | R::TargetInCombatWithNormalDamage
            | R::TargetStrikeRequiresDiscipline(_) => &[S::Engine(Site::AbilityTargets)],
            R::OthersMinionPhase | R::InMasterPhase => &[S::Engine(Site::AbilityWindow)],
            R::PlayedLabeledByOpponent(_)
            | R::PlayedCombatByOpponent
            | R::HostBloodAtLeastPlayedCost
            | R::PlayedFrenzyOnYour(..)
            | R::PlayedFrenzyOnHost => &[S::Engine(Site::AsPlayed)],
            R::OncePerTurn => &[
                S::Engine(Site::CardRider(Hook::HostBlocks)),
                S::Engine(Site::CardRider(Hook::OwnBleedSuccessful)),
                S::Engine(Site::CardRider(Hook::CombatOpponentLeftReady)),
            ],
            R::OneCopyPerTurn => &[S::Engine(Site::CardRider(Hook::UnlockPhase))],
            R::PlayedRequiresDiscipline(..) => &[
                S::Play,
                S::Printed,
                S::Engine(Site::CardRider(Hook::HostPlaysCard)),
            ],
            R::TargetOnOpposingCombatant => &[S::Engine(Site::CardTargetQualifies)],
            R::NotPlayedThisGame
            | R::NotPlayedThisGameBySeat
            | R::NotPlayedByYouLastTurn
            | R::NotPlayedThisTurn
            | R::OnePerMethuselah
            | R::NoCopyInPlay
            | R::NoMoreOnceReferendumFails
            | R::PlayedFrenzyOnActor
            | R::PlayedFrenzy
            | R::PlayedActionTargetsActor
            | R::PlayedStrikeOrGrappleByOpponent
            | R::PlayedByOpposingMinion
            | R::PlayedRestrictsStrikesByOpponent
            | R::PlayedAimFrenzyGrappleByOpponent
            | R::CanAttemptBlockAnyone
            | R::MayBeLocked
            | R::ActionCardToAsh => &[S::Engine(Site::PlayOptions)],
            R::BlockedByOlder => &[S::Engine(Site::VampireRider(Hook::HostBlocked))],
            R::IsHunt => &[
                S::Play,
                S::Printed,
                S::Engine(Site::VampireRider(Hook::HostBlocked)),
            ],
            R::BlocksOlder => &[S::Engine(Site::VampireRider(Hook::HostEntersCombat))],
            // Read where the vampire enters play (`Engine::vampire_entered`).
            R::InOwnInfluencePhase => &[S::Engine(Site::VampireRider(Hook::EntersPlay))],
            R::ReferendumFailed => &[
                S::Play,
                S::Engine(Site::VampireRider(Hook::OwnReferendumFailed)),
            ],
            R::BlockerOlderNonAnarchCrypts => &[S::Play],
            R::BlockerTitleIn(..) => &[
                S::Play,
                S::Rider,
                S::Engine(Site::CardRider(Hook::HostBlocked)),
                S::Engine(Site::VampireRider(Hook::HostBlocked)),
            ],
            R::HasEdge => &[
                S::Play,
                S::Printed,
                S::Rider,
                S::Engine(Site::VampireRider(Hook::GehennaPlayed)),
            ],
            R::BledControlsReadyTitled => {
                &[S::Engine(Site::VampireRider(Hook::OwnBleedSuccessful))]
            }
            // Read on the bled seat (`Engine::own_bleed_riders`).
            R::BleedAgainstPrey => &[
                S::Play,
                S::Engine(Site::VampireRider(Hook::OwnBleedSuccessful)),
            ],
            // Read on printed riders via `holds_for_host`.
            R::ReadyNamed(..) => &[S::Play, S::Printed, S::Host],
            R::GehennaInPlay(..)
            | R::NoGehennaInPlay
            | R::NamedInPlay(..)
            | R::NoneNamedInPlay(..) => &[S::Play, S::Host, S::Printed],
            R::TargetSeatControlsNoReadyTitled(..)
            | R::SourceBloodOdd
            | R::ActorYoungerThanSource
            | R::PreyControlsNoReadySect(..) => &[S::Printed],
            R::HostHolds(..) => &[S::Host],
            R::IsBleed | R::IsPolitical => &[
                S::Play,
                S::Printed,
                S::Engine(Site::VampireRider(Hook::HostBlocked)),
            ],
            // Printed, on the maneuvering minion.
            R::OpponentNotInfernal | R::OpponentNotSubtype(..) => &[S::Play, S::Printed],
            R::GehennaOfOthersInPlay(..) => &[S::Play, S::Host],
            R::SourceFounderCountersAtLeast(..) => &[S::Printed],
            R::PlayedActionCardAtYour(..) => &[S::Play, S::Engine(Site::AsPlayed)],
            R::CardUnlocked | R::CardLocked => &[S::Card, S::Engine(Site::AbilityGateCard)],
            R::CardBecameRetainer => &[S::Card],
            R::ReferendumToBurnThisCard => &[S::Card],
            R::NotFirstChosen => &[S::MinionTarget],
            R::HostCombatOpponentNotReady => &[S::Card, S::Engine(Site::VampireAbility)],
            R::HostCombatOpponentTakeable => &[S::Engine(Site::VampireAbility)],
            R::SuperiorVersion => &[S::Card, S::Rider],
            R::NotHost => &[
                S::CardTarget,
                S::Engine(Site::AbilityTargets),
                S::Engine(Site::AbilityGateCard),
                S::Engine(Site::AbilityGate),
            ],
            R::OwnMinionPhase => &[S::Engine(Site::AbilityWindow), S::Engine(Site::PlayOptions)],
            R::OtherThanPlayer | R::TargetFoughtPlayer => &[S::Engine(Site::PlayTarget)],
            R::YoungerThanHost | R::NotOlderThanPlayer => &[S::Engine(Site::AbilityTargets)],
            R::PlayedStrikeByOpponent => &[S::Engine(Site::PlayOptions), S::Engine(Site::AsPlayed)],
            R::HostAttempting | R::AttemptingNotHost | R::HostOutOfCombat => {
                &[S::Engine(Site::AbilityGate)]
            }
            R::CanAttemptBlock => &[
                S::Engine(Site::PlayOptions),
                S::Engine(Site::PlayTarget),
                S::Engine(Site::AbilityGate),
            ],
            R::TargetOpposingSecond => &[S::Engine(Site::PlayTarget)],
            R::TargetInCombatWithDamage => &[
                S::Engine(Site::PlayTarget),
                S::Engine(Site::CardTargetQualifies),
                S::Engine(Site::AbilityTargets),
            ],
            R::TargetWeaponStrikeUsable | R::WeaponFreeThisRound => {
                &[S::Engine(Site::CardTargetQualifies)]
            }
            R::ControlsNoReadyClan(..) => &[S::Play],
            R::TargetInfluencedSinceYourLastTurn => &[S::MinionTarget],
        }
    }
}

/// The requirement an ability of `payer` paying `cost` carries, offered only
/// when payable (abilities only: a rider burns what there is).
pub fn implied_requirement(payer: Actor, cost: Effect) -> Option<Requirement> {
    match cost {
        Effect::LockSelf => Some(Requirement::CardUnlocked),
        Effect::LockHost => Some(Requirement::HostUnlocked),
        Effect::LockHostHeld(h, n) => Some(Requirement::HostHoldsUnlocked(h, n)),
        Effect::BurnConviction(n) => Some(Requirement::HostConvictionAtLeast(n)),
        Effect::BurnActorBlood(n) => Some(Requirement::ActorBloodAtLeast(n)),
        Effect::ActorBurnsBloodXPlus(n) => Some(Requirement::HostBloodAtLeast(n)),
        Effect::HostBurnBlood(n) | Effect::HostBurnLife(n) => Some(match payer {
            Actor::AnyReadyVampire | Actor::ActingMinion => Requirement::ActorBloodAtLeast(n),
            _ => Requirement::HostBloodAtLeast(n),
        }),
        _ => None,
    }
}

pub fn implied_requirements(ability: &ModeDef) -> impl Iterator<Item = Requirement> + '_ {
    ability
        .effects
        .iter()
        .filter_map(|&e| implied_requirement(ability.actor, e))
}

#[cfg(test)]
mod tests {
    use super::super::defs::DEFS;
    use super::super::vampires::VAMPIRES;
    use super::super::{TargetKind, Term, Window};
    use super::*;

    /// Requirements no evaluator reads where they sit, known: the card, the
    /// requirement, why. An entry nothing matches fails the test: drop it
    /// once its gap is closed.
    const KNOWN_GAPS: &[(&str, Requirement, &str)] = &[];

    /// The evaluators `Engine::ability_gate` runs on a card ability's
    /// requirements, by actor: the card's (an `ActingCandidate`'s for
    /// `CardUnlocked` only), the host's if any, the play's.
    fn card_ability_readers(ability: &ModeDef) -> Option<Vec<Slot>> {
        use Slot::*;
        let mut readers = match ability.actor {
            Actor::Controller
            | Actor::ControllersPrey
            | Actor::Methuselah
            | Actor::ChosenController => {
                vec![Card, Play]
            }
            Actor::AnyReadyVampire
            | Actor::Combatant
            | Actor::OpposingCombatant
            | Actor::ActingMinion
            | Actor::Host
            | Actor::HostOutOfCombat
            | Actor::HostAnyCombat
            | Actor::ForOwnCombatant
            | Actor::UnlockedOutOfCombat => vec![Card, Host, Play],
            Actor::ActingCandidate | Actor::AnyMethuselahsMinion => vec![Host, Play],
            _ => return None,
        };
        readers.extend(GATE);
        Some(as_played(ability, readers))
    }

    /// The engine sites reading every in-play card ability.
    const GATE: [Slot; 3] = [
        Slot::Engine(Site::AbilityWindow),
        Slot::Engine(Site::AbilityGate),
        Slot::Engine(Site::AbilityGateCard),
    ];

    /// The evaluators the engine runs on a vampire's printed ability.
    fn vampire_ability_readers(ability: &ModeDef) -> Vec<Slot> {
        use Slot::*;
        let readers = vec![
            Host,
            Play,
            Engine(Site::AbilityWindow),
            Engine(Site::AbilityGate),
            Engine(Site::VampireAbility),
        ];
        as_played(ability, readers)
    }

    /// An ability cancelling a card as it is played is filtered again by
    /// `Engine::as_played_request`.
    fn as_played(ability: &ModeDef, mut readers: Vec<Slot>) -> Vec<Slot> {
        if ability.windows.contains(&Window::CardAsPlayed) {
            readers.push(Slot::Engine(Site::AsPlayed));
        }
        readers
    }

    /// The evaluators the engine runs on a card rider's requirements at
    /// `hook`: `Engine::fired_riders`' (`None`: a hook read past it — a
    /// card's destination as it is burned, Saatet-ta).
    fn card_rider_readers(hook: Hook) -> Option<Vec<Slot>> {
        use Slot::*;
        if hook == Hook::SelfBurned {
            return None;
        }
        let mut readers = if hook.reads_action(false) {
            vec![Play, Rider]
        } else {
            vec![Rider, Host]
        };
        readers.push(Engine(Site::CardRider(hook)));
        Some(readers)
    }

    /// As `card_rider_readers`, for a vampire's printed riders:
    /// `Engine::printed_riders`' (an entry rider: read on the crypt card by
    /// `Engine::vampire_entered`, its gate only).
    fn vampire_rider_readers(hook: Hook) -> Option<Vec<Slot>> {
        use Slot::*;
        if hook == Hook::EntersPlay {
            return Some(vec![Engine(Site::VampireRider(hook))]);
        }
        let mut readers = if hook.reads_action(true) {
            vec![Play, Host]
        } else {
            vec![Host]
        };
        readers.push(Engine(Site::VampireRider(hook)));
        Some(readers)
    }

    #[derive(Default)]
    struct Walk {
        /// The card, the requirement not read (none: a position not
        /// classified), the message.
        failures: Vec<(&'static str, Option<Requirement>, String)>,
        checked: usize,
    }

    impl Walk {
        fn check(&mut self, name: &'static str, at: &str, reqs: &[Requirement], readers: &[Slot]) {
            for &r in reqs {
                self.checked += 1;
                if !r.slots().iter().any(|s| readers.contains(s)) {
                    let msg = format!(
                        "{name}: {r:?} at {at}, read by {:?}, where {readers:?} read",
                        r.slots()
                    );
                    self.failures.push((name, Some(r), msg));
                }
                // Card-target requirements on each card of the opposing
                // combatant.
                if let Requirement::OpponentHoldsNoCard(filter) = r {
                    self.check(name, at, filter, &[Slot::CardTarget]);
                }
                // The alternatives are read by the evaluators reading the
                // `AnyOf` itself.
                if let Requirement::AnyOf(alternatives) = r {
                    let live: Vec<Slot> = readers
                        .iter()
                        .copied()
                        .filter(|s| r.slots().contains(s))
                        .collect();
                    for alt in alternatives {
                        self.check(name, at, alt, &live);
                    }
                }
            }
        }

        fn unclassified(&mut self, name: &'static str, what: String) {
            self.failures
                .push((name, None, format!("{name}: {what} not classified")));
        }

        /// Conditional bonuses and referendum term choices nested in
        /// effects: read on a minion.
        fn effects(&mut self, name: &'static str, at: &str, effects: &[Effect]) {
            for e in effects {
                match *e {
                    Effect::If { requires, then, .. } => {
                        self.check(name, at, requires, &[Slot::MinionTarget]);
                        self.effects(name, at, std::slice::from_ref(then));
                    }
                    Effect::IfBleedSuccessful(es) => self.effects(name, at, es),
                    Effect::AttemptFailsIf(requires) => {
                        self.check(name, at, requires, &[Slot::Play])
                    }
                    Effect::BloodToOwnVampires { filter, .. } => {
                        self.check(name, at, filter, &[Slot::MinionTarget])
                    }
                    Effect::CallReferendum(d) => {
                        for t in d.terms {
                            if let Term::ChooseMinions { filter, .. }
                            | Term::ChooseMinionsX { filter }
                            | Term::DistributeBlood { filter, .. } = *t
                            {
                                self.check(name, at, filter, &[Slot::MinionTarget]);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        /// A mode's requirements read by `readers`, its target filter by
        /// the target kind's evaluator (and, for a minion, `minion`'s
        /// engine checks), its nested conditions.
        fn mode(
            &mut self,
            name: &'static str,
            at: &str,
            m: &ModeDef,
            readers: &[Slot],
            minion: &[Site],
        ) {
            self.check(name, at, m.requires, readers);
            if let Some(t) = m.target {
                let by: Vec<Slot> = match t.kind {
                    TargetKind::Minion => std::iter::once(Slot::MinionTarget)
                        .chain(minion.iter().map(|&s| Slot::Engine(s)))
                        .collect(),
                    TargetKind::Seat => vec![Slot::SeatTarget],
                    TargetKind::Uncontrolled => vec![Slot::UncontrolledTarget],
                    TargetKind::Card => {
                        vec![Slot::CardTarget, Slot::Engine(Site::CardTargetQualifies)]
                    }
                };
                self.check(name, &format!("{at}'s {:?} target", t.kind), t.filter, &by);
            }
            if let Some(crate::cards::Terms::OwnUncontrolled(f)) = m.terms {
                let at = format!("{at}'s uncontrolled pick");
                self.check(name, &at, f, &[Slot::UncontrolledTarget]);
            }
            self.effects(name, at, m.effects);
        }
    }

    // A requirement no evaluator reads where it sits passes as `true`: the
    // mask would be silently permissive.
    #[test]
    fn every_requirement_sits_where_it_is_read() {
        let mut w = Walk::default();
        for d in DEFS.iter() {
            for m in d.modes {
                let readers = [Slot::Play, Slot::Engine(Site::PlayOptions)];
                w.mode(d.name, "a mode", m, &readers, &[Site::PlayTarget]);
            }
            for (i, a) in d.abilities.iter().enumerate() {
                let at = format!("ability {i} ({:?})", a.actor);
                let Some(readers) = card_ability_readers(a) else {
                    w.unclassified(d.name, at);
                    continue;
                };
                let mut minion = vec![Site::AbilityTargets];
                if matches!(a.actor, Actor::Controller | Actor::ControllersPrey) {
                    minion.push(Site::ControllerTarget);
                }
                w.mode(d.name, &at, a, &readers, &minion);
            }
            for r in d.riders {
                let at = format!("its {:?} rider", r.hook);
                match card_rider_readers(r.hook) {
                    Some(readers) => w.check(d.name, &at, r.requires, &readers),
                    None if r.requires.is_empty() => {}
                    None => w.unclassified(d.name, at.clone()),
                }
                w.effects(d.name, &at, r.effects);
            }
        }
        for v in VAMPIRES.iter() {
            for (i, a) in v.abilities.iter().enumerate() {
                let at = format!("ability {i} ({:?})", a.actor);
                let readers = vampire_ability_readers(a);
                w.mode(v.name, &at, a, &readers, &[Site::AbilityTargets]);
            }
            for r in v.riders {
                let at = format!("its {:?} rider", r.hook);
                match vampire_rider_readers(r.hook) {
                    Some(readers) => w.check(v.name, &at, r.requires, &readers),
                    None if r.requires.is_empty() => {}
                    None => w.unclassified(v.name, at.clone()),
                }
                w.effects(v.name, &at, r.effects);
            }
            for p in v.printed {
                w.check(v.name, "a printed modifier", p.requires, &[Slot::Printed]);
            }
        }
        assert!(w.checked > 2500, "{} requirements walked", w.checked);
        let known = |name: &str, r: Option<Requirement>| {
            KNOWN_GAPS
                .iter()
                .any(|&(n, q, _)| n == name && Some(q) == r)
        };
        let unknown: Vec<&str> = w
            .failures
            .iter()
            .filter(|(n, r, _)| !known(n, *r))
            .map(|(_, _, msg)| msg.as_str())
            .collect();
        assert!(unknown.is_empty(), "{}", unknown.join("\n"));
        for &(name, r, why) in KNOWN_GAPS {
            assert!(
                w.failures
                    .iter()
                    .any(|(n, q, _)| *n == name && *q == Some(r)),
                "{name}'s {r:?} is read now ({why} closed?): drop it from KNOWN_GAPS"
            );
        }
    }

    /// Abilities whose blood burn is their effect, not a cost: a legal
    /// no-op at 0 blood (D14, RTR 20010711; rules-qa 17.4). An entry no ability
    /// matches fails.
    const BURN_IS_THE_EFFECT: &[&str] = &["Raphael Catarari"];

    // An ability paying a cost carries the requirement the cost implies, or
    // it is offered unpayable.
    #[test]
    fn every_ability_cost_carries_its_requirement() {
        use Requirement as R;
        let mut failures = Vec::new();
        let mut exempted = Vec::new();
        let mut checked = 0;
        let abilities = DEFS
            .iter()
            .flat_map(|d| d.abilities.iter().map(move |a| (d.name, a)))
            .chain(
                VAMPIRES
                    .iter()
                    .flat_map(|v| v.abilities.iter().map(move |a| (v.name, a))),
            );
        for (name, a) in abilities {
            for want in implied_requirements(a) {
                checked += 1;
                // Requiring more blood than the cost does too.
                let met = a.requires.iter().any(|&r| match (want, r) {
                    (R::HostBloodAtLeast(n), R::HostBloodAtLeast(m))
                    | (R::ActorBloodAtLeast(n), R::ActorBloodAtLeast(m)) => m >= n,
                    _ => r == want,
                });
                if met {
                    continue;
                }
                if BURN_IS_THE_EFFECT.contains(&name) {
                    exempted.push(name);
                } else {
                    failures.push(format!("{name}: {:?} without {want:?}", a.effects));
                }
            }
        }
        assert!(checked > 100, "{checked} costs walked");
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        for name in BURN_IS_THE_EFFECT {
            assert!(
                exempted.contains(name),
                "{name}: stale in BURN_IS_THE_EFFECT"
            );
        }
    }

    /// "Only when needed" is for additions: a mode or ability requiring a
    /// need for a reduction of stealth or intercept adds some as well
    /// (Obedient Flesh), else it wrongly waits (LSJ 20020612; rules-qa 3.2).
    #[test]
    fn no_reduction_waits_for_a_need() {
        let reduces = |e: &Effect| {
            matches!(
                e,
                Effect::ReduceStealth(_)
                    | Effect::ReduceStealthToZero
                    | Effect::ActionStealthMinus(_)
            ) || matches!(
                e,
                Effect::AttemptingIntercept(n)
                    | Effect::AttemptingVampireIntercept(n)
                    | Effect::YoungerIntercept(n)
                    | Effect::PointsInterceptThisAction(n)
                    if *n < 0
            )
        };
        let adds = |e: &Effect| {
            matches!(e, Effect::AddStealth(_) | Effect::AddIntercept(_))
                || matches!(
                    e,
                    Effect::AttemptingIntercept(n) | Effect::AttemptingVampireIntercept(n)
                        if *n > 0
                )
        };
        let modes = DEFS
            .iter()
            .flat_map(|d| d.modes.iter().chain(d.abilities).map(move |m| (d.name, m)))
            .chain(
                VAMPIRES
                    .iter()
                    .flat_map(|v| v.abilities.iter().map(move |m| (v.name, m))),
            );
        let mut checked = 0;
        for (name, m) in modes {
            if !m.effects.iter().any(reduces) {
                continue;
            }
            checked += 1;
            let needs = m
                .requires
                .iter()
                .any(|r| matches!(r, Requirement::StealthNeeded | Requirement::InterceptNeeded));
            assert!(
                !needs || m.effects.iter().any(adds),
                "{name}: {:?}",
                m.effects
            );
        }
        assert!(checked >= 15, "{checked} reductions walked");
    }

    /// Every non-declaration stealth or intercept addition waits for its need,
    /// even when paired with another effect (TOM 19951109; advanced rules
    /// §1.6.5, §3.2.1); printed "even if … not yet needed" exemptions only.
    #[test]
    fn every_addition_waits_for_a_need() {
        // (name, is_ability, mode_or_ability_index)
        const STEALTH_NEED_WAIVED: &[(&str, bool, usize)] = &[
            ("Creepshow Casino", true, 0),
            ("Form of the Cobra", false, 1),
            ("Gualtiero Ghiberti", true, 0),
            ("Memory Rift", false, 1),
            ("Memory Rift", false, 3),
            ("Memory Rift", false, 5),
            ("Memory Rift", false, 6),
            ("Paths in Two Worlds", false, 0),
            ("Paths in Two Worlds", false, 1),
            ("Predator's Transformation", false, 1),
            ("Shell Game", false, 0),
            ("Shell Game", false, 1),
            ("Stealth Ritus", false, 0),
        ];
        const INTERCEPT_NEED_WAIVED: &[(&str, bool, usize)] = &[
            ("Guardian Vigil", false, 0),
            ("Guardian Vigil", false, 3),
            ("Guardian Vigil", false, 4),
            ("Guardian Vigil", false, 6),
            ("Open Dossier", false, 0),
            ("Organized Resistance", false, 1),
            ("Read the Winds", false, 1),
            ("Second Tradition: Domain", false, 1),
            ("Strix", false, 0),
            ("Under Siege", true, 0),
        ];
        fn adds_stealth(e: &Effect) -> bool {
            match e {
                Effect::AddStealth(_)
                | Effect::StealthPerPick
                | Effect::NamedPaysForStealth(_)
                | Effect::StealthIfTargetBurnsBlood { .. }
                | Effect::ActingBurnsXForStealthThisTurn => true,
                Effect::If { then, .. } => adds_stealth(then),
                _ => false,
            }
        }
        fn adds_intercept(e: &Effect) -> bool {
            match e {
                Effect::AddIntercept(_)
                | Effect::AddInterceptX
                | Effect::AttemptingInterceptX
                | Effect::CircleIntercept { .. } => true,
                Effect::AttemptingIntercept(n)
                | Effect::AttemptingVampireIntercept(n)
                | Effect::TargetInterceptThisAction(n)
                | Effect::SectInterceptThisAction(_, n)
                | Effect::PointsInterceptThisAction(n)
                | Effect::YoungerIntercept(n)
                    if *n > 0 =>
                {
                    true
                }
                Effect::TargetAttemptsBlock(n) if *n > 0 => true,
                Effect::If { then, .. } => adds_intercept(then),
                _ => false,
            }
        }
        let is_declaration = |w: &Window| {
            matches!(
                w,
                Window::ActionDeclare
                    | Window::ActionDeclareEquip
                    | Window::ActionDeclareRecruit
                    | Window::ActionDeclareEmploy
                    | Window::ActionDeclarePolitical
            )
        };
        let has_intercept_need = |m: &ModeDef| {
            m.requires.iter().any(|r| {
                matches!(
                    r,
                    Requirement::InterceptNeeded
                        | Requirement::AnyAttemptNeedsIntercept
                        | Requirement::YourAttemptNeedsIntercept
                        | Requirement::OthersAttemptNeedsIntercept
                        | Requirement::HostInterceptWouldBeNeeded
                )
            }) || m.target.is_some_and(|t| {
                t.filter
                    .iter()
                    .any(|r| matches!(r, Requirement::TargetIsActionTargetNeedingIntercept))
            })
        };
        let modes = DEFS
            .iter()
            .flat_map(|d| {
                d.modes
                    .iter()
                    .enumerate()
                    .map(move |(i, m)| (d.name, false, i, m))
                    .chain(
                        d.abilities
                            .iter()
                            .enumerate()
                            .map(move |(i, m)| (d.name, true, i, m)),
                    )
            })
            .chain(VAMPIRES.iter().flat_map(|v| {
                v.abilities
                    .iter()
                    .enumerate()
                    .map(move |(i, m)| (v.name, true, i, m))
            }));
        let mut checked = 0;
        let mut s_waived_seen = std::collections::HashSet::new();
        let mut i_waived_seen = std::collections::HashSet::new();
        let mut failures = Vec::new();
        for (name, is_ability, idx, m) in modes {
            if !m.windows.is_empty() && m.windows.iter().all(is_declaration) {
                continue;
            }
            let key = (name, is_ability, idx);
            if m.effects.iter().any(adds_stealth) {
                checked += 1;
                let gated = m.requires.contains(&Requirement::StealthNeeded) && !m.waives_needed;
                if !gated {
                    if STEALTH_NEED_WAIVED.contains(&key) {
                        s_waived_seen.insert(key);
                    } else {
                        failures.push(format!(
                            "{name} ({}[{idx}]): stealth addition without StealthNeeded",
                            if is_ability { "ability" } else { "mode" }
                        ));
                    }
                }
            }
            if m.effects.iter().any(adds_intercept) {
                checked += 1;
                let gated = has_intercept_need(m) && !m.waives_needed;
                if !gated {
                    if INTERCEPT_NEED_WAIVED.contains(&key) {
                        i_waived_seen.insert(key);
                    } else {
                        failures.push(format!(
                            "{name} ({}[{idx}]): intercept addition without intercept-needed requirement",
                            if is_ability { "ability" } else { "mode" }
                        ));
                    }
                }
            }
        }
        assert!(checked >= 100, "{checked} additions walked");
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        for key in STEALTH_NEED_WAIVED {
            assert!(
                s_waived_seen.contains(key),
                "{key:?}: stale in STEALTH_NEED_WAIVED"
            );
        }
        for key in INTERCEPT_NEED_WAIVED {
            assert!(
                i_waived_seen.contains(key),
                "{key:?}: stale in INTERCEPT_NEED_WAIVED"
            );
        }
    }

    /// A card put on the opposing minion needs it there: no target once it
    /// burned (RTR 20030519).
    #[test]
    fn every_card_put_on_the_opponent_needs_it_present() {
        let mut checked = 0;
        for d in DEFS.iter() {
            for m in d
                .modes
                .iter()
                .filter(|m| m.effects.contains(&Effect::PutOnOpponent))
            {
                checked += 1;
                assert!(
                    m.requires.contains(&Requirement::OpponentPresent),
                    "{}: {:?} without OpponentPresent",
                    d.name,
                    m.effects
                );
            }
        }
        assert!(checked >= 3, "{checked} modes walked");
    }

    /// A card or ability whose search names a crypt or library is not offered
    /// with that zone empty (advanced rules §1.6.5; LSJ 20011022; LSJ
    /// 20080526). Great Symposium distributes its blood all the same (LSJ
    /// 20100306); the Mithraeum's requirement finds Mithras there. A draw from
    /// the crypt's top is no search (Clotho's Gift [obf], from an empty crypt
    /// too: LSJ 20060620).
    #[test]
    fn every_search_needs_its_zone_not_empty() {
        let library = |e: &Effect| {
            matches!(
                e,
                Effect::SearchLibraryToHand { .. }
                    | Effect::SearchDisciplineMaster {
                        library_only: true,
                        ..
                    }
                    | Effect::SearchLibraryToHandOrHavenOnActor(..)
                    | Effect::SearchLibraryToResearch(..)
                    | Effect::SearchLibraryToTop(..)
                    | Effect::SearchRecruit
            )
        };
        let crypt = |e: &Effect| {
            matches!(
                e,
                Effect::CryptClanToUncontrolled { .. } | Effect::CryptNamedToUncontrolled(..)
            )
        };
        let modes = DEFS
            .iter()
            .flat_map(|d| d.modes.iter().chain(d.abilities).map(move |m| (d.name, m)))
            .chain(
                VAMPIRES
                    .iter()
                    .flat_map(|v| v.abilities.iter().map(move |m| (v.name, m))),
            );
        let mut checked = 0;
        for (name, m) in modes {
            if m.effects.iter().any(library) {
                checked += 1;
                assert!(
                    m.requires.contains(&Requirement::LibraryAtLeast(1)),
                    "{name}: a library search without LibraryAtLeast(1)"
                );
            }
            if m.effects.iter().any(crypt)
                && !["Great Symposium", "Mithraeum, London, The"].contains(&name)
            {
                checked += 1;
                assert!(
                    m.requires.contains(&Requirement::CryptNotEmpty),
                    "{name}: a crypt search without CryptNotEmpty"
                );
            }
        }
        assert!(checked >= 15, "{checked} searches walked");
    }

    /// A look at a library's top is not offered with that library empty
    /// (spec §1.6.5: a card naming an object there is none of; D14).
    /// Tapestry of Blood's look is one effect of an action, not the whole.
    #[test]
    fn every_library_look_needs_a_card_there() {
        use super::super::LibraryOf;
        let needs = |e: &Effect| match e {
            Effect::LookAtLibraryTop {
                of: LibraryOf::Own, ..
            }
            | Effect::LookAtLibraryTopPerGehenna => Some(Requirement::LibraryAtLeast(1)),
            Effect::LookAtLibraryTop { of, .. } => Some(Requirement::LookedLibraryNotEmpty(*of)),
            Effect::LookAtBledLibraryTop(_) => Some(Requirement::BledLibraryNotEmpty),
            _ => None,
        };
        let modes = DEFS
            .iter()
            .flat_map(|d| d.modes.iter().chain(d.abilities).map(move |m| (d.name, m)))
            .chain(
                VAMPIRES
                    .iter()
                    .flat_map(|v| v.abilities.iter().map(move |m| (v.name, m))),
            );
        let mut checked = 0;
        for (name, m) in modes {
            for r in m.effects.iter().filter_map(needs) {
                checked += 1;
                assert!(m.requires.contains(&r), "{name}: a look without {r:?}");
            }
        }
        assert!(checked >= 9, "{checked} looks walked");
    }
}
