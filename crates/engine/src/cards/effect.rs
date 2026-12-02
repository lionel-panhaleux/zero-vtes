//! Card, ability, action, combat, vote, entry, and rider effect vocabulary
//! (`Effect`).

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
    /// Move 1 counter from this card to the target minion; none left, each
    /// vampire of the clan burns 1 blood per counter or is burned (Week of
    /// Nightmares).
    CounterToTarget(&'static str),
    /// The granted action is a hunt, successful only if it gains blood
    /// (Week of Nightmares; LSJ 20050720-2).
    HuntAction,
    /// The card action is a rescue for every rescue reader: its discounts,
    /// stealth, unlock and riders (Sense Vitality; owner, rules-qa 124.204).
    RescueAction,
    /// Leave rider: a vampire of capacity n or less sent to torpor gets 1
    /// hostage counter (Carver's Meat Packing and Storage).
    HostageOnTorpor(u8),
    /// Add X blood to the target, X the vampires with hostage counters.
    BloodPerHostage,
    /// Burn the target vampire's hostage counters.
    BurnTargetHostages,
    /// Unlock the acting minion of the clan after a successful action
    /// (Warsaw Station).
    UnlockActingIfSuccessful(&'static str),
    /// The acting minion unlocks after resolution if the action is
    /// successful (Hag's Wrinkles [thn]).
    UnlockActorIfSuccessful,
    /// The acting minion unlocks at the end of the action, if still ready
    /// (Big Game).
    UnlockAtEndIfReady,
    /// Move the target vampire from torpor to its controller's ready region
    /// (Chantry).
    TargetLeavesTorpor,
    /// A ready vampire of the clan the user controls burns 1 blood, chosen
    /// as it resolves (Chantry's cost).
    OwnClanBurnsBlood(&'static str),
    /// The card's second chosen vampire is its terms' (`Terms::OwnOfClan`:
    /// Toreador Grand Ball).
    ChooseSecondOfClan(&'static str),
    /// The card's chosen vampire is its terms' (Priority Contract).
    ChooseOwnOfClan(&'static str),
    /// Burn this card to gain n pool as the host is about to leave the
    /// ready region (Priority Contract): also as its controller is ousted
    /// (ANK 20180129-2), and if the card goes with it (PIB 20150512).
    PoolWhenHostLeaves(u8),
    /// Leave rider: the controller gains n pool when a ready minion of
    /// their prey's is burned or sent to torpor (Frontal Assault).
    ControllerGainsPoolIfPrey(u8),
    /// As the influence phase begins, burn this card and 1 pool per ready
    /// minion of the prey (Frontal Assault).
    BurnAtInfluencePerPreyReady,
    /// Add n blood to the acting minion (The Anarch Free Press).
    BloodToActing(u8),
    /// Exchange a hand card for an ash heap card requiring an Anarch
    /// (Garibaldi-Meucci Museum): both named on use (LSJ 20000222), Anarch
    /// or baron requirements only (ANK 20250320).
    ExchangeForAnarchCard,
    /// +1 discard phase action (`unlock_anarch`: Powerbase: Los Angeles's
    /// Anarch-discard unlock via `Seat::granted_dpa`; false on Silas).
    GrantDiscardAction { unlock_anarch: bool },
    /// The target vampire becomes the card's chosen one as it is played
    /// (`CardInPlay::chosen`, The Rack).
    ChooseTarget,
    /// n pool moved from the user's prey to this card, as counters (419
    /// Operation); their last pool ousts them.
    PreyPoolToCounter(u8),
    /// Unlock rider: n pool moves from the controller's prey's pool to
    /// theirs (Gambit Accepted).
    PreyPoolToController(u8),
    /// The user gives n pool to the controller of the card used (Convento
    /// da Penha).
    PayPoolToCardController(u8),
    /// The player loses n victory points as the card is played (Gambit
    /// Accepted).
    LoseVictoryPoints(u8),
    /// An in-play ability's target vampire becomes its card's chosen one
    /// (Powerbase: Luanda).
    CardChoosesTarget,
    /// The actor becomes the card's chosen one (Clandestine Contract: "this
    /// Assamite is chosen for this contract").
    ChooseActor,
    /// The new controller rechooses a ready vampire as control changes
    /// (The Rack): read on the card's first mode.
    RechoosesOnControlChange,
    /// Add n blood to the card's chosen vampire, torpor included (The Rack;
    /// PIB 20150522), the controller's choice (ANK 20200130-2).
    BloodToChosen(u8),
    /// Give the prey control of this card (Anarch Troublemaker).
    GiveToPrey,
    /// Lock up to n of the prey's vampires, chosen as it resolves, a locked
    /// one legal (Anarch Troublemaker; PIB 20121031).
    LockPreyVampires(u8),
    /// An ability's cost in the influence phase's transfers (Wider View).
    SpendTransfers(u8),
    /// +n transfers left this influence phase, at any moment of it
    /// (Ennoia's Theater; RTR 20180303).
    GainTransfers(u8),
    /// Move n blood from the target minion to this card (Wasserschloss Anif).
    BloodToCard(u8),
    /// Move all counters on this card to the target in the uncontrolled
    /// region, over capacity too (Wasserschloss Anif; rules-qa 28.3).
    CountersToUncontrolledTarget,
    /// A granted action's stealth for a titled acting vampire, read live
    /// (Powerbase: Barranquilla).
    StealthForTitled(i8),
    /// A granted action's stealth for a clan, read live on the acting
    /// minion (Wasserschloss Anif, Toreador Grand Ball).
    StealthForClan { clan: &'static str, n: i8 },
    /// Draw 1 crypt card, then remove one from the uncontrolled region,
    /// chosen as it resolves (Wider View).
    DrawCryptThenRemove,
    /// Reveal the crypt's top card: a vampire of the clan is drawn with
    /// blood, else bottomed (Family Gathering) or, `if_younger` than the
    /// acting vampire and `shuffle`, shuffled back (Mesu Bedshet).
    RevealCryptTop {
        clan: &'static str,
        blood: u8,
        if_younger: bool,
        shuffle: bool,
    },
    /// Remove the crypt's top card; of the clan, a non-titled vampire the
    /// user controls (chosen as it resolves) becomes Anarch (Gilbert Duane).
    RemoveCryptTopAnarch(&'static str),
    /// The master card enters play as an ally with this type line; not
    /// recruited, so it may act this turn (Jake Washington).
    BecomesAlly(crate::library::Body),
    /// Add the ability's count X (`Terms::Count`) blood to the target
    /// (Jake Washington).
    BloodToTargetX,
    /// Lock the target card in play (Powerbase: Savannah's cost).
    LockTargetCard,
    /// The steal of the target under way is replaced: the target burned,
    /// the acting minion taking n unpreventable damage (Sound of a Breaking
    /// Oath's reaction; `Modifier::StealReplacedByBurn`).
    StealReplacedByBurnNow(u8),
    /// After a diablerie: the victim back from the ash heap to its owner's
    /// ready region, the diablerist's blood moved to it, the diablerist
    /// removed from the game (Subdued by the Blood; the victim's old cards
    /// and counters lost, LSJ 20081120).
    DiablerieUndone,
    /// Unlock the target card in play; if it did, neither it nor this card
    /// unlocks as normal on its controller's next unlock phase (House of
    /// Sorrow).
    UnlockTargetCardBothSkipNext,
    /// Ashur Tablets' three-copy payoff, checked as a copy enters play; the
    /// cards chosen then (LSJ 20091030).
    AshurTablets,
    /// Life Boon's gift: X pool (`Terms::BoonPool`) to the target, no
    /// longer about to be ousted; the card in play remembers them.
    GiveBoonPool,
    /// Steal 1 pool from Life Boon's Methuselah, the last one ousting them.
    StealPoolFromBoonTarget,
    /// Combat ends at once, no strike resolving; lock and torpor land once
    /// it has ended (Rötschreck; LSJ 20070907), not if it continues (RTR
    /// 20020501).
    RotschreckEndsCombat,
    /// The target combatant cannot use equipment nor press to end combat
    /// this round, and the round has a press only to continue (Frenzy).
    FrenzyRound,
    /// After `PutInPlay`, the card becomes a vampire of the `sect` printed,
    /// else its sire's (Childe of the Revolution, The Embrace; rulebook
    /// "Sect"; rules-qa 32.6); `master_search`: its Discipline master
    /// search, if the actor meets these (Bamba: a magaji), with
    /// `blood_from_sire` blood it may move from the actor.
    BecomesVampire {
        sect: Option<Sect>,
        /// The clan printed (Create Gargoyle, Hatchling), its sire's, or
        /// none (Thin-Blooded Seer).
        clan: BornClan,
        /// A slave of its sire's clan (Create Gargoyle; `Minion::slave_of`).
        slave: bool,
        master_search: Option<&'static [Requirement]>,
        blood_from_sire: u8,
        /// Must hunt this turn (Childe of the Revolution).
        must_hunt: bool,
        /// Cannot perform actions this turn (Third Tradition: Progeny).
        idle: bool,
        /// Its capacity and Disciplines (1, none: `NEWBORN`; or the
        /// card's own, written in its definition: Nosferatu Bestial).
        born: &'static crate::state::Born,
    },
    /// Put this card on the target minion.
    PutOnTarget,
    /// The host imbued leaves the incapacitated region and gains 1 life up
    /// to its starting life (rulebook "Appendix: Imbued Rules" 5).
    LeaveIncapacitated,
    /// On success, a monster of the targeted prey's, torpid too, at random,
    /// enters combat with the acting minion (Muse of Flame).
    EnterCombatWithRandomPreyMonster,
    /// As `LeaveIncapacitated`, the target imbued (Bond).
    TargetLeavesIncapacitated,
    /// "[n CONVICTION]" from the target imbued, its player choosing which
    /// (The Rose Foundation: "burn a conviction from a ready imbued you
    /// control").
    BurnTargetConviction(u8),
    /// A granted action "that costs 1 conviction" (every card's is 1): named
    /// as announced, the acting imbued's, burned at resolution (Travis,
    /// John; RTR 20111202).
    PayConviction,
    /// Unlock rider: another ready imbued its controller controls, of their
    /// choice, takes n unpreventable damage (Béatrice "Oracle171" Tremblay).
    OtherReadyImbuedDamaged(u8),
    /// Rider: the counters on this card burn (Surge, as the action ends).
    ClearCounters,
    /// The action fails and the acting minion enters combat with the host
    /// at once, the action going on until it ends (Champion; LSJ 20070217,
    /// 20070214-2).
    FailsIntoCombatWithHost,
    /// The user looks at the hand of the combat opponent's controller: the
    /// host's (Foresee), the actor's (Lessons in the Steel).
    PeekOpponentControllersHand,
    /// The user may then cancel the combat; the host blocking, the action
    /// continues as if unblocked (Foresee; ANK 20190116, LSJ 20070808-1).
    MayCancelCombat,
    /// The host's combat opponent takes environmental damage equal to its
    /// strength (Shame; RTR 19970630).
    DamageOpponentByStrength,
    /// The conviction this granted action paid moved from its player's ash
    /// heap to the target imbued (Inspire).
    PaidConvictionToTarget,
    /// The card granting this bleed burns only as it resolves, not if
    /// blocked or canceled (Strike with Conviction; LSJ 20060421).
    BurnSourceOnResolution,
    /// Rider: the host imbued burns n conviction, its player choosing which
    /// (Earl "Shaka74" Deams).
    HostBurnsConviction(u8),
    /// Its user looks at the top n cards of `of`'s library (Anna Suljic,
    /// Tiberius, Weirding Stone, Sweeper).
    LookAtLibraryTop { of: LibraryOf, n: u8 },
    /// Look at the top n cards of the target Methuselah's library and burn
    /// up to one of them (Tapestry of Blood; `Interrupt::BurnFromLibraryTop`).
    LookAtTargetLibraryTopBurnOne(u8),
    /// Steal up to n blood from an uncontrolled minion of the target
    /// Methuselah's region to the actor, both named as announced (San
    /// Lorenzo de El Escorial; `Interrupt::StealFromSlot`).
    StealFromTargetSeatSlot(u8),
    /// A burned vampire of capacity above `burned_above`: this card burns
    /// and its controller searches their crypt for a vampire of capacity
    /// below `below`, ready with 1 blood, not acting this turn (Virolax
    /// Facility; `Interrupt::CryptToReady`).
    CryptVampireToReady {
        burned_above: u8,
        below: u8,
        blood: u8,
    },
    /// The card looked at a master, the host vampire with n blood: its
    /// player may burn n of it to burn that card (Weirding Stone;
    /// `Interrupt::MayBurnLookedMaster`), the look's information its own.
    MayBurnLookedMaster(u8),
    /// Granted action: the target vampire gets the title (Tobias Smith).
    TargetGetsTitle(crate::crypt::Title),
    /// Granted action: the acting slave is no longer one, and becomes
    /// Independent (Virstania, The Great Mother).
    ActorFreedFromSlavery,
    /// Its user may search its library or ash heap for a card of the
    /// holdings and put it on the target minion (Umdava;
    /// `Interrupt::SearchOnto`).
    SearchOntoTarget(&'static [Holding]),
    /// After its user looked at its own library's top card, the host
    /// vampire with n blood: its player may burn n of it to move that card
    /// to the bottom (Kurt Densch; `Interrupt::MayBottomLooked`).
    MayBottomLookedForBlood(u8),
    /// The host imbued may gain a conviction from its player's hand or ash
    /// heap, `library` too (Leaf, Xian, Erick, Abjure).
    GainConviction { library: bool },
    /// The acting imbued may gain a conviction from its player's hand or
    /// ash heap, on success (Respire).
    ActingGainsConviction,
    /// "[n CONVICTION]": the host imbued burns n of its conviction cards,
    /// its player choosing which (rulebook "Appendix: Imbued Rules" 2;
    /// RTR 20111202).
    BurnConviction(u8),
    /// "Doesn't gain a conviction as normal when entering play" (Liz
    /// Thornton): an entry marker.
    NoEntryConviction,
    /// As it enters play, its player may search their library (shuffled
    /// after) or hand for a power requiring the virtue and put it on it
    /// (Inez "Nurse216" Villagrande; LSJ 20080526: before any contest).
    SearchPowerOnEntry(&'static str),
    /// A conviction played on the target imbued, burned instead above five
    /// (rulebook "Appendix: Imbued Rules" 2).
    ConvictionOnTarget,
    /// Put this card in play with no host (Anarch Revolt).
    PutInPlay,
    /// This card, on a vampire, represents the title, burned if it is
    /// yielded or lost (glossary "Title"); read by `card_title`.
    RepresentsTitle(Title),
    /// Rider effect: the Methuselah whose unlock phase it is burns `pool`
    /// unless they control a ready vampire of `sect` (Anarch Revolt; each
    /// copy on its own, spec §1.15).
    UnlockBurnPoolUnlessReady { sect: Sect, pool: u8 },
    /// Rider effect: the controller's prey burns n pool (Creeping
    /// Sabotage).
    PreyBurnsPool(u8),
    /// Rider effect: the Methuselah resolving it burns n pool (Fame's
    /// unlock rider).
    BurnPool(u8),
    /// As a card is played: its player burns n pool, a cost (Framing an
    /// Ancient Grudge's justicar).
    PlayerBurnsPool(u8),
    /// A diablerie card: the diablerist may gain a level of a Discipline the
    /// victim had (Cloak of Blood).
    GainVictimDiscipline,
    /// In the diablerie's blood hunt, the diablerist gets n more votes (Cloak
    /// of Blood).
    BloodHuntVotesForDiablerist(u8),
    /// In the diablerie's blood hunt, each Anarch gets n more votes (Stealing
    /// Years).
    BloodHuntVotesForAnarchs(u8),
    /// After the strike, 1 more damage on the opposing minion, which cannot
    /// press this round (Shoulder Drop).
    GrappleDamage(u8),
    /// The own vampire chosen is the target; a prey's minion is chosen next
    /// (Blind Spot).
    ChooseBlindSpot,
    /// The reacting minion locks and enters combat with the acting one,
    /// getting an optional maneuver, else press, there (Follow the Blood).
    FollowActing { maneuver: bool },
    /// Blocked, the card on the actor burns and the blocker fights its
    /// chosen minion instead (The Framing; `Hook::HostBlocked`).
    FramesBlocker,
    /// Offered as a combat of its controller's Anarch ends, both still
    /// ready: burn the card for another combat (Haven Hunting;
    /// `Hook::OwnAnarchCombatEnded`).
    MayBurnForNewCombat,
    /// Lock another of the player's unlocked ready Anarchs, chosen now
    /// (Power of All).
    LockOtherAnarch,
    /// As the action succeeds, a bleed of 0 too: the acting vampire gains n
    /// blood (Keystone Kine [cel]).
    ActorGainsBlood(u8),
    /// On a successful bleed: an ally of the prey costing no more than the
    /// bleed may be burned (Keystone Kine [obf]).
    BurnPreyAllyUpToBleed,
    /// Half the blood, rounded down, on the uncontrolled card named by
    /// `Terms::PreySlot`, still there (The World's a Canvas [dom]; rules-qa
    /// 130.1).
    BurnHalfPreySlot,
    /// The host burns n blood (`to_card`: moves it onto this card, a
    /// vampire host only) or this card burns, its controller's choice
    /// (Drink the Blood of Ahriman, Polaris Coach).
    HostBurnsBloodOrBurnSelf { n: u8, to_card: bool },
    /// The actor merges with its advanced version, from its crypt,
    /// uncontrolled region or ash heap (Epiphany).
    MergeWithAdvanced,
    /// The card's chosen minion forgotten (Joseph Pander's turn over).
    ClearChosen,
    /// At 1 life, a ready Anarch may burn a blood to add 1 life to the host
    /// ally (Grey Thorne).
    AnarchMayHealHost,
    /// Each ready vampire of this clan gets +1 vote this referendum, lost if
    /// one of them opposes or abstains on the player's (Unexpected
    /// Coalition).
    ClanCoalition(&'static str),
    /// A circle is chosen for the card as it enters (Achilles' Heel).
    ChooseCardCircle,
    /// A trophy (rulebook "Trophy"): no effect until moved to a vampire.
    Trophy,
    /// Moved to a vampire, it gains n blood, becomes Sabbat, unlocks (Trophy:
    /// Chosen).
    TrophyBlood(u8),
    /// An ability's: the target is the card's chosen minion (Joseph Pander).
    ChooseTargetByAbility,
    /// The target vampire loses its title (Framing an Ancient Grudge).
    TargetLosesTitle,
    /// Rider effect: the Methuselah resolving it moves n counters from
    /// their pool to this card, down to 0 ousting them (Smiling Jack).
    PoolToCounter(u8),
    /// Rider effect: per counter, 1 pool or 1 blood from a vampire they
    /// control, each unit chosen as paid (Smiling Jack; any mix, ANK
    /// 20181006; no blood, no source, LSJ 19971212).
    PoolOrBloodPerCounter,
    /// Rider effect: X pool and/or random hand cards, X the counters; the
    /// count of cards announced, burned at once (Constant Revolution; LSJ
    /// 20090618).
    PoolOrRandomCardsPerCounter,
    /// Put in play with n counters.
    EnterWithCounters(u8),
    /// Put in play locked, however equipped (Helicopter; LSJ 20100119).
    EntersLocked,
    /// A granted action's pool cost, paid at resolution; unpayable then,
    /// it fizzles (rules-qa 3.6).
    PayPool(u8),
    /// Rider effect: the controller of the minion the hook names burns n
    /// pool, the host (Fame) or the minion that left (Tension in the
    /// Ranks), at once where it happened (rules-qa 6.4).
    TheirControllerBurnsPool(u8),
    /// Ability cost: one of the player's master phase actions.
    SpendMasterPhaseAction,
    /// The host takes a card of these kinds from its controller's library
    /// or ash heap (Nkishi: an Aye or an Orun; `Interrupt::SearchOnto`).
    SearchOntoHost(&'static [Holding]),
    /// Ability cost: lock this card in play.
    LockSelf,
    /// Ability cost: burn the Edge (Kalinda).
    BurnEdge,
    /// Ability cost: one of the player's discard phase actions.
    SpendDiscardPhaseAction,
    /// Add n blood to the host, up to its capacity.
    AddHostBlood(u8),
    /// The library card chosen by `Terms::AshCard` goes from the ash heap to
    /// the bottom of the library (Mora, the Death Seer).
    AshCardToLibraryBottom,
    /// Add n counters to this card in play (Dreams of the Sphinx).
    AddCounter(u8),
    /// Add n counters to this card only if it holds a face-down vampire (Père
    /// Lachaise, France; empty is a legal no-op per rules-qa 128.70).
    AddCounterIfHeldVampire(u8),
    /// Burn this card once it carries n counters, checked as the ability
    /// or the burn action granted resolves (Dreams of the Sphinx, Pulled
    /// Fangs).
    BurnSelfAtCounters(u8),
    /// Rider effect: burn n counters from this card (Visit from the
    /// Capuchin).
    RemoveCounter(u8),
    /// Rider effect: burn this card if it has no counters left.
    BurnSelfWithoutCounters,
    /// The player gains n pool.
    GainPool(u8),
    /// The player gains `n` pool if they control a ready vampire of `clan`,
    /// read as it resolves (The Eternals of Sirius).
    GainPoolIfReadyClan { n: u8, clan: &'static str },
    /// Hand size +n until the end of the discard phase (LSJ 20100812),
    /// drawn up at once; cards over size afterward stay (ANK 20180318).
    HandSizeBonusUntilEndOfTurn(u8),
    /// Hand size +X until the end of the turn, X the ready minions the
    /// active Methuselah controls, drawn up at once (Shahid).
    HandSizePerActiveReadyMinions,
    /// Add n blood to the targeted vampire in the player's uncontrolled
    /// region (capped at its capacity).
    BloodToUncontrolledTarget(u8),
    /// Lock X unlocked cards of this kind on the actor to add X blood to
    /// the target in the uncontrolled region; fewer left, nothing (Brutal
    /// Influence [POT]).
    LockHeldForUncontrolledBloodX(Holding),
    /// Lock X unlocked cards of this kind on the actor as the action is
    /// announced, kept locked whatever its outcome (Brutal Influence [pot]).
    LockActorHeldX(Holding),
    /// Lock X unlocked cards of this kind on the actor to send the target,
    /// its capacity or cost at most 2X, to its owner's uncontrolled region;
    /// either short, nothing (Exile [PRE]).
    LockHeldToUncontrolledX(Holding),
    /// Lock n unlocked cards of this kind on the actor (Dusk Work: three
    /// Aye).
    LockActorHeld(Holding, u8),
    /// Move n counters from the user's pool to the target crypt card in its
    /// uncontrolled region (Paul "Sixofswords29" Moreton).
    PoolToUncontrolledTarget(u8),
    /// Add n blood to the targeted minion, capped at its capacity (The
    /// Coven).
    BloodToTarget(u8),
    /// Burn the target vampire in torpor, not as diablerie: the actor may
    /// take its equipment first, then gains blood equal to its capacity
    /// (Sacrificial Lamb; `Interrupt::DiablerieEquipment`).
    SacrificeTarget,
    /// Move blood and cards from the target to another ready vampire of
    /// the user's, chosen next (Heidelberg Castle, Communal Haven:
    /// Cathedral; `Interrupt::MoveBetween`).
    MoveBetweenVampires(Moves),
    /// This vampire takes over the action: its modifiers stay, the inherent
    /// ones are the new actor's (Mask of a Thousand Faces; RTR 19951110); a
    /// blocker attempting still is (LSJ 19990106).
    TakeOverAction,
    /// The target seat's hand is visible to the user until the current
    /// action ends (SchreckNET).
    PeekHand,
    /// The player sees their predator's and prey's hands until the action
    /// ends (Augur).
    PeekNeighborHands,
    /// The player looks at the top n cards of their library (Augur).
    ActorLooksAtLibraryTop(u8),
    /// Rider: the card's bearer, or the vampire whose text it is, having
    /// bled, its controller looks at the bled Methuselah's hand (Tunnel
    /// Runner, Icarus).
    PeekBledHandIfBearer,
    /// Own-bleed rider: the card's bearer, bleeding its controller's prey
    /// successfully, gains n blood (Capitalist).
    BearerBloodIfBledPrey(u8),
    /// As `PeekHand`, the hand of the host's controller (Iris Bennett's
    /// older blocker).
    PeekHostControllersHand,
    /// As `PeekHand`, the hand of the acting minion's controller (Netwar
    /// [aus]).
    PeekActingControllersHand,
    /// Unlock the acting minion, of the clan if any, if its capacity is n
    /// or more, read at resolution (SchreckNET, Well-Marked).
    UnlockActorIfClanCapacity { clan: Option<&'static str>, n: u8 },
    /// Rider effect: the controller's predator takes control of this card
    /// (The Coven); requirements not re-checked, its owner's on leaving
    /// play (spec §6.3).
    PredatorTakesControl,
    /// Rider effect: control passes counter-clockwise to the first
    /// Methuselah controlling a ready vampire of the sect, back to its
    /// controller at most; burned if none (The Admonitions; LSJ 20031121).
    PassesToSect(Sect),
    /// Rider effect: n unpreventable damage to each vampire of the clan and
    /// ally of the subtype its controller controls that did not bleed
    /// successfully this turn (Song of Pan).
    DamageUnbledThisTurn {
        clan: &'static str,
        label: crate::library::Label,
        n: u8,
    },
    /// Rider effect: burn this card (Guardian Angel).
    BurnSelf,
    /// Burn the card in play granting this action, with
    /// `DeclareAction(BurnCard)`.
    BurnSource,
    /// Move X blood from the target minion to the player's pool.
    MoveBloodTargetToPoolX,
    /// Push a continuous layer sourced by this card while it is in play.
    Layer(Modifier),
    /// Push a layer scoped to the current action.
    ActionLayer(Modifier),
    /// Cancel the card being played; `refund`: its cost is not paid.
    CancelPlayed { refund: bool },
    /// The action is directed at the source card's controller, wherever
    /// its target (Black Hand Emissary's move).
    DirectedAtSourceController,
    /// Declare an action of this kind with this card (action cards).
    DeclareAction(ActionKind),
    /// +n stealth for the current action.
    AddStealth(u8),
    /// +n intercept for the actor's current block attempt.
    AddIntercept(u8),
    /// The minion attempting to block gets n intercept for the rest of the
    /// action (Oskar Anasov's +1, Gwenllian Arwyn's -1).
    AttemptingIntercept(i8),
    /// As `AttemptingIntercept`, only if the blocking minion is a vampire
    /// (Smoke and Mirrors [obt]; legal no-op on an ally, LSJ 20020612).
    AttemptingVampireIntercept(i8),
    /// Marker of a granted bleed: no equipment but the granting one may
    /// increase its bleed amount (Camera Phone).
    NoOtherEquipmentBleed,
    /// +n bleed for the current bleed; `limited` binds the rulebook cap.
    BleedMod { n: u8, limited: bool },
    /// The actor wakes for the rest of the action.
    Wake,
    /// Lock the actor.
    LockActor,
    /// Ability cost: lock the card's host.
    LockHost,
    /// Ability cost: lock n unlocked cards of this kind on the host, this
    /// one first (Aye: "lock three of his Aye").
    LockHostHeld(Holding, u8),
    /// Vampires cannot block this action (Daring the Dawn).
    VampiresCannotBlock,
    /// "Vampires with capacity less than n and monster allies who cost less
    /// than m pool cannot block this action" (Project).
    SmallMonstersCannotBlock {
        capacity_below: u8,
        ally_pool_below: u8,
    },
    /// "Non-infernal vampires with capacity less than n cannot block this
    /// action" (Notorious Brutality).
    SmallNonInfernalCannotBlock(u8),
    /// n unpreventable environmental damage, aggravated if `aggravated`,
    /// on the acting vampire if the action reaches resolution, after combat
    /// if blocked (Daring the Dawn, Foul Blood; RTR 19980623, ANK 20220331).
    DamageAfterResolution { n: u8, aggravated: bool },
    /// The chosen vampire cannot block this action (Seduction, The
    /// Sleeping Mind [dom]).
    TargetCannotBlock,
    /// Minions cannot unlock during this action; wakes still work (The
    /// Sleeping Mind [DOM]; PIB 20150703).
    NoUnlockThisAction,
    /// The chosen minion cannot play reaction cards this action
    /// (Unleashing the Bestial Soul).
    TargetNoReactions,
    /// The next reaction card played this action costs +n blood or life
    /// (Unleashing the Bestial Soul [DOM]).
    NextReactionCosts(u8),
    /// Reduce a bleed against the user to 0, a reduction by the bleed
    /// amount as it resolves (Visions of Zapathasura [OBF][PRE]).
    ReduceBleedToZero,
    /// Unlock the minion, the action ends unsuccessfully, not again this
    /// turn (Change of Target); also before an unblocked action's combat
    /// (Obedience, rules-qa 55.7).
    EndBlockedAction,
    /// The next X actions of the user's minions this turn get +1 stealth, X
    /// blood burned from the actor (Veil the Legions [OBF]).
    StealthForNextActions,
    /// End the combat at once, outside strike resolution: no strike
    /// resolves, the end-of-round window still opens (advanced rules
    /// §4.7.2, §4.9).
    EndCombat,
    /// The actor steals the target's title: the target loses it, the actor
    /// gains it (Valerius).
    StealTargetTitle,
    /// Put 1 graft counter on the target ally (Dr. Morrow).
    GraftOnTarget,
    /// Each other Methuselah secretly picks 1 to 5, the player 1 to 6;
    /// revealed, each gains their number, or burns it if another picked
    /// exactly 1 less (Game of Malkav).
    GameOfMalkav,
    /// Rock-paper-scissors with the target Methuselah, for `RpsStakes`
    /// (Cracking the Wall, Malkavian Game).
    RockPaperScissors(RpsStakes),
    /// Each Methuselah, the player first, discards n cards of their choice
    /// (all with fewer), then draws back up (Lupine Assault).
    EachMethuselahDiscardsThenDrawsUp(u8),
    /// "You can add 1 counter to this card/location" (Cursed Abattoir, as a
    /// zombie of the controller's burns; Form of Corruption, as the prey
    /// gets the Edge anew; rules-qa 55.6).
    MayAddCounter,
    /// The card inflicts n damage on its bearer (Charnas the Imp, in the
    /// employer's controller's unlock phase).
    DamageHost(u8),
    /// Its bearer about to be burned, the bearer's controller may put the
    /// card on another minion (Charnas the Imp).
    MayMoveOffBurnedBearer,
    /// The card goes on its striker as its strike resolves, in range or
    /// not, dodged too; not if it never resolves, combat ended first (ANK
    /// 20200203-1; rules-qa 76.10) (Molotov Cocktail).
    PutOnSelfAsStrikeResolves,
    /// A weapon burned once its strike resolved ("burn after use",
    /// Molotov Cocktail).
    BurnAfterStrike,
    /// The ammo's effect on the gun its player's combatant strikes with,
    /// for the rest of the combat (`CombatCtx::ammo`).
    LoadGun(Ammo),
    /// Its strike: combat ends, then the opposing vampire, not dodging, and
    /// the vampire bearer at close range lock and do not unlock as normal
    /// next (Flash Grenade).
    StunsAfterCombat,
    /// The card's controller chooses a ready minion they control to take n
    /// unpreventable damage, the card's, not its bearer's (Talbot's
    /// Chainsaw; LSJ 20090304-1).
    ControllerChoosesMinionDamaged(u8),
    /// The controller chooses a ready vampire of theirs, which gains n
    /// blood (Club Zombie's unlock phase rider).
    ControllerChoosesVampireGainsBlood(u8),
    /// The actor moves n blood from itself to the target vampire (Mustafa).
    ActorBloodToTarget(u8),
    /// The target vampire's votes and ballots are cast on this side, as the
    /// user chooses: a cast of its own turned, the last such use deciding
    /// (Mustafa; LSJ 20090304-2).
    CastTargetVotes(bool),
    /// Change the bleed's target to the target seat (reopens blocks).
    RedirectBleed,
    /// Change the bleed's target to the acting minion's controller's prey
    /// (reopens blocks); the next card that would change it is canceled as
    /// played (Two Wrongs).
    RedirectBleedToActingPrey,
    /// n votes to the targeted vampire for the current referendum (Census
    /// Taker).
    TargetVotes(u8),
    /// The top X library cards looked at, X the Gehenna cards in play
    /// (Reverend Adams).
    LookAtLibraryTopPerGehenna,
    /// n damage on the opposing minion after combat, at any range
    /// (Arianne, The Conqueror).
    DamageAfterCombat(u8),
    /// n cards burned from the top of the bled Methuselah's library
    /// (Hecate).
    BurnBledLibraryTop(u8),
    /// The action is undirected, whoever controls its target (Shattering
    /// [dem]).
    UndirectedAction,
    /// Burn the acting minion.
    BurnActingMinion,
    /// n damage on the acting minion, out of combat, after resolution
    /// (Touch of Pain).
    DamageActing(u8),
    /// The acting minion's cards of this kind burn (Car Bomb: its vehicle).
    BurnActingHeld(Holding),
    /// The action gets -n stealth, a played card's (Car Bomb).
    ActionStealthMinus(u8),
    /// The player draws a card, then moves a card from hand to the ash heap
    /// or the top of the library (Aisata Swanou; `Interrupt::HandCardAway`).
    DrawThenHandCardAway,
    /// The player discards up to n cards chosen from hand, one at a time,
    /// replaced once done (Reliquary: Trinket).
    DiscardUpTo(u8),
    /// The target minion gets +n intercept for the rest of the action
    /// (Pallid; Nightshades -1).
    TargetInterceptThisAction(i8),
    /// n unpreventable damage on the acting minion and its blocker, out of
    /// combat (Make an Example).
    DamageActingAndBlocker(u8),
    /// The action is not successful.
    ActionFails,
    /// The action fails unless the acting minion burns n blood; an ally
    /// cannot (Detect Authority [ani]), or pays life with `or_life`, its last
    /// life burning it (Scobax [STR]).
    ActingBurnsOrFails { n: u8, or_life: bool },
    /// The acting vampire's next blood gain this action is 1, this reacting
    /// vampire gaining 1 too (Final Loosening [aus]).
    SplitBloodGain,
    /// The acting minion does not unlock as normal during its next unlock
    /// phase, by a card played on the action (Faerie Wards [MYT]).
    ActingSkipsNextUnlock,
    /// Reaction cards are not replaced until the end of the action.
    DeferReactionReplacement,
    /// If this action is blocked, lock the blocking minion and end the
    /// action before block resolution (Mirror Walk [THA]).
    EndActionIfBlocked,
    /// If this action is blocked (by a non-titled vampire when
    /// `untitled_blocker`), the acting vampire may cancel the resulting
    /// combat, burning `blood` and unlocking if `unlock` (Stone Travel
    /// [MYT], Sowing Dissension).
    MayCancelCombatIfBlocked {
        blood: u8,
        unlock: bool,
        untitled_blocker: bool,
    },
    /// The card (a retainer) enters play on the acting minion with this life.
    EmployRetainer { life: u8 },
    /// Burn n life from this card (a retainer's, an ally's own: Crypt's
    /// Sons, Underbridge Stray), the last burning it; an ally pays it.
    BurnOwnLife(u8),
    /// The action continues as if unblocked, before block resolution
    /// (Crypt's Sons).
    ContinueUnblocked,
    /// Take control of the target ally, the cards on it following
    /// (Entrancement [PRE], Far Mastery [DOM]; `takes_control`).
    StealTargetAlly,
    /// Rider effect: move n blood from the host to the minion that played
    /// this card (`CardInPlay::by`; Slaughtering the Herd [DOM]).
    HostBloodToBy(u8),
    /// Allies cannot block this action (Visions of Gehenna, Invigorate
    /// [dom]).
    AlliesCannotBlock,
    /// The acting Anarch gets +n strength this action (Invigorate [ani]).
    StrengthThisAction(u8),
    /// The acting Anarch's hand strikes are aggravated this action
    /// (Invigorate [pro]).
    AggravatedHandsThisAction,
    /// The acting minion's hand strikes inflict +n damage this action
    /// (Uncontrollable Rage).
    HandStrikeDamageThisAction(u8),
    /// This ally cannot gain life, set as it enters (Aggressive Corpse).
    CannotGainLife,
    /// This ally can act the turn it is recruited (Spectral Servitor).
    ActsWhenRecruited,
    /// Unlock the recruiter on its first successful recruit ally action
    /// this turn, read by the recruit's resolution (Spectral Servitor).
    UnlockRecruiterOnFirst,
    /// The recruiter may perform this action again this turn, its cost +1
    /// blood for each time this turn (Nocturn [OBT]; `Minion::repeats`).
    MayRepeatThisTurn,
    /// Rider effect: in the unlock phase, burn n pool instead of this ally,
    /// the controller's choice (Spectral Servitor [OBL]; `Flow::RiderTerms`).
    BurnSelfUnlessPool(u8),
    /// Move X blood from the target minion to the host, as life (The Vozhd
    /// of Juiz de Fora; X the terms).
    StealBloodToHostX,
    /// Add n blood or life to the target minion, not to exceed starting
    /// life (a vampire's capacity; Seraphina).
    BloodToTargetToStart(u8),
    /// Move n blood from the host to the target minion, not to exceed its
    /// starting life (Sri Sansa).
    HostBloodToTarget(u8),
    /// Move n blood from the host to the target vampire in the user's
    /// uncontrolled region (Saulot, The Wanderer).
    HostBloodToUncontrolledTarget(u8),
    /// Move n blood or life from the target minion to the host, blood above
    /// its capacity draining as usual (Sri Sansa); an ally left with no
    /// life burns.
    TargetBloodToHost(u8),
    /// The host enters combat with the acting minion, which acts first, the
    /// combat over returning to the after-resolution window (The Guardian;
    /// ANK 20221102).
    EnterCombatWithActing,
    /// The target minion enters combat with the acting minion, which acts
    /// first and has no strikes in round one; then back to the
    /// after-resolution window (The Status Perfectus).
    TargetEntersCombatWithActing,
    /// The prey chooses a ready minion they control, as it resolves, to
    /// take n unpreventable damage (Gnaeus Aemilius Augustinus).
    PreyChoosesMinionDamaged(u8),
    /// The acting minion gets -n stealth (Screamer).
    ReduceStealth(u8),
    /// Unlock this card; an ally's own card unlocks the ally (The Vozhd of
    /// Szczecin).
    UnlockSelf,
    /// The action card costs n less blood or pool at resolution (Szlachta
    /// Assistant).
    ReduceActionCost(u8),
    /// The target minion burns n blood (Bone Shambler [OBL]).
    TargetBurnsBlood(u8),
    /// The acting minion (`with_blocker`: the blocker) enters combat with
    /// the actor once the after-combat window closes, unable to strike in
    /// its first round; `press`: one for the actor in it (Fast Reaction,
    /// Hidden Lurker).
    QueueCombatAfterBlock { with_blocker: bool, press: bool },
    /// Look at each Methuselah's hand and discard a card from among them,
    /// one's own included; its owner replaces it (Vaticination).
    DiscardFromAllHands,
    /// If this referendum passes, the next one a vampire of the player's
    /// calls passes automatically, no "this turn" (Malkavian Rider Clause).
    NextReferendumPassesIfPasses,
    /// The opposing vampire is burned instead of going to torpor by the
    /// damage about to land (Decapitate [POT]).
    BurnOpponentInsteadOfTorpor,
    /// The opposing vampire is diablerized by the actor instead of going to
    /// torpor by the damage about to land (Amaranth).
    DiablerizeOpponentInsteadOfTorpor,
    /// The actor, wounded, goes to torpor only after the combat, a new one
    /// past it (LSJ 20030214); the combat ends after `quiet_rounds` rounds
    /// with no card played (Undead Persistence [for]; none: Undying
    /// Tenacity [for]).
    TorporAfterCombat { quiet_rounds: Option<u8> },
    /// Marker: the bearer's aim cards go on this card once used, canceled
    /// too, and only the bearer plays them from it as if from hand, then
    /// removed from the game (Light Intensifying Goggles).
    BearerAimStore,
    /// Marker: only a bearer matching `Bearer` plays the cards on this
    /// card, as if from hand; burned once none is left (Gift of Proteus;
    /// Mokolé Blood's "this Ministry", rules-qa 9.1).
    BearerStore(Bearer),
    /// Marker: the card's counters are removed if it goes to another minion
    /// (Seal of Veddartha; `GameState::set_host`).
    CountersClearOnNewBearer,
    /// Granted action: the target Methuselah takes control of the ally whose
    /// card grants it (Vivienne Géroux).
    TargetSeatTakesSourceAlly,
    /// The target retainer card burns n life, burned with none left (Smash
    /// and Grab [ani]).
    TargetRetainerBurnsLife(u8),
    /// An ally version's own type line (Underbridge Stray [ANI]).
    Version(crate::library::Body),
    /// After this ally enters play, the controller picks an ally or retainer
    /// they control to burn (War Ghoul).
    EntryBurnAllyOrRetainer,
    /// Unlock the actor during the next discard phase (Feral Hound [ani],
    /// on the employ action's success).
    UnlockActorAtDiscard,
    /// The host burns n blood, an ally life (Phantasmagoria, Marialena, Bowl
    /// of Convergence; rules-qa 73.5; as a cost never an ally's, adv. 5.5.1).
    HostBurnBlood(u8),
    /// An ally's action cost in life, paid at resolution like a blood cost
    /// but not one: an ally pays it (Rotting Behemoth).
    PayLife(u8),
    /// After this ally enters play, burn it unless the controller removes
    /// an ally or vampire in their ash heap (Rotting Behemoth): an interrupt.
    EntryRemoveFromAshOrBurn,
    /// As it enters play, up to n equipment cards of its controller's hand,
    /// then ash heap, put face down on this ally (Aaron Fletcher).
    EntryStoreEquipmentUpTo(u8),
    /// As `EntryRemoveFromAshOrBurn`, n cards of any kind (Mulher de
    /// Branco; the ash heap's cards, rules-digest §3.18).
    EntryRemoveAshCardsOrBurn(u8),
    /// The ally whose card this is leaves play, shuffled into its owner's
    /// library, not burned (Mulher de Branco).
    ShuffleHostIntoLibrary,
    /// n damage on the acting minion at once, from an ability (Mulher de
    /// Branco).
    DamageActingNow(u8),
    /// A granted action's blood cost, paid by the actor at resolution;
    /// unpayable then, it fizzles (rules-qa 3.6).
    PayBlood(u8),
    /// A granted action's blood cost, one per counter on the card, as
    /// `PayBlood` (Despiral).
    PayBloodPerCounter,
    /// A granted bleed's +n if the target Methuselah controls no ready
    /// unlocked minion, read at resolution (Codex of the Edenic
    /// Groundskeepers).
    BleedIfTargetHasNoReadyUnlocked(u8),
    /// On a successful granted burn, the host, if still `who`, is locked and
    /// skips its next unlock (Stolen Police Cruiser).
    LockHostSkipNextUnlock(Bearer),
    /// Burn 1 blood from the host of this card in play to unlock it.
    HostBurnBloodToUnlock,
    /// Move n blood from the host of this card to its controller's pool
    /// (Blood Doll, Vessel).
    HostBloodToPool(u8),
    /// Move n pool from the host's controller to the host (Blood Doll,
    /// Vessel).
    PoolToHostBlood(u8),
    /// The target vampire gains n blood from a hunting ground, capped at
    /// capacity; fed by a hunting ground this turn either way (rules-qa 6.5).
    HuntingGroundBlood(u8),
    /// 1 blood to each of the two oldest ready vampires the user controls,
    /// picked as it resolves, each unless already fed by a hunting ground
    /// this turn (Gurchon Hall).
    HuntingGroundTwoOldest,
    /// Enters the uncontrolled region with n training counters, out of play
    /// (`CardInPlay::training`), the last burned making it the vampire
    /// `becomes` (Web of Knives Recruit).
    TrainInUncontrolled {
        counters: u8,
        becomes: &'static Trained,
    },
    /// +X intercept for the host's block attempt, X the ability's terms
    /// (Angelica, The Canonicus).
    AddInterceptX,
    /// Take control of the target until the end of the user's next turn
    /// (Ayelea, The Manipulator; `TempUntil::EndOfTurn`; `takes_control`).
    TakeControlOfTargetUntilNextTurn,
    /// Move 1 blood from a crypt card in the prey's uncontrolled region to
    /// one in the user's (Lázár Dobrescu).
    PreySlotToOwnSlot,
    /// Move any pool to vampires the user controls (Gird Minions;
    /// `Interrupt::PoolToVampires`).
    PoolToVampires,
    /// Burn the card in play chosen by the play's `BurnNamedInPlay` terms
    /// (Vessel), if it is still in play.
    BurnChosenInPlay,
    /// Unlock the actor.
    UnlockActor,
    /// Unlock the target minion (Alabástrom).
    UnlockTarget,
    /// Flip a coin: on tails the announced action fails at once, with no
    /// block and no cost, the acting minion's controller burning
    /// `toll_pool` (Evan Klein, Alternate Personality).
    CoinFlipActionFails { toll_pool: u8 },
    /// Reveal the library's top card, left on top: a master burns `burn`
    /// blood from the host, else `stealth` stealth, only while needed
    /// (Gathii; ANK 20231031).
    RevealTopCard { burn: u8, stealth: u8 },
    /// Burn the library's top card: requiring `disc`, `stealth` stealth
    /// this action, else the host burns `burn` blood (Tusk).
    BurnTopCardByDiscipline {
        disc: &'static str,
        stealth: u8,
        burn: u8,
    },
    /// Reveal the user's crypt's top card, then shuffle the crypt: a copy
    /// of the host gives it `stealth` (only while needed, ANK 20231031),
    /// another card `strength` this action (Bolesław Gutowski).
    RevealCryptTopForCopy { stealth: u8, strength: u8 },
    /// The vampire whose text it is goes to torpor (Cedrick Calhoun).
    GoToTorpor,
    /// Lock the target minion.
    LockTarget,
    /// The acting minion's controller discards the chosen count
    /// (`Terms::Count`) of cards at random from hand, replaced as normal
    /// (Ilonka).
    ActingControllerDiscardsAtRandom,
    /// The target Methuselah discards n cards at random from their hand,
    /// drawing back up (Josef von Bauren).
    TargetSeatDiscardsAtRandom(u8),
    // Combat effects (`combat`).
    /// Choose this strike for the actor.
    Strike(StrikeKind),
    /// Maneuver now (determine range step): toggle the range.
    Maneuver,
    /// Press now (press step): continue, or end the opponent's press.
    Press,
    /// Bank an optional press for this round's press step.
    OptionalPress,
    /// Bank an optional maneuver for this round (Obedient Flesh [DOM][PRO]).
    OptionalManeuver,
    /// Per counter, 1 pool or a random library card of the ash heap removed
    /// from the game, announced as a count (The Gate of Acheron).
    PoolOrAshCardsPerCounter,
    /// Move the target vampire to its owner's uncontrolled region, as
    /// banished (Pit of Contemplation).
    TargetToUncontrolled,
    /// If another round occurs, the actor gets 1 optional maneuver then.
    NextRoundManeuver,
    /// Additional strikes this round; `limited`: one such source per
    /// combatant per round (rulebook "Additional Strikes").
    AdditionalStrikes { n: u8, limited: bool },
    /// The actor gets a strength of n this combat (replaces the base).
    SetStrength(u8),
    /// The opposing minion gets -n strength this combat (Blight).
    OpposingStrengthMinus(u8),
    /// This combat, the opposing minion cannot use additional strikes or
    /// presses to continue combat (Blight [NEC]).
    OpposingNoAdditionalStrikes,
    /// The actor's hand strikes are aggravated this round.
    AggravatedHands,
    /// The actor's hand damage is aggravated for the rest of the combat
    /// (Bone Spur [PRO]).
    AggravatedHandsThisCombat,
    /// Strike rider, after its `Strike`: once it lands, no Fortitude
    /// prevention cards this round, even cycled (LSJ 20050628).
    FortitudeProofStrike,
    /// Strike rider: once it lands (a dodge stops it, LSJ 20040928), the
    /// opposing weapons inflict no damage this round, its own resolution
    /// included (ANK 20170519).
    NullifyOpposingWeapons,
    /// Each later round of this combat, this vampire may burn n blood to
    /// prevent all damage from the opposing initial strike (Superior Mettle
    /// [FOR]; `Interrupt::MayPreventForBlood`).
    MayBurnToPreventInitialStrikes(u8),
    /// The opposing minion cannot strike: dodge this round (Sanguine
    /// Entrapment [cel][qui]).
    OpposingNoDodgeThisRound,
    /// The opposing minion cannot strike: combat ends this round (Sanguine
    /// Entrapment [CEL][QUI]).
    OpposingNoCombatEndsThisRound,
    /// nR environmental damage to the opponent each round in strike
    /// resolution, dodge or not, after a strike: combat ends (Carrion Crows);
    /// `close`: at close range only (Dark Steel).
    EnvironmentalDamage { n: u8, close: bool },
    /// n environmental damage to the opponent each round in strike
    /// resolution this combat while the target card is in play (Bestial
    /// Vengeance's retainer; RTR 19970630, LSJ 20090616).
    EnvironmentalDamageWhileTarget(u8),
    /// Strike rider: undodgeable; a dodge may still be played, to no effect
    /// (Dust Up [ani]; LSJ 20030902-2).
    UndodgeableStrike,
    /// With its damage strike reaching, n damage on each retainer on the
    /// opposing minion, through a dodge (Hálito Negro; rules-qa 126.12),
    /// and with `own` on the striker's too (Body of Sun).
    RetainerDamageWithStrike { n: u8, aggravated: bool, own: bool },
    /// This round, the vampire's strikes cannot be dodged: a dodge has no
    /// effect (Sanguinary Wind; LSJ 20030902-2).
    UndodgeableThisRound,
    /// Strike rider: the strike aggravated, a hand strike (Sculpt the Flesh
    /// [pro]) or a ranged strength one (Smite).
    AggravatedStrike,
    /// Strike rider: as it resolves, dodged or not, the electronic
    /// equipment on both combatants burns (Smite).
    BurnElectronicOnCombatants,
    /// The chosen strike resolves before a normal one (Donnybrook [obf];
    /// rulebook "First Strike"), after a strike: combat ends; a dodge still
    /// protects. Listed after its `Strike`, which resets it.
    FirstStrike,
    /// Every strike of the user this round is with first strike (Christopher
    /// Houghton).
    FirstStrikeThisRound,
    /// The controller chooses a ready minion, marked for the host's blocks
    /// until their next unlock phase (Christopher Houghton;
    /// `GameState::unlock_marks`): a printed unlock rider's effect.
    ChooseBlockMark,
    /// The strike, landing, burns an opposing ally or n blood from an
    /// opposing younger vampire, combat ending if it has none left (Liquefy
    /// the Mortal Coil [vic]): a `StrikeKind::CardEffect` strike's effect.
    LiquefyOnHit(u8),
    /// The weapon's strike, landing, burns n blood from the opposing vampire
    /// and lowers its capacity; the weapon burns (Elixir of Distillation).
    DistillOnHit(u8),
    /// No strike this round; next round a stand-in on the vampire offers the
    /// initial strike that diablerizes (Liquefy the Mortal Coil [VIC]).
    StrikeDiablerizesNextRound,
    /// That strike, landing, diablerizes the opposing younger vampire.
    DiablerizeOnHit,
    /// The strike, landing, burns the opposing minion if an ally (Entombment
    /// [obt]): a `StrikeKind::CardEffect` strike's effect.
    BurnOpposingAllyOnHit,
    /// Strike rider: the card goes on the opposing minion (with n counters)
    /// as the strike lands, held until then, else discarded (Sculpt the
    /// Flesh [PRO], Touch of Oblivion [obl]); `only_one`: not on a minion
    /// with one already (Scorpion's Touch; rules-qa 99.2).
    PutOnOpponentOnHit { counters: u8, only_one: bool },
    /// After combat, put this card on the actor: held; lost if the combat
    /// continues (Pass Through Shadow [OBL]; RTR 20020501).
    PutOnActorAfterCombat,
    /// The animal recruited or employed gets +n strength (ally) or damage
    /// (damage retainer) and +life starting life (Tainted Spring).
    AnimalBoostIfSuccessful { n: u8, life: u8 },
    /// Combat ends once this strike has resolved, dodged or not (Anesthetic
    /// Touch [obe]; LSJ 20011210-1, -2, -3), or only undodged if
    /// `unless_dodged` (Autonomic Mastery [DOM]).
    CombatEndsAfterStrike { unless_dodged: bool },
    /// +n strength this round (Bear's Skin).
    StrengthThisRound(u8),
    /// +X strength this round, X the actor's votes (Island of Yiaros;
    /// a priscus's ballots none, RTR 19970630).
    StrengthThisRoundVotes,
    /// Can prevent n damage this round, at will (Bear's Skin).
    PreventThisRound(u8),
    /// Can prevent n damage each round this combat (Bear's Skin [ANI]).
    PreventEachRound(u8),
    /// 1 optional press usable this round only (Form of the Wolf [PRO]; TOM
    /// 19960521).
    PressThisRound,
    /// The actor locks one of its unlocked cards of this kind to unlock;
    /// none, nothing (Devil-Channel: Feet [ABO]: an Aye).
    LockHeldToUnlock(Holding),
    /// Prevent all damage from the opposing strikes this round (Rolling
    /// with the Punches [FOR]).
    PreventOpposingStrikesThisRound,
    /// A strike with a close-range maneuver: at strike declaration the
    /// strike; at the maneuver, it commits the round's initial strike (Slam
    /// [POT]; `Side.committed_card`; window review: maneuver riders commit
    /// early).
    CommittedStrike(StrikeKind),
    /// This combat, the opponent cannot maneuver to close, press to
    /// continue or, with `equipment`, use equipment: a frenzy effect
    /// (Terror Frenzy [ani], Whistling Up the Beast; Tranquility Shield
    /// cancels it).
    OpposingRestraint { equipment: bool },
    /// This combat, combat cards cost the opponent +n blood, end-of-round
    /// cards included (Terror Frenzy [ANI]; ANK 20191221).
    OpposingCombatCardsCost(u8),
    /// This combat, no frenzy cards on this vampire, those used cancelled
    /// (Tranquility Shield).
    FrenzyShield,
    /// This combat, damage beyond the first landed each round is prevented;
    /// `aggravated`: aggravated too (Flesh of Marble [PRO]).
    FleshOfMarble { aggravated: bool },
    /// 1 unpreventable environmental damage to both combatants and their
    /// retainers before range each round; `escalate`: +1 each later round
    /// (Weather Control [THA]).
    WeatherDamage { escalate: bool },
    /// Prevent up to n damage to the target minion or retainer in combat
    /// (Martyr's Resilience [aus][for]), from a minion out of it.
    PreventOnTarget(u8),
    /// As `PreventOnTarget`, X+n, X the play's terms ([AUS][FOR]).
    PreventOnTargetXPlus(u8),
    /// Prevent n of another combatant's non-aggravated damage (Randall).
    PreventNonAggravatedOnTarget(u8),
    /// Equip the actor with the card its terms named, from hand, X blood
    /// (Contraband [OBF]); not an action (LSJ 20080815), so no action cost
    /// reduction (LSJ 20090115-1).
    EquipNamed,
    /// That named card costs `pool` less if it costs pool, else `blood`
    /// less (Children of Stone: 1 or 1; Jack of Both Sides: 1 pool or up to
    /// 2 blood).
    NamedCardOff { pool: u8, blood: u8 },
    /// 1 optional maneuver this round, to close range only (Angel's Gift).
    OptionalCloseManeuver,
    /// If blocked, damage to vampires in the combat is aggravated,
    /// environmental and retainer damage included (Dawn Operation; PIB
    /// 20150603-1); `cancel`: a blocker may cancel its attempt ([for]).
    DawnOperation { cancel: bool },
    /// If this vampire does not block, put this card on them after
    /// resolution, one per vampire (Dogged Pursuit [ANI]).
    PutOnActorIfNoBlock,
    /// If this vampire blocks, put this card on the acting minion, still
    /// controlled by the user (Melange [AUS]).
    PutOnActingIfBlocks,
    /// If they do not block, they burn n blood before resolution; earlier
    /// blocks do not count (Forced Awakening; ANK 20230319).
    BurnIfNoBlock(u8),
    /// If blocked, the blocker's controller burns n pool before block
    /// resolution (Aelswith, Terrifying Visage).
    BlockerControllerBurnsPool(u8),
    /// A blood toll to attempt a block: an ally has none to pay (Seeds of
    /// Terror).
    BlockTollBlood(u8),
    /// Lock the minion attempting to block (Hedonism).
    LockAttempting,
    /// Queue a combat with the minion attempting to block, after block
    /// resolution or a successful action's effects (Hedonism [for]/[pre];
    /// rules-qa 53.3); `after_resolution`: once the action resolved, blocked
    /// too, by card text (Siren's Lure, ANK 20250614).
    QueueCombatWithAttempting { after_resolution: bool },
    /// On a successful bleed, put this card on the actor after resolution,
    /// one per vampire (Fever Pitch [FOR]/[PRE]).
    PutOnActorIfBleedSuccessful,
    /// On a successful bleed, the actor may burn n blood to draw a crypt
    /// card after resolution (Enthrall [OBF]/[PRE]; `Choice::DrawCrypt`).
    CryptForBloodIfBleedSuccessful(u8),
    /// Forward Momentum's counters: +1 after a successful bleed of one's
    /// path vampire, -1 after an unsuccessful one (`Hook::OwnBleedEnds`).
    BleedOutcomeCounters,
    /// This card's pending bleed gain added now (Forward Momentum's unlock,
    /// before its counters are burned).
    TakeBleedGain,
    /// Two copies of a card in the prey's ash heap, named as the action is
    /// announced, removed at resolution (gone, it fizzles), then the hunt
    /// at +n (Giovanni del Georgio).
    PreyAshPairHunt(u8),
    /// The slave locks to take the blocked combat of a master of its clan,
    /// the acting vampire unlocked (rulebook "Slave"; `ActionCtx::slave`).
    SlaveTakesCombat,
    /// Blocked, the action's block resolves as the host's combat with the
    /// blocker, which locks (Iara; `ActionCtx::stand_in`).
    StandInIfBlocked,
    /// After the end of its controller's minion phase, the host burns and
    /// the top card of their crypt moves to their uncontrolled region
    /// (Tupdog; `Hook::MinionPhaseEnd`).
    BurnHostCryptTopOut,
    /// Strike rider: its damage stays normal whatever would aggravate it
    /// (Psychic Assault).
    NeverAggravatedStrike,
    /// Strike rider: unpreventable if the striker is Black Hand (Psychic
    /// Assault).
    UnpreventableIfBlackHand,
    /// The card entering play gets counters (blood) equal to its target
    /// vampire's capacity, read as it resolves (Powerbase: Barranquilla).
    CountersFromTargetCapacity,
    /// The acting vampire casts no votes or ballots in this referendum
    /// (Confusion of the Eye [OBF]).
    ActingAbstains,
    /// The referendum fails if the calling card requires a title (Confusion
    /// of the Eye [OBF]).
    FailIfTitleRequired,
    /// This combat, each replacement of its player's draws an extra card,
    /// then discards to hand size, copies adding up (Infernal Pursuit [CEL]).
    ExtraDrawPerReplacementThisCombat,
    /// Baltimore Purge's unlock-phase rider: the card burned, a vampire not
    /// older than its host chosen per other Methuselah, all to torpor; by
    /// its controller instead if they control a ready vampire of
    /// `chooser_clan`.
    Purge { chooser_clan: &'static str },
    /// The target retainer's life up to its version's starting life, zombie
    /// bonuses read now (Renewed Vigor [obe]).
    RetainerToStartingLife,
    /// The card's host moves from torpor to the ready region (Renewed Vigor
    /// [for]).
    HostLeavesTorpor,
    /// Burn X counters from this card to reduce a bleed by X, X the
    /// ability's terms (Illusory Resources).
    ReduceBleedX,
    /// ±n hunt for this action (Hospital Food, Foul Blood).
    HuntBonusThisAction(i8),
    /// As `PutOnActorNow`, copies stacking: no one-per-vampire limit (Focus
    /// the Blood).
    PutOnActorNowStacking,
    /// The card's lasting effect on this vampire, the card itself in the
    /// ash heap (Inner Essence, rules-qa 68.12): an effect-only card in
    /// play carrying the mode's layers.
    LastingOnActor,
    /// An action card's hunt at +n: 1 + n blood, hunt bonuses included, as
    /// it resolves (Abactor).
    HuntAt(u8),
    /// After that hunt, if successful, a blood hunt referendum on the actor,
    /// no diablerie (Abactor).
    BloodHuntIfHuntSuccessful,
    /// Burn the top n cards of the player's library (Liquidation).
    BurnLibraryTop(u8),
    /// Search library and/or hand for a mage ally the host could play, put
    /// in play paying its cost, the host's pick at resolution (Antonio
    /// d'Erlette; `Interrupt::AllySearch`).
    SearchMageAlly,
    /// May gain n pool (Matasuntha; `Interrupt::MayGainPool`; a card's:
    /// The Realm of the Black Sun, `Interrupt::MayGainPoolForCard`).
    MayGainPool(u8),
    /// +n hand size until the next discard phase (Fotini Katsikaris).
    HandSizeUntilDiscard(u8),
    /// After a successful bleed, n unpreventable damage on each Anarch of
    /// the bled Methuselah, in torpor too (Alonso Petrodon).
    DamageBledAnarchs(u8),
    /// If this vampire blocks, strike cards cost the actor +n blood or life
    /// in the combat (Ensnare a Beast [ANI]).
    StrikeTollIfBlocks(u8),
    /// The sect's minions get n intercept during this action (Fiendish
    /// Tongue).
    SectInterceptThisAction(Sect, i8),
    /// On a successful bleed, unlock for n blood in the next discard phase
    /// (`Choice::UnlockForBlood`), the clan read again then (Fiendish Tongue).
    DiscardUnlockIfBleedSuccessful { clan: &'static str, blood: u8 },
    /// At the end of that combat, with only one combatant ready, the
    /// opposing minion's controller burns n pool (Abuse of Power).
    OpposingBurnsPoolIfOneReadyAfterCombat(u8),
    /// At the end of that combat, the opponent not ready, put this card on
    /// the actor whenever it can be, one per vampire (Pillars Fall).
    PutOnActorIfOpposingNotReadyAfterCombat,
    /// In the prey's unlock phase, 1 pool per vampire in torpor they
    /// control; none, burn this card (Augury of Doom).
    PreyBurnsPoolPerTorpor,
    /// Put this card on the opposing minion, its player keeping control
    /// (Hunting the Quarry [cel]/[tha]).
    PutOnOpposingKeepControl,
    /// Burn the card granting this action as it is declared: not a cost,
    /// an action's costs paid at resolution (Hunting the Quarry; rules-qa
    /// 54.4).
    BurnSourceOnDeclare,
    /// Once this round, burn n blood for 1 maneuver to close range only
    /// (Dance with the Devil [OBF]/[THA]).
    CloseManeuverForBlood(u8),
    /// Once this round, burn n blood for a maneuver, either way (Quick Meld
    /// [PRO]).
    ManeuverForBlood(u8),
    /// This combat, the actor's hand strikes inflict +n damage (Rage of
    /// Apedemak).
    HandStrikeDamageThisCombat(u8),
    /// This combat, the actor cannot cancel frenzy cards nor press to end
    /// combat (Taming the Beast).
    NoFrenzyCancelNorEndPress,
    /// The actor treats aggravated damage as normal this round; `lock`: one
    /// of its cards of this kind locked, for the rest of the action (Jua
    /// Vema); `outside_combat`: a printed one also once per damaging effect
    /// out of its combat (Jalan-Aajav; rules-qa 122.96).
    AggravatedAsNormal {
        lock: Option<Holding>,
        outside_combat: bool,
    },
    /// This round's hand strike +X, X the actor's cards of this kind
    /// (Invoke Poison Glands [ABO]: Orun).
    HandStrikeBonusPerHeld(Holding),
    /// This combat, +n hand size (Rage of Apedemak).
    HandSizeThisCombat(u8),
    /// The chosen Sabbat vampire enters combat with the actor before the
    /// referendum, which goes on only if the actor is still ready (Yawp
    /// Court; rules-qa 54.1).
    YawpCourtCombat,
    /// A combat card put on its vampire as it resolves, usable for the
    /// rest of the combat (Wall of Filth).
    PutOnActorNow,
    /// An aim: if any strike damage is inflicted, +n of its kind, and no
    /// opposing press this round if `no_press` (Target Vitals; Target
    /// Retainer without; rules-qa 55.1).
    AimExtraDamage { n: u8, no_press: bool },
    /// The opposing minion's controller may discard n combat cards to
    /// cancel this card as it is played (Target Vitals).
    CancelableByDiscardingCombat(u8),
    /// Up to n blood from the opposing vampire to this card in play, back
    /// to it after combat as the card burns if `back_after_combat`
    /// (Morbidity), else that vampire recorded (Vitae Block's
    /// `CountersToChosenAsBlood`).
    OpposingBloodOntoCard { n: u8, back_after_combat: bool },
    /// 3 counters, reset by each card played; each press step burns one for
    /// a press to continue, no combatant's (Trap; LSJ 20040521), before any
    /// other press (ANK 20200525-1); burned as the combat ends.
    TrapPresses,
    /// As Trap, the press this vampire's, mandatory unless `optional`; no
    /// equipment this combat (Conquer the Beast).
    BeastPresses { optional: bool },
    /// The ash heap ally named at play removed from the game for n life to
    /// the target zombie ally (Putrescent Sustenance).
    EatAshAllyToTarget(u8),
    /// The acting ally removed from the game at resolution, to burn the
    /// target ally or retainer (Heartrender; rules-qa 55.4).
    RemoveActorToBurnTarget,
    /// The pool this action's bleed burns, at most n; the bleed amount
    /// untouched (Night Moves: "ignore the excess"). Read from the card.
    BleedPoolCap(u8),
    /// The acting minion's controller burns n pool if it is not ready at the
    /// end of the action, blocked or not (Rumble). Read from the card.
    BurnPoolAtEndIfNotReady(u8),
    /// Look at and reorder the top n cards of the library, then unlock if
    /// so (Eulogio Sánchez de los Reyes; Maris Streck without).
    ReorderTop { n: u8, unlock: bool },
    /// An ability's look at and reorder of the top n library cards, then
    /// their move to the bottom if `may_bottom` and its user so chooses (St.
    /// Patrick's Cathedral; The Marrakesh Codex without).
    ReorderTopOfLibrary { n: u8, may_bottom: bool },
    /// After resolution, the actor may burn n blood to unlock the acting
    /// ally (Gifts From Hereafter [DOM]/[OBL]).
    UnlockActingForActorBlood(u8),
    /// +1 life to the target ally, not above its starting life (Burial
    /// Site Hunting Ground), marking the hunting ground used.
    HuntingGroundLife(u8),
    /// On an equipment: the successful action equipping it unlocks the
    /// acting minion at the end of the turn (Baseball Bat).
    EquipActionUnlocksEndOfTurn,
    /// Offered as a combat of its controller's vampire of this clan ends:
    /// lock to enter combat with the opposing minion (Marie-Pierre;
    /// `Hook::OwnClanCombatEnded`).
    MayJoinCombat(&'static str),
    /// During the unlock phase, its controller burns X pool, X the Gehenna
    /// cards in play (at least 1), or it burns (Watchtower: The Wolves Feed).
    BurnPoolPerGehennaOrSelf,
    /// Offered: burn 1 counter to make the vampire just influenced out
    /// Anarch (Twilight Camp; `Hook::OwnVampireInfluenced`).
    MayMakeAnarchForCounter,
    /// The Anarch's controller, whoever controls the card, may move n bank
    /// blood to a vampire in their uncontrolled region (Flames of
    /// Insurrection; `Hook::CombatOpponentOfAnarchLeft`).
    AnarchControllerMayBloodToUncontrolled(u8),
    /// Offered: lock the card for a torture counter on the opposing vampire
    /// sent to torpor (The Path of Lilith;
    /// `Hook::OwnNonCamarillaSendsToTorpor`).
    MayLockForTorture,
    /// The host ally burns n life as its own text's cost, not a blood cost
    /// (Gravebound Drone; advanced rules 5.5.1); paid as `HostBurnBlood`.
    HostBurnLife(u8),
    /// The target minion burns n blood or life, an ally left with none
    /// burned (Gravebound Drone [OBL]; Smash and Grab [ani], rules-qa 73.5).
    TargetBurnLife(u8),
    /// As `EndBlockedAction`, the acting minion left locked (Obedience
    /// [DOM]).
    EndBlockedActionLocked,
    /// A blocked action continues as if unblocked after its resolution
    /// (Go-getter [OBF]).
    ContinueAfterResolution,
    /// If successful, the actor may burn n blood to unlock after resolution
    /// (Paths in Two Worlds [OBL]).
    UnlockForBloodIfSuccessful(u8),
    /// Unlock rider: the host burns n blood, all or nothing, or is burned;
    /// else this card moves to another justicar or Inner Circle member, or
    /// burns if none (Fear of Mekhet; rules-qa 49.4).
    HostBurnsBloodOrBurnedThenMoves(u8),
    /// Unlock rider: the host burns n blood or is burned, its controller's
    /// choice — burned when it has fewer (Society of Leopold).
    HostBurnsBloodOrIsBurned(u8),
    /// Unlock rider: the host burns n blood or this card is burned, its
    /// controller's choice (Robert Carter).
    HostBurnsBloodOrThisBurns(u8),
    /// Stun the target minion: it locks and skips its next unlock (Mind
    /// Numb).
    Stun,
    /// Stun the rider's host (Hellene Panhard).
    StunHost,
    /// Each Methuselah, from the player on, looks at their crypt's top n
    /// cards and moves one to their uncontrolled region, the others to the
    /// crypt's bottom (Porto de Santos).
    EachCryptTopPick(u8),
    /// Reveal the top of the player's crypt and move it to the bottom: +1
    /// vote to the user if it is an older vampire (Tubarão).
    RevealCryptTopVoteIfOlder,
    /// +n transfers this turn: its influence phase's, from its minion phase
    /// (Julia Sowinski).
    TransfersThisTurn(u8),
    /// Titled vampires cannot block this action (Propaganda).
    TitledCannotBlock,
    /// The target Methuselah locks the ready unlocked minion named as the
    /// card is played (Propaganda [PRE]).
    TargetLocksReadyUnlocked,
    /// Steal a location; one on a minion moves onto a minion of the new
    /// controller's (Dominate Kine [DOM]; RTR 19960112, 19980623).
    StealLocation,
    /// Take control of the target minion for good, the cards on it
    /// following (Graverobbing; `takes_control`); an ally into a unique
    /// card's contest too (From a Sinking Ship).
    StealTargetVampire,
    /// The actor may burn n blood to move the stolen vampire to the ready
    /// region: a burn, not a cost (Graverobbing [DOM]; ANK 20210226).
    StolenToReadyForBlood(u8),
    /// Burn the target minion (Judgment: Camarilla Segregation).
    BurnTargetMinion,
    /// Burn the target minion at the second such action of the actor at
    /// it, in a later turn; the first is recorded (Quincy, The Trapper;
    /// ANK 20170202; `Minion::progress`).
    BurnTargetOnSecondAction,
    /// A granted "burn this card" action's alternative: shuffle the card
    /// into its owner's library (Aranthebes, The Immortal).
    ShuffleSourceIntoLibrary,
    /// No counters left: burn this card, a matching ally from the ash heap
    /// put in play, not recruited: inferior version, no requirement or
    /// cost, able to act this turn (Split the Veil; LSJ 20100204).
    RaiseAllyWhenEmpty(&'static [CardFilter]),
    /// Move the vampire of the player's ash heap named as the action was
    /// declared to their uncontrolled region, if still there (Hand of
    /// Conrad).
    AshVampireToUncontrolled,
    /// A matching ally from the ash heap put in play locked, named as the
    /// action is declared (Hel-Blá; rules-qa 41.6), as Split the Veil's
    /// (LSJ 20100204).
    AllyFromAshLocked(&'static [CardFilter]),
    /// Remove the ash heap ally named at play (`PlayCtx::ash`), if still
    /// there, to gain n blood (and unlock) (Psychophagia).
    EatAshAlly { blood: u8, unlock: bool },
    /// At `at` counters, burn this card; its controller gains `pool` pool
    /// (Open War; rules-qa 32.7).
    AtCountersBurnAndGain { at: u8, pool: u8 },
    /// +1 master phase action this phase (The Parthenon).
    GainMasterPhaseAction,
    /// Burn X pool (the ability's terms), paid down to 0 ousts (Oxford
    /// University, England).
    PayPoolX,
    /// The Methuselah's own `per` × X votes, on one side (Oxford
    /// University, England).
    MethuselahVotesX { per: u8, favor: bool },
    /// The target vampire gains blood to its capacity (Giant's Blood).
    BloodToTargetFull,
    /// Remove the target minion from the game and gain pool: a vampire's
    /// capacity (Golconda), an ally's printed recruit cost (Khobar Towers;
    /// no ally of the pool costs X, whose X would be the one paid, ANK
    /// 20170716).
    RemoveTargetForPool,
    /// The target minion's controller can burn n pool to cancel this card
    /// as it is played (Golconda: Inner Peace).
    CancelableForPoolByTargetController(u8),
    /// Move X blood from the actor to the uncontrolled target (Grooming the
    /// Protégé).
    MoveBloodXToUncontrolledTarget,
    /// The user's minion in the combat gets 1 press only usable to
    /// continue combat (Mob Connections).
    ContinuePressForOwnCombatant,
    /// Draw n cards, then discard down to hand size (Fragment of the Book
    /// of Nod).
    DrawThenDiscardDown(u8),
    /// If the attempting minion does not block, this card's controller
    /// burns 1 pool after resolution (WMRH Talk Radio).
    PoolIfAttemptingDoesNotBlock,
    /// The target vampire can burn 1 blood for +1 intercept during the
    /// action, once (The Rumor Mill, Tabloid Newspaper; Marciana Giovanni,
    /// rules-qa 79.2).
    TargetBurnsBloodForIntercept,
    /// Remove X counters from this card (X from the ability's terms).
    RemoveCountersX,
    /// The actor gets +X votes (Alamut).
    AddVotesX,
    /// The pool a successful bleed by the acting Methuselah's `clan`
    /// vampire costs goes on this card as counters (Alamut).
    CountersFromOwnBleed(&'static str),
    /// Move n blood from the target vampire to its controller's pool
    /// (Powerbase: Munich).
    TargetBloodToPool(u8),
    /// Move n pool to the target vampire (Powerbase: Munich).
    PoolToTargetBlood(u8),
    /// Move 1 counter from this card to the target as blood (Twilight Camp).
    CounterToTargetBlood,
    /// Search the crypt for a copy of the named vampire, revealed, into the
    /// uncontrolled region (The Mithraeum, London).
    CryptNamedToUncontrolled(&'static str),
    /// Unlock the acting minion (Yoruba Shrine).
    UnlockActing,
    /// The action's card costs n blood less (The Line, during the action).
    ReduceActionBlood(u8),
    /// The action's equipment is paid with X counters of this card (Ravnos
    /// Cache, during the action).
    PayActionWithCountersX,
    /// Move n pool to this card as counters, and add m counters from the
    /// bank (Ravnos Cache).
    PoolToCounterPlusBank { pool: u8, bank: u8 },
    /// Enter play with 1 counter per vampire of these clans the player
    /// controls (Ravnos Carnival), and per ally of these subtypes, each
    /// minion once (In Memory of the Two Lands: Followers of Set and
    /// mummies); with none, burned.
    EnterWithCountersPerOwn {
        clans: &'static [&'static str],
        allies: &'static [crate::library::Label],
    },
    /// Enter play with 1 counter per Anarch controlled; no burn at 0
    /// (Hackerspace).
    EnterWithCountersPerOwnAnarch,
    /// The hand cards picked by the ability's terms go on this card, face up
    /// and out of play, replaced (Fleshforge Chamber; rules-qa 37.1).
    StorePickedFromHand,
    /// The card remembers the vampire of the uncontrolled-region target
    /// (`CardInPlay::chosen_crypt`; Gather).
    ChooseUncontrolledTarget,
    /// Its chosen vampire, still in its controller's uncontrolled region,
    /// to their ready region with its counters, unless it would contest a
    /// vampire in play (Gather).
    ChosenUncontrolledToReady,
    /// n blood from the bank on the uncontrolled vampire the terms picked
    /// (Tend the Flock; ANK 20190311).
    BloodToPickedUncontrolled(u8),
    /// The uncontrolled vampire the terms picked to the ready region, its
    /// counters and cards kept (Thicker than Blood; LSJ 20100206-2).
    PickedUncontrolledToReady,
    /// Up to n cards of the player's library, one at a time, face down to
    /// their research area, the library shuffled after (Research;
    /// `Interrupt::ResearchSearch`).
    SearchLibraryToResearch(u8),
    /// n blood of the vampire that hunted, what it has, onto this card as
    /// counters; at `burn_at` the card burns (Hunger Moon).
    HunterBloodToCounters { n: u8, burn_at: u8 },
    /// If the recruit succeeds, this card goes from the ash heap onto the
    /// ally recruited, with `life` more life, the ally locked if `lock`
    /// (Ghouled, Lobotomy; gone from it, nothing, ANK 20220805).
    PutOnRecruitedIfSuccessful { life: u8, lock: bool },
    /// The target and the second target lock and do not unlock as normal
    /// next (Liberty Club Intrigue).
    LockTargetsSkipUnlock,
    /// The card enters play under the recipient's control, and its player
    /// moves a card of this type from the recipient's ash heap onto it,
    /// face up (the Holds; `Interrupt::StoreFromAshOf`).
    GiveHold {
        to: Recipient,
        of: crate::library::CardType,
    },
    /// Discard from hand a copy of the card on this one, replaced (the
    /// Holds).
    DiscardStoredCopy,
    /// Move `least` up to `max` blood, chosen at resolution, from the actor
    /// onto this card as counters; at `burn_at` counters the card burns
    /// (Cold Amber's Hold, Powerbase: Rome; rules-qa 111.13;
    /// `Interrupt::BloodToCardUpTo`).
    ActorBloodToSourceCardUpTo {
        least: u8,
        max: u8,
        burn_at: Option<u8>,
    },
    /// Put this card on the target card in play (its bearer's), then a card
    /// of the filter from hand on this card, face up (Magazine:
    /// `Interrupt::StoreOwnHand`).
    PutOnTargetCardStoring(CardFilter),
    /// The ammo card on this card used as if played from hand on the gun
    /// it is on, its pool cost paid (Magazine).
    LoadGunFromStore,
    /// Put a card from hand face down on this card as it is played,
    /// replaced (Storage Annex; `Interrupt::StoreOwnHand`).
    StoreFromOwnHand,
    /// Put X cards of the filter from hand face down on this card as it
    /// resolves, X announced with the play (`Terms::HandCards`), all there
    /// are if fewer; not replaced (Gift of Proteus; PIB 20150428).
    StoreFromHandX(CardFilter),
    /// Ability terms: the card picked from hand and the one on this card
    /// change places, neither replaced (Storage Annex; PIB 20150224).
    SwapPickedWithStored,
    /// Its controller's vampires of this clan play the cards on it as if
    /// from the hand (Fleshforge Chamber).
    PlayableFromStore(&'static str),
    /// A card played from this one is removed from the game whenever it
    /// would be burned (The Erciyes Fragments).
    StoredRemovedWhenBurned,
    /// The controller names a library card in their prey's ash heap; it
    /// moves onto this card (The Erciyes Fragments).
    StoreFromPreyAsh,
    /// Move a library card from the ash heap face down onto this card,
    /// picked as it resolves, seen by all (Maabara; ANK 20200523).
    StoreFromOwnAsh,
    /// Move a card from this location to the top of the library (Maabara).
    StoredToLibraryTop,
    /// The referendum fails, its polling over (Yoruba Shrine).
    FailReferendum,
    /// Put 1 of the player's corruption counters on the target; at its
    /// capacity (an ally's cost) they can burn them to steal it (Cave of
    /// Apples).
    CorruptTargetMayStealAtCapacity,
    /// That Methuselah locks one of their oldest vampires of the clan, their
    /// pick among ties, a locked one allowed (Brujah Debate; LSJ 20010508).
    LockOldestOfClan(&'static str),
    /// Put this card itself on the opposing minion now, its layers while
    /// there (Disarm; rules-qa 47.1).
    PutOnOpponent,
    /// Send the opposing vampire to torpor (Disarm), an opposing ally
    /// burned (Blood to Water [tha]).
    OpponentToTorporOrBurned,
    /// Inflict n damage on the opposing minion at once (Pulled Fangs).
    DamageOpponentNow(u8),
    /// Unlock-phase rider: a six-sided die, each `(low, high, effects)` row
    /// giving its effects on a roll in `low..=high`, until its controller's
    /// next unlock phase (Ozzy).
    UnlockDieRoll(&'static [(u8, u8, &'static [Lasting])]),
    /// The player looks at a card at random from their predator's hand; the
    /// user may burn 1 blood to exchange it with one of that predator's ash
    /// heap (Jara Drory; `Interrupt::ExchangeLooked`).
    LookAtRandomPredatorHandMayExchange,
    /// On success, n damage to each vampire of this sect the target
    /// Methuselah controls (Jaroslav Pascek).
    DamageSeatSectVampires { sect: Sect, n: u8 },
    /// Ability cost: lock X unlocked cards of this kind on the host, X the
    /// ability's terms (Jibade el-Bahrawi).
    LockHostHeldX(Holding),
    /// Flip a coin: heads, +n bleed this action (Esau).
    CoinFlipBleed(u8),
    /// The blocking minion's controller plays with an open hand in the
    /// combat to come (Fleurdumal).
    BlockerControllerOpenHand,
    /// On success, the target unlocks and its controller's is the acting
    /// Methuselah until the end of the turn (Gengis).
    UnlockAndControlTargetUntilEndOfTurn,
    /// The player looks at a card at random from their prey's hand (Gerard
    /// Rafin); one matching `discard_if` the prey discards, replaced
    /// (Kendrick; rules-qa 71.8).
    LookAtRandomPreyHandCard { discard_if: Option<CardFilter> },
    /// The named ready vampire its controller controls burns 1 blood: the
    /// acting minion +1 stealth (Enid Blount's Edith).
    NamedPaysForStealth(&'static str),
    /// Every vampire of the clan gets +n bleed for the rest of the turn
    /// (Annabelle Triabell G3; LSJ 20030811).
    ClanBleedThisTurn(&'static str, u8),
    /// n unpreventable damage on each combatant, from a minion out of the
    /// combat, before range: staged with the other pre-range damage, all
    /// mended together (Alejandro Aguirre; ANK 20170930).
    DamageEachCombatantBeforeRange(u8),
    /// n unpreventable damage at once on the minion opposing the user's
    /// combatant, from out of the combat (Ron Zertnert).
    DamageOpposingOwnCombatantNow(u8),
    /// The combatant inflicts n damage on the opposing minion before range,
    /// mended as the before-range window closes (Outside the Hourglass).
    PreRangeDamage(u8),
    /// Its strike prevents n damage of the opposing strike as they resolve
    /// (Stunt Cycle).
    ShieldFromOpposingStrike(u8),
    /// The opposing minion, with Celerity [cel], may burn n blood to prevent
    /// all of this strike's damage (Stunt Cycle; ANK 20210226: no cost).
    OpposingCelerityMayBurnToPrevent(u8),
    /// An additional strike only usable for that strike, none if its object
    /// is gone (Voracious Vermin [ANI]); `limited` (Wind Dance [THA]).
    AdditionalStrikeOnly { kind: StrikeKind, limited: bool },
    /// Burn X blood for X additional strikes, X the play's terms; the blood
    /// is an effect, not a cost (Lightning Reflexes [CEL]; ANK 20210226).
    AdditionalStrikesX { limited: bool },
    /// The actor burns X blood, X the play's terms: an effect, not a cost,
    /// no cost reduction reaches it (ANK 20210226).
    ActorBurnsBloodX,
    /// The actor burns n blood, the cost of an in-play ability it uses
    /// (Meat Hook's destroying strike).
    ActorBurnsBlood(u8),
    /// The target weapon's own strike at +n damage, its limit and riders
    /// included (`Engine::weapon_strike_plus`; spec §4.10.4); which weapons
    /// is the target's filter (Lucky Blow's melee, Strike with Conviction's
    /// any).
    WeaponStrikePlus(u8),
    /// As `WeaponStrikePlus` with a maneuver (Lam Into [for]): at the
    /// maneuver it commits the initial strike (`CommittedStrike`); at strike
    /// declaration it is the strike.
    CommittedWeaponStrikePlus(u8),
    /// The card in play counts as melee weapon equipment (Weighted Walking
    /// Stick).
    BecomesWeapon,
    /// A gun once in play (Zip Gun; `cards::is_gun`).
    BecomesGun,
    /// The vampire does not lock for the block (Read the Winds [ani]).
    NoLockForBlock,
    /// The minion attempting the block burns n blood, as much as it has
    /// (The Kiss of Ra).
    AttemptingBurnsBlood(u8),
    /// Send the blocking vampire to torpor (The Kiss of Ra [FOR]).
    AttemptingToTorpor,
    /// The action ends at once, before resolution, no card played after
    /// (The Kiss of Ra; RTR 20180719): canceled, no NRA mark unless blocked
    /// and continued before (ANK 20211015), still taken (ANK 20210124).
    CancelAction,
    /// Each Methuselah with a vampire with torture counters burns n pool
    /// (The Path of Lilith, its controller's unlock phase).
    TortureBurnPool(u8),
    /// n damage to the acting vampire after resolution, out of combat, once
    /// each action (Neighborhood Watch Commander).
    WatchDamagesActing(u8),
    /// As combat is about to end, a new one with the opposing minion begins
    /// in the action (Psyche! [CEL]): after-combat effects lost but unlocks
    /// (LSJ 19980109, RTR 20020501); no "would end" after it (ANK 20191219).
    QueueCombatWithOpponent,
    /// A new combat between the action's last combatants, beginning as the
    /// after-combat window closes (Pocket Out of Time [TEM]).
    QueueCombatWithLast,
    /// Unlock rider: the active Methuselah burns 1 pool for each hunting
    /// ground they control (Arcanum Chapterhouse, Alexandria).
    BurnPoolPerHuntingGround,
    /// The opposing minion's controller plays with an open hand for the
    /// rest of combat (Aura Reading [aus]).
    OpponentOpenHandThisCombat,
    /// Blocks rider: the acting minion burns n blood or life before combat,
    /// before any other effect (Banshee Ironwail; ANK 20210627).
    ActingBurnsBloodOrLife(u8),
    /// The acting vampire burns n blood (Friend of Mine [obt]).
    ActingBurnsBlood(u8),
    /// The controller gains the Edge (Cyscek).
    GainEdge,
    /// Marker: the referendum this political action calls failing or
    /// canceled, the acting vampire goes to torpor (Theo Bell, advanced).
    TorporIfReferendumFails,
    /// The vampire gains `even` blood if its controller's pool is even,
    /// burns `odd` if odd (Jeremy Talbot).
    BloodByPoolParity { even: u8, odd: u8 },
    /// The vampire with this text is burned (Mukhtar Bey).
    BurnHostVampire,
    /// The acting vampire leaves torpor (Rapid Healing).
    ActorLeavesTorpor,
    /// The target vampire goes to torpor (Sleep of Reason).
    TargetToTorpor,
    /// Each other Methuselah discards n cards at random, replaced: an action
    /// directed at each of them (Border Skirmish).
    EachOtherDiscardsAtRandom(u8),
    /// Each other Methuselah, clockwise, locks an unlocked ready vampire
    /// they control younger than the actor: an action directed at each of
    /// them (Sowing Dissension).
    EachOtherLocksYoungerVampire,
    /// The acting vampire steals `steal` blood from each of one or more
    /// vampires in torpor chosen at resolution, younger (if `younger`)
    /// unless a Gehenna event is in play; one of `clan` moves a card from
    /// the ash heap to hand for each blood stolen (Siphon).
    StealFromTorpid {
        steal: u8,
        younger: bool,
        clan: &'static str,
    },
    /// Host-blocked rider: a vampire blocking the host burns n blood before
    /// block resolution, a younger one only if `younger_only` (Paragon,
    /// Hierophant).
    BlockerBurnsBlood { n: u8, younger_only: bool },
    /// n counters added to the target card (Church of the Order of St.
    /// Blaise, Khazar's Diary).
    AddCounterToTargetCard(u8),
    /// One vandal counter on the target card (Dominique G2; its burn:
    /// `Engine::settle_bound_burns`).
    VandalCounterOnTargetCard,
    /// One counter from the target card to the player's pool, the card
    /// burned if its text burns it without counters (Alan Sovereign
    /// merged, Wall Street Night: an investment card).
    TargetCardCounterToPool,
    /// One of the player's corruption counters on the target burns
    /// (Revelation of Desire [SER]).
    BurnOwnCorruptionFromTarget(u8),
    /// The actor gains n blood if it is a vampire with min or more, read at
    /// resolution (Entrenching; an ally nothing, D16).
    ActorGainsBloodIfAtLeast { min: u8, n: u8 },
    /// The card enters play with `per` counters per X plus `plus`; none, it
    /// burns at once (Secret Horde, Bounty).
    EnterWithCountersPerX { per: u8, plus: u8 },
    /// The host's controller discards the whole hand, replaced (Beckett
    /// advanced's rider) or drawn up (Jacob, The Glitch's ability).
    DiscardHand,
    /// A ready vampire of the controller's other than the host burns
    /// `blood`, or they burn `pool` (Afifa, The Herald;
    /// `Interrupt::BloodOrPool`).
    OtherVampireBloodOrPool { blood: u8, pool: u8 },
    /// Look at the target Methuselah's hand and discard up to n cards of
    /// the filter from it, replaced once done (Alicia Barrows).
    DiscardUpToFromTargetHand(u8, CardFilter),
    /// The Methuselah who played the card burns n pool (Cyscek).
    GehennaPlayerBurnsPool(u8),
    /// The controller of the target card's host takes control of this card
    /// (Smear Campaign).
    TargetHostControllerTakesControl,
    /// Weapon strike rider: aggravated damage against the clan, read as the
    /// strike lands (Banshee Ironwail).
    AggravatedAgainstClan(&'static str),
    /// Weapon strike rider: an imbued striking with it inflicts +X, the X
    /// it was equipped with (Living Wood Staff).
    ImbuedStrikesPlusX,
    /// "[n CONVICTION]" printed in one mode: that mode's cost
    /// (`conviction_cost`; Cleave).
    ConvictionCost(u8),
    /// Expiate on this imbued: two rounds in a row at close range, it
    /// still ready and holding 5 convictions, burns it and the opposing
    /// monster as the second round's press step begins; else a
    /// conviction burned as the combat ends.
    Expiate,
    /// The melee weapon chosen (a card target) or this card, put on the
    /// actor just before, is cleaved for the action (Cleave).
    CleaveWeapon,
    /// Weapon rider: Cleave does not burn it (Living Wood Staff).
    SparedByCleave,
    /// After a two-card discard cost, the same two (the use's X is 1) shrink
    /// each other hand size by n to their next unlock (Babalawo Alafin).
    OthersHandSmallerIfSame(u8),
    /// Search the crypt for a vampire of the clan (None: any vampire, Evil
    /// Jensen), revealed, into the uncontrolled region with `blood` from the
    /// bank, the player's pick or none (Disciple of Lazarus, Coroner's
    /// Contact).
    /// `younger`: below the acting vampire's capacity; `max_level`: that
    /// Discipline at most at this level, 0 none (Soul Scan).
    /// `scarce`: the printed trait (The Stranger Among Us); `with`: that
    /// Discipline, either level (Summon the Serpent).
    CryptClanToUncontrolled {
        clan: Option<&'static str>,
        blood: u8,
        younger: bool,
        max_level: Option<(&'static str, u8)>,
        scarce: bool,
        with: Option<&'static str>,
    },
    /// Distribute n blood from the bank among the player's uncontrolled
    /// vampires of the clan, one at a time, all of it (Great Symposium).
    BankBloodAmongUncontrolled { n: u8, clan: &'static str },
    /// Move the named ally from the ash heap to the ready region, unlocked,
    /// with its starting life (Emerald Legionnaire; ANK 20180509).
    RaiseNamedAllyFromAsh(&'static str),
    /// Shuffle the hand into the library and draw up; the draws are
    /// replacements (Nicomedes; ANK 20180925-1).
    ShuffleHandDrawUp,
    /// Move n blood from a prey's uncontrolled vampire (the user's pick) to
    /// the prey's pool (Solomon Batanea).
    PreyUncontrolledBloodToPool(u8),
    /// Entry rider: distribute up to n blood to uncontrolled vampires of the
    /// clan, before any contest (Erlik; LSJ 20080526).
    DistributeToUncontrolled { n: u8, clan: &'static str },
    /// Remove n cards of the target Methuselah's ash heap from the game, the
    /// player's choice (Trochomancy; LSJ 20090710), at once (PIB 20120525).
    RemoveBleedTargetAshCards(u8),
    /// Prey's unlock rider: per location, burn n pool or the location, one
    /// choice each, in their unlock effects' order (Arika; ANK 20200629).
    PreyPaysOrBurnsLocations(u8),
    /// Each other Methuselah's unlock phase: burn n pool or lose the next
    /// influence phase's transfers (Leandro; `Interrupt::PoolOrNoTransfers`).
    BurnPoolOrNoTransfers(u8),
    /// Search the library for a card of the filter into the hand, then
    /// discard down (Fortschritt Library; `Interrupt::LibraryToHand`);
    /// shown to all only if printed (Al's Army Apparatus; PIB 20121028).
    SearchLibraryToHand { filter: CardFilter, shown: bool },
    /// As `SearchLibraryToHand`, a haven found then put on the actor if
    /// its player likes, its cost paid (Goblinism [MYT];
    /// `Interrupt::PutFoundOn`).
    SearchLibraryToHandOrHavenOnActor(CardFilter),
    /// The hands of each Methuselah with a ready vampire of the clan, open
    /// to the user until the next action ends (The Baron).
    PeekHandsOfReadyClan(&'static str),
    /// Mark the target's bleed toll for the host (Donatello Giovanni;
    /// `GameState::unlock_marks`).
    MarkBleedToll,
    /// The player's next decision may play a combat card from the ash heap
    /// (Spiritual Guidance).
    PlayCombatFromAsh,
    /// The named cards (any copy, the current one aside) to the library top,
    /// a named card gone skipped (Sudario Refraction; LSJ 20090722).
    SudarioRefraction,
    /// The host gets +n bleed this turn (Andre LeRoux).
    HostBleedThisTurn(u8),
    /// Unlock rider: lock this card or burn n pool, the controller's choice
    /// as it resolves (Bleeding the Vine).
    LockOrBurnPool(u8),
    /// Entry rider: draw 1 card from the crypt (New Blood).
    DrawCryptOnEntry,
    /// As New Blood enters play, his circle, chosen among the crypt's
    /// (`Interrupt::ChooseCircle`).
    ChooseCircleOnEntry,
    /// Entry rider: burn n blood or be burned, the controller's choice
    /// after the excess drained (Hermana Hambrienta; LSJ 20051126).
    BurnsBloodOrIsBurnedOnEntry(u8),
    /// Lock the minion that blocked (Claiming the Body).
    LockBlocker,
    /// The Blood Brothers picked (`Terms::CirclePicks`) lock (Shell Game).
    LockPicks,
    /// +1 stealth for each Blood Brother picked (Shell Game).
    StealthPerPick,
    /// If the action is successful, its player may unlock up to n of the
    /// Blood Brothers picked (Shell Game).
    UnlockPicksIfSuccessful(u8),
    /// Each Blood Brother picked burns 1 blood (Walk of Caine).
    PicksBurnBlood,
    /// +1 bleed (limited) for each Blood Brother picked (Walk of Caine).
    BleedPerPick,
    /// +1 bleed (limited) per 10 cards in the bled Methuselah's ash heap
    /// (Inevitability of the Void).
    BleedPerTargetAshTens,
    /// +1 bleed (limited) per ready vampire of the clan the actor is enslaved
    /// to its controller controls (Unleash the Hounds).
    BleedPerEnslavingReady,
    /// The other Blood Brother gets n additional strikes (limited) every
    /// round, after the normal pair, as Renegade Garou's (Octopod).
    AdditionalStrikesEachRound(u8),
    /// An optional press this round, only usable to continue combat
    /// (Three's a Crowd).
    ContinuePressThisRound,
    /// The strike not usable against a minion with flight, still aimed at
    /// its retainers (Earthshock; LSJ 20060509).
    NotAgainstFlight,
    /// 1 optional press this round, only usable to end combat (Cold Aura
    /// [NEC]; TOM 19960521).
    EndPressThisRound,
    /// The opposing vampire burns n blood (Thin Blood).
    OpposingBurnsBlood(u8),
    /// The opposing vampire, its strike this round a hand strike, burns n
    /// blood if its capacity is at most `cap` (Blood Shield; LSJ
    /// 20090528-1).
    OpposingHandStrikerBurns { n: u8, cap: u8 },
    /// The opposing minion cannot maneuver this round, a strike's maneuver
    /// included (Lapse [tem]).
    OpposingNoManeuverThisRound,
    /// For the rest of the combat, the opposing minion cannot maneuver or
    /// press to continue, and its strikes but "combat ends" cost it 1 more
    /// blood or life (Imprison).
    OpposingImprisoned,
    /// For the rest of the combat, the damage this minion takes from hand
    /// strikes, melee weapon strikes and retainers is inflicted on the
    /// striker or the retainer too, prevented or not (Inflict).
    ReflectsDamageThisCombat,
    /// The opposing minion cannot strike in this round's initial strike
    /// step, its strike's maneuver included; additional strikes stay
    /// (Lapse [TEM]; LSJ 20001126).
    OpposingNoInitialStrikeThisRound,
    /// The opposing minion cannot play strike cards this combat, one played
    /// for its maneuver included (Thoughts Betrayed [DOM]; ANK 20210928-2).
    OpposingNoStrikeCardsThisCombat,
    /// n environmental damage on the opposing minion in this round's
    /// strike resolution, a dodge or not (Thoughts Betrayed [dom]).
    EnvironmentalDamageThisRound(u8),
    /// Prevent half (rounded up) of the opposing strike's damage (Rockheart
    /// [vis]); twice, all of it.
    PreventHalfStrike,
    /// Each later strike of the opponent this combat is half prevented,
    /// rounded up (Rockheart [VIS]).
    HalveOpposingStrikesThisCombat,
    /// +n damage this combat to the vampire's damaging strikes requiring
    /// this Discipline (Increased Strength: Potence).
    DisciplineStrikeDamageThisCombat { discipline: &'static str, n: u8 },
    /// Immune to frenzy cards for the rest of combat, one played before
    /// staying (Call the Wild Hunt; LSJ 20040210).
    FrenzyImmuneThisCombat,
    /// Discard X cards of this kind from hand, chosen one by one, replaced
    /// once all are made (Call the Wild Hunt [ANI][PRO]: animals; LSJ
    /// 20060215).
    DiscardChosenX(CardFilter),
    /// X environmental damage on the opposing minion in this round's strike
    /// resolution (Call the Wild Hunt [ANI][PRO]).
    EnvironmentalDamageThisRoundX,
    /// n unpreventable damage on the opposing minion in this round's normal
    /// strike resolution, if it comes (Gianna di Canneto; ANK 20211130).
    ResolutionDamageThisRound(u8),
    /// The card being played beneath: its player reveals the top `n` cards
    /// of their library; another copy of it among them cancels it, its cost
    /// paid, its minion takes `damage` unpreventable environmental damage,
    /// the copies revealed burned (Botched Move: not a cancel Dark
    /// Influences reads, LSJ 20081120-2).
    RevealTopForCopy { n: u8, damage: u8 },
    /// Frenzy on the opposing minion: this combat, each strike or damaging
    /// effect against it inflicts +n damage (Dam the Heart's River [qui];
    /// ANK 20181128, RTR 19960221).
    OpposingTakesMoreThisCombat(u8),
    /// Frenzy on the opposing minion: this combat, its strikes cost it n
    /// more blood or life, a strike card in its cost (LSJ 20070829-1),
    /// another strike as chosen (LSJ 20090703), and it may choose not to
    /// strike (Dam the Heart's River [QUI]).
    OpposingStrikeTollThisCombat(u8),
    /// 1 optional maneuver usable in any round of this combat (Ruins of
    /// Villers Abbey, per blood burned).
    CombatManeuver,
    /// The card put on the combatant is burned as the combat ends (Inner
    /// Essence, Molotov Cocktail).
    BurnAtCombatEnd,
    /// With `PutOnActorNow`: the card burned as the action ends (Into Thin
    /// Air's once-this-action burn).
    BurnAtActionEnd,
    /// With the strike, the striker also takes n environmental damage,
    /// `aggravated` or not, at close range only if `close_only` (Breath of
    /// the Dragon; Burst of Sunlight at any range, LSJ 19970801; Grenade).
    StrikeSelfDamage {
        n: u8,
        close_only: bool,
        aggravated: bool,
    },
    /// Move 1 blood from each ready vampire the user controls to their pool
    /// (Tribute to the Master).
    OwnReadyVampiresBloodToPool,
    /// After this round, the actor locks and enters combat with the
    /// opposing minion, barred `bar` the first round; `maneuver`: an
    /// optional one that round (Coordinate Attacks, Follow the Alpha).
    CoordinateAttack { maneuver: bool, bar: FirstRoundBar },
    /// Before its combat, each Blood Brother picked moves 1 blood to the
    /// acting vampire or the action is canceled; then +X strength, capacity
    /// and, with `prevent`, X prevention (X the picks; Coagulated Entity).
    CoagulateFromPicks { prevent: bool },
    /// Each Blood Brother picked burns 1 blood or no effect; then +X
    /// intercept, and with `borrow` the picked ones' Disciplines for the
    /// action (X the picks; Gestalt).
    CircleIntercept { borrow: bool },
    /// Gain X+1 blood, X the ready unlocked Blood Brothers of the acting
    /// vampire's circle, any Methuselah's, counted at resolution
    /// (Unwholesome Bond [san]).
    GainPerUnlockedCircleMember,
    /// 1 blood to each uncontrolled Blood Brother of the acting vampire's
    /// circle (Unwholesome Bond [SAN]).
    BloodToUncontrolledCircle,
    /// Move blood (and equipment with `equipment`) among the controller's
    /// Blood Brothers of the host's circle (Jerry, Redistribution;
    /// `Interrupt::CircleBlood`).
    CircleBloodMoves { equipment: bool },
    /// +n stealth if the user controls the target card or minion, read
    /// with the action's stealth (Rampage, Eurayle Gelasia Mylonas).
    StealthIfOwnTarget(u8),
    /// The vampire cannot play cards requiring Disciplines until the action
    /// is complete (Concoction of Vitality).
    NoDisciplineCardsThisAction,
    /// Its player gains no Edge this action: one it would get is burned
    /// (Leverage).
    NoEdgeThisAction,
    /// Dominate and Presence reactions do not affect this vampire this
    /// action; `superior`: its combat opponents cannot play such cards
    /// (Perfect Clarity).
    PerfectClarity { superior: bool },
    /// The chosen vampires enter combat, the prey's first (LSJ 20070319);
    /// the only one ready after it gains n blood (Taunt the Caged Beast
    /// [ANI]).
    TauntCombat(u8),
    /// Each Methuselah reveals their crypt's top card, a vampire's cost its
    /// capacity (Petra Resonance).
    PetraResonance,
    /// During its controller's unlock phase, each anarch (every
    /// Methuselah's) burns 1 blood or becomes Camarilla, its controller's
    /// choice; each ally burns 1 life (Waiting Game).
    AnarchsBloodOrCamarillaAlliesBurn,
    /// Major Boon played: its player burns pool for this bleed instead of
    /// the target, the card remembering the target (`CardInPlay::against`).
    TakeBleedForTarget,
    /// Major Boon burned: the Methuselah it remembers burns pool for this
    /// bleed instead of its controller.
    BleedToRemembered,
    /// The card it cancels cannot be played again this turn (Dark
    /// Influences).
    BarCanceledThisTurn,
    /// The minion that played the card it cancels cannot play that card
    /// again this turn (Determine).
    BarCanceledForActorThisTurn,
    /// A shield read as a cancel is played: the next cancel of another
    /// Methuselah's minion card is canceled instead (Dark Influences;
    /// `Engine::open_as_played`).
    CancelShield,
    /// The host gets +n votes (Loki's Gift [PRO]: burned in a polling step).
    HostVotes(u8),
    /// The target gains the blood the actor just gained, chosen as the card
    /// is played (`Terms::ActorGain`; Slake the Thirst).
    TargetGainsActorGain,
    /// The host may block and play Auspex reactions as if unlocked, this
    /// action (Helena).
    HostAsIfUnlockedForAuspex,
    /// All this card's counters (its blood) to its controller's pool
    /// (Blood Puppy).
    CountersToPool,
    /// One counter (blood) from this card to its controller's pool (Blood
    /// Puppy).
    CounterToPool,
    /// Move the crypt's top card to the uncontrolled region (Effective
    /// Management).
    CryptTopToUncontrolled,
    /// Burn the target's ranged weapons, `except` the named one
    /// (Anachronism).
    BurnRangedWeaponsOnTarget { except: &'static str },
    /// Weapon strike rider: the bearer takes n environmental damage (LSJ
    /// 19970801) once each combat, none if the strike never resolves (Zip
    /// Gun 1, Bomb 5; LSJ 20100310, LSJ 19981006).
    BearerDamageOncePerCombat(u8),
    /// Weapon strike rider: burn 1 counter per damage inflicted (prevented
    /// too), the card burned at none (Weighted Walking Stick).
    CountersPerDamage,
    /// Employ the retainer named by the play's terms, from hand, on the
    /// actor: requirements and cost apply, not an action (Pack Alpha [ani]).
    EmployNamed,
    /// The vampire can use this strike at every strike choice of the round,
    /// additional strikes included (Hunger of Marduk; ANK 20220207).
    RoundStrike(StrikeKind),
    /// The vampire can use this strike once each round this combat (Mythic
    /// Form [PRO]).
    StrikeOnceEachRound(StrikeKind),
    /// Can prevent n non-aggravated damage each round this combat (Mythic
    /// Form; LSJ 20040812-2: never aggravated, even as normal).
    PreventNonAggravatedEachRound(u8),
    /// Prevent up to n damage (aggravated included).
    Prevent(u8),
    /// Prevent up to X+n damage.
    PreventXPlus(u8),
    /// Prevent up to n non-aggravated damage.
    PreventNonAggravated(u8),
    /// Prevent up to n aggravated damage (O Encourado).
    PreventAggravated(u8),
    /// Strikes that are not hand strikes cannot be used this round.
    OnlyHandStrikes,
    /// The next round, if any, is at close range (skip determine range).
    NextRoundClose,
    /// Would-end replacement: start a new round instead.
    NewRound,
    /// The actor gains blood equal to what the opposing vampire lost to
    /// damage this round.
    GainBloodLostByOpponent,
    /// A blocked action continues as if unblocked, mandatory and free, as
    /// the after-combat window closes (Torrent [CEL]); not for the listed
    /// kinds (Shadow Body [OBT]).
    ContinueFreeAfterCombat(&'static [ActionKind]),
    /// Strike rider, combat ends: the opponent burns n blood or life after
    /// combat (Oubliette [OBT]): not if dodged (LSJ 19980526) or the combat
    /// continues (RTR 20020501); no damage (LSJ 20080226).
    BurnAfterCombat(u8),
    /// Strike rider, combat ends: a blocked actor may burn `blood` after
    /// combat to continue as if unblocked with +`stealth`; lost if the
    /// combat continues (spec §4.9.2).
    ContinueAfterCombat { blood: u8, stealth: u8 },
    /// Strike rider, combat ends: after combat at close range, n
    /// unpreventable damage on the opponent, unless dodged or the combat
    /// continues (Catatonic Fear [PRE]).
    DamageAfterCombatIfClose(u8),
    /// At close range and not dodged, n unpreventable environmental damage
    /// on the opposing minion (a vampire only if `vampire_only`) in this
    /// round's press step, or each round's this combat if `each_round`
    /// (Necrosis [THN], Dagon's Call; LSJ 20010312).
    PressDamageIfClose {
        n: u8,
        each_round: bool,
        vampire_only: bool,
    },
    /// After combat at close range, stun the opponent (Kiss of Cathari
    /// [OBF]/[PRE]): not if dodged (LSJ 20070124) or the combat continues
    /// (RTR 20020501).
    StunAfterCombatIfClose,
    /// After combat, at close range if `close_only`, not dodged, the
    /// striker burns `blood` to put this card on the opposing minion,
    /// locked if `lock`, its layers then; `only_one`: not on a minion with
    /// one already (Serpent's Numbing Kiss [PRE][SER], Morphean Blow [val],
    /// Unholy Penance [PRE]; RTR 20041202, ANK 20180420-1, rules-qa 99.2).
    PutOnOpponentAfterCombat {
        blood: u8,
        lock: bool,
        close_only: bool,
        only_one: bool,
    },
    /// Set this round's range, skipping determine range, only while no other
    /// effect set it (Sniper Rifle, Michael Harris; PIB 20120214).
    SetRange(crate::combat::Range),
    /// The pending normal damage of the opposing strike is gone, not
    /// prevented (Valerie Diaz).
    ImmuneStrikeNonAggravated,
    /// "… or damaging effect": the pending normal damage of other sources
    /// (environmental, retainers), as one effect (rules-qa 38.3).
    ImmuneEffectNonAggravated,
    /// The host's initial strike this round must be this card's (a weapon's
    /// maneuver, rulebook "Determine Range"; Sniper Rifle's range): one a
    /// round.
    CommitStrike,
    /// Weapon strike rider, after it resolves: 1 optional additional strike
    /// (limited) this round, only with this weapon (AK-47).
    AdditionalStrikeWithSource,
    /// The library's top card in play as a nameless, textless ghoul ally
    /// with this type line, not played (Absimiliard's Army; LSJ 20040531).
    GhoulFromLibraryTop(crate::library::Body),
    /// The acting Independent gets the unique Liaison title (4 votes); a
    /// younger holder or claimant yields at once (Rise of the Nephtali).
    GainLiaison,
    /// 1 blood from the target, the user's vampire, to another Methuselah's
    /// vampire, their choice (Blood Trade).
    GiveBloodToOthers,
    /// 1 blood from the target to another ready Anarch of the player's,
    /// chosen next (The Status Perfectus; `Interrupt::GiveBlood`).
    GiveBloodToOwnAnarch,
    /// The chosen location is burned unless its controller burns n pool
    /// (Conquest of Humanity).
    BurnUnlessControllerPays(u8),
    /// The chosen or targeted minion takes n preventable damage, out of
    /// combat (Nostoket, Tanginé, Abyssal Hunter).
    DamageTarget(u8),
    /// Unlock rider: each of the active Methuselah's minions locks unless
    /// they discard (not mortal allies, nor vampires of capacity above the
    /// Gehenna events in play; Nightmares upon Nightmares).
    LockUnlessDiscard,
    /// Unlock rider: with 3+ vampires of a clan, burn one; capacity 6+, the
    /// card is ignored for the rest of the game (Recalled to the Founder).
    BurnOfCrowdedClan,
    /// After entering play, burn all Gehenna events and conviction cards,
    /// then torpor every vampire of capacity n or less (The Fourth Cycle).
    FourthCycle(u8),
    /// Pay 1 pool per other event in play, paid down to 0 ousting (The
    /// Uncoiling's burn).
    PayPoolPerOtherEvent,
    /// Weapon strike rider: its damage is unpreventable, kept apart from the
    /// pending damage, out of every prevention's reach (Enhanced Coagulant).
    UnpreventableStrike,
    /// Weapon strike rider, on landing on a vampire: the weapon moves onto
    /// it as its other mode, only that mode's layers and riders (Enhanced
    /// Coagulant); dodged, it stays (ANK 20220923).
    BecomesOnOpponent,
    /// Once each combat, prevent n damage from gun strikes: one point a use,
    /// the rest kept for later in the combat (rules-qa 10.3).
    PreventGunStrikeAllowance(u8),
    /// Prevent up to n damage from sources other than gun strikes.
    PreventNonGun(u8),
    /// Discard n cards at random from the user's hand (a cost; the cards
    /// are replaced).
    DiscardAtRandom(u8),
    /// +n strength that combat, added each round (Kasim Bayar).
    StrengthThisCombat(u8),
    /// Weapon strike rider, had as it is chosen: 1 optional press to
    /// continue, once each combat per copy (Righteous Blade), kept though
    /// dodged or unresolved (rules-qa 10.4).
    ContinuePressEachCombat,
    /// On success, search the library for an equipment the acting vampire
    /// can equip and equip it, as normal (Magic of the Smith; spec §1.14.1),
    /// matching all these (Dark Web Procurer: non-unique, 1 pool or less).
    SearchEquip(&'static [CardFilter]),
    /// `SearchEquip` equipped at no cost (Lambach: Eye of Hazimel); still
    /// an equip action (TOM 19960130).
    SearchEquipFree(&'static [CardFilter]),
    /// On success, search the library (shuffled afterward) or the hand for
    /// an equipment the target can equip and equip it, its cost paid as
    /// normal (Moise Kasavubu).
    SearchEquipForTarget,
    /// Move n cards of the filter from the user's ash heap to the top of
    /// their library, one at a time, to the bottom with `bottom`, fewer
    /// allowed with `up_to`; then, with `cut`, they may cut their library
    /// once (Unity; Academia de Campeões).
    AshToLibraryTop {
        n: u8,
        filter: CardFilter,
        cut: bool,
        bottom: bool,
        up_to: bool,
    },
    /// The card burned by its granted action, the acting minion, if a
    /// vampire, takes n unpreventable environmental damage (The Path of
    /// Bone).
    ActingVampireTakesDamage(u8),
    /// The action equips with the equipment named in an ash heap as it is
    /// announced (`Interrupt::NameAshEquipment`), 1 pool more from its
    /// controller's own, 1 less pool or blood from another's (Filchware's
    /// Pawn Shop; resolved as a found equipment).
    EquipFromAnyAsh,
    /// The acting (or reacting) minion gains blood to its capacity
    /// (Provision of the Silsila).
    ActorBloodToCapacity,
    /// The actor, if acting, unlocks and gains blood to its capacity (Edge
    /// of the World).
    IfActingUnlockAndFill,
    /// The actor's block attempt failing, the acting Methuselah may make
    /// the action fail; successful, the actor may lock after resolution to
    /// enter combat with the acting minion (Familial Bond).
    FailOrFightBond,
    /// The contract the actor's last combat remembers, choosing it, burns
    /// if still in play (Provision of the Silsila).
    BurnRememberedContract,
    /// The chosen vampire of the terms is the card's chosen, a chosen card
    /// its `chosen_card` (Hand Contract, Thanks for the Donation).
    ChooseTermsMinion,
    /// 1 counter on this card if the vampire entering is of these clans
    /// (Alvusia's influence-phase rider).
    AddCounterForEnteringClan(&'static [&'static str]),
    /// The card remembers the target Methuselah and their vampire's votes
    /// as it left, as counters and as a fixed X (Leadership Vacuum; ANK
    /// 20221024: counters changed later do not change X).
    RememberTargetSeatsVotes,
    /// Unlock-phase rider: the active Methuselah burns the card's fixed X
    /// pool (Leadership Vacuum).
    ActiveBurnsPoolFixedX,
    /// Unlock-phase rider: each of the active Methuselah's minions with pox
    /// counters takes n environmental damage (Smallpox Griet; RTR
    /// 19970630).
    PoxDamage(u8),
    /// Every pox counter burned (Smallpox Griet; `Hook::HostLeftReady`).
    BurnAllPox,
    /// Unlock-phase rider: the card burns if the active Methuselah controls
    /// a ready vampire of capacity n or more or titled (Leadership
    /// Vacuum), before its pool is burned.
    BurnSelfIfActiveControlsReadyCapacityOrTitled(u8),
    /// The target minion becomes Red List, for good (Public Enemy).
    TargetBecomesRedList,
    /// Its user reveals their hand to every other Methuselah (Prophecies of
    /// Gehenna's burn: `GameState::peeks`).
    RevealOwnHandToAll,
    /// On success: the acting vampire gains 1 blood and searches the
    /// library for a master archetype it can take, put on it at its cost
    /// plus 1 pool per copy on its controller's minions (Guide and Mentor;
    /// PIB 20110914: the blood even with none found).
    SearchArchetypeOntoActor,
    /// On success: the acting vampire may take a Discipline master of these
    /// names from its controller's library, shuffled after (Lord Ashton;
    /// `Interrupt::DisciplineSearch`).
    SearchDisciplineMasterOntoActor(&'static [&'static str]),
    /// The target vampire in torpor moves onto the card put in play, face up
    /// and out of play, the cards on it burned, its blood gone (Raw
    /// Recruit; LSJ 20100302-2); no longer in torpor: no effect.
    HoldTargetVampire,
    /// On success: the vampire held on the card is removed from the game
    /// and the card becomes a Gargoyle of its capacity, with Fortitude,
    /// Potence, Visceratika and flight, enslaved to the acting vampire's
    /// clan, of its player's sect (Raw Recruit; not unique: LSJ 20100221).
    HeldVampireBecomesGargoyle,
    /// On success: the master Discipline card named with the announcement,
    /// from hand or ash heap, enters play as a fledgling of the acting
    /// vampire's clan and sect, tethered to it, and the rest of the hand is
    /// discarded and replaced (Legion).
    FledglingFromNamedMaster,
    /// The target Methuselah burns the top card of their crypt (Yong-Sun);
    /// `only_vampire_with`: the user looks at it first, and it burns only if
    /// a vampire with that Discipline (Sabbat Inquisitor); `pool_if`: the
    /// user gains pool if it was of the title (Goodnight, Sweet Prince).
    BurnTargetCryptTop {
        only_vampire_with: Option<&'static str>,
        pool_if: Option<(TitleClass, u8)>,
    },
    /// Every ready vampire of this clan its player controls locks
    /// (Ensemble).
    LockOwnReadyOfClan(&'static str),
    /// The acting vampire changes its clan to this one, for good (Barbaro
    /// Lucchese).
    ActorBecomesClan(&'static str),
    /// 1 taint counter on the target minion; at 2, they burn and it becomes
    /// infernal (Barbaro Lucchese).
    TaintTarget,
    /// On success, search the library for a card of this kind into the hand,
    /// or find none (Sakhar's equipment, Dominica's master archetype);
    /// `shown`: the card found revealed to all (the card says so; Dan
    /// Murdock's does not).
    SearchToHand { filter: CardFilter, shown: bool },
    /// The host may unlock if locked (rules-qa 48.7), with `once_each_turn`
    /// once each turn (Baba Yaga; `Interrupt::MayUnlock`,
    /// `state::once_unlock_key`); without, after each event (Al-Muntaquim).
    MayUnlock { once_each_turn: bool },
    /// "Once each turn, after a vampire in combat with it goes to torpor,
    /// you can get +n hand size until the end of the turn" (Sascha Vykos):
    /// a `CombatOpponentLeftReady` rider, the subject a vampire in torpor.
    MayHandSizeOncePerTurn(u8),
    /// "When it enters play, you may pay n pool to make it <title>", one of
    /// these (Victor Pelletier): an entry rider, before any contest.
    BuyTitleOnEntry(&'static [(u8, crate::crypt::Title)]),
    /// "As it enters play, you can search your crypt for a <clan> … and
    /// move them to your uncontrolled region" (Verbruch): an entry rider,
    /// before any contest (`CryptClanToUncontrolled`'s search).
    CryptSearchOnEntry(&'static str),
    /// As the host plays a card requiring `disc`: the library's top card
    /// revealed; requiring it too, the play is canceled and the host burns
    /// `burn` blood (Andrew Stuart).
    RevealTopCancels { disc: &'static str, burn: u8 },
    /// Whenever its vampire is not a ready one of this clan and sect, or an
    /// older ready untitled one is, the card moves to the oldest ready
    /// untitled one, if any (Osebo Kholo; `Engine::settle_moving_titles`).
    MovesToOldestUntitled {
        clan: &'static str,
        sect: crate::crypt::Sect,
    },
    /// On success, a card costing X or less, or (`vampire`) a vampire of
    /// capacity X or less, searched for and put in play for the acting
    /// minion (Summon History; `Interrupt::PutInPlaySearch`).
    SearchPutInPlayUpToX { vampire: bool },
    /// The target vampire gets +1 vote for each counter on this card
    /// (Powerbase: Madrid).
    TargetVotesPerCounter,
    /// Burn all the counters from the card granting or using it (Powerbase:
    /// Madrid's granted action, Temptation's ability).
    RemoveAllSourceCounters,
    /// The first referendum a Sabbat vampire of the player's calls this turn
    /// passes automatically (Día de los Muertos).
    AutoPassFirstSabbatReferendum,
    /// Minions burn n blood or life to attempt to block this action
    /// (Unthinkable Humiliation).
    BlockToll(u8),
    /// A marker the diablerie reads: a Sabbat diablerist takes this card,
    /// before the blood hunt (Regent).
    MovesToSabbatDiablerist,
    /// A marker the diablerie reads: the diablerist cannot take this
    /// equipment (Soul Gem of Etrius).
    NotTakenByDiablerie,
    /// Add n blood to each uncontrolled vampire of the printed sect
    /// (Magnetic Authority [DOM]/[POT]).
    BloodToEachUncontrolledOfSect(Sect, u8),
    /// +(mul × X + plus) votes to the vampire playing it, X its blood cost
    /// (Awe).
    AddVotesXLinear { mul: u8, plus: u8 },
    /// Each non-Camarilla vampire gets -n votes in this referendum, votes
    /// already cast included; a vampire's votes stop at 0 (Camarilla
    /// Conclave; ANK 20251125).
    NonCamarillaVotesMinus(u8),
    /// Each vampire not following the path gets -n votes in this
    /// referendum, as `NonCamarillaVotesMinus` (Absolute Tyranny).
    NotPathVotesMinus(&'static str, u8),
    /// Only vampires of the sect cast votes or ballots in this referendum
    /// (Private Audience).
    BarNonSectVotes(Sect),
    /// A round where Methuselahs burn pool for votes, one at a time: `per`
    /// votes a pool, `own` for the card's player (Business Pressure).
    PoolForVotesRound { per: u8, own: u8 },
    /// The card is removed from the game once played, whatever happens to
    /// its action or referendum, canceled too (Reinforcements).
    RemovedOncePlayed,
    /// The host takes any action it may, its Methuselah's pick (Enkil Cog;
    /// `Flow::CogAction`).
    TakeAnyAction,
    /// The printed action is mandatory while its requirements hold: first,
    /// and a vampire unable to take it takes none (spec §3.9, Elen Kamjian).
    MandatoryAction,
    /// On success, the acting minion enters combat with the target, the
    /// combat part of the action (spec §4.1.2).
    EnterCombatWithTarget,
    /// On success, the target card moves to the acting minion: a steal, no
    /// requirement checked (spec §3.7.3.2).
    StealTargetCard,
    /// On success, the target vampire yields its contested title, its
    /// rivals keeping theirs (Ephor).
    TargetYieldsTitle,
    /// Lock the target minion if unlocked, else unlock it (Lord Tremere).
    ToggleLockTarget,
    /// Unleash Hell's Fury in play: a token 9-capacity infernal vampire, +2
    /// intercept, 0 blood, that only attempts to block actions at its
    /// controller.
    FuryEnters,
    /// The card just put in play takes counters equal to the acting
    /// vampire's capacity (Call the Great Beast), with `half` half of it
    /// rounded down, burned at once with none (Riddle Phantastique; LSJ
    /// 20070307).
    CountersFromActorCapacity { half: bool },
    /// At 11 counters, Call the Great Beast rises off its Baali, which
    /// burns, into the ready region as the Great Beast.
    GreatBeastAtEleven,
    /// The controller draws the crypt's top card: a younger vampire enters
    /// ready with the Gem and blood to capacity, else uncontrolled and the
    /// Gem burns (Soul Gem of Etrius).
    SoulGemDraw,
    /// On success, a copy of the card named at declaration moves from its
    /// Methuselah's ash heap to their hand (The Sargon Fragment).
    AshCardToHandNamed,
    /// Unlock rider: the active Methuselah burns `pool` unless they burn a
    /// vampire of capacity `cap`+ to burn this card (Antediluvian
    /// Awakening; `Interrupt::PoolOrVampire`).
    BurnPoolUnlessBurnVampire { pool: u8, cap: u8 },
    /// Every uncontrolled region back to its crypt (blood to the pool, cards
    /// on them burned), shuffled and as many drawn; a created vampire burned
    /// instead (Kaymakli Nightmares).
    KaymakliNightmares,
    /// The target vampire changes sect to this one (Chameleon: Anarch;
    /// Leila Monroe: Sabbat).
    TargetBecomesSect(Sect),
    /// The acting vampire changes sect to this one (The Red Question:
    /// Anarch).
    ActorBecomesSect(Sect),
    /// Marker on a bleed card: during its action, minion cards that reduce
    /// the bleed or change its target cost +n blood or life (Suspension of
    /// Disbelief [CHI]; `Engine::card_surcharge`).
    BleedChangeCardsCost(u8),
    /// Unlock the minion the terms chose (`PlayCtx::chosen`: Funeral Wake).
    UnlockChosen,
    /// The target vampire is chosen by the ability's vampire this turn
    /// (`GameState::chosen_this_turn`, Lucinde, Alastor G7).
    ChooseTargetThisTurn,
    /// The actor becomes Black Hand, a trait kept through sect changes
    /// (Mateusz Kazimirski; LSJ 20070322).
    ActorBecomesBlackHand,
    /// Move up to n blood from the acting vampire to the new one, decided
    /// as it resolves (Third Tradition: Progeny; PIB 20150418).
    ActingBloodToNewUpTo(u8),
    /// Move n blood from the acting vampire to the new one, what it has
    /// (Brother in Arms).
    ActingBloodToNew(u8),
    /// n blood from the bank to the new vampire (Hatchling).
    BankBloodToNew(u8),
    /// Unlock rider: this card's vampire, ready, burns if its controller
    /// controls more ready vampires created by cards of this name than
    /// ready crypt vampires of the clan (Brother in Arms).
    BurnBodyIfExcessCreated { clan: &'static str },
    /// The acting minion and the terms' picks become this card's chosen,
    /// and unlock (Blessing of the Name).
    ChooseActorAndPicksUnlock,
    /// Unlock rider: the minions this card chose lock (Blessing of the
    /// Name).
    LockChosen,
    /// Put this card on the target card in play (Blood Tempering).
    PutOnTargetCard,
    /// Put this card on the card in play the action under way targets, a
    /// reaction's (Salt of Thoth).
    PutOnActionTargetCard,
    /// The prey burns `per` pool for each card of this name the player
    /// controls, then those burn (Harmony).
    PreyBurnsPoolPerNamed { name: &'static str, per: u8 },
    /// Pushed as an action card's action is declared: an action-scope layer
    /// holding for the whole action (The Ailing Spirit [obe], Cheat the
    /// Fates [tem]).
    DeclaredActionLayer(Modifier),
    /// Removed from the game with no infernal vampire controlled or after a
    /// successful action (Infernal Servitor; `Engine::settle_servitors`).
    RemovedAfterSuccessOrWithoutInfernal,
    /// The blocking minion burns n blood or life before block resolution,
    /// what it has; an ally's last life burns it (Power of One [obt]).
    BlockerBurnsBloodOrLife(u8),
    /// Vampires burn n blood to attempt to block this action, an ally
    /// attempting for free (Ni Dieu ni Maître [for]).
    VampireBlockToll(u8),
    /// Unlock the blocking minion (Horrific Countenance).
    UnlockBlocker,
    /// No more attempts to block this action (Horrific Countenance).
    Unblockable,
    /// No more action modifiers on this action (Approximation of Loyalty
    /// [PRE]).
    NoMoreModifiers,
    /// The burned vampire the terms chose, if still in the ash heap, removed
    /// from the game for half its capacity in pool (Redeem the Lost Soul).
    RedeemAshVampire,
    /// The ash heap vampire named as played (`PlayCtx::ash`), if still there
    /// burned from play, to the ready region with no blood (Blessed
    /// Resilience).
    AshVampireToReady,
    /// Each vampire of the player's gains the opposing ally's recruit cost
    /// in blood (Orgy of Blood).
    OrgyOfBlood,
    /// A frenzy on the opposing vampire this combat; with `damage`, 1
    /// unpreventable environmental damage each press step (Drawing Out the
    /// Beast).
    DrawOutBeast { damage: bool },
    /// As `AshCardToHandNamed`, the card named matching the filter, from a
    /// printed action or an action card (Drozodny, Gear Up [nec]).
    AshCardOfToHand(CardFilter),
    /// On success, a card of the filter its Methuselah may move from their
    /// ash heap to hand, picked then (Tye Cooper: "if that action is
    /// successful, you can move").
    AshCardToHandOnSuccess(CardFilter),
    /// While its bearer is ready, the equipment cannot be moved or stolen
    /// (Eye of Hazimel; `GameState::pinned`).
    PinnedWhileBearerReady,
    /// The equipment cannot be moved or stolen (Vial of Zapathasura's
    /// Vitae; `GameState::pinned`).
    PinnedAlways,
    /// Burned, the equipment sends its bearer to torpor (Vial of
    /// Zapathasura's Vitae).
    BurnedSendsBearerToTorpor,
    /// Burned, the equipment inflicts n unpreventable environmental damage
    /// on its bearer, if `who` (Eye of Hazimel; San Nicolás de los
    /// Servitas's Lasombra).
    BurnedDamagesBearer { n: u8, who: Bearer },
    /// After `PutInPlay`: the target Methuselah takes control of the card
    /// (Curse of Nitocris).
    TargetSeatTakesCard,
    /// Edge rider: the card's controller picks the Methuselah who takes
    /// control of it (Curse of Nitocris; `Interrupt::GiveCardTo`).
    ControllerGivesCard,
    /// The ability's user takes an action in another Methuselah's minion
    /// phase, as they end it (Madness Network's Malkavians; Enkil Cog's
    /// flow, rules-qa 49.6).
    ActorTakesAnyAction,
    /// Marker: any unlocked vampire of the clan may also attempt to block
    /// the action burning this card (Madness Network).
    ClanBlocksItsBurn(&'static str),
    /// After `PutInPlay`: the card becomes a non-unique copy of the acting
    /// vampire (clan, sect, capacity, Disciplines), locked, the actor's
    /// capacity 1 less for good first (Dual Form [PRO]; LSJ 20050116).
    DualFormCopy,
    /// After `PutOnActor`: the actor, its other cards and counters out of
    /// play, temporary control broken, this card staying (Descent into
    /// Darkness).
    DescendActor,
    /// The host back in play from out of play with its cards (unlocked),
    /// itself `unlocked` or locked, this card burned; with n blood first
    /// (Descent into Darkness).
    ReturnHost { unlocked: bool },
    /// The out-of-play host gains n blood (Descent into Darkness).
    OutOfPlayHostGainsBlood(u8),
    /// n pact counters on the acting minion; reaching its capacity or cost,
    /// they burn and it becomes infernal (Diabolic Lure).
    PactCountersOnActing(u8),
    /// With `PutOnTarget`: the target is considered the acting vampire's
    /// clan and sect while the card is on it (Derange).
    DerangeTarget,
    /// Take control of the target minion until the controller's next
    /// unlock phase begins (Malkavian Dementia; `takes_control`).
    TakeControlOfTargetUntilUnlock,
    /// Take control of the target minion until the end of the turn (The
    /// Ailing Spirit [OBE]; `takes_control`).
    TakeControlOfTargetUntilEndOfTurn,
    /// The actor may bleed once more this turn past the cap (Taking the
    /// Skin: Minion; rules-qa 1.4).
    MayBleedAgainThisTurn,
    /// The ally is immune to non-aggravated damage: none lands,
    /// unpreventable or outside combat too (Tye Cooper; LSJ 20010627).
    ImmuneNonAggravated,
    /// Gain n pool after resolution if successful, a fizzled action
    /// successful (I am Legion [DAI][OBF]).
    PoolIfSuccessful(u8),
    /// After resolution, its player draws 1 card if the action's referendum
    /// passed (Deadly Secrets [OBF]).
    DrawIfReferendumPasses,
    /// The other cards so labeled on the target minion burn, once this one
    /// is put on it (Condemnation: Mute).
    BurnOthersLabeledOnTarget(crate::library::Label),
    /// The block attempt fails, and the blocker's Methuselah cannot attempt
    /// to block this action again (Crocodile's Tongue).
    AttemptFailsBarSeat,
    /// The blocking minion can burn n blood or life to cancel this card as
    /// it is played (Crocodile's Tongue).
    CancelableForBlockerBlood(u8),
    /// ±n hand size until the next unlock phase (Juliet Parr, Luc, Thucimia).
    HandSizeUntilUnlock(i8),
    /// The actor gets the bonus until the expiry, its controller's unlock
    /// phase for `UnlockPhase` (Dive into Madness [dem], Gear Up).
    ActorLasting(Lasting, crate::state::Expiry),
    /// As `ActorLasting`, on the target minion (In Memory of the Two
    /// Lands: a mummy's strength).
    TargetLasting(Lasting, crate::state::Expiry),
    /// All vampires +n stealth on hunts until the next unlock phase (Sunset
    /// Strip, Hollywood).
    HuntStealthUntilUnlock(u8),
    /// The player draws a crypt card, revealed: n blood from the bank on it
    /// if it is Black Hand (Recruitment Exercise).
    DrawCryptBloodIfBlackHand(u8),
    /// The target vampire becomes Black Hand (Gerald FitzGerald).
    TargetBecomesBlackHand,
    /// A Laibon draws a crypt card; else, of these clans, becomes Laibon and
    /// unlocks (Mozambique Allure).
    LaibonOrCryptDraw(&'static [&'static str]),
    /// The target vampire gets a disease counter, one at most (Vampiric
    /// Disease).
    DiseaseTarget,
    /// On success, the uncontrolled vampire named at declaration is removed
    /// from the game and the target gets n blood; either gone, nothing
    /// (Malgorzata).
    RemoveUncontrolledForBlood(u8),
    /// On success, the card granting the action moves to the target
    /// vampire (Society of Leopold).
    MoveSourceToTarget,
    /// On success, the card granting the action moves to the acting
    /// vampire (Houngan).
    MoveSourceToActor,
    /// The target card's own "do not replace until" ends: its controller
    /// replaces it now if it waits still (Black Hand Ritual).
    EndTargetCardHold,
    /// On success, the target card is burned.
    BurnTargetCard,
    /// Steal up to n blood from the target, the amount chosen at resolution
    /// (François Villon G2; rules-qa 62.4; `Interrupt::StealUpTo`).
    StealBloodUpTo(u8),
    /// On success, move up to n blood from the target to the acting vampire
    /// (rulebook "Target"), the excess over capacity draining off.
    StealBloodFromTarget(u8),
    /// The vampire does not unlock as normal during its next unlock phase.
    SkipNextUnlock,
    /// Exchange a hand card for a library card of the filter in the ash
    /// heap, both named as announced (Lenelle, Clio's Kiss [tem]; LSJ
    /// 20000222), on success if both still there.
    ExchangeHandForAsh(CardFilter),
    /// On success, equip the first equipment found from the top, of
    /// `label` if any (Vast Wealth; Repo Man: a vehicle), on the actor or,
    /// `on_any_own`, on any ready minion of its controller's meeting it
    /// (`MinionPurpose::EquipFoundOn`): one that cannot be placed or paid
    /// in blood burned free (TOM 19950407); a pool cost that ousts paid
    /// (RTR 19941109).
    EquipFirstFound {
        label: Option<crate::library::Label>,
        on_any_own: bool,
    },
    /// On success, the card at this index on this card equips the actor as
    /// played, requirements and cost as normal; unmet, it stays (Delivery
    /// Truck, Aaron Fletcher).
    EquipStored(u8),
    /// Each Methuselah from its player, clockwise, rearranges the
    /// equipment on their ready minions, all chosen then moved (Nod; ANK
    /// 20190617-1).
    RearrangeEquipment,
    /// The recruiting minion unlocks at the end of the turn if the recruit
    /// succeeds (Repo Man).
    RecruiterUnlocksAtEndOfTurn,
    /// Move the top n library cards onto this card, out of play, as many as
    /// there are (Shilmulo Tarot; rules-qa 11.2).
    StoreTopCards(u8),
    /// Search up to n cards matching `filter`, from the zones `from` names
    /// (the library shuffled after), onto this card, then contest (spec
    /// §1.13.2); none, burned (rules-qa 11.3). Black Market Cache once
    /// replaced (rules-qa 12.4, `resolve_play`); Mokolé Blood as equipped,
    /// before its contest (`put_equipment`; ANK 20221028); Inceptor.
    SearchStore {
        n: u8,
        filter: CardFilter,
        from: StoreFrom,
    },
    /// Draw-alternative rider: burn this card as its last card is drawn
    /// (Black Market Cache).
    BurnSelfWithoutStored,
    /// Draw up to X without discarding, then bottom as many from the hand, X
    /// capped by the library (Heart of Nizchetus; rules-qa 9.5, 11.1).
    DrawThenBottom,
    // Referendum effects (`referendum`).
    /// The political action card's referendum (with `DeclareAction`).
    CallReferendum(&'static ReferendumDef),
    /// The actor gets +n votes in this referendum, on the side of its votes
    /// already cast.
    AddVotes(u8),
    /// Each vampire of the user's the grant names gets its votes in this
    /// referendum (Elysium: The Palace of Versailles, Power Structure).
    GrantVotes(VoteGrant),
    /// As `GrantVotes`, to every Methuselah's vampires the grant names (The
    /// Eldest Are Kholo: no "you control", rules-qa 69.2).
    GrantVotesAll(VoteGrant),
    /// The next referendum a vampire of the user's calls this turn passes
    /// automatically (Cryptic Rider).
    NextReferendumPasses,
    /// Unlock, search for the base version and merge with it (Legacy;
    /// `Interrupt::BaseSearch`).
    MergeWithBase,
    /// Lock the target vampire and merge it from its controller's crypt
    /// only: with its advanced version, or with its base if advanced (Gift
    /// of Experience).
    LockTargetMergeFromCrypt,
    /// Pool lost to the passed referendum is lost by the acting vampire's
    /// controller too (Poison Pill).
    PoisonPill,
    /// The user's own votes, cast at once on one side, a vote source of
    /// their own like the Edge (Ventrue Headquarters).
    MethuselahVotes { n: u8, favor: bool },
    /// As `AddVotes`, +1 per ready vampire of this sect the player controls,
    /// counted as it resolves (Aisha az-Zahra).
    AddVotesPerReadySect(Sect),
    /// The target vampire abstains: its cast votes and ballots are
    /// canceled and it casts no more; `lock` locks it, `burn` burns blood.
    Abstain { lock: bool, burn: u8 },
    /// The actor gets +n votes against the referendum (and votes against).
    AddVotesAgainst(u8),
    /// Methuselahs casting votes or ballots against burn n pool once the
    /// results are tallied (Scorn of Adonis; once per Scorn per Methuselah).
    TallyPenaltyAgainst(u8),
    /// Every other Methuselah casting votes or ballots in favor and none
    /// against gains n pool once the results are tallied (Bribes; one per
    /// Bribes per Methuselah).
    TallyBonusForOthers(u8),
    /// Around the table from the player, each Methuselah may burn blood one
    /// at a time from a ready vampire of capacity above `min` for `votes`
    /// each, `extra` more above `more`, until all pass (Mob Rule;
    /// `Interrupt::BloodForVotes`).
    BloodForVotesRound {
        min: u8,
        more: u8,
        votes: u8,
        extra: u8,
    },
    /// The card's effect stays in play on the actor for this referendum,
    /// its abilities the grant, its chosen vampire the target if any;
    /// burned as the referendum ends (Rant!, Emissary).
    GrantForReferendum,
    /// The actor takes n unpreventable damage if this referendum fails
    /// (Rant!).
    ActorDamagedIfReferendumFails(u8),
    /// The target gets n votes in this referendum (Emissary).
    TargetGainsVotes(u8),
    /// The card's chosen vampire's votes and ballots in this referendum
    /// canceled, none more cast (Emissary's older Camarilla vampire).
    CancelChosenVotes,
    /// The control change about to happen to the target does not
    /// (`crate::control`).
    StopControlChange,
    /// Put the X (+ `more`) younger vampires named as played
    /// (`Terms::CommandPicks`) in play, `blood` each from the bank over
    /// their own, no unique one already in play (two copies neither, LSJ
    /// 20040722); they must bleed, then go to the bottom of the crypt
    /// (Chain of Command; `crate::state::Command`).
    CommandUncontrolled { more: u8, blood: u8 },
    /// The target ally's burn in combat does not happen (Left for Dead;
    /// `crate::control`).
    SaveFromCombatBurn,
    /// The target ally with no life gets n from the blood bank, not above
    /// its starting life if `to_start` (Left for Dead, Heaven's Gate).
    TargetLifeIfNone { n: u8, to_start: bool },
    /// The card's host is burned (Left for Dead's ally entering combat).
    BurnHostMinion,
    /// The vampire a passed blood hunt is about to burn is not burned
    /// (`crate::control`; Redline); `cancels`: the blood hunt is canceled,
    /// its "fails or is canceled" riders applying (Dogs of War; rules-qa
    /// 116.87).
    SaveFromHuntBurn { cancels: bool },
    /// If this referendum passes, the card goes from the ash heap onto the
    /// calling vampire with n counters (Aura of Invincibility).
    PutOnCallingIfPasses(u8),
    /// Non-Camarilla vampires cannot cast votes or ballots (Closed Session).
    BarNonCamarillaVotes,
    /// Minions with any corruption counters cannot cast votes or ballots in
    /// this referendum, read live (Velvet Tongue [SER]).
    BarCorruptedVotes,
    /// Put 1 of the player's corruption counters on the target minion, no
    /// steal offered (Velvet Tongue [ser]; ANK 20200925).
    CorruptTarget,
    /// As `CorruptTarget`, a Shared effect for a play or an ability (O
    /// Grande Arquiteto); `CorruptTarget` is the referendum's (Vote).
    CorruptTargetMinion,
    /// Cancel the referendum: no tally, the card back to its owner's hand.
    /// `unlock_acting`: unlock the actor; `forbid_repeat`: no same political
    /// action by the acting Methuselah's minions this turn.
    CancelReferendum {
        unlock_acting: bool,
        forbid_repeat: bool,
    },
    /// After a passed referendum: the actor gains 1 blood per vote of the
    /// margin, X of them to the player's pool instead (Voter Captivation).
    GainBloodPerMargin,
    /// Distribute the margin's blood among the ready vampires of the clan (1
    /// each) and the pool (capped), chosen as it resolves, the pool first;
    /// what finds no room is lost (Amici Noctis).
    DistributeMargin {
        clan: &'static str,
        pool: u8,
        titled_pool: u8,
    },
    /// Reduce the current bleed by n (never below 0).
    ReduceBleed(u8),
    /// On another Methuselah's minion, the card stays its player's (Puppet
    /// Master [DOM]; read by `GameState::card_controller`).
    StillYours,
    /// Unlock the host and give the card's controller control of it until
    /// the end of their turn (Puppet Master [DOM]).
    TakeControlOfHost,
    /// This mode is a frenzy card (Deep Song), a marker read by Meditative
    /// Grove, Tranquility Shield.
    Frenzy,
    /// With `EnterCombatWithTarget`: the target locks as combat begins and
    /// is the acting minion in it (Deep Song [ANI]).
    TargetActsInCombat,
    /// What the acting minion gets in the combat the card action's
    /// resolution begins (Fleetness [CEL]).
    InResultingCombat(BlockRider),
    /// Look at the target Methuselah's hand and discard one; they replace it
    /// unseen (Revelations [aus]; LSJ 20100119).
    DiscardFromTargetHand,
    /// Steal n pool from the target Methuselah (Line Brawl [cel]).
    StealPoolFromTarget(u8),
    /// The controller of the target card burns n pool (Rewilding).
    TargetControllerBurnsPool(u8),
    /// The acting minion's controller burns n pool (Burnt Offerings
    /// [AUS], Diabolic Lure [DAI]).
    ActingControllerBurnsPool(u8),
    /// The opposing combatant's controller burns n pool (Hell-for-Leather
    /// [obt]).
    OpposingControllerBurnsPool(u8),
    /// The target Methuselah discards n cards of their choice (Shroud of
    /// Decay [obl]).
    TargetMethuselahDiscards(u8),
    /// Remove `remove` cards of the prey's ash heap, chosen as it resolves
    /// (LSJ 20090710), to burn `pool` of their pool (Shroud of Decay [OBL]).
    RemovePreyAshToBurnPool { remove: u8, pool: u8 },
    /// Cost: remove n cards of the user's ash heap, picked one at a time on
    /// use (Marchesa Liliana; `Interrupt::RemoveFromAsh`).
    RemoveOwnAshCards(u8),
    /// The action's card goes to the player's library, shuffled, instead of
    /// their ash heap as the action ends (Epikasta Rigatos: "from your ash
    /// heap … after resolution").
    ActionCardToLibraryShuffled,
    /// Vampires of this sect cast no votes or ballots in the referendum the
    /// political action calls (Bruce de Guy).
    BarSectVotesInReferendum(crate::crypt::Sect),
    /// The ability's count X of cards moved from hand to the bottom of the
    /// library, one at a time (Nehemiah; `Interrupt::Bottom`).
    HandToBottomX,
    /// The top card of the player's crypt removed from the game (Paul
    /// Cordwood's cost).
    RemoveCryptTop,
    /// The action's card, if any, back to its player's hand as the action
    /// ends, discarded down after (Tangle Atropos' Hand [tem]).
    ActionCardToHand,
    /// The acting vampire's next action this turn gets +n stealth (Tangle
    /// Atropos' Hand [TEM]; `Minion::next_action_stealth`).
    StealthOnNextAction(u8),
    /// The host vampire gets superior in the Discipline chosen for the
    /// card until its controller's next master phase, even if the card goes
    /// (Camarilla Vitae Slave; LSJ 19970224, rules-qa 76.24).
    HostSuperiorChosenUntilMaster,
    /// Unlock the host of this card in play, not under "cannot unlock"
    /// (Rutor's Hand).
    UnlockHost,
    /// Lock the card this play put in play (Rutor's Hand).
    LockPlayedCard,
    /// The acting minion takes `damage` unpreventable environmental
    /// aggravated damage; with `avoid_for` > 0 it can burn that much blood
    /// to be immune instead (Rutor's Hand [THA]).
    ActorTakesAggravated { damage: u8, avoid_for: u8 },
    /// Prevent all the damage pending from the opposing strike on the
    /// player's minion (Touch of Valeren [COMBAT]).
    PreventStrikeDamage,
    /// Prevent up to `n` of the pending damage from the opposing strike,
    /// aggravated too when `aggravated`, never other damage (Lodin, Rego
    /// Motum; Opikun's non-aggravated). A strike's damage is of one kind, so
    /// no split is asked (rules-qa 4.2).
    PreventStrike { n: u8, aggravated: bool },
    /// This printed action is ability n's on another kind of target: one
    /// action for NRA (Aniel).
    SameActionAs(u8),
    /// The target minion loses 1 corruption counter, whose chosen as the
    /// action resolves (Aniel).
    BurnCorruptionFromTarget,
    /// Once this action, burn 1 corruption counter from a blocker to fail
    /// its attempt and bar it (Enchanting Gaze [PRE][PRO];
    /// `Choice::BurnCorruptionToFail`).
    FailBlockForCorruption,
    /// On a successful bleed, burn n corruption counters from a target's
    /// minion to unlock (Revelation of the Serpent [PRE][PRO];
    /// `Choice::BurnCorruptionToUnlock`).
    UnlockForCorruption(u8),
    /// A bleed action card's effects if the bleed is successful (for 1 or
    /// more), applied after the pool is burned.
    IfBleedSuccessful(&'static [Effect]),
    /// Lock a minion of the target Methuselah's, chosen as it resolves
    /// (Break the Bonds [obf]; ANK 20240706).
    LockMinionOfTarget,
    /// 1 corruption counter on a minion of the target Methuselah's, chosen
    /// as it resolves (The Platinum Protocol [pro]; ANK 20240706).
    CorruptMinionOfTarget,
    /// Put this card on the minion playing it (Heart of the City).
    PutOnActor,
    /// As `PutOnActor`, remembering the Methuselahs the action is directed
    /// at (`CardInPlay::against`; Spying Mission [OBF], Shadow Cast [OBL]).
    PutOnActorRemembering,
    /// The active Methuselah chooses a ready vampire they control, which
    /// takes n unpreventable damage (Becoming of Ennoia: each Methuselah's
    /// unlock phase).
    ActiveChoosesVampireDamaged(u8),
    /// Compare the capacities of the tops of the actor's controller's and
    /// the blocker's controller's crypts, shuffle both: the actor's
    /// younger, it takes 1 unpreventable damage; else the block's combat is
    /// canceled and this card goes on the actor, remembering the blocker's
    /// controller (`CardInPlay::against`; Bear-Baiting).
    CompareCryptTopsWithBlocker { damage: u8 },
    /// What the actor gets in the combat its block (or its action's block)
    /// begins, for each such block this action (LSJ 20010813, 20010814-2).
    IfBlocks(BlockRider),
    /// As `IfBlocks`, for the minion attempting to block, from a card that
    /// is not its own (Destilaria Estrela da Paraíba).
    IfAttemptingBlocks(BlockRider),
    /// A block made, the rider for both combatants of its combat (Bar
    /// Último Trago).
    BlockRiderBoth(BlockRider),
    /// With a card-effect strike: landing, it stuns the opposing minion
    /// (Father Anthony).
    StunOpponentOnHit,
    /// As the round ends, at close range, its vampire having inflicted more
    /// damage this round, the card goes on the opposing minion (Chave de
    /// Braço [POT]).
    PutOnOpponentAtRoundEndIfMore,
    /// The actor burns n blood as an effect, not a cost, in an action, a
    /// combat or neither (Second Tradition: Domain, Rolling with the Punches
    /// [FOR]; ANK 20210226); an ability's user, not its host (Feo Ramos).
    BurnActorBlood(u8),
    /// The target minion unlocks, attempts to block with +n intercept for
    /// the rest of the action (Organized Resistance).
    TargetAttemptsBlock(u8),
    /// This action, the minion can burn 1 blood for +1 intercept, once (Eyes
    /// of the Wild; `Choice::BurnBloodForIntercept`; rules-qa 79.1).
    BurnForInterceptThisAction,
    /// Lock the minion after resolution if it did not block (Eyes of the
    /// Wild).
    LockIfNoBlock,
    /// A fixed -X stealth, X the stealth as played (RTR 20030519), nothing
    /// at 0 or less (LSJ 20021211); the actor can still raise it.
    ReduceStealthToZero,
    /// The current block attempt fails; that minion cannot attempt to
    /// block this action again (Forced Confessional [DOM]).
    AttemptFails,
    /// As `AttemptFails`, only if the minion attempting meets `requires`;
    /// with no attempt, nothing (Heart's Desire: an ally or younger one).
    AttemptFailsIf(&'static [Requirement]),
    /// The actor can prevent n damage in each combat of this action, in
    /// any of its rounds (Divine Image; `Side::combat_prevents`).
    PreventEachCombatThisAction(u8),
    /// The acting minion cannot perform actions again this turn
    /// (`Minion::recruited`; Mirror's Visage).
    ActingCannotActThisTurn,
    /// The action equipping from hand successful, this card goes from the
    /// ash heap onto the weapon (Forger's Hammer; Ghouled's precedent).
    PutOnEquippedIfSuccessful,
    /// After resolution, unblocked, the player may move the action card
    /// (`any_played`: a card played during this action) from their ash
    /// heap to their library's top, once (Shroudsight).
    AshToLibraryTopAfterResolution { any_played: bool },
    /// Each minion allocated points (`PlayCtx::points`) gets n intercept
    /// per point for the rest of the action (Will-o'-the-Wisp [chi]).
    PointsInterceptThisAction(i8),
    /// The minions picked cannot block or play reaction cards this action
    /// (Will-o'-the-Wisp [CHI]).
    PicksCannotBlockOrReact,
    /// This action, minions without the Discipline burn 1 blood to attempt
    /// to block, allies cannot (Where the Veil Thins [OBL], Tenebrous Form
    /// [OBT]): each copy its own (rules-qa 69.12); pay or resign (LSJ
    /// 20031121-2).
    VeilThins(&'static str),
    /// Minions who attempt to block this action and fail become locked
    /// before action resolution (Faceless Night [OBF]).
    LockFailedBlockers,
    /// The canceled master's Methuselah gets +1 master phase action, at
    /// their next master phase for an out-of-turn master (Wash); not a
    /// trifle's bonus (ANK 20170124).
    CanceledGetsMasterAction,
    /// The blocking minion's controller can burn n pool to cancel this card
    /// as played (True Love's Face [OBF][PRE]; `Choice::PayToCancel`).
    CancelableForPool(u8),
    /// Any Methuselah can burn n pool to cancel this card as it is played,
    /// its cost then not paid (Personal Involvement).
    CancelableForPoolByAny(u8),
    /// The player's prey burns n pool if richer than the player after the
    /// card's cost (Personal Involvement).
    PreyBurnsPoolIfRicher(u8),
    /// The actor attempts to block the action, keeping an attempt already
    /// under way (ANK 20181122-2).
    AttemptBlock,
    /// The actor, if an ally, does not unlock as normal during its next
    /// unlock phase (On the Qui Vive).
    AllySkipsNextUnlock,
    /// The target minion wakes for the rest of the action (Shadow
    /// Sentinel [OBL]).
    WakeTarget,
    /// +X bleed for the current bleed, X the play's (Monkey Wrench);
    /// `limited` binds the rulebook cap.
    BleedModX { limited: bool },
    /// `then` (a bleed or intercept bonus this action) counts while
    /// `requires` holds of `on`, read live (Aire of Elation, Protection
    /// Racket; ANK 20190416).
    If {
        on: On,
        requires: &'static [Requirement],
        then: &'static Effect,
    },
    /// Allies and vampires younger than the actor get this intercept
    /// modifier for the rest of the action, its age read live (Perfect
    /// Paragon [PRE], Zapaderin).
    YoungerIntercept(i8),
    /// n bank blood on each of the player's uncontrolled vampires meeting
    /// the filter, read against the acting vampire (Little Mountain
    /// Cemetery: younger Samedi).
    BloodToOwnUncontrolled {
        filter: &'static [Requirement],
        n: u8,
    },
    /// No Edge: the player gets it; with it, they may burn it to gain n
    /// pool (Off Kilter; `Interrupt::MayBurnEdgeForPool`).
    GainEdgeOrBurnItForPool(u8),
    /// The minion the target card is on locks (Threading the Path of
    /// Orpheus), before the card burns.
    LockTargetCardHost,
    /// In this diablerie's blood hunt only vampires of these clans cast
    /// votes or ballots in favor (Warding the Beast [VAL]).
    BloodHuntFavorOnlyClans(&'static [&'static str]),
    /// The target and the second pick (`Terms::OptionalSecondTarget`) still
    /// in torpor leave it, no blood paid (Lord of Serenity [for]; ANK
    /// 20181017).
    TargetsLeaveTorpor,
    /// As `AshCardOfToHand`, the card named at declaration to the top of
    /// the library (Scarlet Lore [nec]; LSJ 20010627).
    AshCardOfToLibraryTop(CardFilter),
    /// Search the library for a card of the filter, revealed, the library
    /// shuffled, the card on top (Scarlet Lore [myt]).
    SearchLibraryToTop(CardFilter),
    /// `copies` copies of this card on its host: they burn, and each other
    /// Methuselah with no shattered counter gets one (`Seat::shattered`,
    /// `burn` pool each unlock phase; Shatter the Gate).
    ShatterAtCopies { copies: u8, burn: u8 },
    /// Discard a card of this name from hand as the action resolves, the
    /// action fizzling with none (Shattering Crescendo [mel]; rules-qa 59.1).
    DiscardNamedFromHand(&'static str),
    /// n unpreventable damage on the target and on the second pick
    /// (Shattering Crescendo [mel]).
    DamageTargets(u8),
    /// The ash heap ally named as played (`Terms::AnyAshBurnedAlly`) to the
    /// player's ready region with this card on it, its starting life plus
    /// `extra`, put in play as Split the Veil's (Pressing Flesh; LSJ
    /// 20100204).
    RaiseAshAllyWithThis { extra: u8 },
    /// The card named with the strike moves to the striker as the strike
    /// lands, if still on the opposing minion (Absorb the Mind [MYT]).
    StealTargetCardOnHit,
    /// The strike's damage is reduced to zero, still a hand strike
    /// (Autonomic Mastery [DOM]).
    StrikeDamageZero,
    /// The minion whose card this cancels locks (Evil Eye [MAL]).
    LockCanceledActor,
    /// The opposing minion whose strike card this cancels gets no strike
    /// this exchange (Evil Eye [mal]).
    OpposingGetsNoStrike,
    /// X additional strikes (limited), hand strikes only, now and after
    /// each later round's normal pair (Fractura [str]).
    AdditionalHandStrikesEachRoundX,
    /// Put this card in play; 1 blood or life of the opposing minion moves
    /// onto it in each round's normal strike resolution, half of it rounded
    /// up to the actor as the combat ends (Darkness Within).
    DrainToCardEachRound,
    /// The target card moves to the actor: a move, no requirement nor cost
    /// (Clockwerx).
    TargetCardToActor,
    /// n unpreventable environmental damage to the opposing minion in each
    /// round's normal strike resolution at close range, this combat
    /// (Blissful Agony [val]).
    ResolutionDamageEachRoundIfClose(u8),
    /// The combat ending by this strike undodged, the opposing vampire
    /// enters combat with the target minion, going first (Blissful Agony
    /// [VAL]; `CombatCtx::redirect`).
    OpponentEntersCombatWithTarget,
    /// The striker burned by this strike's damage resolution: its
    /// controller gains n pool (Eye of Unforgiving Heaven).
    PoolIfStrikerBurned(u8),
    /// This strike's damage is unpreventable, aggravated or not (Hexe
    /// [STR]).
    UnpreventableStrikeDamage,
    /// Once this round, the vampire may burn n blood for a press only usable
    /// to continue (Lead Fist [vis]; an effect, ANK 20210226).
    ContinuePressForBloodThisRound(u8),
    /// Until the combat ends, the vampire may burn n blood to unlock (Loving
    /// Agony [VAL]; ANK 20180618, RTR 20020501).
    UnlockForBloodThisCombat(u8),
    /// The retainers on the opposing minion lose their text this combat
    /// (Olid Loa; `GameState::retainers_silenced`).
    OpposingRetainersLoseTextThisCombat,
    /// The opposing minion cannot maneuver to close range nor press to
    /// continue this combat, not a frenzy effect (Olid Loa).
    OpposingNoCloseNorContinue,
    /// As `AggravatedAsNormal`, for the rest of the combat (Penitent
    /// Resilience [for][obe]).
    AggravatedAsNormalThisCombat,
    /// Cards of this name have no effect on the vampire this round, or this
    /// combat (Penitent Resilience: Flash Grenade).
    NamedCardNoEffect { name: &'static str, combat: bool },
    /// Landing, the opposing minion strikes no more this round, its
    /// additional strikes and a strike held by first strike included (Pounce;
    /// LSJ 19970814-2, LSJ 20011214).
    OpposingNoStrikeRestOfRound,
    /// Dodged, the striker takes n environmental damage in this resolution
    /// and the opposing minion gets an optional press this round (Pounce;
    /// LSJ 19970801, TOM 19960521).
    IfDodgedSelfDamageAndOpposingPress(u8),
    /// The target melee weapon's strikes by the actor deal +n damage for the
    /// rest of the combat, aggravated if `aggravated` (Sword of the
    /// Righteous; none on a strike dealing none, RTR 19960221).
    WeaponDamageThisCombat { n: u8, aggravated: bool },
    /// The action fails and the acting minion enters combat with the actor
    /// as the impulse window closes, the action going on until it ends
    /// (Ensconced; LSJ 20070217, 20070214-2; Champion's `fail_into_combat`).
    FailsIntoCombatWithActor,
    /// Lock the minion the actor is about to fight (the blocker, the rush's
    /// target or Psyche!'s opponent), or the acting minion when the actor is
    /// that one; a locked blocker stays locked as the action ends (Gift of
    /// Sleep [obe]).
    LockFoe,
    /// Equipment and conviction cards grant no intercept this action, any
    /// they grant lost (Din of the Damned).
    NoGearIntercept,
    /// Reaction modes and power reactions granting intercept this action
    /// cost n more blood or life (Din of the Damned; `grants_intercept`).
    InterceptReactionToll(u8),
    /// The chosen minion may play this action's action card from its
    /// player's ash heap as if from hand, as that player's next action (Hay
    /// Ride; `Seat::next_from_ash`; LSJ 20081126).
    NextActionFromAsh,
    /// This mode costs n fewer blood, before other reductions (Hay Ride
    /// [SAN]).
    CostsLessBlood(u8),
    /// The player burns n pool, an effect (Psalm of the Damned [pre]).
    BurnOwnPool(u8),
    /// The chosen minion plays no reaction cards nor [REACTION] powers this
    /// action (Psalm of the Damned [mal]; `TargetNoReactions` bars cards only,
    /// advanced rules §1.5.1).
    TargetNoReactionsOrPowers,
    /// The actor unlocks at the end of the action if it blocked it and is
    /// still ready (Strix [str]).
    UnlockAtEndIfBlocks,
    /// The bleed burns no pool, still successful: its Edge and successful
    /// bleed effects stand (Strix [STR]; ANK 20200221).
    BleedBurnsNoPool,
    /// The actor enters combat with the acting minion as the action resolves,
    /// after-resolution effects waiting for the combat (Strix [STR]; ANK
    /// 20200221, advanced rules §3.4.2).
    FightActingAtResolution,
    /// The minion commits its initial strike to this card's ability n, as a
    /// maneuver does (Tinglestripe [MYT]'s 1R strike).
    CommitStrikeOf(u8),
    /// n aggravated damage to the target minion out of combat (Jar of Skin
    /// Eaters).
    AggravatedDamageTarget(u8),
    /// Move n blood from the actor onto this card as counters, as much as it
    /// has (Jar of Skin Eaters' Gargoyle).
    ActorBloodToSourceCard(u8),
    /// The host is removed from the game (Journal of Hrorsh); a vampire's
    /// own ability, the vampire (Philippe de Marseilles).
    RemoveHostFromGame,
    /// The ally this card is leaves the game once no counter is left on it
    /// (Reanimated Corpse).
    RemoveSelfWithoutCounters,
    /// The ally enters play with X + n counters, X its cost as recruited, 0
    /// put in play otherwise; none, it leaves the game at once (Reanimated
    /// Corpse; LSJ 20100204, LSJ 20071015).
    EntryCountersXPlus(u8),
    /// After its strike resolves, the weapon is out of play until the action
    /// ends, or the combat without one (Dagger).
    OutOfPlayUntilActionEnd,
    /// The weapon burns if any damage of its strike is prevented (Dagger).
    BurnIfDamagePrevented,
    /// Equipped from hand: another copy of it from the hand or ash heap may
    /// be put on the minion too (Dagger; LSJ 20100421).
    MaySecondCopyFromHandOrAsh,
    /// Draw 0 up to n cards, the number picked as it resolves before the
    /// draw (`Interrupt::DrawUpTo`; rules-qa 130.2, 11.1), then discard down
    /// (La Viuda Blanca).
    DrawUpToThenDiscardDown(u8),
    /// As the vampire enters play, a location its controller controls not
    /// bound to another present vampire of its name is bound to it
    /// (`Interrupt::BindLocation`); none, it is removed from the game (LSJ
    /// 20091216); removed once its controller no longer controls that
    /// location (Grotesque; `Engine::settle_printed_burns`).
    BindLocationOnEntry,
    /// The first aim card of the user's library from the top is played as
    /// if from hand on the chosen strike, the library shuffled (Mikael
    /// Birkholm; LSJ 20100511).
    PlayFirstLibraryAim,
    /// Every boon in play burned, any Methuselah's (Blood Trade).
    BurnAllBoons,
    /// Printed blocked rider: n environmental damage on the acting vampire
    /// before range in the first round of the block's combat, preventable
    /// (Portia; ANK 20170930).
    EnvironmentalDamageBeforeRange(u8),
    /// Unlock rider: the active Methuselah burns n pool; its controller's
    /// counts on the card's tally, burned at `total` (First Tradition: The
    /// Masquerade; LSJ 20031011).
    BurnPoolTowardBurnSelf { n: u8, total: u8 },
    /// The rest of this turn, the player's vampires' actions (or every
    /// minion's) are at +1 stealth (Psychic Veil; `TimedStat`).
    ActionStealthThisTurn { vampires_only: bool },
    /// The target card's host, if still present, takes n damage out of
    /// combat; read before the card burns (Brick Laying [POT]).
    DamageTargetCardHost(u8),
    /// Look at the top `look` cards of the library, up to `take` of them to
    /// hand, then shuffle (Scrounging; `Interrupt::LookedToHand`).
    LookTopTakeToHand { look: u8, take: u8 },
    /// The card entered play remembers the prey's ash heap card the action
    /// named (Victim of Habit; `CardInPlay::named`).
    RememberAshNamed,
    /// `copies` copies of the card's named card removed from its
    /// controller's prey's ash heap, as many as there are; all of them, the
    /// prey burns `pool` (Victim of Habit; LSJ 20050408-2, ANK 20230103).
    RemoveNamedFromPreyAsh { copies: u8, pool: u8 },
    /// Every conviction card on the actor burned (Leech).
    BurnActorConvictions,
    /// Up to n master Discipline cards from hand put on the vampire this
    /// card became, replaced (The Becoming; `Interrupt::MastersFromHand`).
    MastersFromHandOntoNew(u8),
    /// The host heals 1 aggravated damage pending on it in combat for n
    /// blood, times a weapon's mending cost (Repair the Undead Flesh; LSJ
    /// 20031219, LSJ 20100527).
    HealAggravatedForBlood(u8),
    /// The acting vampire recruits an ally searched from the library, its
    /// requirements and cost as normal (The Summoning [PRE]); a recruit
    /// action (TOM 19960130).
    SearchRecruit,
    /// Gain `then` pool with `at_most` pool or less, read as it resolves,
    /// else `otherwise` (King's Rising).
    GainPoolByOwnPool {
        at_most: u8,
        then: u8,
        otherwise: u8,
    },
    /// The player's prey may take the Edge if no Methuselah has it
    /// (Instability; `Interrupt::MayTakeEdge`).
    PreyMayTakeFreeEdge,
    /// Each round of the block's combat this action is at close range, the
    /// determine range step skipped (Storm Sewers; PIB 20120214).
    CloseEachRoundIfBlocked,
    /// This action, the target's controller may burn 1 pool once for +1
    /// intercept on it (Special Report; `Choice::BurnPool`).
    PoolForInterceptThisAction,
    /// The target card in play is marked by this card for the turn
    /// (Zoning Board; `GameState::marked_cards`).
    MarkTargetCardThisTurn,
    /// Marker: in its controller's influence phase, its host is removed
    /// from the game, its blood to an older vampire of their uncontrolled
    /// region, else lost (Social Ladder; LSJ 20041015).
    HostOutBloodToOlderUncontrolled,
    /// Discard phase rider: this card burns, then its controller may burn
    /// a vampire in torpor, or every one by locking a ready werewolf ally
    /// of theirs or discarding a copy (White Nights Massacre;
    /// `Interrupt::TorporMassacre`).
    TorporMassacre,
    /// Rider: the controller of the minion in combat with the host, or of
    /// its diablerist, takes counters from this card to their pool: up to
    /// n, their choice, or all (Bounty; `Interrupt::TakeCountersUpTo`).
    CountersToVanquisher { up_to: Option<u8> },
    /// Each other Methuselah secretly holds 1 to n; the player guesses each:
    /// right, they take that much from that Methuselah's pool; wrong, that
    /// Methuselah gains it from the bank (Malkavian Prank;
    /// `Interrupt::GuessNumber`).
    GuessSecretNumbers(u8),
    /// Every Methuselah bids pool, open and ascending from the player, for
    /// control of the target vampire: the bid goes to its controller, who
    /// may bid twice their pool and, winning, pays half rounded up to the
    /// bank (Hostile Takeover; LSJ 19990104, LSJ 19990825; `Interrupt::Bid`).
    AuctionControlOfTarget,
    /// The target card in play goes to its owner's library, shuffled; its
    /// controller gains its printed pool cost (Zoning Board).
    TargetCardToOwnersLibraryForCost,
    /// The host goes to its controller's uncontrolled region as banished,
    /// its blood as counters, its cards kept (Count Zaroff).
    HostToUncontrolled,
    /// The user takes control of the host for good (Alex Wilkins).
    StealHost,
    /// Rider: the vampire that just hunted successfully is marked for the
    /// host, this turn (The Ankou; `GameState::hunt_marks`).
    MarkHunterForHost,
    /// The opposing minion's melee weapon whose strike damage is pending on
    /// the actor is burned (Armor of Vitality [FOR]).
    BurnOpposingMeleeWeaponIfItHit,
    /// An optional press this round, given as the press step opens to the
    /// side the strike damage of the round favours (Backstep, Haymaker).
    RoundPressByDamage(DamagePress),
    /// The actor's initial strike this round is this strike, no maneuver
    /// (Haymaker; rules-qa 55.8 aims stay).
    CommitInitialStrike(StrikeKind),
    /// The opposing minion's initial strike this round gets first strike
    /// (Haymaker).
    OpposingInitialFirstStrike,
    /// Allies cannot block this action unless of this subtype (Force of
    /// Personality [PRE]: "non-zombie allies").
    AlliesCannotBlockUnless(crate::library::Label),
    /// +n hand size until the combat ends, if another round starts (Relentless
    /// Pursuit [POT]).
    HandSizeIfNewRound(u8),
    /// The minion that played the canceled card cannot play it again this
    /// action, or this combat outside one (Shape Mastery).
    BarCanceledForActorThisAction,
    /// The strike chosen is also a dodge (Stutter-Step [CEL]; LSJ 20010919,
    /// ANK 20180913-1).
    StrikeAlsoDodges,
    /// The actor, or the opposing minion if `opposing`, cannot use any
    /// additional strike this round (Stutter-Step [CEL], Rigor Mortis; LSJ
    /// 20011214-5).
    NoAdditionalStrikesThisRound { opposing: bool },
    /// The chosen strike is aimed at the target retainer on the opposing
    /// minion instead of the minion (Target Retainer).
    AimAtTargetRetainer,
    /// An oath counter from the actor on the target minion (The Oath).
    OathCounterOnTarget,
    /// Put this card itself on the acting minion now, its layers while there,
    /// "a minion can have only one" a legal no-op (Shattered Mirror; rules-qa
    /// 47.1).
    PutOnActingNow,
    /// The actor and the target vampire attempt to block as one attempt, the
    /// sum of their intercept; on success both lock and the controller picks
    /// the blocker, the other still having blocked (Coterie Tactics; LSJ
    /// 20090309, ANK 20181122-2).
    JointAttemptBlock,
    /// The acting vampire goes to torpor after the action resolves, ordered
    /// by the acting Methuselah among the after-resolution effects (Day
    /// Operation; LSJ 20040120-2).
    TorporAfterResolution,
    /// The actor, a blocker, does not lock for the block: left unlocked if it
    /// was before the block (Minor Irritation).
    BlockerNotLockedForBlock,
    /// Reduce the bleed by the action's stealth as the card resolves, none
    /// below 0 (Keep it Simple).
    ReduceBleedByActingStealth,
    /// If the referendum fails, its caller burns `base` pool plus `per_vote`
    /// for each vote it failed by (Elder Kindred Network).
    CallerBurnsPoolIfFails { base: u8, per_vote: u8 },
    /// The host's controller picks a ready vampire they control, which takes
    /// n unpreventable damage from the host ally (Wendell Delburton; ANK
    /// 20210228: Carolina Vález immune).
    HostDamagesOwnReadyVampire(u8),
    /// Weapon strike rider: the opposing vampire it sends to torpor gets
    /// this card, burned if it cannot hold it, and does not unlock as normal
    /// while in torpor, the card moved or burned or not (Rowan Ring, Wooden
    /// Stake; LSJ 19980831).
    TransfersToTorporedOpponent,
    /// Weapon strike rider: once its damage inflicted on an opposing
    /// vampire this combat reaches n, after prevention, that vampire is sent
    /// to torpor (Wooden Stake: "more than 1").
    TorporAtWeaponDamage(u8),
    /// On success, the target card moves onto the minion its player chose
    /// as the action was announced, a move and no equip (Arcane Appraiser,
    /// Dauntain Black Magician; `ActionCtx::holder`).
    TargetCardToChosen(Holder),
    /// Prevent up to n of the opposing melee weapon strike's damage pending,
    /// aggravated first (Bundi).
    PreventMeleeWeaponStrike(u8),
    /// The retainer uses the target weapon of its employer in this round's
    /// normal strike resolution, with its printed strength, instead of its
    /// damage (Ghoul Retainer; LSJ 20080210).
    RetainerUsesWeapon { strength: u8 },
    /// Marker: ammo cards cannot be used with this gun (Zip Gun).
    NoAmmo,
    /// Take control of the target minion until the end of the current
    /// minion phase (Miguel Cordovera; `takes_control`).
    TakeControlOfTargetUntilMinionPhaseEnd,
    /// Unlock rider: another ready vampire its controller controls, of
    /// their choice, takes n unpreventable damage (Shiloh Marie).
    OtherReadyVampireDamaged(u8),
    /// The referendum passing, the next one any vampire calls passes
    /// automatically, a blood hunt never (Charming Lobby; PIB 20110719, TOM
    /// 19950921).
    NextReferendumPassesForAll,
    /// The acting vampire gains n votes in the referendum its action calls
    /// (Charming Lobby [PRE]).
    ActingVotesInReferendum(u8),
    /// The vampire going to torpor does not (`crate::control`; Minor Boon).
    SaveFromTorpor,
    /// The actor's equip from hand outside an action with a card of this
    /// label is used up (`GameState::equipped_off_action`; Synner-G).
    SpendOffActionEquip(crate::library::Label),
    /// Each Methuselah controlling one of the oldest ready vampires of the
    /// clan, anyone's, ties all, gains n pool once (Haqim's Law:
    /// Leadership).
    OldestReadyOfClanControllersGainPool { clan: &'static str, pool: u8 },
    /// Burn every card in play with this label that another Methuselah
    /// controls (Poison the Well of Life [QUI]: hunting grounds).
    BurnOthersInPlayLabeled(crate::library::Label),
    /// Marker: blocked, the blocker's controller discards n at random before
    /// block resolution, replaced as the action ends (Truth of Blood).
    BlockerControllerDiscardsAtRandomHeld(u8),
    /// Marker: this in-play ability is due before its minion phase ends,
    /// no passing past it (Puppet Master [DOM]; Temptation's "can" is not).
    DueThisMinionPhase,
    /// The vampire of the player's ash heap named as played (`PlayCtx::ash`),
    /// if still there, to the uncontrolled region, or (`Some(n)`) to the
    /// ready region with n blood, contesting as it enters (Possession).
    NamedAshVampireTo { ready_blood: Option<u8> },
    /// After the mode's burn, if its target left play, this card enters
    /// play as an ally of this body; not burned (Ilomba), not (Set's Curse;
    /// ANK 20190422, ANK 20200813).
    BecomesAllyIfTargetBurned(crate::library::Body),
    /// The target Methuselah discards a copy of the card named as played
    /// (`Terms::AnyCardName`), replaced; if they did, `then`'s (blood, pool):
    /// the actor may burn that blood to burn that much of their pool
    /// (Precision).
    TargetDiscardsNamed { then: Option<(u8, u8)> },
    /// The minion card of an ash heap named as the action was declared
    /// (`ActionCtx::ash_minion_named`), if still there, into the acting
    /// Methuselah's ready region representing this (Khazar's Diary).
    RaiseAshMinionRepresented(&'static crate::state::Represent),
    /// Burn this card and other copies in play (anyone's) to n in all, then
    /// up to `up_to` uncontrolled vampires of the user's into play, each
    /// representing `of` (Spell of Life; LSJ 20090428).
    BurnCopiesToRepresentUncontrolled {
        copies: u8,
        up_to: u8,
        of: &'static crate::state::Represent,
    },
    /// Up to n counters off this card onto its host as blood (Retain the
    /// Quick Blood).
    CountersToHostBlood(u8),
    /// Rider at `BearerBurned`: this card moves to the minion that played it
    /// (`CardInPlay::by`), if in play, and becomes its retainer of this
    /// subtype with `life`, these modifiers its own from then (Shell Break).
    BecomesRetainerOnBy {
        life: u8,
        subtype: crate::library::Label,
        layers: &'static [Modifier],
    },
    /// The minion or retainer target is removed from the game, not burned
    /// (Chair of Hades).
    RemoveTargetFromGame,
    /// n unpreventable damage at once on each ready minion of the target
    /// Methuselah the actor may target (Edged Illusion [CHI]; RTR 20080808).
    DamageEachReadyMinionOfTargetSeat(u8),
    /// If the player still has the Edge, they burn it and the target
    /// Methuselah burns n pool; never a fizzle (Enticement; LSJ 20100527).
    BurnEdgeForTargetPool(u8),
    /// The player's minions cannot bleed until the end of the turn
    /// (Enticement).
    OwnMinionsCannotBleedThisTurn,
    /// The player's minions get +n bleed for the rest of the turn or until
    /// a bleed action is blocked (Dream World [PRE]).
    OwnMinionsBleedThisTurn(i8),
    /// The card just put in play chooses the play's picks still present
    /// (`CardInPlay::chosen`; Bloodlust).
    ChoosePicks,
    /// Each pick of `Terms::XMinionPicks` still present and qualifying is
    /// locked (Command the Legion).
    LockXPicks,
    /// The unique vampire named as played (`PlayCtx::ash`), if still in its
    /// ash heap, into the player's ready region, its owner kept, with up to
    /// X blood moved from the actor; this card in play chooses it (The
    /// Eternal Mask [SER]).
    AshVampireToReadyWithActorBlood,
    /// The ally or retainer named as played (`PlayCtx::ash`), still in the
    /// ash heap and burned from play since the last turn, to the player's
    /// hand (Compel the Spirit [nec]).
    AshMinionCardToHand,
    /// As `AshMinionCardToHand`, into play instead, requirements and cost
    /// ignored, inferior, its starting life, able to act: an ally to the
    /// ready region, a retainer on the acting minion (Compel the Spirit
    /// [NEC]; LSJ 20100204, LSJ 20010627).
    AshMinionCardToPlay,
    /// The player searches their library for the library card named as
    /// played, shown, to hand (then discards down), or their crypt for the
    /// crypt card named, shown, to the uncontrolled region (Gramle).
    SearchNamedToHandOrUncontrolled,
    /// The minion this card chose is burned, if in play (The Eternal
    /// Mask).
    BurnChosenMinion,
    /// Every vampire in play of the clan chosen as played
    /// (`PlayCtx::clan`) younger than the actor, read now, locks and burns
    /// `burn` blood (Condemn the Sins of the Father).
    LockYoungerOfChosenClan { burn: u8 },
    /// If this action is blocked, burn the card whose ability this is, first
    /// at the block (Malajit Chandramouli; Ambulance once it continues the
    /// action; ANK 20220116).
    BurnSourceIfBlocked,
    /// Prevent n damage to the striker from the opposing minion's next hand
    /// or melee weapon strike this round, the one resolving included, set
    /// as the strike is chosen (Nightstick; RTR 20041202, ANK 20200318).
    GuardNextHandOrMeleeStrike(u8),
    /// Until the action ends, its acting minion cannot play action modifier
    /// cards requiring these Disciplines, by the mode played (Arnulf
    /// Jormungandrsson's attempt; `ActionCtx::modifier_bars`).
    ActingNoModifiersRequiring(&'static [&'static str]),
    /// Discard 1 card at random; its replacement is a library card of the
    /// ash heap but that one, picked (Lady Constancia;
    /// `Interrupt::ReplaceFromAsh`).
    DiscardRandomReplaceFromAsh,
    /// This round, the melee weapon the actor strikes with: +n damage to its
    /// damaging strikes, aggravated if `aggravated`, their normal damage
    /// preventable only by equipment or strikes if `hardened`, the weapon
    /// burned as the round ends if `burn` and still in play (Baal's Bloody
    /// Talons, Strike at the True Flesh; LSJ 20100211-2).
    StrikingWeaponThisRound {
        n: u8,
        aggravated: bool,
        hardened: bool,
        burn: bool,
    },
    /// Strike rider: its damage successfully inflicted on an opposing ally,
    /// the ally burns as the action ends, or the combat without one (Cobra
    /// Fangs).
    BurnOpposingAllyLaterIfHit,
    /// Strike rider: its damage successfully inflicted on an opposing
    /// vampire, it goes to torpor during its controller's next unlock phase:
    /// an effect-only card on it, its rider (Cobra Fangs [SER]).
    OpposingVampireTorporAtUnlockIfHit,
    /// Unlock rider: the host goes to torpor, if a ready vampire (Cobra
    /// Fangs [SER]).
    HostGoesToTorpor,
    /// This round the actor cannot strike, nor use a strike's maneuver
    /// (Eyes of Blades [AUS][CEL]; LSJ 20001126).
    ActorNoStrikeThisRound,
    /// Opposing strikes aimed at the actor have no effect on it: with
    /// `coin`, a flip each, heads ending it, for the combat, the actor
    /// alone (Gemini's Mirror [OBF]; LSJ 20031118); without, this round,
    /// its non-retainer cards too, and retainers' damage none (Eyes of
    /// Blades [AUS][CEL]).
    StrikesNoEffect { coin: bool },
    /// The actor may prevent n damage from the opposing retainers this round
    /// (Eyes of Blades [aus][cel]).
    PreventRetainerDamageThisRound(u8),
    /// Prevent n damage from the opposing minion's next hand strike this
    /// round, a resolving one included (Forearm Block).
    ShieldFromNextHandStrike(u8),
    /// If another round occurs, the actor's initial strike in it has first
    /// strike (Forearm Block).
    FirstStrikeNextRound,
    /// An aim's clause, applied as its strike's damage is successfully
    /// inflicted on the opposing minion (Target Hand, Head, Leg; rules-qa
    /// 116.138).
    AimOnHit(AimHit),
    /// The aimed strike does +n damage, of its kind, none on a strike
    /// dealing none (Target Head; RTR 19960221, RTR 19970630).
    AimStrikePlus(u8),
    /// The opposing minion's weapons inflict no damage on the actor this
    /// combat, none inflicted (Mayaparisatya [chi]).
    OpposingWeaponsHarmlessThisCombat,
    /// The strike inflicts at most n damage, the excess ignored (Quick Jab;
    /// LSJ 20071117).
    StrikeDamageAtMost(u8),
    /// One of the player's corruption counters on the opposing minion, a
    /// second if it inflicted at least `more_if`'s (damage, aggravated
    /// damage) this round; no control taken (Revelation of Wrath; ANK
    /// 20200925).
    CorruptOpposing { more_if: Option<(u8, u8)> },
    /// This combat, a round in which damage is successfully inflicted on
    /// the actor, the opposing minion cannot press that round, nor use
    /// additional strikes with `additional` (Sympathetic Agony).
    AgonyThisCombat { additional: bool },
    /// Marker: every Black Hand vampire is chosen for this contract
    /// (Shakar: the Hunt; `GameState::chosen_for_contract`).
    BlackHandChosenForContract,
    /// After resolution, if the bleed resolved for 0, the acting minion
    /// burns n blood, an ally life (Ecstasy [SER]).
    BurnActingAfterZeroBleed(u8),
    /// The block's combat canceled, the action still blocked (Hard Case;
    /// advanced rules §3.5.4).
    CancelBlockCombat,
    /// The acting minion gets the bonus until the expiry (Ignis Fatuus
    /// [chi]: -1 stealth until the end of the turn).
    ActingLasting(Lasting, crate::state::Expiry),
    /// The actor attempts to block though locked, not woken, for one
    /// attempt (Open Dossier; LSJ 20080605, LSJ 20030227).
    AttemptBlockLocked,
    /// One of the player's corruption counters on the acting minion; enough
    /// of them, the player may burn them to steal it (Revelation of Despair
    /// [SER]; ANK 20220127).
    CorruptActingMayStealAtCapacity,
    /// Until the end of the game, the Blood Curse no longer bars the clan's
    /// vampires from diablerie (Tajdid; `GameState::curse_lifted`).
    LiftBloodCurse(&'static str),
    /// Marker: every vampire of the clan in one of the sects is chosen for
    /// this contract (Haqim's Law: Judgment; `GameState::chosen_for_contract`).
    ClanSectChosenForContract {
        clan: &'static str,
        sects: &'static [Sect],
    },
    /// Marker of a granted action: blocked, its Methuselah burns the Edge,
    /// before any other effect (Powerbase: Zürich; ANK 20220116).
    BurnEdgeIfBlocked,
    /// The ability's user takes control of this card (Powerbase: Zürich).
    UserTakesThisCard,
    /// Marker: a vampire holds at most n trophies of this name, the award
    /// masked (Trophy: Library, Trophy: Revered).
    TrophyCap(u8),
    /// The block attempt about to succeed does not: the blocker stays
    /// unlocked, nothing keyed to a successful block applies, and the action
    /// resolves as unblocked (Lesser Boon; RTR 20080808).
    BlockVoided,
    /// Host-blocked rider: the card burns when a minion its controller
    /// controls blocks the host (Lesser Boon).
    BurnSelfIfControllerBlocks,
    /// The opposing minion about to leave the ready region goes to the
    /// user's ready region instead, for good, an ally at no life with
    /// `ally_life` (Lorenzo Detuono; `Side::taken_instead`).
    TakeOpponentInsteadOfGoingDown { ally_life: u8 },
    /// The host gains this title, its old one lost (Monty Coven;
    /// `Engine::gain_title`).
    GainTitle(Title),
    /// Rider: the host's controller may have it gain n blood (an ally,
    /// life) (`Interrupt::MayGainBlood`; Paolo Sardenzo, Amam).
    MayAddHostBlood(u8),
    /// Entry rider: up to n master Discipline cards put on the vampire from
    /// hand, ash heap or library, the library shuffled after (Seterpenre;
    /// `Interrupt::DisciplineSearch`).
    DisciplineMastersOnEntry(u8),
    /// Entry rider: a `filter` card searched from the library to hand
    /// (`Interrupt::LibraryToHand`), `shown` if found (Porphyrion).
    SearchLibraryOnEntry { filter: CardFilter, shown: bool },
    /// Strike rider: the striker burns as the combat ends if this strike
    /// resolved, undodged (Escaped Mental Patient; LSJ 20001127-2).
    BurnSelfAtCombatEndIfResolved,
    /// Its user looks at the top n cards of the library of the Methuselah
    /// the action bled (Courier; Scrying of Secrets).
    LookAtBledLibraryTop(u8),
    /// Its user may lock this card, if unlocked, to burn the top card of the
    /// bled Methuselah's library (Courier;
    /// `Interrupt::MayLockToDiscardLooked`).
    MayLockToDiscardLooked,
    /// Marker of a recruit: the entering ally's card remembers its recruiter
    /// (`CardInPlay::by`; Hexaped), none put in play otherwise.
    RemembersRecruiter,
    /// Granted action: the target Methuselah gets a link counter naming this
    /// card's recruiter, if any (Hexaped; `Seat::links`).
    LinkCounterToTargetSeat,
    /// After this ally enters play, its controller may remove any number of
    /// ally, retainer or vampire cards of their ash heap or hand from the
    /// game, the ally gaining 1 life each (Corrupt Construction;
    /// `Interrupt::EntryRemoveForLife`).
    EntryRemoveForLife,
    /// As this ally enters play, its controller may put a `filter` card of
    /// their hand on it, not replaced (Shadow Court Satyr;
    /// `Interrupt::StoreOwnHand`).
    EntryStoreFromHand(CardFilter),
    /// Marker: once each combat this ally uses a card stored on it as if
    /// played from hand, as a vampire with the basic level of one of its
    /// Disciplines; no card is played (Shadow Court Satyr; advanced rules
    /// §1.8; `cards::stored_use_grant`).
    UsesStoredCard,
    /// Each vampire casting votes or ballots against burns n blood as the
    /// results are tallied, not a cost (Cheval de Bataille; rules-qa 49.2).
    TallyBloodAgainst(u8),
    /// The target's votes and ballots changed to this side: a cast turned,
    /// one not made yet restricted to it, never compelled (Kindred
    /// Manipulation, Michael Luther; RTR 19991001, advanced rules §3.7.6.3).
    ChangeTargetVotes(bool),
    /// The card itself goes on the minion attempting to block (Command).
    PutOnAttemptingNow,
    /// The player sees the hand of the Methuselah the action bled until the
    /// action ends (Patterns in the Chaos).
    PeekBledHand,
    /// The target vampire of the user's uncontrolled region is removed from
    /// the game (Inconnu Tutelage).
    RemoveUncontrolledTarget,
    /// The target burns `blood`, then the action gets +`stealth`; unable,
    /// nothing (Stealth Ritus).
    StealthIfTargetBurnsBlood { blood: u8, stealth: u8 },
    /// The actor's initial strike this round gets first strike, not its
    /// additional ones (Backstab).
    InitialFirstStrikeThisRound,
    /// The opposing minion gets -n strength this round (Song of Serenity
    /// [ani]; `Side::strength_minus_round`).
    OpposingStrengthMinusThisRound(u8),
    /// Strike rider of a combat ends strike: the opposing minion, not
    /// dodging, unlocked as it resolves, before combat ends (Meld with the
    /// Land [vic]; RTR 19970630, RTR 20020501).
    UnlockOpponentWithCombatEnds,
    /// The actor goes to torpor once it has taken n damage this combat
    /// since this play (Kraken's Kiss; LSJ 20010610; `Side::torpor_at`).
    TorporAtCombatDamage(u8),
    /// The opposing minion cannot strike this round unless it burns n blood
    /// now, an ally never (Skin Trap [VIC]; `Interrupt::BloodOrNoStrike`).
    OpposingBurnsOrNoStrikeThisRound(u8),
    /// The player's next decision may play a combat card from the opposing
    /// minion's controller's ash heap as if from hand, a basic Discipline
    /// lent, the card staying its owner's (Reality Mirror;
    /// `Seat::mirror_play`, `cards::met_lending_one_basic`).
    PlayCombatFromOpposingAsh,
    /// The actor, a vampire about to be burned, removed from the game
    /// instead, nothing keyed to its burn firing (Abandoning the Flesh; LSJ
    /// 20021010; `BurnWait`).
    RemoveActorFromGame,
    /// The actor's side cannot use equipment for the rest of combat, its
    /// equipment's Disciplines gone (Vial of Garou Blood; rules-qa 76.16).
    NoEquipmentThisCombat,
    /// A copy of this unique card that would contest it is burned instead
    /// (San Nicolás de los Servitas; LSJ 2006-10-16;
    /// `Engine::enter_library_contest`).
    IncomingCopyBurns,
    /// Granted action success: the actor gains a level of the Discipline
    /// named at declaration if another ready vampire of its controller
    /// still has it at superior (Nickolai; `ActionCtx::named_discipline`).
    GainNamedDiscipline,
    /// Master-phase rider: a card of this name from the controller's hand
    /// or ash heap put on the host, no cost, or the host takes `damage`
    /// (Rico Loco; `Interrupt::NamedOntoOrDamage`).
    NamedOntoHostElseDamage { name: &'static str, damage: u8 },
    /// Rider: one card of the holding on the host burned (Rico Loco).
    BurnOneHeld(Holding),
    /// Unlock rider: another ready minion of the controller's, their
    /// choice, takes n damage (Rico Loco; `MinionPurpose::DamageOtherMinion`).
    OtherReadyMinionDamaged(u8),
    /// Host-blocked rider: the host's controller's prey may move a library
    /// card from their ash heap to their library's top (Schuyler;
    /// `Interrupt::AshToLibraryTop`).
    PreyAshToLibraryTop,
    /// Rider at `HostBurnedOrToTorpor`: the card's chosen vampire gets the
    /// host's votes for good (`Lasting::Votes`; Political Struggle).
    ChosenGainsHostVotes,
    /// The player sees every other Methuselah's hand until the turn ends
    /// (`GameState::turn_peeks`; Pulse of the Canaille [aus]).
    PeekEachHandThisTurn,
    /// Blood (an ally's life) and, with `equipment`, equipment moved from the
    /// acting minion to the player's other ready vampires
    /// (`Interrupt::CircleBlood`, `MoveAmong::From`; Rave).
    BloodMovesFromActing { equipment: bool },
    /// The target minion is this card's choice for the current action
    /// (`ActionCtx::chosen_for`; Pentex™ Loves You!).
    ChooseTargetForAction,
    /// The card enters play with a counter for each Methuselah in the game
    /// (Slave Auction).
    EnterWithCountersPerMethuselah,
    /// Blood moved from the target vampire to the player's other ready
    /// vampires, one move each (`Interrupt::CircleBlood`, `MoveAmong::From`;
    /// Sermon of Caine; rules-qa 68.10).
    BloodMovesFromTarget,
    /// The player gains n votes on one side in the referendum underway, the
    /// card played to the ash heap (`referendum::Source::Card`; Vox Senis).
    PlayerVotes { n: u8, favor: bool },
    /// Each vampire the player controls meeting `filter` (as a minion
    /// target) gains n blood from the bank (Blood Feast, Media Influence).
    /// `every_methuselah`: every Methuselah's such vampires (Patshiv).
    BloodToOwnVampires {
        filter: &'static [Requirement],
        n: u8,
        every_methuselah: bool,
    },
    /// The target Methuselah's hand looked at; every card of `filter` in it
    /// discarded and replaced, the actor gaining `blood_each` per card (Cull
    /// the Herd).
    /// `put_on_actor`: one discarded card of that filter may go on the acting
    /// vampire, put, no requirement or cost (Sleight of Hand [CHI];
    /// `Interrupt::MayPutDiscardedOnActor`).
    TargetDiscardsAllOf {
        filter: CardFilter,
        blood_each: u8,
        put_on_actor: Option<CardFilter>,
    },
    /// n bank blood to the target and to the second pick, each still a
    /// legal target (`Terms::SecondTarget`; Esbat).
    BloodToTargets(u8),
    /// A granted burn action: the acting minion, ally or vampire, takes n
    /// unpreventable environmental damage (Lunatic Eruption [DEM]).
    ActingMinionTakesDamage(u8),
    /// Marker: the action's combat opposing minion may end it before range
    /// in the first round, the card then put on it (`Side::end_option`,
    /// `Choice::EndCombat`; Monomancy; RTR 20020501).
    OpposingMayEndBeforeRangeTakingCard,
    /// An equipment of the filters searched from the library onto the
    /// target, requirements and cost ignored, inferior, linked to this card
    /// (`CardInPlay::chosen_card`, `Interrupt::SearchEquipFor`; Bauble).
    SearchEquipOntoTarget(&'static [CardFilter]),
    /// The equipment this card chose burns, if still in play (Bauble).
    BurnChosenCard,
    /// n aggravated damage pending on the user's side becomes normal, a
    /// non-gun point first (Konrad Fleischer).
    AggravatedToNormal(u8),
    /// The card picked by `Terms::Discard` moves from hand onto the
    /// vampire face down (`Minion::stored`), replaced; only it plays it, as
    /// if from hand (Hukros; rules-qa 37.1).
    StorePickedOnHost,
    /// Blocks rider: a block rider for the blocking host in the block's
    /// combat, after the acting side's (Asanbonsam Ghoul; PIB 20120214).
    BlockedCombatRider(BlockRider),
    /// This card leaves play shuffled into its owner's library, not burned
    /// (Shaman).
    ShuffleSelfIntoLibrary,
    /// Unlock rider: each other Methuselah controlling a ready minion of
    /// this clan looks at the controller's hand (Informant).
    HandSeenByReadyClanControllers(&'static str),
    /// Marker: a granted action blocked has no combat, its blocker not
    /// locked (Ghoul Messenger; with `BurnSourceIfBlocked`).
    CancelCombatIfBlocked,
    /// Marker: the votes and ballots vampires with these titles cast in
    /// favor of this referendum are ignored (Overseer).
    FavorIgnoredFromTitled(&'static [TitleClass]),
    /// Marker, a weapon's strike rider: burned after strike resolution if
    /// all its damage was prevented by cards requiring this Discipline
    /// (Poker; rules-qa 38.4).
    BurnIfAllPreventedByCardsRequiring(&'static str),
    /// Marker, an employ: blocked, the retainer goes on the acting minion
    /// at once, no cost paid (Swarm; LSJ 20090601).
    OnActingIfBlocked,
    /// Unlock rider: the retainer with more than 1 life burns one, else it
    /// steals 1 blood or life from its minion (Swarm).
    RetainerDwindlesElseFeeds,
    /// Its player sets the next round's range, close or long, unless an
    /// earlier setter did (Ananasi Vampirephile; PIB 20120214).
    SetNextRoundRange,
    /// Entering play, a master Discipline card from its controller's hand
    /// put on this ally, or it burns (Bima; `Interrupt::DisciplineSearch`).
    EntryDisciplineMasterFromHandOrBurn,
    /// Unlock rider: its controller chooses one of these Disciplines for the
    /// card until the next such choice (Reliquary: Akunanse Remains;
    /// `Interrupt::PlacedDiscipline`).
    ChooseCardDiscipline(&'static [&'static str]),
    /// The user looks at the top card of the target Methuselah's library;
    /// one printing no Discipline is shown to all, the bearer then may burn
    /// a blood for the user to look at that hand (Reliquary: Biague).
    LookTopRevealIfNoDisciplineMayPeek,
    /// The user gets +1 vote for each ready vampire of the clan they
    /// control, counted as it resolves (Bastille Opera House).
    MethuselahVotesPerReadyClan { clan: &'static str, favor: bool },
    /// Counters from this card (`all`: all, else 1) go to the target vampire
    /// as blood, the target fed by a hunting ground this turn either way
    /// (Jungle Hunting Ground, Threestar Cab Company; rules-qa 6.5).
    CountersToTargetBloodFed { all: bool },
    /// +1 counter on this card if it has fewer than n, else nothing (Jungle
    /// Hunting Ground).
    AddCounterBelow(u8),
    /// Burn the top n cards of the user's prey's library (The
    /// Slaughterhouse).
    BurnPreyLibraryTop(u8),
    /// The target burns up to n blood, the amount chosen as the action
    /// resolves (Lazarene Inquisitor; rules-qa 62.4;
    /// `Interrupt::BurnBloodUpTo`).
    TargetBurnsBloodUpTo(u8),
    /// The target is of this clan and sect while this card is on it, the
    /// latest such card applying (Feral Spirit; `Minion::deranged`).
    TargetClanAndSect {
        clan: &'static str,
        sect: crate::crypt::Sect,
    },
    /// The player gains n pool if they burned at least `min` pool for the
    /// target's scarce penalty as it entered (The Path of Tears;
    /// `Minion::scarce_paid`).
    GainPoolIfTargetScarcePaid { min: u8, n: u8 },
    /// Move cards of these kinds from hand or library onto the target: one,
    /// or pairs of each two kinds, one pair for every two capacity above 4,
    /// if it entered in the player's last influence phase; shuffle after
    /// (Static Virtue; LSJ 20051127; `Interrupt::SearchOnto`).
    FetchHeldOntoTarget(&'static [Holding]),
    /// The target combatant gets a mandatory additional strike after each
    /// round's normal pair, outside the limit, and burns `press_burn` blood
    /// as each press step begins (Battle Frenzy; PIB 20121028, LSJ 20010312).
    FrenzyStrikesEachRound { press_burn: u8 },
    /// The player burns X pool to reduce the current bleed by mul × X +
    /// plus (Aversion [val]).
    ReduceBleedForPoolX { mul: u8, plus: u8 },
    /// Reduce the current bleed by 1 for each card of this type in the
    /// acting minion's controller's hand, counted as it resolves (Glare of
    /// Lies [AUS][OBE]).
    ReduceBleedPerActingHandCard(crate::library::CardType),
    /// The action successful, after its resolution and combats, the player
    /// may discard up to n cards, replacing them (High Aye; LSJ 20060426).
    DiscardUpToIfSuccessful(u8),
    /// The player's hand size +n until the action ends (High Orun).
    HandSizeThisAction(i8),
    /// At the tally, every present vampire whose votes or ballots stand on
    /// this vampire's final side gains `gain` blood, on the other side burns
    /// `burn`; nothing if it abstains (Madrigal [MEL]; LSJ 20020123).
    TallyBloodBySide { gain: u8, burn: u8 },
    /// The acting vampire's votes are doubled at the tally (Hall of Hades'
    /// Court [TEM]: a multiplier).
    DoubleActingVotes,
    /// The action blocked: this card enters play as an ally with this body,
    /// fighting the blocker instead of the acting minion, with an optional
    /// press, burned after that combat or if it cannot occur (Conscripted
    /// Statue [VIS]).
    FightsBlockerAsAlly {
        body: crate::library::Body,
        press: bool,
    },
    /// The action's political action card, still bound for its player's ash
    /// heap, goes face down on the user instead, played by it as if from
    /// hand (Echo of Harmonies [MEL]; `Minion::stored`).
    StoreActionCardOnActor,
    /// The blocked equip action's weapon equips the acting vampire now,
    /// its cost paid as outside an action, unusable in the combat's first
    /// round (Gift of Bellona [VAL]).
    EquipActionWeaponNow,
    /// The minion whose burn waits (`BurnWait`) is removed from the game
    /// instead; the user gains `vampire_blood` for a vampire, the ally's
    /// printed blood or pool cost plus `cost_plus` for an ally (Consume the
    /// Dead [REACTION]).
    RemoveBurningFromGame { vampire_blood: u8, cost_plus: u8 },
    /// The acting vampire is treated as a mortal ally until the action
    /// ends, its blood its life (The Grandest Trick; `Lasting::AsMortalAlly`).
    ActsAsMortalAlly,
    /// Starting with the player's prey, each Methuselah with a ready titled
    /// vampire may cast all its vampires' votes and ballots in favor for
    /// `start` pool, each decline raising it by a blood the actor burns
    /// (Igoli's Loyalty; `Interrupt::FavorAuction`).
    FavorAuction { start: u8 },
    /// If the user casts its votes in favor and the referendum passes by no
    /// more than the votes it cast, this card enters play choosing the user
    /// and the calling vampire, with this layer (King's Favor;
    /// `ReferendumCtx::narrow_pass`).
    PutInPlayIfNarrowPass(Modifier),
    /// Up to X blood (the terms) from the card's second chosen vampire to
    /// its first (King's Favor).
    MoveChosenBloodX,
    /// These allies and vampires cannot block this action, read live as the
    /// acting player reads capacities (Neutral Guard [OBE], Predator's
    /// Mastery [ABO]; `Engine::blocker_barred`).
    CannotBlockThisAction {
        allies: AllyBar,
        vampires: VampireBar,
    },
    /// Each round of this action's combats with the acting minion in them
    /// is at this range, after the block's riders, before any other setter
    /// (Neutral Guard [obe]; PIB 20120214).
    ActingRangeEachRound(Range),
    /// The successful block fails and the action continues, the blocker
    /// unlocked as before it and barred from attempting again (Phantom
    /// Speaker [mel]; `Engine::fail_block`).
    BlockFails,
    /// The minion whose block failed locks after a successful action's
    /// resolution (Phantom Speaker [MEL]).
    LockFailedBlockerIfSuccessful,
    /// Every minion gets these bleed and strength this action, and none
    /// uses a weapon if `no_weapons` (Peacemaker).
    AllMinionsThisAction {
        bleed: i8,
        strength: i8,
        no_weapons: bool,
    },
    /// The acting vampire gets n votes in any referendum during this action,
    /// a blood hunt's too (Those Who Endure Judge).
    ActingVotesThisAction(u8),
    /// A vampire younger than the acting one blocking successfully burns n
    /// blood before combat, or its block fails (Those Who Endure Judge;
    /// `Engine::fail_block`).
    YoungerBlockerTollOrFails(u8),
    /// The user's opposing minion of the action's last combat gets one of
    /// the player's counters; at `steal_at`, they burn and the player takes
    /// it for good (Transfusion [THN]; `Minion::transfusion`).
    SeatCounterOnLastOpponent { steal_at: u8 },
    /// The blocked action is handed off to the target, this card's bearer:
    /// the acting minion's other cards of this action move from the ash
    /// heap onto this card, its action card too as the action ends; after
    /// it, the target must attempt the same action, or the card burns
    /// (Massassi's Honor; `GameState::handed_off`).
    HandOffAction,
    /// The user, out of the combat, may strike beside its controller's
    /// combatant in each round's normal pair, its strike chosen after the
    /// combatant's (`Engine::second_turn`); a target "as a retainer could
    /// be" (`Requirement::TargetOpposingSecond`, ranged strikes aimed at
    /// it) (Winged Second; `Side::second`).
    JoinAsSecond,
    /// The target card's host unlocks during the next discard phase
    /// (Cleansing Ritual [OBE]).
    UnlockTargetHostAtDiscard,
    /// Marker: burned during its controller's influence phase, a due they
    /// order (Choir [mel]; rules-qa 28.9).
    BurnAtInfluence,
    /// Rider: the host gains blood up to its capacity (Concert Tour).
    HostBloodToCapacity,
    /// After the card's hunt, successful: the card on the actor, its mode's
    /// layers with it (Earth-Feeder).
    PutOnActorIfHuntSuccessful,
    /// The ash heap card named as played (`Terms::AnyAshPick`) removed from
    /// the game (Emergency Rations).
    RemoveAshPick,
    /// As `RemoveAshPick`, the actor hunting for the card's capacity or
    /// starting life (Ghost-Eater).
    EatAshPick,
    /// The equipment named as played moved from its ash heap onto the
    /// actor, inferior, requirements ignored, half its cost rounded down
    /// from the player's own heap, none from another's (Kiss of Lachesis
    /// [TEM]; LSJ 20100204).
    AshEquipmentToActor,
    /// The target Methuselah burns n pool (Clio's Kiss [dom]).
    TargetSeatBurnsPool(u8),
    /// The target Methuselah yields their copy of the vampire named as
    /// played; uncontested then, it turns face up unlocked (Clio's Kiss
    /// [TEM]).
    TargetSeatYieldsContestedVampire,
    /// Draw n, then n cards from hand to the library's top one at a time
    /// (Hourglass of the Mind [tem]; `Interrupt::Bottom { top }`).
    DrawThenHandToTop(u8),
    /// No card of this name burns during this influence phase (Hanging
    /// Fermata).
    SpareNamedAtInfluence(&'static str),
    /// Marker: burned as its uncontrolled vampire leaves the region
    /// (Founders of the Ebony Kingdom).
    BurnsLeavingUncontrolled,
    /// The target minion unlocks during the next discard phase (Panacea
    /// [OBE]).
    UnlockTargetAtDiscard,
    /// The target vampire is no longer a slave of any other clan: a slave of
    /// the acting vampire's clan, read as it resolves (Reindoctrination).
    EnslaveTargetToActingClan,
    /// Lock the target and the second pick (`Terms::SecondTarget`), each
    /// still a legal target (Sires Command, Childer Inherit).
    LockTargets,
    /// Marker: after the card's hunt, successful, the actor unlocks
    /// (Vulture's Buffet).
    UnlockActorIfHuntSuccessful,
    /// Move X blood announced (`Terms::BloodRange`) from the actor to the
    /// target, what it has then (Unburdening the Bestial Soul).
    ActorBloodToTargetX,
    /// Rider: the minion that played this card burns n blood, its
    /// controller's choice, or this card burns (Unburdening the Bestial
    /// Soul [OBE]; `Interrupt::BloodOrBurned`).
    ByBurnsBloodOrThisBurns(u8),
    /// The retainers on the actor burn (The Wildebeest).
    BurnActorRetainers,
    /// The acting vampire employs a retainer matching `filter` searched from
    /// the library (and the hand with `hand`), its requirements and cost as
    /// normal less `off` blood or pool, with `extra_life`; an employ action
    /// (Muricia's Call, Children of Stone [vis]; TOM 19960130;
    /// `Interrupt::RetainerSearch`).
    SearchEmploy {
        filter: CardFilter,
        extra_life: u8,
        off: u8,
        hand: bool,
    },
    /// Each other Methuselah, from the player's prey on, may draw n cards,
    /// all or none (Pandora's Whisper [myt]; `DrawSource::Card`).
    EachOtherMayDraw(u8),
    /// The player draws n after the others' `EachOtherMayDraw` choices, then
    /// discards down, with `may_top` on the library top instead (Pandora's
    /// Whisper; `Interrupt::DrawRise`, `Seat::discards_may_top`).
    DrawAfterOthers { n: u8, may_top: bool },
    /// Put one card of the filter from hand face down on this card as it
    /// resolves, none if none is left (Persistent Echo;
    /// `Interrupt::StoreOwnHand`).
    StoreOneFromHand(CardFilter),
    /// Marker: its controller's vampires play the card on it as if from
    /// hand, as if with `discipline` at basic (`superior`: either level);
    /// burned as it is played (Persistent Echo; LSJ 20051114, LSJ
    /// 20081126).
    VampiresPlayStoredAsIf {
        discipline: &'static str,
        superior: bool,
    },
    /// Take control of the target minion until the next action ends; with
    /// `forced_bleed`, a mandatory bleed of the taker's prey unless it must
    /// hunt (Spirit Marionette [OBE]; `GameState::forced_bleeds`).
    TakeControlOfTargetUntilNextActionEnd { forced_bleed: bool },
    /// Marker: as the bleed resolves, a bleed of 0 too, the player locks a
    /// ready minion of their prey, the bleed redirected or not (Spirit
    /// Marionette [obe]).
    LockMinionOfPrey,
    /// The target vampire changes its clan to this one, for good
    /// (Muricia; `ActorBecomesClan`'s twin).
    TargetBecomesClan(&'static str),
    /// The target vampire becomes sterile, for good (Muricia;
    /// `Minion::made_sterile`).
    TargetBecomesSterile,
    /// The target vampire gains 1 level of this Discipline for good,
    /// superior at most (Muricia; `Minion::gained_levels`).
    TargetGainsLevel(&'static str),
    /// 1 additional strike (limited), only usable to strike with the
    /// newest weapon the actor used this round and still bears, and
    /// declinable (Jack Dawson; `Side::additional_with`).
    AdditionalStrikeWithUsedWeapon,
    /// The player may prevent n damage from the opposing minion's strikes
    /// each round of this combat (`Side::round_strike_prevents`; Armor of
    /// Caine's Fury; ANK 20200318).
    PreventStrikeEachRound(u8),
    /// Rider: the strike landed, this round the opposing minion plays or
    /// uses only prevention requiring one of these Disciplines
    /// (`Side::prevention_only_by`; Death of the Drum; LSJ 20050628).
    PreventableOnlyByStrike(&'static [&'static str]),
    /// n additional strikes this round, hand strikes only (Devil-Channel:
    /// Back; `Side::hand_only_strikes`).
    AdditionalHandStrikes { n: u8, limited: bool },
    /// The actor, being burned in combat, goes to torpor instead; an ally
    /// burns anyway (Ashes to Ashes [for]; LSJ 19970224, ANK 20170412).
    TorporInsteadOfBurn,
    /// The actor goes to torpor with this round's damage, the
    /// going-to-torpor step first (Ashes to Ashes [thn]; LSJ 20011214-4).
    ActorToTorpor,
    /// Damage successfully inflicted by the actor's hand strikes this round
    /// sends the opposing vampire to torpor (and burns `burn_blood`) or
    /// burns the opposing ally (Basilisk's Touch; rules-qa 116.138).
    HandHitsSendDownThisRound { burn_blood: u8 },
    /// A minion attempting to block as this resolves may cancel its attempt
    /// (Burning Touch [val]; rules-qa 121.66).
    AttemptingMayCancel,
    /// n preventable environmental damage on the opposing minion as each
    /// press step of this combat begins (Crawling Chamber [VIS]; RTR
    /// 19970630, LSJ 20010312).
    PressStepDamageEachRound(u8),
    /// The host of this card cannot block the current action (Creeping
    /// Infection's burn).
    HostCannotBlockThisAction,
    /// The opposing minion's chosen weapon strike inflicts no damage
    /// (Darkling Trickery [MYT]; `Side::strike_harmless`).
    OpposingWeaponStrikeHarmless,
    /// X cards picked from the player's hand burned, replaced after combat
    /// (The Death of My Conscience; `Interrupt::DiscardChosen::hold`).
    BurnChosenFromHandX,
    /// +n strength per X for the rest of the combat (The Death of My
    /// Conscience).
    StrengthThisCombatPerX(u8),
    /// Lock the actor and the picks; each round before range, or as its
    /// combatant leaves the ready region, its player may make one of them
    /// the combatant (`CombatCtx::free_fight`; Free Fight).
    FreeFight,
    /// The actor's player's combatant's damage: 1 normal point mended
    /// (landed, not prevented), or 1 aggravated point past the first spared
    /// its blood or its burn (Brother's Blood).
    MendOwnCombatant { aggravated: bool },
    /// +n strength on the actor's initial strike this round (Swoop).
    InitialStrikeStrengthThisRound(u8),
    /// Once each round of this combat, the player may cancel a maneuver of the
    /// opposing minion (Rigor Mortis [THN]; `MinionPurpose::CancelManeuver`).
    MayCancelOpposingManeuverEachRound,
    /// The target, this turn, cannot enter or be in combat, act or block
    /// (Heaven's Gate; `Lasting::Sidelined`, ANK 20220429).
    SidelineTargetThisTurn,
    /// In its controller's unlock phase, the counters on this card to the
    /// vampire it recorded as blood (Vitae Block; `OpposingBloodOntoCard`).
    CountersToChosenAsBlood,
    /// The retainers named as played (`Terms::XOwnAshCards`) still in the
    /// player's ash heap put in play on the actor, inferior, with their
    /// starting life; burned after this minion phase ends, or with
    /// `next_own_phase` after the end of the player's next minion phase
    /// (`GameState::summoned`; Summon Spirit Beast).
    AshRetainersOnActor { next_own_phase: bool },
    /// Rider: its controller looks at the hand of the Methuselah who lost
    /// the Edge (Sennadurek; `Engine::lose_edge`).
    PeekEdgeLoserHand,
    /// X, as the action is announced: if it succeeds, up to X more allies
    /// and retainers from hand (`ActionCtx::extra_hires`,
    /// `Interrupt::ExtraHires`; Zhenga).
    HiresOnSuccessX,
    /// The host gains a level of the Discipline for as long as it is in
    /// play, superior at most (`Minion::gained_levels`; Aimee Laroux).
    HostGainsLevel(&'static str),
    /// +n damage to the target combatant's chosen strike, its kind kept
    /// (`Side::raise_strike`; Gualtiero Ghiberti).
    TargetStrikeDamagePlus(u8),
    /// The target retainer on the host leaves it and becomes a minion of
    /// the host's controller representing `of`, its starting life the
    /// retainer's printed one, its life its counters, its text and the
    /// effects on it lost; `strength_at_life` (life, n): +n strength while
    /// it has that much life or more (Demdemeh; LSJ 20051116-1).
    TargetRetainerRepresents {
        of: &'static crate::state::Represent,
        strength_at_life: (u8, i8),
    },
    /// The calling vampire, still in play, burns n blood if its referendum
    /// is held and fails (The Final Nights; rules-qa 43.1).
    CallerBurnsBloodIfReferendumFails(u8),
    /// Rider: its controller burns 1 pool per counter on this card (Sabbat
    /// Threat's threat counters).
    BurnPoolPerCounter,
    /// The chosen minion's controller gets n votes per Red List minion in
    /// play in this referendum, cast on a side of their choosing
    /// (`Choice::CastGrantedVotes`; Trumped-Up Charges).
    ChosenControllerVotesPerRedList(u8),
    /// The target minion is no longer Red List (`Engine::lift_red_list`;
    /// Priority Shift).
    TargetNoLongerRedList,
    /// On an equipment: the play's target minion is its bearer, the equip
    /// directed at another Methuselah's (Bloodstone; LSJ 20090824).
    EquipOntoTarget,
    /// On an equipment: the successful action equipping it unlocks the
    /// acting minion during the next discard phase (Powder of Rigidity).
    EquipActionUnlocksAtDiscard,
    /// The opposing minion cannot play cards requiring these Disciplines
    /// for the rest of the combat, the mode played (Powder of Rigidity;
    /// rules-digest D29).
    OpposingBarredDisciplines(&'static [&'static str]),
    /// The opposing minion, a werewolf (an ally of the label, rules-qa
    /// 124.4) as it resolves, gets -n strength this combat (Powder of
    /// Rigidity).
    OpposingWerewolfStrengthMinus(u8),
    /// Search for a master Discipline card (`library_only`: library only,
    /// else library or ash heap) and put it on the target or host
    /// (`Interrupt::DisciplineSearch`; Deviki Prasanta, Husamettin).
    SearchDisciplineMaster { to_target: bool, library_only: bool },
    /// Each ready vampire of the clan the player controls burns 1 blood, the
    /// target uncontrolled vampire gains as much (Bay and Howl).
    OwnReadyOfClanBloodToUncontrolledTarget(&'static str),
    /// The player discards the whole hand, each card replaced (Deal with the
    /// Devil; rules-qa 122.40).
    DiscardOwnHandReplaced,
    /// Rider: the host vampire gains n blood from a hunting ground unless
    /// fed by one this turn (Trophy: Hunting Ground; rules-qa 6.5).
    HostHuntingGroundBlood(u8),
    /// The user picks own locations in play one at a time, each burned, a
    /// pass ending: the user gains 1 pool for each (Insurance Scam;
    /// `Interrupt::BurnLocationsForPool`).
    BurnOwnLocationsForPool,
    /// The user's library's top card burned; of this type, this card burns
    /// too (Glass Walker Pact).
    BurnOwnLibraryTopBurnSelfIf(crate::library::CardType),
    /// n blood from the target to a ready vampire of the clan, any
    /// Methuselah's, the user's pick as it resolves (Glass Walker Pact;
    /// `MinionPurpose::BloodFromTo`).
    TargetBloodToReadyOfClan { clan: &'static str, n: u8 },
    /// The target combatant can use this strike once this round (Warning
    /// Sirens' dodge; `Side::round_strike`).
    TargetRoundStrikeOnce(StrikeKind),
    /// The in-play vampire, another Methuselah's, the target uncontrolled
    /// vampire would contest, is this card's chosen; its controller the one
    /// it is against (Betrayer; RTR 19980928, LSJ 19990419).
    ChooseInPlayCopyOfTarget,
    /// Rider: the active Methuselah may burn n more pool to guess this
    /// card's chosen among their vampires, a right guess burning the card
    /// (Betrayer; `MinionPurpose::GuessChosen`).
    GuessChosenForPool(u8),
    /// n counters on this trophy as it is moved to a vampire (Trophy:
    /// Wealth; `Engine::trophy_moved`).
    CountersWhenAwarded(u8),
    /// Moved to a non-sterile vampire, this trophy becomes a vampire of its
    /// clan and sect under its controller instead, `born`, with a
    /// Discipline master search and `bank_blood` (Trophy: Progeny).
    AwardBecomesVampire {
        born: &'static crate::state::Born,
        bank_blood: u8,
    },
    /// n unpreventable damage, out of combat, on the acting minion and each
    /// retainer on it at once (Bloodstorm of Chorazin; LSJ 20090617-2:
    /// Ilomba's order its controller's).
    DamageActingAndRetainers(u8),
    /// After a successful bleed resolves, its target burns a library card for
    /// each pool it actually lost to it (Dirty Little Secrets; LSJ 19970224).
    BurnBledLibraryPerPoolLost,
    /// The player gains the Edge (Esteem; Sargon's optional gain).
    GainEdgeAsPlayed,
    /// After this combat, if it ends, each of its combatants still ready
    /// and a vampire goes to torpor; lost if it continues or a new one
    /// begins (Legacy of Power; RTR 20020501, LSJ 20021126).
    CombatantVampiresToTorporAfterCombat,
    /// n unpreventable environmental damage, out of combat, on the action's
    /// blocker (Psychomachia [DAI]).
    DamageBlocker(u8),
    /// No blood hunt is called for this action's diablerie (Rebirth).
    NoBloodHuntThisAction,
    /// The actor's latest action modifier resolved this action requiring
    /// this Discipline, from its owner's ash heap to the player's hand
    /// (Permanency [chi]; LSJ 20090103).
    ResolvedModifierToHand(&'static str),
    /// Put this card on the action's card in play (Permanency [CHI]).
    PutOnActionCard,
    /// Marker: the card this card is on, about to be burned, returns to
    /// this card's controller's hand instead (Permanency [CHI];
    /// `Engine::burn_card_in_play`).
    ReturnsHostCardToHand,
    /// After resolution, the action successful, 1 corruption counter on a
    /// minion of any Methuselah it is directed at, chosen then (Weigh the
    /// Heart [AUS][SER]; ANK 20180515).
    CorruptMinionOfTargetIfSuccessful,
    /// This combat, each round defaults to long range: the range long now
    /// unless set, and as each round begins unless a setter sets it (Fear
    /// of the Void Below [dai]; LSJ 20100709).
    LongRangeDefaultThisCombat,
    /// An optional press only usable to end combat, this round and each
    /// round of this combat (Fear of the Void Below [dai]).
    EndPressEachRoundThisCombat,
    /// The opposing minion's controller discards n at random in each
    /// round's normal strike resolution, this combat (Fear of the Void
    /// Below [DAI]).
    OpposingDiscardsAtRandomEachRound(u8),
    /// The next round, if any, only hand strikes, by either combatant
    /// (Grasp of the Python [SER]).
    NextRoundOnlyHandStrikes,
    /// The opposing minion cannot play cards of this label this combat
    /// (Immense Size: grapple cards).
    OpposingBarredLabelThisCombat(crate::library::Label),
    /// The aggravated damage of the opposing strike, pending, is treated
    /// as normal as it resolves: still aggravated for prevention (Ignore
    /// the Searing Flames [ser]; LSJ 20040812-2).
    StrikeAggravatedAsNormal,
    /// Prevent all aggravated damage of the opposing strike (Ignore the
    /// Searing Flames [dai]).
    PreventStrikeAggravated,
    /// Immune to aggravated damage this round, every source (Ignore the
    /// Searing Flames [DAI]; LSJ 20010627).
    ImmuneAggravatedThisRound,
    /// First strike with hand and melee weapon strikes this round (Silence
    /// of Death).
    HandMeleeFirstStrikeThisRound,
    /// The opposing minion chooses its strike first in this pair (Rapid
    /// Thought [CEL]).
    OpponentChoosesStrikeFirst,
    /// The canceled frenzy card's target, a combatant, gets an optional
    /// press only usable to end combat (Tranquility [DOM]).
    CanceledFrenzyTargetEndPress,
    /// A granted action's stealth for a sect, read live on the acting
    /// minion (Covenant of Blood: Camarilla -1); `except`: for every other
    /// sect (Imperial Decree: non-Camarilla -1).
    StealthForSect { sect: Sect, n: i8, except: bool },
    /// The target becomes of the acting vampire's clan as it resolves, no
    /// longer its own; held by the card put on it, undone as it leaves
    /// (Revelation of the Sire).
    TargetBecomesActingClan,
    /// The actor's city title (prince, baron or archbishop of a city, the
    /// one it claimed, read after the sect change listed before it, which
    /// the card then does not hold) makes this card a title card
    /// on it, baron of that city; no city title, nothing (Anarch
    /// Secession). Vlad Tepes, meeting the title as if, is baron of a
    /// made-up city, or of one held in play his player then chooses
    /// (`MinionPurpose::SecessionCity`; PIB 20150306).
    BaronOfActorCity,
    /// The vampire this card chose: its votes and ballots changed to this
    /// side (`ChangeTargetVotes` on `CardInPlay::chosen`; Distant Friend).
    ChangeChosenVotes(bool),
    /// As `ChangeChosenVotes`, the vampire forced to cast them
    /// (`CastTargetVotes`; Distant Friend [DOM][PRE]).
    CastChosenVotes(bool),
    /// As its unlock phase rider: the host burns n blood, an ally n life
    /// (burned at none); a vampire that cannot goes to torpor
    /// (Consignment to Duat).
    HostBurnsBloodOrLifeElseTorpor(u8),
    /// Burned by any effect, the card in play in this mode locks its host
    /// after ("lock the attached minion after this card is burned": Mind of
    /// a Killer [DEM]; owner, 2026-11-19).
    BurnedLocksBearer,
    /// Each pick of `Terms::MinionPicks` still present and qualifying loses
    /// its title (Inquisition).
    PicksLoseTitle,
    /// Each such pick takes n unpreventable damage, out of combat
    /// (Inquisition).
    DamagePicks(u8),
    /// Each such pick gets the lasting effect (Shared Nightmare).
    PicksLasting(Lasting, crate::state::Expiry),
    /// The card put in play passes to the Methuselah whose ash heap the
    /// `Terms::AnyAshPick` card came from (Lifeless Tongues).
    AshPickSeatTakesCard,
    /// Its user looks at the hand of this card's controller (Lifeless
    /// Tongues; `Engine::peek`).
    PeekCardControllersHand,
    /// The player takes control of the target card in play (an ally's card:
    /// the ally; Shepherd's Innocence [ani]).
    TakeControlOfTargetCard,
    /// The player takes control of every card in play requiring the
    /// Discipline; each equipment or retainer not on a vampire of theirs
    /// moves onto one they choose (Shepherd's Innocence [ANI]; LSJ
    /// 20080803-2). Directed at each other controller of one.
    TakeControlOfAllRequiring(&'static str),
    /// n blood from the `Terms::UncontrolledSourceAny` vampire, still
    /// there, to the target uncontrolled slot (Undue Influence [chi]).
    UncontrolledSourceBloodToTarget(u8),
    /// The target uncontrolled vampire, its blood at or above its
    /// capacity, to the player's ready region (Undue Influence [qui]).
    UncontrolledTargetToReadyIfFull,
    /// Rider effect: each Methuselah burns n pool, lost together (Sylvester
    /// Simms; rules-qa 118.2).
    EachMethuselahBurnsPool(u8),
    /// The player takes control of the host for good, moved to their
    /// ready region (out of torpor), once the change happens (Sonja Blue;
    /// `ControlTerm::ForGoodToReady`).
    StealHostToReady,
    /// As `PutOnActor`, put on after the play ("if this action succeeds"),
    /// "a vampire may have only one": still played, a second not put on, to
    /// the ash heap (rules-qa 99.2; Ritual Challenge).
    PutOnActorOnlyOne,
    /// If one of the prey's ready vampires is below capacity, n blood from
    /// the bank to one of them, the controller's pick, and n to the host
    /// (Doyle Fincher; `MinionPurpose::GainBlood`).
    PreyBelowCapacityVampireAndHostGainBlood(u8),
    /// n unpreventable damage on each combatant and n on each retainer they
    /// have, after the combat ends, by the user (Mariel, Lady Thunder; RTR
    /// 19970630); raised by Dam the Heart's River on a combatant (ANK
    /// 20170111); lost if the combat continues (RTR 20020501).
    CombatantsDamageAfterCombat(u8),
    /// The acting vampire employs the retainer matching the filter its
    /// player named in their ash heap as the action was declared
    /// (`Interrupt::NameOwnAshCard`'s `employer`), still there and
    /// employable: its requirements and cost as normal, at the version
    /// named with it (`CostThen::AshNamed`); an employ action (TOM
    /// 19960130; Patrizia Giovanni).
    EmployFromOwnAsh(CardFilter),
    /// Master-phase rider: the host's controller discards a hand card
    /// matching the filter, replaced at once, or the host locks
    /// (`Interrupt::LockOrDiscard`'s `of`; Pariah; at the unlock phase, a
    /// card's: Path of the Void).
    DiscardOfElseLockHost(CardFilter),
    /// Until the action ends, its acting minion cannot play combat cards
    /// requiring these Disciplines, by the mode played (Valerius Maior's
    /// attempt; `ActionCtx::combat_bars`).
    ActingNoCombatCardsRequiring(&'static [&'static str]),
    /// Its user takes control of this card in play, unless its controller
    /// discards a master card to keep it, the user's costs spent either
    /// way (Brothers Grimm; `Interrupt::MayDiscardToKeep`).
    TakeControlOfSourceUnlessKept,
    /// Put this card on the uncontrolled card its `Terms::PreySlot` named,
    /// still there (Brainwash).
    PutOnNamedSlot,
    /// The minion of the target Methuselah's uncontrolled region named as
    /// the action is announced burns n blood (Cairo Int'l Airport;
    /// `Interrupt::StealFromSlot`'s `burn`).
    BurnFromTargetSeatSlot(u8),
    /// Unlock-phase-end rider: unless its unlock was paid this phase, the
    /// host's controller moves this card onto a younger locked vampire, any
    /// Methuselah's; none, it burns (Kindred Society Games; RTR 19951017).
    MoveToYoungerLockedUnlessUnlockPaid,
    /// The acting minion burns X blood for +X stealth until the end of the
    /// turn (Forest of Shadows; `Terms::XBloodToOneAboveIntercept`).
    ActingBurnsXForStealthThisTurn,
    /// The other Methuselahs bid pool to keep its player in the game
    /// (`Interrupt::BoonAuction`): the high bid paid to them, the card in
    /// play against its bidder; no bid, it burns (Extremis Boon).
    BoonAuction,
    /// Its user steals X pool from this card's controller (Extremis Boon).
    StealPoolFromControllerX,
    /// Its controller gives n pool to the Methuselah this card is against
    /// (Extremis Boon).
    GivePoolToAgainst(u8),
    /// The card on the actor makes it of the clan its terms chose, the
    /// latest clan override governing (Clan Impersonation;
    /// `Engine::clan_override`).
    ActorClanFromTerms,
    /// The target Methuselah, or with `every` each other one, shows its
    /// player all but one hand card it keeps hidden
    /// (`Interrupt::HideOneCard`; Celestial Harmony).
    ShowHandButOne { every: bool },
    /// Show the top card of the target Methuselah's crypt; the actor burns
    /// or gains blood, or unlocks to bleed them next, by its clan and cost
    /// (The Portrait; `CryptBands`).
    RevealPreyCryptTopBands(&'static CryptBands),
    /// The uncontrolled card its `Terms::PreySlot` named, still there, to
    /// the bottom of its owner's crypt (a merged one's two cards, the
    /// advanced lowest; a created one burned), the cards on it burned, its
    /// blood `to_actor` to the acting vampire and the rest to its owner's
    /// pool (Memory's Fading Glimpse).
    UncontrolledToCryptBottom { to_actor: u8 },
    /// The card being played has no effect on this card's host
    /// (`GameState::immune_to`; Resilient Mind; LSJ 20031125, 20040729).
    HostImmuneToPlayed,
    /// Its user looks at the top n cards of the target Methuselah's library
    /// (Thin-Blooded Seer).
    LookAtTargetLibraryTop(u8),
    /// Its user looks at a card of their prey's uncontrolled region, picked
    /// (`Interrupt::LookPreySlot`; Harrod).
    LookAtPreyUncontrolled,
    /// The target loses the blood the action's hunt left on it
    /// (`ActionCtx::hunt_blood`), to the bank (Masquerade Endangered).
    TargetLosesHuntBlood,
    /// Rider: its controller may lock this card to move `blood` from the
    /// bank and a Master: Discipline card searched to a ready vampire of
    /// theirs (`Interrupt::MayLockForDisciplineSearch`; Path of Death and
    /// the Soul).
    MayLockForDisciplineSearch { blood: u8 },
    /// Unlock every infernal minion the user controls, not as the infernal
    /// unlock (Path of Evil Revelations; LSJ 20050228-2).
    UnlockControlledInfernal,
    /// `AttemptingIntercept` of X, the ability's terms (Powerbase: Berlin).
    AttemptingInterceptX,
    /// n counters per X onto this card (Powerbase: Washington, D.C.).
    AddCountersPerX(u8),
    /// The acting minion takes this card's counters in damage at once,
    /// unpreventable; combat ends if it leaves the ready region (The
    /// Spawning Pool).
    DamageActingNowPerCounter,
    /// The target to its controller's uncontrolled region (`banish_home`;
    /// Mistrust), not its owner's (`TargetToUncontrolled`).
    TargetToControllersUncontrolled,
    /// Each pick of `Terms::XMinionPicks` still qualifying abstains, as
    /// `Abstain` (Kindred Coercion [dom]; RTR 19991001).
    AbstainPicks,
    /// Each such pick abstains or has its votes changed to a side of its
    /// player's choice, pick by pick (`Interrupt::CoercedSide`; Kindred
    /// Coercion [DOM]; PIB 20131014).
    CoercePicks,
    /// Each vampire casting its votes in this referendum is locked, the
    /// player's own spared if `spare_own` (Disarming Presence).
    LockVampiresAsTheyVote { spare_own: bool },
    /// The referendum failed with an acting vampire of `sect`: up to n of
    /// its blood moved to the player (`Interrupt::MoveBloodUpTo`; Loyalist).
    ActingBloodToActorIfReferendumFails { up_to: u8, sect: Sect },
    /// The referendum passed: the calling vampire's controller burns n pool
    /// after its effects (Treachery; LSJ 20090115-2).
    CallerBurnsPoolIfPasses(u8),
    /// At the tally, each Methuselah but the caller's controller with a
    /// cast in favor burns n pool (Treachery [PRE]; RTR 20010711).
    TallyPenaltyFavorOthers(u8),
    /// The target locks as the action ends if the referendum passed, still
    /// ready (Under the Skin [AUS][PRE]).
    LockTargetAtEndIfReferendumPasses,
    /// The bled Methuselah discards one of the top n cards of their library
    /// matching `of`, the player's choice (Scrying of Secrets [AUS]).
    BledDiscardsFromLibraryTop { n: u8, of: CardFilter },
    /// The action successful, a card its actor played during it moves from
    /// the player's ash heap to hand (`Interrupt::PlayedCardToHand`; The Art
    /// of Memory; LSJ 20031112, 20041115).
    PlayedCardToHandIfSuccessful,
    /// Unlock rider: every minion of this card's name its controller
    /// controls locks (Marijava Thuggee).
    LockOwnCopies,
    /// The host gains a level of the Discipline chosen (`Terms::AnyDiscipline`)
    /// until its controller's next unlock phase (Vial of Elder Vitae).
    HostChosenLevelUntilUnlock,
    /// As `StoreOneFromHand`, the card's cost paid by the acting vampire and
    /// its Methuselah as it is stored, only payable ones offered
    /// (Inscription).
    StoreOneFromHandPaid(CardFilter),
    /// Marker: its bearer, a vampire, uses the card on it as if from hand,
    /// as if with `discipline` (the basic mode only, `superior`: either),
    /// free, no play counted against it; burned as it is used
    /// (Inscription; ANK 20180627-1, PIB 20121014).
    BearerUsesStoredAsIf {
        discipline: &'static str,
        superior: bool,
    },
    /// Its user shuffles the top n cards of their library, the rest in place
    /// (Anatole, Prophet of Gehenna).
    ShuffleLibraryTop(u8),
    /// Success: its player searches their library for a card of the
    /// filters, puts it in play paying its pool cost, its requirements
    /// ignored, then shuffles (Bindusara; ANK 20200810).
    SearchPutInPlayPaid(&'static [CardFilter]),
    /// Rider: each ready vampire of the clan, any Methuselah's, burns n
    /// blood (Damaskenos).
    ReadyOfClanBurnBlood { clan: &'static str, n: u8 },
    /// Rider: each ready vampire of the host's controller's prey with an
    /// effective title of this class burns n blood (Sela G2).
    PreyReadyTitledBurnBlood { title: TitleClass, n: u8 },
    /// The user gains pool equal to the target card's cost, pool or blood,
    /// less its controller's standing location reduction, read before it
    /// burns (Dominique; LSJ 20061207, LSJ 20091124).
    GainPoolTargetCardCost,
    /// Strike rider, after its `Strike`: once it lands, no prevention from
    /// equipment this round (Personal Scourge;
    /// `Side::no_equipment_prevention`).
    EquipmentProofStrike,
    /// The strike chosen does +X damage, of its kind (Eldritch Glimmer).
    StrikePlusX,
    /// The opposing minion's controller discards n cards at random, not
    /// replaced until after combat (Masque of Judas [AUS][OBF]).
    OpposingControllerDiscardsAtRandomHeld(u8),
    /// The player discards a card of their choice from the opposing
    /// minion's controller's hand, replaced as usual (Lessons in the Steel
    /// [AUS][FOR]).
    OpposingControllerDiscardsChosen,
    /// Each ready vampire the player controls gains the blood on the vampire
    /// burned: the actor's opposing combatant's as it burned, else the
    /// latest diablerized victim's before its blood was taken (Ritual of the
    /// Bitter Rose; LSJ 20020411, LSJ 19970410).
    ReadyVampiresGainBurnedBlood,
    /// The acting minion burns one of its seduction counters (Makarios).
    BurnActorSeduction,
    /// The target combatant gets 1 optional maneuver usable in any round of
    /// this combat (Soldat).
    TargetCombatManeuver,
    /// The user's vampire burns X+n blood, X its terms' (Spiridonas).
    ActorBurnsBloodXPlus(u8),
    /// The acting vampire steals all the life of the target retainer, as
    /// blood, the retainer burned with none left (Virgil).
    StealTargetRetainerLife,
    /// At success: a random card of the target Methuselah's hand to their
    /// ash heap, the library card of it named as the action was declared
    /// (`ActionCtx::ash_named`) to their hand; either gone, nothing
    /// (Imogen).
    ExchangeRandomHandForNamedAsh,
    /// The host burns the blood the card played costs, pool and blood, as
    /// its player pays it, burned as the as-played window takes the use
    /// (Watenda).
    HostBurnBloodPlayedCost,
    /// Move X counters (the terms') from this card to the uncontrolled
    /// target, over capacity too (Heartblood of the Clan; rules-qa 28.3).
    CountersXToUncontrolledTarget,
    /// The card's chosen minion, still in play, burns n blood (an ally
    /// life) (Baleful Doll).
    ChosenBurnsBlood(u8),
    /// Marker: as this card burns, its chosen minion, still in play, burns
    /// n blood or life (Canopic Jar [SER]; rules-qa 125.142's shape).
    BurnedChosenBurnsBlood(u8),
    /// The ability's user burns n life if the action is blocked and its
    /// combat begins (Brigitte Gebauer; LSJ 20010716).
    UserBurnsLifeIfBlockCombat(u8),
    /// At success: X counters (named as the action was announced,
    /// `Interrupt::ActionX`) burned from this card, the acting vampire
    /// gaining as many blood (The Ghouls of Plaza Morería).
    CountersXToActorBlood,
    /// At success: the retainer of the user's ash heap named as the action
    /// was announced onto the target vampire, put in play (inferior, no
    /// cost), with n pathos counters (Ambrosius, The Ferryman).
    AshRetainerOntoTarget(u8),
    /// n blood from the `Terms::PreySlot` card, still there, to the
    /// player's pool (The Trick of the Danya).
    UncontrolledSourceBloodToPool(u8),
    /// The action card is removed from the game as it resolves, not if
    /// blocked (Summon Soul [NEC]; ANK 20170331).
    RemoveThisCardOnResolution,
    /// Up to n library cards of the player's ash heap shuffled into their
    /// library, picked one at a time (Summon Soul [NEC];
    /// `Interrupt::AshurPicks`).
    ShuffleAshIntoLibraryUpTo(u8),
    /// At success: the prey's uncontrolled card named as the action was
    /// announced (`ActionCtx::slot_steal`), still there, burned, the acting
    /// minion paying its blood X (the action's cost; short, nothing) and
    /// that X to the region's owner's pool; no burn from play (Gisela
    /// Harden; LSJ 20020208).
    BurnNamedSlotForItsBlood,
    /// The user's next master phase loses one master phase action, as an
    /// out-of-turn master card played (Chas Giovanni Tello).
    SpendOutOfTurnMaster,
    /// A random card of the targeted Methuselah's hand looked at; an
    /// equipment or retainer put on the acting minion, no cost or
    /// requirement, burned to its owner's ash heap when it cannot be held
    /// there; its owner replaces it (Darius Styx).
    RandomTargetHandCardOntoActor,
    /// A printed rider's: its controller's prey burns its library's top
    /// card; of the type, the host gains `blood` (Egothha).
    PreyBurnsLibraryTopHostGainsIf { of: CardType, blood: u8 },
    /// Strike rider: +n damage of the strike's kind if the opposing minion
    /// is an ally as it resolves (Coagulate Blood; TOM 19960225).
    StrikePlusVsAlly(u8),
    /// The actor's next hand or melee weapon strike this combat deals
    /// aggravated damage, spent dodged or not (Blood Agony [qui]).
    AggravatedNextHandOrMeleeStrike,
    /// The actor's melee weapon strikes deal aggravated damage this combat
    /// (Blood Agony [QUI]).
    AggravatedMeleeThisCombat,
    /// Strike rider: X more non-aggravated damage with the strike, Dam the
    /// Heart's River's bonus not added again (Eruption of Vitae [QUI]).
    StrikePlusNormalX,
    /// The actor's player discards X cards at random, each replaced
    /// (Eruption of Vitae [QUI]; rules-digest §3.22).
    ActorDiscardsXAtRandom,
    /// The diablerie waiting on this vampire is canceled, unsuccessful, the
    /// diablerist burning n blood (Crimson Fury [ani]; rules-qa 121.20).
    CancelDiablerie { diablerist_burns: u8 },
    /// The diablerist burns now; the diablerie goes on, the victim burned
    /// once and nothing gained (Crimson Fury [ANI]; LSJ 20011008).
    BurnDiablerist,
    /// The card put in play remembers the controller of the vampire the
    /// actor just burned (Draught of the Soul [AUS][QUI];
    /// `CardInPlay::against`).
    RememberBurnedController,
    /// The actor plays at once the non-ranged strike card named at
    /// `Terms::StrikeFromHand` as if ranged, with no as-played cancel window
    /// (Blood of the Cobra [QUI]; RTR 20010711, owner rules-qa 131.5).
    PlayStrikeFromHandAsRanged(&'static str),
    /// The opposing minion's hand strikes this round inflicting damage,
    /// prevented or not, deal it as much, normal, in strike resolution
    /// (King of the Mountain [FOR]; RTR 19970630).
    ReflectsHandDamageThisRound,
    /// The going-to-torpor step closed for both, combat ends once the
    /// damage lands, the torpor with it (Tortured Confession; LSJ
    /// 20010524, LSJ 20030710).
    CombatEndsAsDamageLands,
    /// The actor gains half the capacity, rounded down, of the prey's
    /// vampire it burned (Soul Stealing;
    /// `Requirement::ActorBurnedPreyVampire`).
    GainHalfBurnedPreyVampireCapacity,
    /// The target combatant gets a mandatory press, only usable to continue
    /// (Save Face; `Side::mandatory_press`).
    TargetMandatoryContinuePress,
    /// The target combatant gains n blood after combat if still ready
    /// (Save Face; `CombatCtx::after_combat_gain`).
    TargetGainsAfterCombat(u8),
    /// The opposing minion, ready after combat, gains back the blood or life
    /// it lost to damage this combat from the play on (Imposing Phantasm;
    /// rules-qa 122.97's precedent; ANK 20220525).
    OpposingRegainsLostAfterCombat,
    /// This round, the opposing vampire's combat cards giving it a maneuver
    /// or a press cost 1 more blood, and its strike cards if
    /// `strike_cards`, +1 once (Wave of Lethargy; ANK 20241106).
    OpposingCardsCostThisRound { strike_cards: bool },
    /// The actor equipped with the first weapon from the top of its
    /// player's library, free, contesting nothing, burned (or shuffled back
    /// if `shuffle_back`) as this combat ends if still in play; its
    /// requirements unmet, burned (Horrid Reality; TOM 19951212-1, RTR
    /// 20010711, LSJ 20001019).
    EquipFirstWeaponFound { shuffle_back: bool },
    /// Combat ends; the bottom vampire of the player's crypt enters ready,
    /// contesting nothing, with half its capacity in blood (all if `full`),
    /// and enters combat with the opposing minion, removed from the game as
    /// that combat ends (Illusions of the Kindred).
    IllusionaryCombat { full: bool },
    /// No vampire of the blocker's clan may block the acting vampire the
    /// rest of the turn (Clan Loyalty; `GameState::clan_block_bans`).
    BarBlockersClanThisTurn,
    /// The acting Methuselah's vampires cannot perform this action again
    /// this turn (Red Herring; `ActionCtx::nra_seatwide`).
    BarSameActionForOwnVampires,
    /// The actor takes the blocked action's combat instead, the action
    /// still blocked, the acting minion unlocked (Malleable Visage; the
    /// slave's path, advanced rules §5.7.2).
    ActorTakesBlockedCombat,
    /// The actor becomes the blocker, locked, the block resolved with it
    /// (Shilmulo Deception; LSJ 20050304, LSJ 20071210).
    ActorBecomesBlocker,
    /// A corruption counter on the blocker; at its capacity or cost, the
    /// player may steal it, no combat (Venenation; `corrupt_may_steal`).
    CorruptBlockerMayStealAtCapacity,
    /// The blocked employ or recruit succeeds, its entrant the blocker's,
    /// no combat; still blocked for its readers (Set's Call; LSJ 20090901,
    /// LSJ 20030701-2).
    BlockedActionSucceedsForBlocker,
    /// The card just put in play goes under the acting minion's
    /// controller's control (Extortion [SER]).
    ActingSeatTakesCard,
    /// Burn every card of this name its user controls (Extortion; LSJ
    /// 20010716).
    BurnCopiesYouControl,
    /// At a granted burn's resolution, the burned card's host burns n blood
    /// or life, an ally at none burned (Blood Clots [QUI]; rules-qa 73.5).
    BurnedCardHostLosesBloodOrLife(u8),
    /// Each ready vampire of the target minion's clan burns n blood, the
    /// clan read before the target burns (Dismemberment of Osiris).
    ReadyOfTargetClanBurnBlood(u8),
    /// The target Methuselah burns the Edge (Edge Vitiation [ser]).
    TargetSeatBurnsEdge,
    /// The target Methuselah discards n at random, burns the top `burn` of
    /// their library, then replaces (Feline Saboteur; ANK 20180725).
    TargetSeatDiscardsAtRandomBurnsTop { n: u8, burn: u8 },
    /// The ash heap pick to the player's ready region with 1 blood or life,
    /// its owner kept, locked if `lock`; an ally at its inferior version
    /// (Daemonic Possession; LSJ 20100204).
    AshPickToReady { lock: bool },
    /// The ash heap equipment moved onto the actor, no cost, at its inferior
    /// version, its owner kept, 3 pathos counters on it (Grasp the
    /// Ghostly; LSJ 20060209; `CardInPlay::pathos`).
    AshEquipmentMovedToActor,
    /// The card put in play remembers the card the action targets (Guard
    /// Duty's location; `CardInPlay::chosen_card`).
    RememberTargetCard,
    /// The host's controller burns the top n cards of their library
    /// (Condemnation: Betrayed [DAI], an unlock-phase rider).
    HostControllerBurnsLibraryTop(u8),
    /// The host's controller burns n pool (Condemnation: Doomed [DAI], a
    /// host-blocked rider).
    HostControllerBurnsPool(u8),
    /// One counter of this kind on the host (`Minion::counters`; Aziz,
    /// Unre, Gwen Brand).
    HostCounter(MinionCounter),
    /// The user gives n pool to the target minion's controller (Intisar).
    GivePoolToTargetController(u8),
    /// Entering play out of the uncontrolled region, it may equip a card of
    /// the filter from hand, its cost paid (`Interrupt::EquipFromHandOnEntry`:
    /// Jack Dawson).
    EquipFromHandOnEntry(CardFilter),
    /// One counter of this kind on the acting minion, as the granted action
    /// succeeds (Tegyrius's allegiance).
    ActorCounter(MinionCounter),
    /// One counter of this kind on the target minion, as the granted action
    /// succeeds (Theron's derangement).
    TargetCounter(MinionCounter),
    /// Entering play, its controller's predator takes control of it until
    /// that controller's next unlock phase, before any contest (Parmenides;
    /// `ControlTerm::UntilGiversUnlock`).
    ToPredatorUntilYourUnlock,
    /// The library cards of the ash heap named as the action is declared, up
    /// to n, into the library, shuffled after (Pochtli; LSJ 20010627).
    NamedAshCardsToLibraryShuffled(u8),
    /// The acting vampire's clan changed for good to the one named as the
    /// action is declared (Qadir ul-Ghani; `Interrupt::NameClan`).
    ActorBecomesNamedClan,
    /// The equipment the acting minion got by this action moved onto the
    /// target minion, a move and no equip (Reg Driscoll; LSJ 20050217).
    ActionEquipmentToTarget,
    /// From the political card's referendum on, no action modifier for the
    /// rest of the action (Blood Siege; LSJ 20001109).
    NoActionModifiersRestOfAction,
    /// Each ready vampire of the target Methuselah burns n blood, read as
    /// it resolves (Summon the Abyss).
    ReadyVampiresOfTargetSeatBurnBlood(u8),
    /// The target minion cannot block a vampire of the clan this turn, the
    /// acting vampire's clan read live (Destructive Secrets).
    TargetCannotBlockClanThisTurn(&'static str),
    /// Every ally in play locks, any Methuselah's; the action directed at
    /// each other controller of one (Wave of Insanity [DEM]; LSJ
    /// 20080809-1, RTR 20081119).
    LockAllAllies,
    /// This retainer takes no damage from its employer (Charnas the Imp; RTR
    /// 19941109).
    ImmuneToHostDamage,
    /// At the end of every turn, the host, locked, may burn n blood to
    /// unlock (Carrion Coffin).
    HostMayUnlockForBlood(u8),
    /// This round, n aggravated points on the user land as normal, still
    /// aggravated for every other reader (Death Pact; RTR 20111202).
    AggravatedPointsAsNormal(u8),
    /// The card put in play remembers its target Methuselah as `against`
    /// (Aggressive Tactics).
    RememberTargetSeat,
    /// The target minion locks and the action fails into a combat between
    /// it and the acting minion, at once (Brujah Frenzy; TOM 19950829).
    FailsIntoCombatWithTarget,
    /// Unlock-phase rider: each vampire of the clan the active Methuselah
    /// controls burns n blood, or is locked without it (Cultivated Blood
    /// Shortage).
    ActiveClanBurnsBloodElseLocked { clan: &'static str, n: u8 },
    /// Every Methuselah's ready vampire of the clan locks (Letter from
    /// Vienna).
    LockReadyOfClan(&'static str),
    /// The target vampire burns 1 blood and unlocks once every other hold
    /// on it is paid (Children of Osiris; rules-qa 121.105).
    TargetBurnsBloodToUnlock,
    /// The user looks at one vampire of the target Methuselah's
    /// uncontrolled region (Nosferatu Hosting).
    LookAtTargetSeatUncontrolled,
    /// Unlock-phase-end rider: unless this copy's unlock was paid this
    /// phase, its host is burned (Obsession).
    BurnHostUnlessUnlockPaid,
    /// This card moves onto the target minion, which it does not lock
    /// (Tragic Love Affair; rules-qa 49.4).
    MoveSelfToTarget,
    /// The target vampire's clan is this one while the card stays, its
    /// sect kept (Unacceptable Appearance; LSJ 19970703, rules-qa 126.3).
    TargetClanOverride(&'static str),
    /// The crypt card named from the player's ash heap as played, still
    /// there, held on the card put in play, out of play (Père Lachaise;
    /// LSJ 20040812).
    HoldNamedAshVampire,
    /// Master-phase-end rider: the held vampire with counters at its
    /// capacity enters the ready region with them as blood, and the card
    /// burns (Père Lachaise).
    HeldVampireToReadyAtCapacity,
    /// The other Methuselahs bid for control of the target, clockwise from
    /// the player's prey; the high bidder takes it, the two highest paying
    /// the player (Malkavian Time Auction; LSJ 20030604).
    AuctionAmongOthers,
    /// The card put in play contests the target card as if the same card,
    /// both face down (Political Seizure; LSJ 20010613).
    ContestTargetCard,
    /// The hand cards named as played, still in hand, enter play as
    /// clanless 1-capacity vampires of `sect` with their Discipline, no
    /// blood, at -1 stealth, barred from bleeds and political actions
    /// (Shock Troops; LSJ 20071001-1).
    NamedHandCardsToCreatedVampires { sect: crate::crypt::Sect },
    /// The target card's host burns n blood, what it has (Mehemet of the
    /// Ahl-i-Batin; LSJ 20010816).
    TargetCardHostBurnsBlood(u8),
    /// The target card's host gains its printed cost as blood, `no_cost`
    /// for a card printing none (Tara, The Hollow One).
    TargetCardHostGainsCostAsBlood { no_cost: u8 },
    /// The equipment entering play: its player removes a vampire of the
    /// clan of their ash heap, or of their uncontrolled region for the
    /// pool, from the game, or burns it (Reliquary: Shango Remains).
    EntryRemoveClanVampireOrBurn {
        clan: &'static str,
        uncontrolled_pool: u8,
    },
    /// This card moves onto the minion opposing its bearer as its windowless
    /// mode, used by the bearer; one that cannot have equipment burns it
    /// (Shackles of Enkidu; LSJ 19980831).
    BecomeOnOpposing,
    /// Marker of a windowless mode: the card keeps its printed type (Shackles
    /// of Enkidu, still an equipment: LSJ 20100527).
    KeepsCardType,
    /// Marker: the card's controller is the controller of the minion that
    /// used it while in play (Shackles of Enkidu; RTR 19960708).
    ControllerFollowsUser,
    /// +n strength for the rest of the combat, n more each new round (Fire
    /// in the Blood [POT]; copies add, advanced rules §1.15).
    StrengthGrowingThisCombat(u8),
    /// This round, as each strike resolution's damage lands, the opposing
    /// minion takes environmental damage as much as its strikes
    /// successfully inflict on the actor, with its own prevention (Blood of
    /// Acid; `Engine::stage_reflection`).
    ReflectsLandedStrikeDamageThisRound { aggravated: bool },
    /// Strike rider: the opposing vampire gains n blood after combat, not
    /// dodged, lost if the combat continues (Mercy for the Weak; RTR
    /// 19970630, RTR 20020501).
    OpposingGainsBloodAfterCombat(u8),
    /// Strike rider: its minion goes to torpor after combat, still ready
    /// then, lost if the combat continues or another begins (Mummify; RTR
    /// 19970630, RTR 20020501).
    ActorToTorporAfterCombat,
    /// One additional strike this round, `limited` the round's limited one,
    /// that strike alone at +n strength (Shadow of the Wolf; LSJ 19970331).
    AdditionalStrikeWithStrength { strength: u8, limited: bool },
    /// The burning vampire playing it goes to torpor instead, a diablerie so
    /// saved unsuccessful (Reform Body; LSJ 19970224, rules-qa 121.20).
    TorporInsteadOfBurning,
    /// The actor inflicts n more damage on the opposing minion, not strike
    /// damage, after the preventions, with its own (Twisting the Knife; LSJ
    /// 20020108, LSJ 20070930; `Engine::inflict_after_prevention`).
    InflictExtraDamage(u8),
    /// The actor's chosen strike canceled, the strike card's whole effect
    /// with it, and chosen again (Primal Instincts [AUS]; RTR 20040501).
    RechooseOwnStrike,
    /// The top card of the bled Methuselah's crypt removed from the game
    /// (Innocent Bystander).
    RemoveBledCryptTop,
    /// Flip a coin: heads, the action is unblockable; tails, the acting
    /// minion takes n unpreventable environmental damage (Walk through
    /// Arcadia).
    CoinFlipUnblockableOrDamage(u8),
    /// No more than n counters may be put on this card (Inveraray, Scotland;
    /// `GameState::counter_room`; LSJ 20040518).
    CountersCap(u8),
    /// A weapon's strike rider: +1 damage per counter on the weapon, its own
    /// strikes only (The Crimson Sentinel; LSJ 19980112).
    StrikePlusSourceCounters,
    /// A weapon's strike rider: its damage successfully inflicted on the
    /// opposing minion, a counter on it at that round's end, once a round
    /// (The Crimson Sentinel; LSJ 20020509, rules-qa 116.138).
    CounterAtRoundEndIfHit,
    /// "If a card played or controlled by another Methuselah would burn a
    /// location you control, you can instead burn" this ally (Guardian
    /// Ghoul; `Interrupt::MayBurnAllyForLocation`).
    MayBurnInsteadOfOwnLocation,
    /// A granted action's success: one counter from its target card to the
    /// card named as it was announced among those meeting the filter, if
    /// still there with room (Goth Band; `Interrupt::CounterDestination`).
    MoveTargetCounterToChosen(&'static [Requirement]),
    /// Increase the action's damage inflicted or blood burned by n
    /// (Gualtiero Ghiberti).
    ActionBurnPlus(u8),
    /// Inflict n unpreventable non-aggravated damage out of combat on the
    /// target minion (Kamiri wa Itherero, Horseshoes, Edged Illusion).
    UnpreventableDamageTarget(u8),
    /// Inflict n unpreventable non-aggravated damage out of combat on the
    /// acting minion (Car Bomb).
    UnpreventableDamageActing(u8),
    /// Inflict n unpreventable non-aggravated damage out of combat on the
    /// acting minion from an in-play ability (Frozen Object).
    UnpreventableDamageActingNow(u8),
    /// Inflict n unpreventable non-aggravated damage out of combat on the
    /// host of the target card (Illegal Search and Seizure).
    UnpreventableDamageTargetCardHost(u8),
}
