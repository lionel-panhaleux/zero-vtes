//! Continuous modifiers and layers
//! (`Modifier`, `Scope`, `Layer`; engine.md §2).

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
    HostVotesWhenCallerYounger(u8),
    HostVotesPerCounterWhenCalling,
    /// Host gets +1 vote per Gehenna card in play in political referendums.
    HostVotesPerGehennaInPolitics,
    /// Card burns once no Gehenna card is in play.
    GehennaBound,
    /// Host gets +X strength each round for X
    /// damage inflicted on it last round.
    HostStrengthPerLastRoundDamage,
    /// Host's controller draws 1 at each press
    /// step start, then discards to hand size.
    DrawEachPressStep,
    /// Strikes at close range use this weapon if bearer can strike.
    CloseStrikesWithThis,
    BearerNoManeuverToLong,
    /// Weapon's strike damage costs n blood per point to mend.
    MendingCost(u8),
    /// Cards matching the card stored on this
    /// card cost controller's vampires +n blood.
    StoredCardsCostBlood(u8),
    /// Card may lock instead of controller's vampire blocking a Camarilla
    /// vampire (`Interrupt::MayLockCardForBlock`).
    LocksInsteadOfBlockerOfCamarilla,
    /// Directed actions at matching `who` bearer
    /// cost acting seat +n pool on resolution.
    DirectedAtBearerCostsPool {
        n: u8,
        who: Bearer,
    },
    /// Bearer has subtype `is` instead of `not`.
    BearerSubtypeInstead {
        is: crate::library::Label,
        not: crate::library::Label,
    },
    /// Once per combat, undodged close strike
    /// with this weapon grants a continue press.
    ContinuePressOnHitOnce,
    /// Bearer gets 1 optional end-combat press in the first round.
    BearerFirstRoundEndPress,
    /// While bearer is Anarch, vampires attempting
    /// directed actions at it skip unlock.
    ActingAtAnarchBearerSkipsUnlock,
    /// If controller is ousted or withdraws,
    /// their predator gains +n VP (RTR 20040501).
    PredatorVpIfOusted(u8),
    /// At game end, unousted controller gains n VP.
    VpAtGameEndIfStanding(u8),
    /// Chosen seats get +n hand size while card stays in play (PIB 20121028).
    HandSizeForChosen(i8),
    /// Vampires with capacity < n do not unlock as normal.
    CapacityBelowDoesNotUnlock(u8),
    /// Each Methuselah gets +n hand size per VP.
    HandSizePerVp(u8),
    HostBleedAgainstPrey(i8),
    /// Bearer gets +n bleed against remembered Methuselah
    /// (`CardInPlay::against`).
    HostBleedAgainstRemembered(i8),
    /// Cards of this name cost +n blood (excludes vampires immune to Gehenna).
    NamedCardsCost(
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        crate::StaticStr,
        u8,
    ),
    HostRecruitDiscount(u8),
    HostVotesWhileControlling {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        name: crate::StaticStr,
        n: i8,
    },
    /// Host gets n intercept during actions
    /// targeting Mithraic members or cards.
    HostInterceptVsMithraic(i8),
    /// `who` host gets n intercept against acting vampires.
    HostInterceptVsVampires {
        n: i8,
        who: Bearer,
    },
    /// Host cannot hunt; forced hunts send it to torpor instead
    /// (locked first if `lock`).
    HostHuntsToTorpor {
        lock: bool,
    },
    /// Opposing ally about to burn in combat is
    /// stolen locked, with n life if at 0.
    HostStealsOpposingAllyOnBurn(u8),
    HostInterceptVsChosen(i8),
    /// Host blocking chosen minion exposes its
    /// controller's hand for that combat.
    OpenHandOfChosenBlocked,
    AlliesInterceptVsVampires(i8),
    /// All imbued get +1 intercept blocking monsters,
    /// non-cumulative, excluding ally grants.
    ImbuedInterceptVsMonsters,
    ImbuedInterceptVsMonstersMod(i8),
    /// Host cannot gain blood; gained blood goes to bank.
    HostCannotGainBlood,
    /// Opposing vampires cannot maneuver close if
    /// bearer is imbued or holds `or_holding`.
    OpposingVampiresNoCloseManeuver {
        or_holding: Holding,
    },
    /// Intercept modifier for monsters this action.
    MonsterInterceptMod(i8),
    /// Host is a Mithraic Mysteries member.
    MithraicMember,
    /// Card in play reducing controller's card costs.
    CostSource(CostSource),
    /// Host untargetable by others' actions; masters on it cost +1 pool.
    Haven,
    /// Non-electronic, non-vehicle, non-weapon
    /// equipment costs controller's minions n less.
    PlainEquipDiscount(u8),
    /// Cards requiring `discipline` cost `clan` vampires
    /// (slave-only if `slave`, live) n less blood.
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
    /// Discard phase action's discard replaces at next unlock phase instead.
    DiscardActionReplacesAtUnlock,
    /// Bearer is immune to frenzy cards while capacity
    /// >= `capacity_at_least` (LSJ 20030607).
    BearerFrenzyImmune {
        capacity_at_least: u8,
    },
    /// While bearer acts or fights, others cannot
    /// play cards requiring these (spec §1.12.2).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    DisciplineBarAround(crate::StaticSlice<crate::StaticStr>),
    /// Bearer vampire is infernal while this card is on it
    /// (no effect on allies).
    BearerInfernal,
    /// Locations (including location-equipment)
    /// cost controller n less (LSJ 20080107).
    LocationDiscount(u8),
    /// Cards with `label` cost everyone +`pool` pool
    /// (only while host ready if `while_host_ready`).
    LabelPoolSurcharge {
        label: crate::library::Label,
        pool: u8,
        while_host_ready: bool,
    },
    /// Minions of the clan get 1 optional maneuver each combat.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    ClanCombatManeuver(crate::StaticStr),
    /// Host gets +1 vote when calling referendums while matching any `Bearer`.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
    )]
    HostVoteWhenCalling(crate::StaticSlice<Bearer>),
    /// Untitled host of `clan` gets +n votes in
    /// referendums called by `clan`, live.
    HostVotesWhenCallerOfClan {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    HostVotesPerOwnBlackHand,
    /// Card burns once controller controls no ready Seraph.
    SeraphBound,
    /// While unlocked, vampires of capacity <=
    /// `max` get n bleed against controller.
    YoungBleedAgainstController {
        max: u8,
        n: i8,
    },
    /// `clan` minions (`own`, `titled`, `during` filters) get n to `stat`.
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
    /// Controller's minions
    /// (`vampires`-only if set, during `during`) get n to `stat`.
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
    /// All vampires of `sect` get n to `stat` during `during` (any if empty).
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
    /// `Sect` vampire's successful hunt gains blood to capacity (RTR 20030519).
    SectHuntToCapacity(Sect),
    /// Minions of the clan do not hunt as normal.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    ClanCannotHunt(crate::StaticStr),
    OwnSectHunt(Sect, u8),
    HostCannotRecruitOrEmploy,
    /// Host gets n optional presses each combat.
    HostCombatPress(u8),
    /// Host gets 1 optional press in combat with a `Sect` vampire, live.
    HostCombatPressVsSect(Sect),
    /// First Discipline card played each turn reveals top; if master, fizzles
    /// and burns `burn` if `disc`.
    FirstDisciplineCardRevealsTop {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        disc: crate::StaticStr,
        burn: u8,
    },
    /// Empty library + short hand at unlock forces
    /// withdrawal; any withdrawal ousts controller.
    ForcedWithdrawals,
    /// Host gets n mandatory continue presses in the first round.
    HostFirstRoundMandatoryPress(u8),
    HostCannotHunt,
    HostCannotDiablerize,
    HostCannotBlock,
    /// Second chosen vampire's non-bleed actions are unblockable.
    SecondChosenUnblockable,
    /// First chosen vampire does not unlock as normal.
    FirstChosenDoesNotUnlock,
    /// +1 Discipline level and +1 capacity on host.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    DisciplineLevel(crate::StaticStr),
    /// Minion completing a successful equip action
    /// unlocks at end of turn, read at end.
    EquipUnlocksEndOfTurn,
    /// As `DisciplineLevel`, using Discipline chosen when played
    /// (`CardInPlay::discipline`).
    ChosenDisciplineLevel,
    /// Bearer vampire gets +1 Discipline level
    /// (no capacity, no effect on allies).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerDisciplineLevel(crate::StaticStr),
    /// As `BearerDisciplineLevel`, for bearers
    /// of `clan` only (rules-digest D31).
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
    /// As `BearerDisciplineLevel`, using chosen Discipline
    /// (`CardInPlay::discipline`).
    BearerChosenDisciplineLevel,
    /// Burns once host's live sect (actual or overridden) is no longer this
    /// sect (LSJ 20100811).
    SectBound(Sect),
    /// Bearer vampire gains one Discipline level per counter in slice order, no
    /// capacity (LSJ 20070320-2).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    BearerCounterLevels(crate::StaticSlice<crate::StaticStr>),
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
    /// Vampires with Discipline at basic play its combat cards as superior.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BasicPlaysSuperiorCombat(crate::StaticStr),
    /// Bearer vampire has Discipline at superior (no effect on allies).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerSuperiorDiscipline(crate::StaticStr),
    /// Named cards cost `pool` more/less (`on_host_only`, `owner_only` scope).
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
    ReactionBloodCost(i8),
    /// Action intercept for allies and vampires < `younger_than`
    /// (0: allies; `u8::MAX`: all).
    InterceptMod {
        younger_than: u8,
        n: i8,
    },
    /// Action intercept for minions with none of `without`.
    InterceptModWithout {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        without: crate::StaticSlice<crate::StaticStr>,
        n: i8,
    },
    NotDirectedByAllyOrCapacityAtMost(u8),
    /// Extra draw (discard afterward) when
    /// replacing a card bearer played as acting.
    ExtraDrawOnReplace,
    /// Action-scoped hunt modifier.
    ActionHunt(i8),
    /// Bearer's mandatory additional strike after each round's normal pair.
    AdditionalStrikeEachRound,
    /// Bearer gets +n hunt (`GameState::hunt_bonus`).
    BearerHunt(u8),
    /// As `BearerHunt`, spent once per turn on successful hunt, even at
    /// capacity (rules-qa 89.1).
    BearerHuntOncePerTurn(u8),
    /// Opposing strikes and damaging effects inflict n less on bearer
    /// (`GameState::damage_reduction`).
    OpposingDamageLess(u8),
    /// Minions with corruption counters get this intercept this action, live.
    CorruptedInterceptMod(i8),
    HostInterceptOnBleedAtYou(i8),
    /// Matching `who` host gets `n` intercept on actions targeting controller
    /// or their card (LSJ 20061222).
    HostInterceptDirectedAtYou {
        n: i8,
        who: Bearer,
    },
    HandSize(i8),
    /// Controller gets +n transfers in their influence phase.
    Transfers(u8),
    /// Controller gets +1 hand size per counter on this card.
    HandSizePerCounter,
    /// Matching `who` host gets `n` to `stat`
    /// during `during` actions (any if empty).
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
    /// Retainer's life loss or burn transfers to host's blood/life, burning
    /// host if empty (ANK 20180525).
    LifeFromHost,
    /// Vampire stealing life from bearer takes 1 environmental damage per point
    /// (RTR 19970630, ANK 20200517-2).
    StealersTakeDamage,
    /// Ally bearer gets +1 strength per life.
    StrengthPerLife,
    /// Ally bearer gets +1 bleed per life above n.
    BleedPerLifeAbove(u8),
    /// Vampire fighting bearer pays +n blood for
    /// cards using a Discipline (rules-digest D29).
    OpposingVampireDisciplineCardsCost(u8),
    /// Damage above n from any single strike or
    /// out-of-combat effect on bearer is ignored.
    DamageCapPerEffect(u8),
    /// +n hand size while bearer is ready and matches `who`.
    HandSizeWhileBearer {
        n: u8,
        who: Bearer,
    },
    /// Blocks cards requiring a non-Laibon title on host or while acting
    /// (`requires_non_laibon_title`).
    NoNonLaibonTitleCards,
    /// `sect` vampires get +X stealth hunting and
    /// X+1 blood on success, X = held `held`.
    SectHuntPerHeld {
        sect: Sect,
        held: Holding,
    },
    /// Matching `who` host gets +1 to `stat` per counter on this card.
    BearerPerCounter {
        stat: Stat,
        who: Bearer,
    },
    /// Anarch bearer gets +n stealth on actions requiring an Anarch.
    StealthOnAnarchActions(u8),
    TitledNonAnarchStrengthVsBearer(u8),
    /// Allies and vampires younger than matching
    /// `who` host get `n` intercept against it.
    YoungerInterceptAgainstBearer {
        n: i8,
        who: Bearer,
    },
    /// Only minions with one of these Disciplines can direct actions at host.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    DirectedOnlyBy(crate::StaticSlice<crate::StaticStr>),
    /// Host burns a counter instead of unlocking; unlocked still burns,
    /// held-locked skips (advanced rules §5.2.2).
    CounterInsteadOfUnlock,
    /// Host rescues (except `not_clan`) cost n less whoever pays, giving `gain`
    /// blood (LSJ 20020304-2, PIB 20110918).
    RescueDiscount {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::opt_static_str::deserialize")
        )]
        not_clan: Option<crate::StaticStr>,
        n: u8,
        gain: u8,
    },
    /// Environmental retainer damage each round, past dodge, stopped by combat
    /// ends (rulebook, advanced rules 5.6.3).
    RetainerDamage(u8),
    /// As `RetainerDamage`, at close range while `when` holds (ANK 20180612).
    RetainerDamageClose {
        n: u8,
        when: RetainerWhen,
    },
    NoCombatEndsAgainstHost,
    CannotBlockVampires,
    /// Vampires of capacity >= n cannot block bearer.
    BigVampiresCannotBlockBearer(u8),
    NoEquipmentOrRetainers,
    NoEquipmentHeld,
    /// Minion entering for predator/prey outside unlock enters locked; younger
    /// than bearer burns 1 blood.
    LocksEnteringFromNeighbours,
    /// Bearer casts no votes or ballots.
    CastsNoVotes,
    /// Minion performs only these actions (empty: cannot act).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
    )]
    OnlyActions(crate::StaticSlice<crate::decision::ActionKind>),
    /// Host cannot have or use ranged weapons
    /// except the named one (LSJ 20060825).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    NoRangedWeaponsExcept(crate::StaticStr),
    /// Vampire playing Auspex in any action (LSJ 20050201) gets no
    /// maneuver/strike in round 1 (ANK 20210614).
    FreezesAuspexFoeFirstRound,
    /// Opposing strike damage at long range (even prevented) burns weapon and
    /// deals bearer n agg (LSJ 20040802).
    BackfiresAtLong(u8),
    /// +1 life per blood opponent spent healing/preventing that round, over
    /// starting life (RTR 20030519, ANK 20171109).
    LifePerFoeBloodLost,
    /// Host's opponent's controller gets -n hand size in combat.
    OpponentHandSizeInCombat(u8),
    /// Host's controller gets +n hand size while host is in combat.
    HandSizeInCombat(u8),
    /// Opposing combatant counts as acting minion, overriding action-redirect
    /// grants (ANK 20211022).
    OpponentActsInCombat,
    /// Host's opponent's controller plays with open hand in combat.
    OpponentOpenHandInCombat,
    /// Combat cards cost vampire bearer n fewer blood.
    BearerCombatCostOff(u8),
    CardDoesNotUnlock,
    /// Host skips normal unlock; other unlock effects still work.
    HostDoesNotUnlock,
    PreyOpenHand,
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerCannotPlay(crate::StaticStr),
    /// Remembered seats (`CardInPlay::against`) get two master phase actions.
    TwoMasterPhaseActionsForChosen,
    /// Discard phase action's discard costs n pool per copy.
    DiscardActionCostsPool(u8),
    /// Remembered seat replaces only as each minion phase ends.
    NoReplaceInMinionPhaseForChosen,
    /// Bleed burns at most n of controller's pool.
    BleedBurnCap(u8),
    /// Non-action modifier blood costs halved rounded down, before other
    /// modifiers (RTR 20070707).
    HalvesBloodCosts,
    /// Emptied in combat, host burns and opponent's controller gains capacity
    /// (`Engine::settle_anathema`).
    Anathema,
    /// Minion cannot be targeted by directed
    /// actions requiring these Disciplines.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    ImmuneToDirectedActions(crate::StaticSlice<crate::StaticStr>),
    /// Ally plays basic Discipline cards as a vampire (`AsVampire`).
    PlaysAsVampire(AsVampire),
    AlliesCannotBlockBearer,
    /// Others' actions targeting host cost +n
    /// blood; allies never pay (rules-qa 73.5).
    TargetedCostsBlood(u8),
    /// Others' actions targeting host cost
    /// monsters +n blood/life on resolution.
    TargetedCostsMonsters(u8),
    /// While ready imbued in play, vampire/ghoul/uncontrolled-blood actions get
    /// -1 stealth, +1 cost (`ActionCtx::makes_vampires`).
    VampireMakingTaxed,
    /// Monster host burns n blood/life
    /// (or what it has) to attempt action/block.
    HostBurnsToAttempt(u8),
    OnlySubtypeBlocksUndirectedHunts(crate::library::Label),
    SubtypeStat {
        label: crate::library::Label,
        stat: Stat,
        n: i8,
    },
    /// Others' cards requiring these Disciplines cost +n blood around
    /// acting/blocked/fighting bearer.
    DisciplineSurchargeAround(
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        crate::StaticSlice<crate::StaticStr>,
        u8,
    ),
    HostDisciplineCardsCost(u8),
    /// Controller's Anarchs may move a counter
    /// to minions hit by hand/melee damage.
    MovesClotsOnHit,
    BlackHandStealth(u8),
    /// Host is Black Hand regardless of sect.
    HostBlackHand,
    /// Host is a Seraph while this card is on it.
    HostSeraph,
    /// Host's capacity is n lower (minimum 1).
    HostCapacityDown(u8),
    /// `Sect` host has +n capacity for other Methuselahs' cards
    /// (LSJ 20051204, ANK 20221208).
    CapacityToOthers(u8, Sect),
    /// `Sect` host gets +1 vote per three cards
    /// on it with this layer (LSJ 20051204).
    HostVotePerThree(Sect),
    /// Card burns once host holds this holding
    /// (`Engine::settle_over_capacity`).
    BurnWhileHostHolds(Holding),
    /// Card burns while `Sect` host holds more of these than capacity
    /// (`Engine::settle_over_capacity`).
    BurnOverCapacity(
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        crate::StaticSlice<Holding>,
        Sect,
    ),
    /// `Sect` host burns one card with this layer after bleed > 2 or directed
    /// at non-mortal (LSJ 20090603).
    BurnOneOnSuccess(Sect),
    /// `Sect` host burns one card with this layer after burning minion,
    /// equipment, or location.
    BurnOneOnBurning(Sect),
    /// While host is in torpor, chosen circle's Blood
    /// Brothers get +1 bleed against controller.
    CircleBleedWhileHostTorpid,
    /// Two on a vampire strip the benefit of its title.
    NoConfidence,
    /// Burned once chosen minion leaves the ready region.
    ChosenBound,
    /// Moves with 1 blood to opponent entering combat
    /// (Anarchs move it instead).
    MovesAsCombatBegins,
    /// Cards requiring `discipline` cost `who`
    /// host n less blood (ANK 20180719-3).
    HostDisciplineBloodOff {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        discipline: crate::StaticStr,
        n: u8,
        who: Bearer,
    },
    /// Host burns n blood to attempt actions except
    /// hunt/enter-combat; burns at action end.
    HostActionToll(u8),
    HostDirectedToll(u8),
    HostCannotBlockOlder,
    /// Burned if ranged aggravated damage is
    /// inflicted on host, even if prevented.
    BurnedByRangedAggravated,
    NoGehennaEvents,
    /// Minion cards redirecting a bleed cost +n blood or life.
    RedirectCardsCost(u8),
    /// No combat-ends strike in round 1 of
    /// turn's first block combat (LSJ 20050215).
    NoCombatEndsFirstBlockCombat,
    /// Torpor actions and rescues of an older vampire cost +1 blood.
    TorpidBlood,
    /// Cards requiring a superior Discipline cost +n blood
    /// (diablerists exempt).
    SuperiorCardsCost(u8),
    /// Action Discipline cards replace at action end or empty hand
    /// (diablerists exempt).
    HoldDisciplineReplacements,
    /// After minion phase, non-hunting ready vampires
    /// below Gehenna count in capacity burn 1.
    Thirst,
    /// Capacities capped at this card's counters, minimum 1.
    CapacityCapByCounters,
    HostCapacity(u8),
    /// No blood hunt on diablerist above counters
    /// in capacity who diablerized younger.
    NoBloodHuntAboveCounters,
    /// Burns another event at random each controller's discard phase.
    BurnsAnEventEachDiscard,
    /// 1 pool per vampire in torpor each discard phase.
    TorporPoolBurn,
    /// Only vampires forced to hunt can hunt.
    OnlyMustHunt,
    /// Vampires of `Sect` are treated as Independent.
    SectFallen(Sect),
    /// After an oust, burns this card and removes its ghouls from the game.
    GhoulArmy,
    /// Ally burned fighting acting vampire adds counter, deals `damage`
    /// unpreventable, burns at `burn_at`.
    AllyBurnedInCombat {
        damage: u8,
        burn_at: u8,
    },
    /// Controller's vampires get +n bleed while
    /// prey has a vampire in torpor, live.
    OwnBleedWhilePreyTorpor(i8),
    /// Controller's `clan` vampires of capacity >=
    /// `min` get +1 bleed per prey torpor vampire.
    ClanBleedPerPreyTorpor {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        min: u8,
    },
    /// Blockers of host burn n blood
    /// (cumulative, LSJ 19980225; short still blocks, LSJ 19970707).
    BlockersOfHostBurn(u8),
    /// Allies and younger vampires burn n
    /// blood/life attempting to block `who` host.
    SmallBlockersOfHostBurn {
        n: u8,
        who: Bearer,
    },
    /// Allies and younger vampires burn n blood/life
    /// for directed actions at `who` host.
    SmallTargetersCost {
        n: u8,
        who: Bearer,
    },
    /// Burns once host is unready or holds < n of `held`
    /// (`settle_over_capacity`).
    BurnUnlessHostHolds {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        held: crate::StaticSlice<Holding>,
        n: u8,
    },
    NoBloodHuntOnHost,
    /// Bearer is Black Hand while Sabbat, read live (LSJ 20070322).
    HostBlackHandWhileSabbat,
    /// Minion's strikes cannot be dodged (LSJ 20030902-2).
    UndodgeableStrikes,
    /// Action intercept for vampires with
    /// `disciplines` and allies of `subtypes`.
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
    /// Minions without the Discipline cannot
    /// block this action (allies included).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    CannotBlockWithout(crate::StaticStr),
    /// Host vampire is sterile (`GameState::is_sterile`).
    HostSterile,
    /// Each chosen minion gets n to `stat` while this card stays in play.
    ChosenStat {
        stat: Stat,
        n: i8,
    },
    /// Equipment as melee weapon deals +n damage per strike
    /// (`GameState::melee_damage_bonus`).
    WeaponDamage(u8),
    /// Equipment prevents n more each time it prevents combat damage.
    EquipmentPreventsMore(u8),
    /// Bearer gets n to `stat` on non-hunt actions (card hunts count as hunts).
    BearerOnNonHunt {
        stat: Stat,
        n: i8,
    },
    /// Host cannot use additional strikes or play
    /// cards granting them (LSJ 20011214-5).
    HostNoAdditionalStrikes,
    /// Presses cost host +n blood/life, offered only if payable.
    HostPressCost(u8),
    HostInterceptVsDirected(i8),
    HostBleedToll(u8),
    HostCombatCardsCost(u8),
    /// Any vampire may attempt to block, ignoring prey/predator/target limits.
    VampiresBlockAnywhere,
    /// Host cannot perform directed actions (`GameState::no_directed_actions`).
    HostNoDirectedActions,
    /// Host cannot use strikes usable at long range.
    HostNoRangedStrikes,
    /// Burned/torpored in combat, host burns instead and deals n agg to
    /// opponent/retainers (LSJ 20100205, ANK 20181024).
    HostMartyrdom(u8),
    /// Cards played by host do not replace until `Release`.
    HostPlaysHeldUntil(crate::state::Release),
    /// Bearer's only subtype is this one, keeping printed text (LSJ 20100212).
    BearerSubtypeOnly(crate::library::Label),
    /// Bearer gets +n strength against a `sect` vampire, live
    /// (`GameState::strength_against`).
    BearerStrengthVsSect {
        sect: Sect,
        n: u8,
    },
    BearerAggravatedHands,
    /// Others' directed actions at bearer cost +n blood/life on resolution.
    DirectedAtBearerCostsBloodOrLife(u8),
    /// Once per turn per copy, bearer burns `blood` to play basic `discipline`
    /// (LSJ 19980303, ANK 20180719-4).
    BearerPaysToPlayAsBasic {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        discipline: crate::StaticStr,
        blood: u8,
    },
    /// Opposing vampires of capacity <= n cannot
    /// strike in round 1, live (LSJ 20001126).
    FoesUpToCapacityNoStrikeFirstRound(u8),
    /// Cards requiring these Disciplines cannot
    /// be played around bearer or target it.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    ShunsDiscipline(crate::StaticSlice<crate::StaticStr>),
    /// Marker: clan vampire burning/torporing ready vampire may unlock after
    /// phase (`Lasting::MayUnlockAfterMinionPhase`).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    UnlockAfterMinionPhaseForClan(crate::StaticStr),
    /// Card burns once host is not infernal, live.
    InfernalBound,
    /// Active seat gains no pool on own turn without
    /// Edge or VP; goes to bank (ANK 20181105).
    PoolGainNeedsEdgeOrVp,
    NoBoons,
    /// n stealth on directed actions (everyone's, or host's if `host_only`).
    DirectedActionStealth {
        n: i8,
        host_only: bool,
    },
    /// Host cannot gain non-Anarch titles
    /// (anything except baron; spec §3.7.6.2).
    HostNoNonAnarchTitle,
    /// Seats may skip their turn at start; controller's skips count toward
    /// `burn_after` (RTR 19941222, LSJ 20031011).
    TurnSkippable {
        burn_after: u8,
    },
    /// Acting minion plays cards as a vampire until action end.
    ActingPlaysAsVampire(AsVampire),
    /// Card burns when host unlocks by any means (`GameState::unlocked_now`).
    HostUnlockBound,
    /// Host may stay locked in its controller's unlock phase
    /// (`Interrupt::MayUnlock`).
    HostMayStayLocked,
    /// Reactions played by host while locked are
    /// canceled on play, cost paid (ANK 20260216).
    HostReactionsCanceledWhileLocked,
    /// Vampire this card became burns while holding no Discipline cards, live.
    BodyBurnedWithoutDisciplineCards,
    /// `bearer`-titled host may burn this to play as prince
    /// (LSJ 20101013; bearer read live, ANK 20180719-3).
    BurnToPlayAsPrince {
        bearer: TitleClass,
    },
    /// When a prince goes to torpor, `bearer`-titled host may burn this to take
    /// that title (contested).
    MayTakeTorporedPrinceTitle {
        bearer: TitleClass,
    },
    /// Controller's transfers cannot move
    /// counters to/from uncontrolled minions.
    NoTransferCounterMoves,
    /// Host must hunt in controller's minion phase, even at capacity.
    HostMustHunt,
    /// Gaining control gains `gain` pool; losing it burns `loss`
    /// (`Engine::settle_control_tolls`).
    ControlToll {
        gain: u8,
        loss: u8,
    },
    /// Once per action per copy, bearer gets +1 intercept when a vampire plays
    /// a matching modifier (LSJ 20100329, ANK 20230116).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    BearerInterceptOnModifier(crate::StaticSlice<crate::StaticStr>),
    /// Bearer cannot have or be targeted by cards requiring `disciplines` or
    /// `clans`; existing burn (LSJ 20080212).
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
    /// Host cannot bleed card's controller,
    /// redirections included (PIB 20130711).
    HostCannotBleed,
    /// Bearer cannot play action cards (spec §1.4).
    BearerNoActionCards,
    /// Blood spent by bearer for modes requiring
    /// these Disciplines goes onto this card.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    SpentBloodToCard(crate::StaticSlice<crate::StaticStr>),
    RetainerImmuneNonAggravated,
    /// All `clan` vampires have `discipline` at
    /// superior while this holds >= `counters`.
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
    BearerPlaysNoCards,
    BearerNoReactions,
    /// Bearer is immune to non-aggravated damage, even unpreventable or out of
    /// combat (LSJ 20010627).
    BearerImmuneNonAggravated,
    /// Bearer's strikes and own combat damage are reduced to 0.
    BearerInflictsNoCombatDamage,
    /// Action intercept for allies and vampires
    /// younger than `than`, capacity read live.
    InterceptModYoungerThan {
        than: MinionId,
        n: i8,
    },
    /// Prey's burning minions are removed from game with a counter here before
    /// burn triggers (LSJ 20071003-2).
    RemovesPreyBurningMinions,
    /// Bearer cannot play cards at a superior Discipline (rules-digest D29).
    BearerCannotPlaySuperior,
    /// May burn instead of unlocking even if unlocked
    /// (LSJ 20010814-3, advanced rules §5.2.2); skips if held-locked unless
    /// `held` (LSJ 20020109, RTR 20070707).
    MayBurnInsteadOfUnlock {
        held: bool,
    },
    /// Card's `by` vampire gets +n bleed against host's controller, live.
    ByBleedAgainstHostController(i8),
    /// Votes against every blood hunt referendum (`referendum::Source::Event`).
    BloodHuntVotesAgainst(u8),
    /// Outside controller's turn, unlocking host or letting it block locked
    /// costs +n pool (`GameState::unlock_toll_on`).
    HostUnlockToll(u8),
    HostCannotBlockCardController,
    BurnWhileHostControllerPoolBelow(u8),
    /// Host burns n blood after successful bleed,
    /// ordered in after-resolution (ANK 20180206).
    HostBurnsBloodAfterSuccessfulBleed(u8),
    /// Blocking host plays combat cards at superior for Disciplines it has
    /// (`GameState::block_combatant`).
    BlockerPlaysSuperiorCombat,
    /// Bearer plays cards requiring chosen Discipline as if at superior.
    BearerPlaysChosenAsSuperior,
    /// No effect may begin a new combat with host
    /// (LSJ 20020509; `GameState::barred_from_new_combat`).
    HostBarredFromNewCombat,
    /// Mandatory additional strike once per combat
    /// after round 1's normal pair (PIB 20121028).
    AdditionalStrikeOnceEachCombat,
    /// `who` bearer gets +n stealth once per action requiring any of
    /// `disciplines` (`GameState::discipline_action_stealth`).
    BearerStealthOnActionsRequiring {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        disciplines: crate::StaticSlice<crate::StaticStr>,
        n: i8,
        who: Bearer,
    },
    /// Another Methuselah's vampire burning bearer in combat/action gains n
    /// blood (`Engine::burner_gains_blood`).
    BurnerVampireGainsBlood(u8),
    /// Bearer plays lacking Discipline as basic, adding a counter per play
    /// (`GameState::grant_payers`).
    BearerPlaysMissingAsBasic,
    /// Host burns while this card's counters > host's capacity, live
    /// (`settle_bound_burns`).
    HostBurnedOverCounters,
    /// Bearer gets n stealth bleeding the player of this card, live
    /// (`GameState::bleed_stealth_against`).
    BearerStealthBleedingPlayer(i8),
    ClanStrengthVsBearer {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    BearerNoManeuver,
    /// Action card requiring these Disciplines
    /// fizzles if aimed at bearer (`card_void`).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    NoEffectFromActionsRequiring(crate::StaticSlice<crate::StaticStr>),
    /// Bearer vampire with Discipline at any level has it at superior
    /// (`GameState::granted_level`).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerSuperiorIfHas(crate::StaticStr),
    /// Rulebook hunt gets no +1 stealth; card hunts keep theirs (PIB 20120204).
    NoUsualHuntStealth,
    /// Card burns when counters reach surviving Methuselah count, live
    /// (`Engine::settle_bound_burns`).
    BurnAtMethuselahCounters,
    StealthDirectedAtPrey {
        n: i8,
        bleeds: bool,
    },
    /// Opponents in combat
    /// (and acting vampire's modifiers once bearer attempts block) cannot play
    /// these (LSJ 20080818).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    BarsOpposingDisciplines(crate::StaticSlice<crate::StaticStr>),
    /// Vampires of capacity < `below` (as card owner reads it)
    /// burn n blood to attempt blocking.
    SmallVampireBlockersOfHostBurn {
        below: u8,
        n: u8,
    },
    /// Reactions using `disciplines` cost +n blood
    /// while `who` bearer acts (PIB 20150924-2).
    BearerActingReactionSurcharge {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        disciplines: crate::StaticSlice<crate::StaticStr>,
        n: u8,
        who: Bearer,
    },
    /// Action scope: acting minion cannot gain blood;
    /// gained blood goes to bank (LSJ 20081002).
    ActingCannotGainBlood,
    /// Close range normal strike: retainer burns an opposing weapon or deals n
    /// damage (`Interrupt::RetainerBurnsWeaponOrDamage`).
    RetainerBurnsWeaponOrDamagesClose(u8),
    /// Bearer plays basic Disciplines from attached master cards as cap-1
    /// Independent vampire, live (LSJ 20071006).
    PlaysAsVampireOfCardOn,
    /// Bearer of this clan gets +1 level of chosen Discipline
    /// (`CardInPlay::discipline`).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerClanChosenDisciplineLevel(crate::StaticStr),
    /// `who` bearer gains n capacity for all readers (rules-digest D30).
    BearerCapacity {
        n: u8,
        who: Bearer,
    },
    /// Ally may lock to fight acting minion instead of controller's
    /// blocking/blocked minion (`Interrupt::CombatStandIn`).
    TakesCombatOfOwnMinion,
    /// While host is unlocked/acting, each unlocked/acting
    /// `clan` vampire gets +n votes, live.
    ClanVotesUnlockedOrActing {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    /// `who` host mends n normal damage per blood
    /// (`GameState::heal_per_blood`).
    HostHealsPerBlood {
        n: u8,
        who: Bearer,
    },
    HostBleedAgainstController(i8),
    /// Second chosen vampire cannot block first (`GameState::cannot_block`).
    ChosenCannotBlockChosen,
    /// Action intercept for vampires < `capacity`
    /// (as acting player reads it), never allies.
    InterceptModVampiresBelow {
        capacity: u8,
        n: i8,
    },
    /// Host burns n blood/life when announcing an action or attempting a block.
    HostBurnsOnAttempt(u8),
    HandSizePerCounterWhileBearerReady,
    /// Minion that played this card gets n intercept against bearer.
    ByInterceptVsBearer(i8),
    /// Bearer gets n bleed against controller
    /// of minion that played this card, live.
    BearerBleedAgainstByController(i8),
    /// Vampire succeeding at action directed at controller takes n
    /// unpreventable after resolution (ANK 20180206).
    DamagesSuccessfulDirectedVampires(u8),
    /// Bearer cannot use equipment in or out of combat
    /// (`GameState::equipment_unusable`).
    BearerCannotUseEquipment,
    NoRetainersHeld,
    /// `who` host may attempt to block vampires
    /// while locked without waking (LSJ 20070208).
    HostBlocksVampiresLocked(Bearer),
    /// Card burns when host fails to block a vampire, including prevented
    /// blocks (LSJ 20090810, LSJ 20100305).
    BurnsWhenHostFailsToBlockVampire,
    /// Bearer cannot play cards whose played mode
    /// requires any Discipline (rules-digest D29).
    BearerCannotPlayDisciplines,
    /// Host cannot block the minion that played this card (`CardInPlay::by`).
    HostCannotBlockBy,
    /// Card is a path its bearer follows (`GameState::follows_a_path`).
    PathCard,
    /// Entering `clan` vampire may join `sect` (`Interrupt::MayJoinSect`).
    ClanMayJoinSect {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        sect: Sect,
    },
    /// Host is Red List while holding this card (`GameState::is_red_list`).
    HostRedList,
    /// Bearer vampire is considered `Sect`, latest override wins
    /// (`GameState::considered_sect`).
    BearerConsideredSect(Sect),
    /// Minion blocking or blocked by bearer cannot use equipment in that
    /// block's combat (TOM 19951208-2).
    BlockCombatOpponentNoEquipment,
    /// Bearer vampire blocks and plays reactions
    /// only in directed actions targeting it.
    BearerBlocksAndReactsOnlyWhenTargeted,
    /// Blocked bearer vampire may burn this card and
    /// unlock instead of combat (ANK 20181122-1).
    BearerMayCancelBlockCombat,
    BearerCannotBleed,
    BlockingVampireBurnedAfterCombat,
    /// Chosen minion cannot block bearer
    /// regardless of controller (TOM 19960114).
    ChosenCannotBlockBearer,
    /// As `ImmuneToDirectedActions`, for ally bearers only.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    AllyImmuneToDirectedActions(crate::StaticSlice<crate::StaticStr>),
    /// Ready bearer cannot be targeted by others' actions
    /// (`GameState::may_direct_at`).
    UntargetableByOthersWhileReady,
    /// Card burns at end of action in which bearer diablerized (LSJ 20050222).
    BurnsAfterBearerDiablerizes,
    /// Controller's master phase actions, read at master phase start.
    ControllerMasterPhaseActions(i8),
    /// Controller's discard phase actions, read at discard phase start.
    ControllerDiscardPhaseActions(i8),
    /// Pool burned by controller to unlock infernal
    /// minions goes onto this card (LSJ 20050228-2).
    CollectsInfernalUnlockPool,
    CountersBurnedInPredatorsDiscardPhase,
    /// Unpreventable environmental damage when
    /// unlocking while holding `title` (LSJ 19980209).
    HostDamagedOnUnlock {
        n: u8,
        title: TitleClass,
    },
    /// Vampires of clan chosen on entry cannot block bearer
    /// (`CardInPlay::chosen_clan`).
    ChosenClanCannotBlockBearer,
    /// Bearer vampire has Discipline chosen on entry at superior
    /// (`CardInPlay::discipline`).
    BearerChosenSuperiorDiscipline,
    /// Card burns while another Methuselah controls
    /// an ally of subtype (LSJ 20001114).
    BurnIfOthersControlSubtype(crate::library::Label),
    /// Chosen target visible to controller only (`GameState::legal_view`).
    ChosenHidden,
    /// Card is against chosen's controller while uncontested; none while
    /// contested (RTR 19941109).
    AgainstFollowsChosen,
    /// Card burns when its chosen is burned (RTR 19941109).
    BurnsWithChosen,
    /// Minion that attached this gets +n
    /// intercept when bearer bleeds controller.
    ByInterceptVsBearerBleedingYou(i8),
    /// Host burns n blood to announce bleed at controller unless canceled
    /// (`Engine::announce_toll`).
    HostBleedAnnounceTollVsController(u8),
    /// While able to diablerize a torpid vampire, bearer takes no other action,
    /// even forced hunt (LSJ 20050324-2, 20081213-2).
    OnlyDiablerieWhileAble,
    /// Host burns while a mortal, read live.
    HostBurnedIfMortal,
    /// Host's title loses n votes in referendums;
    /// priscus ballots untouched (LSJ 20041202).
    HostTitleVoteMinus(u8),
    /// Untitled minions (allies included) cannot block; unlike
    /// `Effect::TitledCannotBlock`, effective title read live.
    CannotBlockUntitled,
    /// Burned host and all copies in crypt/uncontrolled/ash removed from game;
    /// crypts shuffled (LSJ 20050611).
    HostForgottenWhenBurned,
    /// Vampires burn n blood as attempt cost to block bearer
    /// (advanced rules §3.3.3), gated by Black Hand if `black_hand`.
    VampireBlockersOfHostToll {
        n: u8,
        black_hand: bool,
    },
    OwnSectInterceptVsTargetingOwnSect {
        sect: crate::crypt::Sect,
        n: i8,
    },
    /// Actions of `kind` cost +n blood as surcharge (`Engine::action_toll`).
    ActionKindToll {
        kind: ActionKind,
        n: u8,
    },
    /// No transfer moves blood on/off this uncontrolled card, nor back if
    /// banished (LSJ 20010211).
    NoTransfersOnSlot,
    /// When another seat is ousted, turn ends after action and card burns;
    /// ousted's predator plays next (LSJ 20050808, 20090731).
    TurnEndsOnOtherOust,
    /// Blood costs doubled for bearer, multiplications first (PIB 20150917).
    DoublesBloodCosts,
    /// Any seat bringing a vampire from uncontrolled into play burns n pool
    /// (`Engine::entry_tolls`).
    ToControlledBurnsPool(u8),
    /// Host cannot block undirected actions (`GameState::cannot_block`).
    HostCannotBlockUndirected,
    /// As `DisciplineSurchargeAround`, only while
    /// bearer acts or fights (not blocking).
    DisciplineSurchargeActingOrFighting(
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        crate::StaticSlice<crate::StaticStr>,
        u8,
    ),
    /// Others' animal retainers lose text while bearer acts or fights
    /// (`GameState::text_suppressed`).
    OthersAnimalRetainersLoseTextAround,
    /// Card burns once host is infernal, live (`Engine::settle_bound_burns`).
    NonInfernalBound,
    /// Infernal minions cannot block bearer or strike against it, live
    /// (`GameState::cannot_block`, `cannot_strike_against`).
    InfernalCannotBlockOrStrikeBearer,
    /// Bearer's combat damage to infernal minions is aggravated
    /// (`GameState::inflicts_aggravated_on`).
    BearerDamageAggravatedOnInfernal,
    /// Tracks controller's influence transfers to chosen; total >= capacity
    /// moves it ready (LSJ 20030312, RT 20080809).
    CounterPerOwnTransfer,
    /// Card burns once chosen leaves controller's uncontrolled region
    /// (`GameState::chosen_slot`).
    ChosenUncontrolledBound,
    /// Combat damage bearer inflicts on `clan` minions is aggravated
    /// (`GameState::inflicts_aggravated_on`).
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    BearerAggravatedVsClan(crate::StaticStr),
    /// Host gets +n intercept during actions requiring `disciplines`
    /// (`ActionCtx::host_intercept`).
    HostInterceptOnActionsRequiring {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
        )]
        disciplines: crate::StaticSlice<crate::StaticStr>,
        n: i8,
    },
    /// `who` host gets +n bleed against seats with ready `sect` vampire, live.
    HostBleedAgainstSeatWithReadySect {
        sect: crate::crypt::Sect,
        n: i8,
        who: Bearer,
    },
    /// `sect` vampires get n intercept while host bleeds
    /// (`ActionCtx::host_intercept`).
    SectInterceptWhileHostBleeds {
        sect: crate::crypt::Sect,
        n: i8,
    },
    /// `who` vampires get n bleed against host's controller, live.
    VampiresBleedAgainstHostController {
        n: i8,
        who: Bearer,
    },
    /// `who` vampires get n intercept blocking bearer
    /// (`ActionCtx::host_intercept`).
    VampiresInterceptVsBearer {
        n: i8,
        who: Bearer,
    },
    /// Bearer performs only actions burning this card; two copies permit none
    /// (advanced rules §1.15).
    OnlyActionsBurningThis,
    /// Bearer untargetable by directed actions
    /// (undirected still hit; ANK 20200619).
    NotDirectedAt,
    BearersOpponents {
        strength: i8,
        continue_presses: u8,
    },
    /// Controlled minions deal +n damage on damaging weapon strikes
    /// (`combat::strike_plus`).
    ControllersWeaponStrikeDamage(u8),
    /// Bearer takes n unpreventable environmental damage per strike made.
    HostDamagedWhenStriking(u8),
    /// Bearer may decline to strike
    /// (committed strikes still fire; LSJ 20090528-2-2).
    BearerMayDeclineStrike,
    /// Locked bearer burns +n blood to unlock; allies stay locked
    /// (LSJ 20011004, LSJ 20020604).
    HostBloodToUnlock(u8),
    /// Host does not lock blocking non-older vampire,
    /// read on block success (rules-digest D30).
    HostNoLockBlockingNotOlder,
    /// Bleeds cost host +n blood; allies never pay (LSJ 20080809-2).
    HostBleedTollBloodOnly(u8),
    HostCannotPress,
    /// Host's base strength is n before modifiers (LSJ 19971211-2).
    HostBaseStrength(u8),
    HostNoMeleeWeapons,
    /// When predator bleeds controller
    /// successfully, controller gains Edge instead.
    TakesPredatorBleedEdge,
    /// Adds 1 counter per damage inflicted on host, capped at capacity
    /// (LSJ 20000208, 20030603).
    CountersPerDamageTaken,
    /// Adds 1 counter at end of round if host
    /// took damage, after presses (RTR 20030519).
    CounterAtRoundEndIfDamaged,
    /// Unhunted host must hunt first; minion phase cannot end while hunt
    /// offered (TOM 19951214).
    HostHuntsFirst,
    /// Host hunting at full capacity unblocked is burned (TOM 19951212-3).
    HostBurnedIfHuntsAtCapacity,
    /// Chosen card's contest cost is paid by controller's
    /// prey, ousted if short (RTR 20010711).
    ContestCostPaidByPrey,
    /// Effective-title vampires matching
    /// `titled` get n to `stat` during `during`.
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
    /// `clan` vampires matching `titled` get n votes, non-cumulative
    /// (LSJ 20010819, advanced rules §1.15).
    ClanVotesSet {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
        titled: Titled,
    },
    /// Vampires of `clan` cannot attempt to block bearer, clan read live.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    ClanCannotBlockBearer(crate::StaticStr),
    /// All `clan` vampires skip normal unlock, clan read live.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str::deserialize")
    )]
    ClanDoesNotUnlock(crate::StaticStr),
    /// `clan` vampires burn +n blood to attempt a block, as attempt cost
    /// (advanced rules §3.3.3).
    ClanBlockToll {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    CastsNoVotesInBloodHuntOnBearer,
    EveryMinionStat {
        stat: Stat,
        n: i8,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_slice::deserialize")
        )]
        during: crate::StaticSlice<ActionKind>,
    },
    /// All `clan` vampires match `from`'s level in `discipline`, including
    /// lowers (LSJ 20080205).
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
    /// All `clan` vampires burn +n blood to unlock.
    ClanBloodToUnlock {
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
        n: u8,
    },
    /// Bearer burned at action/combat end while capacity < counters.
    HostBurnedAtCountersOverCapacity,
    /// Bearer unaffected by damage from weapons printed "melee weapon"
    /// (rules-qa 116.138, 127.236).
    MeleeWeaponDamageImmune,
    /// Strikes and damaging effects inflict n less on
    /// bearer before prevention (ANK 20220409).
    DamageLessFromEach(u8),
    /// Bearer gets n intercept against acting `clan` vampire, live.
    HostInterceptVsActingClan {
        n: i8,
        #[cfg_attr(
            feature = "snapshot",
            serde(deserialize_with = "crate::snapshot::static_str::deserialize")
        )]
        clan: crate::StaticStr,
    },
    /// Master cards cost controller +n pool (LSJ 20081124-1).
    ControllerMasterSurcharge(u8),
    /// Host cannot take leave-torpor actions; rescues still work
    /// (LSJ 19980126; `GameState::no_leave_torpor`).
    HostNoLeaveTorporAction,
    /// Bearer cannot use ranged weapons while holding them
    /// (`GameState::weapon_unusable`).
    HostNoRangedWeapons,
    /// Text granted to bearer as its own printed text
    /// (`GameState::printed_mod`).
    // Trap: `Serialize` emits `[Printed]` (for `defs.json`) while `snapshot`
    // deserializes by card name via `snapshot::layers`; never serialize
    // `Modifier`/`Layer` directly in snapshots.
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::bearer_prints::deserialize")
    )]
    BearerPrints(crate::StaticSlice<Printed>),
    /// Bearer plays stored-card names as if having one required Discipline per
    /// play (LSJ 19980303, 20090508, 20100317).
    BearerPlaysStoredNamesAsIf,
    /// Action stealing bearer burns it and deals acting n unpreventable
    /// (LSJ 20080205, LSJ 20080206).
    StealReplacedByBurn(u8),
    /// Burns when bearer commits diablerie, including blood-huntless forms.
    BurnsAsBearerDiablerizes,
    /// As `RetainerDamage`, only while `who` holds on host.
    RetainerDamageWhen {
        n: u8,
        who: Bearer,
    },
    /// Counts as a master: Discipline card while in play.
    CountsAsMasterDiscipline,
}

impl Modifier {
    /// Whether this layer grants a passive benefit to its bearer that is
    /// suppressed while the bearer cannot use equipment (RTR 20010711; LSJ
    /// 20050204). Drawbacks, restrictions, and non-bearer effects return false.
    pub const fn is_bearer_benefit(self) -> bool {
        match self {
            // Signed bearer modifiers: positive is a benefit, negative a
            // drawback.
            Self::HostBleedAgainstPrey(n)
            | Self::HostBleedAgainstRemembered(n)
            | Self::HostVotesWhileControlling { n, .. }
            | Self::HostInterceptVsMithraic(n)
            | Self::HostInterceptVsVampires { n, .. }
            | Self::HostInterceptVsChosen(n)
            | Self::HostInterceptOnBleedAtYou(n)
            | Self::HostInterceptDirectedAtYou { n, .. }
            | Self::Bearer { n, .. }
            | Self::BearerOnNonHunt { n, .. }
            | Self::HostInterceptVsDirected(n)
            | Self::DirectedActionStealth { n, host_only: true }
            | Self::BearerStealthOnActionsRequiring { n, .. }
            | Self::BearerStealthBleedingPlayer(n)
            | Self::HostBleedAgainstController(n)
            | Self::BearerBleedAgainstByController(n)
            | Self::HostInterceptOnActionsRequiring { n, .. }
            | Self::HostBleedAgainstSeatWithReadySect { n, .. }
            | Self::HostInterceptVsActingClan { n, .. } => n > 0,
            // Signed anti-bearer modifiers: negative helps the bearer.
            Self::YoungerInterceptAgainstBearer { n, .. }
            | Self::ByInterceptVsBearer(n)
            | Self::ByInterceptVsBearerBleedingYou(n)
            | Self::SectInterceptWhileHostBleeds { n, .. }
            | Self::VampiresInterceptVsBearer { n, .. } => n < 0,
            // Unconditionally beneficial passive bearer effects.
            Self::HostVotesWhenCallerYounger(_)
            | Self::HostVotesPerCounterWhenCalling
            | Self::HostVotesPerGehennaInPolitics
            | Self::HostStrengthPerLastRoundDamage
            | Self::CloseStrikesWithThis
            | Self::LocksInsteadOfBlockerOfCamarilla
            | Self::DirectedAtBearerCostsPool { .. }
            | Self::ContinuePressOnHitOnce
            | Self::BearerFirstRoundEndPress
            | Self::ActingAtAnarchBearerSkipsUnlock
            | Self::HostRecruitDiscount(_)
            | Self::HostStealsOpposingAllyOnBurn(_)
            | Self::OpenHandOfChosenBlocked
            | Self::OpposingVampiresNoCloseManeuver { .. }
            | Self::MithraicMember
            | Self::Haven
            | Self::BearerFrenzyImmune { .. }
            | Self::DisciplineBarAround(_)
            | Self::HostVoteWhenCalling(_)
            | Self::HostVotesWhenCallerOfClan { .. }
            | Self::HostVotesPerOwnBlackHand
            | Self::HostCombatPress(_)
            | Self::HostCombatPressVsSect(_)
            | Self::HostFirstRoundMandatoryPress(_)
            | Self::DisciplineLevel(_)
            | Self::ChosenDisciplineLevel
            | Self::BearerDisciplineLevel(_)
            | Self::BearerClanDisciplineLevel { .. }
            | Self::BearerChosenDisciplineLevel
            | Self::BearerCounterLevels(_)
            | Self::BearerSuperiorDiscipline(_)
            | Self::AdditionalStrikeEachRound
            | Self::BearerHunt(_)
            | Self::BearerHuntOncePerTurn(_)
            | Self::OpposingDamageLess(_)
            | Self::StealersTakeDamage
            | Self::StrengthPerLife
            | Self::BleedPerLifeAbove(_)
            | Self::OpposingVampireDisciplineCardsCost(_)
            | Self::DamageCapPerEffect(_)
            | Self::BearerPerCounter { .. }
            | Self::StealthOnAnarchActions(_)
            | Self::DirectedOnlyBy(_)
            | Self::RescueDiscount { .. }
            | Self::RetainerDamage(_)
            | Self::RetainerDamageClose { .. }
            | Self::RetainerDamageWhen { .. }
            | Self::RetainerBurnsWeaponOrDamagesClose(_)
            | Self::RetainerImmuneNonAggravated
            | Self::NoCombatEndsAgainstHost
            | Self::BigVampiresCannotBlockBearer(_)
            | Self::FreezesAuspexFoeFirstRound
            | Self::LifePerFoeBloodLost
            | Self::OpponentHandSizeInCombat(_)
            | Self::OpponentActsInCombat
            | Self::OpponentOpenHandInCombat
            | Self::BearerCombatCostOff(_)
            | Self::HalvesBloodCosts
            | Self::ImmuneToDirectedActions(_)
            | Self::PlaysAsVampire(_)
            | Self::AlliesCannotBlockBearer
            | Self::TargetedCostsBlood(_)
            | Self::TargetedCostsMonsters(_)
            | Self::DisciplineSurchargeAround(..)
            | Self::DisciplineSurchargeActingOrFighting(..)
            | Self::BlackHandStealth(_)
            | Self::HostBlackHand
            | Self::HostSeraph
            | Self::CapacityToOthers(..)
            | Self::HostVotePerThree(_)
            | Self::HostDisciplineBloodOff { .. }
            | Self::HostCapacity(_)
            | Self::BlockersOfHostBurn(_)
            | Self::SmallBlockersOfHostBurn { .. }
            | Self::SmallTargetersCost { .. }
            | Self::NoBloodHuntOnHost
            | Self::HostBlackHandWhileSabbat
            | Self::UndodgeableStrikes
            | Self::WeaponDamage(_)
            | Self::EquipmentPreventsMore(_)
            | Self::HostMartyrdom(_)
            | Self::BearerStrengthVsSect { .. }
            | Self::BearerAggravatedHands
            | Self::DirectedAtBearerCostsBloodOrLife(_)
            | Self::BearerPaysToPlayAsBasic { .. }
            | Self::FoesUpToCapacityNoStrikeFirstRound(_)
            | Self::ShunsDiscipline(_)
            | Self::HostMayStayLocked
            | Self::BurnToPlayAsPrince { .. }
            | Self::MayTakeTorporedPrinceTitle { .. }
            | Self::BearerInterceptOnModifier(_)
            | Self::BearerImmuneNonAggravated
            | Self::BlockerPlaysSuperiorCombat
            | Self::BearerPlaysChosenAsSuperior
            | Self::AdditionalStrikeOnceEachCombat
            | Self::BearerPlaysMissingAsBasic
            | Self::NoEffectFromActionsRequiring(_)
            | Self::BearerSuperiorIfHas(_)
            | Self::BarsOpposingDisciplines(_)
            | Self::SmallVampireBlockersOfHostBurn { .. }
            | Self::BearerActingReactionSurcharge { .. }
            | Self::PlaysAsVampireOfCardOn
            | Self::BearerClanChosenDisciplineLevel(_)
            | Self::BearerCapacity { .. }
            | Self::HostHealsPerBlood { .. }
            | Self::HostBlocksVampiresLocked(_)
            | Self::BearerConsideredSect(_)
            | Self::BlockCombatOpponentNoEquipment
            | Self::BearerMayCancelBlockCombat
            | Self::BlockingVampireBurnedAfterCombat
            | Self::ChosenCannotBlockBearer
            | Self::AllyImmuneToDirectedActions(_)
            | Self::UntargetableByOthersWhileReady
            | Self::ChosenClanCannotBlockBearer
            | Self::BearerChosenSuperiorDiscipline
            | Self::VampireBlockersOfHostToll { .. }
            | Self::OthersAnimalRetainersLoseTextAround
            | Self::InfernalCannotBlockOrStrikeBearer
            | Self::BearerDamageAggravatedOnInfernal
            | Self::BearerAggravatedVsClan(_)
            | Self::NotDirectedAt
            | Self::BearerMayDeclineStrike
            | Self::HostNoLockBlockingNotOlder
            | Self::HostBaseStrength(_)
            | Self::ClanCannotBlockBearer(_)
            | Self::CastsNoVotesInBloodHuntOnBearer
            | Self::MeleeWeaponDamageImmune
            | Self::DamageLessFromEach(_)
            | Self::BearerPrints(_)
            | Self::BearerPlaysStoredNamesAsIf
            | Self::StealReplacedByBurn(_) => true,
            // Drawbacks, restrictions, tolls, bounds, weapon properties, and
            // Methuselah / global / clan / sect / non-bearer effects stay
            // active.
            Self::GehennaBound
            | Self::DrawEachPressStep
            | Self::BearerNoManeuverToLong
            | Self::MendingCost(_)
            | Self::StoredCardsCostBlood(_)
            | Self::BearerSubtypeInstead { .. }
            | Self::PredatorVpIfOusted(_)
            | Self::VpAtGameEndIfStanding(_)
            | Self::HandSizeForChosen(_)
            | Self::CapacityBelowDoesNotUnlock(_)
            | Self::HandSizePerVp(_)
            | Self::NamedCardsCost(..)
            | Self::HostHuntsToTorpor { .. }
            | Self::AlliesInterceptVsVampires(_)
            | Self::ImbuedInterceptVsMonsters
            | Self::ImbuedInterceptVsMonstersMod(_)
            | Self::HostCannotGainBlood
            | Self::MonsterInterceptMod(_)
            | Self::CostSource(_)
            | Self::PlainEquipDiscount(_)
            | Self::ClanDisciplineBloodOff { .. }
            | Self::DiscardActionReplacesAtUnlock
            | Self::BearerInfernal
            | Self::LocationDiscount(_)
            | Self::LabelPoolSurcharge { .. }
            | Self::ClanCombatManeuver(_)
            | Self::SeraphBound
            | Self::YoungBleedAgainstController { .. }
            | Self::ClanStat { .. }
            | Self::OwnMinionsStat { .. }
            | Self::SectStat { .. }
            | Self::SectHuntToCapacity(_)
            | Self::ClanCannotHunt(_)
            | Self::OwnSectHunt(..)
            | Self::HostCannotRecruitOrEmploy
            | Self::FirstDisciplineCardRevealsTop { .. }
            | Self::ForcedWithdrawals
            | Self::HostCannotHunt
            | Self::HostCannotDiablerize
            | Self::HostCannotBlock
            | Self::SecondChosenUnblockable
            | Self::FirstChosenDoesNotUnlock
            | Self::EquipUnlocksEndOfTurn
            | Self::SectBound(_)
            | Self::ClanStealthOnActionsRequiring { .. }
            | Self::BasicPlaysSuperiorCombat(_)
            | Self::CostMod { .. }
            | Self::ReactionBloodCost(_)
            | Self::InterceptMod { .. }
            | Self::InterceptModWithout { .. }
            | Self::NotDirectedByAllyOrCapacityAtMost(_)
            | Self::ExtraDrawOnReplace
            | Self::ActionHunt(_)
            | Self::CorruptedInterceptMod(_)
            | Self::HandSize(_)
            | Self::Transfers(_)
            | Self::HandSizePerCounter
            | Self::LifeFromHost
            | Self::HandSizeWhileBearer { .. }
            | Self::NoNonLaibonTitleCards
            | Self::SectHuntPerHeld { .. }
            | Self::TitledNonAnarchStrengthVsBearer(_)
            | Self::CounterInsteadOfUnlock
            | Self::CannotBlockVampires
            | Self::NoEquipmentOrRetainers
            | Self::NoEquipmentHeld
            | Self::LocksEnteringFromNeighbours
            | Self::CastsNoVotes
            | Self::OnlyActions(_)
            | Self::NoRangedWeaponsExcept(_)
            | Self::BackfiresAtLong(_)
            | Self::HandSizeInCombat(_)
            | Self::CardDoesNotUnlock
            | Self::HostDoesNotUnlock
            | Self::HostBarredFromNewCombat
            | Self::PreyOpenHand
            | Self::BearerCannotPlay(_)
            | Self::TwoMasterPhaseActionsForChosen
            | Self::DiscardActionCostsPool(_)
            | Self::NoReplaceInMinionPhaseForChosen
            | Self::BleedBurnCap(_)
            | Self::Anathema
            | Self::VampireMakingTaxed
            | Self::HostBurnsToAttempt(_)
            | Self::OnlySubtypeBlocksUndirectedHunts(_)
            | Self::SubtypeStat { .. }
            | Self::HostDisciplineCardsCost(_)
            | Self::MovesClotsOnHit
            | Self::HostCapacityDown(_)
            | Self::BurnWhileHostHolds(_)
            | Self::BurnOverCapacity(..)
            | Self::BurnOneOnSuccess(_)
            | Self::BurnOneOnBurning(_)
            | Self::CircleBleedWhileHostTorpid
            | Self::NoConfidence
            | Self::ChosenBound
            | Self::MovesAsCombatBegins
            | Self::HostActionToll(_)
            | Self::HostDirectedToll(_)
            | Self::HostCannotBlockOlder
            | Self::BurnedByRangedAggravated
            | Self::NoGehennaEvents
            | Self::RedirectCardsCost(_)
            | Self::NoCombatEndsFirstBlockCombat
            | Self::TorpidBlood
            | Self::SuperiorCardsCost(_)
            | Self::HoldDisciplineReplacements
            | Self::Thirst
            | Self::CapacityCapByCounters
            | Self::NoBloodHuntAboveCounters
            | Self::BurnsAnEventEachDiscard
            | Self::TorporPoolBurn
            | Self::OnlyMustHunt
            | Self::SectFallen(_)
            | Self::GhoulArmy
            | Self::AllyBurnedInCombat { .. }
            | Self::OwnBleedWhilePreyTorpor(_)
            | Self::ClanBleedPerPreyTorpor { .. }
            | Self::BurnUnlessHostHolds { .. }
            | Self::InterceptModFor { .. }
            | Self::CannotBlockWithout(_)
            | Self::HostSterile
            | Self::ChosenStat { .. }
            | Self::HostNoAdditionalStrikes
            | Self::HostPressCost(_)
            | Self::HostBleedToll(_)
            | Self::HostCombatCardsCost(_)
            | Self::VampiresBlockAnywhere
            | Self::HostNoDirectedActions
            | Self::HostNoRangedStrikes
            | Self::HostPlaysHeldUntil(_)
            | Self::BearerSubtypeOnly(_)
            | Self::UnlockAfterMinionPhaseForClan(_)
            | Self::InfernalBound
            | Self::PoolGainNeedsEdgeOrVp
            | Self::NoBoons
            | Self::DirectedActionStealth {
                host_only: false, ..
            }
            | Self::HostNoNonAnarchTitle
            | Self::TurnSkippable { .. }
            | Self::ActingPlaysAsVampire(_)
            | Self::HostUnlockBound
            | Self::HostReactionsCanceledWhileLocked
            | Self::BodyBurnedWithoutDisciplineCards
            | Self::NoTransferCounterMoves
            | Self::HostMustHunt
            | Self::ControlToll { .. }
            | Self::BearerShunsRequiring { .. }
            | Self::HostCannotBleed
            | Self::BearerNoActionCards
            | Self::SpentBloodToCard(_)
            | Self::ClanSuperiorAtCounters { .. }
            | Self::BearerPlaysNoCards
            | Self::BearerNoReactions
            | Self::BearerInflictsNoCombatDamage
            | Self::InterceptModYoungerThan { .. }
            | Self::RemovesPreyBurningMinions
            | Self::BearerCannotPlaySuperior
            | Self::MayBurnInsteadOfUnlock { .. }
            | Self::BloodHuntVotesAgainst(_)
            | Self::HostUnlockToll(_)
            | Self::HostCannotBlockCardController
            | Self::BurnWhileHostControllerPoolBelow(_)
            | Self::HostBurnsBloodAfterSuccessfulBleed(_)
            | Self::BurnerVampireGainsBlood(_)
            | Self::HostBurnedOverCounters
            | Self::ClanStrengthVsBearer { .. }
            | Self::BearerNoManeuver
            | Self::NoUsualHuntStealth
            | Self::BurnAtMethuselahCounters
            | Self::StealthDirectedAtPrey { .. }
            | Self::ActingCannotGainBlood
            | Self::TakesCombatOfOwnMinion
            | Self::ClanVotesUnlockedOrActing { .. }
            | Self::ChosenCannotBlockChosen
            | Self::InterceptModVampiresBelow { .. }
            | Self::HostBurnsOnAttempt(_)
            | Self::HandSizePerCounterWhileBearerReady
            | Self::DamagesSuccessfulDirectedVampires(_)
            | Self::BearerCannotUseEquipment
            | Self::NoRetainersHeld
            | Self::BurnsWhenHostFailsToBlockVampire
            | Self::BearerCannotPlayDisciplines
            | Self::HostCannotBlockBy
            | Self::PathCard
            | Self::ClanMayJoinSect { .. }
            | Self::HostRedList
            | Self::BearerBlocksAndReactsOnlyWhenTargeted
            | Self::BearerCannotBleed
            | Self::BurnsAfterBearerDiablerizes
            | Self::ControllerMasterPhaseActions(_)
            | Self::ControllerDiscardPhaseActions(_)
            | Self::CollectsInfernalUnlockPool
            | Self::CountersBurnedInPredatorsDiscardPhase
            | Self::HostDamagedOnUnlock { .. }
            | Self::BurnIfOthersControlSubtype(_)
            | Self::ChosenHidden
            | Self::AgainstFollowsChosen
            | Self::BurnsWithChosen
            | Self::HostBleedAnnounceTollVsController(_)
            | Self::OnlyDiablerieWhileAble
            | Self::HostBurnedIfMortal
            | Self::HostTitleVoteMinus(_)
            | Self::CannotBlockUntitled
            | Self::HostForgottenWhenBurned
            | Self::OwnSectInterceptVsTargetingOwnSect { .. }
            | Self::ActionKindToll { .. }
            | Self::NoTransfersOnSlot
            | Self::TurnEndsOnOtherOust
            | Self::DoublesBloodCosts
            | Self::ToControlledBurnsPool(_)
            | Self::HostCannotBlockUndirected
            | Self::NonInfernalBound
            | Self::CounterPerOwnTransfer
            | Self::ChosenUncontrolledBound
            | Self::VampiresBleedAgainstHostController { .. }
            | Self::OnlyActionsBurningThis
            | Self::BearersOpponents { .. }
            | Self::ControllersWeaponStrikeDamage(_)
            | Self::HostDamagedWhenStriking(_)
            | Self::HostBloodToUnlock(_)
            | Self::HostBleedTollBloodOnly(_)
            | Self::HostCannotPress
            | Self::HostNoMeleeWeapons
            | Self::TakesPredatorBleedEdge
            | Self::CountersPerDamageTaken
            | Self::CounterAtRoundEndIfDamaged
            | Self::HostHuntsFirst
            | Self::HostBurnedIfHuntsAtCapacity
            | Self::ContestCostPaidByPrey
            | Self::TitleStat { .. }
            | Self::ClanVotesSet { .. }
            | Self::ClanDoesNotUnlock(_)
            | Self::ClanBlockToll { .. }
            | Self::EveryMinionStat { .. }
            | Self::ClanDisciplineAs { .. }
            | Self::ClanBloodToUnlock { .. }
            | Self::HostBurnedAtCountersOverCapacity
            | Self::ControllerMasterSurcharge(_)
            | Self::HostNoLeaveTorporAction
            | Self::HostNoRangedWeapons
            | Self::BurnsAsBearerDiablerizes
            | Self::CountsAsMasterDiscipline
            | Self::ByBleedAgainstHostController(_) => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Scope {
    InPlay,
    Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Layer {
    pub scope: Scope,
    pub modifier: Modifier,
    pub source: CardId,
}

/// Vampire a trained card becomes: clan, sect, born state, and blood.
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
