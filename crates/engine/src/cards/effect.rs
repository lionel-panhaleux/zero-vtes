//! Card, ability, action, combat, vote, entry, and rider effect
//! vocabulary (`Effect`).

use super::{
    AimHit, AllyBar, Ammo, Bearer, BlockRider, BornClan, CardFilter, CryptBands, DamagePress,
    FirstRoundBar, Holder, Holding, Lasting, LibraryOf, MinionCounter, Modifier, Moves, On,
    Recipient, ReferendumDef, Requirement, RpsStakes, StoreFrom, StrikeKind, TitleClass, Trained,
    VampireBar, VoteGrant,
};
use crate::combat::Range;
use crate::crypt::{Sect, Title};
use crate::decision::ActionKind;
use crate::library::CardType;

/// Effect primitives; `X` is the play's terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Effect {
    /// Move 1 counter to target; if none left, each vampire of clan burns 1
    /// blood per counter or is burned.
    CounterToTarget(&'static str),
    /// Granted action is a hunt, successful only if it gains blood
    /// (LSJ 20050720-2).
    HuntAction,
    /// Action counts as a rescue for all rescue readers (owner,
    /// rules-qa 124.204).
    RescueAction,
    /// Leave rider: torpored vampire of capacity <= n gets 1 hostage counter.
    HostageOnTorpor(u8),
    /// Add X blood to target, X the vampires with hostage counters.
    BloodPerHostage,
    BurnTargetHostages,
    /// Unlock acting minion of clan after a successful action.
    UnlockActingIfSuccessful(&'static str),
    UnlockActorIfSuccessful,
    /// Acting minion unlocks at end of action if still ready.
    UnlockAtEndIfReady,
    TargetLeavesTorpor,
    /// Ready own vampire of clan burns 1 blood, chosen at resolution.
    OwnClanBurnsBlood(&'static str),
    /// Card's second chosen vampire comes from `Terms::OwnOfClan`.
    ChooseSecondOfClan(&'static str),
    /// Card's chosen vampire comes from `Terms::OwnOfClan`.
    ChooseOwnOfClan(&'static str),
    /// Burn card for n pool when host leaves ready region, on oust
    /// (ANK 20180129-2) or if it goes with it (PIB 20150512).
    PoolWhenHostLeaves(u8),
    /// Leave rider: gain n pool when prey's ready minion burns or torpors.
    ControllerGainsPoolIfPrey(u8),
    /// At influence phase start, burn this card and 1 pool per prey's
    /// ready minion.
    BurnAtInfluencePerPreyReady,
    BloodToActing(u8),
    /// Swap hand card for ash card requiring Anarch, named on use
    /// (LSJ 20000222; Anarch/baron only, ANK 20250320).
    ExchangeForAnarchCard,
    /// +1 discard phase action (`unlock_anarch`: Anarch-discard unlock via
    /// `Seat::granted_dpa`).
    GrantDiscardAction {
        unlock_anarch: bool,
    },
    /// Target vampire becomes card's chosen (`CardInPlay::chosen`).
    ChooseTarget,
    /// Move n pool from prey to this card as counters; last pool ousts.
    PreyPoolToCounter(u8),
    /// Unlock rider: move n pool from prey's pool to controller's.
    PreyPoolToController(u8),
    /// User gives n pool to the controller of the card used.
    PayPoolToCardController(u8),
    LoseVictoryPoints(u8),
    /// Ability's target vampire becomes card's chosen (`CardInPlay::chosen`).
    CardChoosesTarget,
    /// Actor becomes this card's chosen vampire.
    ChooseActor,
    /// New controller rechooses a ready vampire when control changes.
    RechoosesOnControlChange,
    /// Add n blood to chosen vampire, torpor included (PIB 20150522),
    /// controller's choice (ANK 20200130-2).
    BloodToChosen(u8),
    GiveToPrey,
    /// Lock up to n prey vampires at resolution; locked legal (PIB 20121031).
    LockPreyVampires(u8),
    /// Ability cost in influence-phase transfers.
    SpendTransfers(u8),
    /// +n transfers this influence phase, at any point in it (RTR 20180303).
    GainTransfers(u8),
    /// Move n blood from target minion onto this card.
    BloodToCard(u8),
    /// Move all counters on this card to uncontrolled target, over capacity too
    /// (rules-qa 28.3).
    CountersToUncontrolledTarget,
    /// Granted action stealth for titled acting vampire, read live.
    StealthForTitled(i8),
    /// Granted action stealth for acting minion of `clan`, read live.
    StealthForClan {
        clan: &'static str,
        n: i8,
    },
    /// Draw 1 crypt card, then remove an uncontrolled one at resolution.
    DrawCryptThenRemove,
    /// Reveal top crypt card: draw if `clan` (with `blood`), else bottom (or
    /// shuffle if `if_younger` than acting and `shuffle`).
    RevealCryptTop {
        clan: &'static str,
        blood: u8,
        if_younger: bool,
        shuffle: bool,
    },
    /// Remove top crypt card; if of clan, own untitled vampire becomes Anarch.
    RemoveCryptTopAnarch(&'static str),
    /// Enters play as ally with this body; not recruited, so may act now.
    BecomesAlly(crate::library::Body),
    /// Add X blood (`Terms::Count`) to target.
    BloodToTargetX,
    LockTargetCard,
    /// Replace ongoing steal: burn target, acting minion takes n unpreventable
    /// damage (`Modifier::StealReplacedByBurn`).
    StealReplacedByBurnNow(u8),
    /// Undo diablerie: victim returns ready with diablerist's blood, diablerist
    /// removed from game (old cards/counters lost, LSJ 20081120).
    DiablerieUndone,
    /// Unlock target card; if unlocked, both skip controller's next unlock.
    UnlockTargetCardBothSkipNext,
    /// Three-copy payoff checked as copy enters play; cards chosen then
    /// (LSJ 20091030).
    AshurTablets,
    /// Target gains X pool (`Terms::BoonPool`), no longer ousted; card
    /// tracks them.
    GiveBoonPool,
    /// Steal 1 pool from remembered Methuselah; last pool ousts them.
    StealPoolFromBoonTarget,
    /// Combat ends at once, no strike; lock/torpor land on end (LSJ 20070907;
    /// lost if combat continues, RTR 20020501).
    RotschreckEndsCombat,
    /// Target cannot use equipment or press to end this round; round has a
    /// press only to continue.
    FrenzyRound,
    /// Card becomes vampire of `sect` or sire's (rulebook "Sect";
    /// rules-qa 32.6), `master_search` if actor meets it, `blood_from_sire`.
    BecomesVampire {
        sect: Option<Sect>,
        /// Printed clan, sire's clan, or none.
        clan: BornClan,
        /// Slave of sire's clan (`Minion::slave_of`).
        slave: bool,
        master_search: Option<&'static [Requirement]>,
        blood_from_sire: u8,
        must_hunt: bool,
        /// Cannot perform actions this turn.
        idle: bool,
        /// Capacity and Disciplines (`NEWBORN` or card's own).
        born: &'static crate::state::Born,
    },
    PutOnTarget,
    /// Host imbued leaves incapacitated with 1 life (rulebook "Appendix:
    /// Imbued Rules" 5).
    LeaveIncapacitated,
    /// On success, random prey monster (torpid too) fights acting minion.
    EnterCombatWithRandomPreyMonster,
    /// As `LeaveIncapacitated`, for the target imbued.
    TargetLeavesIncapacitated,
    /// Burn n conviction from target imbued, its controller choosing which.
    BurnTargetConviction(u8),
    /// Granted action cost of 1 conviction, named on announce and burned at
    /// resolution (RTR 20111202).
    PayConviction,
    /// Unlock rider: another ready own imbued takes n unpreventable damage.
    OtherReadyImbuedDamaged(u8),
    ClearCounters,
    /// Action fails and acting minion fights host now; action continues until
    /// combat ends (LSJ 20070217, 20070214-2).
    FailsIntoCombatWithHost,
    /// User looks at combat opponent's controller's hand.
    PeekOpponentControllersHand,
    /// User may cancel combat; if host blocked, action continues unblocked
    /// (ANK 20190116, LSJ 20070808-1).
    MayCancelCombat,
    /// Host's combat opponent takes environmental damage equal to its strength
    /// (RTR 19970630).
    DamageOpponentByStrength,
    /// Move conviction paid by this granted action from ash heap to target.
    PaidConvictionToTarget,
    /// Granting card burns only at resolution, not if blocked or canceled
    /// (LSJ 20060421).
    BurnSourceOnResolution,
    /// Rider: host imbued burns n conviction, controller choosing which.
    HostBurnsConviction(u8),
    LookAtLibraryTop {
        of: LibraryOf,
        n: u8,
    },
    /// Look at top n of target's library; burn up to 1
    /// (`Interrupt::BurnFromLibraryTop`).
    LookAtTargetLibraryTopBurnOne(u8),
    /// Steal up to n blood from target's named uncontrolled minion to actor
    /// (`Interrupt::StealFromSlot`).
    StealFromTargetSeatSlot(u8),
    /// On burned vampire > `burned_above` cap: burn this, fetch crypt vampire <
    /// `below` cap ready with `blood` (`Interrupt::CryptToReady`).
    CryptVampireToReady {
        burned_above: u8,
        below: u8,
        blood: u8,
    },
    /// On looked master, host may burn n blood to burn it
    /// (`Interrupt::MayBurnLookedMaster`).
    MayBurnLookedMaster(u8),
    TargetGetsTitle(crate::crypt::Title),
    /// Acting slave ceases to be one and becomes Independent.
    ActorFreedFromSlavery,
    /// User may fetch a matching card from library or ash onto target
    /// (`Interrupt::SearchOnto`).
    SearchOntoTarget(&'static [Holding]),
    /// After looking at own library top, host may burn n blood to bottom it
    /// (`Interrupt::MayBottomLooked`).
    MayBottomLookedForBlood(u8),
    /// Host imbued may gain a conviction from hand/ash (`library` too).
    GainConviction {
        library: bool,
    },
    /// On success, acting imbued may gain conviction from hand or ash heap.
    ActingGainsConviction,
    /// Host imbued burns n convictions, controller choosing which (rulebook
    /// "Appendix: Imbued Rules" 2; RTR 20111202).
    BurnConviction(u8),
    /// Entry marker: does not gain conviction on entering play.
    NoEntryConviction,
    /// On entry (before contest, LSJ 20080526), may fetch power of virtue from
    /// hand or library (shuffled).
    SearchPowerOnEntry(&'static str),
    /// Put conviction on target imbued, burned instead if already at 5
    /// (rulebook "Appendix: Imbued Rules" 2).
    ConvictionOnTarget,
    PutInPlay,
    /// Card on vampire represents title, burned if yielded/lost (glossary
    /// "Title"; read by `card_title`).
    RepresentsTitle(Title),
    /// Active Methuselah burns `pool` unless controlling ready `sect` vampire
    /// (each copy separate, spec §1.15).
    UnlockBurnPoolUnlessReady {
        sect: Sect,
        pool: u8,
    },
    PreyBurnsPool(u8),
    /// Rider: resolving Methuselah burns n pool.
    BurnPool(u8),
    /// As played, player burns n pool as a cost.
    PlayerBurnsPool(u8),
    /// Diablerie card: diablerist may gain a level of a victim Discipline.
    GainVictimDiscipline,
    BloodHuntVotesForDiablerist(u8),
    BloodHuntVotesForAnarchs(u8),
    /// After strike, +n damage to opposing minion, which cannot press now.
    GrappleDamage(u8),
    /// Own chosen vampire is target; prey's minion is chosen next.
    ChooseBlindSpot,
    /// Reacting minion locks and fights acting, with optional maneuver
    /// (else press).
    FollowActing {
        maneuver: bool,
    },
    /// If blocked, card on actor burns and blocker fights chosen minion
    /// (`Hook::HostBlocked`).
    FramesBlocker,
    /// When own Anarch's combat ends (both ready), burn for another combat
    /// (`Hook::OwnAnarchCombatEnded`).
    MayBurnForNewCombat,
    /// Lock another own unlocked ready Anarch, chosen now.
    LockOtherAnarch,
    /// On action success (even 0 bleed), acting vampire gains n blood.
    ActorGainsBlood(u8),
    /// On successful bleed, may burn a prey ally costing <= bleed amount.
    BurnPreyAllyUpToBleed,
    /// Burn half blood (rounded down) on `Terms::PreySlot` if still there
    /// (rules-qa 130.1).
    BurnHalfPreySlot,
    /// Host burns n blood (`to_card`: onto card, vampire) or burns this card.
    HostBurnsBloodOrBurnSelf {
        n: u8,
        to_card: bool,
    },
    /// Actor merges with advanced version from crypt, uncontrolled, or ash.
    MergeWithAdvanced,
    ClearChosen,
    /// At 1 life, a ready Anarch may burn 1 blood to add 1 life to host.
    AnarchMayHealHost,
    /// Ready vampires of clan get +1 vote; lost if one opposes or abstains.
    ClanCoalition(&'static str),
    /// Choose a circle for this card on entry.
    ChooseCardCircle,
    /// Trophy (rulebook "Trophy"): no effect until moved to a vampire.
    Trophy,
    /// Moved to a vampire, it gains n blood, becomes Sabbat, and unlocks.
    TrophyBlood(u8),
    /// Target becomes the card's chosen minion.
    ChooseTargetByAbility,
    TargetLosesTitle,
    /// Resolving Methuselah moves n pool to counters; 0 pool ousts.
    PoolToCounter(u8),
    /// Per counter, burn 1 pool or 1 own vampire blood, chosen per unit
    /// (ANK 20181006; no blood/source, LSJ 19971212).
    PoolOrBloodPerCounter,
    /// X pool and/or random hand cards (X = counters), card count announced and
    /// burned at once (LSJ 20090618).
    PoolOrRandomCardsPerCounter,
    EnterWithCounters(u8),
    /// Enters play locked regardless of how equipped (LSJ 20100119).
    EntersLocked,
    /// Granted action pool cost at resolution; unpayable, it fizzles
    /// (rules-qa 3.6).
    PayPool(u8),
    /// Controller of hook's minion burns n pool at once where it happened
    /// (rules-qa 6.4).
    TheirControllerBurnsPool(u8),
    SpendMasterPhaseAction,
    /// Host fetches a matching card from library or ash
    /// (`Interrupt::SearchOnto`).
    SearchOntoHost(&'static [Holding]),
    LockSelf,
    BurnEdge,
    SpendDiscardPhaseAction,
    AddHostBlood(u8),
    /// Move `Terms::AshCard` from ash heap to bottom of library.
    AshCardToLibraryBottom,
    AddCounter(u8),
    /// Add n counters only if holding a face-down vampire (empty is a legal
    /// no-op, rules-qa 128.70).
    AddCounterIfHeldVampire(u8),
    /// Burn this card once it holds n counters, checked at resolution.
    BurnSelfAtCounters(u8),
    RemoveCounter(u8),
    BurnSelfWithoutCounters,
    GainPool(u8),
    /// Gain `n` pool if controlling a ready `clan` vampire at resolution.
    GainPoolIfReadyClan {
        n: u8,
        clan: &'static str,
    },
    /// Hand size +n until end of discard phase (LSJ 20100812), drawn now;
    /// excess cards stay after (ANK 20180318).
    HandSizeBonusUntilEndOfTurn(u8),
    /// Hand size +X until end of turn (X = active's ready minions), drawn now.
    HandSizePerActiveReadyMinions,
    BloodToUncontrolledTarget(u8),
    /// Lock X unlocked cards of kind on actor for X blood to uncontrolled
    /// target; short, nothing.
    LockHeldForUncontrolledBloodX(Holding),
    /// Lock X unlocked cards of kind on actor on announce, kept locked.
    LockActorHeldX(Holding),
    /// Lock X unlocked cards of kind on actor to banish target (cap/cost <= 2X)
    /// to uncontrolled; short, nothing.
    LockHeldToUncontrolledX(Holding),
    LockActorHeld(Holding, u8),
    /// Move n pool as counters onto uncontrolled crypt target.
    PoolToUncontrolledTarget(u8),
    BloodToTarget(u8),
    /// Burn torpid target (not diablerie): actor may take equipment first, then
    /// gains capacity in blood (`Interrupt::DiablerieEquipment`).
    SacrificeTarget,
    /// Move blood and cards from target to another own ready vampire
    /// (`Interrupt::MoveBetween`).
    MoveBetweenVampires(Moves),
    /// Take over action keeping modifiers, inherent from new actor
    /// (RTR 19951110); blocker attempting still is (LSJ 19990106).
    TakeOverAction,
    /// Target seat's hand visible to user until current action ends.
    PeekHand,
    /// Predator's and prey's hands visible until action ends.
    PeekNeighborHands,
    ActorLooksAtLibraryTop(u8),
    /// Bleed rider: if bearer bled, controller sees bled seat's hand.
    PeekBledHandIfBearer,
    /// Own-bleed rider: bearer bleeding controller's prey gains n blood.
    BearerBloodIfBledPrey(u8),
    /// Host controller's hand visible until current action ends.
    PeekHostControllersHand,
    /// Acting minion controller's hand visible until current action ends.
    PeekActingControllersHand,
    /// Unlock acting minion (of `clan` if any) if capacity >= n at resolution.
    UnlockActorIfClanCapacity {
        clan: Option<&'static str>,
        n: u8,
    },
    /// Predator takes control of card, requirements unchecked; owner's on
    /// leaving play (spec §6.3).
    PredatorTakesControl,
    /// Passes counter-clockwise to first seat with ready `sect` vampire, at
    /// most back to controller; burns if none (LSJ 20031121).
    PassesToSect(Sect),
    /// Rider: n unpreventable damage to each own `clan` vampire and `label`
    /// ally that did not bleed successfully this turn.
    DamageUnbledThisTurn {
        clan: &'static str,
        label: crate::library::Label,
        n: u8,
    },
    BurnSelf,
    /// Burn granting card in play with `DeclareAction(BurnCard)`.
    BurnSource,
    MoveBloodTargetToPoolX,
    Layer(Modifier),
    ActionLayer(Modifier),
    /// Cancel played card; `refund` skips paying its cost.
    CancelPlayed {
        refund: bool,
    },
    /// Action directed at source card's controller regardless of target.
    DirectedAtSourceController,
    DeclareAction(ActionKind),
    AddStealth(u8),
    AddIntercept(u8),
    /// Minion attempting to block gets n intercept for rest of action.
    AttemptingIntercept(i8),
    /// As `AttemptingIntercept` if blocker is a vampire (legal no-op on
    /// ally, LSJ 20020612).
    AttemptingVampireIntercept(i8),
    /// Granted bleed marker: no other equipment may raise its bleed.
    NoOtherEquipmentBleed,
    /// +n bleed for current bleed; `limited` binds rulebook cap.
    BleedMod {
        n: u8,
        limited: bool,
    },
    Wake,
    LockActor,
    LockHost,
    /// Ability cost: lock n unlocked cards of kind on host, this one first.
    LockHostHeld(Holding, u8),
    VampiresCannotBlock,
    /// Vampires < `capacity_below` and monster allies <
    /// `ally_pool_below` cannot block.
    SmallMonstersCannotBlock {
        capacity_below: u8,
        ally_pool_below: u8,
    },
    /// Non-infernal vampires with capacity < n cannot block.
    SmallNonInfernalCannotBlock(u8),
    /// n unpreventable environmental damage on acting vampire at resolution or
    /// after combat if blocked (RTR 19980623, ANK 20220331).
    DamageAfterResolution {
        n: u8,
        aggravated: bool,
    },
    TargetCannotBlock,
    /// Minions cannot unlock this action; wakes still work (PIB 20150703).
    NoUnlockThisAction,
    /// Chosen minion cannot play reaction cards this action.
    TargetNoReactions,
    /// Next reaction card played this action costs +n blood or life.
    NextReactionCosts(u8),
    /// Reduce bleed against user by its amount at resolution (to 0).
    ReduceBleedToZero,
    /// Unlock minion; action ends unsuccessfully (not again this turn); also
    /// before unblocked combat (rules-qa 55.7).
    EndBlockedAction,
    /// Next X own actions this turn get +1 stealth, X blood burned from actor.
    StealthForNextActions,
    /// End combat at once outside strike resolution; end-of-round still opens
    /// (advanced rules §4.7.2, §4.9).
    EndCombat,
    StealTargetTitle,
    /// Put 1 graft counter on target ally.
    GraftOnTarget,
    /// Each other seat picks 1..=5, player 1..=6; gain pick or burn it if
    /// another picked 1 less.
    GameOfMalkav,
    RockPaperScissors(RpsStakes),
    /// Each Methuselah (player first) discards n (all if fewer), then draws up.
    EachMethuselahDiscardsThenDrawsUp(u8),
    /// Optional +1 counter on this card (rules-qa 55.6).
    MayAddCounter,
    /// Inflict n damage on bearer.
    DamageHost(u8),
    /// When bearer would burn, bearer's controller may move card to
    /// another minion.
    MayMoveOffBurnedBearer,
    /// Moves onto striker as strike resolves, even out of range/dodged, not if
    /// combat ends first (ANK 20200203-1; rules-qa 76.10).
    PutOnSelfAsStrikeResolves,
    /// Weapon burned once its strike resolves.
    BurnAfterStrike,
    /// Ammo effect on gun used by player's combatant this combat
    /// (`CombatCtx::ammo`).
    LoadGun(Ammo),
    /// Combat ends; opposing vampire (unless dodging) and close bearer stun.
    StunsAfterCombat,
    /// Card's controller picks a ready own minion to take n unpreventable
    /// damage from card, not bearer (LSJ 20090304-1).
    ControllerChoosesMinionDamaged(u8),
    /// Controller picks a ready own vampire to gain n blood.
    ControllerChoosesVampireGainsBlood(u8),
    ActorBloodToTarget(u8),
    /// Target vampire's votes/ballots cast on this side, turning own cast; last
    /// use wins (LSJ 20090304-2).
    CastTargetVotes(bool),
    /// Change bleed target to target seat, reopening blocks.
    RedirectBleed,
    /// Redirect bleed to acting controller's prey (reopens blocks); cancels
    /// next card that would change target.
    RedirectBleedToActingPrey,
    TargetVotes(u8),
    /// Look at top X library cards, X = Gehenna cards in play.
    LookAtLibraryTopPerGehenna,
    /// n damage on opposing minion after combat at any range.
    DamageAfterCombat(u8),
    /// Burn top n cards of bled Methuselah's library.
    BurnBledLibraryTop(u8),
    /// Action is undirected regardless of target controller.
    UndirectedAction,
    BurnActingMinion,
    /// n damage on acting minion out of combat after resolution.
    DamageActing(u8),
    BurnActingHeld(Holding),
    ActionStealthMinus(u8),
    /// Draw 1, then move 1 hand card to ash heap or library top
    /// (`Interrupt::HandCardAway`).
    DrawThenHandCardAway,
    /// Discard up to n chosen hand cards one at a time, replaced at end.
    DiscardUpTo(u8),
    TargetInterceptThisAction(i8),
    /// n unpreventable damage on acting minion and blocker out of combat.
    DamageActingAndBlocker(u8),
    ActionFails,
    /// Action fails unless acting burns n blood (ally cannot; with `or_life`,
    /// pays life and last life burns it).
    ActingBurnsOrFails {
        n: u8,
        or_life: bool,
    },
    /// Acting vampire's next blood gain this action is 1; reactor gains 1.
    SplitBloodGain,
    ActingSkipsNextUnlock,
    DeferReactionReplacement,
    /// If blocked, lock blocker and end action before block resolution.
    EndActionIfBlocked,
    /// If blocked (by untitled vampire if flag), acting may burn `blood` to
    /// cancel combat and `unlock`.
    MayCancelCombatIfBlocked {
        blood: u8,
        unlock: bool,
        untitled_blocker: bool,
    },
    EmployRetainer {
        life: u8,
    },
    /// Burn n own life (retainer or ally); last life burns it.
    BurnOwnLife(u8),
    /// Action continues as if unblocked before block resolution.
    ContinueUnblocked,
    /// Take control of target ally, attached cards following.
    StealTargetAlly,
    /// Rider: move n blood from host to minion that played card (`by`).
    HostBloodToBy(u8),
    AlliesCannotBlock,
    /// Acting Anarch gets +n strength this action.
    StrengthThisAction(u8),
    /// Acting Anarch's hand strikes are aggravated this action.
    AggravatedHandsThisAction,
    HandStrikeDamageThisAction(u8),
    /// Ally cannot gain life, set on entry.
    CannotGainLife,
    ActsWhenRecruited,
    /// Unlock recruiter on its first successful recruit ally this turn.
    UnlockRecruiterOnFirst,
    /// Recruiter may repeat this action this turn at +1 blood per repeat.
    MayRepeatThisTurn,
    /// Unlock rider: burn n pool or burn this ally (`Flow::RiderTerms`).
    BurnSelfUnlessPool(u8),
    /// Move X blood from target minion to host as life.
    StealBloodToHostX,
    /// Add n blood or life to target up to its starting life/capacity.
    BloodToTargetToStart(u8),
    /// Move n blood from host to target up to its starting life.
    HostBloodToTarget(u8),
    HostBloodToUncontrolledTarget(u8),
    /// Move n blood/life from target to host (ally at 0 life burns).
    TargetBloodToHost(u8),
    /// Host fights acting minion (acting goes first) before remaining
    /// after-resolution effects (ANK 20221102).
    EnterCombatWithActing,
    /// Target fights acting (acting goes first, no round-1 strike), then back
    /// to after-resolution.
    TargetEntersCombatWithActing,
    /// Prey chooses a ready minion at resolution for n unpreventable damage.
    PreyChoosesMinionDamaged(u8),
    /// Acting minion gets -n stealth.
    ReduceStealth(u8),
    /// Unlock this card (or the ally whose own card it is).
    UnlockSelf,
    /// Action card costs n less blood or pool at resolution.
    ReduceActionCost(u8),
    TargetBurnsBlood(u8),
    /// Fight acting (or blocker if `with_blocker`) in after-resolution, no
    /// round-1 strike; `press` grants 1 press.
    QueueCombatAfterBlock {
        with_blocker: bool,
        press: bool,
    },
    /// Look at each hand and discard 1 card total (including own);
    /// owner replaces.
    DiscardFromAllHands,
    /// If this referendum passes, controller's next called referendum passes
    /// automatically (no "this turn").
    NextReferendumPassesIfPasses,
    BurnOpponentInsteadOfTorpor,
    DiablerizeOpponentInsteadOfTorpor,
    /// Wounded actor torpors only after combat (LSJ 20030214); `quiet_rounds`
    /// ends combat after N cardless rounds.
    TorporAfterCombat {
        quiet_rounds: Option<u8>,
    },
    /// Marker: bearer's used/canceled aims go here; bearer plays them from here
    /// as from hand, then removed from game.
    BearerAimStore,
    /// Marker: matching bearer plays stored cards as from hand; burned when
    /// empty (rules-qa 9.1).
    BearerStore(Bearer),
    /// Marker: counters clear on moving to another minion (`set_host`).
    CountersClearOnNewBearer,
    /// Granted action: target seat takes control of the granting ally.
    TargetSeatTakesSourceAlly,
    TargetRetainerBurnsLife(u8),
    /// Ally version's own type line.
    Version(crate::library::Body),
    /// On entry, controller picks an own ally or retainer to burn.
    EntryBurnAllyOrRetainer,
    /// Unlock actor during next discard phase (on employ success).
    UnlockActorAtDiscard,
    /// Host burns n blood, an ally life (as cost never an ally's, adv. 5.5.1;
    /// rules-qa 73.5).
    HostBurnBlood(u8),
    /// Ally's action cost in life, paid at resolution (unlike blood, an
    /// ally pays it).
    PayLife(u8),
    /// Entry interrupt: burn unless removing ally/vampire from own ash heap.
    EntryRemoveFromAshOrBurn,
    /// On entry, store up to n equipment from hand, then ash, face down.
    EntryStoreEquipmentUpTo(u8),
    /// As `EntryRemoveFromAshOrBurn`, n cards of any kind (rules-digest §3.18).
    EntryRemoveAshCardsOrBurn(u8),
    /// Ally leaves play shuffled into owner's library, not burned.
    ShuffleHostIntoLibrary,
    /// Inflict n damage on acting minion at once from ability.
    DamageActingNow(u8),
    /// Granted action blood cost paid at resolution; unpayable, it fizzles
    /// (rules-qa 3.6).
    PayBlood(u8),
    /// Granted action blood cost of 1 per counter on card, as `PayBlood`.
    PayBloodPerCounter,
    /// Granted bleed +n if target controls no ready unlocked minion.
    BleedIfTargetHasNoReadyUnlocked(u8),
    /// On successful granted burn, host (if still `who`) locks and skips
    /// next unlock.
    LockHostSkipNextUnlock(Bearer),
    HostBurnBloodToUnlock,
    HostBloodToPool(u8),
    PoolToHostBlood(u8),
    /// Target gains n hunting-ground blood; counts as fed this turn either way
    /// (rules-qa 6.5).
    HuntingGroundBlood(u8),
    /// 1 blood to two oldest ready own vampires not yet fed by a hunting
    /// ground this turn.
    HuntingGroundTwoOldest,
    /// Enters uncontrolled out of play (`CardInPlay::training`) with n
    /// counters; last burned turns it into `becomes`.
    TrainInUncontrolled {
        counters: u8,
        becomes: &'static Trained,
    },
    /// +X intercept for host's block attempt (X from ability terms).
    AddInterceptX,
    /// Steal target until end of user's next turn (`TempUntil::EndOfTurn`).
    TakeControlOfTargetUntilNextTurn,
    /// Move 1 blood from prey's uncontrolled minion to own.
    PreySlotToOwnSlot,
    /// Move any pool to own vampires (`Interrupt::PoolToVampires`).
    PoolToVampires,
    /// Burn card chosen by `BurnNamedInPlay` terms if still in play.
    BurnChosenInPlay,
    UnlockActor,
    UnlockTarget,
    /// Flip coin: tails fails action immediately with no block/cost; acting
    /// controller burns `toll_pool`.
    CoinFlipActionFails {
        toll_pool: u8,
    },
    /// Reveal library top: master burns `burn` host blood, else `stealth` only
    /// while needed (ANK 20231031).
    RevealTopCard {
        burn: u8,
        stealth: u8,
    },
    /// Burn library top: if requiring `disc`, +`stealth` this action, else host
    /// burns `burn` blood.
    BurnTopCardByDiscipline {
        disc: &'static str,
        stealth: u8,
        burn: u8,
    },
    /// Reveal top crypt card, shuffle: copy gives `stealth` while needed
    /// (ANK 20231031), else `strength`.
    RevealCryptTopForCopy {
        stealth: u8,
        strength: u8,
    },
    /// Host vampire goes to torpor.
    GoToTorpor,
    LockTarget,
    /// Acting controller discards `Terms::Count` cards at random, replaced.
    ActingControllerDiscardsAtRandom,
    /// Target Methuselah discards n cards at random, drawing back up.
    TargetSeatDiscardsAtRandom(u8),
    // Combat effects (`combat`).
    Strike(StrikeKind),
    Maneuver,
    /// Press now: continue or end opponent's press.
    Press,
    OptionalPress,
    OptionalManeuver,
    /// Per counter, burn 1 pool or remove 1 random ash library card,
    /// announced as a count.
    PoolOrAshCardsPerCounter,
    /// Move target vampire to owner's uncontrolled region as banished.
    TargetToUncontrolled,
    NextRoundManeuver,
    /// Additional strikes this round; `limited` caps at one such source per
    /// round (rulebook "Additional Strikes").
    AdditionalStrikes {
        n: u8,
        limited: bool,
    },
    /// Actor gets strength n this combat (replaces base).
    SetStrength(u8),
    OpposingStrengthMinus(u8),
    /// This combat, opponent cannot use additional strikes or continue presses.
    OpposingNoAdditionalStrikes,
    AggravatedHands,
    AggravatedHandsThisCombat,
    /// Strike rider: once landed, no Fortitude prevention cards this round,
    /// even cycled (LSJ 20050628).
    FortitudeProofStrike,
    /// Strike rider: once landed (dodge stops it, LSJ 20040928), opposing
    /// weapons deal 0 damage this round, own resolution too (ANK 20170519).
    NullifyOpposingWeapons,
    /// Later rounds this combat, burn n blood to prevent opposing initial
    /// strike (`Interrupt::MayPreventForBlood`).
    MayBurnToPreventInitialStrikes(u8),
    OpposingNoDodgeThisRound,
    OpposingNoCombatEndsThisRound,
    /// nR environmental damage each round in strike resolution (dodge or combat
    /// ends too); `close` = close range only.
    EnvironmentalDamage {
        n: u8,
        close: bool,
    },
    /// n environmental damage each round in strike resolution while target card
    /// is in play (RTR 19970630, LSJ 20090616).
    EnvironmentalDamageWhileTarget(u8),
    /// Strike rider: undodgeable; dodge may be played to no effect
    /// (LSJ 20030902-2).
    UndodgeableStrike,
    /// On damage strike reaching, n damage to opposing retainers through dodge
    /// (rules-qa 126.12); `own` hits striker's too.
    RetainerDamageWithStrike {
        n: u8,
        aggravated: bool,
        own: bool,
    },
    /// This round, strikes cannot be dodged; dodge has no effect
    /// (LSJ 20030902-2).
    UndodgeableThisRound,
    /// Strike rider: strike is aggravated (hand or ranged strength strike).
    AggravatedStrike,
    /// Strike rider: on resolution (dodged or not), electronic equipment on
    /// both combatants burns.
    BurnElectronicOnCombatants,
    /// Strike resolves before normal ones (rulebook "First Strike"); listed
    /// after `Strike`, which resets it.
    FirstStrike,
    FirstStrikeThisRound,
    /// Unlock rider: pick ready minion marked for host's blocks until next
    /// unlock (`GameState::unlock_marks`).
    ChooseBlockMark,
    /// On hit, burn opposing ally or n blood from younger vampire; combat ends
    /// if none left (`StrikeKind::CardEffect`).
    LiquefyOnHit(u8),
    /// Weapon hit burns n blood from opposing vampire and lowers its
    /// capacity; weapon burns.
    DistillOnHit(u8),
    /// No strike this round; next round a stand-in offers initial strike
    /// that diablerizes.
    StrikeDiablerizesNextRound,
    DiablerizeOnHit,
    BurnOpposingAllyOnHit,
    /// Strike rider: held until hit, else discarded; `only_one` bars duplicate
    /// on minion (rules-qa 99.2).
    PutOnOpponentOnHit {
        counters: u8,
        only_one: bool,
    },
    /// Put on actor after combat; lost if combat continues (RTR 20020501).
    PutOnActorAfterCombat,
    /// Recruited/employed animal gets +n strength (or retainer damage) and
    /// +life starting life.
    AnimalBoostIfSuccessful {
        n: u8,
        life: u8,
    },
    /// Combat ends once strike resolves, even if dodged (LSJ 20011210-1, -2,
    /// -3) unless `unless_dodged`.
    CombatEndsAfterStrike {
        unless_dodged: bool,
    },
    StrengthThisRound(u8),
    /// +X strength this round, X = actor's votes (priscus ballots
    /// none, RTR 19970630).
    StrengthThisRoundVotes,
    PreventThisRound(u8),
    PreventEachRound(u8),
    /// 1 optional press usable this round only (TOM 19960521).
    PressThisRound,
    /// Actor locks one unlocked card of kind to unlock; none, nothing.
    LockHeldToUnlock(Holding),
    PreventOpposingStrikesThisRound,
    /// Strike with close maneuver: at maneuver, commits round's initial strike
    /// (`Side.committed_card`).
    CommittedStrike(StrikeKind),
    /// Frenzy effect: opponent cannot maneuver close, press to continue, or
    /// (`equipment`) use equipment.
    OpposingRestraint {
        equipment: bool,
    },
    /// This combat, opponent's combat cards (end-of-round too) cost +n blood
    /// (ANK 20191221).
    OpposingCombatCardsCost(u8),
    /// This combat, no frenzy cards on vampire; used ones canceled.
    FrenzyShield,
    /// This combat, damage beyond 1st landed each round is prevented
    /// (`aggravated` too).
    FleshOfMarble {
        aggravated: bool,
    },
    /// 1 unpreventable environmental damage to combatants and retainers before
    /// range each round; `escalate`: +1 per round.
    WeatherDamage {
        escalate: bool,
    },
    /// Prevent up to n damage to target minion or retainer in combat.
    PreventOnTarget(u8),
    /// As `PreventOnTarget`, up to X + n.
    PreventOnTargetXPlus(u8),
    PreventNonAggravatedOnTarget(u8),
    /// Equip named card from hand for X blood; not an action (LSJ 20080815), so
    /// no action reduction (LSJ 20090115-1).
    EquipNamed,
    /// Named card costs `pool` less pool or `blood` less blood.
    NamedCardOff {
        pool: u8,
        blood: u8,
    },
    OptionalCloseManeuver,
    /// If blocked, damage to vampires in combat is aggravated (PIB 20150603-1);
    /// `cancel`: blocker may cancel attempt.
    DawnOperation {
        cancel: bool,
    },
    /// If not blocking, put on actor after resolution (one per vampire).
    PutOnActorIfNoBlock,
    /// If blocking, put on acting minion under user's control.
    PutOnActingIfBlocks,
    /// If not blocking, burn n blood before resolution; earlier blocks do not
    /// count (ANK 20230319).
    BurnIfNoBlock(u8),
    /// If blocked, blocker's controller burns n pool before block resolution.
    BlockerControllerBurnsPool(u8),
    /// Blood toll to attempt block (ally has none to pay).
    BlockTollBlood(u8),
    LockAttempting,
    /// Queue combat with attempting blocker after block, or after resolution if
    /// `after_resolution` (ANK 20250614; rules-qa 53.3).
    QueueCombatWithAttempting {
        after_resolution: bool,
    },
    /// On successful bleed, put on actor after resolution (one per vampire).
    PutOnActorIfBleedSuccessful,
    /// On successful bleed, actor may burn n blood after resolution to draw a
    /// crypt card (`Choice::DrawCrypt`).
    CryptForBloodIfBleedSuccessful(u8),
    /// +1 counter after successful bleed by own path vampire, -1 after
    /// unsuccessful (`Hook::OwnBleedEnds`).
    BleedOutcomeCounters,
    /// Add card's pending bleed gain before counters burn.
    TakeBleedGain,
    /// Remove 2 named copies from prey's ash at resolution (else fizzles),
    /// then hunt at +n.
    PreyAshPairHunt(u8),
    /// Slave locks to take clan master's blocked combat, acting unlocked
    /// (rulebook "Slave"; `ActionCtx::slave`).
    SlaveTakesCombat,
    /// If blocked, block resolves as host's combat with locking blocker
    /// (`ActionCtx::stand_in`).
    StandInIfBlocked,
    /// After own minion phase, host burns and top crypt card goes uncontrolled
    /// (`Hook::MinionPhaseEnd`).
    BurnHostCryptTopOut,
    /// Strike rider: damage stays normal regardless of aggravation.
    NeverAggravatedStrike,
    UnpreventableIfBlackHand,
    /// Card enters with blood counters equal to target capacity at resolution.
    CountersFromTargetCapacity,
    ActingAbstains,
    /// Referendum fails if calling card requires a title.
    FailIfTitleRequired,
    /// This combat, each replacement draws an extra card then discards to hand
    /// size (copies stack).
    ExtraDrawPerReplacementThisCombat,
    /// Unlock rider: burn card; each other seat picks own vampire <= host cap
    /// (or controller if ready `chooser_clan`), all to torpor.
    Purge {
        chooser_clan: &'static str,
    },
    /// Raise target retainer life to its version's starting life (including
    /// zombie bonuses).
    RetainerToStartingLife,
    HostLeavesTorpor,
    /// Burn X counters from this card to reduce bleed by X (ability terms).
    ReduceBleedX,
    HuntBonusThisAction(i8),
    /// As `PutOnActorNow`, stacking without one-per-vampire limit.
    PutOnActorNowStacking,
    /// Effect-only card carrying mode's layers on vampire while actual card is
    /// in ash heap (rules-qa 68.12).
    LastingOnActor,
    /// Action card hunt at 1 + n blood (hunt bonuses included).
    HuntAt(u8),
    /// After successful hunt, call blood hunt referendum on actor
    /// (no diablerie).
    BloodHuntIfHuntSuccessful,
    BurnLibraryTop(u8),
    /// Fetch playable mage ally from library/hand at resolution, paying cost
    /// (`Interrupt::AllySearch`).
    SearchMageAlly,
    /// May gain n pool (`Interrupt::MayGainPool` /
    /// `Interrupt::MayGainPoolForCard`).
    MayGainPool(u8),
    HandSizeUntilDiscard(u8),
    /// After successful bleed, n unpreventable damage to each of bled seat's
    /// Anarchs (torpor too).
    DamageBledAnarchs(u8),
    /// If blocking, actor's strike cards cost +n blood/life in combat.
    StrikeTollIfBlocks(u8),
    SectInterceptThisAction(Sect, i8),
    /// On successful bleed, unlock for n blood next discard phase
    /// (`Choice::UnlockForBlood`), clan re-checked.
    DiscardUnlockIfBleedSuccessful {
        clan: &'static str,
        blood: u8,
    },
    /// At combat end with only one combatant ready, opponent's controller
    /// burns n pool.
    OpposingBurnsPoolIfOneReadyAfterCombat(u8),
    /// At combat end if opponent not ready, put on actor when legal (one
    /// per vampire).
    PutOnActorIfOpposingNotReadyAfterCombat,
    /// Prey unlock: 1 pool per prey torpid vampire; none, burn this card.
    PreyBurnsPoolPerTorpor,
    /// Put on opposing minion while user keeps control.
    PutOnOpposingKeepControl,
    /// Burn granting card on declare (not a cost; costs paid at resolution,
    /// rules-qa 54.4).
    BurnSourceOnDeclare,
    /// Once this round, burn n blood for 1 maneuver to close range.
    CloseManeuverForBlood(u8),
    /// Once this round, burn n blood for 1 maneuver either way.
    ManeuverForBlood(u8),
    HandStrikeDamageThisCombat(u8),
    /// This combat, actor cannot cancel frenzy cards or press to end.
    NoFrenzyCancelNorEndPress,
    /// Treat aggravated damage as normal this round; `lock` locks a card for
    /// action; `outside_combat` once per effect (rules-qa 122.96).
    AggravatedAsNormal {
        lock: Option<Holding>,
        outside_combat: bool,
    },
    /// This round's hand strike +X, X = actor's cards of this holding.
    HandStrikeBonusPerHeld(Holding),
    HandSizeThisCombat(u8),
    /// Chosen Sabbat vampire fights actor before referendum, which proceeds
    /// only if actor stays ready (rules-qa 54.1).
    YawpCourtCombat,
    /// Put combat card on vampire at resolution, usable for rest of combat.
    PutOnActorNow,
    /// Aim: if strike deals damage, +n of its kind; `no_press` bars opposing
    /// press this round (rules-qa 55.1).
    AimExtraDamage {
        n: u8,
        no_press: bool,
    },
    /// Opposing controller may discard n combat cards to cancel as played.
    CancelableByDiscardingCombat(u8),
    /// Up to n opposing vampire blood to card; returns on end burn if
    /// `back_after_combat`, else recorded.
    OpposingBloodOntoCard {
        n: u8,
        back_after_combat: bool,
    },
    /// 3 counters reset per card played; each press burns 1 for non-combatant
    /// continue press (LSJ 20040521) first (ANK 20200525-1); burns at end.
    TrapPresses,
    /// Like 3-counter press trap, as vampire's press (mandatory unless
    /// `optional`); no equipment this combat.
    BeastPresses {
        optional: bool,
    },
    /// Remove named ash ally from game for n life to target zombie ally.
    EatAshAllyToTarget(u8),
    /// Remove acting ally from game at resolution to burn target ally or
    /// retainer (rules-qa 55.4).
    RemoveActorToBurnTarget,
    /// Cap pool burned by this bleed at n; bleed amount itself unchanged.
    BleedPoolCap(u8),
    /// Acting controller burns n pool if not ready at action end.
    BurnPoolAtEndIfNotReady(u8),
    /// Look at and reorder top n library cards, then unlock if set.
    ReorderTop {
        n: u8,
        unlock: bool,
    },
    /// Reorder top n library cards; if `may_bottom`, user may bottom them.
    ReorderTopOfLibrary {
        n: u8,
        may_bottom: bool,
    },
    /// After resolution, actor may burn n blood to unlock acting ally.
    UnlockActingForActorBlood(u8),
    /// +n life to target ally up to starting life; marks hunting ground used.
    HuntingGroundLife(u8),
    /// Successful equip action unlocks acting minion at end of turn.
    EquipActionUnlocksEndOfTurn,
    /// After combat with another own vampire of clan, enter combat with
    /// opposing minion (ANK 20221202).
    MayJoinCombat(&'static str),
    /// Unlock: burn X pool (X = Gehenna events in play, min 1) or burn card.
    BurnPoolPerGehennaOrSelf,
    /// Burn 1 counter to make newly influenced vampire Anarch
    /// (`Hook::OwnVampireInfluenced`).
    MayMakeAnarchForCounter,
    /// Anarch's controller may move n bank blood to an own uncontrolled vampire
    /// (`Hook::CombatOpponentOfAnarchLeft`).
    AnarchControllerMayBloodToUncontrolled(u8),
    /// Lock card for 1 torture counter on opposing vampire sent to torpor
    /// (`Hook::OwnNonCamarillaSendsToTorpor`).
    MayLockForTorture,
    /// Host ally burns n life as own text cost, not a blood cost
    /// (advanced rules 5.5.1).
    HostBurnLife(u8),
    /// Target burns n blood or life; ally at 0 burns (rules-qa 73.5).
    TargetBurnLife(u8),
    /// As `EndBlockedAction`, leaving acting minion locked.
    EndBlockedActionLocked,
    /// Blocked action continues as if unblocked after its resolution.
    ContinueAfterResolution,
    UnlockForBloodIfSuccessful(u8),
    /// Unlock rider: host burns n blood (all or nothing) or burns, else card
    /// moves to another justicar/IC or burns (rules-qa 49.4).
    HostBurnsBloodOrBurnedThenMoves(u8),
    /// Unlock rider: host burns n blood or is burned (controller's choice;
    /// burns if fewer).
    HostBurnsBloodOrIsBurned(u8),
    /// Unlock rider: host burns n blood or this card burns
    /// (controller's choice).
    HostBurnsBloodOrThisBurns(u8),
    /// Target minion locks and skips its next unlock.
    Stun,
    StunHost,
    /// Each seat from player looks at top n crypt cards, moves 1 to
    /// uncontrolled, bottoms rest.
    EachCryptTopPick(u8),
    /// Reveal and bottom own top crypt card; +1 vote if older vampire.
    RevealCryptTopVoteIfOlder,
    /// +n transfers for this turn's influence phase from minion phase.
    TransfersThisTurn(u8),
    TitledCannotBlock,
    /// Target Methuselah locks the ready unlocked minion named on play.
    TargetLocksReadyUnlocked,
    /// Steal location; one on a minion moves to an own minion (RTR
    /// 19960112, 19980623).
    StealLocation,
    /// Steal target minion for good, cards following (or ally into contest).
    StealTargetVampire,
    /// Actor may burn n blood to move stolen vampire ready: an effect, not cost
    /// (ANK 20210226).
    StolenToReadyForBlood(u8),
    BurnTargetMinion,
    /// Burn target on actor's second such action in a later turn (ANK 20170202;
    /// `Minion::progress`).
    BurnTargetOnSecondAction,
    /// Granted burn alternative: shuffle granting card into owner's library.
    ShuffleSourceIntoLibrary,
    /// Empty: burn card, raise matching ash ally as inferior, free, able to act
    /// (LSJ 20100204).
    RaiseAllyWhenEmpty(&'static [CardFilter]),
    /// Move named ash vampire to own uncontrolled region if still there.
    AshVampireToUncontrolled,
    /// Put named ash ally in play locked, inferior/free (LSJ 20100204;
    /// rules-qa 41.6).
    AllyFromAshLocked(&'static [CardFilter]),
    /// Remove ash ally named at play (`PlayCtx::ash`) for n blood (and unlock).
    EatAshAlly {
        blood: u8,
        unlock: bool,
    },
    /// At `at` counters, burn card and controller gains `pool` pool
    /// (rules-qa 32.7).
    AtCountersBurnAndGain {
        at: u8,
        pool: u8,
    },
    GainMasterPhaseAction,
    /// Burn X pool from ability terms; 0 pool ousts.
    PayPoolX,
    MethuselahVotesX {
        per: u8,
        favor: bool,
    },
    BloodToTargetFull,
    /// Remove target for pool: vampire capacity or ally printed cost (none with
    /// X cost, ANK 20170716).
    RemoveTargetForPool,
    /// Target's controller may burn n pool to cancel card as played.
    CancelableForPoolByTargetController(u8),
    MoveBloodXToUncontrolledTarget,
    ContinuePressForOwnCombatant,
    DrawThenDiscardDown(u8),
    /// If attempting minion does not block, controller burns 1 pool
    /// after resolution.
    PoolIfAttemptingDoesNotBlock,
    /// Target vampire may burn 1 blood for +1 intercept once this action
    /// (rules-qa 79.2).
    TargetBurnsBloodForIntercept,
    RemoveCountersX,
    AddVotesX,
    /// Pool lost to successful bleed by acting seat's `clan` vampire goes
    /// here as counters.
    CountersFromOwnBleed(&'static str),
    TargetBloodToPool(u8),
    PoolToTargetBlood(u8),
    CounterToTargetBlood,
    /// Search crypt for copy of named vampire, revealed, into uncontrolled.
    CryptNamedToUncontrolled(&'static str),
    UnlockActing,
    /// Action's card costs n less blood during this action.
    ReduceActionBlood(u8),
    /// Pay action's equipment with X counters from this card.
    PayActionWithCountersX,
    /// Move n pool to counters and add m counters from bank.
    PoolToCounterPlusBank {
        pool: u8,
        bank: u8,
    },
    /// Enter with 1 counter per own `clans` vampire and `allies` ally (each
    /// once); burn at 0.
    EnterWithCountersPerOwn {
        clans: &'static [&'static str],
        allies: &'static [crate::library::Label],
    },
    /// Enter with 1 counter per own Anarch; no burn at 0.
    EnterWithCountersPerOwnAnarch,
    /// Store picked hand cards face up out of play, replaced (rules-qa 37.1).
    StorePickedFromHand,
    /// Card remembers uncontrolled target (`CardInPlay::chosen_crypt`).
    ChooseUncontrolledTarget,
    /// Move remembered uncontrolled vampire ready with counters
    /// unless contesting.
    ChosenUncontrolledToReady,
    /// Move n bank blood to uncontrolled vampire picked by terms
    /// (ANK 20190311).
    BloodToPickedUncontrolled(u8),
    /// Move picked uncontrolled vampire ready, keeping counters and cards
    /// (LSJ 20100206-2).
    PickedUncontrolledToReady,
    /// Search up to n library cards face down to research area, then shuffle
    /// (`Interrupt::ResearchSearch`).
    SearchLibraryToResearch(u8),
    /// Move up to n blood from hunter to counters; burns at `burn_at`.
    HunterBloodToCounters {
        n: u8,
        burn_at: u8,
    },
    /// On recruit success, attach from ash (else nothing, ANK 20220805) with
    /// +`life` life (`lock` locks ally).
    PutOnRecruitedIfSuccessful {
        life: u8,
        lock: bool,
    },
    /// Target and second target lock and skip next normal unlock.
    LockTargetsSkipUnlock,
    /// Enter under `to`'s control; move 1 `of` card from their ash face up onto
    /// this (`Interrupt::StoreFromAshOf`).
    GiveHold {
        to: Recipient,
        of: crate::library::CardType,
    },
    /// Discard copy of stored card from hand, replaced.
    DiscardStoredCopy,
    /// Move `least`..=`max` actor blood to counters at resolution; burns at
    /// `burn_at` (rules-qa 111.13; `Interrupt::BloodToCardUpTo`).
    ActorBloodToSourceCardUpTo {
        least: u8,
        max: u8,
        burn_at: Option<u8>,
    },
    /// Attach to target card, then store matching hand card face up
    /// (`Interrupt::StoreOwnHand`).
    PutOnTargetCardStoring(CardFilter),
    /// Use stored ammo as if played from hand on host gun, paying pool.
    LoadGunFromStore,
    /// Store 1 hand card face down on play, replaced
    /// (`Interrupt::StoreOwnHand`).
    StoreFromOwnHand,
    /// Store X matching hand cards (`Terms::HandCards`, all if fewer) face
    /// down, unreplaced (PIB 20150428).
    StoreFromHandX(CardFilter),
    /// Swap picked hand card with stored card, neither replaced (PIB 20150224).
    SwapPickedWithStored,
    /// Own vampires of clan play stored cards as if from hand.
    PlayableFromStore(&'static str),
    /// Card played from here is removed from game when burned.
    StoredRemovedWhenBurned,
    /// Controller names a library card in prey's ash heap to move onto this.
    StoreFromPreyAsh,
    /// Move own ash library card face down onto this at resolution, seen by all
    /// (ANK 20200523).
    StoreFromOwnAsh,
    /// Move a card stored on this location to library top.
    StoredToLibraryTop,
    /// Referendum fails and polling ends.
    FailReferendum,
    /// Put 1 own corruption counter on target; at target capacity/cost, burn
    /// them to steal it.
    CorruptTargetMayStealAtCapacity,
    /// Methuselah locks an oldest own vampire of clan (their pick on tie;
    /// locked legal, LSJ 20010508).
    LockOldestOfClan(&'static str),
    /// Put this card on opposing minion now, layers active while there
    /// (rules-qa 47.1).
    PutOnOpponent,
    /// Send opposing vampire to torpor or burn opposing ally.
    OpponentToTorporOrBurned,
    DamageOpponentNow(u8),
    /// Unlock rider: roll d6, apply matching `(low, high, effects)` row until
    /// controller's next unlock.
    UnlockDieRoll(&'static [(u8, u8, &'static [Lasting])]),
    /// Look at random predator hand card; may burn 1 blood to swap with
    /// predator ash (`Interrupt::ExchangeLooked`).
    LookAtRandomPredatorHandMayExchange,
    /// On success, n damage to each `sect` vampire target seat controls.
    DamageSeatSectVampires {
        sect: Sect,
        n: u8,
    },
    /// Ability cost: lock X unlocked cards of kind on host (ability terms).
    LockHostHeldX(Holding),
    /// Flip coin: heads, +n bleed this action.
    CoinFlipBleed(u8),
    /// Blocker's controller plays with open hand in resulting combat.
    BlockerControllerOpenHand,
    /// On success, target unlocks and acting seat steals it until end of turn.
    UnlockAndControlTargetUntilEndOfTurn,
    /// Look at random prey hand card; prey discards if matching `discard_if`,
    /// replaced (rules-qa 71.8).
    LookAtRandomPreyHandCard {
        discard_if: Option<CardFilter>,
    },
    /// Named ready own vampire burns 1 blood; acting minion gets +1 stealth.
    NamedPaysForStealth(&'static str),
    /// All vampires of clan get +n bleed for rest of turn (LSJ 20030811).
    ClanBleedThisTurn(&'static str, u8),
    /// n unpreventable damage to each combatant before range from outside,
    /// mended together (ANK 20170930).
    DamageEachCombatantBeforeRange(u8),
    /// n unpreventable damage now on minion opposing user's combatant from
    /// outside combat.
    DamageOpposingOwnCombatantNow(u8),
    /// Combatant deals n damage to opponent before range, mended as
    /// window closes.
    PreRangeDamage(u8),
    /// Strike prevents n damage from opposing strike as they resolve.
    ShieldFromOpposingStrike(u8),
    /// Opposing minion with Celerity may burn n blood to prevent all strike
    /// damage (not a cost, ANK 20210226).
    OpposingCelerityMayBurnToPrevent(u8),
    /// Additional strike usable only for `kind` (none if object gone);
    /// `limited` caps at 1/round.
    AdditionalStrikeOnly {
        kind: StrikeKind,
        limited: bool,
    },
    /// Burn X blood for X additional strikes (effect, not cost, ANK 20210226).
    AdditionalStrikesX {
        limited: bool,
    },
    /// Actor burns X blood from play terms: effect, not cost (ANK 20210226).
    ActorBurnsBloodX,
    /// Actor burns n blood as cost of an in-play ability.
    ActorBurnsBlood(u8),
    /// Target weapon's strike at +n damage with its limit/riders
    /// (`Engine::weapon_strike_plus`; spec §4.10.4).
    WeaponStrikePlus(u8),
    /// As `WeaponStrikePlus` with maneuver: commits initial strike at maneuver
    /// (`CommittedStrike`).
    CommittedWeaponStrikePlus(u8),
    /// Card in play counts as melee weapon equipment.
    BecomesWeapon,
    /// Card in play counts as a gun (`cards::is_gun`).
    BecomesGun,
    NoLockForBlock,
    /// Minion attempting block burns n blood (up to what it has).
    AttemptingBurnsBlood(u8),
    AttemptingToTorpor,
    /// Action ends before resolution (RTR 20180719): no NRA unless blocked &
    /// continued (ANK 20211015), still taken (ANK 20210124).
    CancelAction,
    /// Each Methuselah with a vampire holding torture counters burns n pool.
    TortureBurnPool(u8),
    /// n damage to acting vampire after resolution out of combat, once
    /// per action.
    WatchDamagesActing(u8),
    /// Before combat ends, start new combat (LSJ 19980109, RTR 20020501); no
    /// would-end riders after (ANK 20191219).
    QueueCombatWithOpponent,
    /// New combat between action's last combatants in after-resolution.
    QueueCombatWithLast,
    /// Unlock rider: active Methuselah burns 1 pool per hunting
    /// ground controlled.
    BurnPoolPerHuntingGround,
    OpponentOpenHandThisCombat,
    /// Blocks rider: acting minion burns n blood/life before combat and any
    /// other effect (ANK 20210627).
    ActingBurnsBloodOrLife(u8),
    ActingBurnsBlood(u8),
    GainEdge,
    /// Marker: acting vampire torpors if this political action's referendum
    /// fails or is canceled.
    TorporIfReferendumFails,
    /// Gain `even` blood if controller's pool is even, else burn `odd`.
    BloodByPoolParity {
        even: u8,
        odd: u8,
    },
    BurnHostVampire,
    ActorLeavesTorpor,
    TargetToTorpor,
    /// Each other Methuselah discards n random cards (replaced); action
    /// directed at each.
    EachOtherDiscardsAtRandom(u8),
    /// Each other seat clockwise locks an unlocked ready younger vampire;
    /// directed at each.
    EachOtherLocksYoungerVampire,
    /// Steal `steal` blood from 1+ torpid vampires (younger unless Gehenna in
    /// play); `clan` draws ash card per blood.
    StealFromTorpid {
        steal: u8,
        younger: bool,
        clan: &'static str,
    },
    /// Host-blocked rider: blocking vampire burns n blood before block
    /// resolution (`younger_only` filter).
    BlockerBurnsBlood {
        n: u8,
        younger_only: bool,
    },
    AddCounterToTargetCard(u8),
    /// Put 1 vandal counter on target card (`Engine::settle_bound_burns`).
    VandalCounterOnTargetCard,
    /// Move 1 counter from target investment card to own pool; burns card if
    /// empty and text says.
    TargetCardCounterToPool,
    BurnOwnCorruptionFromTarget(u8),
    /// Actor gains n blood if vampire with >= `min` at resolution
    /// (ally nothing, D16).
    ActorGainsBloodIfAtLeast {
        min: u8,
        n: u8,
    },
    /// Enter play with `per` * X + `plus` counters; burns at once if 0.
    EnterWithCountersPerX {
        per: u8,
        plus: u8,
    },
    /// Host's controller discards hand (replaced on rider, drawn up
    /// on ability).
    DiscardHand,
    /// Another ready own vampire burns `blood`, or controller burns `pool`
    /// (`Interrupt::BloodOrPool`).
    OtherVampireBloodOrPool {
        blood: u8,
        pool: u8,
    },
    /// Look at target seat's hand, discard <= n matching cards, replaced.
    DiscardUpToFromTargetHand(u8, CardFilter),
    /// Methuselah who played this card burns n pool.
    GehennaPlayerBurnsPool(u8),
    /// Controller of target card's host takes control of this card.
    TargetHostControllerTakesControl,
    /// Weapon strike rider: aggravated against clan, read as strike lands.
    AggravatedAgainstClan(&'static str),
    /// Weapon strike rider: imbued striker gets +X (X it was equipped with).
    ImbuedStrikesPlusX,
    /// Mode-specific conviction cost (`conviction_cost`).
    ConvictionCost(u8),
    /// 2 close rounds ready with 5 convictions burn this and opposing monster
    /// at 2nd press; else burn 1 conviction at end.
    Expiate,
    /// Burn target melee weapon (or this card, put on actor first) for action.
    CleaveWeapon,
    /// Weapon rider: not burned by weapon-cleaving effect.
    SparedByCleave,
    /// If two discarded cards match (`X == 1`), each other hand size -n
    /// until next unlock.
    OthersHandSmallerIfSame(u8),
    /// Fetch matching crypt vampire (revealed) to uncontrolled with bank
    /// `blood`, or decline (`younger`, `max_level`, `scarce`, `with`).
    CryptClanToUncontrolled {
        clan: Option<&'static str>,
        blood: u8,
        younger: bool,
        max_level: Option<(&'static str, u8)>,
        scarce: bool,
        with: Option<&'static str>,
    },
    /// Distribute all n bank blood one at a time among own uncontrolled
    /// vampires of clan.
    BankBloodAmongUncontrolled {
        n: u8,
        clan: &'static str,
    },
    /// Move named ash ally to ready region unlocked with starting life
    /// (ANK 20180509).
    RaiseNamedAllyFromAsh(&'static str),
    /// Shuffle hand into library and draw up; draws are replacements
    /// (ANK 20180925-1).
    ShuffleHandDrawUp,
    PreyUncontrolledBloodToPool(u8),
    /// Entry rider: distribute up to n blood to uncontrolled vampires of clan
    /// before contest (LSJ 20080526).
    DistributeToUncontrolled {
        n: u8,
        clan: &'static str,
    },
    /// Remove n cards from target seat's ash heap at once (LSJ
    /// 20090710, PIB 20120525).
    RemoveBleedTargetAshCards(u8),
    /// Prey unlock rider: per location in unlock order, burn n pool or burn
    /// location (ANK 20200629).
    PreyPaysOrBurnsLocations(u8),
    /// Each other seat's unlock: burn n pool or lose next influence transfers
    /// (`Interrupt::PoolOrNoTransfers`).
    BurnPoolOrNoTransfers(u8),
    /// Search library for matching card to hand (`Interrupt::LibraryToHand`),
    /// discard down; `shown` reveals (PIB 20121028).
    SearchLibraryToHand {
        filter: CardFilter,
        shown: bool,
    },
    /// As `SearchLibraryToHand`, or put found haven on actor paying cost
    /// (`Interrupt::PutFoundOn`).
    SearchLibraryToHandOrHavenOnActor(CardFilter),
    /// Hands of seats with ready `clan` vampire visible until next action ends.
    PeekHandsOfReadyClan(&'static str),
    /// Mark target's bleed toll for host (`GameState::unlock_marks`).
    MarkBleedToll,
    /// User's next decision may play a combat card from ash heap.
    PlayCombatFromAsh,
    /// Move named ash cards (aside from current) to library top; skip gone
    /// cards (LSJ 20090722).
    SudarioRefraction,
    HostBleedThisTurn(u8),
    /// Unlock rider: lock this card or burn n pool, controller's choice.
    LockOrBurnPool(u8),
    /// Entry rider: draw 1 crypt card.
    DrawCryptOnEntry,
    /// On entry, choose a Blood Brother circle from crypt
    /// (`Interrupt::ChooseCircle`).
    ChooseCircleOnEntry,
    /// Entry rider: burn n blood or be burned after excess drains
    /// (LSJ 20051126).
    BurnsBloodOrIsBurnedOnEntry(u8),
    LockBlocker,
    /// Lock picked Blood Brothers (`Terms::CirclePicks`).
    LockPicks,
    /// +1 stealth per picked Blood Brother.
    StealthPerPick,
    /// On success, unlock up to n picked Blood Brothers.
    UnlockPicksIfSuccessful(u8),
    /// Each picked Blood Brother burns 1 blood.
    PicksBurnBlood,
    /// +1 bleed (limited) per picked Blood Brother.
    BleedPerPick,
    /// +1 bleed (limited) per 10 cards in bled Methuselah's ash heap.
    BleedPerTargetAshTens,
    /// +1 bleed (limited) per own ready vampire of actor's enslaving clan.
    BleedPerEnslavingReady,
    /// Other Blood Brother gets n limited additional strikes each round
    /// after normal pair.
    AdditionalStrikesEachRound(u8),
    /// 1 optional press this round, only to continue combat.
    ContinuePressThisRound,
    /// Strike unusable vs minion with flight, still aimed at its retainers
    /// (LSJ 20060509).
    NotAgainstFlight,
    /// 1 optional press this round, only to end combat (TOM 19960521).
    EndPressThisRound,
    OpposingBurnsBlood(u8),
    /// If opposing strike is hand strike and cap <= `cap`, opponent burns n
    /// blood (LSJ 20090528-1).
    OpposingHandStrikerBurns {
        n: u8,
        cap: u8,
    },
    /// Opponent cannot maneuver this round, including strike maneuvers.
    OpposingNoManeuverThisRound,
    /// This combat, opponent cannot maneuver/continue-press; non-CE strikes
    /// cost +1 blood/life.
    OpposingImprisoned,
    /// This combat, hand/melee/retainer damage taken also hits striker or
    /// retainer, prevented or not.
    ReflectsDamageThisCombat,
    /// Opponent gets no initial strike or its maneuver this round; additional
    /// strikes stay (LSJ 20001126).
    OpposingNoInitialStrikeThisRound,
    /// This combat, opponent plays no strike cards, even for maneuvers
    /// (ANK 20210928-2).
    OpposingNoStrikeCardsThisCombat,
    /// n environmental damage on opponent in this round's strike
    /// resolution, dodged or not.
    EnvironmentalDamageThisRound(u8),
    /// Prevent half (rounded up) of opposing strike's damage; twice blocks all.
    PreventHalfStrike,
    /// Each later opposing strike this combat is half prevented, rounded up.
    HalveOpposingStrikesThisCombat,
    /// This combat, +n damage on vampire's damaging strikes
    /// requiring `discipline`.
    DisciplineStrikeDamageThisCombat {
        discipline: &'static str,
        n: u8,
    },
    /// Immune to frenzy cards for rest of combat; earlier ones stay
    /// (LSJ 20040210).
    FrenzyImmuneThisCombat,
    /// Discard X matching hand cards one by one, replaced after all chosen
    /// (LSJ 20060215).
    DiscardChosenX(CardFilter),
    /// X environmental damage on opponent in this round's strike resolution.
    EnvironmentalDamageThisRoundX,
    /// n unpreventable damage on opponent in this round's normal strike
    /// resolution if reached (ANK 20211130).
    ResolutionDamageThisRound(u8),
    /// Reveal top `n` library cards; another copy cancels card (cost paid,
    /// minion takes `damage` unpreventable; LSJ 20081120-2), copies burn.
    RevealTopForCopy {
        n: u8,
        damage: u8,
    },
    /// Frenzy: this combat, strikes/damaging effects vs opponent deal +n damage
    /// (RTR 19960221, ANK 20181128).
    OpposingTakesMoreThisCombat(u8),
    /// Frenzy: opponent's strikes cost +n blood/life (LSJ 20070829-1,
    /// 20090703); may decline to strike.
    OpposingStrikeTollThisCombat(u8),
    /// 1 optional maneuver usable any round of this combat.
    CombatManeuver,
    BurnAtCombatEnd,
    /// With `PutOnActorNow`: burn card as the action ends.
    BurnAtActionEnd,
    /// Striker also takes n environmental damage (`aggravated`, `close_only` at
    /// any range if false, LSJ 19970801).
    StrikeSelfDamage {
        n: u8,
        close_only: bool,
        aggravated: bool,
    },
    OwnReadyVampiresBloodToPool,
    /// After round, actor locks and fights opponent with `bar` in round 1
    /// (`maneuver` optional).
    CoordinateAttack {
        maneuver: bool,
        bar: FirstRoundBar,
    },
    /// Before combat, picked Blood Brothers move 1 blood to acting or cancel;
    /// +X strength/cap and `prevent`.
    CoagulateFromPicks {
        prevent: bool,
    },
    /// Picked Blood Brothers burn 1 blood or no effect; +X intercept and
    /// `borrow` Disciplines for action.
    CircleIntercept {
        borrow: bool,
    },
    /// Gain X + 1 blood, X = all ready unlocked Blood Brothers of actor's
    /// circle at resolution.
    GainPerUnlockedCircleMember,
    /// Add 1 blood to each uncontrolled Blood Brother of actor's circle.
    BloodToUncontrolledCircle,
    /// Move blood (and `equipment`) among own Blood Brothers of host's circle
    /// (`Interrupt::CircleBlood`).
    CircleBloodMoves {
        equipment: bool,
    },
    /// +n stealth if user controls target card/minion, read with stealth.
    StealthIfOwnTarget(u8),
    NoDisciplineCardsThisAction,
    /// Player gains no Edge this action (burned instead).
    NoEdgeThisAction,
    /// Dominate/Presence reactions ignore actor this action; `superior`: combat
    /// foes cannot play them.
    PerfectClarity {
        superior: bool,
    },
    /// Chosen vampires fight (prey's first, LSJ 20070319); sole ready
    /// survivor gains n blood.
    TauntCombat(u8),
    /// Each Methuselah reveals top crypt card; vampire's cost is its capacity.
    PetraResonance,
    /// Controller's unlock: every Anarch burns 1 blood or turns Camarilla; each
    /// ally burns 1 life.
    AnarchsBloodOrCamarillaAlliesBurn,
    /// User burns pool for this bleed instead of target; card remembers target
    /// (`CardInPlay::against`).
    TakeBleedForTarget,
    /// Burn card: remembered Methuselah burns pool for this bleed instead
    /// of controller.
    BleedToRemembered,
    /// Canceled card cannot be played again this turn.
    BarCanceledThisTurn,
    /// Minion whose card was canceled cannot play it again this turn.
    BarCanceledForActorThisTurn,
    /// Next cancel played against another seat's minion card is canceled
    /// (`Engine::open_as_played`).
    CancelShield,
    /// Host gets +n votes (burned in polling step).
    HostVotes(u8),
    /// Target gains the blood actor just gained (`Terms::ActorGain`).
    TargetGainsActorGain,
    /// Host may block and play Auspex reactions as if unlocked this action.
    HostAsIfUnlockedForAuspex,
    CountersToPool,
    CounterToPool,
    CryptTopToUncontrolled,
    BurnRangedWeaponsOnTarget {
        except: &'static str,
    },
    /// Weapon rider: bearer takes n environmental damage once/combat if strike
    /// resolves (LSJ 19970801, 19981006, 20100310).
    BearerDamageOncePerCombat(u8),
    /// Weapon rider: burn 1 counter per damage dealt (prevented too);
    /// card burns at 0.
    CountersPerDamage,
    /// Employ terms-named retainer from hand on actor (reqs/cost apply, not
    /// an action).
    EmployNamed,
    /// Strike usable at every strike choice this round, additional strikes
    /// included (ANK 20220207).
    RoundStrike(StrikeKind),
    StrikeOnceEachRound(StrikeKind),
    /// Prevent n non-aggravated damage each round this combat (never aggravated
    /// even as normal, LSJ 20040812-2).
    PreventNonAggravatedEachRound(u8),
    /// Prevent up to n damage (aggravated included).
    Prevent(u8),
    /// Prevent up to X + n damage (aggravated included).
    PreventXPlus(u8),
    PreventNonAggravated(u8),
    PreventAggravated(u8),
    OnlyHandStrikes,
    NextRoundClose,
    /// Would-end replacement: start a new round instead.
    NewRound,
    GainBloodLostByOpponent,
    /// Blocked action continues free after combat unless kind is listed.
    ContinueFreeAfterCombat(&'static [ActionKind]),
    /// CE strike rider: opponent burns n blood/life; lost if dodged or
    /// continued (LSJ 19980526, RTR 20020501; 0 dmg, LSJ 20080226).
    BurnAfterCombat(u8),
    /// Strike rider (CE): blocked actor may burn `blood` after combat to
    /// continue at +`stealth` (spec §4.9.2).
    ContinueAfterCombat {
        blood: u8,
        stealth: u8,
    },
    /// Strike rider (CE): at close range, n unpreventable damage after combat
    /// unless dodged or continued.
    DamageAfterCombatIfClose(u8),
    /// Close and undodged: n unpreventable environmental damage at press step
    /// (`each_round`, `vampire_only`; LSJ 20010312).
    PressDamageIfClose {
        n: u8,
        each_round: bool,
        vampire_only: bool,
    },
    /// After combat at close range, stun opponent unless dodged (LSJ 20070124)
    /// or continued (RTR 20020501).
    StunAfterCombatIfClose,
    /// After combat (`close_only`, undodged), burn `blood` to attach (`lock`,
    /// `only_one`; RTR 20041202, ANK 20180420-1, rules-qa 99.2).
    PutOnOpponentAfterCombat {
        blood: u8,
        lock: bool,
        close_only: bool,
        only_one: bool,
    },
    /// Set round range (skip determine range) only if no prior effect set it
    /// (PIB 20120214).
    SetRange(crate::combat::Range),
    /// Pending normal damage of opposing strike is removed, not prevented.
    ImmuneStrikeNonAggravated,
    /// Pending normal damage of non-strike sources removed as one effect
    /// (rules-qa 38.3).
    ImmuneEffectNonAggravated,
    /// Host's initial strike this round must be this card's (one per round;
    /// rulebook "Determine Range").
    CommitStrike,
    /// Weapon rider after resolution: 1 optional limited strike with this
    /// weapon this round.
    AdditionalStrikeWithSource,
    /// Library top enters as nameless, textless ghoul ally with this body, not
    /// played (LSJ 20040531).
    GhoulFromLibraryTop(crate::library::Body),
    /// Acting Independent gains unique Liaison title (4 votes); younger
    /// holder/claimant yields.
    GainLiaison,
    /// Move 1 blood from target own vampire to another seat's vampire
    /// (their choice).
    GiveBloodToOthers,
    /// Move 1 blood from target to another ready own Anarch
    /// (`Interrupt::GiveBlood`).
    GiveBloodToOwnAnarch,
    BurnUnlessControllerPays(u8),
    /// Target/chosen minion takes n preventable damage out of combat.
    DamageTarget(u8),
    /// Unlock rider: active seat's minions lock unless discarding (except
    /// mortal allies and vampires cap > Gehenna count).
    LockUnlessDiscard,
    /// Unlock rider: with 3+ vampires of a clan, burn one; cap 6+ ignores this
    /// card for rest of game.
    BurnOfCrowdedClan,
    /// After entry, burn all Gehenna events and conviction cards, then torpor
    /// vampires capacity <= n.
    FourthCycle(u8),
    /// Burn 1 pool per other event in play (0 pool ousts).
    PayPoolPerOtherEvent,
    /// Weapon rider: damage is unpreventable, kept apart from pending damage.
    UnpreventableStrike,
    /// Weapon rider: on landing on vampire, moves onto it as other mode;
    /// dodged, stays (ANK 20220923).
    BecomesOnOpponent,
    /// Once per combat, prevent up to n gun strike damage, 1 point per use,
    /// rest kept (rules-qa 10.3).
    PreventGunStrikeAllowance(u8),
    PreventNonGun(u8),
    /// Cost: discard n random cards from hand, replaced.
    DiscardAtRandom(u8),
    /// Actor gets +n strength added each round this combat.
    StrengthThisCombat(u8),
    /// Weapon rider on strike choice: 1 optional continue press/combat, kept if
    /// dodged/unresolved (rules-qa 10.4).
    ContinuePressEachCombat,
    /// On success, equip matching library equipment as normal (spec §1.14.1).
    SearchEquip(&'static [CardFilter]),
    /// As `SearchEquip` at no cost; still an equip action (TOM 19960130).
    SearchEquipFree(&'static [CardFilter]),
    /// On success, equip target from library (shuffled) or hand, paying
    /// normal cost.
    SearchEquipForTarget,
    /// Move up to/exact n matching ash cards to library top (`bottom`) one by
    /// one; `cut` may cut library once.
    AshToLibraryTop {
        n: u8,
        filter: CardFilter,
        cut: bool,
        bottom: bool,
        up_to: bool,
    },
    /// On granted burn, acting minion (if vampire) takes n unpreventable
    /// environmental damage.
    ActingVampireTakesDamage(u8),
    /// Equip named ash equipment (`Interrupt::NameAshEquipment`): +1 pool from
    /// own ash, -1 from other's.
    EquipFromAnyAsh,
    ActorBloodToCapacity,
    /// If acting, unlock actor and fill blood to capacity.
    IfActingUnlockAndFill,
    /// If block fails, acting seat may fail action; if succeeds, blocker may
    /// lock after to fight acting.
    FailOrFightBond,
    /// Burn contract remembered by actor's last combat if still in play.
    BurnRememberedContract,
    /// Terms-chosen minion becomes card's `chosen` (`chosen_card` if card).
    ChooseTermsMinion,
    AddCounterForEnteringClan(&'static [&'static str]),
    /// Record target seat and vampire's votes on leave as counters and fixed X
    /// (unchanged later, ANK 20221024).
    RememberTargetSeatsVotes,
    /// Unlock rider: active Methuselah burns card's fixed X pool.
    ActiveBurnsPoolFixedX,
    /// Unlock rider: active seat's minions with pox counters take n
    /// environmental damage (RTR 19970630).
    PoxDamage(u8),
    /// Burn all pox counters (`Hook::HostLeftReady`).
    BurnAllPox,
    /// Unlock rider: burn card before pool burn if active controls ready cap >=
    /// n or titled vampire.
    BurnSelfIfActiveControlsReadyCapacityOrTitled(u8),
    TargetBecomesRedList,
    /// User reveals hand to all other seats (`GameState::peeks`).
    RevealOwnHandToAll,
    /// On success, acting gains 1 blood (even if none found, PIB 20110914) &
    /// equips library archetype (+1/own copy).
    SearchArchetypeOntoActor,
    /// On success, fetch Discipline master from library
    /// (`Interrupt::DisciplineSearch`), shuffle.
    SearchDisciplineMasterOntoActor(&'static [&'static str]),
    /// Move torpid target face up out of play onto card, cards burned/blood
    /// gone (LSJ 20100302-2).
    HoldTargetVampire,
    /// On success, remove held vampire; card becomes non-unique Gargoyle slave
    /// (LSJ 20100221).
    HeldVampireBecomesGargoyle,
    /// On success, named master Discipline from hand/ash enters as tethered
    /// fledgling; discard/replace hand.
    FledglingFromNamedMaster,
    /// Target burns top crypt card (`only_vampire_with`: peek/conditional;
    /// `pool_if`: gain pool on title).
    BurnTargetCryptTop {
        only_vampire_with: Option<&'static str>,
        pool_if: Option<(TitleClass, u8)>,
    },
    LockOwnReadyOfClan(&'static str),
    /// Acting vampire permanently changes clan to this.
    ActorBecomesClan(&'static str),
    /// 1 taint counter on target; at 2, counters burn and it turns infernal.
    TaintTarget,
    /// On success, search library for matching card to hand (or none);
    /// `shown` reveals it.
    SearchToHand {
        filter: CardFilter,
        shown: bool,
    },
    /// Host may unlock if locked (rules-qa 48.7); `once_each_turn` limits to
    /// once/turn (`Interrupt::MayUnlock`).
    MayUnlock {
        once_each_turn: bool,
    },
    /// Once/turn when combat opponent torpors, may get +n hand size until end
    /// of turn (`CombatOpponentLeftReady`).
    MayHandSizeOncePerTurn(u8),
    /// Entry rider before contest: may pay n pool to grant one of these titles.
    BuyTitleOnEntry(&'static [(u8, crate::crypt::Title)]),
    /// Entry rider before contest: may search crypt for clan vampire
    /// to uncontrolled.
    CryptSearchOnEntry(&'static str),
    /// When host plays `disc` card, reveal library top; if also `disc`, cancel
    /// and host burns `burn`.
    RevealTopCancels {
        disc: &'static str,
        burn: u8,
    },
    /// Moves to oldest ready untitled `clan`/`sect` vampire if current no
    /// longer qualifies (`settle_moving_titles`).
    MovesToOldestUntitled {
        clan: &'static str,
        sect: crate::crypt::Sect,
    },
    /// On success, fetch card cost <= X (or `vampire` cap <= X) into play
    /// (`Interrupt::PutInPlaySearch`).
    SearchPutInPlayUpToX {
        vampire: bool,
    },
    TargetVotesPerCounter,
    RemoveAllSourceCounters,
    /// First referendum called by own Sabbat vampire this turn
    /// passes automatically.
    AutoPassFirstSabbatReferendum,
    /// Minions burn n blood or life to attempt block.
    BlockToll(u8),
    /// Diablerie marker: Sabbat diablerist takes card before blood hunt.
    MovesToSabbatDiablerist,
    /// Diablerie marker: diablerist cannot take this equipment.
    NotTakenByDiablerie,
    BloodToEachUncontrolledOfSect(Sect, u8),
    /// +(`mul` * X + `plus`) votes to playing vampire, X its blood cost.
    AddVotesXLinear {
        mul: u8,
        plus: u8,
    },
    /// Non-Camarilla vampires get -n votes (including cast, floor
    /// 0; ANK 20251125).
    NonCamarillaVotesMinus(u8),
    /// Vampires not on path get -n votes, as `NonCamarillaVotesMinus`.
    NotPathVotesMinus(&'static str, u8),
    BarNonSectVotes(Sect),
    /// Methuselahs bid pool for votes one by one: `per` votes/pool, `own`
    /// for player.
    PoolForVotesRound {
        per: u8,
        own: u8,
    },
    /// Card removed from game once played regardless of resolution
    /// or cancellation.
    RemovedOncePlayed,
    /// Host takes any legal action (`Flow::CogAction`).
    TakeAnyAction,
    /// Printed action is mandatory while requirements hold: first, or vampire
    /// takes none (spec §3.9).
    MandatoryAction,
    /// On success, acting enters combat with target (spec §4.1.2).
    EnterCombatWithTarget,
    /// On success, move target card to acting minion, requirements unchecked
    /// (spec §3.7.3.2).
    StealTargetCard,
    /// On success, target yields contested title; rivals keep theirs.
    TargetYieldsTitle,
    ToggleLockTarget,
    /// Enter as 9-cap infernal token vampire (+2 intercept, 0 blood) blocking
    /// only actions at controller.
    FuryEnters,
    /// Put counters equal to acting capacity (`half` rounded down, burned at
    /// once if 0, LSJ 20070307).
    CountersFromActorCapacity {
        half: bool,
    },
    /// At 11 counters, burns host and enters ready as token vampire.
    GreatBeastAtEleven,
    /// Draw top crypt card: younger enters ready with card & full blood, else
    /// uncontrolled and card burns.
    SoulGemDraw,
    /// On success, move copy of declared card from seat's ash heap to hand.
    AshCardToHandNamed,
    /// Unlock rider: active burns `pool` unless burning vampire cap >= `cap` to
    /// burn this (`Interrupt::PoolOrVampire`).
    BurnPoolUnlessBurnVampire {
        pool: u8,
        cap: u8,
    },
    /// Return all uncontrolled cards to crypts (blood to pool, attachments
    /// burned), shuffle, redraw; created burn.
    KaymakliNightmares,
    TargetBecomesSect(Sect),
    ActorBecomesSect(Sect),
    /// Bleed marker: cards reducing bleed or changing target cost +n blood/life
    /// (`Engine::card_surcharge`).
    BleedChangeCardsCost(u8),
    /// Unlock minion chosen by terms (`PlayCtx::chosen`).
    UnlockChosen,
    /// Target vampire is chosen by ability's vampire this turn
    /// (`GameState::chosen_this_turn`).
    ChooseTargetThisTurn,
    /// Actor becomes Black Hand, kept across sect changes (LSJ 20070322).
    ActorBecomesBlackHand,
    /// Move up to n blood from acting vampire to new one at resolution
    /// (PIB 20150418).
    ActingBloodToNewUpTo(u8),
    /// Move up to n blood from acting vampire to new one.
    ActingBloodToNew(u8),
    BankBloodToNew(u8),
    /// Unlock rider: ready host burns if own created ready vampires of name
    /// exceed clan crypt vampires.
    BurnBodyIfExcessCreated {
        clan: &'static str,
    },
    /// Acting minion and terms picks become card's chosen and unlock.
    ChooseActorAndPicksUnlock,
    /// Unlock rider: minions chosen by this card lock.
    LockChosen,
    PutOnTargetCard,
    /// Reaction: put this card on the card in play targeted by ongoing action.
    PutOnActionTargetCard,
    /// Prey burns `per` pool per own copy of `name`, then those copies burn.
    PreyBurnsPoolPerNamed {
        name: &'static str,
        per: u8,
    },
    /// Action-scope layer pushed when action card declares, held for
    /// whole action.
    DeclaredActionLayer(Modifier),
    /// Remove from game if no infernal vampire controlled or after successful
    /// action (`settle_servitors`).
    RemovedAfterSuccessOrWithoutInfernal,
    /// Blocker burns n blood/life before block resolution (ally at 0 burns).
    BlockerBurnsBloodOrLife(u8),
    /// Vampires burn n blood to attempt block (allies attempt free).
    VampireBlockToll(u8),
    UnlockBlocker,
    Unblockable,
    NoMoreModifiers,
    /// Remove terms-chosen ash vampire for half its capacity in pool.
    RedeemAshVampire,
    /// Move `PlayCtx::ash` burned vampire to ready region with 0 blood.
    AshVampireToReady,
    /// Each own vampire gains opposing ally's recruit cost in blood.
    OrgyOfBlood,
    /// Frenzy on opposing vampire this combat (`damage`: 1 unpreventable
    /// environmental each press step).
    DrawOutBeast {
        damage: bool,
    },
    /// Move declared matching ash card from seat's ash heap to hand.
    AshCardOfToHand(CardFilter),
    /// On success, seat may move matching ash card to hand (picked then).
    AshCardToHandOnSuccess(CardFilter),
    /// While bearer is ready, equipment cannot be moved or stolen
    /// (`GameState::pinned`).
    PinnedWhileBearerReady,
    /// Equipment cannot be moved or stolen (`GameState::pinned`).
    PinnedAlways,
    BurnedSendsBearerToTorpor,
    /// When burned, n unpreventable environmental damage to bearer if `who`.
    BurnedDamagesBearer {
        n: u8,
        who: Bearer,
    },
    /// After `PutInPlay`, target Methuselah takes control of card.
    TargetSeatTakesCard,
    /// Edge rider: controller chooses Methuselah who takes control
    /// (`Interrupt::GiveCardTo`).
    ControllerGivesCard,
    /// User takes action as another seat's minion phase ends (rules-qa 49.6).
    ActorTakesAnyAction,
    /// Marker: any unlocked `clan` vampire may also attempt to block burn
    /// of this card.
    ClanBlocksItsBurn(&'static str),
    /// After `PutInPlay`, becomes locked non-unique copy of actor after actor
    /// permanently loses 1 cap (LSJ 20050116).
    DualFormCopy,
    /// After `PutOnActor`, actor/cards/counters go out of play (temp control
    /// broken), this card stays.
    DescendActor,
    /// Return out-of-play host with cards unlocked (`unlocked` or locked),
    /// burning this card.
    ReturnHost {
        unlocked: bool,
    },
    OutOfPlayHostGainsBlood(u8),
    /// n pact counters on acting minion; at cap/cost, burn counters and
    /// turn infernal.
    PactCountersOnActing(u8),
    /// With `PutOnTarget`: target counts as acting vampire's clan and sect
    /// while attached.
    DerangeTarget,
    /// Steal target until controller's next unlock begins (`takes_control`).
    TakeControlOfTargetUntilUnlock,
    /// Steal target until end of turn (`takes_control`).
    TakeControlOfTargetUntilEndOfTurn,
    /// Actor may bleed once more this turn past cap (rules-qa 1.4).
    MayBleedAgainThisTurn,
    /// Ally immune to all non-aggravated damage, even unpreventable or out of
    /// combat (LSJ 20010627).
    ImmuneNonAggravated,
    /// Gain n pool after resolution if successful (fizzled action
    /// counts successful).
    PoolIfSuccessful(u8),
    DrawIfReferendumPasses,
    /// Other cards with this label on target burn once this attaches.
    BurnOthersLabeledOnTarget(crate::library::Label),
    /// Block attempt fails and blocker's seat cannot attempt this action again.
    AttemptFailsBarSeat,
    /// Blocking minion may burn n blood or life to cancel card as played.
    CancelableForBlockerBlood(u8),
    HandSizeUntilUnlock(i8),
    /// Actor gets `Lasting` until `Expiry` (controller's unlock for
    /// `UnlockPhase`).
    ActorLasting(Lasting, crate::state::Expiry),
    /// Target gets `Lasting` until `Expiry` (controller's unlock for
    /// `UnlockPhase`).
    TargetLasting(Lasting, crate::state::Expiry),
    /// All vampires get +n stealth on hunts until next unlock.
    HuntStealthUntilUnlock(u8),
    /// Draw and reveal crypt card; add n bank blood if Black Hand.
    DrawCryptBloodIfBlackHand(u8),
    TargetBecomesBlackHand,
    /// If Laibon, draw crypt card; else if clan matches, become Laibon
    /// and unlock.
    LaibonOrCryptDraw(&'static [&'static str]),
    /// Target vampire gets a disease counter (at most 1).
    DiseaseTarget,
    /// On success, remove declared uncontrolled vampire and give target n
    /// blood; if gone, nothing.
    RemoveUncontrolledForBlood(u8),
    MoveSourceToTarget,
    MoveSourceToActor,
    /// End target card's delayed replacement; controller replaces now
    /// if waiting.
    EndTargetCardHold,
    BurnTargetCard,
    /// Steal up to n blood from target, chosen at resolution (rules-qa 62.4;
    /// `Interrupt::StealUpTo`).
    StealBloodUpTo(u8),
    /// On success, move up to n blood from target to acting vampire (rulebook
    /// "Target"); excess drains.
    StealBloodFromTarget(u8),
    SkipNextUnlock,
    /// On success, swap declared hand card for matching ash library card if
    /// both remain (LSJ 20000222).
    ExchangeHandForAsh(CardFilter),
    /// Success: equip first match (`on_any_own` any ready); unpayable burns
    /// free (TOM 19950407; ousting pool paid, RTR 19941109).
    EquipFirstFound {
        label: Option<crate::library::Label>,
        on_any_own: bool,
    },
    /// On success, equip stored card at index as normal; unmet, it stays.
    EquipStored(u8),
    /// Each seat clockwise rearranges equipment on own ready minions, chosen
    /// then moved (ANK 20190617-1).
    RearrangeEquipment,
    RecruiterUnlocksAtEndOfTurn,
    /// Move up to n top library cards out of play onto this card
    /// (rules-qa 11.2).
    StoreTopCards(u8),
    /// Fetch <= n matching cards onto card, shuffle, contest (spec §1.13.2;
    /// before equip contest, ANK 20221028); none, burn (rules-qa 11.3, 12.4).
    SearchStore {
        n: u8,
        filter: CardFilter,
        from: StoreFrom,
    },
    /// Draw-alternative rider: burn card when its last stored card is drawn.
    BurnSelfWithoutStored,
    /// Draw up to X (capped by library) without discarding, then bottom as many
    /// (rules-qa 9.5, 11.1).
    DrawThenBottom,
    // Referendum effects (`referendum`).
    /// Political action card's referendum (with `DeclareAction`).
    CallReferendum(&'static ReferendumDef),
    AddVotes(u8),
    /// Each matching own vampire gets the grant's votes in this referendum.
    GrantVotes(VoteGrant),
    /// As `GrantVotes`, for every Methuselah's vampires (rules-qa 69.2).
    GrantVotesAll(VoteGrant),
    /// Next referendum called by own vampire this turn passes automatically.
    NextReferendumPasses,
    /// Unlock, fetch base version, and merge (`Interrupt::BaseSearch`).
    MergeWithBase,
    /// Lock target vampire and merge from controller's crypt only (with
    /// advanced or base).
    LockTargetMergeFromCrypt,
    /// Pool lost to passed referendum is also lost by acting controller.
    PoisonPill,
    /// User's own votes cast together on one side, like the Edge.
    MethuselahVotes {
        n: u8,
        favor: bool,
    },
    /// As `AddVotes`, +1 per own ready `sect` vampire at resolution.
    AddVotesPerReadySect(Sect),
    /// Target abstains (cast votes canceled, no more cast); `lock` locks,
    /// `burn` burns blood.
    Abstain {
        lock: bool,
        burn: u8,
    },
    AddVotesAgainst(u8),
    /// Seats casting votes/ballots against burn n pool at tally (once per
    /// copy per seat).
    TallyPenaltyAgainst(u8),
    /// Other seats casting in favor and none against gain n pool at tally (once
    /// per copy per seat).
    TallyBonusForOthers(u8),
    /// Around table, seats burn blood from ready cap > `min` for `votes`
    /// (+`extra` > `more`) until all pass (`Interrupt::BloodForVotes`).
    BloodForVotesRound {
        min: u8,
        more: u8,
        votes: u8,
        extra: u8,
    },
    /// Card stays on actor for referendum granting its abilities (to chosen
    /// vampire); burns at end.
    GrantForReferendum,
    ActorDamagedIfReferendumFails(u8),
    TargetGainsVotes(u8),
    /// Card's chosen vampire's votes/ballots canceled; casts no more.
    CancelChosenVotes,
    /// Ongoing control change on target does not happen (`crate::control`).
    StopControlChange,
    /// Put X + `more` named younger vampires (`Terms::CommandPicks`) in play
    /// with `blood` (no uniques, LSJ 20040722); must bleed, then bottom.
    CommandUncontrolled {
        more: u8,
        blood: u8,
    },
    /// Target ally's burn in combat does not happen (`crate::control`).
    SaveFromCombatBurn,
    /// Target ally at 0 life gains n bank blood (`to_start` caps at
    /// starting life).
    TargetLifeIfNone {
        n: u8,
        to_start: bool,
    },
    BurnHostMinion,
    /// Save vampire from blood hunt burn (`crate::control`); `cancels` cancels
    /// hunt so fail/cancel riders fire (rules-qa 116.87).
    SaveFromHuntBurn {
        cancels: bool,
    },
    /// If referendum passes, move from ash onto calling vampire with
    /// n counters.
    PutOnCallingIfPasses(u8),
    BarNonCamarillaVotes,
    /// Minions with corruption counters cannot cast votes/ballots, read live.
    BarCorruptedVotes,
    /// Put 1 own corruption counter on target (no steal offered, ANK 20200925).
    CorruptTarget,
    /// As `CorruptTarget`, `Shared` family (play or ability) rather
    /// than `Vote`.
    CorruptTargetMinion,
    /// Cancel referendum (card back to hand); `unlock_acting` unlocks,
    /// `forbid_repeat` bars same political action this turn.
    CancelReferendum {
        unlock_acting: bool,
        forbid_repeat: bool,
    },
    /// After passed referendum, actor gains margin in blood, X to pool instead.
    GainBloodPerMargin,
    /// Distribute margin blood among ready `clan` vampires (1 each) and pool
    /// (pool first; overflow lost).
    DistributeMargin {
        clan: &'static str,
        pool: u8,
        titled_pool: u8,
    },
    ReduceBleed(u8),
    /// Card on another seat's minion stays player's (`card_controller`).
    StillYours,
    /// Unlock host and give card's controller control until end of turn.
    TakeControlOfHost,
    /// Marker: this mode is a frenzy card.
    Frenzy,
    /// With `EnterCombatWithTarget`: target locks and acts in combat.
    TargetActsInCombat,
    /// `BlockRider` applied in the combat this card action begins.
    InResultingCombat(BlockRider),
    /// Look at target seat's hand and discard 1; they replace unseen
    /// (LSJ 20100119).
    DiscardFromTargetHand,
    StealPoolFromTarget(u8),
    TargetControllerBurnsPool(u8),
    ActingControllerBurnsPool(u8),
    OpposingControllerBurnsPool(u8),
    TargetMethuselahDiscards(u8),
    /// Remove `remove` cards from prey's ash at resolution (LSJ 20090710) to
    /// burn `pool` prey pool.
    RemovePreyAshToBurnPool {
        remove: u8,
        pool: u8,
    },
    /// Cost: remove n own ash cards picked one at a time on use
    /// (`Interrupt::RemoveFromAsh`).
    RemoveOwnAshCards(u8),
    /// Action card goes to library (shuffled) instead of ash heap at
    /// action end.
    ActionCardToLibraryShuffled,
    BarSectVotesInReferendum(crate::crypt::Sect),
    /// Move X hand cards (ability count) to library bottom one at a time
    /// (`Interrupt::Bottom`).
    HandToBottomX,
    RemoveCryptTop,
    /// Return action card (if any) to hand at action end, then discard down.
    ActionCardToHand,
    /// Acting vampire's next action this turn gets +n stealth
    /// (`Minion::next_action_stealth`).
    StealthOnNextAction(u8),
    /// Host gets superior in card's chosen Discipline until controller's next
    /// master, even if card leaves (LSJ 19970224; rules-qa 76.24).
    HostSuperiorChosenUntilMaster,
    /// Unlock host (not bypassing "cannot unlock").
    UnlockHost,
    LockPlayedCard,
    /// Acting takes `damage` unpreventable environmental aggravated damage (may
    /// burn `avoid_for` blood if > 0).
    ActorTakesAggravated {
        damage: u8,
        avoid_for: u8,
    },
    /// Prevent all pending damage from opposing strike on own minion.
    PreventStrikeDamage,
    /// Prevent up to `n` pending opposing strike damage (`aggravated` too);
    /// strike damage is single-kind (rules-qa 4.2).
    PreventStrike {
        n: u8,
        aggravated: bool,
    },
    /// Printed action matches ability n on another target kind (1 for NRA).
    SameActionAs(u8),
    /// Target loses 1 corruption counter (whose chosen at resolution).
    BurnCorruptionFromTarget,
    /// Once this action, burn 1 corruption counter from blocker to fail & bar
    /// (`Choice::BurnCorruptionToFail`).
    FailBlockForCorruption,
    /// On successful bleed, burn n corruption from target's minion to unlock
    /// (`Choice::BurnCorruptionToUnlock`).
    UnlockForCorruption(u8),
    /// Bleed card effects if bleed succeeds (>= 1), applied after pool burn.
    IfBleedSuccessful(&'static [Effect]),
    /// Lock a minion of target seat, chosen at resolution (ANK 20240706).
    LockMinionOfTarget,
    /// 1 corruption counter on a minion of target seat, chosen at resolution
    /// (ANK 20240706).
    CorruptMinionOfTarget,
    PutOnActor,
    /// As `PutOnActor`, remembering Methuselahs action is directed at
    /// (`CardInPlay::against`).
    PutOnActorRemembering,
    /// Active seat chooses a ready own vampire to take n unpreventable damage.
    ActiveChoosesVampireDamaged(u8),
    /// Compare & shuffle both crypt tops: if actor younger, 1 unpreventable;
    /// else cancel combat, attach remembering blocker seat (`against`).
    CompareCryptTopsWithBlocker {
        damage: u8,
    },
    /// `BlockRider` applied in each combat this block (or action's block)
    /// begins (LSJ 20010813, 20010814-2).
    IfBlocks(BlockRider),
    /// As `IfBlocks`, for minion attempting block (from another's card).
    IfAttemptingBlocks(BlockRider),
    /// If blocked, apply `BlockRider` to both combatants.
    BlockRiderBoth(BlockRider),
    StunOpponentOnHit,
    /// At close round end, if vampire dealt more damage this round, move
    /// card onto opponent.
    PutOnOpponentAtRoundEndIfMore,
    /// Actor burns n blood as an effect, not cost (ANK 20210226); ability's
    /// user, not host.
    BurnActorBlood(u8),
    /// Target unlocks and attempts block with +n intercept for rest of action.
    TargetAttemptsBlock(u8),
    /// This action, minion may burn 1 blood for +1 intercept once
    /// (`Choice::BurnBloodForIntercept`; rules-qa 79.1).
    BurnForInterceptThisAction,
    LockIfNoBlock,
    /// Fixed -X stealth (X = stealth as played, RTR 20030519; none at <= 0,
    /// LSJ 20021211); actor may still raise it.
    ReduceStealthToZero,
    /// Current block attempt fails; minion cannot attempt this action again.
    AttemptFails,
    /// As `AttemptFails` if attempting minion meets `requires`; no
    /// attempt, nothing.
    AttemptFailsIf(&'static [Requirement]),
    /// Actor can prevent n damage in any round of each combat this action
    /// (`Side::combat_prevents`).
    PreventEachCombatThisAction(u8),
    ActingCannotActThisTurn,
    /// On successful equip from hand, move this card from ash onto weapon.
    PutOnEquippedIfSuccessful,
    /// After unblocked resolution, move action card (`any_played`: any played
    /// this action) from ash to library top once.
    AshToLibraryTopAfterResolution {
        any_played: bool,
    },
    /// Each minion allocated points (`PlayCtx::points`) gets n intercept per
    /// point this action.
    PointsInterceptThisAction(i8),
    /// Picked minions cannot block or play reaction cards this action.
    PicksCannotBlockOrReact,
    /// Without Discipline, burn 1 blood to attempt block (allies barred); each
    /// copy own (LSJ 20031121-2; rules-qa 69.12).
    VeilThins(&'static str),
    /// Minions whose block attempts failed lock before resolution.
    LockFailedBlockers,
    /// Canceled master's seat gets +1 master phase action (at next master if
    /// OOT); not trifle bonus (ANK 20170124).
    CanceledGetsMasterAction,
    /// Blocker's controller may burn n pool to cancel card as played
    /// (`Choice::PayToCancel`).
    CancelableForPool(u8),
    /// Any Methuselah may burn n pool to cancel card as played (cost unpaid).
    CancelableForPoolByAny(u8),
    /// Prey burns n pool if richer than player after card's cost.
    PreyBurnsPoolIfRicher(u8),
    /// Actor attempts block, keeping any attempt already under way
    /// (ANK 20181122-2).
    AttemptBlock,
    AllySkipsNextUnlock,
    WakeTarget,
    /// +X bleed (`limited` binds rulebook cap).
    BleedModX {
        limited: bool,
    },
    /// `then` counts while `requires` holds on `on`, evaluated live
    /// (ANK 20190416).
    If {
        on: On,
        requires: &'static [Requirement],
        then: &'static Effect,
    },
    /// Allies and younger vampires (read live) get intercept modifier
    /// this action.
    YoungerIntercept(i8),
    /// n bank blood to each own uncontrolled vampire matching `filter` (read
    /// against acting).
    BloodToOwnUncontrolled {
        filter: &'static [Requirement],
        n: u8,
    },
    /// Gain Edge if none has it; if holding it, may burn it for n pool
    /// (`Interrupt::MayBurnEdgeForPool`).
    GainEdgeOrBurnItForPool(u8),
    /// Lock target card's host before target card burns.
    LockTargetCardHost,
    /// In this blood hunt, only these clans cast votes/ballots in favor.
    BloodHuntFavorOnlyClans(&'static [&'static str]),
    /// Target and optional second target still in torpor leave it, no blood
    /// paid (ANK 20181017).
    TargetsLeaveTorpor,
    /// As `AshCardOfToHand`, declared card goes to library top (LSJ 20010627).
    AshCardOfToLibraryTop(CardFilter),
    /// Search library for matching card, reveal, shuffle, put on top.
    SearchLibraryToTop(CardFilter),
    /// At `copies` copies on host, burn them and other seats gain
    /// `Seat::shattered` (`burn` pool/unlock).
    ShatterAtCopies {
        copies: u8,
        burn: u8,
    },
    /// Discard named card from hand at resolution; none left, action fizzles
    /// (rules-qa 59.1).
    DiscardNamedFromHand(&'static str),
    /// n unpreventable damage on target and second pick.
    DamageTargets(u8),
    /// Put `Terms::AnyAshBurnedAlly` ready with this attached, starting life +
    /// `extra`, inferior/free (LSJ 20100204).
    RaiseAshAllyWithThis {
        extra: u8,
    },
    /// Card named with strike moves to striker on hit if still on opponent.
    StealTargetCardOnHit,
    /// Strike damage reduced to 0, still a hand strike.
    StrikeDamageZero,
    LockCanceledActor,
    /// Opposing minion whose strike card was canceled gets no strike
    /// this exchange.
    OpposingGetsNoStrike,
    /// X limited hand-only additional strikes now and after each round's
    /// normal pair.
    AdditionalHandStrikesEachRoundX,
    /// Put in play; 1 opposing blood/life moves onto card per normal
    /// resolution, half rounded up to actor at end.
    DrainToCardEachRound,
    /// Target card moves to actor (no requirement or cost).
    TargetCardToActor,
    /// n unpreventable environmental damage to opponent in each close normal
    /// strike resolution.
    ResolutionDamageEachRoundIfClose(u8),
    /// When undodged strike ends combat, opposing vampire fights target minion,
    /// going first (`CombatCtx::redirect`).
    OpponentEntersCombatWithTarget,
    /// If striker burns from this strike's damage resolution, controller
    /// gains n pool.
    PoolIfStrikerBurned(u8),
    /// Strike damage is unpreventable (aggravated or not).
    UnpreventableStrikeDamage,
    /// Once this round, may burn n blood for continue press (effect, not
    /// cost, ANK 20210226).
    ContinuePressForBloodThisRound(u8),
    /// Until combat ends (lost if continued, RTR 20020501), may burn n blood to
    /// unlock (ANK 20180618).
    UnlockForBloodThisCombat(u8),
    /// Opposing retainers lose text this combat
    /// (`GameState::retainers_silenced`).
    OpposingRetainersLoseTextThisCombat,
    /// Opponent cannot maneuver close or press to continue this combat
    /// (not frenzy).
    OpposingNoCloseNorContinue,
    /// As `AggravatedAsNormal` for the rest of combat.
    AggravatedAsNormalThisCombat,
    /// Cards named `name` have no effect on vampire this round (or `combat`).
    NamedCardNoEffect {
        name: &'static str,
        combat: bool,
    },
    /// On hit, opponent strikes no more this round (including additional or
    /// first-strike held; LSJ 19970814-2, 20011214).
    OpposingNoStrikeRestOfRound,
    /// If dodged, striker takes n environmental damage (LSJ 19970801) and
    /// opponent gets optional press (TOM 19960521).
    IfDodgedSelfDamageAndOpposingPress(u8),
    /// Target melee weapon strikes deal +n damage this combat (`aggravated`;
    /// none on 0-damage strike, RTR 19960221).
    WeaponDamageThisCombat {
        n: u8,
        aggravated: bool,
    },
    /// Action fails and acting fights actor as impulse closes; action persists
    /// until end (LSJ 20070217, 20070214-2).
    FailsIntoCombatWithActor,
    /// Lock minion actor is about to fight (or acting if actor is blocker);
    /// locked blocker stays locked at end.
    LockFoe,
    /// Equipment and convictions grant no intercept this action
    /// (existing lost).
    NoGearIntercept,
    /// Reactions/power reactions granting intercept cost +n blood or life
    /// (`grants_intercept`).
    InterceptReactionToll(u8),
    /// Chosen minion may play this action card from ash as next action
    /// (`Seat::next_from_ash`; LSJ 20081126).
    NextActionFromAsh,
    /// Mode costs n fewer blood before other reductions.
    CostsLessBlood(u8),
    BurnOwnPool(u8),
    /// Chosen minion plays no reaction cards or reaction powers
    /// (advanced rules §1.5.1).
    TargetNoReactionsOrPowers,
    UnlockAtEndIfBlocks,
    /// Bleed burns 0 pool, still successful for Edge and bleed riders
    /// (ANK 20200221).
    BleedBurnsNoPool,
    /// Actor fights acting at resolution; after-resolution effects wait
    /// (advanced rules §3.4.2; ANK 20200221).
    FightActingAtResolution,
    /// Minion commits initial strike to this card's ability n, like a maneuver.
    CommitStrikeOf(u8),
    AggravatedDamageTarget(u8),
    /// Move up to n actor blood (what it has) onto this card as counters.
    ActorBloodToSourceCard(u8),
    /// Host (or vampire on own ability) is removed from the game.
    RemoveHostFromGame,
    /// Ally leaves the game once no counters remain on it.
    RemoveSelfWithoutCounters,
    /// Enters with X + n counters (X = recruit cost, 0 otherwise); leaves game
    /// if 0 (LSJ 20071015, 20100204).
    EntryCountersXPlus(u8),
    /// After strike resolves, weapon is out of play until action/combat ends.
    OutOfPlayUntilActionEnd,
    /// Weapon burns if any of its strike's damage is prevented.
    BurnIfDamagePrevented,
    /// When equipped from hand, may also equip another copy from hand/ash
    /// (LSJ 20100421).
    MaySecondCopyFromHandOrAsh,
    /// Pick 0..=n at resolution (`Interrupt::DrawUpTo`), draw, then discard
    /// down (rules-qa 11.1, 130.2).
    DrawUpToThenDiscardDown(u8),
    /// On entry, bind unbound own location (`Interrupt::BindLocation`), or
    /// remove from game (LSJ 20091216); lost if location lost.
    BindLocationOnEntry,
    /// Play top aim card of library as from hand on chosen strike, then shuffle
    /// (LSJ 20100511).
    PlayFirstLibraryAim,
    BurnAllBoons,
    /// Blocked rider: n preventable environmental damage to acting before range
    /// in round 1 (ANK 20170930).
    EnvironmentalDamageBeforeRange(u8),
    /// Unlock rider: active burns n pool; controller's adds to tally, burned at
    /// `total` (LSJ 20031011).
    BurnPoolTowardBurnSelf {
        n: u8,
        total: u8,
    },
    /// Rest of turn, own vampires' (or all minions') actions get +1
    /// stealth (`TimedStat`).
    ActionStealthThisTurn {
        vampires_only: bool,
    },
    /// Target card's host (if present) takes n damage out of combat,
    /// read before burn.
    DamageTargetCardHost(u8),
    /// Look at top `look` library cards, take up to `take` to hand, shuffle
    /// (`Interrupt::LookedToHand`).
    LookTopTakeToHand {
        look: u8,
        take: u8,
    },
    /// Card remembers prey's ash card named by action (`CardInPlay::named`).
    RememberAshNamed,
    /// Remove up to `copies` of remembered card from prey's ash; if all found,
    /// prey burns `pool` (LSJ 20050408-2, ANK 20230103).
    RemoveNamedFromPreyAsh {
        copies: u8,
        pool: u8,
    },
    BurnActorConvictions,
    /// Put up to n master Discipline cards from hand onto new vampire, replaced
    /// (`Interrupt::MastersFromHand`).
    MastersFromHandOntoNew(u8),
    /// Host heals 1 pending aggravated combat damage for n blood (times weapon
    /// mend cost; LSJ 20031219, 20100527).
    HealAggravatedForBlood(u8),
    /// Acting vampire recruits library ally as normal; counts as recruit action
    /// (TOM 19960130).
    SearchRecruit,
    /// Gain `then` pool if pool <= `at_most` at resolution, else `otherwise`.
    GainPoolByOwnPool {
        at_most: u8,
        then: u8,
        otherwise: u8,
    },
    /// Prey may take Edge if unclaimed (`Interrupt::MayTakeEdge`).
    PreyMayTakeFreeEdge,
    /// Each round of block combat is at close range, skipping determine range
    /// (PIB 20120214).
    CloseEachRoundIfBlocked,
    /// This action, target's controller may burn 1 pool once for +1 intercept
    /// (`Choice::BurnPool`).
    PoolForInterceptThisAction,
    /// Mark target card in play for this turn (`GameState::marked_cards`).
    MarkTargetCardThisTurn,
    /// Marker: in influence phase, remove host from game, blood to older own
    /// uncontrolled or lost (LSJ 20041015).
    HostOutBloodToOlderUncontrolled,
    /// Discard rider: burn card, then burn 1 torpid vampire or all by locking
    /// werewolf/discarding copy (`Interrupt::TorporMassacre`).
    TorporMassacre,
    /// Rider: opposing combatant's or diablerist's controller takes up to n (or
    /// all) counters to pool (`Interrupt::TakeCountersUpTo`).
    CountersToVanquisher {
        up_to: Option<u8>,
    },
    /// Each other seat picks 1..=n; guess right to steal from pool, wrong they
    /// gain from bank (`Interrupt::GuessNumber`).
    GuessSecretNumbers(u8),
    /// Bid pool for target control (LSJ 19990104, 19990825): controller may bid
    /// 2x pool and pays half to bank (`Interrupt::Bid`).
    AuctionControlOfTarget,
    /// Shuffle target card into owner's library; controller gains its
    /// printed pool cost.
    TargetCardToOwnersLibraryForCost,
    /// Host banished to controller's uncontrolled region, blood as
    /// counters, cards kept.
    HostToUncontrolled,
    /// User takes permanent control of host.
    StealHost,
    /// Rider: mark successful hunter for host this turn
    /// (`GameState::hunt_marks`).
    MarkHunterForHost,
    BurnOpposingMeleeWeaponIfItHit,
    /// Optional press this round for side favored by round's strike damage.
    RoundPressByDamage(DamagePress),
    /// Actor's initial strike this round is `StrikeKind`, no maneuver (aims
    /// stay, rules-qa 55.8).
    CommitInitialStrike(StrikeKind),
    OpposingInitialFirstStrike,
    AlliesCannotBlockUnless(crate::library::Label),
    /// +n hand size until combat ends if another round starts.
    HandSizeIfNewRound(u8),
    /// Minion whose card was canceled cannot replay it this action (or combat
    /// if outside one).
    BarCanceledForActorThisAction,
    /// Chosen strike is also a dodge (LSJ 20010919, ANK 20180913-1).
    StrikeAlsoDodges,
    /// Actor (or `opposing`) cannot use additional strikes this round
    /// (LSJ 20011214-5).
    NoAdditionalStrikesThisRound {
        opposing: bool,
    },
    /// Chosen strike aims at target retainer on opponent instead of minion.
    AimAtTargetRetainer,
    /// Put an oath counter from actor onto target minion.
    OathCounterOnTarget,
    /// Put card on acting minion now ("only one" is a legal no-op,
    /// rules-qa 47.1).
    PutOnActingNow,
    /// Actor and target block jointly summing intercept; on success both lock,
    /// controller picks blocker (LSJ 20090309, ANK 20181122-2).
    JointAttemptBlock,
    /// Acting vampire torpors after resolution, ordered by acting seat
    /// (LSJ 20040120-2).
    TorporAfterResolution,
    /// Blocking actor does not lock for block (stays unlocked if it was).
    BlockerNotLockedForBlock,
    /// Reduce bleed by action's stealth at resolution (floor 0).
    ReduceBleedByActingStealth,
    /// If referendum fails, caller burns `base` + `per_vote` per vote short.
    CallerBurnsPoolIfFails {
        base: u8,
        per_vote: u8,
    },
    /// Host's controller picks ready own vampire to take n unpreventable damage
    /// from host (ANK 20210228).
    HostDamagesOwnReadyVampire(u8),
    /// Weapon rider: torpored opponent gets card (burns if illegal) and skips
    /// torpor unlock either way (LSJ 19980831).
    TransfersToTorporedOpponent,
    /// Weapon rider: once weapon deals >= n damage (after prevention) this
    /// combat, torpor opponent.
    TorporAtWeaponDamage(u8),
    /// On success, move target card onto minion chosen on announce, not an
    /// equip (`ActionCtx::holder`).
    TargetCardToChosen(Holder),
    /// Prevent up to n pending opposing melee weapon strike damage,
    /// aggravated first.
    PreventMeleeWeaponStrike(u8),
    /// Retainer uses employer's target weapon in normal strike resolution at
    /// `strength` instead of own damage (LSJ 20080210).
    RetainerUsesWeapon {
        strength: u8,
    },
    /// Marker: ammo cards cannot be used with this gun.
    NoAmmo,
    /// Steal target until end of current minion phase (`takes_control`).
    TakeControlOfTargetUntilMinionPhaseEnd,
    /// Unlock rider: another ready own vampire takes n unpreventable damage.
    OtherReadyVampireDamaged(u8),
    /// If passed, next referendum any vampire calls (never blood hunt,
    /// TOM 19950921) passes automatically (PIB 20110719).
    NextReferendumPassesForAll,
    ActingVotesInReferendum(u8),
    /// Vampire about to torpor does not (`crate::control`).
    SaveFromTorpor,
    /// Spend actor's off-action equip-from-hand allowance for `Label`
    /// (`GameState::equipped_off_action`).
    SpendOffActionEquip(crate::library::Label),
    /// Each seat controlling one of oldest ready vampires of `clan` (ties
    /// included) gains n pool once.
    OldestReadyOfClanControllersGainPool {
        clan: &'static str,
        pool: u8,
    },
    /// Burn every card in play with this label controlled by others.
    BurnOthersInPlayLabeled(crate::library::Label),
    /// Marker: if blocked, blocker's seat discards n random cards before block
    /// resolution, replaced at action end.
    BlockerControllerDiscardsAtRandomHeld(u8),
    /// Marker: ability is mandatory before its minion phase ends.
    DueThisMinionPhase,
    /// Move `PlayCtx::ash` vampire to uncontrolled, or (`Some(n)`) ready with n
    /// blood (contests).
    NamedAshVampireTo {
        ready_blood: Option<u8>,
    },
    /// If mode's burn removed target from play, enter as ally (ANK
    /// 20190422, 20200813).
    BecomesAllyIfTargetBurned(crate::library::Body),
    /// Target seat discards named card, replaced; if so, actor may burn `blood`
    /// to burn `pool` of theirs.
    TargetDiscardsNamed {
        then: Option<(u8, u8)>,
    },
    /// Put `ActionCtx::ash_minion_named` into acting seat's ready region
    /// representing `Represent`.
    RaiseAshMinionRepresented(&'static crate::state::Represent),
    /// Burn copies in play up to `copies` total, then move <= `up_to` own
    /// uncontrolled vampires to play as `of` (LSJ 20090428).
    BurnCopiesToRepresentUncontrolled {
        copies: u8,
        up_to: u8,
        of: &'static crate::state::Represent,
    },
    CountersToHostBlood(u8),
    /// At `BearerBurned`, move to `by` as retainer (`subtype`,
    /// `life`, `layers`).
    BecomesRetainerOnBy {
        life: u8,
        subtype: crate::library::Label,
        layers: &'static [Modifier],
    },
    /// Remove target minion or retainer from game instead of burning.
    RemoveTargetFromGame,
    /// n unpreventable damage on each targetable ready minion of target seat
    /// (RTR 20080808).
    DamageEachReadyMinionOfTargetSeat(u8),
    /// If holding Edge, burn it and target seat burns n pool (never
    /// fizzles, LSJ 20100527).
    BurnEdgeForTargetPool(u8),
    OwnMinionsCannotBleedThisTurn,
    /// Own minions get +n bleed until end of turn or a bleed is blocked.
    OwnMinionsBleedThisTurn(i8),
    /// Card put in play chooses present play picks (`CardInPlay::chosen`).
    ChoosePicks,
    /// Lock each qualifying present pick of `Terms::XMinionPicks`.
    LockXPicks,
    /// Move unique `PlayCtx::ash` vampire ready (owner kept) with <= X actor
    /// blood; card chooses it.
    AshVampireToReadyWithActorBlood,
    /// Move `PlayCtx::ash` ally/retainer burned since last turn to hand.
    AshMinionCardToHand,
    /// As `AshMinionCardToHand`, into play (inferior, free, starting life, able
    /// to act; LSJ 20010627, 20100204).
    AshMinionCardToPlay,
    /// Search library for named library card to hand (reveal, discard down) or
    /// crypt for named vampire to uncontrolled.
    SearchNamedToHandOrUncontrolled,
    BurnChosenMinion,
    /// Lock every younger vampire of `PlayCtx::clan` and burn `burn` blood.
    LockYoungerOfChosenClan {
        burn: u8,
    },
    /// Burn granting card if action is blocked, first at block (ANK 20220116).
    BurnSourceIfBlocked,
    /// Prevent n from next opposing hand/melee strike this round (including
    /// resolving; RTR 20041202, ANK 20200318).
    GuardNextHandOrMeleeStrike(u8),
    /// Acting cannot play action modifiers requiring these Disciplines this
    /// action (`ActionCtx::modifier_bars`).
    ActingNoModifiersRequiring(&'static [&'static str]),
    /// Discard 1 random card; replace with another library card from ash heap
    /// (`Interrupt::ReplaceFromAsh`).
    DiscardRandomReplaceFromAsh,
    /// This round, melee weapon actor strikes with: +n dmg (`aggravated`,
    /// `hardened` equip/strike prevent only, `burn`; LSJ 20100211-2).
    StrikingWeaponThisRound {
        n: u8,
        aggravated: bool,
        hardened: bool,
        burn: bool,
    },
    /// Strike rider: if damage lands on opposing ally, it burns at
    /// action/combat end.
    BurnOpposingAllyLaterIfHit,
    /// Strike rider: if damage lands on opposing vampire, attach effect-only
    /// card sending it to torpor next unlock.
    OpposingVampireTorporAtUnlockIfHit,
    HostGoesToTorpor,
    /// This round actor cannot strike or use strike's maneuver (LSJ 20001126).
    ActorNoStrikeThisRound,
    /// Opposing strikes have no effect (`coin`: flip per strike this combat,
    /// LSJ 20031118; else this round incl. retainers).
    StrikesNoEffect {
        coin: bool,
    },
    PreventRetainerDamageThisRound(u8),
    /// Prevent n from opponent's next hand strike this round
    /// (resolving included).
    ShieldFromNextHandStrike(u8),
    FirstStrikeNextRound,
    /// Aim clause applied when strike's damage is successfully inflicted
    /// (rules-qa 116.138).
    AimOnHit(AimHit),
    /// Aimed strike deals +n damage of its kind (0 if strike deals 0,
    /// RTR 19960221, 19970630).
    AimStrikePlus(u8),
    /// Opposing weapons inflict 0 damage on actor this combat.
    OpposingWeaponsHarmlessThisCombat,
    /// Strike inflicts at most n damage, excess ignored (LSJ 20071117).
    StrikeDamageAtMost(u8),
    /// 1 own corruption on opponent (+1 if it dealt >= `more_if` damage this
    /// round); no steal (ANK 20200925).
    CorruptOpposing {
        more_if: Option<(u8, u8)>,
    },
    /// This combat, on any round opponent inflicts damage on actor, it cannot
    /// press (nor use `additional` strikes).
    AgonyThisCombat {
        additional: bool,
    },
    /// Marker: every Black Hand vampire is chosen for this contract
    /// (`chosen_for_contract`).
    BlackHandChosenForContract,
    /// After resolution on 0 bleed, acting burns n blood (ally life).
    BurnActingAfterZeroBleed(u8),
    /// Cancel block's combat; action remains blocked (advanced rules §3.5.4).
    CancelBlockCombat,
    ActingLasting(Lasting, crate::state::Expiry),
    /// Actor attempts block while locked without waking, for one attempt
    /// (LSJ 20030227, 20080605).
    AttemptBlockLocked,
    /// 1 own corruption on acting; at capacity/cost, may burn them to steal
    /// (ANK 20220127).
    CorruptActingMayStealAtCapacity,
    /// Blood Curse no longer bars `clan` from diablerie for rest of game
    /// (`GameState::curse_lifted`).
    LiftBloodCurse(&'static str),
    /// Marker: every `clan` vampire in `sects` is chosen for contract
    /// (`chosen_for_contract`).
    ClanSectChosenForContract {
        clan: &'static str,
        sects: &'static [Sect],
    },
    /// Granted action marker: if blocked, seat burns Edge before any other
    /// effect (ANK 20220116).
    BurnEdgeIfBlocked,
    UserTakesThisCard,
    /// Marker: a vampire holds at most n trophies of this name.
    TrophyCap(u8),
    /// Succeeding block is voided: blocker stays unlocked and action is
    /// unblocked (RTR 20080808).
    BlockVoided,
    /// Host-blocked rider: burn card when a minion its controller
    /// controls blocks host.
    BurnSelfIfControllerBlocks,
    /// Steal opposing minion about to leave ready region permanently
    /// (`ally_life` if ally at 0; `Side::taken_instead`).
    TakeOpponentInsteadOfGoingDown {
        ally_life: u8,
    },
    /// Host gains title, losing old one (`Engine::gain_title`).
    GainTitle(Title),
    /// Rider: controller may give host n blood/life
    /// (`Interrupt::MayGainBlood`).
    MayAddHostBlood(u8),
    /// Entry rider: put <= n master Discipline cards from hand/ash/library onto
    /// vampire (`Interrupt::DisciplineSearch`).
    DisciplineMastersOnEntry(u8),
    /// Entry rider: fetch matching library card to hand (`shown` if found;
    /// `Interrupt::LibraryToHand`).
    SearchLibraryOnEntry {
        filter: CardFilter,
        shown: bool,
    },
    /// Strike rider: striker burns at combat end if strike resolved undodged
    /// (LSJ 20001127-2).
    BurnSelfAtCombatEndIfResolved,
    LookAtBledLibraryTop(u8),
    /// May lock this card if unlocked to burn bled seat's top library card
    /// (`Interrupt::MayLockToDiscardLooked`).
    MayLockToDiscardLooked,
    /// Recruit marker: entering ally records recruiter (`CardInPlay::by`).
    RemembersRecruiter,
    /// Granted action: target seat gets link counter naming card's recruiter
    /// (`Seat::links`).
    LinkCounterToTargetSeat,
    /// On entry, may remove ash/hand ally/retainer/vampire cards for +1 life
    /// each (`Interrupt::EntryRemoveForLife`).
    EntryRemoveForLife,
    /// On entry, may store matching hand card unreplaced
    /// (`Interrupt::StoreOwnHand`).
    EntryStoreFromHand(CardFilter),
    /// Marker: once/combat ally uses stored card as basic-level vampire (no
    /// card played; advanced rules §1.8).
    UsesStoredCard,
    /// Vampires casting against burn n blood at tally, not a cost
    /// (rules-qa 49.2).
    TallyBloodAgainst(u8),
    /// Change target's votes/ballots to this side (or restrict future ones,
    /// never compel; RTR 19991001, advanced rules §3.7.6.3).
    ChangeTargetVotes(bool),
    PutOnAttemptingNow,
    /// Bled Methuselah's hand visible until action ends.
    PeekBledHand,
    RemoveUncontrolledTarget,
    /// Target burns `blood`, then +`stealth`; unable, nothing.
    StealthIfTargetBurnsBlood {
        blood: u8,
        stealth: u8,
    },
    /// Actor's initial strike this round gets first strike (not
    /// additional ones).
    InitialFirstStrikeThisRound,
    OpposingStrengthMinusThisRound(u8),
    /// CE strike rider: unlock opposing minion (not dodging) before combat ends
    /// (RTR 19970630, 20020501).
    UnlockOpponentWithCombatEnds,
    /// Actor torpors once it takes n damage this combat since play
    /// (LSJ 20010610; `Side::torpor_at`).
    TorporAtCombatDamage(u8),
    /// Opponent cannot strike this round unless burning n blood now (ally
    /// never; `Interrupt::BloodOrNoStrike`).
    OpposingBurnsOrNoStrikeThisRound(u8),
    /// Next decision may play combat card from opposing ash lending 1 basic
    /// Discipline (`Seat::mirror_play`).
    PlayCombatFromOpposingAsh,
    /// Burning actor vampire is removed from game instead; burn riders do not
    /// fire (LSJ 20021010; `BurnWait`).
    RemoveActorFromGame,
    /// Actor's side cannot use equipment or its Disciplines this combat
    /// (rules-qa 76.16).
    NoEquipmentThisCombat,
    /// Copy of this unique card that would contest it burns instead
    /// (LSJ 2006-10-16; `enter_library_contest`).
    IncomingCopyBurns,
    /// Success: actor gains declared Discipline level if another own ready
    /// vampire still has superior (`named_discipline`).
    GainNamedDiscipline,
    /// Master rider: put `name` from hand/ash on host free, or host takes
    /// `damage` (`Interrupt::NamedOntoOrDamage`).
    NamedOntoHostElseDamage {
        name: &'static str,
        damage: u8,
    },
    BurnOneHeld(Holding),
    /// Unlock rider: another ready own minion takes n damage.
    OtherReadyMinionDamaged(u8),
    /// Host-blocked rider: host's controller's prey may move an ash library
    /// card to library top (`Interrupt::AshToLibraryTop`).
    PreyAshToLibraryTop,
    /// At `HostBurnedOrToTorpor`, chosen vampire gains host's votes permanently
    /// (`Lasting::Votes`).
    ChosenGainsHostVotes,
    /// Every other seat's hand visible until turn ends (`turn_peeks`).
    PeekEachHandThisTurn,
    /// Move blood/life (and `equipment`) from acting to own other ready
    /// vampires (`Interrupt::CircleBlood`).
    BloodMovesFromActing {
        equipment: bool,
    },
    /// Target minion is card's choice for current action (`chosen_for`).
    ChooseTargetForAction,
    EnterWithCountersPerMethuselah,
    /// Move blood from target to own other ready vampires, 1 move each
    /// (rules-qa 68.10; `Interrupt::CircleBlood`).
    BloodMovesFromTarget,
    /// Player gains n votes on one side in current referendum
    /// (`referendum::Source::Card`).
    PlayerVotes {
        n: u8,
        favor: bool,
    },
    /// Matching own vampires (`every_methuselah` any seat's) gain n bank blood.
    BloodToOwnVampires {
        filter: &'static [Requirement],
        n: u8,
        every_methuselah: bool,
    },
    /// Target discards all matching hand cards (replaced), actor gains
    /// `blood_each` each; `put_on_actor` attaches 1 free.
    TargetDiscardsAllOf {
        filter: CardFilter,
        blood_each: u8,
        put_on_actor: Option<CardFilter>,
    },
    /// n bank blood to target and `Terms::SecondTarget` if each still legal.
    BloodToTargets(u8),
    /// Granted burn: acting minion takes n unpreventable environmental damage.
    ActingMinionTakesDamage(u8),
    /// Marker: opposing minion may end round 1 before range, taking card
    /// (`Side::end_option`; RTR 20020501).
    OpposingMayEndBeforeRangeTakingCard,
    /// Search library for matching equipment onto target (free, inferior,
    /// linked via `chosen_card`; `Interrupt::SearchEquipFor`).
    SearchEquipOntoTarget(&'static [CardFilter]),
    BurnChosenCard,
    /// n pending aggravated points on user's side become normal
    /// (non-gun first).
    AggravatedToNormal(u8),
    /// `Terms::Discard` moves onto vampire face down (`Minion::stored`),
    /// replaced; only it plays it (rules-qa 37.1).
    StorePickedOnHost,
    /// Blocks rider: `BlockRider` for blocking host after acting side's
    /// (PIB 20120214).
    BlockedCombatRider(BlockRider),
    /// Leaves play shuffled into owner's library, not burned.
    ShuffleSelfIntoLibrary,
    /// Unlock rider: other seats controlling ready `clan` minion look at
    /// controller's hand.
    HandSeenByReadyClanControllers(&'static str),
    /// Marker: blocked granted action has no combat and blocker does not lock.
    CancelCombatIfBlocked,
    /// Marker: votes/ballots in favor by vampires with these titles ignored.
    FavorIgnoredFromTitled(&'static [TitleClass]),
    /// Weapon rider: burns after strike if all damage prevented by cards
    /// requiring this Discipline (rules-qa 38.4).
    BurnIfAllPreventedByCardsRequiring(&'static str),
    /// Employ marker: if blocked, retainer attaches to acting minion now for
    /// free (LSJ 20090601).
    OnActingIfBlocked,
    /// Unlock rider: retainer with > 1 life burns 1, else steals 1
    /// blood/life from minion.
    RetainerDwindlesElseFeeds,
    /// Player sets next round's range unless an earlier setter did
    /// (PIB 20120214).
    SetNextRoundRange,
    /// On entry, attach master Discipline from own hand or burn ally
    /// (`Interrupt::DisciplineSearch`).
    EntryDisciplineMasterFromHandOrBurn,
    /// Unlock rider: controller picks a Discipline for card until next choice
    /// (`Interrupt::PlacedDiscipline`).
    ChooseCardDiscipline(&'static [&'static str]),
    /// Look at top of target library; reveal if no Discipline, then bearer may
    /// burn 1 blood to view hand.
    LookTopRevealIfNoDisciplineMayPeek,
    MethuselahVotesPerReadyClan {
        clan: &'static str,
        favor: bool,
    },
    /// Move `all` (or 1) counters to target as blood; counts as hunting ground
    /// fed either way (rules-qa 6.5).
    CountersToTargetBloodFed {
        all: bool,
    },
    /// Add 1 counter if fewer than n, else nothing.
    AddCounterBelow(u8),
    BurnPreyLibraryTop(u8),
    /// Target burns up to n blood, chosen at resolution (rules-qa 62.4;
    /// `Interrupt::BurnBloodUpTo`).
    TargetBurnsBloodUpTo(u8),
    /// Target has this clan and sect while attached (latest override wins;
    /// `Minion::deranged`).
    TargetClanAndSect {
        clan: &'static str,
        sect: crate::crypt::Sect,
    },
    /// Gain n pool if >= `min` pool was paid for target's scarce penalty
    /// (`Minion::scarce_paid`).
    GainPoolIfTargetScarcePaid {
        min: u8,
        n: u8,
    },
    /// Fetch matching cards from hand/library onto target (1, or pairs per 2
    /// cap > 4 if influenced last turn; LSJ 20051127).
    FetchHeldOntoTarget(&'static [Holding]),
    /// Target gets mandatory unlimited additional strike per round and burns
    /// `press_burn` at each press (LSJ 20010312, PIB 20121028).
    FrenzyStrikesEachRound {
        press_burn: u8,
    },
    /// Burn X pool to reduce bleed by `mul` * X + `plus`.
    ReduceBleedForPoolX {
        mul: u8,
        plus: u8,
    },
    /// Reduce bleed by 1 per card of this type in acting controller's hand
    /// at resolution.
    ReduceBleedPerActingHandCard(crate::library::CardType),
    /// On success after resolution/combats, may discard up to n cards, replaced
    /// (LSJ 20060426).
    DiscardUpToIfSuccessful(u8),
    HandSizeThisAction(i8),
    /// At tally, vampires voting on this vampire's final side gain `gain`,
    /// other side burn `burn` (0 if abstaining; LSJ 20020123).
    TallyBloodBySide {
        gain: u8,
        burn: u8,
    },
    /// Acting vampire's votes are doubled at tally.
    DoubleActingVotes,
    /// If blocked, enters as ally fighting blocker (`press` optional)
    /// then burns.
    FightsBlockerAsAlly {
        body: crate::library::Body,
        press: bool,
    },
    /// Political action card goes face down on user instead of ash; user plays
    /// it as from hand (`Minion::stored`).
    StoreActionCardOnActor,
    /// Blocked equip's weapon equips acting vampire now (cost as OOT),
    /// unusable in round 1.
    EquipActionWeaponNow,
    /// Remove burning minion (`BurnWait`) from game; gain `vampire_blood` or
    /// ally printed cost + `cost_plus`.
    RemoveBurningFromGame {
        vampire_blood: u8,
        cost_plus: u8,
    },
    /// Acting vampire counts as mortal ally until action ends, blood as life
    /// (`Lasting::AsMortalAlly`).
    ActsAsMortalAlly,
    /// From prey, seats with ready titled vampire may vote all in favor for
    /// `start` pool; decline raises cost by 1 actor blood (`FavorAuction`).
    FavorAuction {
        start: u8,
    },
    /// If voting in favor and passing by <= own cast votes, enters choosing
    /// user and caller with layer (`narrow_pass`).
    PutInPlayIfNarrowPass(Modifier),
    /// Move up to X blood from card's second chosen vampire to its first.
    MoveChosenBloodX,
    /// Barred allies and vampires (read live) cannot block this action
    /// (`Engine::blocker_barred`).
    CannotBlockThisAction {
        allies: AllyBar,
        vampires: VampireBar,
    },
    /// Each combat round with acting minion is at `Range`, after block riders,
    /// before other setters (PIB 20120214).
    ActingRangeEachRound(Range),
    /// Succeeding block fails and action continues; blocker stays unlocked and
    /// barred (`Engine::fail_block`).
    BlockFails,
    /// Minion whose block failed locks after a successful action's resolution.
    LockFailedBlockerIfSuccessful,
    /// Every minion gets `bleed` and `strength` this action (`no_weapons`
    /// bars weapon use).
    AllMinionsThisAction {
        bleed: i8,
        strength: i8,
        no_weapons: bool,
    },
    /// Acting vampire gets n votes in any referendum this action (blood
    /// hunts too).
    ActingVotesThisAction(u8),
    /// Younger vampire blocking successfully burns n blood before combat or
    /// block fails (`Engine::fail_block`).
    YoungerBlockerTollOrFails(u8),
    /// Put own counter on last combat opponent; at `steal_at`, burn counters
    /// and steal permanently (`Minion::transfusion`).
    SeatCounterOnLastOpponent {
        steal_at: u8,
    },
    /// Hand off blocked action to bearer (moves action cards here); bearer must
    /// attempt same action after or burn (`handed_off`).
    HandOffAction,
    /// User outside combat strikes beside own combatant in normal pair
    /// (`second_turn`; targeted as retainer, `Side::second`).
    JoinAsSecond,
    UnlockTargetHostAtDiscard,
    /// Marker: burns during controller's influence phase as an ordered due
    /// (rules-qa 28.9).
    BurnAtInfluence,
    HostBloodToCapacity,
    /// After successful hunt, attach card and its mode's layers to actor.
    PutOnActorIfHuntSuccessful,
    /// Remove declared ash card (`Terms::AnyAshPick`) from game.
    RemoveAshPick,
    /// As `RemoveAshPick`, actor hunting for card's capacity or starting life.
    EatAshPick,
    /// Move named ash equipment onto actor (inferior, reqs ignored, half cost
    /// from own ash, free from other's; LSJ 20100204).
    AshEquipmentToActor,
    TargetSeatBurnsPool(u8),
    /// Target seat yields copy of named vampire; uncontested, yours
    /// flips unlocked.
    TargetSeatYieldsContestedVampire,
    /// Draw n, then put n hand cards on library top one by one
    /// (`Interrupt::Bottom { top }`).
    DrawThenHandToTop(u8),
    /// No card of this name burns during this influence phase.
    SpareNamedAtInfluence(&'static str),
    /// Marker: burns when its uncontrolled vampire leaves region.
    BurnsLeavingUncontrolled,
    UnlockTargetAtDiscard,
    /// Target becomes slave of acting vampire's clan at resolution,
    /// replacing prior slavery.
    EnslaveTargetToActingClan,
    /// Lock target and `Terms::SecondTarget` if each still legal.
    LockTargets,
    UnlockActorIfHuntSuccessful,
    /// Move X announced blood (`Terms::BloodRange`) from actor to target.
    ActorBloodToTargetX,
    /// Rider: minion that played card burns n blood (controller's choice) or
    /// card burns (`Interrupt::BloodOrBurned`).
    ByBurnsBloodOrThisBurns(u8),
    BurnActorRetainers,
    /// Employ matching library (and `hand`) retainer at `extra_life` and -`off`
    /// cost; employ action (TOM 19960130; `RetainerSearch`).
    SearchEmploy {
        filter: CardFilter,
        extra_life: u8,
        off: u8,
        hand: bool,
    },
    /// From prey, each other seat may draw n cards (all or none;
    /// `DrawSource::Card`).
    EachOtherMayDraw(u8),
    /// Draw n after `EachOtherMayDraw`, discard down (`may_top` to library top;
    /// `DrawRise`, `discards_may_top`).
    DrawAfterOthers {
        n: u8,
        may_top: bool,
    },
    /// Store 1 matching hand card face down at resolution, none if none left
    /// (`Interrupt::StoreOwnHand`).
    StoreOneFromHand(CardFilter),
    /// Marker: own vampires play stored card as with basic `discipline`
    /// (`superior`: either), burned on play (LSJ 20051114, 20081126).
    VampiresPlayStoredAsIf {
        discipline: &'static str,
        superior: bool,
    },
    /// Steal target until next action ends (`forced_bleed`: mandatory bleed
    /// unless must hunt; `forced_bleeds`).
    TakeControlOfTargetUntilNextActionEnd {
        forced_bleed: bool,
    },
    /// Marker: as bleed resolves (0 too, redirected or not), lock a ready
    /// prey minion.
    LockMinionOfPrey,
    /// Target vampire permanently changes clan (`ActorBecomesClan`'s twin).
    TargetBecomesClan(&'static str),
    /// Target vampire becomes permanently sterile (`Minion::made_sterile`).
    TargetBecomesSterile,
    /// Target vampire permanently gains 1 level of `discipline`, up to superior
    /// (`Minion::gained_levels`).
    TargetGainsLevel(&'static str),
    /// 1 limited declinable additional strike only with newest weapon used this
    /// round and still borne (`Side::additional_with`).
    AdditionalStrikeWithUsedWeapon,
    /// May prevent n damage from opposing strikes each round of combat
    /// (`round_strike_prevents`; ANK 20200318).
    PreventStrikeEachRound(u8),
    /// Rider on hit: opponent uses only prevention requiring these Disciplines
    /// this round (`prevention_only_by`; LSJ 20050628).
    PreventableOnlyByStrike(&'static [&'static str]),
    /// n additional hand-only strikes this round (`Side::hand_only_strikes`).
    AdditionalHandStrikes {
        n: u8,
        limited: bool,
    },
    /// Burning actor in combat torpors instead; ally still burns (LSJ
    /// 19970224, ANK 20170412).
    TorporInsteadOfBurn,
    /// Actor goes to torpor with this round's damage, going-to-torpor step
    /// first (LSJ 20011214-4).
    ActorToTorpor,
    /// Inflicted hand strike damage this round torpors opposing vampire (and
    /// burns `burn_blood`) or burns ally (rules-qa 116.138).
    HandHitsSendDownThisRound {
        burn_blood: u8,
    },
    /// Minion attempting to block at resolution may cancel its attempt
    /// (rules-qa 121.66).
    AttemptingMayCancel,
    /// n preventable environmental damage on opponent as each press step begins
    /// (RTR 19970630, LSJ 20010312).
    PressStepDamageEachRound(u8),
    HostCannotBlockThisAction,
    /// Opposing minion's chosen weapon strike deals 0 damage
    /// (`Side::strike_harmless`).
    OpposingWeaponStrikeHarmless,
    /// Burn X picked hand cards, replaced after combat
    /// (`Interrupt::DiscardChosen::hold`).
    BurnChosenFromHandX,
    StrengthThisCombatPerX(u8),
    /// Lock actor and picks; each round before range or on combatant leaving,
    /// may swap combatant (`CombatCtx::free_fight`).
    FreeFight,
    /// Mend 1 landed normal damage on own combatant, or save 1 aggravated point
    /// past 1st from blood/burn.
    MendOwnCombatant {
        aggravated: bool,
    },
    InitialStrikeStrengthThisRound(u8),
    /// Once per combat round, player may cancel opposing maneuver
    /// (`MinionPurpose::CancelManeuver`).
    MayCancelOpposingManeuverEachRound,
    /// Target cannot fight, act, or block this turn
    /// (`Lasting::Sidelined`, ANK 20220429).
    SidelineTargetThisTurn,
    /// Controller's unlock: move counters onto recorded vampire as blood.
    CountersToChosenAsBlood,
    /// Put `Terms::XOwnAshCards` retainers on actor inferior/free; burn after
    /// this (`next_own_phase` next own) minion phase (`summoned`).
    AshRetainersOnActor {
        next_own_phase: bool,
    },
    /// Rider: controller sees hand of Methuselah who lost Edge
    /// (`Engine::lose_edge`).
    PeekEdgeLoserHand,
    /// Announce X: on success, employ/recruit up to X more from hand
    /// (`extra_hires`, `Interrupt::ExtraHires`).
    HiresOnSuccessX,
    /// Host gains Discipline level while in play, up to superior
    /// (`Minion::gained_levels`).
    HostGainsLevel(&'static str),
    /// +n damage to target combatant's chosen strike, keeping kind
    /// (`Side::raise_strike`).
    TargetStrikeDamagePlus(u8),
    /// Target retainer on host becomes own minion (`of`, life = counters,
    /// text/effects lost, +`strength_at_life`; LSJ 20051116-1).
    TargetRetainerRepresents {
        of: &'static crate::state::Represent,
        strength_at_life: (u8, i8),
    },
    /// Calling vampire (still in play) burns n blood if referendum is held and
    /// fails (rules-qa 43.1).
    CallerBurnsBloodIfReferendumFails(u8),
    BurnPoolPerCounter,
    /// Chosen minion's controller casts n votes per Red List minion in play
    /// (`Choice::CastGrantedVotes`).
    ChosenControllerVotesPerRedList(u8),
    TargetNoLongerRedList,
    /// Equipment attaches to target minion; equip is directed at another seat's
    /// target (LSJ 20090824).
    EquipOntoTarget,
    EquipActionUnlocksAtDiscard,
    /// Opponent cannot play cards requiring these Disciplines this combat
    /// (rules-digest D29).
    OpposingBarredDisciplines(&'static [&'static str]),
    /// Opposing werewolf ally (rules-qa 124.4) at resolution gets -n
    /// strength this combat.
    OpposingWerewolfStrengthMinus(u8),
    /// Fetch master Discipline card from library (or ash unless `library_only`)
    /// onto target/host (`Interrupt::DisciplineSearch`).
    SearchDisciplineMaster {
        to_target: bool,
        library_only: bool,
    },
    OwnReadyOfClanBloodToUncontrolledTarget(&'static str),
    /// Player discards whole hand, each card replaced (rules-qa 122.40).
    DiscardOwnHandReplaced,
    /// Rider: host vampire gains n hunting-ground blood unless fed this turn
    /// (rules-qa 6.5).
    HostHuntingGroundBlood(u8),
    /// Burn own locations one at a time for +1 pool each
    /// (`Interrupt::BurnLocationsForPool`).
    BurnOwnLocationsForPool,
    BurnOwnLibraryTopBurnSelfIf(crate::library::CardType),
    /// Move n blood from target to any seat's ready `clan` vampire at
    /// resolution (`MinionPurpose::BloodFromTo`).
    TargetBloodToReadyOfClan {
        clan: &'static str,
        n: u8,
    },
    /// Target combatant may use strike once this round (`round_strike`).
    TargetRoundStrikeOnce(StrikeKind),
    /// Another seat's vampire contested by uncontrolled target becomes
    /// chosen/against (RTR 19980928, LSJ 19990419).
    ChooseInPlayCopyOfTarget,
    /// Rider: active seat may pay n more pool to guess chosen vampire; right
    /// guess burns card (`MinionPurpose::GuessChosen`).
    GuessChosenForPool(u8),
    /// Add n counters when trophy moves to a vampire (`trophy_moved`).
    CountersWhenAwarded(u8),
    /// Moved to non-sterile vampire, becomes own `born` vampire of its
    /// clan/sect with `bank_blood` and master search.
    AwardBecomesVampire {
        born: &'static crate::state::Born,
        bank_blood: u8,
    },
    /// n unpreventable out-of-combat damage to acting and each retainer (order
    /// controller's, LSJ 20090617-2).
    DamageActingAndRetainers(u8),
    /// After successful bleed, target burns 1 library card per pool lost
    /// (LSJ 19970224).
    BurnBledLibraryPerPoolLost,
    GainEdgeAsPlayed,
    /// After combat, ready vampire combatants torpor; lost if continued or new
    /// combat starts (LSJ 20021126, RTR 20020501).
    CombatantVampiresToTorporAfterCombat,
    /// n unpreventable environmental damage out of combat on blocker.
    DamageBlocker(u8),
    NoBloodHuntThisAction,
    /// Move actor's latest resolved action modifier of Discipline from owner's
    /// ash to hand (LSJ 20090103).
    ResolvedModifierToHand(&'static str),
    PutOnActionCard,
    /// Marker: attached card returns to this card's controller's hand when
    /// about to burn (`Engine::burn_card_in_play`).
    ReturnsHostCardToHand,
    /// After successful action, put 1 corruption counter on a minion of a
    /// targeted seat (ANK 20180515).
    CorruptMinionOfTargetIfSuccessful,
    /// Combat defaults to long range now and each round start unless set
    /// (LSJ 20100709).
    LongRangeDefaultThisCombat,
    /// Optional press only to end combat this round and every round of combat.
    EndPressEachRoundThisCombat,
    /// Opponent's controller discards n random cards each normal strike
    /// resolution this combat.
    OpposingDiscardsAtRandomEachRound(u8),
    NextRoundOnlyHandStrikes,
    OpposingBarredLabelThisCombat(crate::library::Label),
    /// Pending aggravated damage of opposing strike resolves as normal (still
    /// aggravated for prevention, LSJ 20040812-2).
    StrikeAggravatedAsNormal,
    PreventStrikeAggravated,
    /// Immune to aggravated damage from every source this round (LSJ 20010627).
    ImmuneAggravatedThisRound,
    HandMeleeFirstStrikeThisRound,
    OpponentChoosesStrikeFirst,
    /// Target of canceled frenzy card gets optional press to end combat.
    CanceledFrenzyTargetEndPress,
    /// Granted action stealth for `sect` (`except` all other sects), live.
    StealthForSect {
        sect: Sect,
        n: i8,
        except: bool,
    },
    /// Target becomes acting vampire's clan while card remains attached.
    TargetBecomesActingClan,
    /// Actor's claimed city title makes this a baron title card for that city
    /// (PIB 20150306; `SecessionCity`).
    BaronOfActorCity,
    /// As `ChangeTargetVotes` on `CardInPlay::chosen`.
    ChangeChosenVotes(bool),
    /// As `CastTargetVotes` on `CardInPlay::chosen`.
    CastChosenVotes(bool),
    /// Unlock rider: host burns n blood/life (ally burns at 0); vampire unable
    /// to pay torpors.
    HostBurnsBloodOrLifeElseTorpor(u8),
    /// When burned by any effect, lock attached minion after
    /// (owner, 2026-11-19).
    BurnedLocksBearer,
    /// Present qualifying `Terms::MinionPicks` lose title.
    PicksLoseTitle,
    /// Present qualifying `Terms::MinionPicks` take n unpreventable damage
    /// out of combat.
    DamagePicks(u8),
    /// Present qualifying `Terms::MinionPicks` get `Lasting` until `Expiry`.
    PicksLasting(Lasting, crate::state::Expiry),
    /// Card passes to seat whose ash `Terms::AnyAshPick` came from.
    AshPickSeatTakesCard,
    /// User looks at this card's controller's hand (`Engine::peek`).
    PeekCardControllersHand,
    /// Steal target card in play (if ally's card, steals the ally).
    TakeControlOfTargetCard,
    /// Steal all in-play cards requiring Discipline (moving gear onto own
    /// vampires; directed at each controller, LSJ 20080803-2).
    TakeControlOfAllRequiring(&'static str),
    /// Move n blood from `Terms::UncontrolledSourceAny` (if still there) to
    /// target uncontrolled slot.
    UncontrolledSourceBloodToTarget(u8),
    UncontrolledTargetToReadyIfFull,
    /// Rider: each Methuselah burns n pool simultaneously (rules-qa 118.2).
    EachMethuselahBurnsPool(u8),
    /// Steal host permanently, moved to ready region out of torpor
    /// (`ControlTerm::ForGoodToReady`).
    StealHostToReady,
    /// As `PutOnActor` after play; second copy stays played to ash as a legal
    /// no-op (rules-qa 99.2).
    PutOnActorOnlyOne,
    /// If prey has ready vampire below capacity, n bank blood to one
    /// (controller's pick) and to host (`GainBlood`).
    PreyBelowCapacityVampireAndHostGainBlood(u8),
    /// After combat (lost if continued, RTR 20020501), n unpreventable damage
    /// to combatants and retainers (RTR 19970630, ANK 20170111).
    CombatantsDamageAfterCombat(u8),
    /// Employ declared matching retainer from own ash (`NameOwnAshCard`, employ
    /// action, TOM 19960130).
    EmployFromOwnAsh(CardFilter),
    /// Phase rider: controller discards matching hand card (replaced) or host
    /// locks (`Interrupt::LockOrDiscard`).
    DiscardOfElseLockHost(CardFilter),
    /// Acting cannot play combat cards requiring these Disciplines this action
    /// (`ActionCtx::combat_bars`).
    ActingNoCombatCardsRequiring(&'static [&'static str]),
    /// User steals this card unless controller discards a master card
    /// (`Interrupt::MayDiscardToKeep`).
    TakeControlOfSourceUnlessKept,
    /// Attach to uncontrolled card named by `Terms::PreySlot` if still there.
    PutOnNamedSlot,
    /// Declared uncontrolled minion of target seat burns n blood
    /// (`Interrupt::StealFromSlot`).
    BurnFromTargetSeatSlot(u8),
    /// Unlock-end rider: unless unlock paid, move to any seat's younger locked
    /// vampire or burn (RTR 19951017).
    MoveToYoungerLockedUnlessUnlockPaid,
    /// Acting burns X blood for +X stealth until end of turn
    /// (`Terms::XBloodToOneAboveIntercept`).
    ActingBurnsXForStealthThisTurn,
    /// Other seats bid pool to keep player alive (`Interrupt::BoonAuction`);
    /// high bid paid to them, else burns.
    BoonAuction,
    StealPoolFromControllerX,
    /// Controller gives n pool to Methuselah stored in `against`.
    GivePoolToAgainst(u8),
    /// Actor takes clan chosen by terms; latest override governs
    /// (`Engine::clan_override`).
    ActorClanFromTerms,
    /// Target (or `every` other seat) reveals hand except 1 card
    /// (`Interrupt::HideOneCard`).
    ShowHandButOne {
        every: bool,
    },
    /// Reveal target's top crypt card; actor burns/gains blood or unlocks to
    /// bleed them by `CryptBands`.
    RevealPreyCryptTopBands(&'static CryptBands),
    /// `Terms::PreySlot` to crypt bottom (created burn; attachments burn;
    /// `to_actor` blood to acting, rest to owner's pool).
    UncontrolledToCryptBottom {
        to_actor: u8,
    },
    /// Card being played has no effect on this card's host
    /// (`GameState::immune_to`; LSJ 20031125, 20040729).
    HostImmuneToPlayed,
    LookAtTargetLibraryTop(u8),
    /// User looks at a picked card in prey's uncontrolled region
    /// (`Interrupt::LookPreySlot`).
    LookAtPreyUncontrolled,
    /// Target loses blood gained from action's hunt (`hunt_blood`) to bank.
    TargetLosesHuntBlood,
    /// Rider: may lock to move `blood` bank blood and fetched Master:
    /// Discipline to own ready vampire (`MayLockForDisciplineSearch`).
    MayLockForDisciplineSearch {
        blood: u8,
    },
    /// Unlock every own infernal minion (not the infernal unlock,
    /// LSJ 20050228-2).
    UnlockControlledInfernal,
    /// `AttemptingIntercept` of X from ability terms.
    AttemptingInterceptX,
    AddCountersPerX(u8),
    /// Acting takes counters in unpreventable damage now; combat ends if
    /// it leaves ready.
    DamageActingNowPerCounter,
    /// Target banished to controller's (not owner's) uncontrolled region.
    TargetToControllersUncontrolled,
    /// Qualifying `Terms::XMinionPicks` abstain as `Abstain` (RTR 19991001).
    AbstainPicks,
    /// Each `Terms::XMinionPicks` abstains or has votes set to player's chosen
    /// side (`CoercedSide`; PIB 20131014).
    CoercePicks,
    /// Each voting vampire locks as it votes (`spare_own` spares user's).
    LockVampiresAsTheyVote {
        spare_own: bool,
    },
    /// If referendum failed with `sect` acting, move up to `up_to` blood from
    /// it to player (`MoveBloodUpTo`).
    ActingBloodToActorIfReferendumFails {
        up_to: u8,
        sect: Sect,
    },
    /// If referendum passed, caller's controller burns n pool after effects
    /// (LSJ 20090115-2).
    CallerBurnsPoolIfPasses(u8),
    /// At tally, each seat but caller's voting in favor burns n pool
    /// (RTR 20010711).
    TallyPenaltyFavorOthers(u8),
    LockTargetAtEndIfReferendumPasses,
    /// Bled seat discards 1 matching card from top n of library
    /// (user's choice).
    BledDiscardsFromLibraryTop {
        n: u8,
        of: CardFilter,
    },
    /// On success, move card played by actor during action from ash to hand
    /// (`PlayedCardToHand`; LSJ 20031112, 20041115).
    PlayedCardToHandIfSuccessful,
    /// Unlock rider: lock every own minion with this card's name.
    LockOwnCopies,
    /// Host gains chosen Discipline level (`Terms::AnyDiscipline`) until
    /// controller's next unlock.
    HostChosenLevelUntilUnlock,
    /// As `StoreOneFromHand`, paying card's cost on store (only
    /// payable offered).
    StoreOneFromHandPaid(CardFilter),
    /// Marker: bearer vampire uses stored card free as with `discipline`
    /// (`superior`), not a play, burned on use (PIB 20121014, ANK 20180627-1).
    BearerUsesStoredAsIf {
        discipline: &'static str,
        superior: bool,
    },
    ShuffleLibraryTop(u8),
    /// On success, fetch matching library card into play paying pool cost (reqs
    /// ignored), shuffle (ANK 20200810).
    SearchPutInPlayPaid(&'static [CardFilter]),
    /// Rider: each ready vampire of `clan` (any seat's) burns n blood.
    ReadyOfClanBurnBlood {
        clan: &'static str,
        n: u8,
    },
    /// Rider: prey's ready vampires with effective `title` burn n blood.
    PreyReadyTitledBurnBlood {
        title: TitleClass,
        n: u8,
    },
    /// Gain pool equal to target card's cost less location reduction, read
    /// before burn (LSJ 20061207, 20091124).
    GainPoolTargetCardCost,
    /// Strike rider: once landed, no prevention from equipment this round
    /// (`Side::no_equipment_prevention`).
    EquipmentProofStrike,
    StrikePlusX,
    /// Opponent's controller discards n random cards, replaced after combat.
    OpposingControllerDiscardsAtRandomHeld(u8),
    /// Player discards chosen card from opponent's controller's hand, replaced.
    OpposingControllerDiscardsChosen,
    /// Each own ready vampire gains blood on burned opponent (or latest
    /// diablerized victim; LSJ 19970410, 20020411).
    ReadyVampiresGainBurnedBlood,
    BurnActorSeduction,
    TargetCombatManeuver,
    /// User's vampire burns X + n blood (X from terms).
    ActorBurnsBloodXPlus(u8),
    /// Acting steals all life from target retainer as blood; retainer burns.
    StealTargetRetainerLife,
    /// Success: random card from target hand to ash, declared ash library card
    /// (`ash_named`) to hand; if gone, nothing.
    ExchangeRandomHandForNamedAsh,
    /// Host burns blood/pool cost of played card as as-played window takes use.
    HostBurnBloodPlayedCost,
    /// Move X counters (terms) onto uncontrolled target, over capacity too
    /// (rules-qa 28.3).
    CountersXToUncontrolledTarget,
    /// Card's chosen minion (if in play) burns n blood or ally life.
    ChosenBurnsBlood(u8),
    /// Marker: when burned, chosen minion burns n blood or life
    /// (rules-qa 125.142).
    BurnedChosenBurnsBlood(u8),
    /// User burns n life if action is blocked and combat starts (LSJ 20010716).
    UserBurnsLifeIfBlockCombat(u8),
    /// Success: burn X announced counters (`Interrupt::ActionX`) to give
    /// acting X blood.
    CountersXToActorBlood,
    /// Success: put declared ash retainer on target (inferior, free) with n
    /// pathos counters.
    AshRetainerOntoTarget(u8),
    /// Move n blood from `Terms::PreySlot` (if still there) to own pool.
    UncontrolledSourceBloodToPool(u8),
    /// Action card removed from game at resolution, not if blocked
    /// (ANK 20170331).
    RemoveThisCardOnResolution,
    /// Shuffle up to n picked own ash library cards into library
    /// (`Interrupt::AshurPicks`).
    ShuffleAshIntoLibraryUpTo(u8),
    /// Success: burn `ActionCtx::slot_steal`, acting pays its blood X (short,
    /// nothing) to owner's pool (LSJ 20020208).
    BurnNamedSlotForItsBlood,
    /// Lose 1 master phase action on next master phase (as OOT master).
    SpendOutOfTurnMaster,
    /// Look at random target hand card; attach equipment/retainer to acting
    /// free (burn if illegal); owner replaces.
    RandomTargetHandCardOntoActor,
    /// Rider: prey burns top library card; if `of`, host gains `blood`.
    PreyBurnsLibraryTopHostGainsIf {
        of: CardType,
        blood: u8,
    },
    /// Strike rider: +n damage of strike's kind if opponent is ally at
    /// resolution (TOM 19960225).
    StrikePlusVsAlly(u8),
    /// Next hand/melee strike this combat deals aggravated damage, spent
    /// even if dodged.
    AggravatedNextHandOrMeleeStrike,
    AggravatedMeleeThisCombat,
    /// Strike rider: +X non-aggravated damage (no double-dip on +damage auras).
    StrikePlusNormalX,
    /// Actor's player discards X random cards, replaced (rules-digest §3.22).
    ActorDiscardsXAtRandom,
    /// Cancel waiting diablerie (unsuccessful); diablerist burns
    /// `diablerist_burns` blood (rules-qa 121.20).
    CancelDiablerie {
        diablerist_burns: u8,
    },
    /// Diablerist burns now; diablerie proceeds (victim burns once, nothing
    /// gained; LSJ 20011008).
    BurnDiablerist,
    /// Card put in play remembers controller of vampire actor just burned
    /// (`CardInPlay::against`).
    RememberBurnedController,
    /// Actor plays `Terms::StrikeFromHand` non-ranged strike as ranged with no
    /// cancel window (RTR 20010711, owner rules-qa 131.5).
    PlayStrikeFromHandAsRanged(&'static str),
    /// Opposing hand strikes this round deal normal damage back equal to damage
    /// inflicted, prevented or not (RTR 19970630).
    ReflectsHandDamageThisRound,
    /// Going-to-torpor closed for both; combat ends once damage lands
    /// (LSJ 20010524, 20030710).
    CombatEndsAsDamageLands,
    /// Actor gains half capacity (rounded down) of prey's burned vampire
    /// (`Requirement::ActorBurnedPreyVampire`).
    GainHalfBurnedPreyVampireCapacity,
    /// Target combatant gets mandatory press only to continue
    /// (`Side::mandatory_press`).
    TargetMandatoryContinuePress,
    /// Target combatant gains n blood after combat if still ready
    /// (`after_combat_gain`).
    TargetGainsAfterCombat(u8),
    /// Opponent ready after combat regains blood/life lost to combat damage
    /// from play on (ANK 20220525; rules-qa 122.97).
    OpposingRegainsLostAfterCombat,
    /// This round, opposing maneuver/press cards (and `strike_cards`) cost +1
    /// blood once (ANK 20241106).
    OpposingCardsCostThisRound {
        strike_cards: bool,
    },
    /// Equip top library weapon free without contest, burn (`shuffle_back`) at
    /// end or if unmet (TOM 19951212-1, LSJ 20001019, RTR 20010711).
    EquipFirstWeaponFound {
        shuffle_back: bool,
    },
    /// Combat ends; bottom own crypt vampire enters ready (half/all blood, no
    /// contest) to fight opponent, then removed.
    IllusionaryCombat {
        full: bool,
    },
    /// No vampire of blocker's clan may block acting vampire this turn
    /// (`clan_block_bans`).
    BarBlockersClanThisTurn,
    /// Acting seat's vampires cannot perform this action again this turn
    /// (`nra_seatwide`).
    BarSameActionForOwnVampires,
    /// Actor takes blocked action's combat; action stays blocked, acting
    /// unlocked (advanced rules §5.7.2).
    ActorTakesBlockedCombat,
    /// Actor becomes blocker, locked, resolving the block with it
    /// (LSJ 20050304, 20071210).
    ActorBecomesBlocker,
    /// 1 corruption on blocker; at capacity/cost, may steal it with no combat
    /// (`corrupt_may_steal`).
    CorruptBlockerMayStealAtCapacity,
    /// Blocked employ/recruit succeeds for blocker with no combat (still
    /// blocked for readers; LSJ 20030701-2, 20090901).
    BlockedActionSucceedsForBlocker,
    ActingSeatTakesCard,
    /// Burn every copy of this card name user controls (LSJ 20010716).
    BurnCopiesYouControl,
    /// On granted burn, burned card's host burns n blood/life (ally at 0 burns;
    /// rules-qa 73.5).
    BurnedCardHostLosesBloodOrLife(u8),
    /// Each ready vampire of target's clan (read before burn) burns n blood.
    ReadyOfTargetClanBurnBlood(u8),
    TargetSeatBurnsEdge,
    /// Target seat discards n at random, burns top `burn` of library, then
    /// replaces (ANK 20180725).
    TargetSeatDiscardsAtRandomBurnsTop {
        n: u8,
        burn: u8,
    },
    /// Ash pick to ready region (`lock`, owner kept) with 1 blood/life
    /// (inferior ally; LSJ 20100204).
    AshPickToReady {
        lock: bool,
    },
    /// Ash equipment moved onto actor free, inferior, owner kept, with 3 pathos
    /// counters (LSJ 20060209; `pathos`).
    AshEquipmentMovedToActor,
    /// Card remembers action's target card (`CardInPlay::chosen_card`).
    RememberTargetCard,
    HostControllerBurnsLibraryTop(u8),
    HostControllerBurnsPool(u8),
    /// Put 1 `MinionCounter` on host (`Minion::counters`).
    HostCounter(MinionCounter),
    GivePoolToTargetController(u8),
    /// On leaving uncontrolled, may equip matching card from hand paying cost
    /// (`EquipFromHandOnEntry`).
    EquipFromHandOnEntry(CardFilter),
    /// Put 1 `MinionCounter` on acting minion on granted action success.
    ActorCounter(MinionCounter),
    /// Put 1 `MinionCounter` on target minion on granted action success.
    TargetCounter(MinionCounter),
    /// On entry before contest, predator steals until controller's next unlock
    /// (`ControlTerm::UntilGiversUnlock`).
    ToPredatorUntilYourUnlock,
    /// Declared ash library cards (up to n) shuffled into library
    /// (LSJ 20010627).
    NamedAshCardsToLibraryShuffled(u8),
    /// Acting vampire permanently becomes clan declared (`NameClan`).
    ActorBecomesNamedClan,
    /// Equipment gained by this action moves onto target (move, not
    /// equip; LSJ 20050217).
    ActionEquipmentToTarget,
    /// From referendum on, no action modifiers for rest of action
    /// (LSJ 20001109).
    NoActionModifiersRestOfAction,
    ReadyVampiresOfTargetSeatBurnBlood(u8),
    /// Target cannot block `clan` vampire this turn (acting's clan read live).
    TargetCannotBlockClanThisTurn(&'static str),
    /// Lock every ally in play; action directed at each other controller
    /// (LSJ 20080809-1, RTR 20081119).
    LockAllAllies,
    /// Retainer takes no damage from employer (RTR 19941109).
    ImmuneToHostDamage,
    /// At end of every turn, locked host may burn n blood to unlock.
    HostMayUnlockForBlood(u8),
    /// This round, n aggravated points land as normal (still aggravated for
    /// other readers; RTR 20111202).
    AggravatedPointsAsNormal(u8),
    /// Card remembers target Methuselah in `against`.
    RememberTargetSeat,
    /// Target locks and action fails into combat with acting at once
    /// (TOM 19950829).
    FailsIntoCombatWithTarget,
    /// Unlock rider: active's `clan` vampires burn n blood or lock.
    ActiveClanBurnsBloodElseLocked {
        clan: &'static str,
        n: u8,
    },
    LockReadyOfClan(&'static str),
    /// Target burns 1 blood and unlocks once every other hold is paid
    /// (rules-qa 121.105).
    TargetBurnsBloodToUnlock,
    LookAtTargetSeatUncontrolled,
    /// Unlock-end: unless this copy's unlock was paid this phase, burn host.
    BurnHostUnlessUnlockPaid,
    /// Move card onto target minion without locking it (rules-qa 49.4).
    MoveSelfToTarget,
    /// Target's clan is this while attached, sect kept (LSJ 19970703;
    /// rules-qa 126.3).
    TargetClanOverride(&'static str),
    /// Hold declared own ash crypt card out of play on this card
    /// (LSJ 20040812).
    HoldNamedAshVampire,
    /// Master-end rider: held vampire with counters >= capacity enters ready
    /// with them as blood; card burns.
    HeldVampireToReadyAtCapacity,
    /// Other seats bid clockwise from prey for target; top 2 pay player
    /// (LSJ 20030604).
    AuctionAmongOthers,
    /// Card contests target card as if same card, both face down
    /// (LSJ 20010613).
    ContestTargetCard,
    /// Declared hand cards enter as 1-cap clanless `sect` vampires (-1 stealth,
    /// no bleed/political; LSJ 20071001-1).
    NamedHandCardsToCreatedVampires {
        sect: crate::crypt::Sect,
    },
    /// Target card's host burns n blood, up to what it has (LSJ 20010816).
    TargetCardHostBurnsBlood(u8),
    /// Target card's host gains printed cost as blood (`no_cost` if none).
    TargetCardHostGainsCostAsBlood {
        no_cost: u8,
    },
    /// On entry, remove `clan` vampire from ash (or uncontrolled for
    /// `uncontrolled_pool` pool) or burn.
    EntryRemoveClanVampireOrBurn {
        clan: &'static str,
        uncontrolled_pool: u8,
    },
    /// Move onto opposing minion as windowless mode; burns if target cannot
    /// hold equipment (LSJ 19980831).
    BecomeOnOpposing,
    /// Windowless-mode marker: card keeps printed type (LSJ 20100527).
    KeepsCardType,
    /// Marker: card's controller tracks controller of minion that used it
    /// (RTR 19960708).
    ControllerFollowsUser,
    /// +n strength this combat, +n more per new round (copies add,
    /// advanced rules §1.15).
    StrengthGrowingThisCombat(u8),
    /// This round, as strike damage lands, opponent takes same environmental
    /// damage (`Engine::stage_reflection`).
    ReflectsLandedStrikeDamageThisRound {
        aggravated: bool,
    },
    /// Strike rider: opposing vampire gains n blood after combat unless dodged
    /// (RTR 19970630) or continued (RTR 20020501).
    OpposingGainsBloodAfterCombat(u8),
    /// Strike rider: minion torpors ready after combat; lost if continued
    /// (RTR 19970630, 20020501).
    ActorToTorporAfterCombat,
    /// 1 additional strike this round (`limited`), that strike alone at +n
    /// strength (LSJ 19970331).
    AdditionalStrikeWithStrength {
        strength: u8,
        limited: bool,
    },
    /// Burning vampire torpors instead; saved diablerie is unsuccessful
    /// (LSJ 19970224; rules-qa 121.20).
    TorporInsteadOfBurning,
    /// Inflict n extra non-strike damage after preventions, with own prevention
    /// (LSJ 20020108, 20070930).
    InflictExtraDamage(u8),
    /// Cancel actor's strike (and its card's whole effect) and choose again
    /// (RTR 20040501).
    RechooseOwnStrike,
    RemoveBledCryptTop,
    /// Flip coin: heads unblockable; tails acting takes n unpreventable
    /// environmental damage.
    CoinFlipUnblockableOrDamage(u8),
    /// At most n counters on this card (`counter_room`; LSJ 20040518).
    CountersCap(u8),
    /// Weapon rider: +1 damage per counter on weapon, own strikes only
    /// (LSJ 19980112).
    StrikePlusSourceCounters,
    /// Weapon rider: if strike inflicted damage, +1 counter at round end
    /// once/round (LSJ 20020509; rules-qa 116.138).
    CounterAtRoundEndIfHit,
    /// Ally may burn instead of own location burned by another seat
    /// (`Interrupt::MayBurnAllyForLocation`).
    MayBurnInsteadOfOwnLocation,
    /// Success: move 1 counter from target card to declared matching card if
    /// room (`Interrupt::CounterDestination`).
    MoveTargetCounterToChosen(&'static [Requirement]),
    /// Increase action's damage inflicted or blood burned by n.
    ActionBurnPlus(u8),
    /// n unpreventable non-aggravated damage out of combat on target.
    UnpreventableDamageTarget(u8),
    /// n unpreventable non-aggravated damage out of combat on acting minion.
    UnpreventableDamageActing(u8),
    /// n unpreventable non-aggravated damage out of combat on acting from
    /// in-play ability.
    UnpreventableDamageActingNow(u8),
    /// n unpreventable non-aggravated damage out of combat on target
    /// card's host.
    UnpreventableDamageTargetCardHost(u8),
}
