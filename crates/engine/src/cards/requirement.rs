//! Play, target, host, rider, and printed requirement vocabulary.

use super::{AshPick, CardFilter, CostSource, Holding, LibraryOf, Recipient, TitleClass};
use crate::crypt::{Sect, Title};
use crate::library::CardType;

/// Legality predicates evaluated over state and context; target predicates read
/// the candidate target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Requirement {
    /// Rider: one copy per controller resolves it each turn.
    OneCopyPerTurn,
    ActorNotClan(&'static str),
    ActorNotBlackHand,
    /// Action's target Methuselah controls a ready ally.
    TargetSeatControlsReadyAlly,
    /// Action's target Methuselah controls a ready minion.
    TargetSeatControlsReadyMinion,
    /// Action's target Methuselah controls no ready vampire above n capacity.
    TargetSeatNoReadyCapacityAbove(u8),
    /// Printed: printing vampire is in torpor.
    SourceInTorpor,
    /// Printed: modified minion is controlled by source's predator.
    ActorOfSourcesPredator,
    /// Printed: modified minion is controlled by source's prey or predator.
    ActorOfSourcesPreyOrPredator,
    /// Printed: modified vampire has capacity n or less.
    ActorCapacityAtMost(u8),
    /// Printed: opponent holds an effective title in these classes.
    OpponentTitleIn(&'static [TitleClass]),
    /// Modified minion has this Discipline.
    ActorHasDiscipline(&'static str),
    ActorCanDiablerize,
    /// Actor's initial strike this round declared diablerie.
    DiablerieStrikeRound,
    CombatOpponentYounger,
    /// Actor is a unique crypt vampire, not a created one.
    ActorCryptVampire,
    DiablerizedCapacityAtLeast(u8),
    /// Post-diablerie: victim's capacity exceeded
    /// twice diablerist's before it (LSJ 20090415).
    DiablerizedAboveTwiceDiablerist,
    ActorUnmergedBase,
    /// Action targets a controlled minion of this clan.
    DirectedAtOwnClan(&'static str),
    ActingIsAlly,
    ControlsOtherUnlockedAnarch,
    HandStrikeInflicted,
    /// Candidate's action succeeded or fizzled this turn.
    TargetActedSuccessfully,
    /// Uncontrolled target has no card of this name on it.
    SlotWithout(&'static str),
    ActingBlackHand,
    ActingNotBlackHand,
    ActingNotSeraph,
    AttemptingBlackHand,
    /// Ability's host is neither acting nor attempting to block.
    HostNotInvolved,
    ActorBlackHand,
    ControlsReadyBlackHand,
    ControlsReadySeraph,
    AttemptingCapacityAtLeast(u8),
    AttemptingAllyOrYounger,
    AttemptingYoungerVampire,
    TargetCapacityAtLeast(u8),
    TargetCapacityAtMost(u8),
    SameClanAsActor,
    ActorAndTargetSect(Sect),
    OwnMinionInCombat,
    AnyAttemptNeedsIntercept,
    /// Host's opponent in the combat just ended is not ready.
    HostCombatOpponentNotReady,
    /// Host's opposing vampire in the combat just ended is not ready.
    HostCombatOpposingVampireNotReady,
    /// Normal damage from opposing strike is pending on actor's side.
    StrikeNormalDamagePending,
    /// Non-strike normal damage is pending on actor's side.
    EffectNormalDamagePending,
    ActorAllyCard(CardFilter),
    TargetAllyCard(CardFilter),
    /// Played action card would target you or yours (rules-qa 38.6, 77.12).
    PlayedActionCardTargetsYou,
    /// Played action card targets your minion or card with this label.
    PlayedActionCardAtYour(crate::library::Label),
    /// Host used at least n Disciplines playing cards this action.
    HostUsedDisciplines(u8),
    /// Action or granting card requires this clan
    /// or Discipline; empty checks clan alone.
    ActionRequiresClanOrDiscipline(&'static str, &'static str),
    /// Action requires this Discipline
    /// (`ActionCtx::requires_discipline`), printed too.
    ActionRequiresDiscipline(&'static str),
    /// Action's target Methuselah has the Edge.
    TargetSeatHasEdge,
    TargetDiscipline(&'static str),
    /// Player controls no vampire of this name and has one in crypt.
    NoVampireNamedButInCrypt(&'static str),
    /// Target is a Mithraic Mysteries member or its founder.
    TargetMithraic,
    TargetNotNamed(&'static str),
    TargetAnarch,
    /// Directed action targets your ready vampire of this clan.
    DirectedAtYourReadyClan(&'static str),
    /// Directed action targets another vampire of this sect you control.
    DirectedAtYourOtherOfSect(Sect),
    /// Printed: directed action targets your
    /// vampire of this clan, in torpor too.
    DirectedAtYourClan(&'static str),
    /// Printed: directed action targets another
    /// controlled minion, in torpor too (RTR 20080808).
    DirectedAtYourOtherMinion,
    /// Referendum terms chose your ready vampire of this clan.
    TermsChoseYourReadyClan(&'static str),
    /// Plain equip from hand, actor not yet unlocked this way this turn.
    PlainEquipFromHandOncePerTurn,
    /// Player's own action card matches `CostSource`.
    OwnActionCardCosts(CostSource),
    /// Player's action card is not put in play (bound for ash heap).
    OwnActionCardToAsh,
    /// Ability: fewer than n of controller's copies used it this phase.
    FewerCopiesUsedThisPhase(u8),
    /// No non-mandatory action has been performed this turn.
    NoOptionalActionThisTurn,
    /// An ally is in some Methuselah's ash heap (ANK 20200420-3).
    AllyInAnyAsh,
    /// A vampire, imbued, or ally card is in some ash heap (ANK 20200420-3).
    MinionInAnyAsh,
    /// At least n copies of this card's name in play, anyone's (LSJ 20090428).
    CopiesInPlayAtLeast(u8),
    /// Player's ash heap holds an ally matching one of these filters.
    AshHasAlly(&'static [CardFilter]),
    /// Unlock rider: active seat controls a
    /// non-Sect vampire, read live (ANK 20181016).
    ActiveControlsNonSect(Sect),
    TargetSectNot(Sect),
    TargetSect(Sect),
    TargetRedList,
    TargetNotBlackHand,
    /// Actor's strike uses a gun with no ammo
    /// played on it this combat (LSJ 20020425).
    StrikingWithUnloadedGun,
    /// Combatant strikes with this card's gun, no ammo used on it this combat.
    StrikingWithItsGun,
    /// Recipient controls no copy and has a matching card in ash heap
    /// (D14, rules-qa 60.17).
    HoldRecipient(Recipient),
    /// Controller's hand holds a copy of the card stored on this card.
    HandHasStoredCopy,
    TargetBlackHand,
    TargetUnmerged,
    /// Opposing minion lacks this Discipline, read live.
    OpponentLacksDiscipline(&'static str),
    TargetNotRedList,
    TargetNotBlocker,
    /// Target's controller is action's target,
    /// or actor's predator/prey if undirected.
    TargetAtActionsEnd,
    /// Vampire cast votes in the latest referendum since player's last turn.
    TargetCastVotes,
    TargetNotActing,
    TargetNotAttempting,
    BlockerOwnAnarch,
    BlockerYours,
    /// Your blocker just finished combat with acting minion
    /// (not a queued combat).
    BlockerOwn,
    /// Opposing vampire's pending damage sends it to torpor.
    OpponentGoingToTorpor,
    /// Actor's own pending damage sends it to torpor.
    ActorGoingToTorpor,
    /// Actor is not burning or going to torpor from pending damage.
    ActorNotGoingDown,
    ActorNotBlocker,
    /// Blocker is still ready after its combat
    /// with acting minion (LSJ 20100604-1).
    BlockerReadyAfterItsCombat,
    Controlled,
    BloodAtLeast(u8),
    NotActingController,
    NotSelf,
    /// Target seat is not player's prey (bleeding prey uses plain bleed).
    NotPrey,
    PlayedCardIsMaster,
    PlayedByOtherSeat,
    NotOwnTurn,
    DirectedAtYou,
    ActingNotYourPredator,
    IsBleed,
    /// Bleed against acting seat's prey, live; redirected is not
    /// (rules-qa 50.3), ousting prey still is (rules-qa 61.2).
    BleedAgainstPrey,
    /// Bleed resolved for 1 pool or more (rulebook "Bleed").
    BleedSuccessful,
    BleedAmountAtLeast(u8),
    BlocksDeclined,
    /// Blocks declined and action unblocked,
    /// until after resolution (ANK 20180909).
    AfterBlocksDeclined,
    /// Block attempt pending with intercept >= stealth; waived by
    /// `waives_needed` (rules-qa 3.2).
    StealthNeeded,
    /// Actor is attempting to block with stealth > intercept (rules-qa 3.2).
    InterceptNeeded,
    LockedActor,
    HostBelowCapacity,
    /// Target vampire has not gained blood from a hunting ground this turn.
    NotHuntingGroundFed,
    ControlsReadyTitled(&'static [TitleClass]),
    ControlsReadySect(&'static [Sect]),
    ControlsReadyOfSect(Sect, u8),
    HostControllerPoolAtLeast(u8),
    HostLocked,
    HostBloodAtLeast(u8),
    HostHoldsUnlocked(Holding, u8),
    /// Host ally (its own card) is below starting life.
    HostBelowStartingLife,
    /// Host has at most n blood or life.
    HostBloodAtMost(u8),
    /// Host is in torpor (excludes hosts that left play with an ousted player).
    HostInTorpor,
    /// Host took no hunt action this turn.
    HostDidNotHunt,
    HostAnnouncedNoAction,
    /// Vampire this card is on is out of play, never an ally (LSJ 20060124).
    HostOutOfPlay,
    /// Printed rider at successful bleed: bled
    /// seat controls a ready titled vampire.
    BledControlsReadyTitled,
    HostControllerActive,
    /// Card's controller is active, wherever the card moved.
    CardControllerActive,
    /// Host's controller put no Gehenna card in play this discard phase.
    HostControllerPutNoGehenna,
    /// Host's controller holds the Edge
    /// (an ability's `HasEdge` reads its user's).
    HostControllerHasEdge,
    MasterPhaseActionLeft,
    HandHas(CardFilter, u8),
    ActorVampire,
    /// Actor has at least one Discipline at superior (ANK 20180731-2).
    ActorHasSuperior,
    /// Actor is an imbued (rulebook "Appendix: Imbued Rules" 3).
    ActorImbued,
    /// Card in play has >= n counters (prevents pending rider at 0 counters).
    CountersAtLeast(u8),
    /// Card's counters >= host's blood live, 0
    /// against 0 included (LSJ 20010828-2).
    CountersAtLeastHostBlood,
    /// Card's counters including pending bleed
    /// gain (`ActionCtx::momentum`) >= n.
    CountersWithBleedGainAtLeast(u8),
    CountersAtMost(u8),
    /// Controller controls another ready vampire with one of these titles.
    ControlsReadyTitledOther(&'static [TitleClass]),
    /// Another ready vampire (anyone's) holds one of these titles.
    OtherReadyTitled(&'static [TitleClass]),
    /// Printed: vampire holds no card of this holding.
    SourceHoldsNone(Holding),
    /// Printed: controller's predator controls more ready minions than they do.
    PredatorMoreReadyMinions,
    /// Printed: controller's prey has n pool or fewer.
    PreyPoolAtMost(u8),
    /// Source's controller's prey controls a non-Sect vampire, in torpor too.
    PreyControlsVampireNotOfSect(Sect),
    /// Acting Methuselah's prey burned pool during this action.
    PreyBurnedPool,
    ControlsReadyOnPath(&'static str, u8),
    /// Printed: action's target Methuselah controls a minion of these clans.
    TargetSeatControlsClan(&'static [&'static str]),
    TargetFollowsPath(&'static str),
    ActingFollowsPath(&'static str),
    /// No combat queued in this action (advanced rules 4.9.3).
    NoQueuedCombat,
    ActingAllyOrYounger,
    /// Current action is a hunt, card hunts included
    /// (LSJ 20050720-2, rules-qa 72.1).
    IsHunt,
    /// Current action is the rulebook hunt (rules-qa 72.2).
    RulebookHunt,
    /// Printed: current action is a diablerie.
    IsDiablerie,
    ActorNotActing,
    /// Acting minion is your ally or a vampire younger than the host.
    OwnActingAllyOrYounger,
    IsRecruitOrEmploy,
    IsEmploy,
    IsEquipWeaponFromHand,
    /// Action equips from hand (not from another minion) matching every filter.
    EquipFromHand(&'static [CardFilter]),
    ActionEntersCombat,
    ActionPutsVampireInPlay,
    OpponentAlly,
    OpponentNonMortalAlly,
    NoEdge,
    /// Action or granting card has this path icon.
    ActionRequiresPath(&'static str),
    ActingAllyOf(&'static [crate::library::Label]),
    ActingHoldsNone(Holding),
    ActingHolds(Holding),
    TargetAllyOf(&'static [crate::library::Label]),
    /// Minion target is neither a vampire nor an ally of these subtypes.
    TargetAllyNotOf(&'static [crate::library::Label]),
    /// Target is another controlled copy of the actor.
    TargetOtherCopyControlled,
    /// Actor is blocking an acting vampire younger than it.
    BlockingYoungerActing,
    /// Actor faces combat with younger acting vampire at resolution or queued
    /// combat (rules-qa 55.7, 56.2, 88.10).
    FoughtByYoungerActing,
    /// Own minion in combat is another copy of the host.
    OwnCombatantOtherCopy,
    ActorAllyOf(&'static [crate::library::Label]),
    /// Minion attempting to block is another controlled ally of these subtypes.
    AttemptingAllyOf(&'static [crate::library::Label]),
    /// Chosen strike has no aim yet: one aim per strike (rules-qa 62.1).
    NoAimYet,
    CardUnlocked,
    HasEdge,
    HandNotEmpty,
    /// User's crypt is not empty (RTR 20000501, LSJ 20070411-2).
    CryptNotEmpty,
    TargetInTorpor,
    TargetIncapacitated,
    TargetConvictionAtLeast(u8),
    ActorConvictionAtLeast(u8),
    TargetHostage,
    NotPlayedThisGame,
    /// Not played by this seat before this game, canceled plays included.
    NotPlayedThisGameBySeat,
    /// Not played this turn by anyone, canceled plays included.
    NotPlayedThisTurn,
    /// At least n other Gehenna events in play,
    /// checked at play only (PIB 20121031).
    GehennaInPlay(u8),
    /// At least n Gehenna cards controlled by
    /// others, checked at play (PIB 20121031).
    GehennaOfOthersInPlay(u8),
    NoGehennaInPlay,
    /// Player controls no copy in play (LSJ 20100129).
    OnePerMethuselah,
    /// Card with one of these labels played by host's opponent; engine-checked.
    PlayedLabeledByOpponent(&'static [crate::library::Label]),
    /// Combat card played by actor's opponent; engine-checked.
    PlayedCombatByOpponent,
    /// This weapon's strike resolution burned
    /// opponent this combat; engine-checked.
    WeaponBurnedOpponent,
    /// Frenzy card played on a controlled vampire of this clan; engine-checked.
    PlayedFrenzyOnYour(&'static str),
    /// Frenzy card played on this card's host (LSJ 20051113); engine-checked.
    PlayedFrenzyOnHost,
    /// Frenzy card played on the actor (LSJ 20051113); engine-checked.
    PlayedFrenzyOnActor,
    /// Actor burned any minion in this combat or action, before diablerie blood
    /// hunt (RTR 19991206).
    ActorBurnedMinion,
    /// Actor burned prey's minion in this combat or directed action; allies
    /// count (ANK 20220507).
    ActorBurnedPreyMinion,
    /// Target is the minion this card is on; engine-checked.
    TargetIsHost,
    /// Target chosen this turn by ability's vampire; engine-checked.
    TargetChosenByHostThisTurn,
    /// Acting minion is this card's host; engine-checked.
    ActorIsHost,
    /// Acting minion is this card's chosen one; engine-checked.
    ActorIsChosen,
    /// Acting minion is among this card's chosen ones; engine-checked.
    ActorAmongChosen,
    /// Actor is older than this card's host; engine-checked.
    ActorOlderThanHost,
    ActorOlderThanChosen,
    /// Actor has not forced a vampire's cast this referendum (rules-digest D7).
    ActorNotForcedYet,
    /// Card not put in play this combat round; engine-checked.
    NotPlacedThisRound,
    /// Subsequent terms: not the minion chosen by the first term.
    NotFirstChosen,
    ReferendumToBurnThisCard,
    ControlledByPrey,
    CardControlledByPrey,
    /// Target card's controller controls more locations than user.
    CardControllerMoreLocations,
    CardControlledByPredatorOrPrey,
    ControlsReadyClan(&'static str, u8),
    OwnReadyClanWithBlood(&'static str),
    ActingVampire,
    /// Acting minion is a monster (rulebook "Appendix: Imbued Rules" 4).
    ActingMonster,
    ActingImbued,
    HostConvictionAtLeast(u8),
    HostIncapacitated,
    HostInCombat,
    /// A minion in play grants cheaper recovery (`Stat::GrantsImbuedRecovery`).
    ImbuedRecoveryGranted,
    /// Host is ready (unlocked or woken) in another's action
    /// (advanced rules §1.5.1; LSJ 20070403).
    HostMayReact,
    TargetMonster,
    OpponentMonster,
    OpponentNotInfernal,
    OpponentCapacityAtMost(u8),
    CombatMonsterVsMortal,
    CombatBothMonsters,
    ActorMonster,
    ActorHolds(Holding),
    ActionTargetsImbued,
    PlayedTargetsActor,
    PlayedTakesControlOfActor,
    /// Host has used no copy of this card's name this action.
    HostNameUnusedThisAction,
    /// Printed: action is not one to enter combat.
    ActionNotEnteringCombat,
    /// Combat comes from action success, not a block.
    CombatFromSuccess,
    HostControllerReadyImbuedAtLeast(u8),
    /// Locked ready host may react in another's action (LSJ 20070403).
    HostMayReactLocked,
    ActingCapacityAtLeast(u8),
    ActingCapacityAtMost(u8),
    /// Another Methuselah's minion attempts to block and needs intercept.
    OthersAttemptNeedsIntercept,
    ActingClan(&'static str),
    /// Action is undirected (printed: action performed).
    ActionUndirected,
    NotFirstActionOfPhase,
    /// Ash heap holds an Anarch-requiring card and hand is non-empty.
    AnarchCardInAshAndHand,
    /// Combat between your Sect vampire and another of that sect.
    SectCombatWithYours(Sect),
    /// Another Methuselah controls this card; engine-checked.
    OthersControlThisCard,
    /// Active Methuselah is this card's controller; engine-checked.
    CardControllersTurn,
    TargetOnPreyMinion,
    /// Player has >= n pool (granted actions costing pool stay offered).
    PoolAtLeast(u8),
    RangeClose,
    RangeLong,
    /// Actor is in combat with the acting minion.
    OpponentIsActing,
    /// Damage was inflicted on actor this round.
    ActorDamagedThisRound,
    FirstRound,
    NotFirstRound,
    /// Previous round ended at long range.
    PreviousRoundLong,
    ActorUndamagedLastRound,
    /// Both combatants ready and neither removed at combat end (LSJ 20031008).
    BothCombatantsReady,
    BothCombatantsSect(Sect),
    /// Both combatants are vampires controlled by other Methuselahs.
    BothCombatantsOthersVampires,
    /// End-of-round window with no standing
    /// continue press or replacement (spec §4.9.1).
    CombatWouldEnd,
    /// Actor is ready (not burning or going to torpor).
    ActorReady,
    /// Damage pending on actor: no prevention without damage (spec §4.5.1).
    DamagePending,
    NonAggravatedDamagePending,
    AggravatedDamagePending,
    GunStrikeDamagePending,
    NonGunDamagePending,
    /// Card was on blocker when it blocked, not equipped after (rules-qa 10.5).
    SourceHeldWhenBlocking,
    /// Card's controller controls its host (RTR 19951017).
    ControllerControlsHost,
    HostReady,
    /// Card's host is a vampire; allies get nothing (rules-qa 60.17).
    HostVampire,
    HostAlly,
    NoContinuePress,
    ActorHasBlocked,
    /// Actor holds an effective title
    /// (not contested or yielded) in these classes.
    ActorTitleIn(&'static [TitleClass]),
    /// Actor holds no effective title in these classes.
    ActorTitleNotIn(&'static [TitleClass]),
    ActorSectIn(&'static [Sect]),
    ActorCapacityAtLeast(u8),
    IsPolitical,
    NotPolitical,
    /// Political action's referendum polling step, not a blood hunt's
    /// (advanced rules §3.7.8.2).
    PollingStep,
    /// Polling step of any referendum, blood hunts included (rules-qa 122.15).
    AnyPollingStep,
    ActorCalledReferendum,
    NotAbstaining,
    ActorActing,
    /// Action succeeded, read after resolution;
    /// fizzled actions count (ANK 20220218).
    ActionSuccessful,
    /// Paid action cost was >= 1 blood after modifiers, whoever paid
    /// (LSJ 20100315, PIB 20150725).
    ActionCostBlood,
    /// Burned controlled vampire in ash with superior
    /// `superior` (ANK 20210813); `yours_since_last_turn`
    /// since last turn ended (LSJ 20020429).
    OwnAshBurnedVampire {
        superior: &'static [&'static str],
        yours_since_last_turn: bool,
    },
    /// Action did not fizzle (its effect happened).
    ActionNotFizzled,
    ActionHadCombat,
    /// Before after-resolution, or after a combat occurred during this action.
    ActionDuringOrHadCombat,
    /// Action rescued a vampire from torpor without fizzling.
    RescuedFromTorpor,
    /// Action is directed (printed: action performed).
    ActionDirected,
    /// Directed at every remembered seat (`CardInPlay::against`), excluding
    /// host's controller (LSJ 20100527, rules-qa 24.5).
    DirectedAtRemembered,
    /// Actor diablerised a vampire this action, acting
    /// or blocking leave-torpor (rules-qa 16.2).
    ActorDiablerised,
    /// Acting minion belongs to another seat; own minions' actions are
    /// undirected (LSJ 20030214-2).
    ActingOtherController,
    /// Acting minion is yours and not the actor.
    OtherActingControlled,
    /// Acting minion is yours (actor or not).
    OwnActing,
    /// No action, combat, or referendum underway; blood hunts and post-res
    /// damage are in one (LSJ 20090722-2, ANK 20171124).
    NoActionUnderway,
    /// Action is underway, its combats included.
    ActionUnderway,
    ControlsReadyVampires(u8),
    ControlsReadyImbued,
    ReadyImbuedInPlay,
    ActingSectIn(&'static [Sect]),
    /// Acting minion holds an effective title in these classes.
    ActingTitleIn(&'static [TitleClass]),
    /// Vampire with this printed text belongs to one of these sects.
    SourceSectIn(&'static [Sect]),
    /// Acting minion is not of this sect (allies included).
    ActingSectNot(Sect),
    /// Actor is in torpor
    /// (blocked torpor actions have no combat; blocker may diablerize).
    ActorInTorpor,
    /// Actor's action succeeded this turn, fizzles included.
    ActorSucceededThisTurn,
    /// No other currently controlled minion announced
    /// an action this turn (LSJ 20060616-1).
    NoOtherOwnAttemptedThisTurn,
    /// Target card uses blood or pool counters (PIB 20110712-1).
    TargetUsesCounters,
    TargetTakesContracts,
    /// Vampire of action's target Methuselah
    /// hunted successfully since your last turn.
    DirectedSeatHuntedSinceYourLastTurn,
    /// Acting minion lacks this Discipline, read live.
    ActingLacksDiscipline(&'static str),
    DirectedHandNotEmpty,
    /// Target minion is controlled by the action's target Methuselah.
    ControlledByDirectedSeat,
    /// Target or user is not the vampire whose ability this is.
    NotHost,
    /// Your minion attempting to block needs intercept (rules-qa 3.2).
    YourAttemptNeedsIntercept,
    /// Acting minion is of this clan and is not the actor.
    OtherActingClan(&'static str),
    HostUnlocked,
    OwnTurn,
    /// Actor must hunt (empty or forced).
    ActorMustHunt,
    DiscardPhaseActionLeft,
    /// None of player's minions announced an action this turn.
    NoActionAnnouncedThisTurn,
    /// Player played a master card this master phase.
    MasterCardPlayed,
    /// Action requires an Anarch or makes its vampire Anarch
    /// (`ActionCtx::requires_anarch`).
    ActionRequiresAnarch,
    /// Player's library has at least n cards (LSJ 20070901).
    LibraryAtLeast(u8),
    /// Active Methuselah controls a minion with pox counters.
    ActivePoxed,
    /// Player's ash heap has >= n cards, burned
    /// vampires included (rules-qa 42.7).
    AshAtLeast(u8),
    NoVotesCast,
    /// Referendum caller is a titled vampire of this sect, read live.
    CallerTitledOfSect(Sect),
    /// Printed: referendum caller holds an effective title in these classes.
    CallerTitleIn(&'static [TitleClass]),
    ReferendumPassed,
    /// Target minion has standing votes or ballots in this referendum.
    HasCastVotes,
    /// Target minion is younger than the acting minion.
    Younger,
    /// Target is older than the actor.
    TargetOlder,
    /// Actor is not voting in favor (against votes cannot join in-favor cast).
    ActorNotVotingFor,
    AnyOf(&'static [&'static [Requirement]]),
    /// Actor has no card in play of this holding.
    ActorWithout(Holding),
    ActorHoldsFewer(Holding, u8),
    ActorHoldsUnlocked(Holding, u8),
    /// Played action card targets the actor; engine-checked.
    PlayedActionTargetsActor,
    /// Card's played mode requires none of these Disciplines.
    PlayedRequiresNone(&'static [&'static str]),
    ActorHoldsAtLeast(Holding, u8),
    /// Player gained a VP this action (`GameState::action_vps`).
    GainedVpThisAction,
    TargetWithout(Holding),
    /// Target's capacity or cost <= twice
    /// actor's unlocked cards of this holding.
    TargetCapacityAtMostTwiceHeld(Holding),
    TargetHoldsAtLeast(Holding, u8),
    /// Target holds an effective title in these classes.
    TargetTitleIn(&'static [TitleClass]),
    /// Target holds this effective title.
    TargetTitle(Title),
    TargetTitleContested,
    PreyAshHasPair,
    ActorInfernal,
    /// Actor is a Seraph (`CryptCard::seraph`).
    ActorSeraph,
    IsEquipAction,
    /// Action's last combatants are both still ready (ANK 20220429).
    LastCombatantsReady,
    /// Controlled minion of clan fought last combat
    /// and opponent is still ready (ANK 20221202).
    OtherOwnClanFoughtLastCombat(&'static str),
    NotPlayedThisAction(&'static str),
    ActorNotPlayedThisAction(&'static str),
    VictoryPointsAtLeast(u8),
    /// This card in play was played in mode n.
    CardMode(u8),
    UncontrolledAtLeast(u8),
    /// Player's ash heap holds a library card.
    OwnAshNotEmpty,
    /// Prey's ash heap holds a library card.
    PreyAshNotEmpty,
    /// Prey's ash heap holds any library or crypt card.
    PreyAshAnyNotEmpty,
    /// Player controls no copy of this ally (LSJ 20101130).
    NoGreatBeastControlled,
    /// No card is stored on this card in play.
    StoreEmpty,
    /// Actor meets requirements and cost for stored card at index, no duplicate
    /// of earlier (ANK 20180817).
    ActorMayEquipStored(u8),
    /// A card is stored on this card in play.
    StoreNotEmpty,
    /// Rider: once per Methuselah's turn per copy.
    OncePerTurn,
    TargetClanNotIn(&'static [&'static str]),
    /// Target lacks this Discipline at superior, read live.
    TargetNotSuperior(&'static str),
    OtherThanActor,
    /// Target is not the minion playing the card.
    OtherThanPlayer,
    /// Target is younger than the ability's host, not the acting minion.
    YoungerThanHost,
    EnteredBeforeThisTurn,
    EnteredBeforeThisAction,
    /// Ability's card in play is yours; engine-checked.
    YouControlThisCard,
    ControlledByPredatorOrPrey,
    /// Target vampire's capacity < this card's counters; engine-checked.
    TargetCapacityBelowCounters,
    /// Target vampire's blood <= this card's counters; engine-checked.
    TargetBloodAtMostCounters,
    /// Target minion has corruption counters (anyone's).
    TargetCorrupted,
    /// Target minion has your corruption counters.
    TargetHasYourCorruption,
    /// At maneuver only: range is long; no condition in other steps.
    ManeuverToClose,
    /// Opposing minion has a weapon in play (rules-qa 22.3).
    OpposingWeapon,
    ActorUnlocked,
    /// Actor is not barred from using equipment by combat or its own card.
    ActorMayUseEquipment,
    /// Actor's strikes inflicted more damage than it took, excluding
    /// environmental (LSJ 20010812).
    InflictedMoreThisRound,
    NotBleed,
    ActingYounger,
    /// Action recruits or employs one of these subtypes.
    RecruitingSubtype(&'static [crate::library::Label]),
    /// Host is attempting to block; engine-checked.
    HostAttempting,
    /// Minion attempting to block is not the host; engine-checked.
    AttemptingNotHost,
    /// Ability user is the minion that played this
    /// card (`CardInPlay::by`); engine-checked.
    ActingIsBy,
    /// Bleed targets controller of this card's host; engine-checked.
    BleedAgainstHostController,
    /// Opposing minion holds no card of this holding.
    OpponentWithout(Holding),
    /// Combatant or retainer with pending damage (LSJ 20001114), excluding
    /// unpreventable-bypassed Fortitude (LSJ 20050628); engine-checked.
    TargetInCombatWithDamage,
    /// As `TargetInCombatWithDamage`, with non-aggravated damage pending.
    TargetInCombatWithNormalDamage,
    /// Weapon whose damaging strike bearer may use
    /// now (checks reqs/limits); engine-checked.
    TargetWeaponStrikeUsable,
    PlayedCardType(CardType),
    PlayedNotCardType(CardType),
    /// Played card's used mode requires a Discipline (rules-qa 38.4).
    PlayedRequiresAnyDiscipline,
    /// Played card's used mode requires a Discipline or Virtue.
    PlayedRequiresAnyDisciplineOrVirtue,
    /// Played card's used mode requires this Discipline,
    /// not other printed ones (PIB 20130704).
    PlayedRequiresDiscipline(&'static str),
    /// Printed cost reduction: card played or put in play matches
    /// (`PrintedCtx::card`).
    PlayedCard(CardFilter),
    /// Card target on minion opposing ability's host; engine-checked.
    TargetOnOpposingCombatant,
    ActionBlocked,
    /// Seat has not played this card at superior this turn.
    NoSuperiorVeilThisTurn,
    TargetOnActor,
    /// Damage from opposing strikes is pending on combatant (LSJ 20001114).
    StrikeDamagePending,
    /// No reaction card played this action,
    /// canceled plays included (LSJ 20070330).
    NoReactionPlayed,
    HostOutOfCombat,
    HostClan(&'static str),
    HostSect(Sect),
    BlockerTitleIn(&'static [TitleClass]),
    /// Blocker is older non-Anarch vampire and both controllers' crypts are
    /// non-empty (RTR 20000501).
    BlockerOlderNonAnarchCrypts,
    /// Host has this discipline (lowercase: any level; uppercase: superior).
    HostDiscipline(&'static str),
    /// Printed-modifier predicates
    /// (`GameState::printed_mod`): printing vampire is ready.
    ThisVampireReady,
    /// Modified minion is an ally with graft counters (LSJ 20070306).
    ActorGraftedAlly,
    OpponentClan(&'static str),
    OpponentNotClan(&'static str),
    /// Opposing minion has this name, any version.
    OpponentNamed(&'static str),
    /// Printed: modified minion belongs to another Methuselah.
    ActorOfOtherMethuselah,
    OpponentYounger,
    OpponentOlder,
    OpponentRedList,
    OpponentInfernal,
    /// Printed: controller's prey controls a
    /// ready vampire with one of these titles.
    PreyControlsReadyTitled(&'static [TitleClass]),
    /// Printed: action is directed at a card in play matching one of these.
    DirectedAtCard(&'static [CardFilter]),
    /// Printed: source vampire called the referendum.
    SourceCalledReferendum,
    /// Printed: another vampire called the referendum.
    OtherCalledReferendum,
    /// Printed: passing referendum grants one of these titles
    /// (`PrintedCtx::referendum_title`).
    ReferendumGrantsTitle(&'static [TitleClass]),
    /// Printed: opponent chosen by source for blocks until next unlock
    /// (`GameState::unlock_marks`).
    OpponentMarkedForBlocks,
    /// Action equips an equipment from hand with this label.
    IsEquipLabeledFromHand(crate::library::Label),
    OpponentAllyOrYounger,
    /// Opposing minion holds an effective title.
    OpponentTitled,
    /// Modified minion has corruption counters from source's Methuselah.
    ActorCorruptedBySource,
    /// Actor (or printed modified minion) is of this clan.
    ActorClan(&'static str),
    /// Actor shares acting Blood Brother's circle; no
    /// circle is a circle of one (LSJ 20020609).
    SameCircleAsActing,
    /// Out-of-combat actor shares own combatant's circle; `sanguinus` lets
    /// wild-circle match any (pinned by test).
    SameCircleAsOwnCombatant {
        sanguinus: bool,
    },
    OwnCombatantsOpponentReady,
    /// Bleed for >= 1 by another's minion
    /// against another, no pool replacement yet.
    BoonableBleed,
    /// Bleed against controller for >= 1 with no pool replacement yet.
    BleedAtYouUnboonedForOne,
    ActingIsHost,
    /// Acting vampire's clan matches the clan this vampire is enslaved to
    /// (`GameState::slave_clan`).
    ActingOfHostsMasterClan,
    /// Granted action's actor put this card in play or shares its circle.
    ActorOfByCircle,
    ControlsOtherReadyUnlockedSameCircle,
    /// Other Blood Brother of actor's circle (printed if uncontrolled);
    /// `sanguinus` as `SameCircleAsOwnCombatant`.
    TargetSameCircle {
        sanguinus: bool,
    },
    /// Actor is a Blood Brother with no printed circle (LSJ 20050927).
    ActorUnprintedCircle,
    /// Vampire lacking at superior a Discipline the actor has at superior.
    TargetLacksActorSuperior,
    /// Uncontrolled Blood Brother with no printed
    /// circle, in a circle of one (ANK 20211113).
    TargetCirclelessBloodBrother,
    /// Actor gained blood just before (`GameState::blood_gained`).
    ActorGainedBlood,
    /// Vampire's controller or player has at most n pool.
    PoolAtMost(u8),
    /// Controller controls an uncontested location.
    ControlsLocation,
    ControlsNoLocation,
    ControlsVampireNamed(&'static str),
    /// Controller controls no ready unique (crypt)
    /// vampire of this clan older than source.
    ControlsNoReadyOlderOfClan(&'static str),
    /// Printed: controller controls >= n vampires of this clan
    /// (ready or torpor, self included).
    ControlsOfClan(&'static str, u8),
    /// Printed: controller controls no ready vampire with one of these titles.
    ControlsNoReadyTitled(&'static [TitleClass]),
    /// Player's blocked action where no slave
    /// took combat yet (rulebook "Slave").
    NoSlaveInstead,
    /// Printed: vampire claims title class without checking sect.
    ActorClaimsTitleIn(&'static [TitleClass]),
    ActorUntitled,
    /// Actor follows no path (printed, chosen, or Path card).
    ActorFollowsNoPath,
    PlayedAsReaction,
    /// Printed: card is played in a strike
    /// mode, dodge included (rules-qa 42.2).
    PlayedInStrikeMode,
    /// Printed: vampire has diablerized an older vampire.
    DiablerizedOlder,
    /// Printed: printing vampire is the acting minion.
    SourceActing,
    /// Printed: card is played as a combat card, reading multi-type by played
    /// type (PIB 20150924-2).
    PlayedAsCombat,
    /// Actor could perform current action with effects so far
    /// (RTR 19980623, LSJ 20020926, RTR 20030519).
    MaskCapable,
    /// Target is not immune to Gehenna events.
    NotGehennaImmune,
    NoReadyBlackHand,
    BlackHandVampireInPlay,
    NoReadyNamed(&'static str),
    ControlsLockedMinion,
    /// Target minion or card is controlled by another Methuselah.
    NotControlled,
    TargetCard(CardFilter),
    /// Target card in play has no card of this name on it.
    TargetCardWithout(&'static str),
    /// Target minion is an unfreed slave (`GameState::slave_clan`).
    TargetSlave,
    TargetOnReadyMinion,
    /// Acting minion could hold target card
    /// without violating uniqueness limits.
    ActorMayHoldTarget,
    TargetLocked,
    TargetVampire,
    /// Minion without `CardInPlay` (vampires, imbued, represented allies).
    TargetHasNoCardInPlay,
    TargetImbued,
    /// Target imbued had no conviction played on it this unlock phase
    /// (rulebook "Appendix: Imbued Rules" 2).
    TargetConvictionUnplayed,
    DirectedAtYourMinion,
    DirectedAtYourAlly,
    /// Directed at your card in play matching one of these filters.
    DirectedAtYourCard(&'static [CardFilter]),
    ActingByPredatorOrPrey,
    /// In another's minion phase; engine-checked
    /// (`Engine::in_others_minion_phase`).
    OthersMinionPhase,
    /// Card's minion (ally's own card) is locked.
    CardLocked,
    /// Strike card played by host's opponent; engine-checked
    /// (`Engine::played_strike_by_opponent`).
    PlayedStrikeByOpponent,
    /// Strike or grapple card played by actor's opponent; engine-checked.
    PlayedStrikeOrGrappleByOpponent,
    PlayedByOpposingMinion,
    /// Opponent's card restricts actor's
    /// strikes (LSJ 20050221); engine-checked.
    PlayedRestrictsStrikesByOpponent,
    /// Aim, frenzy, or grapple card played by actor's opponent; engine-checked.
    PlayedAimFrenzyGrappleByOpponent,
    ActorUnmergedAdvanced,
    ActorPassedReferendumThisTurn,
    /// Player has a vampire in their uncontrolled region (LSJ 19990215).
    OwnUncontrolledVampire,
    /// Action is directed at this card's host; engine-checked.
    ActionTargetsHost,
    /// Target entered play since player's last minion phase ended
    /// (`Minion::entered_at`).
    TargetEnteredSinceYourLastMinionPhase,
    /// Target entered play in player's last influence phase
    /// (`Minion::entered_at`).
    TargetEnteredInYourLastInfluencePhase,
    TargetWeapon,
    TargetAllyOrCapacityAtMost(u8),
    /// Target's controller has <= n pool, read live.
    TargetControllerPoolAtMost(i32),
    PlayedByAllyOrCapacityAtMost(u8),
    PlayedByVampireCapacityAtMost(u8),
    PlayedByYoungerVampire,
    /// No older ready untitled vampire of this clan and sect in play.
    NoOlderReadyUntitled {
        clan: &'static str,
        sect: crate::crypt::Sect,
    },
    /// Player's ash heap holds a burned vampire.
    OwnAshVampire,
    /// End-of-round window: opposing ally is being burned this round.
    OpposingAllyBurned,
    OwnAshHas(CardFilter),
    ActorNotSlave,
    NoCryptEmpty,
    /// Predator != prey and each controls a ready vampire.
    PredatorAndPreyReadyVampires,
    TargetPredatorOrPrey,
    TargetPoolMoreThanYours,
    /// Host blocked by an older vampire; engine-checked.
    BlockedByOlder,
    /// Host blocked an older vampire (its block's combat); engine-checked.
    BlocksOlder,
    /// Referendum held and failed, not canceled; engine-checked.
    ReferendumFailed,
    /// User controls effective prince of this city.
    ControlsPrinceOf(&'static str),
    /// Any time in player's minion phase, actions included
    /// (`Engine::in_own_minion_phase`; rules-qa 26.5).
    OwnMinionPhase,
    ControlledByPredator,
    ControlledByActive,
    NotInCombat,
    /// Target's control is about to change to
    /// acting Methuselah by their action.
    TargetStolenByAction,
    /// Actor is in the combat underway (ANK 20261125).
    ActorInCombat,
    /// Block not yet answered by continuing as if unblocked.
    NotContinued,
    /// No damage resolution step underway (LSJ 20001111).
    NotInDamageResolution,
    /// Card has >= n life (retainer counters or ally's own life).
    LifeAtLeast(u8),
    /// Actor is neither attempting to block nor the blocker.
    ActorNotBlocking,
    /// Action recruits a ghoul ally requiring Tzimisce.
    RecruitingTzimisceGhoul,
    /// Card in play entered with mode 1.
    SuperiorVersion,
    /// Card in play entered with mode 0.
    BasicVersion,
    /// Target minion is another copy of the actor ally.
    TargetOtherCopy,
    TargetUnlocked,
    TargetAlly,
    TargetOnVampire,
    /// Target ally is below starting life (advanced rules 5.5.2).
    TargetAllyHurt,
    /// No block attempted or succeeded in current action (ANK 20260316).
    NoBlockAttempt,
    /// Target is an ally or younger than the acting minion.
    AllyOrYounger,
    OpponentSubtype(crate::library::Label),
    /// Actor (or printed modified minion) is an ally of this subtype.
    ActorSubtype(crate::library::Label),
    /// Opposing combatant is a vampire (advanced rules 5.5.1).
    OpponentVampire,
    OpponentVampireNotOlder,
    OpponentNotReady,
    /// Opposing combatant is still in play, not burned (rules-qa 75.1).
    OpponentPresent,
    /// Target seat is about to be ousted, awaiting Life Boon
    /// (`Seat::oust_pending`).
    TargetSeatOusting,
    /// Target seat's ready titled vampire just left ready
    /// (`GameState::titled_left`).
    TargetSeatLostTitled,
    /// Rider: active Methuselah is remembered in `against`.
    ActiveIsAgainst,
    /// User can give enough pool to keep target at >= 1 while keeping >= 1.
    CanSaveTarget,
    /// Target Methuselah remembered by this card is active.
    BoonTargetActive,
    /// Vampire faces effective aggravated strike
    /// (RTR 19980928, LSJ 20011005, LSJ 20080821, ANK 20220114).
    CombatantFacesAggravatedStrike,
    /// Target is the vampire facing the aggravated strike (RTR 19980623).
    TargetFacesAggravatedStrike,
    TargetCombatant,
    /// Target's control is about to change (`crate::control`).
    TargetControlAboutToChange,
    /// Target is the vampire a passed blood hunt will burn (`crate::control`).
    TargetHuntedToBurn,
    /// Target is about to enter combat
    /// (block, action resolution, or queued combat).
    TargetAboutToEnterCombat,
    /// Acting combatant is your vampire,
    /// combat-redirect actions included (ANK 20230814).
    ActingCombatantYourVampire,
    BloodAtMost(u8),
    /// Target committed diablerie since your last
    /// turn ended, current included (LSJ 20020429).
    TargetDiablerieSinceYourLastTurn,
    /// Target diablerized acting vampire's clan
    /// since your last turn (LSJ 20020429).
    TargetDiablerizedActorClanSinceYourLastTurn,
    /// Target burned your non-Red List vampire since your last turn ended
    /// (LSJ 20020429, 20090923).
    TargetBurnedYourVampireSinceYourLastTurn,
    /// Target follows no path: printed, chosen, or Path card (RTR 20250612).
    TargetFollowsNoPath,
    /// Target bled >= `min` since your last turn, current included
    /// (LSJ 20020429); `against_you` restricts to you.
    TargetBledSinceYourLastTurn {
        min: u8,
        against_you: bool,
    },
    TargetUntitled,
    /// Target minion (or printed uncontrolled vampire) is infernal.
    TargetInfernal,
    /// Uncontrolled target is unique.
    TargetUnique,
    /// No copy of uncontrolled vampire's name is in play.
    TargetWouldNotContest,
    /// Actor is a slave (`CryptCard::slave`).
    ActorSlave,
    /// Actor is of the clan this card's player is enslaved to.
    ActorIsBysMaster,
    ActorNotRedList,
    BlockingActingOfSect(Sect),
    /// Actor is combat target of an acting Sect vampire, blocks declined.
    FoughtByActingOfSect(Sect),
    /// Actor is minion target of directed action by an acting Sect vampire.
    TargetOfActingOfSect(Sect),
    TermsChoseActor,
    /// Actor is acting, blocked by Sect vampire or
    /// queued for combat with one (rules-qa 88.11).
    BlockedByVampireOfSect(Sect),
    /// Ready actor fought combat just ended
    /// against unready minion with contract on it.
    ActorFoughtItsContractsMinion,
    /// Target minion or uncontrolled vampire is of this clan.
    TargetClan(&'static str),
    ActingByPredator,
    MoreThanTwoLeft,
    AttemptingSectIn(&'static [crate::crypt::Sect]),
    AttemptingClan(&'static str),
    /// Action was blocked or failed.
    ActionUnsuccessful,
    /// No watch damage has been inflicted this action.
    NoWatchDamageThisAction,
    NoCombatQueued,
    /// Vampire without this Discipline attempts to block, read live.
    AttemptingVampireWithout(&'static str),
    BleedTargetPoolAtMost(u8),
    TargetSubtypeNotIn(&'static [crate::library::Label]),
    /// Target minion is unique (`GameState::is_unique_minion`).
    TargetUniqueMinion,
    PlayedCardIsMinionCard,
    PlayedByMinionWithout(Holding),
    PlayedByPredatorOrPrey,
    PlayedByMonster,
    /// Actor has >= n blood for effect (ANK 20210226); when played, beyond paid
    /// cost (`play_options`).
    ActorBloodAtLeast(u8),
    /// Actor can attempt to block (ignoring lock) or is attempting
    /// (`Engine::can_attempt_block`; LSJ 20010714-2, ANK 20180623).
    CanAttemptBlock,
    /// As `CanAttemptBlock`, ignoring prey/predator/target restrictions
    /// (RTR 19950413, RTR 20020501).
    CanAttemptBlockAnyone,
    /// Actor may be locked or unlocked (permission, not requirement).
    MayBeLocked,
    TargetPrey,
    TargetPredator,
    /// Target seat has >= n ash heap cards,
    /// burned vampires included (rules-qa 42.7).
    TargetAshAtLeast(u8),
    /// Target seat has an uncontrolled minion (rules-digest D14).
    TargetHasUncontrolled,
    PredatorsPredator,
    /// Printed: opposing minion is a vampire of one of these sects.
    OpponentSectIn(&'static [Sect]),
    /// Printed: opponent's controller controls a Gehenna card.
    OpponentControllerHasGehenna,
    ReadyNamed(&'static str),
    /// Vampire of this name is in controller's ready region (rules-qa 73.7).
    OwnReadyNamed(&'static str),
    /// Actor is not sterile (rulebook "Traits").
    ActorNotSterile,
    /// Any Methuselah's master phase; engine-checked.
    InMasterPhase,
    ActiveIsPrey,
    TargetNotOfPredator,
    /// Action underway has not failed (PIB 20150612).
    ActionNotFailed,
    /// Printed: action is neither a hunt nor granted by this vampire's text.
    OtherNonHuntAction,
    PlayedNotOutOfTurn,
    BlockerNotReady,
    /// No combatant declared a combat-ends strike this round (ANK 20211130).
    NoCombatEndsStrike,
    /// After a block's combat, not one begun
    /// by action resolution (RTR 19970630).
    CombatFromBlock,
    /// No slave took the combat in acting minion's place (ANK 20200114).
    NoSlaveTookCombat,
    /// Printed: action is directed at source vampire's controller.
    TargetIsSourceController,
    /// Printed: target seat controls
    /// (or with `not`, lacks) a ready minion of `clans`.
    TargetSeatControlsReadyClan {
        clans: &'static [&'static str],
        not: bool,
    },
    /// Printed: target seat controls a ready
    /// vampire of this clan younger than source.
    TargetSeatControlsYoungerReadyClan(&'static str),
    /// Printed: target seat controls
    /// (or with `not`, lacks) a ready vampire of `sect`.
    TargetSeatControlsReadySect {
        sect: Sect,
        not: bool,
    },
    /// Printed: target seat controls no ready vampire of this sect.
    TargetSeatControlsNoReadySect(Sect),
    /// Action's target seat controls a ready vampire
    /// with one of these titles (PIB 20150526).
    TargetSeatControlsReadyTitled(&'static [TitleClass]),
    /// Printed: target seat controls an uncontested location.
    TargetSeatControlsLocation,
    /// Printed: action burns a location controlled by source's controller.
    BurnsLocationYouControl,
    /// Printed: source vampire holds one of these titles.
    SourceTitleIn(&'static [TitleClass]),
    /// Others control >= n non-derivative hunting grounds.
    OthersHuntingGroundsAtLeast(u8),
    TargetOnLockedMinion,
    TargetOnMinionNotOfSect(Sect),
    TargetOnPredatorOrPreyMinion,
    TargetCardNot(CardFilter),
    /// Ability: controller has fewer copies
    /// than ready unique vampires of this clan.
    FewerCopiesThanReadyOfClan(&'static str),
    /// Prey's uncontrolled region holds blood
    /// (on transfer-open slot if `transfers`).
    PreyUncontrolledHasBlood {
        transfers: bool,
    },
    /// Bled seat's ash heap has >= n cards, burned vampires included.
    BleedTargetAshAtLeast(u8),
    TargetOnOwnMinion,
    TargetCardPlayedByOther,
    TargetNotInfernal,
    TargetSlaveOfActorClan,
    /// Ally burned from play is in some ash heap (ANK 20200420-3).
    BurnedAllyInAnyAsh,
    /// Own ash heap holds ally/retainer burned
    /// from play since last turn (LSJ 20020429).
    OwnAshMinionCardBurnedSinceLastTurn,
    /// Unique vampire in some ash heap whose copy
    /// player does not control (ANK 20200420-3).
    UniqueVampireInAnyAsh,
    /// Card's chosen minion is in play, same incarnation
    /// (LSJ 20040726, LSJ 20070928-1).
    ChosenInPlay,
    OpponentNotSubtype(crate::library::Label),
    /// Played card is a frenzy card, actor not barred from canceling
    /// (`Engine::frenzy_on`).
    PlayedFrenzy,
    /// Card giving a Discipline the actor lacks at superior (LSJ 20011205-2).
    TargetDisciplineNotSuperiorOnActor,
    /// Opposing combatant holds no card
    /// matching these card-target requirements.
    OpponentHoldsNoCard(&'static [Requirement]),
    /// Card on another Blood Brother of actor's circle; `sanguinus` as
    /// `SameCircleAsOwnCombatant`.
    TargetOnSameCircle {
        sanguinus: bool,
    },
    TargetNotOfOpposingController,
    /// Target younger than card-playing minion (not acting); engine-checked.
    YoungerThanPlayer,
    DirectedAtCardItIsOn,
    BlockingActingAlly,
    /// Actor is about to fight an acting ally
    /// (blocks declined or queued combat).
    FoughtByActingAlly,
    /// Acting minion is about to fight an ally
    /// (blocker, rush, or queued combat).
    FightsAlly,
    /// Action card bound for player's ash heap at action end
    /// (`Engine::action_card_to_ash`); engine-checked.
    ActionCardToAsh,
    /// Actor is unlocked to pay a lock cost
    /// (woken does not qualify; ANK 20230817).
    ActorUnlockedToLock,
    /// Actor is attempting to block, intercept needed or not (rules-qa 3.2).
    ActorAttempting,
    /// Attempting blocker is a vampire of actor's
    /// master clan, live (rules-qa 84.9).
    AttemptingOfActorsMasterClan,
    /// Blocker is ally or <= n capacity; slave
    /// stand-in still reads blocker (ANK 20200114).
    BlockerAllyOrCapacityAtMost(u8),
    /// Total combat rounds across all combats in action <= n.
    ActionCombatRoundsAtMost(u8),
    /// Actor lost < n blood this action (costs and effects included).
    ActorBloodLostThisActionBelow(u8),
    /// Actor ended no combat of this action before its press step.
    ActorEndedNoCombatEarly,
    /// Played card attaches to a non-controlled
    /// vampire with this Discipline, live.
    PlayedPutsOnUncontrolledWith(&'static str),
    /// Actor is controller's slave enslaved to host's clan (rules-qa 84.9).
    ActorSlaveOfHostClan,
    /// Host's initial strike this round is or
    /// may still be this weapon (LSJ 20001126).
    InitialStrikeIsOrMayBeThis,
    /// Acting minion is not actor and is infernal, including Infernal allies
    /// (rules-digest §3.6).
    OtherActingInfernal,
    /// Target's capacity (as actor's controller reads it) <= n * actor's, live.
    TargetCapacityAtMostActorTimes(u8),
    /// Card played in source vampire's controller's master phase
    /// (`PrintedCtx::master_phase_of`).
    InOwnMasterPhase,
    StrikingWithGun,
    /// Target minion is not of this clan, including clanless minions.
    TargetNotOfClan(&'static str),
    /// Target shares actor's sect (Independents match Independents).
    SameSectAsActor,
    /// Target vampire may have a blood hunt called on it (not immune).
    TargetBloodHuntable,
    NoCopyInPlay,
    /// Never playable again this game once its referendum failed/canceled
    /// (`GameState::once_played`).
    NoMoreOnceReferendumFails,
    TargetOnAllyOrYounger,
    /// Target holds no effective title in these classes.
    TargetTitleNotIn(&'static [TitleClass]),
    PreyHasEdgeOrNoneHas,
    /// Played card's mode changes bleed target (`cards::mode_redirects_bleed`).
    PlayedCardRedirectsBleed,
    /// Current action is a hunt that gained blood (LSJ 20050720-2).
    ActionHuntSucceeded,
    TargetIsActing,
    /// Target card marked this turn by user's still-present card
    /// (`GameState::marked_cards`).
    TargetMarkedThisTurn,
    /// Target hunted successfully this turn while host was ready unlocked
    /// (`GameState::hunt_marks`); engine-checked.
    TargetMarkedByHost,
    /// Host may wake: ready, locked, not yet woken, out of combat, in another's
    /// action (ANK 20210817); engine-checked.
    HostMayWake,
    /// At maneuver only: range is close; no condition in other steps.
    ManeuverToLong,
    /// A press to continue stands (a press now only ends combat).
    ContinuePressStands,
    /// Chosen strike is the round's initial one, not an additional strike.
    InitialStrike,
    /// Target just stole blood from actor or gained from its blood-theft
    /// (`GameState::blood_taken`).
    TargetTookBloodFromActor,
    /// Target holds an oath counter from the actor.
    TargetHasOathFromActor,
    /// Target shares card-playing minion's sect
    /// (Independents match); engine-checked.
    SameSectAsPlayer,
    /// Controller played no master from hand
    /// this master phase, canceled included.
    NoMasterCardPlayed,
    /// Host equipped from hand outside an action
    /// this phase with label (PIB 20150105-2).
    EquippedOffActionLabeled(crate::library::Label),
    TargetOnTorpidVampire,
    /// In prevention step, damage from opposing melee weapon strike is pending.
    MeleeWeaponStrikeDamagePending,
    /// Weapon not struck with this round nor
    /// picked by another retainer; engine-checked.
    WeaponFreeThisRound,
    /// Printed: action is directed at the printing vampire.
    DirectedAtThisVampire,
    /// Target is the vampire whose torpor awaits
    /// another Methuselah (`crate::control`).
    TargetGoingToTorpor,
    /// Acting minion has not gone to torpor this action; rescued ones end
    /// action (LSJ 20090325-2, ANK 20220218).
    ActorStayedReady,
    /// Strike this round uses this card, dodged or not, until damage applies
    /// (ANK 20210612); engine-checked.
    StrikingWithSource,
    SourceFounderCountersAtLeast(u8),
    /// Actor's chosen strike is from a borne melee weapon (LSJ 20020425).
    StrikingWithMeleeWeapon,
    /// Contract on opponent has chosen actor, live
    /// (`GameState::chosen_for_contract`).
    ActorChosenForContractOnOpponent,
    /// Opponent's strikes inflicted >= `damage` or >= `aggravated`, prevented
    /// or not (rules-qa 116.44, 116.138).
    OpponentInflictedThisRound {
        damage: u8,
        aggravated: u8,
    },
    /// Acting minion lacks this Discipline at superior, read live.
    ActingLacksSuperior(&'static str),
    ActingNotClan(&'static str),
    ActingNotAllyOf(&'static [crate::library::Label]),
    /// Hunt whose vampire would gain >= 1 blood
    /// (LSJ 20050720-2, rules-qa 89.1).
    HuntWouldSucceed,
    TargetOnActing,
    /// As `CanAttemptBlock`, locked actor attempting without waking
    /// (LSJ 20080605); engine-checked.
    CanAttemptBlockLocked,
    /// Contract on acting minion chose actor, live
    /// (LSJ 20070708; `GameState::chosen_for_contract`).
    ActorChosenForContractOnActing,
    /// Opposing minion has source Methuselah's
    /// corruption counter, live (LSJ 20071021).
    OpponentCorruptedBySource,
    /// Opponent's pending damage leaves ready (burn/torpor), unreplaced
    /// (RTR 20010711, ANK 20210705).
    OpponentGoingDownUnreplaced,
    /// Actor burned titled vampire worth >= `min_votes`, read as burned
    /// (as `ActorBurnedMinion`).
    ActorBurnedTitled {
        min_votes: u8,
    },
    /// Opponent is vampire of capacity <= n or ally/imbued of cost/life <= n.
    OpponentCapacityOrCostAtMost(u8),
    /// Ability user is a Methuselah chosen in `against`; engine-checked.
    UserIsAgainst,
    AttemptingVampire,
    /// Card was unlocked at controller's turn start, before any unlocks.
    CardUnlockedAtTurnStart,
    TargetAllyWouldBurn,
    /// Actor is not a vampire, or has intercept <= n against this action, live.
    NotVampireWithInterceptAbove(i8),
    /// Target and card-playing minion fought in
    /// action's last combat; engine-checked.
    TargetFoughtPlayer,
    AttemptingAlly,
    /// Bleed resolved for >= n (`ActionCtx::bled`).
    BledAtLeast(u8),
    IsRecruit,
    /// Acting minion has this Discipline at any level, live.
    ActingHasDiscipline(&'static str),
    /// Uncontested card of this name in play (any Methuselah's).
    NamedInPlay(&'static str),
    /// Printed: target seat controls no ready vampire
    /// with one of these titles (PIB 20150526).
    TargetSeatControlsNoReadyTitled(&'static [TitleClass]),
    /// Printed: source vampire's blood total is odd.
    SourceBloodOdd,
    HostHolds(Holding),
    /// Printed: modified vampire is younger than source vampire, live.
    ActorYoungerThanSource,
    /// Printed: controller's prey controls no ready vampire of `sect`, live.
    PreyControlsNoReadySect(Sect),
    /// User is minion chosen for current action (`ActionCtx::chosen_for`).
    ActorChosenForThisAction,
    ControlsReadySectCapacityAtLeast(Sect, u8),
    /// Target entered play since end of player's last turn
    /// (`Minion::entered_turn`; LSJ 20020429).
    TargetEnteredSinceYourLastTurn,
    /// Target's card was never contested since entering play
    /// (`Minion::was_contested`).
    TargetNeverContested,
    /// Card's chosen equipment (`CardInPlay::chosen_card`) is in play, same
    /// card (LSJ 20040726, RTR 20080808).
    ChosenCardInPlay,
    /// Chosen equipment's bearer is another Methuselah's.
    ChosenCardBearerNotYours,
    ActingNamed(&'static str),
    /// Printed: card not played as a combat card,
    /// multi-type by played type (PIB 20150924-2).
    PlayedNotAsCombat,
    /// Current bleed's target is still in the game
    /// (advanced rules §1.6.5, rules-digest D14).
    BledSeatInGame,
    /// Current bleed's target is in the game with a non-empty library
    /// (rules-digest D14, rules-qa 78.20).
    BledLibraryNotEmpty,
    TargetCapacityBelowX,
    ControlsNoReadyClan(&'static str),
    /// Target moved to ready in an influence phase
    /// since last turn ended (LSJ 20020429).
    TargetInfluencedSinceYourLastTurn,
    ActorBloodAtMost(u8),
    AttemptingNotAllyOf(&'static [crate::library::Label]),
    DirectedAtActorOrItsCard,
    /// Played card not played by acting minion
    /// (dual card played as reaction; rules-digest D18).
    PlayedNotByActing,
    PlayedByLacksDiscipline(&'static str),
    /// No multiplier on acting vampire this action and none barred by
    /// controller's ready vampire.
    MultiplierAllowedOnActing,
    /// Action equips a weapon (from hand or another minion; ANK 20170326).
    IsWeaponEquip,
    /// Action equips a weapon from hand bound for ash whose cost/reqs are met
    /// (`Engine::action_weapon_cost`).
    ActionWeaponEquippable,
    /// Action could be taken by an ally
    /// (no blood/clan/sect/title/Discipline/vampire req, hunt, or politics).
    ActionAllyCouldTake,
    /// Referendum's political card is still bound
    /// for player's ash heap (LSJ 20020911).
    PoliticalCardToAsh,
    /// Action underway (`GameState::acting`) and
    /// player is not acting seat (rules-qa 122.1).
    NotActingMethuselah,
    DirectedAtActor,
    /// Acting minion is not a vampire older than actor (rules-digest D30).
    ActingNotOlder,
    /// Blocker is not a vampire older than acting vampire.
    BlockerNotOlder,
    ControlsNoReadyVampireNotOfSect(Sect),
    /// Played card redirects bleed to player (`cards::mode_redirects_bleed`).
    PlayedRedirectsBleedToYou,
    /// Played by a minion not of this sect, allies included.
    PlayedByNotOfSect(Sect),
    /// Actor is ready and its strikes inflicted damage in action's last combat
    /// (ANK 20200517; rules-qa 116.138).
    ActorInflictedInLastCombat,
    OpponentWithoutFlight,
    /// Some Methuselah's ash heap holds a card
    /// matching `AshPick` (ANK 20200420-3).
    AshPickInAnyAsh(AshPick),
    /// Seat contests a card (not a title) with
    /// player, vampire-only if `vampire_only`.
    TargetSeatContestsWithYou {
        vampire_only: bool,
    },
    NotPlayedByYouLastTurn,
    TargetOnAlly,
    /// Actor used a still-borne weapon this round
    /// (`Side::used_weapons`; rules-qa 124.122).
    UsedWeaponThisRound,
    /// Actor is being burned in combat, not going to torpor.
    ActorBeingBurned,
    /// Actor is the blocker of this combat
    /// (`CombatCtx::blocker`; rules-qa 122.74).
    ActorBlockedThisCombat,
    OpposingStrikingWithRangedWeapon,
    /// Own combatant has normal damage or lethal aggravated damage pending
    /// (`combat::destruction_pending`).
    OwnCombatantDamagePending {
        aggravated: bool,
    },
    /// Actor's strikes inflicted damage this round
    /// (`Side::inflicted_round`; rules-qa 116.138).
    InflictedThisRound,
    /// Opposing minion burned blood/life to damage in damage step just done
    /// (`Side::just_lost`; rules-qa 124.235).
    OpponentJustLostToDamage,
    OpponentCapacityAtLeast(u8),
    /// Action card's played mode requires this Discipline; granted actions
    /// never (`PrintedCtx::action_card`).
    ActionCardRequiresDiscipline(&'static str),
    /// Acting minion is ready (rules-qa 93.5).
    ActingReady,
    /// Target's chosen strike requires this Discipline as played
    /// (`CombatCtx::strike_tags`).
    TargetStrikeRequiresDiscipline(&'static str),
    /// Target meets current action card's Disciplines and clan.
    TargetCouldTakeAction,
    /// Opposing combatant's ready second
    /// (targetable as a retainer); engine-checked.
    TargetOpposingSecond,
    /// Uncontrolled target: another Methuselah controls a present copy.
    TargetCopyControlledByOther,
    /// Directed action's target minion attempting to block and needing
    /// intercept (rules-digest D15).
    TargetIsActionTargetNeedingIntercept,
    OwnCombatantClan(&'static str),
    OwnCombatantVampire,
    /// Rider: acting vampire's capacity
    /// (as controller reads it) < card's counters.
    ActingCapacityBelowCounters,
    /// Blocker is an ally or a vampire younger
    /// than acting minion (rules-digest D30).
    BlockerAllyOrYounger,
    /// Actor is Red List (`GameState::is_red_list`).
    ActorRedList,
    /// Actor's latest resolved action modifier requiring this Discipline is in
    /// ash (`ActionCtx::resolved_modifiers`).
    OwnResolvedModifierInAsh(&'static str),
    /// Action's card (played requiring this Discipline)
    /// entered play and stays there.
    ActionCardInPlayRequiring(&'static str),
    /// Aggravated damage from opposing strike is
    /// pending on actor's side (LSJ 20001114).
    StrikeAggravatedDamagePending,
    /// Actor's side chooses strike first this pair, unchosen and unswapped.
    ChoosesStrikeFirst,
    /// Played card's mode puts a vampire in play
    /// (`puts_vampire_in_play`; rules-qa 76.18).
    PlayedPutsVampireInPlay,
    /// Actor is older than all host controller's ready vampires of clan, or any
    /// if none (rules-digest D30).
    ActorOlderThanHostControllersReadyClan(&'static str),
    TargetIsBlocker,
    /// Printed: entering ally or retainer carries this label
    /// (`PrintedCtx::entrant`).
    EntrantLabeled(crate::library::Label),
    /// Player's own influence phase (RTR 20080809).
    InOwnInfluencePhase,
    /// Host's controller's prey is the active Methuselah.
    HostControllersPreyActive,
    /// Host was unlocked at controller's turn start, before unlocks
    /// (`GameState::vampires_unlocked_at_turn_start`).
    HostUnlockedAtTurnStart,
    EdgeUncontrolled,
    /// Target seat held the Edge at action declaration, not re-read at
    /// resolution (RTR 19980623, rules-qa 90.7).
    TargetSeatHasEdgeAsDeclared,
    /// Played by a vampire of actor's predator
    /// (excludes cards put in play by another card; RTR 20001020).
    PlayedByPredatorsVampire,
    ControllersPreyHasMorePool,
    /// Target seat controls a titled (effective)
    /// vampire outside these sects, torpor included.
    TargetSeatControlsTitledOutside(&'static [Sect]),
    /// Looked library is non-empty (rules-digest D14, rules-qa 122.139); own
    /// uses `LibraryAtLeast(1)`.
    LookedLibraryNotEmpty(LibraryOf),
    /// Weapon costing > `pool_above` (modified) or regular strike aggravated /
    /// > `damage_above` (RTR 19980623, ANK 20181215).
    TargetWeaponSeizable {
        pool_above: u8,
        damage_above: u8,
    },
    /// Prey has a card in uncontrolled (`Terms::PreySlot`).
    PreyHasUncontrolled,
    TargetSelf,
    /// Bleed's target seat controls a ready vampire of this sect, live.
    BleedTargetControlsReadySect(crate::crypt::Sect),
    /// Played by a minion other than the actor.
    PlayedByOtherMinion,
    /// Target seat's library is non-empty (rules-qa 122.139).
    TargetLibraryNotEmpty,
    /// Target is not a Seraph, read live.
    TargetNotSeraph,
    TargetScarce,
    /// Target not older than card-playing minion (rules-digest D30).
    NotOlderThanPlayer,
    /// Rider: controller has more copies of this name
    /// than Black Hand vampires (torpor included).
    OwnCopiesOutnumberOwnBlackHand,
    /// Target seat had a blocked/failed bleed since user controller's last turn
    /// (`Seat::failed_bleed_turn`).
    TargetSeatFailedBleedSinceYourLastTurn,
    /// Controls a locked infernal minion (unlocks only; rules-qa 48.7).
    ControlsLockedInfernal,
    /// Acting minion and its blocker are in round n of combat.
    BlockCombatRound(u8),
    /// Actor has a seduction counter (`MinionCounter::Seduction`).
    ActorSeduced,
    /// Printed: opposing minion (or blocker) has a seduction counter.
    OpponentSeduced,
    /// Actor's recruit/employ action succeeded (or fizzled) this turn
    /// (`Minion::hired_this_turn`; rules-qa 56.1).
    ActorHiredByActionThisTurn,
    /// Target seat's ash heap holds a library card,
    /// excluding burned vampires (LSJ 19990525).
    TargetAshHasLibraryCard,
    /// As-played: host's blood >= played card's paid pool+blood cost
    /// (LSJ 20071015-2, LSJ 20091124).
    HostBloodAtLeastPlayedCost,
    /// Chosen strike is a weapon's used earlier this combat
    /// (`CombatCtx::weapon_uses`; RTR 19941109).
    StrikingWeaponUsedBefore,
    /// End-of-round window: opposing vampire burned this round
    /// (`Side::burned_blood`).
    OpposingVampireBurned,
    /// No uncontested card of this name in play (`NamedInPlay` negation).
    NoneNamedInPlay(&'static str),
    /// Acting minion is this card's chosen one; engine-checked.
    ActingIsChosen,
    /// No minion controlled by prey holds this holding, live.
    PreyMinionsWithout(Holding),
    OwnCombatant,
    /// Acting minion is this card's host; engine-checked.
    HostActing,
    /// Prey's uncontrolled region holds a card
    /// with blood <= acting minion's blood.
    PreySlotAffordable,
    /// No out-of-turn card played since user's
    /// last master phase (rules-qa 3.3).
    OutOfTurnMasterLeft,
    /// Opponent (intercept: acting) holds no effective title in these classes.
    OpponentTitleNotIn(&'static [TitleClass]),
    /// Pending vampire burn is a diablerie (`Engine::burning_vampire`).
    BeingDiablerized,
    BlockerVampireOfActingClan,
    /// Actor could attempt to block the acting minion (LSJ 20040319).
    ActorMayBlockActing,
    /// Actor could have played every reaction the blocker played this action
    /// (LSJ 20030615, LSJ 20040219).
    ActorCouldPlayBlockersReactions,
    DirectedAtChosenCardYouControl,
    /// Card's host would need intercept to block the action
    /// (LSJ 20010611, LSJ 20030912).
    HostInterceptWouldBeNeeded,
    /// Target shares card-playing (not acting) minion's clan; engine-checked.
    SameClanAsPlayer,
    /// Actor burned prey's vampire in this
    /// round or by this action (LSJ 20090922).
    ActorBurnedPreyVampire,
    /// Actor burned a vampire by this action,
    /// excluding diablerie (RTR 19960124).
    ActorBurnedVampireByAction,
    /// Modified minion has corruption counters (anyone's).
    ActorCorrupted,
    /// Unlock rider: active Methuselah controls a ready vampire of these clans.
    ActiveControlsReadyClan(&'static [&'static str]),
    /// Actor burned a contracted vampire, read as burned
    /// (as `ActorBurnedTitled`).
    ActorBurnedContracted,
    /// Actor equipped matching card by succeeded/fizzled action this turn
    /// (`Minion::equipped_this_turn`).
    ActorEquippedByActionThisTurn(CardFilter),
    /// Actor's equip action succeeded/fizzled this turn, even equipping nothing
    /// (`Minion::equip_action_this_turn`).
    ActorEquipActionThisTurn,
    /// Acting minion got equipment this action, still on it and unpinned
    /// (`ActionCtx::gotten_equipment`).
    ActingGotEquipment,
    /// Target can hold every equipment gotten
    /// this action, all or none (LSJ 20050217).
    TargetHoldsActionEquipment,
    /// Card became a retainer (`CardInPlay::became`).
    CardBecameRetainer,
    TargetBelowCapacity,
    /// Player contests a card (not a title) with another Methuselah.
    ContestsACard,
    TargetNotOfActingController,
    /// Target seat's crypt is non-empty (RTR 20000501).
    TargetCryptNotEmpty,
    /// Target card is on a vampire of this clan, read live.
    TargetOnClan(&'static str),
    /// Actor has more blood than opponent when played, pre-cost (LSJ 20000821).
    ActorMoreBloodThanOpponent,
    /// Pending strike damage on opponent after preventions/immunities >= n
    /// (LSJ 20020215, rules-qa 116.138).
    StrikeInflictsAtLeast(u8),
    /// Actor is acting minion or treated as such (`CombatCtx::acting_in`).
    ActorActingInCombat,
    /// Acting minion has no effective title, read live (rules-digest §3.15).
    ActingUntitled,
    /// Bled Methuselah (unousted) has a card in crypt.
    BledCryptNotEmpty,
    /// Target card can take another counter
    /// (`GameState::counter_room`; LSJ 20040518).
    TargetCounterRoom,
    TargetCardCountersAtLeast(u8),
    /// Player controls a card in play meeting these card-target requirements.
    ControlsCardWith(&'static [Requirement]),
    ActionBurnsBloodOrInflictsDamage,
}
