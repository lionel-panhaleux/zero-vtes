//! Continuous modifiers and layers (`Modifier`, `Scope`, `Layer`; engine.md
//! §2).

use super::{
    AsVampire, Bearer, CostSource, Holding, Printed, RetainerWhen, Stat, TitleClass, Titled,
};
use crate::crypt::Sect;
use crate::decision::ActionKind;
use crate::ids::MinionId;
use crate::state::CardId;

/// Continuous-effect modifiers carried by layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Modifier {
    /// +n votes for the host in referendums younger vampires call
    /// (Paragon).
    HostVotesWhenCallerYounger(u8),
    /// Its host gets a vote per counter on the card in referendums it
    /// calls (Aura of Invincibility).
    HostVotesPerCounterWhenCalling,
    /// Its host gets a vote per Gehenna card in play in each political
    /// action's referendum (Emergency Powers).
    HostVotesPerGehennaInPolitics,
    /// The card burns once no Gehenna card is in play (Emergency Powers).
    GehennaBound,
    /// Its host gets +X strength each round, X the damage successfully
    /// inflicted on it the previous round of the combat (Ecstatic Agony).
    HostStrengthPerLastRoundDamage,
    /// Its host's controller draws a card as each press step of its combat
    /// begins, then discards down to hand size (Improvised Tactics [aus]).
    DrawEachPressStep,
    /// Each strike its bearer makes at close range is with this weapon if
    /// it can strike (Sword of Troile).
    CloseStrikesWithThis,
    /// Its bearer cannot maneuver to long range (Sword of Troile).
    BearerNoManeuverToLong,
    /// The damage of this weapon's strikes is mended for n blood a point
    /// (Sword of Nuln).
    MendingCost(u8),
    /// Cards named as the card on this one cost its controller's vampires
    /// n more blood (the Holds).
    StoredCardsCostBlood(u8),
    /// A vampire of its controller's blocking a Camarilla vampire, the
    /// card may lock instead of it (Elysium: Sforzesco Castle;
    /// `Interrupt::MayLockCardForBlock`).
    LocksInsteadOfBlockerOfCamarilla,
    /// A directed action at its bearer, if `who`, costs the acting
    /// Methuselah n more pool as it resolves (Alia, God's Messenger; San
    /// Nicolás de los Servitas; Ambrosio's printed
    /// `Stat::DirectedAtCostsPool`).
    DirectedAtBearerCostsPool { n: u8, who: Bearer },
    /// Its bearer has subtype `is` instead of `not` (Ghouled: a ghoul, not
    /// a mortal).
    BearerSubtypeInstead {
        is: crate::library::Label,
        not: crate::library::Label,
    },
    /// Once each combat, a strike with this weapon at close range not
    /// dodged gives its bearer an optional press that round, only to
    /// continue (Meat Hook).
    ContinuePressOnHitOnce,
    /// Its bearer gets 1 optional press to end combat the first round
    /// (Highway Haven: RV).
    BearerFirstRoundEndPress,
    /// Its bearer anarch, a vampire attempting an action directed at it
    /// does not unlock as normal next (Highway Haven: RV).
    ActingAtAnarchBearerSkipsUnlock,
    /// Its controller ousted or withdrawing, their predator gains n more
    /// victory points (Gambit Accepted; RTR 20040501).
    PredatorVpIfOusted(u8),
    /// At the end of the game, its controller not ousted gains n victory
    /// points (Gambit Accepted).
    VpAtGameEndIfStanding(u8),
    /// +n hand size for each Methuselah its terms chose (Year of Fortune;
    /// PIB 20121028: gone with the card).
    HandSizeForChosen(i8),
    /// Vampires with capacity below n do not unlock as normal (Snipe Hunt).
    CapacityBelowDoesNotUnlock(u8),
    /// Each Methuselah gets +n hand size for each victory point they have
    /// (The Bitter and Sweet Story).
    HandSizePerVp(u8),
    /// The layer source's host gets n bleed against its controller's prey
    /// (Tier of Souls [ANI]).
    HostBleedAgainstPrey(i8),
    /// Its bearer gets +n bleed bleeding the Methuselah the card remembers
    /// (`CardInPlay::against`; Bear-Baiting).
    HostBleedAgainstRemembered(i8),
    /// Cards of this name cost n more blood (Becoming of Ennoia: Earth
    /// Meld), but to a vampire Gehenna events do not affect.
    NamedCardsCost(
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        crate::StaticStr,
        u8,
    ),
    /// The host's recruit ally actions cost n less (Charisma).
    HostRecruitDiscount(u8),
    /// The host gets n votes while its controller controls the named
    /// vampire (Mithraic Cultist).
    HostVotesWhileControlling {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        name: crate::StaticStr,
        n: i8,
    },
    /// The host gets n intercept during actions directed at /Mithras/ or a
    /// Mithraic Mysteries card or member (Mithraic Cultist).
    HostInterceptVsMithraic(i8),
    /// The host gets n intercept against acting vampires (Carlton Van Wyk).
    HostInterceptVsVampires { n: i8, who: Bearer },
    /// The host cannot hunt; made to hunt, it goes to torpor instead
    /// (Pulled Fangs), locked first with `lock` (Antithesis).
    HostHuntsToTorpor { lock: bool },
    /// An ally opposing the host vampire in combat, about to burn, is stolen
    /// and locked, with n life if none (The Book of Going Forth by Night).
    HostStealsOpposingAllyOnBurn(u8),
    /// The host gets n intercept against the card's chosen minion (Divine
    /// Sign).
    HostInterceptVsChosen(i8),
    /// The host blocking the card's chosen minion opens its controller's
    /// hand for that combat (Divine Sign [NEC]).
    OpenHandOfChosenBlocked,
    /// Every Methuselah's allies get n intercept against acting vampires
    /// (The Unmasking).
    AlliesInterceptVsVampires(i8),
    /// Every imbued gets +1 intercept blocking a monster, once whatever the
    /// copies, not with The Unmasking's (Illuminate).
    ImbuedInterceptVsMonsters,
    /// Every imbued gets n intercept attempting to block a monster
    /// (Break the Code: -1).
    ImbuedInterceptVsMonstersMod(i8),
    /// The host cannot gain blood; blood it would gain goes to the bank
    /// (Punish).
    HostCannotGainBlood,
    /// Vampires opposing the bearer, if it is imbued or holds `or_holding`,
    /// cannot maneuver to close range (The Crusader Sword).
    OpposingVampiresNoCloseManeuver { or_holding: Holding },
    /// Intercept this action for monsters (Hide, Second Sight).
    MonsterInterceptMod(i8),
    /// The host is a Mithraic Mysteries member (Mithraic Cultist).
    MithraicMember,
    /// A card in play reducing the cost of its controller's cards.
    CostSource(CostSource),
    /// The host is untargetable by others' actions; masters on it cost 1
    /// more pool (Secure Haven).
    Haven,
    /// Non-electronic, non-vehicle, non-weapon equipment cards cost the
    /// controller's minions n less blood or pool to equip (British Museum).
    PlainEquipDiscount(u8),
    /// Cards requiring this Discipline cost vampires of this clan n fewer
    /// blood, any Methuselah's (The Path of Bone: Necromancy, Giovanni);
    /// `slave`: slave ones only, read live (The Path of Service).
    ClanDisciplineBloodOff {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        discipline: crate::StaticStr,
        n: u8,
        slave: bool,
    },
    /// A discard phase action's discard is replaced at its Methuselah's next
    /// unlock phase, not now (Port Authority).
    DiscardActionReplacesAtUnlock,
    /// Frenzy cards cannot be used on the bearer, in or out of combat, while
    /// its capacity is at least this (The Path of the Scorched Heart 0,
    /// Blade of Enoch 6; LSJ 20030607).
    BearerFrenzyImmune { capacity_at_least: u8 },
    /// While the bearer is acting or in combat, other Methuselahs' minions
    /// cannot play cards requiring these Disciplines (The Path of the
    /// Scorched Heart: Presence; rules-qa 38.4).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    DisciplineBarAround(crate::StaticSlice<crate::StaticStr>),
    /// The bearer vampire is infernal while the card is on it, nothing on
    /// an ally (Infamous Insurgent, The Textbook Damnation).
    BearerInfernal,
    /// Locations cost the controller n less blood or pool, a locquipment
    /// too (Therbold Realty; LSJ 20080107).
    LocationDiscount(u8),
    /// Cards of this label cost every Methuselah n more pool (Centralized
    /// Background Check: weapons), with `while_host_ready` only while the
    /// card's bearer is ready (Guarded Rubrics: Gehenna cards).
    LabelPoolSurcharge {
        label: crate::library::Label,
        pool: u8,
        while_host_ready: bool,
    },
    /// Minions of the clan get 1 optional maneuver each combat (Brujah
    /// Debate).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    ClanCombatManeuver(crate::StaticStr),
    /// The host, while it meets one of these, gets +1 vote in referendums
    /// it calls (Fee Stake: Boston, Ancestor Spirit).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
    )]
    HostVoteWhenCalling(crate::StaticSlice<Bearer>),
    /// The host, while untitled and of the clan, gets +n votes in
    /// referendums a vampire of the clan calls, read live (Skaald).
    HostVotesWhenCallerOfClan {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    /// The host gets +1 vote per ready Black Hand vampire its controller
    /// controls (Black Hand Emissary).
    HostVotesPerOwnBlackHand,
    /// Burned once its controller controls no ready Seraph (Praetorian
    /// Backer).
    SeraphBound,
    /// While the layer source is unlocked, vampires of capacity `max` or
    /// less get n bleed against its controller (Aranthebes, The Immortal).
    YoungBleedAgainstController { max: u8, n: i8 },
    /// Every minion of the clan gets n to the stat (Week of Nightmares);
    /// `own`: the controller's (Gangrel Revel); `titled`: only titled ones
    /// (New Carthage), only untitled (Foundation Exhibit), only of these
    /// title classes (Carthage Remembered); `during`: in its actions of
    /// these kinds (The Khabar: Community).
    ClanStat {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        stat: Stat,
        n: i8,
        own: bool,
        titled: Titled,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        during: crate::StaticSlice<ActionKind>,
    },
    /// The card's controller's minions get n of `stat` (Esprit de Corps),
    /// `vampires` only (Vivienne Géroux), during their actions of these
    /// kinds (any, if empty).
    OwnMinionsStat {
        stat: Stat,
        n: i8,
        vampires: bool,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        during: crate::StaticSlice<ActionKind>,
    },
    /// Every Methuselah's vampires of the sect get n of `stat` during
    /// `during` (any action, if empty) (Festivo dello Estinto).
    SectStat {
        sect: Sect,
        stat: Stat,
        n: i8,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        during: crate::StaticSlice<ActionKind>,
    },
    /// A vampire of the sect successfully hunting gains enough blood from
    /// the bank to reach its capacity (Festivo dello Estinto; RTR 20030519).
    SectHuntToCapacity(Sect),
    /// Minions of the clan do not hunt as normal (Week of Nightmares).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    ClanCannotHunt(crate::StaticStr),
    /// The controller's vampires of the sect get +n hunt (The Hungry
    /// Coyote).
    OwnSectHunt(Sect, u8),
    /// The host cannot recruit allies or employ retainers (Depravity).
    HostCannotRecruitOrEmploy,
    /// The host gets n optional presses each combat (Dread Mastiff [ANI]).
    HostCombatPress(u8),
    /// The host gets an optional press each combat with a vampire of the
    /// sect, read live (Redline).
    HostCombatPressVsSect(Sect),
    /// As a vampire plays its first card requiring a Discipline each turn,
    /// its controller reveals the top of their library: a master there,
    /// the card has no effect (no cost paid), and the vampire burns `burn`
    /// blood if the card required the Discipline `disc` (Veil of
    /// Darkness).
    FirstDisciplineCardRevealsTop {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        disc: crate::StaticStr,
        burn: u8,
    },
    /// A Methuselah beginning their unlock phase with their library
    /// exhausted and a short hand must attempt to withdraw, ousted at their
    /// next unlock phase if it failed; any withdrawal ousts the card's
    /// controller (Brinksmanship).
    ForcedWithdrawals,
    /// The host gets n mandatory presses each combat, only usable to
    /// continue combat in the first round (Talbot's Chainsaw).
    HostFirstRoundMandatoryPress(u8),
    /// The host cannot hunt (Talbot's Chainsaw).
    HostCannotHunt,
    /// The host cannot commit diablerie (Alastor).
    HostCannotDiablerize,
    /// The host cannot block (Pentex™ Subversion).
    HostCannotBlock,
    /// The second chosen vampire's non-bleed actions are unblockable
    /// (Toreador Grand Ball).
    SecondChosenUnblockable,
    /// The first chosen vampire does not unlock as normal (Toreador Grand
    /// Ball).
    FirstChosenDoesNotUnlock,
    /// +1 level of the Discipline and +1 capacity on the host (Discipline
    /// masters: Oblivion).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    DisciplineLevel(crate::StaticStr),
    /// A successful equip action's minion unlocks at the end of the turn,
    /// read as the action ends (NRA PAC).
    EquipUnlocksEndOfTurn,
    /// As `DisciplineLevel`, of the Discipline chosen as the card was played
    /// (`CardInPlay::discipline`: Sanguine Instruction).
    ChosenDisciplineLevel,
    /// The bearer vampire gets +1 level of the Discipline, no capacity,
    /// nothing on an ally (Ritual Goblet).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerDisciplineLevel(crate::StaticStr),
    /// As `BearerDisciplineLevel`, the bearer of this clan only (Vial of
    /// Zapathasura's Vitae; rules-digest D31).
    BearerClanDisciplineLevel {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        discipline: crate::StaticStr,
    },
    /// As `BearerDisciplineLevel`, of the Discipline chosen as the card
    /// was played (`CardInPlay::discipline`: Field Training).
    BearerChosenDisciplineLevel,
    /// The card burns once its host's sect is no longer this one, read
    /// live: a change of the actual sect or an override over it (Field
    /// Training, The Red Question; LSJ 20100811).
    SectBound(Sect),
    /// The bearer vampire gets a level of the Discipline its counters reach
    /// in this order, one each, no capacity (Seal of Veddartha: dom, dom,
    /// for, for; LSJ 20070320-2).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    BearerCounterLevels(crate::StaticSlice<crate::StaticStr>),
    /// Every vampire of the clan gets n stealth on its actions requiring the
    /// Discipline (Tremere Convocation: Tremere, Blood Sorcery).
    ClanStealthOnActionsRequiring {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        discipline: crate::StaticStr,
        n: i8,
    },
    /// Vampires with the Discipline at basic play combat cards requiring it
    /// as if superior (Tremere Convocation: Blood Sorcery).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BasicPlaysSuperiorCombat(crate::StaticStr),
    /// The bearer vampire has the Discipline at superior, nothing on an ally
    /// (The Sargon Fragment).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerSuperiorDiscipline(crate::StaticStr),
    /// Cards of this name cost `pool` more (or less); `on_host_only`: played
    /// on the source's host; `owner_only`: for its controller only.
    CostMod {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        name: crate::StaticStr,
        on_host_only: bool,
        owner_only: bool,
        pool: i8,
    },
    /// Reaction cards cost this much more blood (or life) this action.
    ReactionBloodCost(i8),
    /// Intercept this action for allies and minions younger than the
    /// capacity: 0 allies only (Obedient Flesh), `u8::MAX` all.
    InterceptMod { younger_than: u8, n: i8 },
    /// Intercept this action for minions with none of these Disciplines
    /// (Acheron Vortex).
    InterceptModWithout {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        without: crate::StaticSlice<crate::StaticStr>,
        n: i8,
    },
    /// The bearer is untargetable by directed actions of allies or vampires
    /// of capacity n or less (Veneficti).
    NotDirectedByAllyOrCapacityAtMost(u8),
    /// An extra draw (discard afterward) replacing a card the bearer played
    /// as the acting minion (Learjet).
    ExtraDrawOnReplace,
    /// ±n hunt for the hunt of this action (Hospital Food, Foul Blood),
    /// action-scoped.
    ActionHunt(i8),
    /// The bearer's mandatory additional strike after each round's normal
    /// pair (Renegade Garou).
    AdditionalStrikeEachRound,
    /// The bearer gets +n hunt (Aaron's Feeding Razor;
    /// `GameState::hunt_bonus`).
    BearerHunt(u8),
    /// As `BearerHunt`, once each turn: spent by a successful hunt, one at
    /// capacity too (Harvest Rites; rules-qa 89.1; `CardInPlay::spent_turn`).
    BearerHuntOncePerTurn(u8),
    /// The opposing minion's strikes and damaging effects inflict n less on
    /// the bearer (Nephandus; `GameState::damage_reduction`).
    OpposingDamageLess(u8),
    /// Minions with any corruption counters get this intercept modifier
    /// this action (Sense the Sin [DAI]), read live.
    CorruptedInterceptMod(i8),
    /// The layer source's host gets this intercept during bleed actions
    /// directed at its controller (Guardian Angel).
    HostInterceptOnBleedAtYou(i8),
    /// The host (matching `who`, checked live) gets `n` intercept during
    /// actions directed at its controller or a card they control (Abbot,
    /// Ponticulus; LSJ 20061222).
    HostInterceptDirectedAtYou { n: i8, who: Bearer },
    /// The layer source's controller gets this hand size (Elder Library).
    HandSize(i8),
    /// The layer source's controller gets +n transfers in their influence
    /// phase (Information Highway).
    Transfers(u8),
    /// The layer source's controller gets +1 hand size per counter on it
    /// (Visit from the Capuchin).
    HandSizePerCounter,
    /// The host, if `who`, gets `n` to `stat` in its actions of these kinds,
    /// any when empty (Sport Bike, Unlicensed Taxicab, Treasured Samadji).
    Bearer {
        stat: Stat,
        n: i8,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        during: crate::StaticSlice<ActionKind>,
        who: Bearer,
    },
    /// The retainer's lost life, or its burning, is the host's blood or life
    /// instead, the host burned if it has none (Ilomba; ANK 20180525).
    LifeFromHost,
    /// A vampire stealing life from the bearer takes 1 damage per point
    /// stolen, environmental (Tunnel Runner; RTR 19970630, ANK 20200517-2).
    StealersTakeDamage,
    /// The bearer, an ally, gets +1 strength per life it has (Remnant of
    /// the Endless Storm).
    StrengthPerLife,
    /// The bearer, an ally, gets +1 bleed per life above n (Cãoera).
    BleedPerLifeAbove(u8),
    /// A vampire in combat with the bearer pays n more blood for cards it
    /// plays using a Discipline (Father Anthony; rules-digest D29).
    OpposingVampireDisciplineCardsCost(u8),
    /// Damage over n from any one effect on the bearer is ignored (Remnant
    /// of the Endless Storm): each strike's, each out of combat.
    DamageCapPerEffect(u8),
    /// +n hand size while the bearer is ready and `who` (Reliquary:
    /// Trinket's Laibon, Wise Spider's Akunanse).
    HandSizeWhileBearer { n: u8, who: Bearer },
    /// No card requiring a non-Laibon title is played on the host nor while
    /// it acts (Hiding in the Open): `requires_non_laibon_title`.
    NoNonLaibonTitleCards,
    /// Each vampire of this sect gets +X stealth when hunting and X+1 more
    /// blood on a successful hunt, X its cards of this kind (Guinea-Bissau
    /// Carnival: Aye).
    SectHuntPerHeld { sect: Sect, held: Holding },
    /// The host, if `who`, gets +1 to `stat` per counter on the card
    /// (Despiral).
    BearerPerCounter { stat: Stat, who: Bearer },
    /// The layer source's bearer, while Anarch, gets +n stealth on actions
    /// that require an Anarch (An Anarch Manifesto).
    StealthOnAnarchActions(u8),
    /// Titled non-Anarch vampires get +n strength in combat with the layer
    /// source's bearer (An Anarch Manifesto).
    TitledNonAnarchStrengthVsBearer(u8),
    /// Allies and vampires younger than the host, if `who`, get `n`
    /// intercept against its actions (Stolen Police Cruiser).
    YoungerInterceptAgainstBearer { n: i8, who: Bearer },
    /// Only minions with one of these Disciplines can direct actions at the
    /// host (Shadow Cloak [OBL]).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    DirectedOnlyBy(crate::StaticSlice<crate::StaticStr>),
    /// The host burns a counter instead of unlocking (Touch of Oblivion): a
    /// substitution, an unlocked host burning one too, a host kept from
    /// unlocking not (advanced rules §5.2.2).
    CounterInsteadOfUnlock,
    /// The host's rescues cost n less, whoever pays, and a successful one
    /// gives `gain` blood (Saulot's Healing Touch; PIB 20110918, LSJ
    /// 20020304-2).
    RescueDiscount {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::opt_static_str::deserialize")
        )]
        not_clan: Option<crate::StaticStr>,
        n: u8,
        gain: u8,
    },
    /// A retainer's nR damage each round (Murder of Crows): environmental,
    /// its source the retainer (advanced rules 5.6.3), past a dodge
    /// (rulebook "Environmental damage"), stopped by a combat ends.
    RetainerDamage(u8),
    /// As `RetainerDamage`, at close range only (Dread Mastiff), while
    /// `when` holds (Elephant Guardian, Stone Dog; ANK 20180612).
    RetainerDamageClose { n: u8, when: RetainerWhen },
    /// No "strike: combat ends" against the host (Dog Pack).
    NoCombatEndsAgainstHost,
    /// The minion this card is cannot block vampires (Vagabond Mystic).
    CannotBlockVampires,
    /// Vampires of capacity n or more cannot block the bearer (The Signet of
    /// King Saul).
    BigVampiresCannotBlockBearer(u8),
    /// The minion this card is cannot have or use equipment or retainers
    /// (Bone Shambler).
    NoEquipmentOrRetainers,
    /// The minion this card is cannot have or use equipment (Gravebound
    /// Drone).
    NoEquipmentHeld,
    /// A minion the card's controller's predator or prey puts in play out
    /// of the unlock phase enters locked; a vampire younger than the card's
    /// bearer burns 1 blood (Gran Madre di Dio, Italy).
    LocksEnteringFromNeighbours,
    /// The card's bearer (the minion it is, or its host) casts no votes or
    /// ballots (Nosferatu Bestial, Fantasy World, The Eternal Mask).
    CastsNoVotes,
    /// The minion this card is performs only these actions: none ("cannot
    /// act", Ponticulus), hunts (Nosferatu Bestial).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
    )]
    OnlyActions(crate::StaticSlice<crate::decision::ActionKind>),
    /// The host cannot have or use a weapon with a ranged strike (LSJ
    /// 20060825) but the named one (Anachronism).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    NoRangedWeaponsExcept(crate::StaticStr),
    /// A vampire that played an Auspex card this action (any action, LSJ
    /// 20050201) has no maneuver or strike in the first round, read as cards
    /// are played (Ossian; ANK 20210614).
    FreezesAuspexFoeFirstRound,
    /// Any damage the opposing strikes inflict on the bearer at long range,
    /// prevented too, burns this weapon and deals the bearer n aggravated
    /// damage (Improvised Flamethrower; LSJ 20040802).
    BackfiresAtLong(u8),
    /// 1 life per blood the opponent spent healing or preventing that round,
    /// after the presses, an early end too (Ossian; RTR 20030519), over
    /// starting life (ANK 20171109).
    LifePerFoeBloodLost,
    /// The host's opponent's controller gets -n hand size in combat (Raptor
    /// [ANI]).
    OpponentHandSizeInCombat(u8),
    /// The host's controller gets +n hand size while the host is in combat
    /// (Nar-Sheptha).
    HandSizeInCombat(u8),
    /// The host's opponent in combat is considered the acting minion, over
    /// Deep Song (Nar-Sheptha; ANK 20211022).
    OpponentActsInCombat,
    /// The host's opponent's controller plays with an open hand in combat
    /// (Owl Companion).
    OpponentOpenHandInCombat,
    /// Combat cards cost the vampire bearer n fewer blood (Eye of Hazimel).
    BearerCombatCostOff(u8),
    /// This card does not unlock as normal (Corporal Reservoir).
    CardDoesNotUnlock,
    /// The host skips the normal unlock, other unlock effects still working
    /// (Puppet Master [DOM]).
    HostDoesNotUnlock,
    /// The controller's prey plays with an open hand, read live
    /// (Revelations [AUS]).
    PreyOpenHand,
    /// The bearer cannot play cards of this name (Preternatural Strength).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerCannotPlay(crate::StaticStr),
    /// Two master phase actions for the Methuselahs the card remembers
    /// (`CardInPlay::against`; Rumors of Gehenna).
    TwoMasterPhaseActionsForChosen,
    /// A discard phase action's discard costs n pool per copy (Camarilla
    /// Threat).
    DiscardActionCostsPool(u8),
    /// The remembered Methuselah replaces only as each minion phase ends
    /// (The Meddling of Semsith).
    NoReplaceInMinionPhaseForChosen,
    /// A bleed burns at most n of the controller's pool (Protected
    /// Resources).
    BleedBurnCap(u8),
    /// The bearer's non-action modifier blood costs halved, rounded down,
    /// before any other change (The Ankara Citadel, Turkey; RTR 20070707).
    HalvesBloodCosts,
    /// Anathema on its host: emptied in combat, it burns, its opponent's
    /// controller gaining its capacity (`Engine::settle_anathema`).
    Anathema,
    /// The minion this card is cannot be the target of directed actions
    /// requiring these Disciplines (Aggressive Corpse: Dominate, Presence).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    ImmuneToDirectedActions(crate::StaticSlice<crate::StaticStr>),
    /// The ally plays cards requiring basic X as a vampire, `non_action`
    /// excepting actions (The Vozhd of Juiz de Fora, Spectral Servitor).
    PlaysAsVampire(AsVampire),
    /// Allies cannot block the bearer (Libertas).
    AlliesCannotBlockBearer,
    /// Other Methuselahs' actions targeting the host cost n additional
    /// blood, the card's controller's others (Chanjelin Ward; an ally never
    /// pays it, 73.5). Not `Stat::TargetedCostsBlood` (François Loehr's:
    /// directed actions only, blood or life).
    TargetedCostsBlood(u8),
    /// Other Methuselahs' actions targeting the host cost monsters n more
    /// blood or life, paid as they resolve; a non-monster pays none (Lock).
    TargetedCostsMonsters(u8),
    /// While any ready imbued is in play, an action to put a vampire or a
    /// ghoul in play or to add counters to an uncontrolled vampire gets -1
    /// stealth and costs an additional blood or life (Blood Cult Awareness
    /// Network; `ActionCtx::makes_vampires`).
    VampireMakingTaxed,
    /// The host, a monster, burns n blood or life as it attempts an action
    /// or a block; short, what it has (Lock).
    HostBurnsToAttempt(u8),
    /// Only allies of this subtype may block the bearer's undirected hunts
    /// (Ravager: changelings).
    OnlySubtypeBlocksUndirectedHunts(crate::library::Label),
    /// Every ally of the subtype gets n to the stat (Song of Pan: changeling
    /// allies +1 bleed).
    SubtypeStat {
        label: crate::library::Label,
        stat: Stat,
        n: i8,
    },
    /// Others' cards requiring these Disciplines cost +n blood around the
    /// acting, blocked or fighting bearer (Libertas).
    DisciplineSurchargeAround(
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        crate::StaticSlice<crate::StaticStr>,
        u8,
    ),
    /// The host's cards requiring a Discipline cost +n blood (Enhanced
    /// Coagulant, once it became that card).
    HostDisciplineCardsCost(u8),
    /// Its controller's Anarchs may move a counter to the minions their hand
    /// or melee damage hits (Blade Clot).
    MovesClotsOnHit,
    /// Black Hand vampires get +n stealth (Watchtower: The Wolves Feed).
    BlackHandStealth(u8),
    /// The host is Black Hand, whatever its sect (Trophy: Chosen).
    HostBlackHand,
    /// The host is a Seraph, Black Hand as it took the card, while the card
    /// is on it (Trophy: Chosen).
    HostSeraph,
    /// The host's capacity n lower, at least 1 (Elixir of Distillation).
    HostCapacityDown(u8),
    /// The host, of this sect, has n more capacity for other Methuselahs'
    /// cards (Orun; LSJ 20051204; ANK 20221208): `GameState::capacity_by`.
    CapacityToOthers(u8, Sect),
    /// The host, of this sect, gets a vote for every three cards in play on
    /// it with this layer (Orun; LSJ 20051204).
    HostVotePerThree(Sect),
    /// The card burns once its host holds a card of this kind (Mundane: an
    /// Orun): `Engine::settle_over_capacity`.
    BurnWhileHostHolds(Holding),
    /// The card burns while its host, of this sect, holds more of these
    /// cards than its capacity (Orun, Aye): `Engine::settle_over_capacity`.
    BurnOverCapacity(
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        crate::StaticSlice<Holding>,
        Sect,
    ),
    /// The host, of this sect, burns one card with this layer after a
    /// successful bleed for more than 2 or directed action at a non-mortal
    /// minion (Orun; LSJ 20090603): `Engine::burn_one_on_success`.
    BurnOneOnSuccess(Sect),
    /// The host, of this sect, burns one card with this layer after it
    /// burns a minion, equipment or location (Aye):
    /// `Engine::burn_one_burning`.
    BurnOneOnBurning(Sect),
    /// While the host is in torpor, Blood Brothers of the card's chosen
    /// circle get +1 bleed against its controller (Achilles' Heel).
    CircleBleedWhileHostTorpid,
    /// Two on a vampire: it loses the benefit of its title (No Confidence).
    NoConfidence,
    /// Burned once the minion it chose leaves the ready region (No
    /// Confidence).
    ChosenBound,
    /// As its minion enters combat, moves with 1 blood to the opposing
    /// minion; an Anarch moves it instead (Blood Turnip).
    MovesAsCombatBegins,
    /// Cards requiring this Discipline cost the host n fewer blood, a host
    /// matching `who` (Drink the Blood of Ahriman; Karavalanisha Vrana's
    /// "this Ravnos", rules-qa 9.1).
    HostDisciplineBloodOff {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        discipline: crate::StaticStr,
        n: u8,
        who: Bearer,
    },
    /// The host burns n blood to attempt any action but a hunt or one
    /// entering combat; this card burns as its action ends (Enrage [PRE]).
    HostActionToll(u8),
    /// The host's directed actions cost it n more blood (Kuta).
    HostDirectedToll(u8),
    /// The host cannot attempt to block older vampires (Kuta).
    HostCannotBlockOlder,
    /// Burned if ranged aggravated damage is inflicted on the host, even
    /// prevented (Drink the Blood of Ahriman).
    BurnedByRangedAggravated,
    /// No Gehenna events can be played (The Fourth Cycle).
    NoGehennaEvents,
    /// Minion cards redirecting a bleed cost +n blood or life (Narrow
    /// Minds).
    RedirectCardsCost(u8),
    /// No combat ends as a strike in the first round of the turn's first
    /// combat between an acting vampire and its vampire blocker (NSA Trio;
    /// LSJ 20050215).
    NoCombatEndsFirstBlockCombat,
    /// Torpor actions and rescues of an older vampire cost +1 blood (Torpid
    /// Blood).
    TorpidBlood,
    /// Cards requiring a superior Discipline cost +n blood, diablerists
    /// aside (The Slow Withering).
    SuperiorCardsCost(u8),
    /// Discipline cards played in an action replaced at its end or an empty
    /// hand, diablerists aside (Blood Weakens).
    HoldDisciplineReplacements,
    /// After each minion phase, ready vampires that did not hunt, of
    /// capacity under the Gehenna events in play, burn 1 blood (Thirst).
    Thirst,
    /// Capacities capped at the card's counters, minimum 1 (Wormwood).
    CapacityCapByCounters,
    /// +n capacity on the host (Camarilla Vitae Slave).
    HostCapacity(u8),
    /// No blood hunt on a diablerist above the counters in capacity who
    /// diablerized a younger vampire (Fueled by Heart's Blood).
    NoBloodHuntAboveCounters,
    /// Burn another event at random each controller's discard phase (The
    /// Uncoiling).
    BurnsAnEventEachDiscard,
    /// 1 pool per vampire in torpor, each discard phase (Dragonbound).
    TorporPoolBurn,
    /// Only vampires that must hunt can hunt (Restricted Vitae).
    OnlyMustHunt,
    /// The sect's vampires are Independent (Fall of the Camarilla, Fall of
    /// the Sabbat).
    SectFallen(Sect),
    /// Absimiliard's Army: after a Methuselah is ousted, burn this card;
    /// as it leaves play, its ghouls are removed from the game.
    GhoulArmy,
    /// An ally burned fighting an acting vampire: 1 counter, `damage`
    /// unpreventable after the combat, burned at `burn_at` (FBI Special
    /// Affairs Division).
    AllyBurnedInCombat { damage: u8, burn_at: u8 },
    /// The controller's vampires get +n bleed while the prey has one in
    /// torpor, read live (Raising the Portcullis).
    OwnBleedWhilePreyTorpor(i8),
    /// The controller's `clan` vampires of capacity `min` or more get +1
    /// bleed against their prey per vampire that prey controls in torpor
    /// (Blessings of the Loa).
    ClanBleedPerPreyTorpor {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        min: u8,
    },
    /// Blockers of the host burn n blood, cumulative (Archon; LSJ 19980225),
    /// one short burning what it has and still blocking (LSJ 19970707).
    BlockersOfHostBurn(u8),
    /// Allies and younger vampires burn n blood or life to attempt to block
    /// the host when `who` matches (Transcendent Laibon).
    SmallBlockersOfHostBurn { n: u8, who: Bearer },
    /// Allies and younger vampires burn n blood or life to perform an
    /// action directed at the host when `who` matches (Transcendent Laibon).
    SmallTargetersCost { n: u8, who: Bearer },
    /// The card burns once its host is not ready or holds fewer than n of
    /// any of these kinds (Transcendent Laibon): `settle_over_capacity`.
    BurnUnlessHostHolds {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        held: crate::StaticSlice<Holding>,
        n: u8,
    },
    /// No blood hunt on the host (Archon).
    NoBloodHuntOnHost,
    /// The card's bearer is Black Hand while Sabbat, read live (Cadet,
    /// Mustajib; LSJ 20070322).
    HostBlackHandWhileSabbat,
    /// The strikes of the minion this card is cannot be dodged: a dodge has
    /// no effect on them (Aggressive Corpse; LSJ 20030902-2).
    UndodgeableStrikes,
    /// Intercept this action for vampires with any of these Disciplines
    /// and for mortal or other allies of these subtypes (The Ailing Spirit
    /// [obe]: Dementation, mortals and mages).
    InterceptModFor {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        disciplines: crate::StaticSlice<crate::StaticStr>,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        subtypes: crate::StaticSlice<crate::library::Label>,
        n: i8,
    },
    /// Minions without the Discipline cannot block this action, allies
    /// included (Cheat the Fates [tem]).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    CannotBlockWithout(crate::StaticStr),
    /// The host vampire is sterile (Barrenness [mal]; `GameState::is_sterile`).
    HostSterile,
    /// Each minion the card chose gets n of the stat while it is in play
    /// (Blessing of the Name: intercept, melee weapon damage).
    ChosenStat { stat: Stat, n: i8 },
    /// The equipment this card is on: as a melee weapon, +n damage each
    /// strike (Blood Tempering; `GameState::melee_damage_bonus`).
    WeaponDamage(u8),
    /// The equipment this card is on prevents n more each time it prevents
    /// damage in combat (Blood Tempering).
    EquipmentPreventsMore(u8),
    /// The bearer gets n of the stat on its non-hunt actions, a card hunt
    /// being a hunt (Decompose).
    BearerOnNonHunt { stat: Stat, n: i8 },
    /// The host cannot use additional strikes, nor play a card giving one
    /// (Decompose; LSJ 20011214-5).
    HostNoAdditionalStrikes,
    /// Every press the host uses costs it n more blood or life, offered
    /// only if payable (Decompose [THN]).
    HostPressCost(u8),
    /// The host gets +n intercept against directed actions (Defender of the
    /// Haven).
    HostInterceptVsDirected(i8),
    /// Bleed actions cost the host n more blood or life (Greater Curse).
    HostBleedToll(u8),
    /// Combat cards cost the host n more blood or life (Greater Curse).
    HostCombatCardsCost(u8),
    /// Any vampire may attempt to block this action, ignoring the prey,
    /// predator and target restrictions (Lord of Serenity [for]).
    VampiresBlockAnywhere,
    /// The host cannot perform directed actions (Shadowed Eyes;
    /// `GameState::no_directed_actions`).
    HostNoDirectedActions,
    /// The host cannot use strikes usable at long range (Shadowed Eyes).
    HostNoRangedStrikes,
    /// Burned or sent to torpor in combat, the host burns instead and deals
    /// n aggravated damage to the opposing minion and its retainers, which
    /// they may prevent (Potio Martyrium; LSJ 20100205, ANK 20181024).
    HostMartyrdom(u8),
    /// The cards the host plays are not replaced until the release
    /// (Minor Curse: the end of the action, [MAL] that turn's discard
    /// phase).
    HostPlaysHeldUntil(crate::state::Release),
    /// The bearer's only subtype is this one, its text kept (Pressing
    /// Flesh: a zombie; LSJ 20100212).
    BearerSubtypeOnly(crate::library::Label),
    /// +n strength for the bearer in combat with a vampire of this sect,
    /// read live (The Black Beast; `GameState::strength_against`).
    BearerStrengthVsSect { sect: Sect, n: u8 },
    /// The bearer's hand strikes deal aggravated damage (Spirit Claws
    /// [PRO][SPI]).
    BearerAggravatedHands,
    /// Other Methuselahs' actions directed at the bearer cost n more blood or
    /// life, paid as they resolve (Safe Passage [OBE]; François Loehr's).
    DirectedAtBearerCostsBloodOrLife(u8),
    /// The vampire bearer can burn `blood` to play a card requiring basic
    /// `discipline` as if it had it, once each turn per copy (Amulet of
    /// Temporal Perception; LSJ 19980303, ANK 20180719-4).
    BearerPaysToPlayAsBasic {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        discipline: crate::StaticStr,
        blood: u8,
    },
    /// Opposing vampires of capacity n or less cannot strike in the first
    /// round, read live (Rock Cat; LSJ 20001126).
    FoesUpToCapacityNoStrikeFirstRound(u8),
    /// Cards requiring these Disciplines can neither be played while the
    /// bearer acts, blocks or is in combat, nor target it (Draeven Softfoot).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    ShunsDiscipline(crate::StaticSlice<crate::StaticStr>),
    /// Marker: a vampire of the clan burning a ready vampire or sending one to
    /// torpor, in combat or by a directed action, may unlock after that minion
    /// phase (Code of Samiel; `Lasting::MayUnlockAfterMinionPhase`).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    UnlockAfterMinionPhaseForClan(crate::StaticStr),
    /// The card burns once its host is not infernal, read live (Maleficia,
    /// Striga).
    InfernalBound,
    /// A Methuselah gains no pool in their own turn without the Edge or a
    /// victory point: it goes to the bank (The Rising; ANK 20181105).
    PoolGainNeedsEdgeOrVp,
    /// No boons can be put in play (Blood Trade).
    NoBoons,
    /// n stealth on directed actions: every minion's, or (`host_only`) the
    /// card's host's (National Guard Support; Persona Non Grata).
    DirectedActionStealth { n: i8, host_only: bool },
    /// The host cannot gain a non-Anarch title: every title but baron
    /// (Persona Non Grata; rules-qa 32.9).
    HostNoNonAnarchTitle,
    /// Each Methuselah may skip their entire turn as it begins; a skip by
    /// the card's controller counts on it, burned at `burn_after` (First
    /// Tradition: The Masquerade; RTR 19941222, LSJ 20031011).
    TurnSkippable { burn_after: u8 },
    /// The acting minion plays cards as a vampire by this grant until the
    /// action ends (Mouthpiece [DOM]).
    ActingPlaysAsVampire(AsVampire),
    /// The card burns as its host unlocks, by any means (Anima Gathering;
    /// `GameState::unlocked_now`).
    HostUnlockBound,
    /// In its controller's unlock phase the host may stay locked
    /// (`Interrupt::MayUnlock`; Anima Gathering).
    HostMayStayLocked,
    /// Reaction cards the host plays while locked are canceled as played,
    /// their cost paid (Blood of Sandman [THA]; ANK 20260216).
    HostReactionsCanceledWhileLocked,
    /// The vampire this card became burns while it holds no Discipline
    /// card, read live (The Becoming).
    BodyBurnedWithoutDisciplineCards,
    /// The host, while of the `bearer` title, may burn this card to play a
    /// card requiring a prince as if a prince (Will of the Council; LSJ
    /// 20101013; "this primogen" read live, rules-qa 9.1, 70.20).
    BurnToPlayAsPrince { bearer: TitleClass },
    /// As a prince goes to torpor, the host, while of the `bearer` title,
    /// may burn this card to take that prince's title, contested (Will of
    /// the Council).
    MayTakeTorporedPrinceTitle { bearer: TitleClass },
    /// Its controller's transfers cannot move counters to or from their
    /// uncontrolled minions (King's Rising).
    NoTransferCounterMoves,
    /// The host must hunt in its controller's minion phase, at capacity too
    /// (XTC-Laced Blood).
    HostMustHunt,
    /// Gaining control of this card gains `gain` pool, losing it (burned,
    /// stolen, contested, moved) burns `loss` (High Museum of Art,
    /// Atlanta; `Engine::settle_control_tolls`).
    ControlToll { gain: u8, loss: u8 },
    /// The bearer gets +1 intercept for the action as a vampire plays an
    /// action modifier requiring one of these Disciplines, needed or not,
    /// once each action per copy (Phased Motion Detector; ANK 20230116, LSJ
    /// 20100329).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    BearerInterceptOnModifier(crate::StaticSlice<crate::StaticStr>),
    /// The bearer cannot have nor be the target of a card requiring one of
    /// these Disciplines or clans: one on it burns (Martinelli's Ring; LSJ
    /// 20080212).
    BearerShunsRequiring {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        disciplines: crate::StaticSlice<crate::StaticStr>,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        clans: crate::StaticSlice<crate::StaticStr>,
    },
    /// The host cannot bleed this card's controller, a redirection to them
    /// included (Minor Boon; PIB 20130711).
    HostCannotBleed,
    /// The bearer cannot play action cards (rules-qa 60.4's list; Set's
    /// Curse's ally).
    BearerNoActionCards,
    /// Blood the bearer spends to play a card whose played mode requires one
    /// of these Disciplines goes onto this card instead of the bank (Retain
    /// the Quick Blood; the first such card on it).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    SpentBloodToCard(crate::StaticSlice<crate::StaticStr>),
    /// This retainer takes no non-aggravated damage (Shell Break).
    RetainerImmuneNonAggravated,
    /// Every vampire of the clan, anyone's, has the Discipline at superior
    /// while this card holds at least that many counters (Khazar's Diary).
    ClanSuperiorAtCounters {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        discipline: crate::StaticStr,
        counters: u8,
    },
    /// The bearer plays no card (Fantasy World).
    BearerPlaysNoCards,
    /// The bearer plays no reaction card (The Eternal Mask).
    BearerNoReactions,
    /// The bearer is immune to non-aggravated damage (Ex Nihilo; LSJ
    /// 20010627: unpreventable or out of combat too).
    BearerImmuneNonAggravated,
    /// The bearer inflicts no damage in combat: its strikes and its own
    /// combat damage reduced to none (Ex Nihilo).
    BearerInflictsNoCombatDamage,
    /// Intercept this action for allies and vampires younger than the
    /// minion, its capacity read live (Perfect Paragon [PRE], Zapaderin).
    InterceptModYoungerThan { than: MinionId, n: i8 },
    /// A minion its controller's prey controls that would be burned is
    /// removed from the game instead, a counter on this card, before
    /// anything keyed to the burn (Charigger, The Axe; LSJ 20071003-2).
    RemovesPreyBurningMinions,
    /// The bearer cannot play cards at a superior Discipline (Fata Amria;
    /// rules-digest D29).
    BearerCannotPlaySuperior,
    /// The bearer may burn this card during its unlock phase instead of
    /// unlocking as normal, unlocked or not (Fata Amria; LSJ 20010814-3,
    /// advanced rules §5.2.2); a bearer not unlocking as normal is asked
    /// only if `held` (Putrefaction, RTR 20070707; Fata Amria not: LSJ
    /// 20020109, Sensory Deprivation).
    MayBurnInsteadOfUnlock { held: bool },
    /// The card's `by` vampire gets +n bleed against the host's controller,
    /// read live (Unholy Penance [PRE]).
    ByBleedAgainstHostController(i8),
    /// Votes against every blood hunt referendum, cast by no Methuselah
    /// (Urban Jungle; `referendum::Source::Event`).
    BloodHuntVotesAgainst(u8),
    /// Out of its controller's turn, an effect unlocking the host or
    /// letting it block as if unlocked costs its user n more pool (Burden
    /// the Mind; `GameState::unlock_toll_on`).
    HostUnlockToll(u8),
    /// The host cannot block the actions of the card controller's minions
    /// (Lesser Boon).
    HostCannotBlockCardController,
    /// The card burns while its host's controller has less than n pool
    /// (Lesser Boon).
    BurnWhileHostControllerPoolBelow(u8),
    /// The host burns n blood after each bleeding action it successfully
    /// performs, ordered among the after-resolution effects (The Damned;
    /// ANK 20180206).
    HostBurnsBloodAfterSuccessfulBleed(u8),
    /// The host, blocking, plays combat cards in the combat its block
    /// began at the superior level of the Disciplines it has (Haven
    /// Affinity; `GameState::block_combatant`).
    BlockerPlaysSuperiorCombat,
    /// The bearer plays cards requiring the card's chosen Discipline as
    /// though it had it at superior (Infernal Pact).
    BearerPlaysChosenAsSuperior,
    /// No effect may begin a new combat with the host (Left for Dead; LSJ
    /// 20020509: `GameState::barred_from_new_combat`).
    HostBarredFromNewCombat,
    /// The bearer's mandatory additional strike (limited) once each combat,
    /// after the first round's normal pair it can take (Black Spiral Buddy;
    /// PIB 20121028).
    AdditionalStrikeOnceEachCombat,
    /// The bearer gets +n stealth on an action played with a mode requiring
    /// any of `disciplines`, once (Marijava Ghoul, Dartmoor, England;
    /// `GameState::discipline_action_stealth`).
    BearerStealthOnActionsRequiring {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        disciplines: crate::StaticSlice<crate::StaticStr>,
        n: i8,
        who: Bearer,
    },
    /// A vampire of another Methuselah burning the bearer in combat or by
    /// an action gains n blood (Young Bloods; `Engine::burner_gains_blood`).
    BurnerVampireGainsBlood(u8),
    /// The bearer vampire plays a card requiring a Discipline it lacks as
    /// if it had it at basic, a counter on this card each time (Infernal
    /// Familiar; `GameState::grant_payers`).
    BearerPlaysMissingAsBasic,
    /// The card's host burns while the counters on this card exceed its
    /// capacity, read live (Infernal Familiar; `settle_bound_burns`).
    HostBurnedOverCounters,
    /// The bearer gets n stealth bleeding the controller of the minion that
    /// played this card, read live (Darksight;
    /// `GameState::bleed_stealth_against`).
    BearerStealthBleedingPlayer(i8),
    /// Vampires of `clan` get +n strength in combat with the bearer
    /// (Vendetta; `GameState::strength_against`).
    ClanStrengthVsBearer {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    /// The bearer cannot maneuver (Lobotomy).
    BearerNoManeuver,
    /// An action card requiring one of these Disciplines has no effect on
    /// the bearer: aimed at it, it fizzles (Lobotomy; `card_void`).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    NoEffectFromActionsRequiring(crate::StaticSlice<crate::StaticStr>),
    /// The bearer vampire with the Discipline at any level has it at
    /// superior (Codex of the Damned; `GameState::granted_level`).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerSuperiorIfHas(crate::StaticStr),
    /// The rulebook hunt gets no +1 stealth, whatever the copies (Strained
    /// Vitae Supply; PIB 20120204: card hunts keep theirs).
    NoUsualHuntStealth,
    /// The card burns once its counters reach the Methuselahs in the game,
    /// read live (Strained Vitae Supply; `Engine::settle_bound_burns`).
    BurnAtMethuselahCounters,
    /// The controller's minions get n stealth on actions directed at their
    /// prey, bleeds only with `bleeds` (Hidden Pathways).
    StealthDirectedAtPrey { n: i8, bleeds: bool },
    /// Opposing vampires in the bearer's combats cannot play cards requiring
    /// these; once the bearer attempted to block, the acting vampire's action
    /// modifiers neither, to the action's end (Blessing of Chaos; LSJ
    /// 20080818).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    BarsOpposingDisciplines(crate::StaticSlice<crate::StaticStr>),
    /// Vampires of capacity below `below` (as the card's owner reads it)
    /// burn n blood to attempt to block the bearer (Redcap Wilder).
    SmallVampireBlockersOfHostBurn { below: u8, n: u8 },
    /// Reaction cards played using these Disciplines cost n more blood
    /// while the bearer meeting `who` acts (Kduva's Mask; PIB 20150924-2).
    BearerActingReactionSurcharge {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        disciplines: crate::StaticSlice<crate::StaticStr>,
        n: u8,
        who: Bearer,
    },
    /// Action scope: the acting minion cannot gain blood, any it would gain
    /// going to the bank (The Eldest Command Undeath; LSJ 20081002).
    ActingCannotGainBlood,
    /// At close range in the normal strike pair, the retainer burns a weapon
    /// the opposing minion has, or inflicts n damage on it, its controller
    /// choosing (Duma Rafiki; `Interrupt::RetainerBurnsWeaponOrDamage`).
    RetainerBurnsWeaponOrDamagesClose(u8),
    /// The bearer plays cards requiring the basic level of each Discipline
    /// a master Discipline card on it gives, as an Independent vampire of
    /// capacity 1, read live (Bima; LSJ 20071006).
    PlaysAsVampireOfCardOn,
    /// The bearer of this clan has an additional level of the Discipline
    /// the card chose (`CardInPlay::discipline`; Reliquary: Akunanse
    /// Remains).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerClanChosenDisciplineLevel(crate::StaticStr),
    /// The bearer meeting `who` gains n capacity, older for every reader
    /// (Reliquary: Akunanse Remains; rules-digest D30).
    BearerCapacity { n: u8, who: Bearer },
    /// When a minion its controller controls would enter combat with an
    /// acting minion (a block), the ally may lock to fight it instead
    /// (Ohoyo Hopoksia; `Interrupt::CombatStandIn`).
    TakesCombatOfOwnMinion,
    /// While its host is unlocked or acting, each unlocked or acting vampire
    /// of the clan gets +n votes, read live (Conductor).
    ClanVotesUnlockedOrActing {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    /// The host meeting `who` mends n points of normal damage for each
    /// blood (Regenerative Blood; `GameState::heal_per_blood`).
    HostHealsPerBlood { n: u8, who: Bearer },
    /// Its bearer gets n bleed bleeding the card's controller (Aversion
    /// [VAL]).
    HostBleedAgainstController(i8),
    /// The card's second chosen vampire may not block its first (King's
    /// Favor; `GameState::cannot_block`).
    ChosenCannotBlockChosen,
    /// Intercept this action for vampires of capacity below `capacity`, as
    /// the acting player reads it, never allies (The Missing Voice [cel]).
    InterceptModVampiresBelow { capacity: u8, n: i8 },
    /// The bearer burns n blood or life as it announces an action or
    /// attempts to block, any minion (Art's Traumatic Essence [MEL]).
    HostBurnsOnAttempt(u8),
    /// As `HandSizePerCounter`, while the bearer is ready (Hourglass of the
    /// Mind [TEM]).
    HandSizePerCounterWhileBearerReady,
    /// The minion that played this card gets n intercept attempting to block
    /// the bearer (Steal the Mind [myt]; Tracker's Mark, +1).
    ByInterceptVsBearer(i8),
    /// The bearer gets n bleed bleeding the controller of the minion that
    /// played this card, read live (Steal the Mind [MYT]).
    BearerBleedAgainstByController(i8),
    /// A vampire successfully taking an action directed at this card's
    /// controller takes n unpreventable damage after resolution (Travelers
    /// Obey the Tenets; ANK 20180206).
    DamagesSuccessfulDirectedVampires(u8),
    /// The bearer cannot use equipment, in combat and out: its equipment's
    /// bonuses, abilities and Disciplines not its (The Wildebeest;
    /// `GameState::equipment_unusable`).
    BearerCannotUseEquipment,
    /// The bearer cannot have retainers (The Wildebeest).
    NoRetainersHeld,
    /// The host, while `who`, may attempt to block a vampire though locked,
    /// not woken (No Secrets From the Magaji; LSJ 20070208).
    HostBlocksVampiresLocked(Bearer),
    /// The card burns once its host's attempt to block a vampire failed, a
    /// prevented one included (No Secrets From the Magaji; LSJ 20090810,
    /// LSJ 20100305).
    BurnsWhenHostFailsToBlockVampire,
    /// The bearer cannot play cards requiring any Discipline, the mode
    /// played (Withering [THN]; rules-digest D29).
    BearerCannotPlayDisciplines,
    /// The host cannot block the minion that played this card
    /// (`CardInPlay::by`; Infection [THN]).
    HostCannotBlockBy,
    /// This card is a path its bearer follows ("Path.": The Path of Tears,
    /// The Path of the Scorched Heart; `GameState::follows_a_path`).
    PathCard,
    /// A vampire of the clan entering play may join the sect
    /// (`Interrupt::MayJoinSect`; Ravnos Acceptance, Revocation of Tyre).
    ClanMayJoinSect {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        sect: Sect,
    },
    /// The bearer is Red List while it holds this card (Trumped-Up Charges,
    /// Ossian's own text; `GameState::is_red_list`).
    HostRedList,
    /// The bearer vampire is considered of this sect, an override the
    /// latest of which applies (Writ of Acceptance;
    /// `GameState::considered_sect`).
    BearerConsideredSect(Sect),
    /// The minion blocking or blocked by the bearer cannot use equipment in
    /// the block's resulting combat (Spiritual Protector; TOM 19951208-2).
    BlockCombatOpponentNoEquipment,
    /// The bearer vampire blocks and plays reactions only in a directed
    /// action targeting it (Polaris Coach).
    BearerBlocksAndReactsOnlyWhenTargeted,
    /// The bearer vampire, blocked, may burn this card and unlock instead
    /// of entering the block's combat (Ghoul Escort; ANK 20181122-1).
    BearerMayCancelBlockCombat,
    /// The bearer takes no bleed action (Caiaphas Smith).
    BearerCannotBleed,
    /// A vampire blocking the bearer is burned after the block's combat
    /// (Caiaphas Smith).
    BlockingVampireBurnedAfterCombat,
    /// The card's chosen minion cannot block the bearer, whoever bears it
    /// (Incriminating Videotape; TOM 19960114).
    ChosenCannotBlockBearer,
    /// As `ImmuneToDirectedActions`, for an ally bearer only (Orb of
    /// Ulain's "this ally").
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    AllyImmuneToDirectedActions(crate::StaticSlice<crate::StaticStr>),
    /// The bearer, while ready, cannot be the target of other Methuselahs'
    /// actions (Trophy: Safe Passage; `GameState::may_direct_at`).
    UntargetableByOthersWhileReady,
    /// The card burns at the end of an action in which its bearer
    /// diablerized (Trophy: Diablerie; LSJ 20050222).
    BurnsAfterBearerDiablerizes,
    /// Its controller's master phase actions, read as the master phase
    /// begins (Not to Be).
    ControllerMasterPhaseActions(i8),
    /// Its controller's discard phase actions, read as the discard phase
    /// begins (Not to Be).
    ControllerDiscardPhaseActions(i8),
    /// The pool its controller burns to unlock an infernal minion by the
    /// trait goes onto this card as counters (Ruins of Charizel; LSJ
    /// 20050228-2).
    CollectsInfernalUnlockPool,
    /// Its counters burn as its controller's predator's discard phase
    /// begins (Ruins of Charizel).
    CountersBurnedInPredatorsDiscardPhase,
    /// Each time the bearer unlocks while of the title class, n
    /// unpreventable environmental damage (The Treatment; LSJ 19980209).
    HostDamagedOnUnlock { n: u8, title: TitleClass },
    /// Vampires of the clan chosen as the card entered play cannot block
    /// the bearer (`CardInPlay::chosen_clan`; Trophy: Clan Respect).
    ChosenClanCannotBlockBearer,
    /// The bearer vampire has the Discipline chosen as the card entered
    /// play at superior (`CardInPlay::discipline`; Trophy: Discipline).
    BearerChosenSuperiorDiscipline,
    /// The card burns while another Methuselah controls an ally of the
    /// subtype (Glass Walker Pact; rules-qa 124.4).
    BurnIfOthersControlSubtype(crate::library::Label),
    /// Its chosen is seen by its controller only (`GameState::legal_view`;
    /// Betrayer).
    ChosenHidden,
    /// The card is against its chosen's controller, uncontested; against
    /// none while it is contested (Betrayer; RTR 19941109).
    AgainstFollowsChosen,
    /// The card burns as its chosen is burned (Betrayer; RTR 19941109).
    BurnsWithChosen,
    /// The minion that put this card on gets +n intercept when the bearer
    /// attempts to bleed the card's controller (Sins of the Cauchemar).
    ByInterceptVsBearerBleedingYou(i8),
    /// The bearer burns n blood to announce a bleed at the card's
    /// controller, unless its card is canceled as played (Tainted Vitae;
    /// `Engine::announce_toll`).
    HostBleedAnnounceTollVsController(u8),
    /// While a vampire in torpor is a diablerie it could take, the bearer
    /// takes no other action; a hunt due may be that diablerie instead
    /// (Undying Thirst; LSJ 20081213-2, 20050324-2).
    OnlyDiablerieWhileAble,
    /// Its host burns while a mortal, read live (Mercy for Seth).
    HostBurnedIfMortal,
    /// Its host's title, while it has one, is worth n votes less during
    /// referendums; the prisci ballots untouched (Rastacourere; LSJ
    /// 20041202).
    HostTitleVoteMinus(u8),
    /// Minions without a title cannot block this action, allies included;
    /// the effective title read live (Anarch Secession). The converse of
    /// `Effect::TitledCannotBlock` (Propaganda bars the titled, allies
    /// free), not one bar.
    CannotBlockUntitled,
    /// Its host burned is removed from the game instead, every other
    /// vampire of its name in the crypts, uncontrolled regions and ash
    /// heaps with it, the crypts then shuffled (The Name Forgotten;
    /// `BurnReplacement::Forgotten`, LSJ 20050611).
    HostForgottenWhenBurned,
    /// Vampires burn n blood to attempt to block the bearer, a cost (adv.
    /// §3.3.3), while it is Black Hand with `black_hand`, read live
    /// (Dominion).
    VampireBlockersOfHostToll { n: u8, black_hand: bool },
    /// The controller's vampires of the sect get +n intercept attempting to
    /// block an action targeting a vampire of the sect they control, read
    /// live (Communal Haven: Temple).
    OwnSectInterceptVsTargetingOwnSect { sect: crate::crypt::Sect, n: i8 },
    /// Every action of the kind costs n more blood, any Methuselah's, paid
    /// as a surcharge (Bureaucratic Overload; `Engine::action_toll`).
    ActionKindToll { kind: ActionKind, n: u8 },
    /// No transfer moves blood to or from the uncontrolled card it is on,
    /// nor back on it banished (Brainwash; LSJ 20010211).
    NoTransfersOnSlot,
    /// Another Methuselah ousted, the turn ends after the action and the
    /// card burns, the ousted one's predator playing next (Last Stand; LSJ
    /// 20090731, 20050808).
    TurnEndsOnOtherOust,
    /// Cards costing blood cost its bearer twice the blood, multiplications
    /// first (Thin-Blooded Seer; PIB 20150917).
    DoublesBloodCosts,
    /// Any Methuselah bringing a vampire from their uncontrolled region
    /// into play burns n pool (Masquerade Enforcement;
    /// `Engine::entry_tolls`).
    ToControlledBurnsPool(u8),
    /// Its host cannot block undirected actions (Kaymakli Barrier;
    /// `GameState::cannot_block`).
    HostCannotBlockUndirected,
    /// As `DisciplineSurchargeAround`, while the bearer acts or is in
    /// combat, not as it attempts to block (Trainer [ANI]).
    DisciplineSurchargeActingOrFighting(
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        crate::StaticSlice<crate::StaticStr>,
        u8,
    ),
    /// Animal retainers on minions other than the bearer lose their text
    /// while the bearer acts or is in combat (Trainer [ANI];
    /// `GameState::text_suppressed`).
    OthersAnimalRetainersLoseTextAround,
    /// Burn this card once its host is infernal, read live (True Faith;
    /// `Engine::settle_bound_burns`).
    NonInfernalBound,
    /// Infernal minions cannot attempt to block the bearer nor strike in a
    /// combat against it, read live (True Faith; `GameState::cannot_block`,
    /// `GameState::cannot_strike_against`).
    InfernalCannotBlockOrStrikeBearer,
    /// In combat, damage the bearer inflicts on infernal minions is
    /// aggravated (True Faith; `GameState::inflicts_aggravated_on`).
    BearerDamageAggravatedOnInfernal,
    /// Each blood its controller transfers in their influence phase to its
    /// chosen vampire adds a counter; at the phase's end, counters there and
    /// on the card reaching that vampire's capacity, it may move to the
    /// ready region (Tomb of Rameses III; LSJ 20030312; RT 20080809).
    CounterPerOwnTransfer,
    /// Burn this card once its chosen vampire leaves its controller's
    /// uncontrolled region (Tomb of Rameses III; `GameState::chosen_slot`).
    ChosenUncontrolledBound,
    /// In combat with a minion of this clan, damage the bearer inflicts is
    /// aggravated (Akhenaten; `GameState::inflicts_aggravated_on`).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerAggravatedVsClan(crate::StaticStr),
    /// The host gets +n intercept during actions requiring any of these
    /// Disciplines (The Ancestor's Talisman; `ActionCtx::host_intercept`).
    HostInterceptOnActionsRequiring {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        disciplines: crate::StaticSlice<crate::StaticStr>,
        n: i8,
    },
    /// The host, if `who`, gets +n bleed against a Methuselah controlling a
    /// ready vampire of `sect`, read live (Priestess of Sekhmet).
    HostBleedAgainstSeatWithReadySect {
        sect: crate::crypt::Sect,
        n: i8,
        who: Bearer,
    },
    /// While the host bleeds, vampires of `sect` get n intercept
    /// (Priestess of Sekhmet; `ActionCtx::host_intercept`'s `against`).
    SectInterceptWhileHostBleeds { sect: crate::crypt::Sect, n: i8 },
    /// Vampires meeting `who` get n bleed against the controller of this
    /// card's host, read live (Madman's Quill).
    VampiresBleedAgainstHostController { n: i8, who: Bearer },
    /// Vampires meeting `who` get n intercept attempting to block the
    /// bearer (Soul Painting; `ActionCtx::host_intercept`'s `against`).
    VampiresInterceptVsBearer { n: i8, who: Bearer },
    /// The bearer performs no action but one burning this card (Reality
    /// [chi]); two copies, none (advanced rules §1.15).
    OnlyActionsBurningThis,
    /// The bearer cannot be the target of directed actions (Reality [chi];
    /// ANK 20200619); undirected ones still reach it.
    NotDirectedAt,
    /// Any minion in combat with the bearer gets +`strength` and
    /// `continue_presses` optional presses to continue that combat (Mark of
    /// Damnation).
    BearersOpponents { strength: i8, continue_presses: u8 },
    /// Minions this card's controller controls inflict +n damage on weapon
    /// strikes dealing some (Mass Reality; `combat::strike_plus`).
    ControllersWeaponStrikeDamage(u8),
    /// The bearer takes n unpreventable environmental damage with each
    /// strike it makes (Putrefaction [THN]).
    HostDamagedWhenStriking(u8),
    /// The bearer may choose not to strike (Putrefaction [THN]); not a
    /// strike committed aside (LSJ 20090528-2-2).
    BearerMayDeclineStrike,
    /// The bearer, locked, burns n more blood to unlock in its unlock
    /// phase; one without it (an ally) stays locked (Extortion [ser]; LSJ
    /// 20020604, LSJ 20011004).
    HostBloodToUnlock(u8),
    /// The host does not lock blocking a vampire of its capacity or less,
    /// read as the block succeeds (Atonement; rules-digest D30).
    HostNoLockBlockingNotOlder,
    /// Bleed actions cost the host n more blood, an ally never paying it
    /// (Condemnation: Betrayed; rules-qa 89.3's shape).
    HostBleedTollBloodOnly(u8),
    /// The host cannot press (Condemnation: Languid [DAI]).
    HostCannotPress,
    /// The host's base strength is n, its modifiers on top (Erosion; LSJ
    /// 19971211-2).
    HostBaseStrength(u8),
    /// The host cannot use melee weapons (Erosion).
    HostNoMeleeWeapons,
    /// The controller's predator bleeding them successfully: the controller
    /// gets the Edge instead (Edge Vitiation [SER]).
    TakesPredatorBleedEdge,
    /// A counter on this card per point of damage successfully inflicted on
    /// its host, at most its capacity (Masochism; LSJ 20030603, 20000208).
    CountersPerDamageTaken,
    /// A counter on this card at the end of each round of combat its host
    /// took damage in, after the presses (Masochism [FOR]; RTR 20030519).
    CounterAtRoundEndIfDamaged,
    /// The host, not yet hunted this turn, takes no other action before its
    /// hunt, its minion phase not ending while one is offered (Triole's
    /// Revenge; TOM 19951214).
    HostHuntsFirst,
    /// The host hunting at full capacity, its hunt unblocked, is burned
    /// (Triole's Revenge; TOM 19951212-3).
    HostBurnedIfHuntsAtCapacity,
    /// The contest of the card this card chose is paid by its controller's
    /// prey, who pays what they have, ousted short (Thanks for the
    /// Donation; RTR 20010711).
    ContestCostPaidByPrey,
    /// Every vampire of the effective title class gets n of `stat` during
    /// `during` (any time, if empty): Beyond Reproach's primogen (votes,
    /// `NoPoliticalActions`).
    TitleStat {
        titled: Titled,
        stat: Stat,
        n: i8,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        during: crate::StaticSlice<crate::decision::ActionKind>,
    },
    /// The clan's vampires `titled` reaches get n votes, copies not adding
    /// (Legacy of Pander; LSJ 20010819, advanced rules §1.15).
    ClanVotesSet {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
        titled: Titled,
    },
    /// Vampires of the clan cannot attempt to block the bearer's actions,
    /// the clan read live (Artistically Inept).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    ClanCannotBlockBearer(crate::StaticStr),
    /// Every Methuselah's vampires of the clan do not unlock as normal, the
    /// clan read live (Children of Osiris).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    ClanDoesNotUnlock(crate::StaticStr),
    /// A vampire of the clan burns n more blood to attempt a block, a cost
    /// of the attempt (Giovanni Discrimination; advanced rules §3.3.3).
    ClanBlockToll {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    /// The bearer casts no votes or ballots in a referendum to call a blood
    /// hunt on it (The Hunt Club).
    CastsNoVotesInBloodHuntOnBearer,
    /// Every Methuselah's minion gets n of `stat` during `during` (The
    /// Malkavian Seven Miseries).
    EveryMinionStat {
        stat: Stat,
        n: i8,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        during: crate::StaticSlice<ActionKind>,
    },
    /// Every Methuselah's vampires of the clan have the level of `from` in
    /// `discipline`, lowered too (Treaty of Laibach; LSJ 20080205).
    ClanDisciplineAs {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        discipline: crate::StaticStr,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        from: crate::StaticStr,
    },
    /// Every Methuselah's vampires of the clan burn n more blood to unlock,
    /// as Extortion's toll (Whispers of the Nictuku).
    ClanBloodToUnlock {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    /// The bearer is burned as the current action or combat ends while its
    /// capacity is below this card's counters (Vicissitude Poisoning).
    HostBurnedAtCountersOverCapacity,
    /// The bearer is not affected by damage from weapons printed "melee
    /// weapon" (Werewolf Pack; rules-qa 116.138, 127.236).
    MeleeWeaponDamageImmune,
    /// Each strike or damaging effect against the bearer inflicts n less,
    /// any source, before prevention (Walks-With-Might; rules-qa 84.6).
    DamageLessFromEach(u8),
    /// The bearer gets n intercept against an acting vampire of the clan,
    /// read live (Walks-With-Might).
    HostInterceptVsActingClan {
        n: i8,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
    },
    /// Master cards cost this card's controller n more pool (Walks-With-
    /// Might; LSJ 20081124-1).
    ControllerMasterSurcharge(u8),
    /// The host cannot take a leave torpor action, a card's included; a
    /// rescue stands (Mummify [ser]; LSJ 19980126;
    /// `GameState::no_leave_torpor`).
    HostNoLeaveTorporAction,
    /// The bearer cannot use ranged weapons, holding them still (Gargoyle
    /// Slave; `GameState::weapon_unusable`).
    HostNoRangedWeapons,
    /// Text the card gives its bearer, read as the bearer's own printed text
    /// (`GameState::printed_mod`; Imperator's Blood Hunt plays and votes).
    // Trap: `Serialize` emits `[Printed]` (for `defs.json`) while `snapshot`
    // deserializes by card name via `snapshot::layers`; never serialize
    // `Modifier`/`Layer` directly in snapshots.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::bearer_prints::deserialize")
    )]
    BearerPrints(crate::StaticSlice<Printed>),
    /// The bearer plays other copies of the cards stored on this card as if
    /// it had the Discipline required, either level, one requirement a play
    /// (Inceptor; LSJ 20090508, 20100317, 19980303).
    BearerPlaysStoredNamesAsIf,
    /// An action stealing the bearer burns it instead, the acting minion
    /// taking n unpreventable damage (Sound of a Breaking Oath; LSJ
    /// 20080205: control never changes; LSJ 20080206: any such action).
    StealReplacedByBurn(u8),
    /// Burned as its bearer commits diablerie (Path of the Void: "Burn this
    /// card if this vampire commits diablerie"; an Amaranth's too).
    BurnsAsBearerDiablerizes,
    /// As `RetainerDamage`, only while `who` holds on the host (Razor Bat:
    /// "When the Gargoyle with this retainer is in combat").
    RetainerDamageWhen { n: u8, who: Bearer },
    /// While in play, this card counts as a master: Discipline card
    /// (Spontaneous Power).
    CountsAsMasterDiscipline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Scope {
    /// While the source card stays in play.
    InPlay,
    /// Until the current action ends.
    Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Layer {
    pub scope: Scope,
    pub modifier: Modifier,
    pub source: CardId,
}

/// The vampire a trained card becomes (Web of Knives Recruit): its clan,
/// sect, what it is born with, and its blood.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub struct Trained {
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    pub clan: crate::StaticStr,
    pub sect: Sect,
    pub born: crate::state::Born,
    pub blood: u8,
}
