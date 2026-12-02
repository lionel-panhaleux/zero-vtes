//! Where each effect is interpreted: an exhaustive classification of
//! `Effect` (a new variant does not compile until classified), the
//! interpreters dispatching on it, checked over every definition by the
//! tests below.

use super::Effect;

/// The interpreter resolving an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// A card played resolving (its action successful, entering play):
    /// `Engine::apply_card_effect`'s own.
    Play,
    /// Resolved the same from a play and from an in-play ability:
    /// `Engine::apply_shared_effect`.
    Shared,
    /// An in-play ability used, its costs included:
    /// `Engine::resolve_ability`'s own.
    Ability,
    /// The action underway: `Engine::apply_action_effect`.
    Action,
    /// The combat underway: `Engine::apply_combat_effect`.
    Combat,
    /// The referendum underway: `Engine::apply_vote_effect`.
    Vote,
    /// Resolved by the action's success (`Engine::succeed`): an action
    /// card's, a granted action's, a successful bleed's.
    Success,
    /// Resolved as an ally or a retainer enters play
    /// (`Engine::apply_entry_effects`).
    Entry,
    /// Resolved by the loop firing its hook only (a rider's).
    Rider,
    /// Read by name where the card or the ability is offered, declared or
    /// played, or by the event it waits for: the interpreters pass it.
    Marker,
}

/// The minion an unlocking effect reaches (`Effect::unlocks`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlocks {
    /// The minion using it (a printed one's own, a card's player).
    Actor,
    /// Its target minion.
    Target,
    /// The minion its card is on, or the ally its card is.
    Host,
    /// The acting minion.
    Acting,
    /// The blocking minion.
    Blocker,
    /// The minions its terms chose.
    Picks,
    /// The actor and the minions its terms chose (Blessing of the Name).
    ActorAndPicks,
}

/// How a granted action's success resolves an effect of its ability
/// (`Effect::granted`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Granted {
    /// Read as the action is declared or paid: passed as it resolves.
    Passed,
    /// The resolver's own arm (`succeed`'s `ActionKind::Ability`).
    Own,
    /// `Engine::apply_card_effect`'s arm, as a card played resolves it.
    Play,
    /// `Engine::apply_shared_effect`.
    Shared,
}

impl Effect {
    /// Does this effect act on the play's target minion (its effects a
    /// minion immune to the card escapes: Resilient Mind)?
    pub fn acts_on_target(self) -> bool {
        matches!(
            self,
            Effect::PutOnTarget
                | Effect::StealReplacedByBurnNow(_)
                | Effect::LockTarget
                | Effect::UnlockTarget
                | Effect::TargetToTorpor
                | Effect::TargetBurnsBlood(_)
                | Effect::DamageTarget(_)
                | Effect::UnpreventableDamageTarget(_)
                | Effect::DerangeTarget
                | Effect::TargetClanAndSect { .. }
                | Effect::StealTargetVampire
                | Effect::StealTargetAlly
                | Effect::StealBloodFromTarget(_)
                | Effect::StealBloodUpTo(_)
                | Effect::TakeControlOfTargetUntilUnlock
                | Effect::TakeControlOfTargetUntilMinionPhaseEnd
                | Effect::TakeControlOfTargetUntilEndOfTurn
                | Effect::TakeControlOfTargetUntilNextTurn
                | Effect::BloodToTarget(_)
                | Effect::BloodToTargetFull
                | Effect::BloodToTargetToStart(_)
                | Effect::ActorBloodToTargetX
                | Effect::EnterCombatWithTarget
                | Effect::BurnTargetMinion
                | Effect::TargetBurnsBloodUpTo(_)
                | Effect::TargetLeavesTorpor
                | Effect::CorruptTargetMayStealAtCapacity
                | Effect::StolenToReadyForBlood(_)
                | Effect::TargetCannotBlock
                | Effect::TakeControlOfTargetUntilNextActionEnd { .. }
                | Effect::UnlockTargetAtDiscard
                | Effect::ChooseTarget
        )
    }

    /// The interpreter resolving this effect.
    pub fn family(self) -> Family {
        self.class().0
    }

    /// Does this effect prevent damage? The one prevention class: read it,
    /// never list preventions by hand.
    pub fn prevents(self) -> bool {
        self.class().1
    }

    /// The minion this effect unlocks, wakes or lets block as if unlocked,
    /// if any (Burden the Mind's toll, `Engine::unlock_toll`): the one
    /// class, read it.
    pub fn unlocks(self) -> Option<Unlocks> {
        self.class().2
    }

    /// Does this effect take control of its target minion? The one list
    /// (React with Conviction's `PlayedTakesControlOfActor`; the target
    /// masks of `GameState::controls_vampire_copy`): a new control-taking
    /// effect joins it.
    pub fn takes_control(self) -> bool {
        matches!(
            self,
            Effect::StealTargetAlly
                | Effect::StealTargetVampire
                | Effect::TakeControlOfTargetUntilUnlock
                | Effect::TakeControlOfTargetUntilMinionPhaseEnd
                | Effect::TakeControlOfTargetUntilEndOfTurn
                | Effect::TakeControlOfTargetUntilNextTurn
                | Effect::UnlockAndControlTargetUntilEndOfTurn
                | Effect::TakeControlOfTargetUntilNextActionEnd { .. }
        )
    }

    /// Does this effect move its target card in play to its chooser's
    /// control by choice? A unique copy its chooser already controls is no
    /// target (rulebook "Contested Cards": never by choice; advanced rules
    /// §1.13.1).
    pub fn takes_card(self) -> bool {
        matches!(
            self,
            Effect::StealTargetCard
                | Effect::TargetCardToActor
                | Effect::StealLocation
                | Effect::Strike(crate::cards::StrikeKind::StealEquipment)
        )
    }

    /// How a granted action (`ActionKind::Ability`) resolves this effect of
    /// its ability as it succeeds (`Engine::succeed` dispatches on it):
    /// `None`, it cannot sit there.
    pub fn granted(self) -> Option<Granted> {
        use Effect as E;
        Some(match self {
            E::DeclareAction(_)
            | E::AddStealth(_)
            | E::StealthIfOwnTarget(_)
            | E::BurnSourceOnDeclare
            | E::MandatoryAction
            | E::PayBlood(_)
            | E::PayBloodPerCounter
            | E::PayLife(_)
            | E::PayPool(_)
            | E::PayConviction
            | E::SameActionAs(_)
            | E::LockSelf
            | E::TargetCannotBlock
            | E::HuntAction
            | E::InResultingCombat(_)
            | E::DirectedAtSourceController
            | E::BurnEdgeIfBlocked
            | E::BurnSourceIfBlocked
            | E::CancelCombatIfBlocked
            | E::If {
                then: &E::AddStealth(_),
                ..
            } => Granted::Passed,
            E::AddCounter(_)
            | E::GreatBeastAtEleven
            | E::RemoveAllSourceCounters
            | E::CountersToPool
            | E::SearchToHand { .. }
            | E::ExchangeHandForAsh(_)
            | E::AllyFromAshLocked(_)
            | E::EmployFromOwnAsh(_)
            | E::AshVampireToUncontrolled
            | E::RaiseAshMinionRepresented(_)
            | E::EnterCombatWithTarget
            | E::StealTargetCard
            | E::TargetCardToChosen(..)
            | E::TargetYieldsTitle
            | E::MoveSourceToTarget
            | E::MoveSourceToActor
            | E::GainLiaison
            | E::AddHostBlood(_)
            | E::AshCardToHandNamed
            | E::AshCardOfToHand(_)
            | E::AshCardToHandOnSuccess(_)
            | E::RemoveUncontrolledForBlood(_)
            | E::DrawThenDiscardDown(_)
            | E::PreyAshPairHunt(_)
            | E::DrawUpToThenDiscardDown(_)
            | E::RemoveActorToBurnTarget
            | E::PaidConvictionToTarget
            | E::ActingGainsConviction
            | E::ReorderTop { .. }
            | E::HeldVampireBecomesGargoyle
            | E::FledglingFromNamedMaster
            | E::SearchDisciplineMasterOntoActor(_)
            | E::SearchArchetypeOntoActor
            | E::SearchEquipForTarget
            | E::SearchEquip(_)
            | E::SearchEquipFree(_)
            | E::BurnCorruptionFromTarget
            | E::GraftOnTarget
            | E::ActorCounter(..)
            | E::TargetCounter(..)
            | E::NamedAshCardsToLibraryShuffled(..)
            | E::ActorBecomesNamedClan
            | E::BurnActorSeduction
            | E::StealTargetRetainerLife
            | E::ExchangeRandomHandForNamedAsh
            | E::StealTargetTitle
            | E::StealBloodFromTarget(_)
            | E::StealBloodUpTo(_)
            | E::CorruptTargetMayStealAtCapacity
            | E::TakeControlOfTargetUntilNextTurn
            | E::PreySlotToOwnSlot
            | E::ActorBloodToSourceCardUpTo { .. }
            | E::ActorBloodToSourceCard(_)
            | E::CountersXToActorBlood
            | E::AshRetainerOntoTarget(_)
            | E::BurnNamedSlotForItsBlood
            | E::StealFromTargetSeatSlot(_)
            | E::BurnFromTargetSeatSlot(_)
            | E::LookAtTargetLibraryTopBurnOne(_)
            | E::CryptNamedToUncontrolled(_)
            | E::TargetSeatTakesSourceAlly
            | E::UnlockAndControlTargetUntilEndOfTurn
            | E::DamageSeatSectVampires { .. }
            | E::TargetGetsTitle(_)
            | E::ActorFreedFromSlavery
            | E::HostBloodToUncontrolledTarget(_)
            | E::PeekHand
            | E::LinkCounterToTargetSeat
            | E::RemoveHostFromGame
            | E::GainNamedDiscipline
            | E::TargetBurnsBloodUpTo(_)
            | E::GainEdge
            | E::LockTargetCard
            | E::SearchPutInPlayPaid(_)
            | E::MoveTargetCounterToChosen(..)
            | E::BurnSource => Granted::Own,
            E::StealTargetAlly
            | E::StealPoolFromTarget(_)
            | E::DiscardFromTargetHand
            | E::StealLocation
            | E::TargetCardToOwnersLibraryForCost
            | E::CryptClanToUncontrolled { .. }
            | E::BloodToUncontrolledTarget(_)
            | E::BloodToOwnVampires { .. }
            | E::LockTargetsSkipUnlock
            | E::AshVampireToReady => Granted::Play,
            e if e.family() == Family::Shared => Granted::Shared,
            _ => return None,
        })
    }

    /// The family, whether it prevents and what it unlocks, classified
    /// together so a new effect is classified where it is routed.
    fn class(self) -> (Family, bool, Option<Unlocks>) {
        use Effect as E;
        match self {
            E::ChooseSecondOfClan(..)
            | E::ChooseOwnOfClan(..)
            | E::ChooseTermsMinion
            | E::ChooseTarget
            | E::ChooseCardCircle
            | E::ChooseActor
            | E::RevealCryptTop { .. }
            | E::EachCryptTopPick(..)
            | E::BecomesAlly(..)
            | E::AshurTablets
            | E::GiveBoonPool
            | E::BoonAuction
            | E::RotschreckEndsCombat
            | E::FrenzyRound
            | E::BecomesVampire { .. }
            | E::PutOnTarget
            | E::ConvictionOnTarget
            | E::TargetSeatTakesCard
            | E::ActingSeatTakesCard
            | E::AshPickSeatTakesCard
            | E::UncontrolledSourceBloodToTarget(..)
            | E::UncontrolledSourceBloodToPool(..)
            | E::ShuffleAshIntoLibraryUpTo(..)
            | E::UncontrolledTargetToReadyIfFull
            | E::TakeControlOfTargetCard
            | E::TakeControlOfAllRequiring(..)
            | E::DualFormCopy
            | E::DescendActor
            | E::DerangeTarget
            | E::PutInPlay
            | E::RemoveActorFromGame
            | E::TorporInsteadOfBurning
            | E::CancelDiablerie { .. }
            | E::GainHalfBurnedPreyVampireCapacity
            | E::ReadyOfTargetClanBurnBlood(..)
            | E::TargetSeatBurnsEdge
            | E::TargetSeatDiscardsAtRandomBurnsTop { .. }
            | E::AshPickToReady { .. }
            | E::AshEquipmentMovedToActor
            | E::RememberTargetCard
            | E::BurnedCardHostLosesBloodOrLife(..)
            | E::BurnDiablerist
            | E::RememberBurnedController
            | E::EnterWithCounters(..)
            | E::EnterWithCountersPerX { .. }
            | E::EnterWithCountersPerMethuselah
            | E::BloodMovesFromTarget
            | E::EntersLocked
            | E::StoreFromOwnHand
            | E::RearrangeEquipment
            | E::LockTargetsSkipUnlock
            | E::ChooseUncontrolledTarget
            | E::GiveHold { .. }
            | E::PutOnTargetCardStoring(..)
            | E::StoreFromHandX(..)
            | E::MoveBloodTargetToPoolX
            | E::Layer(..)
            | E::StealTargetAlly
            | E::TrainInUncontrolled { .. }
            | E::PoolToVampires
            | E::BurnChosenInPlay
            | E::CountersFromTargetCapacity
            | E::RetainerToStartingLife
            | E::DiscardFromAllHands
            | E::EachOtherDiscardsAtRandom(..)
            | E::EachOtherLocksYoungerVampire
            | E::StealFromTorpid { .. }
            | E::PutOnActorNowStacking
            | E::LastingOnActor
            | E::PutOnOpponent
            | E::BurnLibraryTop(..)
            | E::PutOnActorNow
            | E::OpposingBloodOntoCard { .. }
            | E::AshRetainersOnActor { .. }
            | E::TrapPresses
            | E::BeastPresses { .. }
            | E::EatAshAllyToTarget(..)
            | E::StealLocation
            | E::StolenToReadyForBlood(..)
            | E::EatAshAlly { .. }
            | E::BloodToTargetFull
            | E::MoveBloodXToUncontrolledTarget
            | E::HoldTargetVampire
            | E::RememberTargetSeatsVotes
            | E::RememberTargetSeat
            | E::TargetClanOverride(..)
            | E::HoldNamedAshVampire
            | E::AuctionAmongOthers
            | E::ContestTargetCard
            | E::NamedHandCardsToCreatedVampires { .. }
            | E::EntryRemoveClanVampireOrBurn { .. }
            | E::EnterWithCountersPerOwn { .. }
            | E::EnterWithCountersPerOwnAnarch
            | E::CryptClanToUncontrolled { .. }
            | E::BankBloodAmongUncontrolled { .. }
            | E::RemoveBleedTargetAshCards(..)
            | E::SearchLibraryToHandOrHavenOnActor(..)
            | E::SudarioRefraction
            | E::OwnReadyVampiresBloodToPool
            | E::GainPerUnlockedCircleMember
            | E::BloodToUncontrolledCircle
            | E::PetraResonance
            | E::TakeBleedForTarget
            | E::CryptTopToUncontrolled
            | E::BurnRangedWeaponsOnTarget { .. }
            | E::FourthCycle(..)
            | E::BurnAllBoons
            | E::AutoPassFirstSabbatReferendum
            | E::BloodToEachUncontrolledOfSect(..)
            | E::StealTargetCard
            | E::TargetCardToChosen(..)
            | E::MoveTargetCounterToChosen(..)
            | E::FuryEnters
            | E::CountersFromActorCapacity { .. }
            | E::GreatBeastAtEleven
            | E::KaymakliNightmares
            | E::ActingBloodToNewUpTo(..)
            | E::RedeemAshVampire
            | E::AshVampireToReady
            | E::DiablerieUndone
            | E::BloodToPickedUncontrolled(..)
            | E::PickedUncontrolledToReady
            | E::SearchLibraryToResearch(..)
            | E::BurnOthersLabeledOnTarget(..)
            | E::LaibonOrCryptDraw(..)
            | E::DiseaseTarget
            | E::StealBloodFromTarget(..)
            | E::NextReferendumPasses
            | E::MergeWithBase
            | E::LockTargetMergeFromCrypt
            | E::DiscardFromTargetHand
            | E::StealPoolFromTarget(..)
            | E::TargetControllerBurnsPool(..)
            | E::ActingControllerBurnsPool(..)
            | E::ActingBurnsBlood(..)
            | E::PutOnActingNow
            | E::RemovePreyAshToBurnPool { .. }
            | E::LockPlayedCard
            | E::ActorTakesAggravated { .. }
            | E::PutOnActor
            | E::PutOnActorRemembering
            | E::PutOnActorOnlyOne
            | E::BaronOfActorCity
            | E::CompareCryptTopsWithBlocker { .. }
            | E::If { .. }
            | E::GameOfMalkav
            | E::RockPaperScissors(..)
            | E::EachMethuselahDiscardsThenDrawsUp(..)
            | E::DrawCryptBloodIfBlackHand(..)
            | E::SearchPutInPlayUpToX { .. }
            | E::ActingBloodToNew(..)
            | E::BankBloodToNew(..)
            | E::PutOnTargetCard
            | E::PutOnActionTargetCard
            | E::PutOnNamedSlot
            | E::UncontrolledToCryptBottom { .. }
            | E::ActorClanFromTerms
            | E::PreyBurnsPoolPerNamed { .. }
            | E::BloodToOwnUncontrolled { .. }
            | E::GainEdgeOrBurnItForPool(..)
            | E::TargetsLeaveTorpor
            | E::SearchLibraryToTop(..)
            | E::ShatterAtCopies { .. }
            | E::DiscardNamedFromHand(..)
            | E::DamageTargets(..)
            | E::RaiseAshAllyWithThis { .. }
            | E::DrainToCardEachRound
            | E::TargetCardToActor
            | E::NextActionFromAsh
            | E::ActionStealthThisTurn { .. }
            | E::DamageTargetCardHost(..)
            | E::UnpreventableDamageTargetCardHost(..)
            | E::LookTopTakeToHand { .. }
            | E::RememberAshNamed
            | E::BurnActorConvictions
            | E::MastersFromHandOntoNew(..)
            | E::SearchRecruit
            | E::GainPoolByOwnPool { .. }
            | E::GuessSecretNumbers(..)
            | E::AuctionControlOfTarget
            | E::TargetCardToOwnersLibraryForCost
            | E::PreyMayTakeFreeEdge
            | E::OldestReadyOfClanControllersGainPool { .. }
            | E::BurnOthersInPlayLabeled(_)
            | E::NamedAshVampireTo { .. }
            | E::BecomesAllyIfTargetBurned(_)
            | E::TargetDiscardsNamed { .. }
            | E::ChoosePicks
            | E::AshMinionCardToHand
            | E::AshMinionCardToPlay
            | E::AshVampireToReadyWithActorBlood
            | E::SearchNamedToHandOrUncontrolled
            | E::LockXPicks
            | E::PicksLoseTitle
            | E::DamagePicks(..)
            | E::PicksLasting(..)
            | E::LockYoungerOfChosenClan { .. }
            | E::LiftBloodCurse(..)
            | E::BlockVoided
            | E::PutOnAttemptingNow
            | E::BloodToOwnVampires { .. }
            | E::TargetDiscardsAllOf { .. }
            | E::BloodToTargets(..)
            | E::PutOnActionCard
            | E::SearchEquipOntoTarget(..) => (Family::Play, false, None),
            E::TargetLeavesTorpor
            | E::PeekNeighborHands
            | E::PeekActingControllersHand
            | E::AshToLibraryTop { .. }
            | E::ActorLooksAtLibraryTop(..)
            | E::TargetLeavesIncapacitated
            | E::BloodToActing(..)
            | E::PreyBurnsPool(..)
            | E::BurnOwnPool(..)
            | E::PreyBurnsPoolIfRicher(..)
            | E::GainPool(..)
            | E::GainPoolIfReadyClan { .. }
            | E::SearchLibraryToHand { .. }
            | E::LoseVictoryPoints(..)
            | E::BloodToUncontrolledTarget(..)
            | E::LockHeldForUncontrolledBloodX(..)
            | E::LockHeldToUncontrolledX(..)
            | E::PoolToUncontrolledTarget(..)
            | E::BloodToTarget(..)
            | E::LockActor
            | E::CombatantsDamageAfterCombat(..)
            | E::EndCombat
            | E::BloodToTargetToStart(..)
            | E::TargetBurnsBlood(..)
            | E::TargetBurnLife(..)
            | E::TargetRetainerBurnsLife(..)
            | E::SpendOffActionEquip(_)
            | E::ActorLeavesTorpor
            | E::ActorGainsBloodIfAtLeast { .. }
            | E::TakeControlOfTargetUntilUnlock
            | E::TakeControlOfTargetUntilMinionPhaseEnd
            | E::TakeControlOfTargetUntilEndOfTurn
            | E::StopControlChange
            | E::StealReplacedByBurnNow(..)
            | E::SaveFromHuntBurn { .. }
            | E::SaveFromCombatBurn
            | E::TargetLifeIfNone { .. }
            | E::SidelineTargetThisTurn
            | E::SaveFromTorpor
            | E::MayBleedAgainThisTurn
            | E::BurnActorBlood(..)
            | E::DrawThenDiscardDown(..)
            | E::LockTarget
            | E::TargetToTorpor
            | E::RevealPreyCryptTopBands(..)
            | E::BurnOwnCorruptionFromTarget(..)
            | E::CorruptTargetMinion
            | E::BurnTargetMinion
            | E::TargetLosesTitle
            | E::MergeWithAdvanced
            | E::BurnHalfPreySlot
            | E::ActorGainsBlood(..)
            | E::BurnPreyAllyUpToBleed
            | E::LockOtherAnarch
            | E::FollowActing { .. }
            | E::ChooseBlindSpot
            | E::PlayerBurnsPool(..)
            | E::BurnTargetOnSecondAction
            | E::SacrificeTarget
            | E::CircleBloodMoves { .. }
            | E::BurnTargetCard
            | E::EndTargetCardHold
            | E::StoreTopCards(..)
            | E::HandSizeUntilUnlock(..)
            | E::ActorLasting(..)
            | E::TargetLasting(..)
            | E::TargetBecomesSect(..)
            | E::ActorBecomesSect(..)
            | E::ActorBecomesBlackHand
            | E::RemoveTargetForPool
            | E::RemoveOwnAshCards(..)
            | E::BurnBledLibraryTop(..)
            | E::LookAtLibraryTopPerGehenna
            | E::BurnEdge
            | E::TargetBecomesBlackHand
            | E::RemoveCryptTop
            | E::RemoveBledCryptTop
            | E::BurnTargetCryptTop { .. }
            | E::ActorBecomesClan(..)
            | E::TargetBecomesClan(..)
            | E::TargetBecomesActingClan
            | E::TargetBecomesSterile
            | E::TargetGainsLevel(..)
            | E::TargetBecomesRedList
            | E::TargetNoLongerRedList
            | E::ActorBloodToCapacity
            | E::BurnRememberedContract
            | E::DamageTarget(..)
            | E::UnpreventableDamageTarget(..)
            | E::LockOwnReadyOfClan(..)
            | E::LockReadyOfClan(..)
            | E::TaintTarget
            | E::StealTargetVampire
            | E::CommandUncontrolled { .. }
            | E::EmployNamed
            | E::EquipNamed
            | E::PlayStrikeFromHandAsRanged(..)
            // A wake's ally rider, in an action or before it (rules-qa 96.4).
            | E::AllySkipsNextUnlock
            | E::DiscardUpTo(..)
            | E::ClanBleedThisTurn(..)
            | E::LookAtRandomPreyHandCard { .. }
            | E::RandomTargetHandCardOntoActor
            | E::ShowHandButOne { .. }
            | E::DrawThenHandCardAway
            | E::LockActorHeld(..)
            | E::LockTargetCardHost
            | E::TargetCardHostBurnsBlood(..)
            | E::TargetCardHostGainsCostAsBlood { .. }
            | E::TargetToUncontrolled
            | E::FailsIntoCombatWithActor
            | E::FailsIntoCombatWithTarget
            | E::AggravatedDamageTarget(..)
            | E::OathCounterOnTarget
            | E::AddCounterToTargetCard(..)
            | E::VandalCounterOnTargetCard
            | E::TargetCardCounterToPool
            | E::ReduceActionCost(..)
            | E::RemoveTargetFromGame
            | E::DamageEachReadyMinionOfTargetSeat(_)
            | E::ReadyVampiresOfTargetSeatBurnBlood(_)
            | E::TargetCannotBlockClanThisTurn(_)
            | E::LockAllAllies
            | E::BurnEdgeForTargetPool(_)
            | E::OwnMinionsCannotBleedThisTurn
            | E::OwnMinionsBleedThisTurn(_)
            | E::LookAtBledLibraryTop(..)
            | E::PeekBledHand
            | E::PeekEachHandThisTurn
            | E::GainEdgeAsPlayed
            | E::PeekOpponentControllersHand
            | E::ReadyVampiresGainBurnedBlood
            | E::BloodMovesFromActing { .. }
            | E::Stun
            | E::BurnCopiesYouControl => (Family::Shared, false, None),
            E::CounterToTarget(..)
            | E::BloodPerHostage
            | E::BurnTargetHostages
            | E::OwnClanBurnsBlood(..)
            | E::ExchangeForAnarchCard
            | E::GrantDiscardAction { .. }
            | E::BloodToChosen(..)
            | E::ChosenBurnsBlood(..)
            | E::GiveToPrey
            | E::LockPreyVampires(..)
            | E::BloodToCard(..)
            | E::CountersToUncontrolledTarget
            | E::CountersXToUncontrolledTarget
            | E::DrawCryptThenRemove
            | E::RemoveCryptTopAnarch(..)
            | E::BloodToTargetX
            | E::LockTargetCard
            | E::StealPoolFromBoonTarget
            | E::StealPoolFromControllerX
            | E::GivePoolToAgainst(..)
            | E::PoolToCounter(..)
            | E::PayPool(..)
            | E::PayConviction
            | E::SpendMasterPhaseAction
            | E::HostCounter(..)
            | E::HostBurnBloodPlayedCost
            | E::ActorBurnsBloodXPlus(..)
            | E::LockSelf
            | E::SearchDisciplineMaster { .. }
            | E::BurnConviction(..)
            | E::BurnTargetConviction(..)
            | E::FailsIntoCombatWithHost
            | E::MayCancelCombat
            | E::DamageOpponentByStrength
            | E::LookAtLibraryTop { .. }
            | E::LookAtTargetLibraryTop(..)
            | E::LookAtPreyUncontrolled
            | E::LookAtTargetSeatUncontrolled
            | E::BecomeOnOpposing
            | E::MoveSelfToTarget
            | E::LookAtTargetLibraryTopBurnOne(..)
            | E::StealFromTargetSeatSlot(..)
            | E::BurnFromTargetSeatSlot(..)
            | E::ActorBloodToSourceCardUpTo { .. }
            | E::ActorBloodToSourceCard(..)
            | E::CountersXToActorBlood
            | E::AshRetainerOntoTarget(..)
            | E::BurnNamedSlotForItsBlood
            | E::RemoveHostFromGame
            | E::MayBurnLookedMaster(..)
            | E::MayLockToDiscardLooked
            | E::MayBottomLookedForBlood(..)
            | E::GainConviction { .. }
            | E::LeaveIncapacitated
            | E::SpendDiscardPhaseAction
            | E::AddHostBlood(..)
            | E::AddCounter(..)
            | E::AddCounterIfHeldVampire(..)
            | E::BurnSelfAtCounters(..)
            | E::RemoveCounter(..)
            | E::BurnSelfWithoutCounters
            | E::HandSizeBonusUntilEndOfTurn(..)
            | E::MoveBetweenVampires(..)
            | E::PeekHand
            | E::RevealOwnHandToAll
            | E::PeekHostControllersHand
            | E::PredatorTakesControl
            | E::BurnSelf
            | E::LockHost
            | E::LockHostHeld(..)
            | E::LockHostHeldX(..)
            | E::LookAtRandomPredatorHandMayExchange
            | E::SearchOntoHost(..)
            | E::SearchOntoTarget(..)
            | E::BurnOwnLife(..)
            | E::StealBloodToHostX
            | E::HostBloodToTarget(..)
            | E::HostBloodToUncontrolledTarget(..)
            | E::ChooseTargetThisTurn
            | E::ChooseTargetByAbility
            | E::TargetBloodToHost(..)
            | E::EnterCombatWithActing
            | E::TargetEntersCombatWithActing
            | E::ReduceStealth(..)
            | E::HostBurnBlood(..)
            | E::HostBloodToPool(..)
            | E::ActorBloodToTarget(..)
            | E::PoolToHostBlood(..)
            | E::HuntingGroundBlood(..)
            | E::HuntingGroundTwoOldest
            | E::AddInterceptX
            | E::RevealTopCard { .. }
            | E::BurnTopCardByDiscipline { .. }
            | E::RevealCryptTopForCopy { .. }
            | E::ActingControllerDiscardsAtRandom
            | E::TargetSeatDiscardsAtRandom(..)
            | E::TakeBleedGain
            | E::SlaveTakesCombat
            | E::StandInIfBlocked
            | E::HostLeavesTorpor
            | E::ShuffleHostIntoLibrary
            | E::DamageActingNow(..)
            | E::UnpreventableDamageActingNow(..)
            | E::PayPoolToCardController(..)
            | E::GivePoolToTargetController(..)
            | E::ActionEquipmentToTarget
            | E::ReorderTopOfLibrary { .. }
            | E::ReduceBleedX
            | E::SearchMageAlly
            | E::YawpCourtCombat
            | E::HuntingGroundLife(..)
            | E::HostBurnLife(..)
            | E::TargetSeatTakesSourceAlly
            | E::RaiseAllyWhenEmpty(..)
            | E::AtCountersBurnAndGain { .. }
            | E::GainMasterPhaseAction
            | E::PayPoolX
            | E::MethuselahVotesX { .. }
            | E::ContinuePressForOwnCombatant
            | E::RemoveCountersX
            | E::AddVotesX
            | E::TargetBloodToPool(..)
            | E::PoolToTargetBlood(..)
            | E::CounterToTargetBlood
            | E::CryptNamedToUncontrolled(..)
            | E::ReduceActionBlood(..)
            | E::PayActionWithCountersX
            | E::PoolToCounterPlusBank { .. }
            | E::StoreFromPreyAsh
            | E::StoreFromOwnAsh
            | E::StoredToLibraryTop
            | E::WatchDamagesActing(..)
            | E::TargetHostControllerTakesControl
            | E::OthersHandSmallerIfSame(..)
            | E::RaiseNamedAllyFromAsh(..)
            | E::ShuffleHandDrawUp
            | E::PreyUncontrolledBloodToPool(..)
            | E::PeekHandsOfReadyClan(..)
            | E::PeekCardControllersHand
            | E::MarkBleedToll
            | E::HostBleedThisTurn(..)
            | E::BleedToRemembered
            | E::HostVotes(..)
            | E::CountersToPool
            | E::CounterToPool
            | E::CommitStrike
            | E::CommitStrikeOf(..)
            | E::LoadGunFromStore
            | E::DiscardStoredCopy
            | E::ChosenUncontrolledToReady
            | E::GhoulFromLibraryTop(..)
            | E::GiveBloodToOthers
            | E::GiveBloodToOwnAnarch
            | E::BurnUnlessControllerPays(..)
            | E::PayPoolPerOtherEvent
            | E::DiscardAtRandom(..)
            | E::ContinuePressEachCombat
            | E::TargetVotesPerCounter
            | E::TargetVotes(..)
            | E::ToggleLockTarget
            | E::HuntStealthUntilUnlock(..)
            | E::DrawThenBottom
            | E::HandToBottomX
            | E::CardChoosesTarget
            | E::ChooseTargetForAction
            | E::PreyPoolToCounter(..)
            | E::MethuselahVotes { .. }
            | E::TakeControlOfHost
            | E::RemoveAllSourceCounters
            | E::CountersToHostBlood(_)
            | E::BurnSourceIfBlocked
            | E::BurnCopiesToRepresentUncontrolled { .. }
            | E::ActionCardToLibraryShuffled
            | E::ReturnHost { .. }
            | E::OutOfPlayHostGainsBlood(..)
            | E::ActorTakesAnyAction
            | E::HostSuperiorChosenUntilMaster
            | E::DiscardHand
            | E::DiscardUpToFromTargetHand(..)
            | E::HandSizePerActiveReadyMinions
            | E::PlayFirstLibraryAim
            | E::RemoveNamedFromPreyAsh { .. }
            | E::MarkTargetCardThisTurn
            | E::HostToUncontrolled
            | E::StealHost
            | E::StealHostToReady
            | E::HealAggravatedForBlood(..)
            | E::BurnChosenMinion
            | E::BurnChosenCard
            | E::DiscardRandomReplaceFromAsh
            | E::UserTakesThisCard
            | E::GainTitle(..)
            | E::RemoveUncontrolledTarget
            | E::ShuffleSelfIntoLibrary
            | E::LookTopRevealIfNoDisciplineMayPeek
            | E::HostCannotBlockThisAction
            | E::HiresOnSuccessX
            | E::HostGainsLevel(..)
            | E::TargetRetainerRepresents { .. }
            | E::TakeControlOfSourceUnlessKept
            | E::UnlockTargetCardBothSkipNext => (Family::Ability, false, None),
            E::TakeOverAction
            | E::CloseEachRoundIfBlocked
            | E::PoolForInterceptThisAction
            | E::AnimalBoostIfSuccessful { .. }
            | E::PutOnRecruitedIfSuccessful { .. }
            | E::ActionLayer(..)
            | E::AddStealth(..)
            | E::AddIntercept(..)
            | E::AttemptingIntercept(..)
            | E::AttemptingVampireIntercept(..)
            | E::BleedMod { .. }
            | E::VampiresCannotBlock
            | E::SmallMonstersCannotBlock { .. }
            | E::SmallNonInfernalCannotBlock(..)
            | E::DamageAfterResolution { .. }
            | E::TargetCannotBlock
            | E::NoUnlockThisAction
            | E::TargetNoReactions
            | E::NextReactionCosts(..)
            | E::ReduceBleedToZero
            | E::StealthForNextActions
            | E::RedirectBleed
            | E::RedirectBleedToActingPrey
            | E::BurnActingMinion
            | E::DamageActing(..)
            | E::UnpreventableDamageActing(..)
            | E::BurnActingHeld(..)
            | E::ActionStealthMinus(..)
            | E::DamageActingAndBlocker(..)
            | E::TargetInterceptThisAction(..)
            | E::ActionFails
            | E::SpendOutOfTurnMaster
            | E::ActingBurnsOrFails { .. }
            | E::SplitBloodGain
            | E::ActingSkipsNextUnlock
            | E::DeferReactionReplacement
            | E::EndActionIfBlocked
            | E::MayCancelCombatIfBlocked { .. }
            | E::ContinueUnblocked
            | E::AlliesCannotBlock
            | E::AlliesCannotBlockUnless(..)
            | E::StrengthThisAction(..)
            | E::AggravatedHandsThisAction
            | E::HandStrikeDamageThisAction(..)
            | E::DawnOperation { .. }
            | E::PutOnActorIfNoBlock
            | E::PutOnActingIfBlocks
            | E::BurnIfNoBlock(..)
            | E::BlockTollBlood(..)
            | E::LockAttempting
            | E::QueueCombatWithAttempting { .. }
            | E::QueueCombatAfterBlock { .. }
            | E::PutOnActorIfBleedSuccessful
            | E::HuntBonusThisAction(..)
            | E::StrikeTollIfBlocks(..)
            | E::EndBlockedActionLocked
            | E::ContinueAfterResolution
            | E::PoolIfAttemptingDoesNotBlock
            | E::TargetBurnsBloodForIntercept
            | E::NoLockForBlock
            | E::AttemptingBurnsBlood(..)
            | E::AttemptingToTorpor
            | E::CancelAction
            | E::LockBlocker
            | E::LockPicks
            | E::StealthPerPick
            | E::PicksBurnBlood
            | E::BleedPerPick
            | E::BleedPerTargetAshTens
            | E::BleedPerEnslavingReady
            | E::CircleIntercept { .. }
            | E::NoDisciplineCardsThisAction
            | E::NoEdgeThisAction
            | E::PerfectClarity { .. }
            | E::TargetGainsActorGain
            | E::BlockToll(..)
            | E::BlockerBurnsBloodOrLife(..)
            | E::VampireBlockToll(..)
            | E::Unblockable
            | E::NoMoreModifiers
            | E::PactCountersOnActing(..)
            | E::QueueCombatWithLast
            | E::PoolIfSuccessful(..)
            | E::DrawIfReferendumPasses
            | E::AttemptFailsBarSeat
            | E::GainBloodPerMargin
            | E::DistributeMargin { .. }
            | E::ReduceBleed(..)
            | E::FailBlockForCorruption
            | E::IfBlocks(..)
            | E::IfAttemptingBlocks(..)
            | E::BlockRiderBoth(..)
            | E::TargetAttemptsBlock(..)
            | E::BurnForInterceptThisAction
            | E::LockIfNoBlock
            | E::ReduceStealthToZero
            | E::AttemptFails
            | E::AttemptFailsIf(..)
            | E::PreventEachCombatThisAction(..)
            | E::ActingCannotActThisTurn
            | E::PutOnEquippedIfSuccessful
            | E::AshToLibraryTopAfterResolution { .. }
            | E::PointsInterceptThisAction(..)
            | E::PicksCannotBlockOrReact
            | E::VeilThins(..)
            | E::LockFailedBlockers
            | E::AttemptBlock
            | E::JointAttemptBlock
            | E::TorporAfterResolution
            | E::BlockerNotLockedForBlock
            | E::ReduceBleedByActingStealth
            | E::BleedModX { .. }
            | E::LockActorHeldX(..)
            | E::NamedPaysForStealth(..)
            | E::DamageSeatSectVampires { .. }
            | E::TargetGetsTitle(..)
            | E::ActorFreedFromSlavery
            | E::CoinFlipBleed(..)
            | E::CoinFlipUnblockableOrDamage(..)
            | E::BlockerControllerOpenHand
            | E::FailOrFightBond
            | E::YoungerIntercept(..)
            | E::ActionCardToHand
            | E::BarSectVotesInReferendum(..)
            | E::StealthOnNextAction(..)
            | E::LockFoe
            | E::NoGearIntercept
            | E::InterceptReactionToll(..)
            | E::TargetNoReactionsOrPowers
            | E::BleedBurnsNoPool
            | E::FightActingAtResolution
            | E::BurnActingAfterZeroBleed(..)
            | E::CancelBlockCombat
            | E::UserBurnsLifeIfBlockCombat(..)
            | E::ActingLasting(..)
            | E::AttemptBlockLocked
            | E::CorruptActingMayStealAtCapacity
            | E::BarBlockersClanThisTurn
            | E::BarSameActionForOwnVampires
            | E::ActorTakesBlockedCombat
            | E::ActorBecomesBlocker
            | E::CorruptBlockerMayStealAtCapacity
            | E::BlockedActionSucceedsForBlocker
            | E::StealthIfTargetBurnsBlood { .. }
            | E::DamageActingAndRetainers(..)
            | E::BurnBledLibraryPerPoolLost
            | E::DamageBlocker(..)
            | E::NoBloodHuntThisAction
            | E::ResolvedModifierToHand(..)
            | E::CorruptMinionOfTargetIfSuccessful
            | E::AttemptingMayCancel
            | E::ActingBurnsXForStealthThisTurn
            | E::ActionBurnPlus(..) => (Family::Action, false, None),
            E::Strike(..)
            | E::Maneuver
            | E::Press
            | E::OptionalPress
            | E::OptionalManeuver
            | E::NextRoundManeuver
            | E::AdditionalStrikes { .. }
            | E::SetStrength(..)
            | E::OpposingStrengthMinus(..)
            | E::OpposingBarredDisciplines(..)
            | E::OpposingWerewolfStrengthMinus(..)
            | E::OpposingNoAdditionalStrikes
            | E::AggravatedHands
            | E::AggravatedHandsThisCombat
            | E::FortitudeProofStrike
            | E::EquipmentProofStrike
            | E::StrikePlusX
            | E::TargetCombatManeuver
            | E::OpposingControllerDiscardsAtRandomHeld(..)
            | E::OpposingControllerDiscardsChosen
            | E::NullifyOpposingWeapons
            | E::EnvironmentalDamage { .. }
            | E::EnvironmentalDamageWhileTarget(..)
            | E::UndodgeableStrike
            | E::StunOpponentOnHit
            | E::RetainerDamageWithStrike { .. }
            | E::UndodgeableThisRound
            | E::DamageAfterCombat(..)
            | E::AggravatedStrike
            | E::BurnElectronicOnCombatants
            | E::CleaveWeapon
            | E::Expiate
            | E::FirstStrike
            | E::FirstStrikeThisRound
            | E::LoadGun(..)
            | E::BurnOpponentInsteadOfTorpor
            | E::TakeOpponentInsteadOfGoingDown { .. }
            | E::DiablerizeOpponentInsteadOfTorpor
            | E::TorporAfterCombat { .. }
            | E::PutOnOpponentOnHit { .. }
            | E::PutOnSelfAsStrikeResolves
            | E::BurnOpposingAllyOnHit
            | E::PutOnActorAfterCombat
            | E::StrengthThisRound(..)
            | E::StrengthThisRoundVotes
            | E::CombatEndsAfterStrike { .. }
            | E::PressThisRound
            | E::CommittedStrike(..)
            | E::OpposingRestraint { .. }
            | E::OpposingCombatCardsCost(..)
            | E::FrenzyShield
            | E::WeatherDamage { .. }
            | E::OptionalCloseManeuver
            | E::NeverAggravatedStrike
            | E::UnpreventableIfBlackHand
            | E::ExtraDrawPerReplacementThisCombat
            | E::PutOnOpposingKeepControl
            | E::CloseManeuverForBlood(..)
            | E::ManeuverForBlood(..)
            | E::HandStrikeDamageThisCombat(..)
            | E::HandStrikeBonusPerHeld(..)
            | E::AggravatedAsNormal { .. }
            | E::NoFrenzyCancelNorEndPress
            | E::DamageEachCombatantBeforeRange(..)
            | E::DamageOpposingOwnCombatantNow(..)
            | E::HandSizeThisCombat(..)
            | E::AimExtraDamage { .. }
            | E::OpponentToTorporOrBurned
            | E::DamageOpponentNow(..)
            | E::PreRangeDamage(..)
            | E::ShieldFromOpposingStrike(..)
            | E::OpposingCelerityMayBurnToPrevent(..)
            | E::AdditionalStrikeOnly { .. }
            | E::AdditionalStrikeWithUsedWeapon
            | E::AdditionalStrikesX { .. }
            | E::ActorBurnsBloodX
            | E::ActorBurnsBlood(..)
            | E::WeaponStrikePlus(..)
            | E::CommittedWeaponStrikePlus(..)
            | E::QueueCombatWithOpponent
            | E::OpponentOpenHandThisCombat
            | E::PlayCombatFromAsh
            | E::AdditionalStrikesEachRound(..)
            | E::NoEquipmentThisCombat
            | E::ContinuePressThisRound
            | E::EndPressThisRound
            | E::OpposingBurnsBlood(..)
            | E::OpposingHandStrikerBurns { .. }
            | E::OpposingNoManeuverThisRound
            | E::OpposingImprisoned
            | E::ReflectsDamageThisCombat
            | E::OpposingNoInitialStrikeThisRound
            | E::OpposingNoStrikeCardsThisCombat
            | E::EnvironmentalDamageThisRound(..)
            | E::PreventHalfStrike
            | E::HalveOpposingStrikesThisCombat
            | E::CombatManeuver
            | E::FrenzyImmuneThisCombat
            | E::OpposingTakesMoreThisCombat(..)
            | E::OpposingStrikeTollThisCombat(..)
            | E::ResolutionDamageThisRound(..)
            | E::DiscardChosenX(..)
            | E::EnvironmentalDamageThisRoundX
            | E::DisciplineStrikeDamageThisCombat { .. }
            | E::StrikeSelfDamage { .. }
            | E::CoordinateAttack { .. }
            | E::StrikeOnceEachRound(..)
            | E::PreventNonAggravatedEachRound(..)
            | E::RoundStrike(..)
            | E::OnlyHandStrikes
            | E::NextRoundClose
            | E::NewRound
            | E::GainBloodLostByOpponent
            | E::ContinueFreeAfterCombat(..)
            | E::BurnAfterCombat(..)
            | E::OpposingGainsBloodAfterCombat(..)
            | E::ActorToTorporAfterCombat
            | E::AdditionalStrikeWithStrength { .. }
            | E::BurnSelfAtCombatEndIfResolved
            | E::ContinueAfterCombat { .. }
            | E::DamageAfterCombatIfClose(..)
            | E::PressDamageIfClose { .. }
            | E::LiquefyOnHit(..)
            | E::DistillOnHit(..)
            | E::StrikeDiablerizesNextRound
            | E::DiablerizeOnHit
            | E::GrappleDamage(..)
            | E::StunAfterCombatIfClose
            | E::PutOnOpponentAfterCombat { .. }
            | E::PutOnOpponentAtRoundEndIfMore
            | E::SetRange(..)
            | E::ImmuneStrikeNonAggravated
            | E::ImmuneEffectNonAggravated
            | E::StrengthThisCombat(..)
            | E::StrengthGrowingThisCombat(..)
            | E::ReflectsLandedStrikeDamageThisRound { .. }
            | E::InflictExtraDamage(..)
            | E::RechooseOwnStrike
            | E::OrgyOfBlood
            | E::DrawOutBeast { .. }
            | E::OpposingControllerBurnsPool(..)
            | E::OpposingNoDodgeThisRound
            | E::MayBurnToPreventInitialStrikes(..)
            | E::OpposingNoCombatEndsThisRound
            | E::StealTargetCardOnHit
            | E::StrikeDamageZero
            | E::OpposingGetsNoStrike
            | E::AdditionalHandStrikesEachRoundX
            | E::ResolutionDamageEachRoundIfClose(..)
            | E::OpponentEntersCombatWithTarget
            | E::PoolIfStrikerBurned(..)
            | E::UnpreventableStrikeDamage
            | E::ContinuePressForBloodThisRound(..)
            | E::OpposingRetainersLoseTextThisCombat
            | E::OpposingNoCloseNorContinue
            | E::AggravatedAsNormalThisCombat
            | E::NamedCardNoEffect { .. }
            | E::OpposingNoStrikeRestOfRound
            | E::IfDodgedSelfDamageAndOpposingPress(..)
            | E::WeaponDamageThisCombat { .. }
            | E::BurnOpposingMeleeWeaponIfItHit
            | E::RoundPressByDamage(..)
            | E::CommitInitialStrike(..)
            | E::OpposingInitialFirstStrike
            | E::HandSizeIfNewRound(..)
            | E::StrikeAlsoDodges
            | E::NoAdditionalStrikesThisRound { .. }
            | E::AimAtTargetRetainer
            | E::StrikingWeaponThisRound { .. }
            | E::BurnOpposingAllyLaterIfHit
            | E::OpposingVampireTorporAtUnlockIfHit
            | E::ActorNoStrikeThisRound
            | E::StrikesNoEffect { .. }
            | E::ShieldFromNextHandStrike(..)
            | E::FirstStrikeNextRound
            | E::AimOnHit(..)
            | E::AimStrikePlus(..)
            | E::OpposingWeaponsHarmlessThisCombat
            | E::StrikeDamageAtMost(..)
            | E::CorruptOpposing { .. }
            | E::AgonyThisCombat { .. }
            | E::InitialFirstStrikeThisRound
            | E::OpposingStrengthMinusThisRound(..)
            | E::TorporAtCombatDamage(..)
            | E::UnlockOpponentWithCombatEnds
            | E::OpposingBurnsOrNoStrikeThisRound(..)
            | E::PlayCombatFromOpposingAsh
            | E::SetNextRoundRange
            | E::PreventableOnlyByStrike(..)
            | E::AdditionalHandStrikes { .. }
            | E::TorporInsteadOfBurn
            | E::ActorToTorpor
            | E::HandHitsSendDownThisRound { .. }
            | E::PressStepDamageEachRound(..)
            | E::OpposingWeaponStrikeHarmless
            | E::BurnChosenFromHandX
            | E::StrengthThisCombatPerX(..)
            | E::FreeFight
            | E::MayCancelOpposingManeuverEachRound
            | E::InitialStrikeStrengthThisRound(..)
            | E::MendOwnCombatant { .. }
            | E::CombatantVampiresToTorporAfterCombat
            | E::TargetStrikeDamagePlus(..)
            | E::LongRangeDefaultThisCombat
            | E::EndPressEachRoundThisCombat
            | E::OpposingDiscardsAtRandomEachRound(..)
            | E::NextRoundOnlyHandStrikes
            | E::OpposingBarredLabelThisCombat(..)
            | E::StrikeAggravatedAsNormal
            | E::ImmuneAggravatedThisRound
            | E::HandMeleeFirstStrikeThisRound
            | E::OpponentChoosesStrikeFirst
            | E::StrikePlusVsAlly(..)
            | E::AggravatedNextHandOrMeleeStrike
            | E::AggravatedMeleeThisCombat
            | E::StrikePlusNormalX
            | E::ActorDiscardsXAtRandom
            | E::ReflectsHandDamageThisRound
            | E::CombatEndsAsDamageLands
            | E::TargetMandatoryContinuePress
            | E::TargetGainsAfterCombat(..)
            | E::OpposingRegainsLostAfterCombat
            | E::OpposingCardsCostThisRound { .. }
            | E::EquipFirstWeaponFound { .. }
            | E::IllusionaryCombat { .. }
            | E::AggravatedPointsAsNormal(_) => (Family::Combat, false, None),
            E::Prevent(..)
            | E::PreventXPlus(..)
            | E::PreventNonAggravated(..)
            | E::PreventAggravated(..)
            | E::PreventThisRound(..)
            | E::PreventEachRound(..)
            | E::PreventOpposingStrikesThisRound
            | E::PreventOnTarget(..)
            | E::PreventOnTargetXPlus(..)
            | E::PreventNonAggravatedOnTarget(..)
            | E::PreventNonGun(..)
            | E::PreventStrikeDamage
            | E::PreventStrike { .. }
            | E::GuardNextHandOrMeleeStrike(..)
            | E::PreventRetainerDamageThisRound(..)
            | E::PreventStrikeEachRound(..)
            | E::PreventStrikeAggravated
            | E::FleshOfMarble { .. } => (Family::Combat, true, None),
            E::AggravatedToNormal(..) => (Family::Combat, false, None),
            E::PreventGunStrikeAllowance(..) | E::PreventMeleeWeaponStrike(..) => {
                (Family::Ability, true, None)
            }
            E::RetainerUsesWeapon { .. } => (Family::Ability, false, None),
            E::CoagulateFromPicks { prevent } => (Family::Success, prevent, None),
            E::ActingAbstains
            | E::FailIfTitleRequired
            | E::FailReferendum
            | E::AddVotesXLinear { .. }
            | E::NonCamarillaVotesMinus(..)
            | E::NotPathVotesMinus(..)
            | E::BarNonSectVotes(..)
            | E::PoolForVotesRound { .. }
            | E::AddVotes(..)
            | E::RevealCryptTopVoteIfOlder
            | E::ClanCoalition(..)
            | E::GrantVotes(..)
            | E::GrantVotesAll(..)
            | E::PoisonPill
            | E::PlayerVotes { .. }
            | E::AddVotesPerReadySect(..)
            | E::Abstain { .. }
            | E::CastTargetVotes(..)
            | E::AddVotesAgainst(..)
            | E::TallyPenaltyAgainst(..)
            | E::TallyBonusForOthers(..)
            | E::BloodForVotesRound { .. }
            | E::GrantForReferendum
            | E::ActorDamagedIfReferendumFails(..)
            | E::CallerBurnsPoolIfFails { .. }
            | E::TargetGainsVotes(..)
            | E::CancelChosenVotes
            | E::PutOnCallingIfPasses(..)
            | E::BarNonCamarillaVotes
            | E::BarCorruptedVotes
            | E::CorruptTarget
            | E::NextReferendumPassesIfPasses
            | E::CancelReferendum { .. }
            | E::TallyBloodAgainst(..)
            | E::ChangeTargetVotes(..) => (Family::Vote, false, None),
            E::ChangeChosenVotes(..) | E::CastChosenVotes(..) => (Family::Ability, false, None),
            E::BleedPoolCap(..)
            | E::BurnPoolAtEndIfNotReady(..)
            | E::BurnSource
            | E::StealTargetTitle
            | E::PayLife(..)
            | E::PayBlood(..)
            | E::PayBloodPerCounter
            | E::LockHostSkipNextUnlock(..)
            | E::ActingVampireTakesDamage(..)
            | E::ActingMinionTakesDamage(..)
            | E::TakeControlOfTargetUntilNextTurn
            | E::PreySlotToOwnSlot
            | E::PreyAshPairHunt(..)
            | E::HuntAt(..)
            | E::BloodHuntIfHuntSuccessful
            | E::RemoveActorToBurnTarget
            | E::LinkCounterToTargetSeat
            | E::ReorderTop { unlock: false, .. }
            | E::AllyFromAshLocked(..)
            | E::EmployFromOwnAsh(..)
            | E::AshVampireToUncontrolled
            | E::RaiseAshMinionRepresented(_)
            | E::CorruptTargetMayStealAtCapacity
            | E::TauntCombat(..)
            | E::GainLiaison
            | E::SearchEquip(..)
            | E::SearchEquipFree(..)
            | E::SearchEquipForTarget
            | E::SearchArchetypeOntoActor
            | E::SearchDisciplineMasterOntoActor(..)
            | E::FledglingFromNamedMaster
            | E::HeldVampireBecomesGargoyle
            | E::SearchToHand { .. }
            | E::EnterCombatWithTarget
            | E::EnterCombatWithRandomPreyMonster
            | E::TargetYieldsTitle
            | E::AshCardToHandNamed
            | E::AshCardToHandOnSuccess(..)
            | E::AshCardOfToHand(..)
            | E::AshCardOfToLibraryTop(..)
            | E::RemoveUncontrolledForBlood(..)
            | E::MoveSourceToTarget
            | E::MoveSourceToActor
            | E::StealBloodUpTo(..)
            | E::ExchangeHandForAsh(_)
            | E::EquipFirstFound { .. }
            | E::EquipStored(..)
            | E::TargetActsInCombat
            | E::InResultingCombat(..)
            | E::TargetMethuselahDiscards(..)
            | E::BurnCorruptionFromTarget
            | E::GraftOnTarget
            | E::ActorCounter(..)
            | E::TargetCounter(..)
            | E::NamedAshCardsToLibraryShuffled(..)
            | E::ActorBecomesNamedClan
            | E::BurnActorSeduction
            | E::StealTargetRetainerLife
            | E::ExchangeRandomHandForNamedAsh
            | E::IfBleedSuccessful(..)
            | E::LockMinionOfTarget
            | E::CorruptMinionOfTarget
            | E::ActingGainsConviction
            | E::PaidConvictionToTarget
            | E::DrawUpToThenDiscardDown(..)
            | E::GainNamedDiscipline => (Family::Success, false, None),
            E::CannotGainLife
            | E::ActsWhenRecruited
            | E::MayRepeatThisTurn
            | E::Version(..)
            | E::EntryBurnAllyOrRetainer
            | E::EntryRemoveFromAshOrBurn
            | E::EntryRemoveForLife
            | E::EntryStoreFromHand(..)
            | E::EntryRemoveAshCardsOrBurn(..)
            | E::EntryStoreEquipmentUpTo(..)
            | E::EntryCountersXPlus(..)
            | E::EntryDisciplineMasterFromHandOrBurn => (Family::Entry, false, None),
            E::HostageOnTorpor(..)
            | E::ControllerGainsPoolIfPrey(..)
            | E::UnlockBurnPoolUnlessReady { .. }
            | E::BurnPool(..)
            | E::PoolOrBloodPerCounter
            | E::PoolOrRandomCardsPerCounter
            | E::TheirControllerBurnsPool(..)
            | E::EachMethuselahBurnsPool(..)
            | E::HostBloodToBy(..)
            | E::BurnSelfUnlessPool(..)
            | E::PreyChoosesMinionDamaged(..)
            | E::ChooseBlockMark
            | E::ControllerChoosesMinionDamaged(..)
            | E::ControllerChoosesVampireGainsBlood(..)
            | E::BurnHostMinion
            | E::HostDamagesOwnReadyVampire(..)
            | E::ActiveChoosesVampireDamaged(..)
            | E::PreyPoolToController(..)
            | E::OtherReadyImbuedDamaged(..)
            | E::PreyBurnsLibraryTopHostGainsIf { .. }
            | E::OtherReadyVampireDamaged(..)
            | E::OtherReadyMinionDamaged(..)
            | E::NamedOntoHostElseDamage { .. }
            | E::DiscardOfElseLockHost(..)
            | E::BurnOneHeld(..)
            | E::PreyAshToLibraryTop
            | E::HostBurnsConviction(..)
            | E::ClearCounters
            | E::DamageHost(..)
            | E::MayMoveOffBurnedBearer
            | E::CoinFlipActionFails { .. }
            | E::ActiveClanBurnsBloodElseLocked { .. }
            | E::GoToTorpor
            | E::StunHost
            | E::TransfersThisTurn(..)
            | E::PoolOrAshCardsPerCounter
            | E::BlockerControllerBurnsPool(..)
            | E::BleedOutcomeCounters
            | E::BurnHostCryptTopOut
            | E::Purge { .. }
            | E::MayGainPool(..)
            | E::HandSizeUntilDiscard(..)
            | E::DamageBledAnarchs(..)
            | E::BurnPoolPerHuntingGround
            | E::BurnPoolPerCounter
            | E::PreyBurnsPoolPerTorpor
            | E::BurnPoolTowardBurnSelf { .. }
            | E::EnvironmentalDamageBeforeRange(..)
            | E::MayAddCounter
            | E::MayMakeAnarchForCounter
            | E::MayJoinCombat(..)
            | E::BurnPoolPerGehennaOrSelf
            | E::ClearChosen
            | E::AnarchMayHealHost
            | E::HostBurnsBloodOrBurnSelf { .. }
            | E::FramesBlocker
            | E::MayBurnForNewCombat
            | E::AddCounterForEnteringClan(..)
            | E::ActiveBurnsPoolFixedX
            | E::BurnSelfIfActiveControlsReadyCapacityOrTitled(..)
            | E::AnarchControllerMayBloodToUncontrolled(..)
            | E::MayLockForTorture
            | E::HostBurnsBloodOrBurnedThenMoves(..)
            | E::HostBurnsBloodOrIsBurned(..)
            | E::HostBurnsBloodOrLifeElseTorpor(..)
            | E::HostBurnsBloodOrThisBurns(..)
            | E::ByBurnsBloodOrThisBurns(..)
            | E::CountersFromOwnBleed(..)
            | E::PeekBledHandIfBearer
            | E::BearerBloodIfBledPrey(..)
            | E::HunterBloodToCounters { .. }
            | E::MarkHunterForHost
            | E::LockOldestOfClan(..)
            | E::TortureBurnPool(..)
            | E::ActingBurnsBloodOrLife(..)
            | E::BlockerBurnsBlood { .. }
            | E::GainEdge
            | E::BloodByPoolParity { .. }
            | E::BurnHostVampire
            | E::OtherVampireBloodOrPool { .. }
            | E::PreyBelowCapacityVampireAndHostGainBlood(..)
            | E::GehennaPlayerBurnsPool(..)
            | E::DistributeToUncontrolled { .. }
            | E::PreyPaysOrBurnsLocations(..)
            | E::PoxDamage(..)
            | E::BurnAllPox
            | E::BurnPoolOrNoTransfers(..)
            | E::LockOrBurnPool(..)
            | E::DrawCryptOnEntry
            | E::ToPredatorUntilYourUnlock
            | E::ChooseCircleOnEntry
            | E::BindLocationOnEntry
            | E::NoEntryConviction
            | E::SearchPowerOnEntry(..)
            | E::DisciplineMastersOnEntry(..)
            | E::SearchLibraryOnEntry { .. }
            | E::EquipFromHandOnEntry(..)
            | E::MayAddHostBlood(..)
            | E::BurnsBloodOrIsBurnedOnEntry(..)
            | E::AnarchsBloodOrCamarillaAlliesBurn
            | E::LockUnlessDiscard
            | E::BurnOfCrowdedClan
            | E::SoulGemDraw
            | E::BurnPoolUnlessBurnVampire { .. }
            | E::SkipNextUnlock
            | E::BurnSelfWithoutStored
            | E::CountersToChosenAsBlood
            | E::RevealTopCancels { .. }
            | E::MayHandSizeOncePerTurn(..)
            | E::BuyTitleOnEntry(..)
            | E::CryptSearchOnEntry(..)
            | E::PassesToSect(..)
            | E::DamageUnbledThisTurn { .. }
            | E::BurnBodyIfExcessCreated { .. }
            | E::LockChosen
            | E::TorporMassacre
            | E::CountersToVanquisher { .. }
            | E::RemoveSelfWithoutCounters
            | E::BecomesRetainerOnBy { .. }
            | E::ActingNoModifiersRequiring(..)
            | E::ActingNoCombatCardsRequiring(..)
            | E::HostGoesToTorpor
            | E::BurnSelfIfControllerBlocks
            | E::ChosenGainsHostVotes
            | E::BlockedCombatRider(..)
            | E::HandSeenByReadyClanControllers(..)
            | E::RetainerDwindlesElseFeeds
            | E::ChooseCardDiscipline(..)
            | E::PeekEdgeLoserHand
            | E::MoveToYoungerLockedUnlessUnlockPaid
            | E::BurnHostUnlessUnlockPaid
            | E::HeldVampireToReadyAtCapacity => (Family::Rider, false, None),
            // Read where the action is declared or offered: its kind, its
            // cost, its stealth, its bleed (`declare_action`, `stealth`,
            // `bleed_amount`).
            E::HuntAction
            | E::RescueAction
            | E::StealthForTitled(..)
            | E::StealthForClan { .. }
            | E::StealthForSect { .. }
            | E::DeclareAction(..)
            | E::NoOtherEquipmentBleed
            | E::EmployRetainer { .. }
            | E::BleedIfTargetHasNoReadyUnlocked(..)
            | E::BurnSourceOnDeclare
            | E::BurnSourceOnResolution
            | E::TitledCannotBlock
            | E::StealthIfOwnTarget(..)
            | E::TakeAnyAction
            | E::MandatoryAction
            | E::CallReferendum(..)
            | E::SameActionAs(..)
            | E::BleedChangeCardsCost(..)
            | E::BlockerControllerDiscardsAtRandomHeld(_)
            | E::DueThisMinionPhase
            | E::UsesStoredCard
            | E::CancelCombatIfBlocked
            | E::FavorIgnoredFromTitled(..)
            | E::CallerBurnsBloodIfReferendumFails(..)
            | E::ChosenControllerVotesPerRedList(..)
            | E::ReturnsHostCardToHand
            | E::EquipOntoTarget => (Family::Marker, false, None),
            // Read as the card is played: what cancels it, what it cancels,
            // where it is played from (`as_played_request`, `resolve_play`,
            // `cancel_shield`, `virtual_hand`).
            E::CancelPlayed { .. }
            | E::RevealTopForCopy { .. }
            | E::CancelableByDiscardingCombat(..)
            | E::CancelableForPoolByTargetController(..)
            | E::PlayableFromStore(..)
            | E::StoredRemovedWhenBurned
            | E::BarCanceledThisTurn
            | E::BarCanceledForActorThisTurn
            | E::CancelShield
            | E::RemovedOncePlayed
            | E::CancelableForBlockerBlood(..)
            | E::SearchStore { .. }
            | E::CanceledGetsMasterAction
            | E::CancelableForPool(..)
            | E::CancelableForPoolByAny(..)
            | E::MovesToOldestUntitled { .. }
            | E::LockCanceledActor
            | E::CanceledFrenzyTargetEndPress
            | E::BarCanceledForActorThisAction => (Family::Marker, false, None),
            // What the card is (`card_title`, `becomes_weapon`, `is_gun`).
            E::RepresentsTitle(..)
            | E::BecomesWeapon
            | E::BecomesGun
            | E::NotAgainstFlight
            | E::EquipFromAnyAsh
            | E::TorporIfReferendumFails
            | E::NoActionModifiersRestOfAction
            | E::ImmuneToHostDamage
            | E::HostImmuneToPlayed
            | E::KeepsCardType
            | E::ControllerFollowsUser
            | E::CountersCap(..)
            | E::StrikePlusSourceCounters
            | E::CounterAtRoundEndIfHit
            | E::MayBurnInsteadOfOwnLocation => (Family::Marker, false, None),
            // Read by the referendum Charming Lobby calls (`start_referendum`,
            // the tally).
            E::NextReferendumPassesForAll | E::ActingVotesInReferendum(..) => {
                (Family::Marker, false, None)
            }
            // Read by `give_card_control`, `about_to_leave_ready`,
            // `start_influence`, `influence_apply`, the diablerie (Regent),
            // `card_controller` (Melange [AUS]), `settle_servitors`, and
            // `burn_minion` (a granted burn's success).
            E::PoolWhenHostLeaves(..)
            | E::BurnAtInfluencePerPreyReady
            | E::HostOutBloodToOlderUncontrolled
            | E::RechoosesOnControlChange
            | E::SpendTransfers(..)
            | E::GainTransfers(..)
            | E::ShuffleSourceIntoLibrary
            | E::CryptVampireToReady { .. }
            | E::MovesToSabbatDiablerist
            | E::NotTakenByDiablerie
            | E::RemovedAfterSuccessOrWithoutInfernal
            | E::StillYours
            | E::CountersClearOnNewBearer
            | E::BearerAimStore
            | E::BearerStore(_)
            | E::UndirectedAction
            | E::DirectedAtSourceController
            | E::NamedCardOff { .. }
            | E::Trophy
            | E::GainVictimDiscipline
            | E::BloodHuntVotesForDiablerist(..)
            | E::BloodHuntVotesForAnarchs(..)
            | E::BloodHuntFavorOnlyClans(..) => (Family::Marker, false, None),
            // Read as the combat begins (Abuse of Power, Pillars Fall), as the
            // action is declared (Fiendish Tongue), as the bleed lands
            // (Enthrall), by `frenzy_on`, and as the action succeeds.
            E::CryptForBloodIfBleedSuccessful(..)
            | E::SectInterceptThisAction(..)
            | E::OpposingBurnsPoolIfOneReadyAfterCombat(..)
            | E::PutOnActorIfOpposingNotReadyAfterCombat
            | E::OpposingMayEndBeforeRangeTakingCard
            | E::TargetLocksReadyUnlocked
            | E::PinnedWhileBearerReady
            | E::PinnedAlways
            | E::BurnedSendsBearerToTorpor
            | E::BurnedLocksBearer
            | E::BurnedChosenBurnsBlood(..)
            | E::RemoveThisCardOnResolution
            | E::BurnedDamagesBearer { .. }
            | E::IncomingCopyBurns
            | E::ControllerGivesCard
            | E::ClanBlocksItsBurn(..)
            | E::ImmuneNonAggravated
            | E::ConvictionCost(..)
            | E::Frenzy
            | E::DeclaredActionLayer(..)
            | E::NoAmmo
            | E::BlackHandChosenForContract
            | E::ClanSectChosenForContract { .. }
            | E::BurnEdgeIfBlocked
            | E::TrophyCap(..) => (Family::Marker, false, None),
            // Read when the strike resolves (`resolve_strikes`), with
            // `PutOnActorNow` (Inner Essence).
            E::AggravatedAgainstClan(..)
            | E::ImbuedStrikesPlusX
            | E::SparedByCleave
            | E::BurnAtCombatEnd
            | E::BurnAtActionEnd
            | E::BearerDamageOncePerCombat(..)
            | E::TransfersToTorporedOpponent
            | E::TorporAtWeaponDamage(..)
            | E::BurnAfterStrike
            | E::StunsAfterCombat
            | E::CountersPerDamage
            | E::AdditionalStrikeWithSource
            | E::UnpreventableStrike
            | E::BecomesOnOpponent
            | E::CostsLessBlood(..)
            | E::OutOfPlayUntilActionEnd
            | E::BurnIfDamagePrevented
            | E::MaySecondCopyFromHandOrAsh
            | E::BurnIfAllPreventedByCardsRequiring(..)
            | E::OnActingIfBlocked => (Family::Marker, false, None),
            // Done as the ability's terms were chosen (`ability_ash_apply`,
            // `ability_discards_done`).
            E::AshCardToLibraryBottom
            | E::StorePickedFromHand
            | E::StorePickedOnHost
            | E::SwapPickedWithStored => {
                (Family::Marker, false, None)
            }
            E::UnlockActingIfSuccessful(..) => (Family::Ability, false, Some(Unlocks::Acting)),
            E::TargetBurnsBloodToUnlock => (Family::Ability, false, Some(Unlocks::Target)),
            E::UnlockSelf
            | E::HostBurnBloodToUnlock
            | E::HostAsIfUnlockedForAuspex
            | E::UnlockHost => (Family::Ability, false, Some(Unlocks::Host)),
            E::EndBlockedAction
            | E::UnlockActingForActorBlood(..) => (Family::Action, false, Some(Unlocks::Acting)),
            E::Wake
            | E::UnlockForBloodIfSuccessful(..)
            | E::UnlockActorIfSuccessful
            | E::UnlockForCorruption(..)
            | E::UnlockAtEndIfBlocks => (Family::Action, false, Some(Unlocks::Actor)),
            E::UnlockBlocker => (Family::Action, false, Some(Unlocks::Blocker)),
            E::UnlockDieRoll(..) => (Family::Action, false, Some(Unlocks::Host)),
            E::UnlockPicksIfSuccessful(..) => (Family::Action, false, Some(Unlocks::Picks)),
            E::WakeTarget
            | E::UnlockAndControlTargetUntilEndOfTurn => (Family::Action, false, Some(Unlocks::Target)),
            E::LockHeldToUnlock(..)
            | E::UnlockForBloodThisCombat(..) => (Family::Combat, false, Some(Unlocks::Actor)),
            E::UnlockRecruiterOnFirst => (Family::Entry, false, Some(Unlocks::Acting)),
            E::RemembersRecruiter => (Family::Entry, false, None),
            E::RecruiterUnlocksAtEndOfTurn => (Family::Entry, false, Some(Unlocks::Actor)),
            E::EquipActionUnlocksEndOfTurn | E::EquipActionUnlocksAtDiscard => {
                (Family::Marker, false, Some(Unlocks::Acting))
            }
            E::DiscardUnlockIfBleedSuccessful { .. } => (Family::Marker, false, Some(Unlocks::Actor)),
            E::TrophyBlood(..) => (Family::Marker, false, Some(Unlocks::Target)),
            E::UnlockActorIfClanCapacity { .. } => (Family::Play, false, Some(Unlocks::Actor)),
            E::ChooseActorAndPicksUnlock => (Family::Play, false, Some(Unlocks::ActorAndPicks)),
            E::MayUnlock { .. } | E::HostMayUnlockForBlood(_) => {
                (Family::Rider, false, Some(Unlocks::Host))
            }
            E::UnlockTargetHostAtDiscard => (Family::Play, false, Some(Unlocks::Target)),
            E::UnlockTargetAtDiscard => (Family::Play, false, Some(Unlocks::Target)),
            E::RemoveAshPick
            | E::EatAshPick
            | E::AshEquipmentToActor
            | E::TargetSeatBurnsPool(..)
            | E::TargetSeatYieldsContestedVampire
            | E::DrawThenHandToTop(..)
            | E::SpareNamedAtInfluence(..)
            | E::EnslaveTargetToActingClan
            | E::LockTargets
            | E::ActorBloodToTargetX
            | E::BurnActorRetainers
            | E::EachOtherMayDraw(..)
            | E::DrawAfterOthers { .. }
            | E::StoreOneFromHand(..) => (Family::Play, false, None),
            // Read by the plays from a store (`virtual_hand`).
            E::VampiresPlayStoredAsIf { .. } => (Family::Marker, false, None),
            E::TakeControlOfTargetUntilNextActionEnd { .. } => (Family::Shared, false, None),
            // Read as the bleed resolves (`succeed`).
            E::LockMinionOfPrey => (Family::Marker, false, None),
            // After the card's hunt, `succeed`.
            E::PutOnActorIfHuntSuccessful => (Family::Success, false, None),
            E::UnlockActorIfHuntSuccessful => (Family::Success, false, Some(Unlocks::Actor)),
            E::HostBloodToCapacity => (Family::Rider, false, None),
            E::HostControllerBurnsLibraryTop(..) | E::HostControllerBurnsPool(..) => {
                (Family::Rider, false, None)
            }
            // Read by the influence-phase dues and the uncontrolled region's
            // moves.
            E::BurnAtInfluence | E::BurnsLeavingUncontrolled => (Family::Marker, false, None),
            E::UnlockActing => (Family::Shared, false, Some(Unlocks::Acting)),
            E::UnlockActor
            | E::UnlockActorAtDiscard
            | E::IfActingUnlockAndFill => (Family::Shared, false, Some(Unlocks::Actor)),
            E::UnlockChosen => (Family::Shared, false, Some(Unlocks::Picks)),
            E::UnlockTarget => (Family::Shared, false, Some(Unlocks::Target)),
            E::UnlockAtEndIfReady => (Family::Success, false, Some(Unlocks::Acting)),
            E::ReorderTop { unlock: true, .. } => (Family::Success, false, Some(Unlocks::Actor)),
            E::MethuselahVotesPerReadyClan { .. }
            | E::CountersToTargetBloodFed { .. }
            | E::AddCounterBelow(..) => (Family::Ability, false, None),
            E::BurnPreyLibraryTop(..) => (Family::Shared, false, None),
            E::TargetBurnsBloodUpTo(..) => (Family::Success, false, None),
            E::TargetClanAndSect { .. }
            | E::GainPoolIfTargetScarcePaid { .. }
            | E::FetchHeldOntoTarget(..)
            | E::FrenzyStrikesEachRound { .. } => (Family::Play, false, None),
            E::ReduceBleedForPoolX { .. }
            | E::ReduceBleedPerActingHandCard(..)
            | E::DiscardUpToIfSuccessful(..) => (Family::Action, false, None),
            E::HandSizeThisAction(..) => (Family::Shared, false, None),
            E::FightsBlockerAsAlly { .. } => (Family::Play, false, None),
            E::RemoveBurningFromGame { .. } => (Family::Play, false, None),
            E::MoveChosenBloodX => (Family::Ability, false, None),
            E::StoreActionCardOnActor | E::EquipActionWeaponNow | E::ActsAsMortalAlly => {
                (Family::Action, false, None)
            }
            E::TallyBloodBySide { .. }
            | E::DoubleActingVotes
            | E::FavorAuction { .. }
            | E::PutInPlayIfNarrowPass(..) => {
                (Family::Vote, false, None)
            }
            E::CannotBlockThisAction { .. }
            | E::ActingRangeEachRound(..)
            | E::BlockFails
            | E::LockFailedBlockerIfSuccessful
            | E::AllMinionsThisAction { .. }
            | E::ActingVotesThisAction(..)
            | E::YoungerBlockerTollOrFails(..)
            | E::SeatCounterOnLastOpponent { .. } => (Family::Action, false, None),
            E::HandOffAction => (Family::Play, false, None),
            E::JoinAsSecond => (Family::Combat, false, None),
            E::OwnReadyOfClanBloodToUncontrolledTarget(..) | E::DiscardOwnHandReplaced => {
                (Family::Play, false, None)
            }
            E::HostHuntingGroundBlood(..) => (Family::Rider, false, None),
            E::SearchEmploy { .. } => (Family::Shared, false, None),
            E::BurnOwnLocationsForPool
            | E::BurnOwnLibraryTopBurnSelfIf(..)
            | E::TargetBloodToReadyOfClan { .. } => (Family::Ability, false, None),
            E::GuessChosenForPool(..) => (Family::Rider, false, None),
            E::TargetRoundStrikeOnce(..) | E::ChooseInPlayCopyOfTarget => {
                (Family::Play, false, None)
            }
            E::CountersWhenAwarded(..) | E::AwardBecomesVampire { .. } => {
                (Family::Marker, false, None)
            }
            E::TargetLosesHuntBlood | E::TargetToControllersUncontrolled => {
                (Family::Play, false, None)
            }
            E::MayLockForDisciplineSearch { .. } => (Family::Rider, false, None),
            E::AbstainPicks
            | E::CoercePicks
            | E::LockVampiresAsTheyVote { .. }
            | E::ActingBloodToActorIfReferendumFails { .. }
            | E::CallerBurnsPoolIfPasses(..)
            | E::TallyPenaltyFavorOthers(..)
            | E::LockTargetAtEndIfReferendumPasses => (Family::Vote, false, None),
            E::BledDiscardsFromLibraryTop { .. } => (Family::Shared, false, None),
            E::PlayedCardToHandIfSuccessful => (Family::Action, false, None),
            E::LockOwnCopies => (Family::Rider, false, None),
            E::HostChosenLevelUntilUnlock => (Family::Ability, false, None),
            E::StoreOneFromHandPaid(..) => (Family::Play, false, None),
            E::BearerUsesStoredAsIf { .. } => (Family::Marker, false, None),
            E::ShuffleLibraryTop(..) => (Family::Ability, false, None),
            E::ReadyOfClanBurnBlood { .. }
            | E::PreyReadyTitledBurnBlood { .. } => (Family::Rider, false, None),
            E::GainPoolTargetCardCost => (Family::Ability, false, None),
            E::SearchPutInPlayPaid(..) => (Family::Success, false, None),
            E::UnlockControlledInfernal
            | E::AttemptingInterceptX
            | E::AddCountersPerX(..)
            | E::DamageActingNowPerCounter => (Family::Ability, false, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::defs::DEFS;
    use super::super::vampires::VAMPIRES;
    use super::super::ModeDef;
    use super::*;
    use crate::decision::ActionKind;

    /// A position of a definition holding effects, and the interpreter
    /// running them there.
    #[derive(Clone, Copy, Debug)]
    enum At {
        /// A card's mode: `apply_card_effect`, behind an ally's entry for
        /// the effects it resolves first.
        Mode,
        /// An action card's mode: behind the action's success too.
        ActionMode,
        /// An in-play ability: `resolve_ability`.
        Ability,
        /// An ability declaring an action of this kind: its effects resolve
        /// as the action succeeds (`succeed`), read at its declaration.
        Granted(ActionKind),
        /// A rider: the loop firing its hook (`printed`: vampire text vs card).
        Rider(super::super::Hook, bool),
        /// `If`'s bonus, read live for the rest of the action.
        If,
        /// `IfBleedSuccessful`'s body (`bleed_successful_effects`).
        BleedSuccessful,
    }

    fn allowed(at: At, f: Family) -> bool {
        use Family::*;
        match at {
            At::Mode => matches!(f, Play | Shared | Action | Combat | Vote | Entry | Marker),
            At::ActionMode => allowed(At::Mode, f) || f == Success,
            At::Ability => matches!(f, Shared | Ability | Action | Combat | Vote | Marker),
            At::Granted(_) => unreachable!("read by `granted_resolves`"),
            At::Rider(..) => !matches!(f, Play | Combat | Vote | Success | Entry),
            At::If => f == Action,
            At::BleedSuccessful => matches!(f, Shared | Success),
        }
    }

    /// Effects handled by `Engine::apply_rider_effect` for any card hook that
    /// delegates to it.
    fn shared_card_rider_effect(e: Effect) -> bool {
        use Effect as E;
        matches!(
            e,
            E::HostMayUnlockForBlood(_)
                | E::BurnSelf
                | E::HostBurnsBloodOrBurnSelf { .. }
                | E::ClearChosen
                | E::ChosenGainsHostVotes
                | E::AddCounter(_)
                | E::ClearCounters
                | E::RemoveCounter(_)
                | E::BurnSelfWithoutCounters
                | E::RemoveSelfWithoutCounters
                | E::BurnSelfWithoutStored
                | E::LockSelf
                | E::AddHostBlood(_)
                | E::DrawThenDiscardDown(_)
        )
    }

    /// Exhaustive `(Hook, printed, Effect)` check: every hook variant names the
    /// effects its dispatch site handles (and whether card riders fall through
    /// to `apply_rider_effect`), so a new `Hook` does not compile until
    /// classified and an unhandled `(Hook, Effect)` fails here instead of
    /// panicking in a game.
    fn rider_resolves(hook: super::super::Hook, printed: bool, e: Effect) -> bool {
        use super::super::Hook as H;
        use Effect as E;
        let shared = !printed && shared_card_rider_effect(e);
        match (hook, printed) {
            (H::ActionAnnouncedAtTarget, true) => matches!(e, E::CoinFlipActionFails { .. }),
            (H::ActionAnnouncedAtTarget, false) => false,
            (H::ActionEnds, false) => shared,
            (H::ActionEnds, true) => false,
            (H::AllyOrRetainerEntersPlay(_), true) => matches!(e, E::MayAddHostBlood(_)),
            (H::AllyOrRetainerEntersPlay(_), false) => false,
            (H::AnyReferendumFailed, true) => matches!(e, E::PreyBurnsPool(_)),
            (H::AnyReferendumFailed, false) => false,
            (H::AnyReferendumPassed, false) => shared || matches!(e, E::HostBurnBlood(_)),
            (H::AnyReferendumPassed, true) => false,
            (H::BearerBurned, false) => matches!(
                e,
                E::BecomesRetainerOnBy { .. }
                    | E::CountersToVanquisher { .. }
                    | E::MayMoveOffBurnedBearer
                    | E::SoulGemDraw
            ),
            (H::BearerBurned, true) => false,
            (H::BearerVotedAgainstFailed, false) => matches!(e, E::AddHostBlood(_)),
            (H::BearerVotedAgainstFailed, true) => false,
            (H::BledSuccessfully, true) => matches!(e, E::ActingBurnsBloodOrLife(_)),
            (H::BledSuccessfully, false) => false,
            (H::ByEntersCombat, false) => shared,
            (H::ByEntersCombat, true) => false,
            (H::ByLeavesReady, false) => shared,
            (H::ByLeavesReady, true) => false,
            (H::ChosenMinionBlocked, false) => shared,
            (H::ChosenMinionBlocked, true) => false,
            (H::ClanActionSuccessful(_), false) => shared,
            (H::ClanActionSuccessful(_), true) => false,
            (H::CombatOpponentBurned, false) => matches!(e, E::MayAddHostBlood(_)),
            (H::CombatOpponentBurned, true) => matches!(e, E::HostCounter(..)),
            (H::CombatOpponentEvades, false) => matches!(e, E::AddHostBlood(_)),
            (H::CombatOpponentEvades, true) => false,
            (H::CombatOpponentLeftReady, false) => matches!(e, E::AddHostBlood(_)),
            (H::CombatOpponentLeftReady, true) => matches!(
                e,
                E::MayGainPool(_) | E::MayHandSizeOncePerTurn(_) | E::TheirControllerBurnsPool(_)
            ),
            (H::CombatOpponentOfAnarchLeft, false) => {
                matches!(e, E::AnarchControllerMayBloodToUncontrolled(_))
            }
            (H::CombatOpponentOfAnarchLeft, true) => false,
            (H::CombatOpponentOfOwnClanLeft(_), false) => shared,
            (H::CombatOpponentOfOwnClanLeft(_), true) => false,
            (H::ContractHostLeaves, false) => matches!(e, E::GainPool(_)),
            (H::ContractHostLeaves, true) => false,
            (H::CorruptionBurnedInAction, false) => matches!(e, E::PreyBurnsPool(_)),
            (H::CorruptionBurnedInAction, true) => false,
            (H::DiscardPhase, false) => {
                shared
                    || matches!(
                        e,
                        E::DamageUnbledThisTurn { .. }
                            | E::OtherReadyMinionDamaged(_)
                            | E::PassesToSect(_)
                            | E::PredatorTakesControl
                            | E::TorporMassacre
                    )
            }
            (H::DiscardPhase, true) => matches!(
                e,
                E::LockActor
                    | E::OtherVampireBloodOrPool { .. }
                    | E::PreyBelowCapacityVampireAndHostGainBlood(_)
            ),
            (H::EndOfTurn, false) => shared,
            (H::EndOfTurn, true) => false,
            (H::EntersPlay, true) => matches!(
                e,
                E::BindLocationOnEntry
                    | E::BurnPool(_)
                    | E::BurnsBloodOrIsBurnedOnEntry(_)
                    | E::BuyTitleOnEntry(_)
                    | E::ChooseCircleOnEntry
                    | E::CryptSearchOnEntry { .. }
                    | E::DisciplineMastersOnEntry(_)
                    | E::DistributeToUncontrolled { .. }
                    | E::DrawCryptOnEntry
                    | E::EquipFromHandOnEntry(..)
                    | E::GainPool(_)
                    | E::NoEntryConviction
                    | E::SearchLibraryOnEntry { .. }
                    | E::SearchPowerOnEntry(..)
                    | E::ToPredatorUntilYourUnlock
            ),
            (H::EntersPlay, false) => false,
            (H::GainsEdgeAnew, false) => {
                matches!(e, E::ControllerGivesCard | E::MayAddCounter)
            }
            (H::GainsEdgeAnew, true) => false,
            (H::GehennaPlayed, false) => shared,
            (H::GehennaPlayed, true) => matches!(
                e,
                E::GainEdge
                    | E::GehennaPlayerBurnsPool(_)
                    | E::HostBurnBlood(_)
                    | E::MayGainPool(_)
                    | E::MayUnlock { .. }
                    | E::PreyBurnsPool(_)
                    | E::UnlockHost
            ),
            (H::HostAboutToBleedRemembered, false) => {
                matches!(e, E::BleedMod { .. } | E::BurnSelf)
            }
            (H::HostAboutToBleedRemembered, true) => false,
            (H::HostActionAnnounced, false) => matches!(e, E::CoinFlipActionFails { .. }),
            (H::HostActionAnnounced, true) => false,
            (H::HostActionSuccessful | H::HostDirectedActionSuccessful, false) => shared,
            (H::HostActionSuccessful | H::HostDirectedActionSuccessful, true) => false,
            (H::HostAnnouncesAction, false) => {
                shared || matches!(e, E::DamageHost(_) | E::HostBloodToBy(_))
            }
            (H::HostAnnouncesAction, true) => false,
            (H::HostAttemptsBlock, true) => matches!(
                e,
                E::ActingNoCombatCardsRequiring(_) | E::ActingNoModifiersRequiring(_)
            ),
            (H::HostAttemptsBlock, false) => false,
            (H::HostBecomesTitled(_), true) => matches!(e, E::PreyReadyTitledBurnBlood { .. }),
            (H::HostBecomesTitled(_), false) => false,
            (H::HostBlocked, false) => matches!(
                e,
                E::BlockerBurnsBlood { .. }
                    | E::BlockerControllerBurnsPool(_)
                    | E::BurnSelf
                    | E::BurnSelfIfControllerBlocks
                    | E::FramesBlocker
                    | E::HostBurnBlood(_)
                    | E::HostControllerBurnsPool(_)
            ),
            (H::HostBlocked, true) => matches!(
                e,
                E::BlockerBurnsBlood { .. }
                    | E::BlockerControllerBurnsPool(_)
                    | E::EnvironmentalDamageBeforeRange(_)
                    | E::HostBurnBlood(_)
                    | E::PreyAshToLibraryTop
                    | E::SkipNextUnlock
            ),
            (H::HostBlocks, false) => matches!(
                e,
                E::ActingBurnsBloodOrLife(_)
                    | E::AddHostBlood(_)
                    | E::BlockedCombatRider(_)
                    | E::BurnSelf
            ),
            (H::HostBlocks, true) => matches!(e, E::AddHostBlood(_)),
            (H::HostBurnedOrToTorpor, false) => shared,
            (H::HostBurnedOrToTorpor, true) => false,
            (H::HostCombatEnded, false) => shared,
            (H::HostCombatEnded, true) => false,
            (H::HostEntersCombat, false) => shared || matches!(e, E::BurnHostMinion),
            (H::HostEntersCombat, true) => {
                matches!(e, E::DiscardAtRandom(_) | E::DrawThenDiscardDown(_))
            }
            (H::HostGainsTitle(_), true) => matches!(e, E::ReadyOfClanBurnBlood { .. }),
            (H::HostGainsTitle(_), false) => false,
            (H::HostIncapacitated | H::HostLeavesTorpor, false) => shared,
            (H::HostIncapacitated | H::HostLeavesTorpor, true) => false,
            (H::HostLeftReady, true) => {
                matches!(e, E::BurnAllPox | E::DiscardAtRandom(_) | E::DiscardHand)
            }
            (H::HostLeftReady, false) => false,
            (H::HostPlaysCard, false) => shared,
            (H::HostPlaysCard, true) => matches!(e, E::RevealTopCancels { .. }),
            (H::HostRecruitsOrEmploys, true) => matches!(e, E::MayUnlock { .. }),
            (H::HostRecruitsOrEmploys, false) => false,
            (H::HostRescuesYours, false) => shared,
            (H::HostRescuesYours, true) => false,
            (H::HostToTorpor, false) => {
                shared
                    || matches!(
                        e,
                        E::CountersToVanquisher { .. } | E::TheirControllerBurnsPool(_)
                    )
            }
            (H::HostToTorpor, true) => matches!(
                e,
                E::DiscardAtRandom(_)
                    | E::EachMethuselahBurnsPool(_)
                    | E::TheirControllerBurnsPool(_)
            ),
            (H::InvestmentPlayed, false) => shared,
            (H::InvestmentPlayed, true) => matches!(e, E::AddCounter(_)),
            (H::LabelEntersPlay(_), false) => shared,
            (H::LabelEntersPlay(_), true) => false,
            (H::MasterDisciplineOnHostByMpa, true) => matches!(e, E::AddHostBlood(_)),
            (H::MasterDisciplineOnHostByMpa, false) => false,
            (H::MasterLocationEntersPlay, true) => matches!(e, E::UnlockHost),
            (H::MasterLocationEntersPlay, false) => false,
            (H::MasterPhaseEnd, false) => {
                shared || matches!(e, E::HeldVampireToReadyAtCapacity | E::HostBurnBlood(_))
            }
            (H::MasterPhaseEnd, true) => false,
            (H::MasterPhaseStart, false) => matches!(
                e,
                E::AddHostBlood(_)
                    | E::BurnSelf
                    | E::HostBurnsBloodOrIsBurned(_)
                    | E::LockOldestOfClan(_)
            ),
            (H::MasterPhaseStart, true) => {
                matches!(
                    e,
                    E::DiscardOfElseLockHost(_) | E::NamedOntoHostElseDamage { .. }
                )
            }
            (H::MethuselahLosesEdge, true) => {
                matches!(e, E::PeekEdgeLoserHand | E::UnlockHost)
            }
            (H::MethuselahLosesEdge, false) => false,
            (H::MinionBurned, false) => matches!(e, E::MayLockForDisciplineSearch { .. }),
            (H::MinionBurned, true) => false,
            (H::MinionPhaseEnd, false) => shared,
            (H::MinionPhaseEnd, true) => matches!(
                e,
                E::BurnHostCryptTopOut | E::HostBurnBlood(_) | E::LockHost
            ),
            (H::MinionPhaseStart, false) => shared,
            (H::MinionPhaseStart, true) => false,
            (H::NeighborVampireBurned, true) => matches!(e, E::AddHostBlood(_)),
            (H::NeighborVampireBurned, false) => false,
            (H::NonAnarchVampireActs, false) => shared,
            (H::NonAnarchVampireActs, true) => false,
            (H::OwnAnarchArrives, false) => shared,
            (H::OwnAnarchArrives, true) => false,
            (H::OwnAnarchCombatEnded, false) => matches!(e, E::MayBurnForNewCombat),
            (H::OwnAnarchCombatEnded, true) => false,
            (H::OwnBleedEnds, false) => matches!(e, E::BleedOutcomeCounters),
            (H::OwnBleedEnds, true) => false,
            (H::OwnBleedSuccessful, false) => matches!(
                e,
                E::BearerBloodIfBledPrey(_) | E::CountersFromOwnBleed(..) | E::PeekBledHandIfBearer
            ),
            (H::OwnBleedSuccessful, true) => matches!(
                e,
                E::DamageBledAnarchs(_)
                    | E::GainPool(_)
                    | E::HandSizeUntilDiscard(_)
                    | E::PeekBledHandIfBearer
                    | E::SkipNextUnlock
                    | E::TargetSeatDiscardsAtRandom(_)
                    | E::TransfersThisTurn(_)
            ),
            (H::OwnClanCombatEnded, true) => matches!(e, E::MayJoinCombat(..)),
            (H::OwnClanCombatEnded, false) => false,
            (H::OwnNonCamarillaSendsToTorpor, false) => matches!(e, E::MayLockForTorture),
            (H::OwnNonCamarillaSendsToTorpor, true) => false,
            (H::OwnReferendumFailed, false) => matches!(e, E::BurnSelf | E::GoToTorpor),
            (H::OwnReferendumFailed, true) => matches!(e, E::GoToTorpor | E::StunHost),
            (H::OwnReferendumPassed, false) => matches!(e, E::AddCounter(_)),
            (H::OwnReferendumPassed, true) => matches!(e, E::HandSizeUntilUnlock(_)),
            (H::OwnReferendumPassedAfterEffects, false) => matches!(e, E::AddHostBlood(_)),
            (H::OwnReferendumPassedAfterEffects, true) => false,
            (H::OwnVampireBlocked, false) => matches!(e, E::BurnActingMinion | E::BurnSelf),
            (H::OwnVampireBlocked, true) => false,
            (H::OwnVampireBurned, false) => matches!(e, E::CryptVampireToReady { .. }),
            (H::OwnVampireBurned, true) => false,
            (H::OwnVampireEntersInInfluence, false) => {
                matches!(e, E::AddCounterForEnteringClan(_))
            }
            (H::OwnVampireEntersInInfluence, true) => false,
            (H::OwnVampireInfluenced, false) => matches!(e, E::MayMakeAnarchForCounter),
            (H::OwnVampireInfluenced, true) => false,
            (H::OwnZombieBurned, false) => matches!(e, E::MayAddCounter),
            (H::OwnZombieBurned, true) => false,
            (H::PoliticalReferendumPassed, true) => {
                matches!(e, E::HostBurnBlood(_) | E::PreyBurnsPool(_))
            }
            (H::PoliticalReferendumPassed, false) => false,
            (H::PreyGainsPoolInMasterPhase, false) => matches!(e, E::MayGainPool(_)),
            (H::PreyGainsPoolInMasterPhase, true) => false,
            (H::PreyLosesPool, false) => shared,
            (H::PreyLosesPool, true) => false,
            (H::PreyOusted, false) => matches!(e, E::BurnSelf | E::GainPool(_)),
            (H::PreyOusted, true) => false,
            (H::ReadyMinionBurnedOrTorpor, false) => matches!(
                e,
                E::ControllerGainsPoolIfPrey(_)
                    | E::HostageOnTorpor(..)
                    | E::TheirControllerBurnsPool(_)
            ),
            (H::ReadyMinionBurnedOrTorpor, true) => false,
            (H::SelfBurned, false) => matches!(e, E::ShuffleSourceIntoLibrary),
            (H::SelfBurned, true) => false,
            (H::SuccessfulHunt, false) => matches!(e, E::BurnSelf),
            (H::SuccessfulHunt, true) => matches!(e, E::SkipNextUnlock),
            (H::UniqueMinionBurned, false) => shared,
            (H::UniqueMinionBurned, true) => false,
            (H::UnlockPhase | H::UnlockPhaseEnd, false) => {
                shared
                    || matches!(
                        e,
                        E::ActiveBurnsPoolFixedX
                            | E::ActiveChoosesVampireDamaged(_)
                            | E::ActiveClanBurnsBloodElseLocked { .. }
                            | E::AnarchMayHealHost
                            | E::AnarchsBloodOrCamarillaAlliesBurn
                            | E::AtCountersBurnAndGain { .. }
                            | E::BurnBodyIfExcessCreated { .. }
                            | E::BurnHostUnlessUnlockPaid
                            | E::BurnOfCrowdedClan
                            | E::BurnPool(_)
                            | E::BurnPoolPerCounter
                            | E::BurnPoolPerGehennaOrSelf
                            | E::BurnPoolPerHuntingGround
                            | E::BurnPoolTowardBurnSelf { .. }
                            | E::BurnPoolUnlessBurnVampire { .. }
                            | E::BurnSelfAtCounters(_)
                            | E::BurnSelfIfActiveControlsReadyCapacityOrTitled(_)
                            | E::BurnSelfUnlessPool(_)
                            | E::ByBurnsBloodOrThisBurns(_)
                            | E::ChooseCardDiscipline(..)
                            | E::ControllerChoosesMinionDamaged(_)
                            | E::ControllerChoosesVampireGainsBlood(_)
                            | E::CounterToPool
                            | E::CountersToChosenAsBlood
                            | E::DamageHost(_)
                            | E::DiscardOfElseLockHost(_)
                            | E::GuessChosenForPool(_)
                            | E::HandSeenByReadyClanControllers(..)
                            | E::HostBloodToCapacity
                            | E::HostBurnBlood(_)
                            | E::HostBurnsBloodOrBurnedThenMoves(_)
                            | E::HostBurnsBloodOrIsBurned(_)
                            | E::HostBurnsBloodOrLifeElseTorpor(_)
                            | E::HostBurnsBloodOrThisBurns(_)
                            | E::HostControllerBurnsLibraryTop(_)
                            | E::HostDamagesOwnReadyVampire(_)
                            | E::HostGoesToTorpor
                            | E::HostHuntingGroundBlood(..)
                            | E::LockChosen
                            | E::LockOrBurnPool(_)
                            | E::LockOwnCopies
                            | E::LockUnlessDiscard
                            | E::MoveToYoungerLockedUnlessUnlockPaid
                            | E::PoolOrAshCardsPerCounter
                            | E::PoolOrBloodPerCounter
                            | E::PoolOrRandomCardsPerCounter
                            | E::PoolToCounter(_)
                            | E::PredatorTakesControl
                            | E::PreyBurnsPool(_)
                            | E::PreyBurnsPoolPerTorpor
                            | E::PreyPoolToController(_)
                            | E::Purge { .. }
                            | E::RetainerDwindlesElseFeeds
                            | E::TortureBurnPool(_)
                            | E::UnlockBurnPoolUnlessReady { .. }
                    )
            }
            (H::UnlockPhase, true) => matches!(
                e,
                E::AddHostBlood(_)
                    | E::BloodByPoolParity { .. }
                    | E::BurnHostVampire
                    | E::BurnOneHeld(_)
                    | E::BurnPool(_)
                    | E::BurnPoolOrNoTransfers(_)
                    | E::ChooseBlockMark
                    | E::HostBurnsConviction(..)
                    | E::HostCounter(..)
                    | E::OtherReadyImbuedDamaged(_)
                    | E::OtherReadyMinionDamaged(_)
                    | E::OtherReadyVampireDamaged(_)
                    | E::PoxDamage(..)
                    | E::PreyBurnsLibraryTopHostGainsIf { .. }
                    | E::PreyChoosesMinionDamaged(_)
                    | E::PreyPaysOrBurnsLocations(_)
                    | E::UnlockDieRoll(..)
            ),
            (H::UnlockPhaseEnd, true) => false,
            (H::VampireBlocked, false) => matches!(e, E::BurnActingMinion | E::ClearCounters),
            (H::VampireBlocked, true) => false,
            (H::VampireHuntsSuccessfully, false) => matches!(e, E::HunterBloodToCounters { .. }),
            (H::VampireHuntsSuccessfully, true) => matches!(e, E::MarkHunterForHost),
            (H::WouldDraw, false) => shared,
            (H::WouldDraw, true) => false,
            (H::WouldReplace, false) => shared,
            (H::WouldReplace, true) => false,
        }
    }

    /// What resolves an effect of a granted action of `kind`: for
    /// `ActionKind::Ability`, the resolver's own dispatch (`Effect::granted`);
    /// for another kind, the effects its resolver, its stealth or its
    /// declaration read by name (`succeed`'s arm of the kind,
    /// `ActionCtx::stealth`, `bleed_amount`, `granted_cost`, `use_ability`).
    fn granted_resolves(kind: ActionKind, e: Effect) -> bool {
        use ActionKind as K;
        use Effect as E;
        if kind == K::Ability {
            return e.granted().is_some();
        }
        let declared = matches!(
            e,
            E::DeclareAction(_)
                | E::AddStealth(_)
                | E::MandatoryAction
                | E::LockSelf
                | E::StealthForClan { .. }
                | E::StealthForSect { .. }
                | E::StealthForTitled(_)
        );
        declared
            || match kind {
                K::Bleed => matches!(
                    e,
                    E::BleedMod { .. }
                        | E::BleedIfTargetHasNoReadyUnlocked(_)
                        | E::NoOtherEquipmentBleed
                        | E::BurnSourceOnResolution
                        | E::PayBlood(_)
                        | E::PayBloodPerCounter
                ),
                K::BurnCard => matches!(
                    e,
                    E::BurnSource
                        | E::BurnSelfAtCounters(_)
                        | E::AddCounter(_)
                        | E::ShuffleSourceIntoLibrary
                        | E::ActingVampireTakesDamage(_)
                        | E::ActingMinionTakesDamage(_)
                        | E::LockHostSkipNextUnlock(_)
                        | E::PayBlood(_)
                        | E::PayBloodPerCounter
                        | E::PayPool(_)
                        | E::BurnEdge
                        | E::UnlockActor
                        | E::ActorLasting(..)
                        | E::BurnedCardHostLosesBloodOrLife(_)
                ),
                K::EquipFound => {
                    matches!(
                        e,
                        E::EquipFirstFound { .. } | E::EquipStored(..) | E::EquipFromAnyAsh
                    )
                }
                K::Political => matches!(
                    e,
                    E::CallReferendum(_) | E::TorporIfReferendumFails | E::PayPool(_)
                ),
                _ => false,
            }
    }

    fn declared(m: &ModeDef) -> Option<ActionKind> {
        m.effects.iter().find_map(|e| match e {
            Effect::DeclareAction(k) => Some(*k),
            _ => None,
        })
    }

    #[derive(Default)]
    struct Walk {
        failures: Vec<String>,
        checked: usize,
    }

    impl Walk {
        fn effects(&mut self, name: &str, at: At, effects: &[Effect]) {
            for &e in effects {
                self.checked += 1;
                let sits = match at {
                    At::Granted(kind) => granted_resolves(kind, e),
                    At::Rider(hook, printed) => {
                        allowed(at, e.family()) && rider_resolves(hook, printed, e)
                    }
                    at => allowed(at, e.family()),
                };
                if !sits {
                    self.failures
                        .push(format!("{name}: {e:?} ({:?}) in {at:?}", e.family()));
                }
                match e {
                    // The bonuses `apply_card_effect`'s `If` arm reads.
                    Effect::If { then, .. } => {
                        if !matches!(
                            then,
                            Effect::BleedMod { .. }
                                | Effect::AddIntercept(_)
                                | Effect::ReduceBleed(_)
                                | Effect::AddStealth(_)
                        ) {
                            self.failures
                                .push(format!("{name}: {then:?} not a live conditional bonus"));
                        }
                        self.effects(name, At::If, std::slice::from_ref(then));
                    }
                    Effect::IfBleedSuccessful(body) => {
                        self.effects(name, At::BleedSuccessful, body)
                    }
                    _ => {}
                }
            }
        }

        fn mode(&mut self, name: &str, m: &ModeDef) {
            let at = if declared(m).is_some() {
                At::ActionMode
            } else {
                At::Mode
            };
            self.effects(name, at, m.effects);
        }

        fn ability(&mut self, name: &str, a: &ModeDef) {
            let at = declared(a).map_or(At::Ability, At::Granted);
            self.effects(name, at, a.effects);
        }
    }

    // Resilient Mind skips a card's effects on its vampire by
    // `acts_on_target`: every effect of a vampire-targeting mode it can
    // answer (rules-qa 126.157) is on that list or acts elsewhere.
    #[test]
    fn resilient_mind_reaches_every_effect_on_its_vampire() {
        use crate::cards::{discipline_key, Requirement, TargetKind};
        use crate::library::{CardType as T, LIBRARY};
        let elsewhere = |e: Effect| {
            matches!(
                e,
                Effect::DeclareAction(_)
                    | Effect::AddStealth(_)
                    | Effect::BleedMod { .. }
                    | Effect::RescueAction
                    | Effect::UnlockActor
                    | Effect::ActorLasting(..)
                    // On the card, which a skipped `PutOnTarget` leaves out
                    // of play.
                    | Effect::PutInPlay
                    | Effect::Layer(_)
                    | Effect::EnterWithCounters(_)
                    | Effect::StillYours
                    | Effect::BurnedLocksBearer
                    | Effect::BurnedChosenBurnsBlood(_)
                    | Effect::BecomesAllyIfTargetBurned(_)
                    // Its clanmates and its controller (Dismemberment of
                    // Osiris).
                    | Effect::ReadyOfTargetClanBurnBlood(_)
                    | Effect::TargetControllerBurnsPool(_)
            )
        };
        let mut missing = Vec::new();
        for d in DEFS.iter() {
            let id = LIBRARY.iter().position(|c| c.name == d.name).unwrap() as u16;
            if !LIBRARY[id as usize].types.iter().any(|t| {
                matches!(
                    t,
                    T::Action
                        | T::PoliticalAction
                        | T::Ally
                        | T::Equipment
                        | T::Retainer
                        | T::Combat
                )
            }) {
                continue;
            }
            for (i, m) in d.modes.iter().enumerate() {
                let answered = crate::plays::played_disciplines(id, i as u8)
                    .iter()
                    .any(|t| ["dem", "dom", "obe", "ser"].contains(&discipline_key(t)));
                let on_vampire = m.target.is_some_and(|t| {
                    t.kind == TargetKind::Minion
                        && !t.filter.iter().any(|r| {
                            matches!(
                                r,
                                Requirement::TargetAlly | Requirement::TargetAllyWouldBurn
                            )
                        })
                });
                if !answered || !on_vampire {
                    continue;
                }
                for &e in m.effects {
                    let inner = match e {
                        Effect::IfBleedSuccessful(then) => then,
                        _ => std::slice::from_ref(&e),
                    };
                    for &e in inner {
                        if !e.acts_on_target() && !elsewhere(e) {
                            missing.push((d.name, e));
                        }
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    // A definition's mode reads its card's text line (`library_mode`): one
    // past its lines indexes out of bounds as the card is offered.
    #[test]
    fn every_mode_maps_to_a_line_of_its_card() {
        for d in DEFS.iter() {
            let card = crate::library::LIBRARY
                .iter()
                .find(|c| c.name == d.name)
                .expect("a library card");
            let lines = card.modes.len();
            if d.lines.is_empty() {
                assert!(
                    d.modes.len() <= lines,
                    "{}: {} modes, {lines} lines",
                    d.name,
                    d.modes.len()
                );
            } else {
                assert_eq!(d.lines.len(), d.modes.len(), "{}", d.name);
                assert!(d.lines.iter().all(|&l| (l as usize) < lines), "{}", d.name);
            }
        }
    }

    // An effect where its interpreter does not resolve it would reach an
    // `unreachable!` in a game.
    #[test]
    fn every_effect_sits_where_its_family_resolves() {
        let mut w = Walk::default();
        for d in DEFS.iter() {
            for m in d.modes {
                w.mode(d.name, m);
            }
            for a in d.abilities {
                w.ability(d.name, a);
            }
            for r in d.riders {
                w.effects(d.name, At::Rider(r.hook, false), r.effects);
            }
        }
        for v in VAMPIRES.iter() {
            for a in v.abilities {
                w.ability(v.name, a);
            }
            for r in v.riders {
                w.effects(v.name, At::Rider(r.hook, true), r.effects);
            }
        }
        assert!(w.checked > 2500, "{} effects walked", w.checked);
        assert!(w.failures.is_empty(), "{}", w.failures.join("\n"));
    }

    // `resolve_ability` resolves an action effect with an action underway
    // only, and fails loudly outside one: every ability carrying one is
    // offered in an action's windows only.
    #[test]
    fn abilities_changing_the_action_are_used_in_one() {
        use super::super::Window as W;
        let in_action = |w: &W| {
            matches!(
                w,
                W::ActionAsAnnounced
                    | W::ReactionAsAnnounced
                    | W::ActionDuring
                    | W::ActionStealthIntercept
                    | W::ActionBlockAttempt
                    | W::ActionBlocked
                    | W::ActionBlocksDeclined
                    | W::ActionWouldBeSuccessful
                    | W::ReactionDuringAction
                    | W::ReactionUnlockAttempt
                    | W::ActionAfterCombat
            )
        };
        let abilities = DEFS
            .iter()
            .flat_map(|d| d.abilities.iter().map(move |a| (d.name, a)))
            .chain(
                VAMPIRES
                    .iter()
                    .flat_map(|v| v.abilities.iter().map(move |a| (v.name, a))),
            );
        let mut failures = Vec::new();
        let mut checked = 0;
        for (name, a) in abilities.filter(|(_, a)| declared(a).is_none()) {
            for e in a.effects.iter().filter(|e| e.family() == Family::Action) {
                checked += 1;
                // A wake outside an action has its own arm (Gracetius).
                let wake_out = |w: &W| *e == Effect::Wake && matches!(w, W::Wake | W::CardAsPlayed);
                if !a.windows.iter().all(|w| in_action(w) || wake_out(w)) {
                    failures.push(format!("{name}: {e:?} in {:?}", a.windows));
                }
            }
        }
        assert!(checked > 50, "{checked} action effects walked");
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    // `Side::set_strike` resets first strike: `Effect::FirstStrike` before
    // `Effect::Strike` / `Effect::CommittedStrike` in the same mode or ability
    // is silently lost (Meat Hook [POT]).
    #[test]
    fn first_strike_follows_strike() {
        let mut failures = Vec::new();
        let mut checked = 0;
        let mut check = |name: &str, effects: &[Effect]| {
            let strike_pos = effects
                .iter()
                .rposition(|e| matches!(e, Effect::Strike(_) | Effect::CommittedStrike(_)));
            let first_pos = effects.iter().position(|e| *e == Effect::FirstStrike);
            if let (Some(s), Some(f)) = (strike_pos, first_pos) {
                checked += 1;
                if f < s {
                    failures.push(format!("{name}: FirstStrike at {f} before strike at {s}"));
                }
            }
        };
        for d in DEFS.iter() {
            for m in d.modes {
                check(d.name, m.effects);
            }
            for a in d.abilities {
                check(d.name, a.effects);
            }
        }
        for v in VAMPIRES.iter() {
            for a in v.abilities {
                check(v.name, a.effects);
            }
        }
        assert!(
            checked > 0,
            "expected modes/abilities with Strike + FirstStrike"
        );
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
