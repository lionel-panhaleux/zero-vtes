//! Play, target, host, rider, and printed requirement vocabulary
//! (`Requirement`).

use super::{AshPick, CardFilter, CostSource, Holding, LibraryOf, Recipient, TitleClass};
use crate::crypt::{Sect, Title};
use crate::library::CardType;

/// Legality predicates, the closed vocabulary, evaluated over the state and
/// context; a target predicate reads the candidate target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Requirement {
    /// On a rider: one copy per controller resolves it each turn (Army of
    /// Rats).
    OneCopyPerTurn,
    /// The acting minion, allies included, is not of this clan.
    ActorNotClan(&'static str),
    /// The actor is not Black Hand (Mateusz Kazimirski).
    ActorNotBlackHand,
    /// The Methuselah the action is at controls a ready ally (Preston
    /// Varrick).
    TargetSeatControlsReadyAlly,
    /// The Methuselah the action is at controls a ready minion (Fairuza).
    TargetSeatControlsReadyMinion,
    /// The Methuselah the action is at controls no ready vampire above this
    /// capacity (Zubeida).
    TargetSeatNoReadyCapacityAbove(u8),
    /// The printed vampire is in torpor (Lin Jun).
    SourceInTorpor,
    /// The modified minion is controlled by the printed vampire's
    /// Methuselah's predator (Lin Jun).
    ActorOfSourcesPredator,
    /// Printed: the modified minion is controlled by the printed vampire's
    /// Methuselah's prey or predator (Barth).
    ActorOfSourcesPreyOrPredator,
    /// Printed: the modified minion is a vampire of capacity n or less
    /// (Barth).
    ActorCapacityAtMost(u8),
    /// Printed: the opponent holds a title of one of these classes (Ellison
    /// Humboldt: princes).
    OpponentTitleIn(&'static [TitleClass]),
    /// The modified minion has this Discipline (Lin Jun).
    ActorHasDiscipline(&'static str),
    /// The actor is a vampire who can commit diablerie (Cloak of Blood,
    /// Amaranth).
    ActorCanDiablerize,
    /// The actor's initial strike of the round its [VIC] named (Liquefy the
    /// Mortal Coil).
    DiablerieStrikeRound,
    /// The minion opposing the actor is younger (Liquefy the Mortal Coil).
    CombatOpponentYounger,
    /// The actor is a crypt vampire, unique, no created one (Unleash the
    /// Hounds [VIS]).
    ActorCryptVampire,
    /// The actor just diablerized a vampire of capacity n or more (Blade
    /// Clot).
    DiablerizedCapacityAtLeast(u8),
    /// After a diablerie: the victim's capacity was more than twice the
    /// diablerist's (Subdued by the Blood; LSJ 20090415: before it).
    DiablerizedAboveTwiceDiablerist,
    /// The actor is a base vampire, unmerged (Epiphany).
    ActorUnmergedBase,
    /// The action targets a minion of this clan its player controls (Joseph
    /// Pander).
    DirectedAtOwnClan(&'static str),
    /// An ally is acting (Final Loosening [for]).
    ActingIsAlly,
    /// Its player controls another unlocked ready Anarch (Power of All).
    ControlsOtherUnlockedAnarch,
    /// The actor's hand strike just inflicted damage (Shoulder Drop).
    HandStrikeInflicted,
    /// Candidate: its action succeeded or fizzled this turn (Mustajib).
    TargetActedSuccessfully,
    /// Uncontrolled target: no card of this name on it (Cadet).
    SlotWithout(&'static str),
    /// The acting minion is Black Hand (Seraph's Second).
    ActingBlackHand,
    /// The acting minion is not Black Hand (Truth in Ink).
    ActingNotBlackHand,
    /// The acting minion is no Seraph (Seraph's Second).
    ActingNotSeraph,
    /// The minion attempting to block is Black Hand (Census Taker).
    AttemptingBlackHand,
    /// The ability's host is neither the acting minion nor the one
    /// attempting to block ("any other", Census Taker).
    HostNotInvolved,
    /// The actor (in a target filter, the candidate) is Black Hand
    /// (Recruitment Exercise, Shakar: the Hunt, Karif al Numair).
    ActorBlackHand,
    /// Its player controls a ready Black Hand vampire (a master card's
    /// "Requires a Black Hand vampire": Shakar: the Hunt).
    ControlsReadyBlackHand,
    /// Its player controls a ready Seraph (Watchtower: Four Ride Forth).
    ControlsReadySeraph,
    /// The minion attempting to block has at least this capacity (Kumpania).
    AttemptingCapacityAtLeast(u8),
    /// The minion attempting to block is an ally or a vampire younger than
    /// the acting one (Crocodile's Tongue).
    AttemptingAllyOrYounger,
    /// The minion attempting to block is a vampire younger than the acting
    /// one (Mélusine d'Anjou).
    AttemptingYoungerVampire,
    /// The target vampire has at least this capacity (Golconda).
    TargetCapacityAtLeast(u8),
    /// The target vampire has at most this capacity (Scourge of the
    /// Enochians).
    TargetCapacityAtMost(u8),
    /// The target is of the actor's clan (Grooming the Protégé).
    SameClanAsActor,
    /// The actor and the target are both of the sect (My Kin Against the
    /// World's Laibon).
    ActorAndTargetSect(Sect),
    /// The user has a minion in the current combat (Mob Connections).
    OwnMinionInCombat,
    /// Some minion attempts to block and needs intercept (WMRH Talk Radio).
    AnyAttemptNeedsIntercept,
    /// The host was in the combat that just ended and its opponent is not
    /// ready (Monster).
    HostCombatOpponentNotReady,
    /// As above, the opponent a vampire (Valerie Diaz).
    HostCombatOpposingVampireNotReady,
    /// Normal damage from the opposing strike is pending on the actor's
    /// side (Valerie Diaz, Opikun).
    StrikeNormalDamagePending,
    /// Normal damage from other sources than the opposing strike is pending
    /// on the actor's side (Valerie Diaz).
    EffectNormalDamagePending,
    /// The actor is an ally whose card matches (Mobile HQ).
    ActorAllyCard(CardFilter),
    /// The target minion is an ally whose card matches.
    TargetAllyCard(CardFilter),
    /// The action card played would target the player or theirs (Esprit de
    /// Corps; rules-qa 38.6, 77.12).
    PlayedActionCardTargetsYou,
    /// The card played is an action card at a minion or card of the user's
    /// with this label (Mobile HQ).
    PlayedActionCardAtYour(crate::library::Label),
    /// The host used at least n Disciplines to play cards during the action
    /// (Dabbler).
    HostUsedDisciplines(u8),
    /// The action's card, or granting card, requires this clan, or the
    /// action requires this Discipline (`ActionCtx::requires_discipline`)
    /// (Cappadocian Crypt); an empty Discipline: the clan alone (Keegan).
    ActionRequiresClanOrDiscipline(&'static str, &'static str),
    /// The action requires this Discipline (`ActionCtx::requires_discipline`;
    /// Amenophobis: "any successful action requiring Serpentis"), printed
    /// too (Allonzo Montoya's stealth).
    ActionRequiresDiscipline(&'static str),
    /// The Methuselah the action is directed at has the Edge (Amenophobis).
    TargetSeatHasEdge,
    /// The target has this Discipline (Powerbase: Munich).
    TargetDiscipline(&'static str),
    /// The player controls no vampire of this name, and has one in their
    /// crypt (The Mithraeum, London).
    NoVampireNamedButInCrypt(&'static str),
    /// The target is /Mithras/ or a Mithraic Mysteries member.
    TargetMithraic,
    /// The target is not a vampire of this name (Mithraic Cultist).
    TargetNotNamed(&'static str),
    /// The target is Anarch.
    TargetAnarch,
    /// The directed action targets a ready vampire of this clan the player
    /// controls (Yoruba Shrine).
    DirectedAtYourReadyClan(&'static str),
    /// The directed action targets a vampire of this sect the player
    /// controls, not the actor (Familial Bond: another Laibon).
    DirectedAtYourOtherOfSect(Sect),
    /// Printed: the directed action targets a vampire of this clan the
    /// vampire's controller controls, in torpor too (Delizbieta of the Dark
    /// Eyes).
    DirectedAtYourClan(&'static str),
    /// Printed: the directed action targets a minion the vampire's
    /// controller controls other than the vampire, any one target, in torpor
    /// too (Talley; RTR 20080808).
    DirectedAtYourOtherMinion,
    /// The referendum's terms chose a ready vampire of this clan the player
    /// controls (Yoruba Shrine).
    TermsChoseYourReadyClan(&'static str),
    /// A plain equip from hand, the acting minion not yet unlocked this way
    /// this turn (British Museum).
    PlainEquipFromHandOncePerTurn,
    /// The player's own action card costs blood (The Line: by a vampire),
    /// or blood or pool (The Shard), or is an equip (Ravnos Cache).
    OwnActionCardCosts(CostSource),
    /// The action under way is the player's, from an action card not put in
    /// play: bound for their ash heap (Epikasta Rigatos).
    OwnActionCardToAsh,
    /// On an ability: fewer than n of the controller's copies used it this
    /// phase (Split the Veil).
    FewerCopiesUsedThisPhase(u8),
    /// No action other than a mandatory one has been performed this turn
    /// (Khabar: Glory).
    NoOptionalActionThisTurn,
    /// An ally is in some Methuselah's ash heap (Psychophagia: ANK
    /// 20200420-3).
    AllyInAnyAsh,
    /// A minion card (a vampire or imbued crypt card, an ally card) is in
    /// some Methuselah's ash heap (Khazar's Diary; ANK 20200420-3).
    MinionInAnyAsh,
    /// At least n copies of this card's name are in play, anyone's (Spell
    /// of Life; LSJ 20090428).
    CopiesInPlayAtLeast(u8),
    /// The player's ash heap holds an ally matching one of these (Hel-Blá).
    AshHasAlly(&'static [CardFilter]),
    /// On an unlock-phase rider: the active Methuselah controls a vampire
    /// not of this sect, read as it resolves (Judgment: Camarilla
    /// Segregation; ANK 20181016).
    ActiveControlsNonSect(Sect),
    /// The target minion is not of this sect.
    TargetSectNot(Sect),
    /// The target is of this sect (Praetorian Backer).
    TargetSect(Sect),
    /// Minion target: a Red List minion (Big Game).
    TargetRedList,
    /// The target minion is not Black Hand (Shakar).
    TargetNotBlackHand,
    /// The actor's strike this round is with a gun it bears on which no
    /// ammo card was used this combat (Caseless Rounds; LSJ 20020425).
    StrikingWithUnloadedGun,
    /// The combatant using it strikes this round with the gun this card is
    /// on, no ammo used on it this combat (Magazine).
    StrikingWithItsGun,
    /// The Methuselah a Hold goes to controls no copy of it ("only 1") and
    /// has a card of the type it takes in their ash heap (D14, rules-qa
    /// 60.17).
    HoldRecipient(Recipient),
    /// Its controller's hand holds a copy of the card on this one (the
    /// Holds' discard).
    HandHasStoredCopy,
    /// The target minion is Black Hand (Black Hand Ritual).
    TargetBlackHand,
    /// The target vampire has not merged (Gift of Experience).
    TargetUnmerged,
    /// The opposing minion lacks this Discipline, read live (Waxen
    /// Poetica: "not usable against a vampire with Celerity").
    OpponentLacksDiscipline(&'static str),
    /// Minion target: not a Red List minion.
    TargetNotRedList,
    /// Minion target: not the action's blocker (The Status Perfectus).
    TargetNotBlocker,
    /// The target's controller is the action's target, its directed
    /// Methuselahs, or for an undirected one the actor's predator or prey
    /// (No Confidence).
    TargetAtActionsEnd,
    /// The vampire cast votes in the latest referendum, since the player's
    /// last turn (Tribunal Judgment).
    TargetCastVotes,
    /// Minion target: not the action's acting minion (Kateline Nadasdy's
    /// "non-acting vampire").
    TargetNotActing,
    /// Minion target: not the minion attempting to block (Palavra Sagrada).
    TargetNotAttempting,
    /// The action's blocker is an Anarch the player controls (The Status
    /// Perfectus).
    BlockerOwnAnarch,
    /// The action's blocker is a minion the player controls (Bar Último
    /// Trago).
    BlockerYours,
    /// The blocker is the player's, and the combat just ended was between
    /// it and the acting minion (Fast Reaction: not after the combat it
    /// queued).
    BlockerOwn,
    /// The opposing vampire's pending damage, as it stands, sends it to
    /// torpor (Decapitate [POT]).
    OpponentGoingToTorpor,
    /// The actor's own pending damage, as it stands, sends it to torpor
    /// (Undead Persistence [for]).
    ActorGoingToTorpor,
    /// The actor is not being burned or going to torpor by the damage
    /// pending on it (Decapitate [POT]).
    ActorNotGoingDown,
    /// The actor is not the blocker (Fast Reaction: "other than this
    /// vampire").
    ActorNotBlocker,
    /// The combat just ended was the blocker's with the acting minion, the
    /// blocker still ready (Hidden Lurker; LSJ 20100604-1).
    BlockerReadyAfterItsCombat,
    /// Target minion is controlled by the player.
    Controlled,
    /// Target minion has at least this much blood.
    BloodAtLeast(u8),
    /// Target seat is not the acting minion's controller (bleed redirects).
    NotActingController,
    /// Target seat is not the player.
    NotSelf,
    /// Target seat is not the player's prey: a bleed at the prey is the
    /// plain bleed already offered (Julia Prima's "any Methuselah").
    NotPrey,
    /// The card being played (as-played context) is a master card.
    PlayedCardIsMaster,
    /// The card being played was played by another Methuselah.
    PlayedByOtherSeat,
    /// Playable only on another Methuselah's turn (out-of-turn masters).
    NotOwnTurn,
    /// The current action is directed at the player.
    DirectedAtYou,
    /// The acting minion's controller is not the player's predator (Two
    /// Wrongs).
    ActingNotYourPredator,
    /// The current action is a bleed.
    IsBleed,
    /// The current action is a bleed against the acting Methuselah's prey
    /// (Enkil Cog): read live, a redirected bleed is not (rules-qa 50.3);
    /// a prey this bleed ousted still is (rules-qa 61.2).
    BleedAgainstPrey,
    /// The current bleed resolved for 1 pool or more (Ilonka; rulebook
    /// "Bleed").
    BleedSuccessful,
    /// The current bleed amount is at least this.
    BleedAmountAtLeast(u8),
    /// Blocks have been declined by all Methuselahs (state C).
    BlocksDeclined,
    /// Blocks were declined, the action unblocked since: from then until
    /// after its resolution (Ophidian Gaze [PRE][SER]: Voter Captivation,
    /// Freak Drive; ANK 20180909).
    AfterBlocksDeclined,
    /// Stealth is needed: a block attempt is pending with intercept at
    /// least equal to stealth (rules-qa 3.2). Waived by `waives_needed`.
    StealthNeeded,
    /// Intercept is needed: the actor is the attempting minion and stealth
    /// exceeds its intercept (rules-qa 3.2).
    InterceptNeeded,
    /// The actor minion is locked (wakes: "only usable by a locked vampire").
    LockedActor,
    /// The host of this card in play is below its capacity.
    HostBelowCapacity,
    /// Target vampire has not gained blood from a hunting ground this turn.
    NotHuntingGroundFed,
    /// The player controls a ready vampire with a title of these classes
    /// (Papillon).
    ControlsReadyTitled(&'static [TitleClass]),
    /// The player controls a ready vampire of these sects (Carfax Abbey).
    ControlsReadySect(&'static [Sect]),
    /// The player controls at least n ready vampires of this sect (Communal
    /// Haven: Cathedral's "between any two").
    ControlsReadyOfSect(Sect, u8),
    /// The host's controller has at least n pool.
    HostControllerPoolAtLeast(u8),
    /// The host of the card in play is locked.
    HostLocked,
    /// The host of the card in play has at least this much blood.
    HostBloodAtLeast(u8),
    /// The host holds at least n unlocked cards of this kind (Aye: "lock
    /// three of his Aye").
    HostHoldsUnlocked(Holding, u8),
    /// The host ally, its own card, is below its starting life (The Vozhd
    /// of Juiz de Fora).
    HostBelowStartingLife,
    /// The host has at most this much blood or life (Double Deuce).
    HostBloodAtMost(u8),
    /// The host of the card in play is in torpor (Fame's unlock rider;
    /// a host that left play with its Methuselah does not qualify).
    HostInTorpor,
    /// The host took no hunt action this turn (César Holfield).
    HostDidNotHunt,
    /// Its host announced no action this turn (Tori Longwood).
    HostAnnouncedNoAction,
    /// Card predicate: the vampire it is on is out of play (Descent into
    /// Darkness: never an ally, LSJ 20060124).
    HostOutOfPlay,
    /// Engine-checked at a successful bleed's printed riders: the bled
    /// Methuselah controls a ready titled vampire (Lubomira Hradok).
    BledControlsReadyTitled,
    /// The host's controller is the active Methuselah (Fear of Mekhet's
    /// "this vampire's unlock phase").
    HostControllerActive,
    /// The card's controller is the active Methuselah, wherever it moved
    /// (Houngan's "during your unlock phase").
    CardControllerActive,
    /// The host's controller put no Gehenna card in play this discard phase
    /// (Afifa, The Herald; `Seat::gehenna_put`).
    HostControllerPutNoGehenna,
    /// The host's controller holds the Edge (Lucina's unlock rider; an
    /// ability's own `HasEdge` reads its user's).
    HostControllerHasEdge,
    /// The player has a master phase action left (Tension in the Ranks).
    MasterPhaseActionLeft,
    /// The player holds at least n cards matching the filter.
    HandHas(CardFilter, u8),
    /// The actor is a vampire, not an ally.
    ActorVampire,
    /// The actor has a Discipline at superior to choose (Field Training:
    /// ANK 20180731-2).
    ActorHasSuperior,
    /// The actor is an imbued (a power: rulebook "Appendix: Imbued Rules"
    /// 3).
    ActorImbued,
    /// This card in play carries at least n counters (a rider with
    /// nothing to pay is not pending: Smiling Jack at 0 counters).
    CountersAtLeast(u8),
    /// This card's counters equal or exceed its host's blood, read live
    /// (Temptation; 0 against 0 too, LSJ 20010828-2).
    CountersAtLeastHostBlood,
    /// This card has n counters, the one its pending bleed gain adds
    /// included (Forward Momentum, `ActionCtx::momentum`).
    CountersWithBleedGainAtLeast(u8),
    /// This card has at most n counters (Powerbase: Madrid: "if this card
    /// has 3 or fewer counters").
    CountersAtMost(u8),
    /// Printed condition: its controller controls another ready vampire of
    /// these titles (Damian, Katarina Kornfeld; on a rider, Rosa Martínez).
    ControlsReadyTitledOther(&'static [TitleClass]),
    /// Printed: another ready vampire, any Methuselah's, holds one of these
    /// titles (Anastasz di Zagreb).
    OtherReadyTitled(&'static [TitleClass]),
    /// Printed: the vampire holds no card of this kind (Arriette Sylla: no
    /// Orun).
    SourceHoldsNone(Holding),
    /// Printed condition: its controller's predator controls more ready
    /// minions than they do (Khin Aye).
    PredatorMoreReadyMinions,
    /// Printed condition: its controller's prey has n pool or fewer
    /// (Üresség).
    PreyPoolAtMost(u8),
    /// The source's controller's prey controls a vampire not of this sect,
    /// in torpor too (Molly MacDonald: "a non-Camarilla vampire").
    PreyControlsVampireNotOfSect(Sect),
    /// The acting Methuselah's prey burned pool during this action
    /// (Věnceslava).
    PreyBurnedPool,
    /// The user controls at least n ready vampires following the path
    /// (Privileged Position).
    ControlsReadyOnPath(&'static str, u8),
    /// Printed condition: the action's target Methuselah controls a minion
    /// of these clans (Osvaldo Kühnemann).
    TargetSeatControlsClan(&'static [&'static str]),
    /// The minion target follows the path (Terrifying Visage).
    TargetFollowsPath(&'static str),
    /// The acting minion follows the path (Forward Momentum).
    ActingFollowsPath(&'static str),
    /// No combat is queued in this action (advanced rules 4.9.3: one at a
    /// time).
    NoQueuedCombat,
    /// The acting minion is an ally or a vampire younger than the actor
    /// (Confusion of the Eye [obf]).
    ActingAllyOrYounger,
    /// The current action is a hunt, a card's included (Kalyani; LSJ
    /// 20050720-2, rules-qa 72.1).
    IsHunt,
    /// The current action is the rulebook hunt (Zöe; rules-qa 72.2).
    RulebookHunt,
    /// Printed-modifier predicate: the action is a diablerie (Lisette
    /// Vizquel).
    IsDiablerie,
    /// The actor is not the acting minion (Yawp Court's Sabbat vampire).
    ActorNotActing,
    /// The acting minion is the user's ally or a vampire younger than the
    /// host (Abderrahim).
    OwnActingAllyOrYounger,
    /// The current action is a recruit or an employ (Frau Schädel).
    IsRecruitOrEmploy,
    /// The current action employs a retainer (Rosa Hernández).
    IsEmploy,
    /// An action to equip with a weapon card from hand (Adhiambo).
    IsEquipWeaponFromHand,
    /// An action to equip from hand (not from another minion) with a card
    /// meeting every filter (Forger's Hammer: a non-unique melee weapon).
    EquipFromHand(&'static [CardFilter]),
    /// An action to enter combat with a minion (Adhiambo).
    ActionEntersCombat,
    /// An action whose card puts a vampire in play (João Bilé: The Embrace).
    ActionPutsVampireInPlay,
    /// The opposing combatant is an ally (Entombment [obt], Carolina Vález).
    OpponentAlly,
    /// The opposing minion is an ally not a mortal (Harry Reese).
    OpponentNonMortalAlly,
    /// The player lacks the Edge ("unless you have the Edge").
    NoEdge,
    /// The action's card, or granting card, has this path icon (Sakura).
    ActionRequiresPath(&'static str),
    /// The acting minion is an ally of these subtypes (Gifts From
    /// Hereafter).
    ActingAllyOf(&'static [crate::library::Label]),
    /// The acting minion holds no card of this kind (Pallid: no Aye).
    ActingHoldsNone(Holding),
    /// The acting minion holds a card of this kind (Car Bomb: a vehicle).
    ActingHolds(Holding),
    /// The minion target is an ally of these subtypes (Fiorella, Burial
    /// Site Hunting Ground).
    TargetAllyOf(&'static [crate::library::Label]),
    /// The minion target is neither a vampire nor an ally of these subtypes
    /// (Heartrender); a retainer target is read by the card filter.
    TargetAllyNotOf(&'static [crate::library::Label]),
    /// The minion target is another copy of the actor (Gravebound Drone).
    TargetOtherCopyControlled,
    /// The acting minion is a vampire younger than the actor, which is
    /// about to enter combat with it as its blocker (Obedience).
    BlockingYoungerActing,
    /// The actor is about to enter combat with the acting minion, a
    /// younger vampire: by the action's resolution, blocks declined, or in
    /// the combat Psyche! queued (Obedience; rules-qa 55.7, 56.2, 88.10).
    FoughtByYoungerActing,
    /// The own minion in combat is another copy of the host (Gravebound
    /// Drone's prevention).
    OwnCombatantOtherCopy,
    /// The actor is an ally of one of these subtypes (Dance of the Dead).
    ActorAllyOf(&'static [crate::library::Label]),
    /// The minion attempting to block is another ally of the user's of one
    /// of these subtypes (Fiorella).
    AttemptingAllyOf(&'static [crate::library::Label]),
    /// The actor has chosen its strike, with no aim on it yet: one aim each
    /// strike (Target Vitals; rules-qa 62.1).
    NoAimYet,
    /// This card in play is unlocked ("you can lock this card to …").
    CardUnlocked,
    /// The player has the Edge ("if you have the Edge").
    HasEdge,
    /// The player's hand is not empty.
    HandNotEmpty,
    /// The user's crypt is not empty (Family Gathering, Wider View: RTR
    /// 20000501, LSJ 20070411-2).
    CryptNotEmpty,
    /// The target vampire is in torpor.
    TargetInTorpor,
    /// The target imbued is incapacitated (Bond).
    TargetIncapacitated,
    /// The target imbued holds n conviction cards or more (The Rose
    /// Foundation).
    TargetConvictionAtLeast(u8),
    /// The acting imbued holds n conviction cards or more (Expiate).
    ActorConvictionAtLeast(u8),
    /// The target vampire has hostage counters.
    TargetHostage,
    /// This card was not played before in this game.
    NotPlayedThisGame,
    /// "A Methuselah can play only 1 <card> in a game" (Retribution): not
    /// played by its player before, canceled included.
    NotPlayedThisGameBySeat,
    /// Not played this turn by anyone, a canceled play counting (Ashur
    /// Tablets).
    NotPlayedThisTurn,
    /// n or more other Gehenna events in play, checked at play only (PIB
    /// 20121031).
    GehennaInPlay(u8),
    /// At least n Gehenna cards other Methuselahs control in play
    /// (Becoming of Ennoia; checked as played, PIB 20121031).
    GehennaOfOthersInPlay(u8),
    /// No Gehenna card in play (Claudio Severino's unlock-phase toll).
    NoGehennaInPlay,
    /// Not while its player controls a copy (Raising the Portcullis; LSJ
    /// 20100129).
    OnePerMethuselah,
    /// The card being played has one of these labels and is played by the
    /// minion opposing this card's bearer (Sword of the Archangel: grapple
    /// or aim; Joumlon's Axe: grapple): engine-checked.
    PlayedLabeledByOpponent(&'static [crate::library::Label]),
    /// The card being played is played as a combat card by the minion
    /// opposing the user (Asguresh): engine-checked.
    PlayedCombatByOpponent,
    /// This weapon's strike resolution burned the opposing vampire this
    /// combat (Sword of the Archangel): engine-checked.
    WeaponBurnedOpponent,
    /// The card being played is a frenzy card played on a vampire of the
    /// clan the user controls (Meditative Grove): engine-checked.
    PlayedFrenzyOnYour(&'static str),
    /// The card being played is a frenzy card played on this card's host
    /// (Aye; LSJ 20051113): engine-checked.
    PlayedFrenzyOnHost,
    /// The card being played is a frenzy card played on the actor
    /// (Predator's Transformation [abo] reflex; LSJ 20051113): engine-checked.
    PlayedFrenzyOnActor,
    /// The actor burned a minion, any Methuselah's, in this combat or by
    /// this action, a diablerie's only before its blood hunt (Taking the
    /// Skin: Minion, RTR 19991206).
    ActorBurnedMinion,
    /// The actor burned a minion of its controller's prey, in this combat
    /// or by this directed action (Predator's Transformation [ABO]; ANK
    /// 20220507: a directed action that ends up burning an ally counts).
    ActorBurnedPreyMinion,
    /// The target is the minion this card is on (Haven Uncovered):
    /// engine-checked.
    TargetIsHost,
    /// The target vampire was chosen this turn by the ability's vampire
    /// (Lucinde, Alastor G7): engine-checked.
    TargetChosenByHostThisTurn,
    /// The acting minion is the one this card is on (Haven Uncovered's
    /// burn): engine-checked.
    ActorIsHost,
    /// The acting minion is this card's chosen one (Priority Contract):
    /// engine-checked.
    ActorIsChosen,
    /// The acting minion is among this card's chosen ones (Bloodlust):
    /// engine-checked.
    ActorAmongChosen,
    /// The actor is older than this card's host (Dive into Madness):
    /// engine-checked.
    ActorOlderThanHost,
    /// The actor is older than the card's chosen vampire (Emissary).
    ActorOlderThanChosen,
    /// The actor has not forced a vampire's cast yet this referendum
    /// (Mustafa: once each Toreador, "during the polling step", D7).
    ActorNotForcedYet,
    /// This card was not put in play this round of the combat ("not usable
    /// the round it is put in play", Molotov Cocktail): engine-checked.
    NotPlacedThisRound,
    /// Terms after the first: not the minion the first term chose (Public
    /// Vilification's "other vampires").
    NotFirstChosen,
    /// The referendum is the one this card's own political action calls to
    /// burn it (Tabriz Assembly's vote).
    ReferendumToBurnThisCard,
    /// The target minion is controlled by the user's prey.
    ControlledByPrey,
    /// The target card is controlled by the user's prey (Conquest of
    /// Humanity).
    CardControlledByPrey,
    /// The target card's controller controls more locations than the user
    /// (Vritra).
    CardControllerMoreLocations,
    /// Card target: controlled by the player's predator or prey (Smash and
    /// Grab [pot]: a location).
    CardControlledByPredatorOrPrey,
    /// The user controls n ready vampires of the clan.
    ControlsReadyClan(&'static str, u8),
    /// The user controls a ready vampire of the clan with blood (Chantry).
    OwnReadyClanWithBlood(&'static str),
    /// The acting minion is a vampire.
    ActingVampire,
    /// The acting minion is a monster (rulebook "Appendix: Imbued Rules" 4).
    ActingMonster,
    /// The acting minion is an imbued.
    ActingImbued,
    /// The host imbued holds n conviction cards or more.
    HostConvictionAtLeast(u8),
    /// The host imbued is incapacitated.
    HostIncapacitated,
    /// The host is a combatant of the combat under way (Abjure).
    HostInCombat,
    /// A minion in play grants every incapacitated imbued its cheaper
    /// recovery (Jennie "Cassie247" Orne's `Stat::GrantsImbuedRecovery`).
    ImbuedRecoveryGranted,
    /// The host may use a [REACTION] ability: ready, unlocked or woken, in
    /// another Methuselah's action (advanced rules §1.5.1; LSJ 20070403).
    HostMayReact,
    /// Target minion is a monster.
    TargetMonster,
    /// The opposing combatant is a monster.
    OpponentMonster,
    /// The opposing combatant is not infernal (Shame).
    OpponentNotInfernal,
    /// The opposing combatant is no vampire of capacity above n (Shame).
    OpponentCapacityAtMost(u8),
    /// The combat under way is between a monster and a mortal (Abjure).
    CombatMonsterVsMortal,
    /// The combat under way is between two monsters (Maman Boumba).
    CombatBothMonsters,
    /// The actor is a monster (Illuminate's granted action).
    ActorMonster,
    /// The actor holds a card of this kind (Lupe's vehicle).
    ActorHolds(Holding),
    /// The action's target minion is an imbued (Champion).
    ActionTargetsImbued,
    /// The card being played targets the actor (React with Conviction).
    PlayedTargetsActor,
    /// The card being played would take control of the actor (React with
    /// Conviction).
    PlayedTakesControlOfActor,
    /// "An imbued may burn only one <name> … each action": the host has
    /// used no copy of this card's name this action (Second Sight).
    HostNameUnusedThisAction,
    /// Printed: the action is not one to enter combat (Earl).
    ActionNotEnteringCombat,
    /// The combat under way comes from the action's success, not a block
    /// (Erick "Shophet125" Franco).
    CombatFromSuccess,
    /// The host's controller controls n ready imbued or more (Earl).
    HostControllerReadyImbuedAtLeast(u8),
    /// A locked host may use a [REACTION] ability: ready, in another
    /// Methuselah's action (Vigilance; LSJ 20070403).
    HostMayReactLocked,
    /// The acting minion is a vampire with capacity n or more (Monastery
    /// of Shadows).
    ActingCapacityAtLeast(u8),
    /// The acting minion is a vampire with capacity n or less (Victorine
    /// Lafourcade).
    ActingCapacityAtMost(u8),
    /// Another Methuselah's minion attempts to block and needs intercept
    /// (KRCG News Radio's paid half).
    OthersAttemptNeedsIntercept,
    /// The acting minion is of the clan.
    ActingClan(&'static str),
    /// The current action is undirected; in a printed modifier, the action
    /// performed (Castellan).
    ActionUndirected,
    /// Not the first action announced in this minion phase (Channel 10).
    NotFirstActionOfPhase,
    /// The user's ash heap holds a card requiring an Anarch, and their hand
    /// a card (Garibaldi-Meucci Museum).
    AnarchCardInAshAndHand,
    /// The combat is between a vampire of the sect the user controls and
    /// another of the sect (Garibaldi-Meucci Museum, Elysium: The Arboretum).
    SectCombatWithYours(Sect),
    /// Another Methuselah controls this card (a stealable location):
    /// engine-checked.
    OthersControlThisCard,
    /// It is the turn of this card's controller (The Rack): engine-checked.
    CardControllersTurn,
    /// The target card is on a minion the user's prey controls (Anarch
    /// Troublemaker).
    TargetOnPreyMinion,
    /// The player has at least n pool (a granted action costing pool is not
    /// declared unpayable).
    PoolAtLeast(u8),
    /// Combat: the round is at close range.
    RangeClose,
    RangeLong,
    /// The actor is in combat with the acting minion (Chiram's Hold).
    OpponentIsActing,
    /// Damage was successfully inflicted on the actor this round of its
    /// combat (Ecstatic Agony [AUS]).
    ActorDamagedThisRound,
    /// Combat: the first round.
    FirstRound,
    NotFirstRound,
    /// Combat: a previous round, at long range as it ended (Seren
    /// Sukardi).
    PreviousRoundLong,
    /// Combat: no damage was successfully inflicted on the actor in the
    /// previous round (Seren Sukardi).
    ActorUndamagedLastRound,
    /// Combat: both combatants are still ready, neither one removed from the
    /// game as it ends (Telepathic Tracking [AUS], Psyche!; LSJ 20031008).
    BothCombatantsReady,
    /// Both combatants are vampires of this sect (Alfred Benezri: "combat
    /// involving two other Sabbat vampires").
    BothCombatantsSect(Sect),
    /// Both combatants are vampires other Methuselahs than the user control
    /// (Sydnelson).
    BothCombatantsOthersVampires,
    /// Combat: the end-of-round window, no press to continue standing, no
    /// replacement yet (spec §4.9.1).
    CombatWouldEnd,
    /// The actor is ready (not being burned or going to torpor).
    ActorReady,
    /// Damage is pending on the actor: no prevention without damage to
    /// prevent (spec §4.5.1).
    DamagePending,
    /// Non-aggravated damage is pending on the actor (Soak).
    NonAggravatedDamagePending,
    /// Aggravated damage is pending on the actor (O Encourado).
    AggravatedDamagePending,
    /// Damage from gun strikes is pending on the actor (Kevlar Vest).
    GunStrikeDamagePending,
    /// Damage from any source but gun strikes is pending on the actor.
    NonGunDamagePending,
    /// This card was on the blocker when it blocked, not equipped after
    /// (Sniper Rifle; rules-qa 10.5).
    SourceHeldWhenBlocking,
    /// The card's controller controls its host (Vast Wealth; RTR 19951017).
    ControllerControlsHost,
    /// The card's host is ready (Shilmulo Tarot, Heart of Nizchetus).
    HostReady,
    /// The card's host is a vampire ("the vampire with this location":
    /// Palatial Estate; an ally gets nothing, rules-qa 60.17).
    HostVampire,
    /// The card's host is an ally (Chave de Braço's "or 1 life").
    HostAlly,
    /// No press to continue stands.
    NoContinuePress,
    /// The actor is the minion that blocked this action.
    ActorHasBlocked,
    /// The actor holds a title of one of these classes (effective title:
    /// contested or yielded titles do not qualify).
    ActorTitleIn(&'static [TitleClass]),
    /// The actor holds no title of these classes (Valerius; effective
    /// title).
    ActorTitleNotIn(&'static [TitleClass]),
    /// The actor belongs to one of these sects.
    ActorSectIn(&'static [Sect]),
    /// The actor's capacity is at least n.
    ActorCapacityAtLeast(u8),
    /// The current action is a political action.
    IsPolitical,
    /// The current action is not a political action (Smoke and Mirrors [obf]).
    NotPolitical,
    /// The polling step of a political action's referendum, not the blood
    /// hunt's ("during the polling step of a political action"; advanced
    /// rules §3.7.8.2).
    PollingStep,
    /// The polling step of any referendum, blood hunts included ("during a
    /// referendum": Aisha az-Zahra, the Kholos, Bribes; rules-qa 122.15).
    AnyPollingStep,
    /// The referendum is the one the actor's political action called
    /// (Queen Anne, Diana Iadanza).
    ActorCalledReferendum,
    /// Target vampire is not abstaining from this referendum.
    NotAbstaining,
    /// The actor is the acting minion.
    ActorActing,
    /// The current action succeeded, read after resolution; a fizzled
    /// action counts (ANK 20220218).
    ActionSuccessful,
    /// The action's cost, as paid after modifications, was 1 blood or more,
    /// whoever paid it (Cavalier; PIB 20150725, LSJ 20100315).
    ActionCostBlood,
    /// A vampire of the player's ash heap burned from play while
    /// controlled, with these superior Disciplines printed (Blessed
    /// Resilience; ANK 20210813); if `yours_since_last_turn`, burned while
    /// the player controlled it since their last turn ended (Augustus
    /// Giovanni; LSJ 20020429).
    OwnAshBurnedVampire {
        superior: &'static [&'static str],
        yours_since_last_turn: bool,
    },
    /// The current action did not fizzle: its effect happened ("after
    /// successfully equipping", Synner-G, Vulture).
    ActionNotFizzled,
    /// A combat occurred during the current action (Bravo).
    ActionHadCombat,
    /// Before after-resolution, or after a combat occurred during the current
    /// action (Pocket Out of Time [TEM]).
    ActionDuringOrHadCombat,
    /// The action successfully rescued a vampire from torpor, not one that
    /// fizzled (Ritual Goblet).
    RescuedFromTorpor,
    /// The current action is directed; in a printed modifier, the action
    /// performed (Castellan).
    ActionDirected,
    /// The current action is directed at every Methuselah this card
    /// remembers (`CardInPlay::against`), its host's controller aside
    /// (Shadow Cast [OBL]; LSJ 20100527, rules-qa 24.5).
    DirectedAtRemembered,
    /// The actor diablerised a vampire in this action, as the acting minion
    /// or a leave-torpor action's blocker (rules-qa 16.2).
    ActorDiablerised,
    /// The acting minion belongs to another Methuselah: an action of one's
    /// own minions is undirected (LSJ 20030214-2).
    ActingOtherController,
    /// The acting minion is the player's and is not the actor (Aline
    /// Gädeke).
    OtherActingControlled,
    /// The acting minion is the player's, the actor or not (Maila).
    OwnActing,
    /// No action, combat or referendum under way; the blood hunt and the
    /// post-resolution damage are in one (Heidelberg Castle; ANK 20171124,
    /// LSJ 20090722-2).
    NoActionUnderway,
    /// An action is under way, its combats included (Alvusia's strength).
    ActionUnderway,
    /// The player controls n ready vampires or more.
    ControlsReadyVampires(u8),
    /// "Requires a ready imbued": the player controls one (Angel of
    /// Berlin, The Church of Vindicated Faith, Moise Kasavubu).
    ControlsReadyImbued,
    /// "Requires a ready imbued in play": any Methuselah's (Blood Cult
    /// Awareness Network).
    ReadyImbuedInPlay,
    /// The acting minion belongs to one of these sects.
    ActingSectIn(&'static [Sect]),
    /// The acting minion holds a title of these classes, effective (The Art
    /// Hole: a primogen).
    ActingTitleIn(&'static [TitleClass]),
    /// The vampire with this text belongs to one of these sects (Marcus
    /// Vitel merged: "while he is ready and Sabbat").
    SourceSectIn(&'static [Sect]),
    /// The acting minion is not of this sect, an ally included (The Mole).
    ActingSectNot(Sect),
    /// The actor is a vampire in torpor, its action a torpor action: blocked,
    /// no combat, the blocker may diablerize (Rapid Healing, Movement of the
    /// Slow Body).
    ActorInTorpor,
    /// An action of the actor succeeded this turn, a fizzle too (Loner).
    ActorSucceededThisTurn,
    /// No other minion of the actor's controller announced an action this
    /// turn (Loner; LSJ 20060616-1: those controlled now).
    NoOtherOwnAttemptedThisTurn,
    /// The target card uses counters, blood or pool ones (Church of the
    /// Order of St. Blaise; PIB 20110712-1).
    TargetUsesCounters,
    /// A contract may be placed on the target minion (Iliana: "Contracts
    /// cannot be placed on Iliana").
    TargetTakesContracts,
    /// A vampire of the Methuselah the action is directed at successfully
    /// hunted since the user's last turn (Songs of the Distant Vitae
    /// [QUI]).
    DirectedSeatHuntedSinceYourLastTurn,
    /// The acting minion lacks this Discipline, read live (The Mole [cel]).
    ActingLacksDiscipline(&'static str),
    /// The Methuselah the action is directed at has cards in hand.
    DirectedHandNotEmpty,
    /// Target minion is controlled by the Methuselah the action is
    /// directed at (Alicia Cortez).
    ControlledByDirectedSeat,
    /// Target minion, or an ability's user, is not the vampire whose
    /// ability it is (Alabástrom, Lord Ashton).
    NotHost,
    /// The minion attempting to block is the player's and needs intercept
    /// (Oskar Anasov; rules-qa 3.2).
    YourAttemptNeedsIntercept,
    /// The acting minion is of this clan and is not the actor (Daria).
    OtherActingClan(&'static str),
    /// The host is unlocked (a lock cost).
    HostUnlocked,
    /// It is the player's turn (Kalinda).
    OwnTurn,
    /// The actor must hunt: no blood, or made to (Restricted Vitae).
    ActorMustHunt,
    /// The player has a discard phase action left.
    DiscardPhaseActionLeft,
    /// None of the player's minions announced an action this turn (NSA
    /// Trio).
    NoActionAnnouncedThisTurn,
    /// The player has played a master card this master phase (Nonu Dis).
    MasterCardPlayed,
    /// The current action requires an Anarch or makes its vampire Anarch
    /// (CrimethInc.; `ActionCtx::requires_anarch`).
    ActionRequiresAnarch,
    /// The player's library holds at least n cards (Liquidation; LSJ
    /// 20070901).
    LibraryAtLeast(u8),
    /// A minion of the active Methuselah has pox counters (Smallpox Griet).
    ActivePoxed,
    /// The player's ash heap holds at least n cards, burned vampires
    /// included (Marchesa Liliana; rules-qa 42.7).
    AshAtLeast(u8),
    /// No votes or ballots have been cast yet in this referendum.
    NoVotesCast,
    /// The referendum was called by a titled vampire of this sect, read now
    /// (T.J.).
    CallerTitledOfSect(Sect),
    /// Printed: the referendum's caller holds a title of these classes,
    /// effective (Samira).
    CallerTitleIn(&'static [TitleClass]),
    /// The action's referendum passed (Voter Captivation).
    ReferendumPassed,
    /// Target minion has cast votes or ballots in this referendum, still
    /// standing (Scalpel Tongue).
    HasCastVotes,
    /// Target minion is younger than the acting minion (lower capacity).
    Younger,
    /// The target is older than the actor (Stealing Years).
    TargetOlder,
    /// The actor is not voting in favor: votes against cannot join a cast
    /// in favor (Protected District).
    ActorNotVotingFor,
    /// Any one of these requirement lists holds in full.
    AnyOf(&'static [&'static [Requirement]]),
    /// The actor has no card in play of this kind ("only one vehicle"): no
    /// equip offered to a minion already holding one.
    ActorWithout(Holding),
    /// The actor holds fewer than n cards of this kind ("no more than two
    /// Dive into Madness").
    ActorHoldsFewer(Holding, u8),
    /// The actor holds at least n unlocked cards of this kind (Dusk Work:
    /// three Aye).
    ActorHoldsUnlocked(Holding, u8),
    /// The card being played is an action card targeting the actor
    /// (Supernatural Resistance): engine-checked.
    PlayedActionTargetsActor,
    /// The card being played requires none of these Disciplines in the mode
    /// used (Supernatural Resistance: not Celerity nor Potence).
    PlayedRequiresNone(&'static [&'static str]),
    /// The actor holds at least n cards of this kind (Neebi: three Aye).
    ActorHoldsAtLeast(Holding, u8),
    /// The player gained a victory point during the current action (Edge
    /// of the World): `GameState::action_vps`.
    GainedVpThisAction,
    /// The target minion has no card in play of this kind ("only one
    /// archetype").
    TargetWithout(Holding),
    /// The target's capacity or cost is at most twice the actor's unlocked
    /// cards of this kind (Exile [PRE]: Orun).
    TargetCapacityAtMostTwiceHeld(Holding),
    /// The target holds at least n cards of this kind (Transcendent Laibon).
    TargetHoldsAtLeast(Holding, u8),
    /// The target holds a title of one of these classes (Valerius;
    /// effective title).
    TargetTitleIn(&'static [TitleClass]),
    /// The target holds this very title (Calebros's "is the Prince of New
    /// York"; effective title).
    TargetTitle(Title),
    /// The target's title is under contest (Ephor).
    TargetTitleContested,
    /// The prey's ash heap holds two copies of a card (Giovanni del
    /// Georgio).
    PreyAshHasPair,
    /// The minion is an infernal vampire.
    ActorInfernal,
    /// The minion is a Seraph (`CryptCard::seraph`: Tattoo Signal).
    ActorSeraph,
    /// The action is an equip action (Hag's Wrinkles).
    IsEquipAction,
    /// The action's last combatants are both still ready (Pocket Out of
    /// Time; ANK 20220429).
    LastCombatantsReady,
    /// Another minion of this clan controlled by the same Methuselah fought
    /// the last combat and its opposing minion is still ready (Marie-Pierre;
    /// ANK 20221202).
    OtherOwnClanFoughtLastCombat(&'static str),
    /// No card of this name was played during this action ("X and Y cannot
    /// both be played on the same action": Into Thin Air, Lost in Crowds).
    NotPlayedThisAction(&'static str),
    /// The actor played no card of this name this action ("A vampire cannot
    /// play both Pack Tactics and Elder Intervention").
    ActorNotPlayedThisAction(&'static str),
    /// The player has n victory points or more (Momentum's Edge).
    VictoryPointsAtLeast(u8),
    /// This card in play was played in mode n (Condemnation: Mute's [DAI],
    /// its third).
    CardMode(u8),
    /// The player has n or more vampires in their uncontrolled region.
    UncontrolledAtLeast(u8),
    /// The player's ash heap holds a library card (The Sargon Fragment, Gear
    /// Up [nec]).
    OwnAshNotEmpty,
    /// Their prey's ash heap holds a library card (The Erciyes Fragments).
    PreyAshNotEmpty,
    /// Their prey's ash heap holds any library or crypt card (Victim of Habit).
    PreyAshAnyNotEmpty,
    /// The player controls no Great Beast (LSJ 20101130).
    NoGreatBeastControlled,
    /// No card is on this card in play ("only 1 card … at a time").
    StoreEmpty,
    /// The actor meets the requirements of the card at this index on this
    /// card and can pay for it (Delivery Truck; ANK 20180817), no copy of
    /// an earlier one (Aaron Fletcher).
    ActorMayEquipStored(u8),
    /// A card is on this card in play (Maabara).
    StoreNotEmpty,
    /// "Once each turn" on a rider: once in each Methuselah's turn per copy
    /// (Rebel).
    OncePerTurn,
    /// The target vampire is of none of these clans.
    TargetClanNotIn(&'static [&'static str]),
    /// The target lacks this Discipline at superior (lower-case tag), read
    /// live (Discipline master cards).
    TargetNotSuperior(&'static str),
    /// The target is another minion than the one acting.
    OtherThanActor,
    /// The target is another minion than the one playing the card
    /// (Netwar).
    OtherThanPlayer,
    /// The target is younger than the vampire whose ability it is, not
    /// the acting minion (Javier Montoya).
    YoungerThanHost,
    /// This card in play entered before the current turn (Puppet Master
    /// [DOM]).
    EnteredBeforeThisTurn,
    /// This card in play entered before the current action (Under My Skin).
    EnteredBeforeThisAction,
    /// The card in play whose ability this is is the player's:
    /// engine-checked.
    YouControlThisCard,
    /// Target minion is controlled by the player's predator or prey (Pit of
    /// Contemplation).
    ControlledByPredatorOrPrey,
    /// Target vampire's capacity is below this card's counters (Pit of
    /// Contemplation): engine-checked.
    TargetCapacityBelowCounters,
    /// The target vampire has no more blood than this card has counters
    /// (Form of Corruption): engine-checked.
    TargetBloodAtMostCounters,
    /// The target minion carries corruption counters, anyone's (Aniel).
    TargetCorrupted,
    /// The target minion carries the user's corruption counters
    /// (Revelation of Desire [SER]).
    TargetHasYourCorruption,
    /// At the maneuver, only to get to close range: the range is long (Slam
    /// [POT]); any other step, no condition.
    ManeuverToClose,
    /// The opposing minion has a weapon in play, else the superior is not
    /// chosen (Voracious Vermin [ANI]; rules-qa 22.3).
    OpposingWeapon,
    /// The actor is unlocked.
    ActorUnlocked,
    /// The actor may use equipment: not barred this combat (Form of the
    /// Bat) nor by its own card (Bone Shambler).
    ActorMayUseEquipment,
    /// Combat: the actor's strikes inflicted more damage on the opposing
    /// vampire this round than it took, environmental damage aside (Disarm;
    /// LSJ 20010812).
    InflictedMoreThisRound,
    /// The current action is not a bleed.
    NotBleed,
    /// The acting minion is younger than the actor (Redirection [dom]).
    ActingYounger,
    /// The current action recruits or employs one of these subtypes (Paths
    /// in Two Worlds).
    RecruitingSubtype(&'static [crate::library::Label]),
    /// The host of this card is attempting to block (Dogged Pursuit):
    /// engine-checked.
    HostAttempting,
    /// Another minion than the host is attempting to block (Gianni
    /// D'Angelo): engine-checked.
    AttemptingNotHost,
    /// The ability's user played this card (`CardInPlay::by`: Melange's
    /// acting minion, Ensconced's vampire): engine-checked.
    ActingIsBy,
    /// The bleed is against the controller of this card's host (Melange):
    /// engine-checked.
    BleedAgainstHostController,
    /// Combat: the opposing minion holds no card in play of this kind
    /// ("only one Disarm").
    OpponentWithout(Holding),
    /// Target: a minion in the combat, or its retainer, with damage pending
    /// (LSJ 20001114), not damage a Fortitude-proof strike inflicted to a
    /// Fortitude card (LSJ 20050628): engine-checked.
    TargetInCombatWithDamage,
    /// As `TargetInCombatWithDamage`, non-aggravated damage pending
    /// (Randall).
    TargetInCombatWithNormalDamage,
    /// Target: a weapon whose damaging strike its bearer may use now, its
    /// own requirements and limit read (Strike with Conviction's "weapon
    /// strike"): engine-checked.
    TargetWeaponStrikeUsable,
    /// The card being played is of this type (Hide the Mind).
    PlayedCardType(CardType),
    /// The card being played is not of this type (Touch of Clarity).
    PlayedNotCardType(CardType),
    /// The card played, in the mode played, requires a Discipline (Botched
    /// Move; rules-qa 38.4).
    PlayedRequiresAnyDiscipline,
    /// The card played, in the mode played, requires a Discipline or Virtue
    /// (Mundane).
    PlayedRequiresAnyDisciplineOrVirtue,
    /// The card being played requires this Discipline in the mode used,
    /// not its other Disciplines (PIB 20130704).
    PlayedRequiresDiscipline(&'static str),
    /// On a printed cost reduction: the card played or put in play matches
    /// (`PrintedCtx::card`).
    PlayedCard(CardFilter),
    /// Card target: on the minion in combat with the ability's host
    /// (Heroic Might): engine-checked.
    TargetOnOpposingCombatant,
    /// The current action was blocked (Freak Drive [FOR]).
    ActionBlocked,
    /// The seat has not played a superior Veil the Legions this turn.
    NoSuperiorVeilThisTurn,
    /// The target card is on the actor (Pack Alpha [ANI]).
    TargetOnActor,
    /// The combatant has damage pending from the opposing strikes (Rolling
    /// with the Punches [FOR]; LSJ 20001114).
    StrikeDamagePending,
    /// No reaction card was played this action, a canceled one counting
    /// (Perfectionist; LSJ 20070330).
    NoReactionPlayed,
    /// The card's host is not in the combat (Saulot's Guiding Wisdom).
    HostOutOfCombat,
    /// The host of the card in play is of this clan.
    HostClan(&'static str),
    /// The host of the card in play is of this sect (Transcendent Laibon).
    HostSect(Sect),
    /// The minion that blocked the current action holds a title of one of
    /// these classes.
    BlockerTitleIn(&'static [TitleClass]),
    /// The blocker is a non-Anarch vampire older than the actor, and both
    /// its controller's crypt and the actor's controller's hold a card
    /// (Bear-Baiting; RTR 20000501).
    BlockerOlderNonAnarchCrypts,
    /// The host of the card in play has this discipline (lower case: any
    /// level; upper case: superior).
    HostDiscipline(&'static str),
    /// Printed-modifier predicates (`GameState::printed_mod`) start here:
    /// the vampire whose text it is is ready.
    ThisVampireReady,
    /// The modified minion is an ally with any graft counters (Dr. Morrow;
    /// LSJ 20070306).
    ActorGraftedAlly,
    /// The opposing minion is of this clan.
    OpponentClan(&'static str),
    /// The opposing minion is not of this clan (Hazimel: "non-Ravnos").
    OpponentNotClan(&'static str),
    /// The opposing minion bears this name, any version (Elizabeth
    /// Dimitros: Hesha Ruhadze).
    OpponentNamed(&'static str),
    /// Printed: the modified minion is another Methuselah's than the
    /// printed vampire's (Legba).
    ActorOfOtherMethuselah,
    /// The opposing minion is younger / older than the modified minion.
    OpponentYounger,
    OpponentOlder,
    /// Printed: the opposing minion is Red List (Echo).
    OpponentRedList,
    /// Printed: the opposing minion is infernal (Righteous Endeavor).
    OpponentInfernal,
    /// Printed: the vampire's controller's prey controls a ready vampire
    /// with one of these titles (Suhailah).
    PreyControlsReadyTitled(&'static [TitleClass]),
    /// Printed: the action is directed at a card in play matching one of
    /// these (Bulscu: a location or an equipment).
    DirectedAtCard(&'static [CardFilter]),
    /// Printed: the vampire calls the referendum the votes are read in
    /// (Maldavis).
    SourceCalledReferendum,
    /// Printed: another vampire calls the referendum the votes are read in
    /// (Jezebelle).
    OtherCalledReferendum,
    /// Printed: the referendum the votes are read in, passing, gives a
    /// vampire a title of these classes (Jezebelle: "to declare a prince";
    /// `PrintedCtx::referendum_title`).
    ReferendumGrantsTitle(&'static [TitleClass]),
    /// Printed: the opposing minion is the one the vampire chose for its
    /// blocks until its controller's next unlock (Christopher Houghton;
    /// `GameState::unlock_marks`).
    OpponentMarkedForBlocks,
    /// The action equips its actor with an equipment card from hand bearing
    /// this label (Synner-G: electronic).
    IsEquipLabeledFromHand(crate::library::Label),
    /// The opposing minion is an ally or a younger vampire (Ragnar
    /// Nordstrom).
    OpponentAllyOrYounger,
    /// The opposing minion holds a title (effective title).
    OpponentTitled,
    /// The modified minion carries the printed vampire's Methuselah's
    /// corruption counters (Faruq Abd al-Qadir).
    ActorCorruptedBySource,
    /// The actor (for a printed modifier, the modified minion) is of this
    /// clan.
    ActorClan(&'static str),
    /// The actor is a Blood Brother of the acting minion's circle (Claiming
    /// the Body; LSJ 20020609: no circle, a circle of one).
    SameCircleAsActing,
    /// The actor, out of the combat, is a Blood Brother of its player's
    /// combatant's circle (Octopod, Three's a Crowd); `sanguinus`: the card
    /// requires Sanguinus, so Angelo is of any circle for it (pinned to the
    /// card's Disciplines by a test).
    SameCircleAsOwnCombatant {
        sanguinus: bool,
    },
    /// The minion opposing its player's combatant is still ready
    /// (Coordinate Attacks).
    OwnCombatantsOpponentReady,
    /// Major Boon: a bleed for 1 or more of another Methuselah, by a minion
    /// the player does not control, nobody burning pool in their place yet.
    BoonableBleed,
    /// Major Boon's burn: a bleed of its controller for 1 or more, nobody
    /// burning pool in their place yet.
    BleedAtYouUnboonedForOne,
    /// The acting minion is the host of this card (Loki's Gift).
    ActingIsHost,
    /// The acting vampire is of the clan the vampire whose ability this is
    /// is enslaved to (Raw Recruit's Gargoyle: `GameState::slave_clan`).
    ActingOfHostsMasterClan,
    /// A granted action's actor put the card in play or is a Blood Brother
    /// of its circle (Oppugnant Night).
    ActorOfByCircle,
    /// Its player controls another ready unlocked Blood Brother of the
    /// actor's circle (Camaraderie [SAN]).
    ControlsOtherReadyUnlockedSameCircle,
    /// Target filter: another Blood Brother of the actor's circle (Hive
    /// Mind, Slake the Thirst); uncontrolled, its printed circle;
    /// `sanguinus` as `SameCircleAsOwnCombatant`'s.
    TargetSameCircle {
        sanguinus: bool,
    },
    /// The actor is a Blood Brother with no printed circle (New Blood,
    /// Angelo: Unwholesome Bond, LSJ 20050927).
    ActorUnprintedCircle,
    /// Target filter: a vampire lacking at superior a Discipline the actor
    /// has at superior (Sanguine Instruction).
    TargetLacksActorSuperior,
    /// Target filter: an uncontrolled Blood Brother with no printed circle,
    /// in a circle of one (Unwholesome Bond, ANK 20211113).
    TargetCirclelessBloodBrother,
    /// The actor gained blood just before (`GameState::blood_gained`:
    /// Slake the Thirst).
    ActorGainedBlood,
    /// The vampire's controller, or the player, has at most n pool
    /// (Failsafe).
    PoolAtMost(u8),
    /// The vampire's controller controls an uncontested location / none.
    ControlsLocation,
    ControlsNoLocation,
    /// The vampire's controller controls a vampire in play of this name.
    ControlsVampireNamed(&'static str),
    /// The vampire's controller controls no ready unique (crypt card)
    /// vampire of this clan older than it (The Guardian).
    ControlsNoReadyOlderOfClan(&'static str),
    /// Printed: the vampire's controller controls at least n vampires of
    /// this clan, ready or in torpor, itself included (Al-Muntathir).
    ControlsOfClan(&'static str, u8),
    /// Printed: the vampire's controller controls no ready vampire with a
    /// title of these classes (Jezebelle).
    ControlsNoReadyTitled(&'static [TitleClass]),
    /// The current action is the player's, blocked, and no slave took its
    /// combat yet (rulebook "Slave").
    NoSlaveInstead,
    /// Printed: the vampire claims a title of these classes, its sect not
    /// read (Karen Suadela: her immunity keeps her sect through a Fall).
    ActorClaimsTitleIn(&'static [TitleClass]),
    /// Printed: the vampire has no title (Gerald Windham).
    ActorUntitled,
    /// The actor follows no path, printed, chosen or a Path card (The Path
    /// of the Scorched Heart: "a vampire can follow only one path").
    ActorFollowsNoPath,
    /// Printed: the card is played as a reaction (Scout Youngwood).
    PlayedAsReaction,
    /// Printed: the card is played in a strike mode, a dodge included
    /// (Antoinette DuChamp; rules-qa 42.2).
    PlayedInStrikeMode,
    /// Printed: the vampire has diablerized an older vampire (Smudge the
    /// Ignored: "after … for the first time").
    DiablerizedOlder,
    /// Printed: the vampire whose text it is is the acting minion (Nergal,
    /// advanced).
    SourceActing,
    /// Printed: the card is played as a combat card (Adana de Sforza); of
    /// several types, the type it is played as (PIB 20150924-2).
    PlayedAsCombat,
    /// The actor could have performed the action under way, every effect
    /// on it so far included (Mask of a Thousand Faces): not one equipment
    /// or a card in play grants (LSJ 20020926), its card within its
    /// requirements, modifiers within clan and Disciplines (RTR 19980623,
    /// RTR 20030519).
    MaskCapable,
    /// The target is not immune to Gehenna events (Blood Trade, Karen
    /// Suadela).
    NotGehennaImmune,
    /// No ready vampire is Black Hand, any Methuselah's (Fall of the
    /// Sabbat).
    NoReadyBlackHand,
    /// A vampire in play is Black Hand, any Methuselah's: one to choose
    /// (Hand Contract).
    BlackHandVampireInPlay,
    /// No vampire of this name is ready, any Methuselah's (Valkyrie).
    NoReadyNamed(&'static str),
    /// The Methuselah controls a locked minion (Elen Kamjian).
    ControlsLockedMinion,
    /// Target minion or card is controlled by another Methuselah (no combat
    /// with one's own minion).
    NotControlled,
    /// Target card in play is of this kind.
    TargetCard(CardFilter),
    /// Target card in play has no card of this name on it ("an equipment
    /// can have only one": Blood Tempering).
    TargetCardWithout(&'static str),
    /// Target minion is a slave, not freed (Defender of the Haven;
    /// `GameState::slave_clan`).
    TargetSlave,
    /// Target card is on a ready minion.
    TargetOnReadyMinion,
    /// The acting minion could hold the target card: none of its "only
    /// one" limits reached.
    ActorMayHoldTarget,
    /// Target minion is locked (Nathaniel Bordruff).
    TargetLocked,
    /// Target minion is a vampire, not an ally.
    TargetVampire,
    /// Minion target: has no `CardInPlay` entry (vampires, imbued, crypt/
    /// represented allies; Malkavian Time Auction's disjoint cover with Card).
    TargetHasNoCardInPlay,
    /// Target minion is an imbued.
    TargetImbued,
    /// Target imbued has had no conviction played on it this unlock phase
    /// (rulebook "Appendix: Imbued Rules" 2).
    TargetConvictionUnplayed,
    /// The current action is directed at a minion the player controls
    /// (Szlachta Bodyguard).
    DirectedAtYourMinion,
    /// As `DirectedAtYourMinion`, an ally (Screamer).
    DirectedAtYourAlly,
    /// The current action is directed at a card in play the player controls
    /// matching one of these (General Perfidio Díos: a location).
    DirectedAtYourCard(&'static [CardFilter]),
    /// The acting minion is controlled by the player's predator or prey
    /// (Screamer).
    ActingByPredatorOrPrey,
    /// In another Methuselah's minion phase: engine-checked
    /// (`Engine::in_others_minion_phase`).
    OthersMinionPhase,
    /// This card's minion (an ally's own card) is locked.
    CardLocked,
    /// The card being played is a strike card of the host's opponent:
    /// engine-checked (`Engine::played_strike_by_opponent`).
    PlayedStrikeByOpponent,
    /// The card being played is a strike or grapple card of the actor's
    /// opponent (Charismatic Aura): engine-checked.
    PlayedStrikeOrGrappleByOpponent,
    /// The card being played is the opposing combatant's (Botched Move).
    PlayedByOpposingMinion,
    /// The opponent's card would restrict the actor's strikes (Groundfighting):
    /// to hand strikes (a grapple, Immortal Grapple), or no equipment while
    /// it has a weapon (Drawing Out the Beast; LSJ 20050221): engine-checked.
    PlayedRestrictsStrikesByOpponent,
    /// The card being played is an aim, frenzy or grapple card of the
    /// actor's opponent (Bollix [pre]): engine-checked.
    PlayedAimFrenzyGrappleByOpponent,
    /// The actor is an unmerged advanced vampire (Legacy).
    ActorUnmergedAdvanced,
    /// The actor performed a political action whose referendum passed this
    /// turn (Antonio Delgado).
    ActorPassedReferendumThisTurn,
    /// The player has a vampire in their uncontrolled region (Lázár
    /// Dobrescu: LSJ 19990215).
    OwnUncontrolledVampire,
    /// The current action is directed at the host of this card (Zaire River
    /// Ferry): engine-checked.
    ActionTargetsHost,
    /// Minion target: entered play since the player's last minion phase
    /// ended (Chameleon; `Minion::entered_at`).
    TargetEnteredSinceYourLastMinionPhase,
    /// Minion target: entered play in the player's last influence phase
    /// (Legendary Vampire; `Minion::entered_at`).
    TargetEnteredInYourLastInfluencePhase,
    /// Card target: a weapon (Fast Hands).
    TargetWeapon,
    /// Minion target: an ally, or a vampire with capacity n or less
    /// (Approximation of Loyalty).
    TargetAllyOrCapacityAtMost(u8),
    /// Minion target: its controller has n pool or less, read live (From a
    /// Sinking Ship).
    TargetControllerPoolAtMost(i32),
    /// The card being played is played by an ally or a vampire with
    /// capacity n or less (Approximation of Loyalty [PRE]).
    PlayedByAllyOrCapacityAtMost(u8),
    /// The card being played is played by a vampire with capacity n or less
    /// (Lucita).
    PlayedByVampireCapacityAtMost(u8),
    /// The card being played is played by a vampire younger than the actor
    /// (Mithras G3).
    PlayedByYoungerVampire,
    /// No older ready untitled vampire of this clan and sect, any
    /// Methuselah's (Osebo Kholo).
    NoOlderReadyUntitled {
        clan: &'static str,
        sect: crate::crypt::Sect,
    },
    /// The player's ash heap holds a burned vampire (Redeem the Lost Soul).
    OwnAshVampire,
    /// Combat: the opposing minion is an ally being burned this round, in
    /// the end-of-round window (Orgy of Blood).
    OpposingAllyBurned,
    /// The player's ash heap holds a card matching the filter (Drozodny).
    OwnAshHas(CardFilter),
    /// The actor is no slave (Virstania's bleed).
    ActorNotSlave,
    /// No Methuselah's crypt is empty (Petra Resonance).
    NoCryptEmpty,
    /// The predator is not the prey, and each controls a ready vampire
    /// (Taunt the Caged Beast [ANI]).
    PredatorAndPreyReadyVampires,
    /// Seat target: the player's predator or prey (Josef von Bauren).
    TargetPredatorOrPrey,
    /// Seat target: a Methuselah with more pool than the player
    /// (Malabranca).
    TargetPoolMoreThanYours,
    /// Host rider: the host was blocked by an older vampire (Spleen,
    /// Georgio Gutterpunk): engine-checked.
    BlockedByOlder,
    /// Host rider: the host blocked an older vampire, the combat its block's
    /// (Padraic Conroy): engine-checked.
    BlocksOlder,
    /// Host rider: the referendum was held and failed, not canceled
    /// (Hellene Panhard): engine-checked.
    ReferendumFailed,
    /// The user controls the prince of this city, its effective title (The
    /// Louvre, Paris).
    ControlsPrinceOf(&'static str),
    /// Any time of the player's own minion phase, actions included
    /// (`Engine::in_own_minion_phase`; rules-qa 26.5).
    OwnMinionPhase,
    /// Target minion is controlled by the player's predator.
    ControlledByPredator,
    /// Target minion is controlled by the active Methuselah (Owain Evans).
    ControlledByActive,
    /// No combat is under way (War Ghoul).
    NotInCombat,
    /// The target's control is about to change to the acting Methuselah, by
    /// their action (Sound of a Breaking Oath: "an action to steal").
    TargetStolenByAction,
    /// The actor is in the combat under way (Lay Low's combat card, ANK
    /// 20261125).
    ActorInCombat,
    /// The current block has not been answered by continuing the action as
    /// if unblocked already (Crypt's Sons: once per block).
    NotContinued,
    /// No damage resolution step is under way (Vagabond Mystic, LSJ
    /// 20001111).
    NotInDamageResolution,
    /// This card has at least n life: a retainer's counters, an ally's own
    /// life.
    LifeAtLeast(u8),
    /// The actor is neither attempting to block nor the blocker (Underbridge
    /// Stray).
    ActorNotBlocking,
    /// The current action recruits a ghoul ally requiring a Tzimisce
    /// (Szlachta Assistant).
    RecruitingTzimisceGhoul,
    /// This card in play is its superior version (entered with mode 1).
    SuperiorVersion,
    /// This card in play is its basic version (entered with mode 0).
    BasicVersion,
    /// Target minion is another copy of the actor ally (Bone Shambler).
    TargetOtherCopy,
    /// Target minion is unlocked.
    TargetUnlocked,
    /// Target minion is an ally.
    TargetAlly,
    /// The target card is on a vampire (Far Mastery).
    TargetOnVampire,
    /// Target minion is an ally below its starting life (Vagabond Mystic;
    /// advanced rules 5.5.2).
    TargetAllyHurt,
    /// No block is being attempted in the current action, nor has one
    /// succeeded ("fail an action" after the as-announced window, ANK
    /// 20260316).
    NoBlockAttempt,
    /// Target minion is an ally or a vampire younger than the acting
    /// minion (Adisa).
    AllyOrYounger,
    /// The actor's opposing combatant is an ally of this subtype (Rowena).
    OpponentSubtype(crate::library::Label),
    /// The actor (printed: the modified minion) is an ally of this subtype
    /// (Jacob Fermor, Black Forest Base).
    ActorSubtype(crate::library::Label),
    /// The actor's opposing combatant is a vampire: a card naming the
    /// opposing vampire has no object in an ally (Taste of Vitae; advanced
    /// rules 5.5.1).
    OpponentVampire,
    /// The opposing minion is a vampire not older than the actor (Alpha
    /// Glint).
    OpponentVampireNotOlder,
    /// The actor's opposing combatant is not ready (Hell-for-Leather
    /// [obt]).
    OpponentNotReady,
    /// The actor's opposing combatant is still in play, not burned
    /// (Disarm, Pulled Fangs: a card put on it; rules-qa 75.1).
    OpponentPresent,
    /// The target Methuselah is about to be ousted, waiting on a Life
    /// Boon (`Seat::oust_pending`).
    TargetSeatOusting,
    /// The target Methuselah's ready titled vampire just left the ready
    /// region (Leadership Vacuum: `GameState::titled_left`).
    TargetSeatLostTitled,
    /// Rider: the active Methuselah is one the card remembers (`against`;
    /// Leadership Vacuum).
    ActiveIsAgainst,
    /// The user can give the target enough pool to stay in the game (1
    /// above what they owe) and keep 1 of their own (Life Boon).
    CanSaveTarget,
    /// The target Methuselah this card remembers is the active one (Life
    /// Boon).
    BoonTargetActive,
    /// A vampire in combat faces an opposing strike attempting aggravated
    /// damage, effective at this range (Rötschreck: RTR 19980928; a strike
    /// only, ANK 20220114; dodged or not, LSJ 20011005); any Methuselah's
    /// (LSJ 20080821: on the acting vampire, by the Yawp Court's player).
    CombatantFacesAggravatedStrike,
    /// The target is that vampire (Rötschreck: RTR 19980623).
    TargetFacesAggravatedStrike,
    /// The target minion is in the combat under way.
    TargetCombatant,
    /// Control of the target is about to change (`crate::control`).
    TargetControlAboutToChange,
    /// The target is the vampire a passed blood hunt is about to burn
    /// (`crate::control`).
    TargetHuntedToBurn,
    /// The target is about to enter combat: blocked or blocking, or fought
    /// by the action's resolution (blocks declined) or the combat Psyche!
    /// queued.
    TargetAboutToEnterCombat,
    /// The combat's acting side is a vampire the user controls, Deep Song's
    /// target included (Powerbase: Savannah; ANK 20230814).
    ActingCombatantYourVampire,
    /// The target minion has at most n blood (Jake Washington).
    BloodAtMost(u8),
    /// The target vampire committed diablerie since the user's last turn
    /// ended, the current turn counting (Carlton Van Wyk; LSJ 20020429).
    TargetDiablerieSinceYourLastTurn,
    /// The target vampire diablerized a vampire of the acting vampire's
    /// clan since the player's last turn (Community Justice; LSJ 20020429).
    TargetDiablerizedActorClanSinceYourLastTurn,
    /// The target burned a non-Red List vampire the user controlled, since
    /// the user's last turn ended (Rubicon; LSJ 20020429, 20090923).
    TargetBurnedYourVampireSinceYourLastTurn,
    /// The target follows no path, printed, chosen or a Path card ("a
    /// vampire can have only one path": Path of the Void; RTR 20250612).
    TargetFollowsNoPath,
    /// The target minion successfully bled for at least `min` since the
    /// user's last turn (its current turn counting; LSJ 20020429), the user
    /// bled if `against_you` (Public Enemy, Retribution).
    TargetBledSinceYourLastTurn {
        min: u8,
        against_you: bool,
    },
    /// The target minion is untitled (Public Enemy).
    TargetUntitled,
    /// The target minion is infernal (Public Enemy); uncontrolled, its
    /// printed card (Tend the Flock).
    TargetInfernal,
    /// The uncontrolled vampire is unique (Thicker than Blood).
    TargetUnique,
    /// No vampire of the uncontrolled vampire's name is in play, anyone's:
    /// it would not contest (Thicker than Blood, as Gather).
    TargetWouldNotContest,
    /// The actor is a slave (`CryptCard::slave`; Alvusia).
    ActorSlave,
    /// The actor is of the clan the card's player is enslaved to (Raw
    /// Recruit: "a vampire you control to whom this Gargoyle is enslaved").
    ActorIsBysMaster,
    /// The actor is not Red List (Public Enemy).
    ActorNotRedList,
    /// The actor blocked an acting vampire of this sect (Promise of 1528,
    /// as Obedience's `BlockingYoungerActing`).
    BlockingActingOfSect(Sect),
    /// The actor is the combat target of an acting vampire of this sect,
    /// blocks declined (Promise of 1528, as `FoughtByYoungerActing`).
    FoughtByActingOfSect(Sect),
    /// The actor is the minion target of a directed action of an acting
    /// vampire of this sect (Promise of 1528).
    TargetOfActingOfSect(Sect),
    /// The actor is chosen in the terms of the referendum under way
    /// (Promise of 1528).
    TermsChoseActor,
    /// The actor is the acting minion, blocked by a vampire of this sect,
    /// or about to fight one again in the combat Psyche! queued (Promise of
    /// 1528 as an action modifier; rules-qa 88.11).
    BlockedByVampireOfSect(Sect),
    /// The actor, ready, fought the combat just ended against a minion now
    /// not ready that had a contract choosing it as it began (Provision of
    /// the Silsila).
    ActorFoughtItsContractsMinion,
    /// Target minion, or vampire in the uncontrolled region, is of this
    /// clan (Thing).
    TargetClan(&'static str),
    /// The acting minion is controlled by the actor's predator
    /// (Instinctive Reaction, My Enemy's Enemy [AUS]).
    ActingByPredator,
    /// More than two Methuselahs are left in the game (My Enemy's Enemy
    /// [AUS]).
    MoreThanTwoLeft,
    /// The minion attempting to block is of one of these sects (Organized
    /// Resistance).
    AttemptingSectIn(&'static [crate::crypt::Sect]),
    /// The minion attempting to block is of this clan (Market Square).
    AttemptingClan(&'static str),
    /// The action was unsuccessful: blocked or failed (Neighborhood Watch
    /// Commander).
    ActionUnsuccessful,
    /// No Neighborhood Watch Commander has inflicted its damage this
    /// action.
    NoWatchDamageThisAction,
    /// No combat is queued (Psyche! [CEL]).
    NoCombatQueued,
    /// A vampire without this Discipline attempts to block, read live (The
    /// Kiss of Ra).
    AttemptingVampireWithout(&'static str),
    /// The bleed's current target has n or fewer pool (Foreshadowing
    /// Destruction [DOM]).
    BleedTargetPoolAtMost(u8),
    /// Target minion is of none of these subtypes (Shell Break).
    TargetSubtypeNotIn(&'static [crate::library::Label]),
    /// Target minion is unique (`GameState::is_unique_minion`; Shell
    /// Break).
    TargetUniqueMinion,
    /// The card being played is a minion card, not a master (Direct
    /// Intervention).
    PlayedCardIsMinionCard,
    /// The card being played is played by a minion holding no card of this
    /// kind (Mundane: no Orun).
    PlayedByMinionWithout(Holding),
    /// The card being played is played by the actor's predator or prey
    /// (Wash).
    PlayedByPredatorOrPrey,
    /// The card being played is played by a monster (Determine).
    PlayedByMonster,
    /// The actor has at least n blood, an effect burning it (ANK 20210226);
    /// on a card played, beyond its cost as paid (`play_options`).
    ActorBloodAtLeast(u8),
    /// The actor can attempt to block the current action, its lock aside,
    /// or is attempting already (`Engine::can_attempt_block`; ANK
    /// 20180623, LSJ 20010714-2).
    CanAttemptBlock,
    /// As `CanAttemptBlock`, ignoring prey/predator/target restrictions:
    /// any Methuselah but the acting one, every other bar standing (Eagle's
    /// Sight [AUS]; RTR 19950413, RTR 20020501).
    CanAttemptBlockAnyone,
    /// The actor may be locked or unlocked: a permission, not a requirement
    /// (Shadow Sentinel [OBL]).
    MayBeLocked,
    /// Seat target: the player's prey (Shroud of Decay [OBL]).
    TargetPrey,
    /// The target Methuselah is the user's predator (San Lorenzo de El
    /// Escorial).
    TargetPredator,
    /// Seat target: at least n cards in their ash heap, burned vampires
    /// included (Shroud of Decay [OBL]; rules-qa 42.7).
    TargetAshAtLeast(u8),
    /// Seat target: a minion in their uncontrolled region (San Lorenzo de
    /// El Escorial; D14).
    TargetHasUncontrolled,
    /// Seat target: the predator of the actor's predator (My Enemy's
    /// Enemy [AUS]).
    PredatorsPredator,
    /// Printed: the opposing minion is a vampire of one of these sects
    /// (Céleste Lamontagne).
    OpponentSectIn(&'static [Sect]),
    /// Printed: the opposing minion's controller controls a Gehenna card
    /// (Céleste Lamontagne).
    OpponentControllerHasGehenna,
    /// A vampire of this name is ready, any Methuselah's (Rurik Rakoczy).
    ReadyNamed(&'static str),
    /// A vampire of this name is in the controller's ready region (Viri,
    /// Zizi; rules-qa 73.7).
    OwnReadyNamed(&'static str),
    /// The actor is not sterile (Childe of the Revolution; rulebook
    /// "Traits").
    ActorNotSterile,
    /// In any Methuselah's master phase (Powerbase: Cape Verde):
    /// engine-checked.
    InMasterPhase,
    /// The active Methuselah is the player's prey (Donatello Giovanni).
    ActiveIsPrey,
    /// Minion target: not controlled by the player's predator.
    TargetNotOfPredator,
    /// The action under way has not failed (Andre LeRoux: not after a
    /// Spying Mission, PIB 20150612).
    ActionNotFailed,
    /// Printed: the action is neither a hunt nor one the vampire's own text
    /// grants (Black Annis).
    OtherNonHuntAction,
    /// The card played is not an out-of-turn one (Bleeding the Vine).
    PlayedNotOutOfTurn,
    /// The minion that blocked the action is not ready (Shadow Boxing
    /// [OBF][POT]).
    BlockerNotReady,
    /// No combatant has declared a strike: combat ends this round
    /// (Gianna di Canneto's damage; ANK 20211130).
    NoCombatEndsStrike,
    /// After a combat resulting from a block, not one the action's
    /// resolution began (Shadow Boxing [OBF][POT]; RTR 19970630).
    CombatFromBlock,
    /// No slave took the action's combat in its acting minion's place
    /// (Shadow Boxing [OBF][POT]; ANK 20200114).
    NoSlaveTookCombat,
    /// Printed: the Methuselah the action is directed at controls the
    /// source vampire (Sir Ralph Hamilton: "when bleeding Ralph's
    /// controller").
    TargetIsSourceController,
    /// Printed: the target Methuselah controls a ready minion of one of
    /// these clans, or (`not`) none (Queen Anne, Martin Franckel).
    TargetSeatControlsReadyClan {
        clans: &'static [&'static str],
        not: bool,
    },
    /// Printed: the target Methuselah controls a ready vampire of this clan
    /// younger than the vampire (Stravinsky).
    TargetSeatControlsYoungerReadyClan(&'static str),
    /// Printed: the target Methuselah controls a ready vampire of this
    /// sect, or (`not`) not of it (Cornelius Ottavio, Marcus Vitel).
    TargetSeatControlsReadySect {
        sect: Sect,
        not: bool,
    },
    /// Printed: the target Methuselah controls no ready vampire of this
    /// sect (Kestrelle Hayes).
    TargetSeatControlsNoReadySect(Sect),
    /// Any Methuselah the action is directed at controls a ready vampire
    /// with one of these titles (Maldavis: "a ready primogen"; Sela; PIB
    /// 20150526).
    TargetSeatControlsReadyTitled(&'static [TitleClass]),
    /// Printed: the target Methuselah controls a location, uncontested
    /// (Porphyry).
    TargetSeatControlsLocation,
    /// Printed: the action burns a location the vampire's controller
    /// controls (Hiram "Hide" DeVries).
    BurnsLocationYouControl,
    /// Printed: the vampire whose text it is holds one of these titles
    /// (Marcus Vitel).
    SourceTitleIn(&'static [TitleClass]),
    /// The other Methuselahs control at least n non-derivative hunting
    /// grounds (Poacher's Hunting Ground: one pick each).
    OthersHuntingGroundsAtLeast(u8),
    /// Card target: on a locked minion (Smear Campaign).
    TargetOnLockedMinion,
    /// Card target: on a minion not of this sect (Smear Campaign).
    TargetOnMinionNotOfSect(Sect),
    /// Card target: on a minion controlled by the player's predator or prey.
    TargetOnPredatorOrPreyMinion,
    /// Card target: not a card the filter matches (Smear Campaign).
    TargetCardNot(CardFilter),
    /// On a card's ability: its controller controls fewer copies of it than
    /// ready unique vampires of this clan (Emerald Legionnaire).
    FewerCopiesThanReadyOfClan(&'static str),
    /// The prey's uncontrolled region holds blood (Gemini), on a slot open
    /// to transfers with `transfers` (Solomon Batanea; Brainwash).
    PreyUncontrolledHasBlood {
        transfers: bool,
    },
    /// The Methuselah the bleed is directed at has n cards in their ash
    /// heap, burned vampires included (Trochomancy's removal).
    BleedTargetAshAtLeast(u8),
    /// Card target: on a minion the player controls (Threading the Path of
    /// Orpheus).
    TargetOnOwnMinion,
    /// Card target: played by another Methuselah (Threading the Path of
    /// Orpheus).
    TargetCardPlayedByOther,
    /// Target minion: not infernal (Warding the Beast).
    TargetNotInfernal,
    /// Target minion: a slave enslaved to the acting vampire's clan
    /// (Potio Martyrium).
    TargetSlaveOfActorClan,
    /// An ally burned from play is in an ash heap (Pressing Flesh; ANK
    /// 20200420-3).
    BurnedAllyInAnyAsh,
    /// The player's ash heap holds an ally or retainer burned from play
    /// since their last turn (Compel the Spirit; LSJ 20020429).
    OwnAshMinionCardBurnedSinceLastTurn,
    /// A unique vampire is in some ash heap, one the player controls no
    /// copy of (The Eternal Mask; ANK 20200420-3).
    UniqueVampireInAnyAsh,
    /// The minion this card chose is in play, the same incarnation (The
    /// Eternal Mask; LSJ 20070928-1, LSJ 20040726).
    ChosenInPlay,
    /// The actor's opposing combatant is not an ally of this subtype
    /// (Autonomic Mastery's "non-wraith ally").
    OpponentNotSubtype(crate::library::Label),
    /// The card being played is a frenzy card, the actor not barred from
    /// canceling one (Bliss; `Engine::frenzy_on`).
    PlayedFrenzy,
    /// Card target: a card giving a Discipline the actor lacks at superior
    /// (Absorb the Mind [MYT]; LSJ 20011205-2).
    TargetDisciplineNotSuperiorOnActor,
    /// No card on the actor's opposing combatant meets these card-target
    /// requirements (Absorb the Mind [MYT] with nothing to take).
    OpponentHoldsNoCard(&'static [Requirement]),
    /// Card target: on another Blood Brother of the actor's circle;
    /// `sanguinus` as `SameCircleAsOwnCombatant`'s (Clockwerx).
    TargetOnSameCircle {
        sanguinus: bool,
    },
    /// Target minion: not controlled by the controller of the minion
    /// opposing the actor in combat (Blissful Agony [VAL]).
    TargetNotOfOpposingController,
    /// Target minion: younger than the minion playing the card, not the
    /// acting one (Knotted Cord by a reacting infernal): engine-checked.
    YoungerThanPlayer,
    /// The action is directed at the card this card is on (Ensconced).
    DirectedAtCardItIsOn,
    /// The actor blocked an acting ally (Gift of Sleep, as
    /// `BlockingActingOfSect`).
    BlockingActingAlly,
    /// The actor is about to fight an acting ally, blocks declined or a
    /// combat Psyche! queued (Gift of Sleep, as `FoughtByActingOfSect`).
    FoughtByActingAlly,
    /// The actor is the acting minion about to fight an ally: its blocker,
    /// its rush's target, Psyche!'s opponent (Gift of Sleep).
    FightsAlly,
    /// The action was taken with an action card bound for its player's ash
    /// heap as the action ends (Hay Ride; `Engine::action_card_to_ash`):
    /// engine-checked.
    ActionCardToAsh,
    /// The actor is unlocked to lock as the effect, a woken one not (Hide
    /// the Heart [VAL]; ANK 20230817).
    ActorUnlockedToLock,
    /// The actor is the minion attempting to block, intercept needed or not
    /// (Strix [str]: "even if intercept is not yet needed", rules-qa 3.2).
    ActorAttempting,
    /// The minion attempting to block is a vampire of the clan the actor is
    /// enslaved to, read live (Voices of the Castle [vis]; rules-qa 84.9).
    AttemptingOfActorsMasterClan,
    /// The action's blocker is an ally or a vampire of capacity n or less
    /// (Momentary Delay; a slave taking the combat: the blocker, ANK
    /// 20200114).
    BlockerAllyOrCapacityAtMost(u8),
    /// The action had at most n rounds of combat, every combat's (Momentary
    /// Delay).
    ActionCombatRoundsAtMost(u8),
    /// The actor lost fewer than n blood since the action was declared,
    /// costs and effects included (Momentary Delay).
    ActorBloodLostThisActionBelow(u8),
    /// The actor ended no combat of the action before its press step: a
    /// combat ends strike, Anesthetic Touch's (Momentary Delay).
    ActorEndedNoCombatEarly,
    /// The card being played puts itself on a vampire with this Discipline
    /// its player does not control, read live (Treat the Sick Mind [OBE]).
    PlayedPutsOnUncontrolledWith(&'static str),
    /// The actor is a slave of the host's controller enslaved to the host's
    /// clan (Jar of Skin Eaters' Gargoyle; rules-qa 84.9).
    ActorSlaveOfHostClan,
    /// The host's initial strike this round is or may still be this weapon:
    /// none chosen yet and none committed elsewhere, or made with it
    /// (Joumlon's Axe; LSJ 20001126).
    InitialStrikeIsOrMayBeThis,
    /// The acting minion is not the actor and is infernal, a demon ally by
    /// its card's Infernal label included (The Horde; rules-digest §3.6).
    OtherActingInfernal,
    /// The target's capacity, as the actor's player reads it, is at most n
    /// times the actor's, read live (Jozz).
    TargetCapacityAtMostActorTimes(u8),
    /// The card is played in the master phase of the vampire's controller
    /// (Matthew; `PrintedCtx::master_phase_of`).
    InOwnMasterPhase,
    /// The actor's chosen strike is a gun's (Mikael Birkholm).
    StrikingWithGun,
    /// The target minion is not of this clan, a clanless one included
    /// (Tanginé: "any non-Salubri minion").
    TargetNotOfClan(&'static str),
    /// The target is of the actor's sect, Independent included (Scourge).
    SameSectAsActor,
    /// The target vampire may have a blood hunt called on it (Veles' Hunt's
    /// terms: not Archon's host, Ariadne).
    TargetBloodHuntable,
    /// Not while any Methuselah controls a copy in play (National Guard
    /// Support).
    NoCopyInPlay,
    /// No more played this game once its referendum failed or was
    /// canceled (Veles' Hunt): `GameState::once_played`.
    NoMoreOnceReferendumFails,
    /// The target card is on an ally or on a vampire younger than the actor
    /// (Brick Laying).
    TargetOnAllyOrYounger,
    /// The target's title is none of these, read effective (Blood Hunt:
    /// "not a prince, a justicar or an Inner Circle member").
    TargetTitleNotIn(&'static [TitleClass]),
    /// The player's prey has the Edge or no Methuselah has it
    /// (Instability).
    PreyHasEdgeOrNoneHas,
    /// The card being played changes the bleed's target as its mode
    /// resolves (Contingency Planning; `cards::mode_redirects_bleed`).
    PlayedCardRedirectsBleed,
    /// The current action is a hunt that gained blood (XTC-Laced Blood;
    /// LSJ 20050720-2).
    ActionHuntSucceeded,
    /// The target is the acting minion (XTC-Laced Blood).
    TargetIsActing,
    /// The target card was marked this turn by a card the user controls,
    /// still present (Zoning Board; `GameState::marked_cards`).
    TargetMarkedThisTurn,
    /// The target hunted successfully this turn while the host was ready
    /// and unlocked (The Ankou; `GameState::hunt_marks`): engine-checked.
    TargetMarkedByHost,
    /// The host may wake now: ready, locked, not woken yet, out of combat,
    /// during another Methuselah's action or as they play an action card
    /// (Gracetius; ANK 20210817): engine-checked.
    HostMayWake,
    /// At the maneuver, only to get to long range: the range is close
    /// (Backstep, High Ground); any other step, no condition.
    ManeuverToLong,
    /// A press to continue stands: a press now only ends the combat (Read
    /// Intentions [aus]).
    ContinuePressStands,
    /// The strike chosen is the round's initial one, not an additional
    /// strike (Stutter-Step [CEL]).
    InitialStrike,
    /// The target vampire just stole blood from the actor or gained blood
    /// from its Taste of Vitae (The Oath; `GameState::blood_taken`).
    TargetTookBloodFromActor,
    /// The target holds an oath counter from the actor (The Oath's Ⓓ
    /// action: "another oath counter").
    TargetHasOathFromActor,
    /// Target minion: of the sect of the minion playing the card, two
    /// Independents alike (Coterie Tactics): engine-checked.
    SameSectAsPlayer,
    /// The card's controller played no master card from their hand in this
    /// master phase, a canceled one counting as played (Winchester Mansion).
    NoMasterCardPlayed,
    /// The host (the target minion) equipped from its player's hand outside
    /// an action this phase with a card of this label (Synner-G, Vulture
    /// after Pier 13; PIB 20150105-2).
    EquippedOffActionLabeled(crate::library::Label),
    /// The target card is on a vampire in torpor (Arcane Appraiser).
    TargetOnTorpidVampire,
    /// In the actor's prevention step, damage of the opposing melee weapon
    /// strike of this exchange is pending (Bundi).
    MeleeWeaponStrikeDamagePending,
    /// Target weapon: not struck with by its bearer this round, nor picked by
    /// another retainer (Ghoul Retainer; engine-checked).
    WeaponFreeThisRound,
    /// Printed: the action is directed at the vampire printing the text,
    /// one of its targets (MacAlister Marshall).
    DirectedAtThisVampire,
    /// The target is the vampire whose torpor waits on another Methuselah
    /// (`crate::control`; Minor Boon).
    TargetGoingToTorpor,
    /// The acting minion has not gone to torpor during this action: one
    /// brought back has its action ended (Ambulance, Go-getter, Shadow
    /// Boxing; ANK 20220218, LSJ 20090325-2).
    ActorStayedReady,
    /// The user's strike this round is with this card, dodged or not, until
    /// its damage is applied (Garrote; ANK 20210612): engine-checked.
    StrikingWithSource,
    /// The vampire whose text this is has n or more founder counters (Gwen
    /// Brand).
    SourceFounderCountersAtLeast(u8),
    /// The actor's chosen strike is from a melee weapon it bears (Baal's
    /// Bloody Talons; LSJ 20020425).
    StrikingWithMeleeWeapon,
    /// A contract on the opposing combatant has chosen the actor, read live
    /// (The Khabar: Honor; `GameState::chosen_for_contract`).
    ActorChosenForContractOnOpponent,
    /// The opposing minion's strikes inflicted at least `damage` damage on
    /// the actor this round, or `aggravated` aggravated damage, prevented
    /// or not (Revelation of Wrath; rules-qa 116.44, 116.138).
    OpponentInflictedThisRound {
        damage: u8,
        aggravated: u8,
    },
    /// The acting minion lacks this Discipline at superior, read live
    /// (Rooftop Shadow [CEL]).
    ActingLacksSuperior(&'static str),
    /// The acting minion is not of the clan (Nest of Eagles).
    ActingNotClan(&'static str),
    /// The acting minion is not an ally of these subtypes (Nest of Eagles).
    ActingNotAllyOf(&'static [crate::library::Label]),
    /// The current action is a hunt whose vampire would gain blood by it:
    /// none barred, at least 1 to gain (Foul Blood; LSJ 20050720-2,
    /// rules-qa 89.1).
    HuntWouldSucceed,
    /// Card target: a card on the acting minion (Hard Case [FOR]).
    TargetOnActing,
    /// As `CanAttemptBlock`, a locked actor attempting without waking (Open
    /// Dossier; LSJ 20080605): engine-checked.
    CanAttemptBlockLocked,
    /// A contract on the acting minion has chosen the actor, read live
    /// (Open Dossier; LSJ 20070708; `GameState::chosen_for_contract`).
    ActorChosenForContractOnActing,
    /// The opposing minion carries a corruption counter of the printed
    /// vampire's Methuselah, read live (Nakhthorheb; LSJ 20071021).
    OpponentCorruptedBySource,
    /// The opposing combatant, by the damage pending, would leave the ready
    /// region (burned, or to torpor), no replacement taken yet (Lorenzo
    /// Detuono; ANK 20210705, RTR 20010711).
    OpponentGoingDownUnreplaced,
    /// The actor burned a titled vampire whose title is worth at least
    /// `min_votes` votes, read as it burned: as `ActorBurnedMinion` (Monty
    /// Coven).
    ActorBurnedTitled {
        min_votes: u8,
    },
    /// The opposing combatant is a vampire of capacity at most n, or an ally
    /// costing at most n (an imbued its starting life; Pentweret).
    OpponentCapacityOrCostAtMost(u8),
    /// The ability's user is a Methuselah this card is against: chosen by
    /// its terms (Hand Intervention's "that Methuselah"): engine-checked.
    UserIsAgainst,
    /// The minion attempting to block is a vampire (Club Zombie).
    AttemptingVampire,
    /// This card was unlocked as its controller's turn began, read before
    /// anything unlocks (Club Zombie).
    CardUnlockedAtTurnStart,
    /// Target is the ally whose burn in combat waits (Left for Dead).
    TargetAllyWouldBurn,
    /// The actor is no vampire, or one whose intercept against this action
    /// is at most n, read live (Legwork).
    NotVampireWithInterceptAbove(i8),
    /// The target and the minion playing the card fought each other in the
    /// action's last combat (Cardinal Sin: Insubordination): engine-checked.
    TargetFoughtPlayer,
    /// The minion attempting to block is an ally, any Methuselah's
    /// (Command).
    AttemptingAlly,
    /// The bleed resolved for n or more (Vendetta; `ActionCtx::bled`).
    BledAtLeast(u8),
    /// The action is a recruit ally action (Lobotomy).
    IsRecruit,
    /// The acting minion has this Discipline, any level, read live
    /// (Abandoning the Flesh).
    ActingHasDiscipline(&'static str),
    /// A card of this name is in play, any Methuselah's, uncontested (Radu
    /// Bistri).
    NamedInPlay(&'static str),
    /// Printed: a Methuselah the action is directed at controls no ready
    /// vampire with a title of these classes (Rain; PIB 20150526).
    TargetSeatControlsNoReadyTitled(&'static [TitleClass]),
    /// Printed: the printing vampire's blood total is odd (Raphael
    /// Catarari).
    SourceBloodOdd,
    /// The host holds a card of the holding, read live (Rico Loco).
    HostHolds(Holding),
    /// Printed: the minion reading it is a vampire younger than the vampire
    /// printing it, read live (Conrad Adoula).
    ActorYoungerThanSource,
    /// Printed: the printing vampire's controller's prey controls no ready
    /// vampire of the sect, read live (Fabrizia Contreraz).
    PreyControlsNoReadySect(Sect),
    /// The user is the minion this card chose for the current action
    /// (`ActionCtx::chosen_for`; Pentex™ Loves You!).
    ActorChosenForThisAction,
    /// The player controls a ready vampire of this sect with a capacity of
    /// at least n, read live (Toy Chest Test: "above 4").
    ControlsReadySectCapacityAtLeast(Sect, u8),
    /// The target entered play since the end of the player's last turn,
    /// this turn included (`Minion::entered_turn`; Toy Chest Test, LSJ
    /// 20020429).
    TargetEnteredSinceYourLastTurn,
    /// The target's card was not contested since it entered play
    /// (`Minion::was_contested`; Toy Chest Test).
    TargetNeverContested,
    /// The equipment this card chose (`CardInPlay::chosen_card`) is in
    /// play, the same card (Bauble; RTR 20080808, LSJ 20040726).
    ChosenCardInPlay,
    /// The chosen equipment's bearer is another Methuselah's (Bauble [vic]:
    /// "after the minion with the chosen equipment leaves the controlled
    /// region").
    ChosenCardBearerNotYours,
    /// The acting minion bears this name (Humo, Greensleeves: "if you also
    /// control Greensleeves").
    ActingNamed(&'static str),
    /// Printed: a card played, not as a combat card (Jane Sims: "non-combat
    /// cards"; of several types, the type it is played as, PIB 20150924-2).
    PlayedNotAsCombat,
    /// The current bleed's target is still in the game (Patterns in the
    /// Chaos [DEM]; D14, advanced rules §1.6.5).
    BledSeatInGame,
    /// The current bleed's target is in the game with a library (Patterns
    /// in the Chaos [dem], Hecate; D14, rules-qa 78.20).
    BledLibraryNotEmpty,
    /// The target vampire's capacity is below the action card's X (The
    /// Eldest Command Undeath).
    TargetCapacityBelowX,
    /// The player controls no ready vampire of this clan, its own clan
    /// (Bastille Opera House).
    ControlsNoReadyClan(&'static str),
    /// The target entered the ready region in an influence phase since the
    /// end of the player's last turn (New in Town; LSJ 20020429).
    TargetInfluencedSinceYourLastTurn,
    /// The actor has at most n blood, read live (Excellent Thirst: "with no
    /// blood").
    ActorBloodAtMost(u8),
    /// The minion attempting to block is no ally of these subtypes
    /// (Devil-Channel: Throat's "non-werewolf ally").
    AttemptingNotAllyOf(&'static [crate::library::Label]),
    /// The action is directed at the actor or at a card on it (Bind the
    /// Night-Walker).
    DirectedAtActorOrItsCard,
    /// The card being played is not played by the acting minion: a dual
    /// action modifier/reaction played as a reaction (Hall of Hades' Court
    /// [tem]; rules-digest D18).
    PlayedNotByActing,
    /// The minion playing the card being played has no level of this
    /// Discipline (Hall of Hades' Court [tem]).
    PlayedByLacksDiscipline(&'static str),
    /// No multiplier yet on the acting vampire this action, and none barred
    /// by a ready vampire of its controller's printing the bar (Hall of
    /// Hades' Court [TEM]; Orlando Oriundus).
    MultiplierAllowedOnActing,
    /// An equip action bringing a weapon: from hand, or taken from another
    /// minion (Gift of Bellona [val]; ANK 20170326).
    IsWeaponEquip,
    /// The action equips a weapon from hand, that card bound for the ash
    /// heap, its requirements met and its cost payable now outside the
    /// action (Gift of Bellona [VAL]; `Engine::action_weapon_cost`).
    ActionWeaponEquippable,
    /// The action is one an ally may take: no blood cost, no clan, sect,
    /// title, Discipline or vampire required, not a hunt nor a political
    /// action (The Grandest Trick).
    ActionAllyCouldTake,
    /// The political action card the referendum was called with is still
    /// bound for its player's ash heap, not Charming Lobby's named one
    /// (Echo of Harmonies [MEL]; LSJ 20020911).
    PoliticalCardToAsh,
    /// An action is under way, an action card resolving included
    /// (`GameState::acting`), and the player is not its acting Methuselah: a
    /// reaction answering a moment, not an action's window (Consume the
    /// Dead, Winged Second; rules-qa 122.1).
    NotActingMethuselah,
    /// The action is directed at the actor (Unseen Hibernation).
    DirectedAtActor,
    /// The acting minion is no vampire older than the actor (Unseen
    /// Hibernation; rules-digest D30).
    ActingNotOlder,
    /// The blocking minion is no vampire older than the acting one (Phantom
    /// Speaker [mel]).
    BlockerNotOlder,
    /// The player controls no ready vampire outside this sect (Terra
    /// Incognita).
    ControlsNoReadyVampireNotOfSect(Sect),
    /// The card being played changes the bleed's target to the player
    /// (Terra Incognita; `cards::mode_redirects_bleed`).
    PlayedRedirectsBleedToYou,
    /// The card being played is played by a minion not of this sect, an
    /// ally included (Terra Incognita).
    PlayedByNotOfSect(Sect),
    /// The actor is ready and its strikes successfully inflicted damage on
    /// the opposing minion in the action's last combat (Transfusion [THN];
    /// rules-qa 116.138; ANK 20200517).
    ActorInflictedInLastCombat,
    /// The minion opposing the player's combatant has no flight (Winged
    /// Second).
    OpponentWithoutFlight,
    /// Some Methuselah's ash heap holds a card the pick names (Emergency
    /// Rations, Ghost-Eater, Kiss of Lachesis [TEM]; ANK 20200420-3).
    AshPickInAnyAsh(AshPick),
    /// Seat target: contests a card with the player, a vampire with
    /// `vampire_only` (Clio's Kiss; a title is no card).
    TargetSeatContestsWithYou {
        vampire_only: bool,
    },
    /// Not played by its player during their last turn (Hanging Fermata).
    NotPlayedByYouLastTurn,
    /// Card target: on an ally (Shadow of Taint [dom]).
    TargetOnAlly,
    /// The actor used a weapon it still bears this round: struck with it,
    /// dodged or not, or used it otherwise (Jack Dawson; `Side::used_weapons`;
    /// rules-qa 124.122).
    UsedWeaponThisRound,
    /// The actor is being burned in combat, not going to torpor (Ashes to
    /// Ashes [for]: Decapitate's, Amaranth's, a burn by damage).
    ActorBeingBurned,
    /// The actor is the blocker of this combat, begun by its block
    /// (`CombatCtx::blocker`; Collapse the Arches; rules-qa 122.74).
    ActorBlockedThisCombat,
    /// The opposing minion's chosen strike is a weapon's ranged strike
    /// (Darkling Trickery [MYT]).
    OpposingStrikingWithRangedWeapon,
    /// The player's combatant has normal damage pending, or an aggravated
    /// point that would destroy it (Brother's Blood;
    /// `combat::destruction_pending`).
    OwnCombatantDamagePending {
        aggravated: bool,
    },
    /// The actor's strikes successfully inflicted damage on the opposing
    /// minion this round (`Side::inflicted_round`; Infection [THN]; rules-qa
    /// 116.138).
    InflictedThisRound,
    /// The opposing minion burned blood or life to damage in the damage
    /// resolution just done, the window right after it (`Side::just_lost`;
    /// Tracker's Mark; owner, rules-qa 124.235).
    OpponentJustLostToDamage,
    /// The opposing minion is a vampire of capacity n or more (Yseult's
    /// block bar).
    OpponentCapacityAtLeast(u8),
    /// The action's card, in the mode played, requires this Discipline: a
    /// granted action never (Shasa Abu Badr; `PrintedCtx::action_card`).
    ActionCardRequiresDiscipline(&'static str),
    /// The acting minion is ready (Wamukota's continue; rules-qa 93.5).
    ActingReady,
    /// The target combatant's chosen strike requires this Discipline, as
    /// its card was played (`CombatCtx::strike_tags`; Gualtiero Ghiberti).
    TargetStrikeRequiresDiscipline(&'static str),
    /// The target could take the action under way: its action card's
    /// Disciplines and clan (Massassi's Honor).
    TargetCouldTakeAction,
    /// Target: the opposing combatant's Winged Second, ready ("may be the
    /// target of effects that inflict damage or steal blood as a retainer
    /// could be"): engine-checked.
    TargetOpposingSecond,
    /// Uncontrolled target: another Methuselah controls, present, a vampire
    /// in play this one would contest (Betrayer).
    TargetCopyControlledByOther,
    /// Target: the minion the directed action targets, attempting to block
    /// it and needing intercept (Warning Sirens; rules-digest D15).
    TargetIsActionTargetNeedingIntercept,
    /// The player's combatant is of this clan, read live (Follow the
    /// Alpha).
    OwnCombatantClan(&'static str),
    /// The player's combatant is a vampire (Legacy of Power).
    OwnCombatantVampire,
    /// Rider: the acting minion is a vampire of capacity, as this card's
    /// controller reads it, below this card's counters (Dr. Marisa
    /// Fletcher, CDC).
    ActingCapacityBelowCounters,
    /// The action's blocker is an ally or a vampire younger than the acting
    /// minion (Psychomachia; rules-digest D30).
    BlockerAllyOrYounger,
    /// The actor is Red List (`GameState::is_red_list`; Rebirth).
    ActorRedList,
    /// The actor's latest action modifier resolved this action played
    /// requiring this Discipline is still in its owner's ash heap
    /// (`ActionCtx::resolved_modifiers`; Permanency [chi]).
    OwnResolvedModifierInAsh(&'static str),
    /// The action's card, played requiring this Discipline, entered play
    /// and is still there (Permanency [CHI]).
    ActionCardInPlayRequiring(&'static str),
    /// Aggravated damage from the opposing strike is pending on the actor's
    /// side (Ignore the Searing Flames [ser][dai]; LSJ 20001114).
    StrikeAggravatedDamagePending,
    /// The actor's side chooses its strike first in this pair, not chosen
    /// yet, the order not swapped already (Rapid Thought [CEL]).
    ChoosesStrikeFirst,
    /// The card played, in the mode played, is an action putting a vampire
    /// in play (`puts_vampire_in_play`): a printed cost reduction (Azaneal;
    /// rules-qa 76.18).
    PlayedPutsVampireInPlay,
    /// The actor is older (D30) than every ready vampire of the clan its
    /// host's controller controls, the host included; with none, any actor
    /// (Benedict Giovanni, Agent).
    ActorOlderThanHostControllersReadyClan(&'static str),
    /// Minion target: the action's blocker (Cagliostro, The Grand Copht).
    TargetIsBlocker,
    /// Printed: the ally or retainer entering play carries this label
    /// (`PrintedCtx::entrant`; Carmine Giovanni's wraiths).
    EntrantLabeled(crate::library::Label),
    /// The player's own influence phase (Hermana Hambrienta's and Sonja
    /// Blue's "moved to the ready region in your influence phase": any way
    /// there, RTR 20080809).
    InOwnInfluencePhase,
    /// The host's controller's prey is the active Methuselah (Sonja Blue's
    /// "during your prey's discard phase", read by her controller's
    /// predator).
    HostControllersPreyActive,
    /// The host was unlocked as its controller's turn began, read before
    /// anything unlocks (Dr. Jest;
    /// `GameState::vampires_unlocked_at_turn_start`).
    HostUnlockedAtTurnStart,
    /// No Methuselah controls the Edge (Jazz Wentworth).
    EdgeUncontrolled,
    /// Seat target: has the Edge as the action is declared, not read again
    /// at resolution (Tereza Rostas: RTR 19980623, rules-qa 90.7).
    TargetSeatHasEdgeAsDeclared,
    /// The card being played is played by a vampire the actor's controller's
    /// predator controls, never a card another card puts in play (Louhi;
    /// RTR 20001020).
    PlayedByPredatorsVampire,
    /// The source's controller's prey has more pool than its controller
    /// (Uriah Winter).
    ControllersPreyHasMorePool,
    /// Seat target: controls a titled vampire of none of these sects,
    /// torpor included, its title effective (Count Germaine).
    TargetSeatControlsTitledOutside(&'static [Sect]),
    /// The library a look reads holds a card (rules-qa 122.139: no look
    /// naming a card there is none of; D14); the player's own:
    /// `LibraryAtLeast(1)`.
    LookedLibraryNotEmpty(LibraryOf),
    /// Card target: a weapon costing more than `pool_above` pool as
    /// modified in play, or whose regular strike is aggravated or does more
    /// than `damage_above` (Illegal Search and Seizure; RTR 19980623, ANK
    /// 20181215).
    TargetWeaponSeizable {
        pool_above: u8,
        damage_above: u8,
    },
    /// The player's prey has a card in their uncontrolled region
    /// (Brainwash; `Terms::PreySlot`).
    PreyHasUncontrolled,
    /// Seat target: the player themself (Extremis Boon).
    TargetSelf,
    /// The Methuselah the bleed is at controls a ready vampire of the sect,
    /// read live (Bloodwork).
    BleedTargetControlsReadySect(crate::crypt::Sect),
    /// The card being played is played by a minion other than the actor
    /// (Resilient Mind's "another minion plays").
    PlayedByOtherMinion,
    /// Seat target: its library holds a card (rules-qa 122.139; Thin-Blooded
    /// Seer's look).
    TargetLibraryNotEmpty,
    /// Minion target: not a Seraph, read live (Seraph's terms).
    TargetNotSeraph,
    /// Minion target: a vampire printed scarce (Mistrust).
    TargetScarce,
    /// Minion target: not older than the minion playing the card (Kindred
    /// Coercion's picks; rules-digest D30).
    NotOlderThanPlayer,
    /// Rider: its controller controls more minions of this card's name than
    /// Black Hand vampires, torpid ones counted (Marijava Thuggee).
    OwnCopiesOutnumberOwnBlackHand,
    /// Seat target: a minion of that Methuselah's took a bleed action
    /// blocked or failed since the user's controller's last turn
    /// (`Seat::failed_bleed_turn`; Donatien).
    TargetSeatFailedBleedSinceYourLastTurn,
    /// Controls a locked infernal minion (Path of Evil Revelations: an
    /// unlock only, rules-qa 48.7).
    ControlsLockedInfernal,
    /// The action's acting minion and its blocker are in combat, in round n
    /// (The Spawning Pool).
    BlockCombatRound(u8),
    /// The actor has a seduction counter (Makarios;
    /// `MinionCounter::Seduction`).
    ActorSeduced,
    /// Printed: the opposing minion, a blocker too, has a seduction counter
    /// (Makarios).
    OpponentSeduced,
    /// An action of the actor's to recruit an ally or employ a retainer
    /// succeeded this turn, a fizzled one too (Szechenyi Jolán; rules-qa
    /// 56.1; `Minion::hired_this_turn`).
    ActorHiredByActionThisTurn,
    /// Seat target: a library card in their ash heap, burned vampires not
    /// counted (Imogen; LSJ 19990525).
    TargetAshHasLibraryCard,
    /// As-played: the host has blood at least the cost of the card played,
    /// pool and blood, as its player pays it (Watenda; LSJ 20091124, LSJ
    /// 20071015-2).
    HostBloodAtLeastPlayedCost,
    /// Combat: the actor's chosen strike is a weapon's it has used before in
    /// this combat, each use counted, this strike one (Glaser Rounds; RTR
    /// 19941109; `CombatCtx::weapon_uses`).
    StrikingWeaponUsedBefore,
    /// Combat: the opposing vampire burned this round, in the end-of-round
    /// window (Ritual of the Bitter Rose; `Side::burned_blood`).
    OpposingVampireBurned,
    /// No card of this name is in play, any Methuselah's, uncontested (The
    /// Mausoleum, Venice); `NamedInPlay`'s negation.
    NoneNamedInPlay(&'static str),
    /// The action's acting minion is this card's chosen one (Canopic Jar):
    /// engine-checked.
    ActingIsChosen,
    /// No minion the player's prey controls holds a card of this kind,
    /// read live (Madman's Quill).
    PreyMinionsWithout(Holding),
    /// One of the player's minions is in the combat (Phobia).
    OwnCombatant,
    /// The acting minion is this card's host (Phobia): engine-checked.
    HostActing,
    /// The prey's uncontrolled region holds a card with no more blood than
    /// the acting minion has (Gisela Harden: her action's cost payable as
    /// announced).
    PreySlotAffordable,
    /// The user has played no out-of-turn card since their last master
    /// phase (rules-qa 3.3; Chas Giovanni Tello's "as an out-of-turn
    /// master").
    OutOfTurnMasterLeft,
    /// The opposing minion (for intercept: the acting minion) holds no
    /// title of these classes, read live; an ally never titled (Enzo
    /// Giovanni).
    OpponentTitleNotIn(&'static [TitleClass]),
    /// The burn the vampire's answer waits on is a diablerie's (Crimson
    /// Fury; `Engine::burning_vampire`).
    BeingDiablerized,
    /// The blocker is a vampire of the acting vampire's clan (Clan Loyalty).
    BlockerVampireOfActingClan,
    /// The actor could attempt to block the acting minion (Shilmulo
    /// Deception; LSJ 20040319).
    ActorMayBlockActing,
    /// The actor could have played every reaction the blocker played this
    /// action (Shilmulo Deception; LSJ 20030615, LSJ 20040219).
    ActorCouldPlayBlockersReactions,
    /// The action under way targets this card's chosen card, which this
    /// card's controller controls (Guard Duty).
    DirectedAtChosenCardYouControl,
    /// This card's host would need intercept to block the action (Guard
    /// Duty; LSJ 20010611, LSJ 20030912).
    HostInterceptWouldBeNeeded,
    /// Target minion: of the clan of the minion playing the card, not the
    /// acting one (Save Face by a vampire out of the combat):
    /// engine-checked.
    SameClanAsPlayer,
    /// The actor burned a vampire of its controller's prey: the opposing
    /// vampire burned this round, or this action's burn (Soul Stealing;
    /// LSJ 20090922).
    ActorBurnedPreyVampire,
    /// This action's actor burned a vampire by it, a diablerie apart
    /// (Draught of the Soul; RTR 19960124).
    ActorBurnedVampireByAction,
    /// The modified minion carries corruption counters, anyone's
    /// (Khay'tall).
    ActorCorrupted,
    /// On an unlock-phase rider: the active Methuselah controls a ready
    /// vampire of these clans (Marianna).
    ActiveControlsReadyClan(&'static [&'static str]),
    /// The actor burned a vampire with a contract on it, read as it burned:
    /// as `ActorBurnedTitled` (Husamettin).
    ActorBurnedContracted,
    /// The actor equipped an equipment of the filter by an action that
    /// succeeded (fizzled too) this turn (Yusuf; `Minion::equipped_this_turn`).
    ActorEquippedByActionThisTurn(CardFilter),
    /// An equip action of the actor's succeeded (fizzled too) this turn, one
    /// equipping nothing too (Idalia; `Minion::equip_action_this_turn`).
    ActorEquipActionThisTurn,
    /// The acting minion got equipment by this action, still on it, not
    /// pinned (Reg Driscoll; `ActionCtx::gotten_equipment`).
    ActingGotEquipment,
    /// Target minion can hold every card the acting minion got by this
    /// action (Reg Driscoll: "all or none", LSJ 20050217).
    TargetHoldsActionEquipment,
    /// This card became a retainer (Death Pact; `CardInPlay::became`).
    CardBecameRetainer,
    /// Target vampire has less blood than its capacity (Triole's Revenge).
    TargetBelowCapacity,
    /// The player contests a card with another Methuselah, a title not
    /// (Thanks for the Donation's terms).
    ContestsACard,
    /// Target minion: not controlled by the acting minion's controller
    /// (Brujah Frenzy).
    TargetNotOfActingController,
    /// Target Methuselah's crypt is not empty (Goodnight, Sweet Prince;
    /// RTR 20000501).
    TargetCryptNotEmpty,
    /// The target card is on a vampire of this clan, read live (Tara, The
    /// Hollow One).
    TargetOnClan(&'static str),
    /// Combat: the actor has more blood than the opposing minion, read as
    /// the card is played, before its cost (Mercy for the Weak; LSJ
    /// 20000821).
    ActorMoreBloodThanOpponent,
    /// Combat: the actor's strike damage still pending on the opposing
    /// minion after the preventions and immunities is n or more (Twisting
    /// the Knife; LSJ 20020215, rules-qa 116.138).
    StrikeInflictsAtLeast(u8),
    /// Combat: the actor is the acting minion, or the one considered so
    /// (`CombatCtx::acting_in`: Nar-Sheptha; Primal Instincts).
    ActorActingInCombat,
    /// The acting minion has no title, its effective one read live
    /// (Cardinal Sin: Failure of Mission; rules-digest §3.15).
    ActingUntitled,
    /// The bled Methuselah, not ousted, has a card in their crypt
    /// (Innocent Bystander).
    BledCryptNotEmpty,
    /// The target card can take a counter more (`GameState::counter_room`:
    /// Inveraray's cap; LSJ 20040518).
    TargetCounterRoom,
    /// The target card has n counters or more (Goth Band's source).
    TargetCardCountersAtLeast(u8),
    /// The player controls a card in play meeting these card-target
    /// requirements (Goth Band's destination).
    ControlsCardWith(&'static [Requirement]),
    /// The action inflicts damage or burns blood from its target (Gualtiero
    /// Ghiberti on Jar the Soul [NEC]).
    ActionBurnsBloodOrInflictsDamage,
}
