//! Identifiers and the closed sets a client branches on.

use serde::{Deserialize, Serialize};

/// A seat, in seating order from 0.
pub type Seat = u8;

/// A card copy, as one viewer knows it. Numbered places only: cards on
/// the table (minions, cards in play and stored on them, uncontrolled
/// vampires), face-up piles (ash heaps, removed, limbo) and the viewer's
/// own hand. A card in a hidden place — another seat's hand, any library
/// or crypt — has no number. A card coming into a numbered place from a
/// hidden one takes a fresh number, never one used before for this
/// viewer: a number tells nothing the card's face does not. Numbers
/// differ between viewers; records use the engine's own (one per card,
/// in decklist order).
pub type CopyId = u32;

pub type KrcgId = u32;

/// A decision's number: the decisions taken so far in the game, every
/// seat's. Answers name it; a stale one is refused.
pub type DecisionNo = u64;

/// A closed set of snake_case ids, read tolerantly: a value a later host
/// adds reads as `unknown` (a new id is a minor protocol version).
macro_rules! ids {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            $($(#[$vm])* $v,)*
            /// A value this reader does not know.
            #[serde(other)]
            Unknown,
        }
    };
}
pub(crate) use ids;

ids!(
    /// Who controls a seat at the table (`SeatInfo::kind`).
    SeatKind {
        Human,
        Bot,
        ExternalAgent,
    }
);

ids!(
    /// The active Methuselah's phase.
    Phase {
        Unlock,
        Master,
        Minion,
        Influence,
        Discard,
        /// The game is over.
        Over,
    }
);

ids!(
    /// The window a decision is asked in.
    Window {
        UnlockAbilities,
        MasterPhase,
        /// Terms of a play or an in-play ability, chosen as it is announced.
        PlayTerms,
        /// Choices a mandatory rider needs as it resolves.
        RiderTerms,
        /// Phase-end or between-actions impulse rotation for untimed and
        /// mandatory effects.
        PhaseImpulse,
        /// A card's as-played window: cancels (and wakes, in an action).
        CardAsPlayed,
        MinionPhase,
        ActionAsAnnounced,
        /// Block attempts, modifiers, reactions.
        ActionBlock,
        ActionAfterResolution,
        ActionWouldBeSuccessful,
        ActionBlocksDeclined,
        ActionBlocked,
        ActionAfterCombat,
        TorporBlock,
        RescueCost,
        EntryEffect,
        /// A choice made as an effect resolves.
        ResolutionChoice,
        BlockToll,
        Distribution,
        BloodHuntPolling,
        ReferendumTerms,
        ReferendumPolling,
        DiscardDown,
        ActionTerms,
        LibrarySearch,
        ActionExchange,
        Draw,
        BottomCards,
        InfluenceTransfers,
        DiscardPhase,
        CombatBeforeRange,
        CombatDetermineRange,
        CombatBeforeStrikes,
        CombatStrike,
        CombatBeforeResolution,
        CombatPrevention,
        CombatPreventionAllocation,
        CombatAdditionalStrikes,
        CombatPress,
        CombatEndOfRound,
    }
);

ids!(ActionKind {
    Bleed,
    Hunt,
    LeaveTorpor,
    Rescue,
    Diablerie,
    Employ,
    Recruit,
    Political,
    /// An action card's action (not one of the kinds above).
    Card,
    BurnCard,
    StealCard,
    Equip,
    EquipFrom,
    EquipFound,
    /// An action granted by a card in play or a vampire's ability.
    Ability,
    BecomeAnarch,
    /// Enter combat with a Red List minion.
    RedListHunt,
    /// An imbued gets a power.
    Power,
    /// Burn an incapacitated imbued.
    BurnImbued,
});

ids!(
    /// Where an action stands.
    ActionStep {
        Announced,
        /// Blocks may be attempted.
        Open,
        /// A block is being attempted.
        Attempt,
        /// Blocks declined by all.
        Declined,
        WouldSucceed,
        Blocked,
        AfterCombat,
        Resolved,
        /// A diablerie after the action (the diablerist's choices).
        Diablerie,
    }
);

ids!(
    /// What a minion phase waits for before it may end (`Decision::due`).
    DueKind {
        /// A vampire that must hunt first: no blood, or a card says so
        /// (spec §3.1.4).
        Hunt,
        /// A vampire's printed mandatory action (Elen Kamjian).
        Action,
        /// A card taking control of its host this phase (Puppet Master).
        TakeControl,
        /// A vampire that must bleed (Chain of Command).
        Bleed,
    }
);

ids!(
    /// A vampire's sect (rulebook "Vampiric Sects").
    Sect {
        Camarilla,
        Anarch,
        Independent,
        Sabbat,
        Laibon,
    }
);

ids!(
    /// A minion's trait (rulebook "Traits"), printed or gained; a trait
    /// with a parameter (Slave, a circle) is not one of them.
    Trait {
        /// Black Hand: printed, or become so (Mateusz Kazimirski).
        BlackHand,
        /// Infernal: printed, a Great Beast's, a Fury's.
        Infernal,
        /// On the Red List.
        RedList,
        /// Blood Cursed.
        BloodCursed,
        /// Scarce: 3 pool burned as it is influenced out for each vampire
        /// of its clan already controlled.
        Scarce,
        /// Sterile: it cannot act to put new vampires in play.
        Sterile,
        /// Seraph: a Black Hand trait (Tattoo Signal requires one).
        Seraph,
        /// Follows the Path of Caine (printed, or followed since; its
        /// benefits a Sabbat vampire's only).
        PathOfCaine,
        /// Follows the Path of Cathari.
        PathOfCathari,
        /// Follows the Path of Death and the Soul.
        PathOfDeathAndTheSoul,
        /// Follows the Path of Power and the Inner Voice.
        PathOfPowerAndTheInnerVoice,
    }
);

ids!(MinionKind {
    Vampire,
    Ally,
    /// A library card as a vampire.
    Created,
    Token,
    /// A crypt card as a mortal ally (rulebook "Appendix: Imbued Rules").
    Imbued,
});

ids!(
    /// A seat's zone.
    Zone {
        Crypt,
        Library,
        Hand,
        AshHeap,
        Removed,
        Uncontrolled,
        Ready,
        Torpor,
        /// In play on no minion.
        InPlay,
        /// A card being played, not resolved yet.
        Limbo,
        /// Stored on a card in play (`ZoneRef::on`).
        Stored,
        /// In the uncontrolled region with training counters (Web of
        /// Knives Recruit), out of play: the view's `training`.
        Training,
        /// The incapacitated region: imbued that lost their last life,
        /// controlled, not ready (rulebook "Appendix: Imbued Rules" 5).
        Incapacitated,
        /// The research area (Research): face down, its cards seen by
        /// their owner only; the view's `research`.
        Research,
    }
);

ids!(Range { Close, Long });

ids!(StrikeKind {
    Hand,
    Melee,
    Dodge,
    CombatEnds,
    Damage,
    StealBlood,
    TorporOrBurn,
    Torpor,
    /// A strike whose effect is its card's text.
    CardEffect,
    BurnWeapon,
    /// The opponent's weapon named with the strike moves to the striker;
    /// not sent since 2.30.0 (`StealEquipment`).
    StealWeapon,
    BurnEquipment,
    RangedBurnEquipment,
    Corrupt,
    /// Life burned from the opposing ally (`n`), not damage (Argent Baton).
    BurnLife,
    /// The opponent's equipment named with the strike moves to the striker
    /// (a weapon for Fast Hands and Spider, any for Durga Syn).
    StealEquipment,
    /// The opposing minion taken for good (Pentweret).
    StealMinion,
});

ids!(ReferendumStep {
    Terms,
    Polling,
    Shortfall,
    /// A choice the passed referendum's effect asks.
    Choose,
});

ids!(
    /// Where votes come from.
    VoteSource {
        /// A vampire casting its votes.
        Vampire,
        /// Votes printed on a minion that does not cast them itself.
        Printed,
        Edge,
        /// A political action card's vote.
        Card,
        /// A card in play's votes.
        InPlay,

        /// Pool burned for votes.
        Pool,
        /// Votes the calling card gives a Methuselah (Trumped-Up Charges).
        Granted,
    }
);

ids!(
    /// What an option does (the engine's choice kinds).
    OptionKind {
        Pass,
        EdgePool,
        PayContest,
        YieldContest,
        Play,
        UseAbility,
        ResolveRider,
        ResolvePrinted,
        BurnInPlay,
        BurnPool,
        BurnBloodFrom,
        SetX,
        Discard,
        FindCard,
        /// Any library card named, the answer's `card` (Precision): one
        /// option for every name.
        NameCard,
        TakeFrom,
        Slot,
        AshVampire,
        DrawLibrary,
        DrawStored,
        Bottom,
        TakeEquipment,
        TakeAction,
        DeclareBlock,
        PayRescue,
        CastVotes,
        CastEdge,
        CastCardVote,
        BurnForVote,
        AllocateTo,
        ChooseSeat,
        ChooseMinion,
        ChooseClan,
        ChooseCircle,
        ChooseDiscipline,
        ChooseCard,
        AllocateToCard,
        Transfer,
        /// Influence phase: move 1 blood from an uncontrolled vampire back to
        /// pool (costs 2 transfers).
        #[serde(alias = "withdraw")]
        TransferBack,
        DrawCrypt,
        InfluenceOut,
        Merge,
        HandStrike,
        UseManeuver,
        UsePress,
        UsePrevent,
        PayBlockToll,
        PayToCancel,
        StrikeCombatEnds,
        RoundStrike,
        TakeDamageAfterResolution,
        CommittedStrike,
        BurnWeaponStrike,
        EmployFromHand,
        BurnBloodForIntercept,
        UnlockForBlood,
        UnlockInfernal,
        ContinueAction,
        GainStrength,
        BurnBloodToAvoid,
        BurnCorruptionToFail,
        BurnCorruptionToUnlock,
        Diablerise,
        CancelCombat,
        /// Announce a withdrawal from the game (§1).
        WithdrawFromGame,
        /// Burn 1 blood from a Sabbat vampire following no path for it to
        /// follow one (§1): `minion`, the path its `value`.
        FollowPath,
        /// Skip one's entire turn (First Tradition: The Masquerade).
        SkipTurn,
        /// After resolution: the acting vampire goes to torpor, ordered
        /// among the window's effects (§1).
        TorporAfterResolution,
        /// As a card is played, the alternative of its requirement `minion`
        /// meets once each game (§1): `value` a clan, sect, title or trait
        /// (`black_hand`, `seraph`, `slave`, `circle`, a path, `flight`,
        /// `untitled`, `not_red_list`, `not_sterile`), or `votes` (a
        /// nondescript "X votes" title for "titled").
        MeetAs,
        /// Combat, before range in the first round: end the combat, the
        /// action card offering it put on the actor (Monomancy).
        EndCombat,
        /// Polling: the votes the calling card gives this Methuselah, all
        /// on `favor`'s side (Trumped-Up Charges).
        CastGrantedVotes,
        /// The version (`mode`) library card `card`, put in play by a
        /// search or a storage card, enters at, among those its vampire's
        /// Disciplines meet (`found_version`).
        Version,
    }
);

ids!(
    /// What a choice an effect asks is for (the engine's interrupt): with
    /// `source`, what the decision chooses. Open: a later engine adds more.
    Purpose {
        /// `seat` moves `card` (Fear of Mekhet) to another justicar or Inner
        /// Circle member, any Methuselah's, in torpor included (ANK 20210109;
        /// not locked by the move); burned if there is none.
        MoveCardToTitled,
        /// Charnas the Imp: its employer about to be burned, `seat` may put
        /// `card` on another minion in play, any Methuselah's; declined, it
        /// burns.
        MoveOffBurnedBearer,
        /// Game of Malkav: `seat` secretly chooses a number (`set_x`, from
        /// 1); another viewer is told a number was chosen, not which.
        SecretNumber,
        /// Alastor: `seat` may search their library for an equipment card
        /// to put on `minion` (`find_card`, or pass), requirements ignored,
        /// for half its cost rounded down; Bauble: a non-unique non-location
        /// one, at no cost.
        SearchEquipFor,
        /// Summon History: `seat` may search library and/or ash heap for an
        /// ally, retainer or equipment costing `n` or less (`take_from`), or
        /// crypt and/or ash heap for a vampire of capacity `n` or less
        /// (`ash_vampire`), to put in play for `minion`; or pass.
        PutInPlaySearch,
        /// A title card moving on (Osebo Kholo): `seat` picks which of the
        /// oldest ready untitled vampires of its clan and sect gets `card`.
        MoveCardToOldest,
        /// Superior Mettle: `minion` may burn `n` blood to prevent the
        /// opposing initial strike's damage this round (`resolve_printed`, or
        /// pass).
        MayPreventForBlood,
        /// Public Vilification short of blood: `seat` picks the next vampire
        /// to receive 1 blood from `minion`.
        ShortfallPicks,
        /// Baba Yaga: `minion` may unlock (`resolve_printed`, or pass).
        MayUnlock,
        /// Curse of Nitocris: `seat` picks the Methuselah who takes control
        /// of `card`.
        GiveCardTo,
        /// Blood Trade: 1 blood from `from` to a vampire of another
        /// Methuselah's, the player's choice.
        GiveBlood,
        /// Heidelberg Castle / Communal Haven: Cathedral: `seat` picks a
        /// second ready vampire (`to`), then moves blood (excess to the bank:
        /// ANK 20170804) and holdable cards (LSJ 19980831) from `from` to
        /// `to`, followed by a return leg from `to` to `from` excluding
        /// blood and cards moved on the first leg.
        MoveBetween,
        /// Diablerie: `seat`'s diablerist (`to`) takes the victim's
        /// (`minion`) equipment, one card at a time, each one it could
        /// hold, until done; the victim then burns (rulebook "Diablerie").
        /// Also Sacrificial Lamb's burn of a vampire in torpor, not a
        /// diablerie.
        DiablerieEquipment,
        /// "Burned unless its controller burns n pool" (Conquest of Humanity):
        /// `seat` pays or lets `card` burn.
        PayOrBurn,
        /// Nightmares upon Nightmares: `minion` is locked unless its
        /// Methuselah discards a card (not replaced until their master phase).
        LockOrDiscard,
        /// Society of Leopold: `minion` burns `n` blood or is burned, its
        /// Methuselah's choice (Pass: burned) — or `card` is burned instead
        /// (Robert Carter: "Carter's employer burns 1 blood, or Carter is
        /// burned").
        BloodOrBurned,
        /// A replacement Visit from the Capuchin would take instead while a
        /// draw alternative applies too: one treatment or the other (ANK
        /// 20200905). `except`: the card being replaced.
        Replacement,
        /// Draw up to hand size, each card from the library or a draw
        /// alternative.
        DrawUp,
        /// Heart of Nizchetus: `left` cards still to draw, `drawn` so far; the
        /// same number then goes to the bottom of the library.
        Draws,
        /// `left` cards still to move from hand to the bottom of the library.
        Bottom,
        /// Black Market Cache's search: up to `left` more cards to put on
        /// `card`.
        StoreSearch,
        /// "After this ally enters play, burn an ally or retainer you control"
        /// (War Ghoul): the controller's pick among the others, the entering
        /// ally itself if there is none (RTR 19961113).
        EntryBurn,
        /// "After this ally enters play, burn it unless you remove an ally or
        /// vampire in your ash heap from the game" (Rotting Behemoth): the
        /// controller may decline, and the ally burns (LSJ 20030701-2).
        EntryRemoveOrBurn,
        /// A block attempt made costly as it goes on (Where the Veil Thins
        /// [OBL], Tenebrous Form [OBT]): its minion pays the `n` blood that
        /// card adds, or resigns the attempt and pays nothing (LSJ
        /// 20031121-2); an ally cannot burn blood.
        BlockToll,
        /// Dawn Operation [for]: the vampire attempting to block may cancel
        /// its attempt (`ChooseMinion` it, or pass).
        CancelAttempt,
        /// Amici Noctis: `left` blood to distribute; first how much to the
        /// pool (at most `cap`), the rest among the ready `clan` vampires.
        MarginPool,
        /// Amici Noctis: `left` blood for the ready `clan` vampires below
        /// capacity, 1 each, offered in arena order from minion `next`: give
        /// or skip, a skip only while enough of them are left.
        MarginBlood,
        /// A minion controlled by `of`, chosen as an effect resolves (Break
        /// the Bonds [obf], The Platinum Protocol [pro]: "the target is chosen
        /// upon resolution", ANK 20240706): locked, if the player wants to, or
        /// given one of the player's corruption counters.
        MinionOf,
        /// Whose corruption counter on `minion` burns, several Methuselahs'
        /// being on it (Aniel).
        CorruptionOwner,
        /// `minion` burns `blood` to be immune to `damage` unpreventable
        /// aggravated damage, or takes it (Rutor's Hand [THA]).
        AvoidDamage,
        /// `seat` looks at `of`'s hand and discards a card of their choice
        /// from it, which `of` replaces (Revelations [aus]). Asked first
        /// with no `of` and `choose_seat` options where several hands may
        /// be the one (Vaticination: each other Methuselah's), then with
        /// `of` and `find_card` options.
        DiscardFromHandOf,
        /// `seat` discards `left` more cards of their choice from hand (Shroud
        /// of Decay [obl]); all `done` are replaced once every discard is made
        /// (advanced rules §6.8.3). `seat` reorders the top `total` cards of
        /// their library (Eulogio Sánchez de los Reyes): `placed` of them
        /// chosen so far, from the top down; the rest still in their old order
        /// below them.
        Reorder,
        /// `seat` discards `n` more cards of their choice from hand; `detail`
        /// `combat` (combat cards only) or `animal` (animals only: Call the
        /// Wild Hunt's X).
        DiscardChosen,
        /// `seat` removes `left` more cards of their choice from `of`'s ash
        /// heap from the game; then `of` burns `pool` pool (Shroud of Decay
        /// [OBL]; LSJ 20090710: there is no order to the ash heap) — from
        /// their own, pool 0, Marchesa Liliana's cost. Burned vampires are ash
        /// heap cards too.
        RemoveFromAsh,
        /// "You can search your library (shuffle afterward), hand and/or ash
        /// heap for a Discipline master card and put it on this new vampire"
        /// (Childe of the Revolution), or on the diablerist of an older
        /// vampire (advanced rules 4): put on, with no as-played window.
        DisciplineSearch,
        /// Learjet, Ira Rivers, Duality: `seat` may draw an additional card
        /// (`DrawLibrary`), the hand then discarded down; or pass.
        MayDrawExtra,
        /// Infernal Pursuit [CEL], several cards replaced at once: one
        /// replacement of `seat`'s and its `extra` additional cards, then as
        /// many discarded, before the next (ANK 20180925-1).
        PursuitDraw,
        /// Those `left` extra cards of `seat`'s discarded, not replaced.
        PursuitDiscard,
        /// Baltimore Purge: `seat` chooses a ready vampire of `of`'s not older
        /// than `host` (the purge's vampire), sent to torpor with it once
        /// every Methuselah's is chosen.
        PurgePick,
        /// "Steal up to n blood" (François Villon G2): `seat` sets how much, 1
        /// to `max`, from `from` to `to` (`SetX`).
        StealUpTo,
        /// "Move up to n blood from the acting vampire to this new vampire"
        /// (Third Tradition: Progeny): `seat` sets how much, 0 to `max` of
        /// what `minion` has, to `to` (`SetX`).
        MoveBloodUpTo,
        /// Antonio d'Erlette (`minion`): a mage ally from `seat`'s library or
        /// hand he could play, put in play, its cost paid (Pass: none); the
        /// library shuffled either way.
        AllySearch,
        /// "Remove a crypt card in your uncontrolled region from the game"
        /// (Wider View): the player's pick, the counters on it to the blood
        /// bank; removed cards are public (LSJ 20080314).
        RemoveUncontrolled,
        /// "As … its controller changes, its controller chooses a ready
        /// vampire they control" (The Rack): none if they have none.
        ChooseForCard,
        /// Garibaldi-Meucci Museum: the ash heap card requiring an Anarch,
        /// then the hand card it is exchanged for.
        ExchangeAnarch,
        /// "If the attached minion is about to leave the ready region, you can
        /// burn this card to gain n pool" (Priority Contract).
        PoolForCard,
        /// "You can lock this card … to gain n pool" (The Black Throne).
        LockForPool,
        /// "You can burn those counters to steal that minion" (Cave of
        /// Apples).
        StealForCorruption,
        /// "You can burn 1 blood from this card to make that vampire Anarch"
        /// (Twilight Camp).
        MakeAnarch,
        /// "That vampire may burn a blood to become anarch" (Jack Drake).
        BurnBloodToAnarch,
        /// `minion` may gain a level of a Discipline its victim had (Cloak of
        /// Blood): `choose_discipline`, or pass.
        GainVictimDiscipline,
        /// `minion` may lock to enter combat with the opposing minion as
        /// the combat ends (Marie-Pierre): `choose_minion`, or pass.
        MayJoinCombat,
        /// A clot counter may move from the card to `minion` (Blade Clot):
        /// `resolve_rider`, or pass.
        MoveClot,
        /// `minion`, with a clot counter, burns (`choose_minion`) or goes to
        /// torpor (pass).
        ClotFate,
        /// A vampire burned a Red List minion: `seat` may award it a trophy
        /// (`take_from`, `resolve_rider`), or pass.
        AwardTrophy,
        /// The trophy moved to `minion`: its effect (`resolve_rider`), or
        /// burned instead (pass).
        TakeChosen,
        /// The circle for the card as it enters (Achilles' Heel):
        /// `choose_circle`.
        ChooseCardCircle,
        /// `minion` may burn blood or the action fails (Detect Authority):
        /// `burn_blood_to_avoid`, or pass.
        BurnOrFail,
        /// `seat` picks a crypt card in the prey's uncontrolled region to
        /// burn half its blood (The World's a Canvas): `slot`.
        PreySlotHalf,
        /// The combat ending, the card may burn for another combat of the
        /// two (Haven Hunting): `resolve_rider`, or pass.
        MayNewCombat,
        /// `seat`, looking at their prey's hand, may take an equipment from
        /// it instead of the one `minion` is equipping (Topaz): `find_card`,
        /// or pass.
        SwapEquipFromPrey,
        /// Ashur Tablets' picks from `seat`'s ash heap: first the card to hand
        /// (a pass chooses none), then up to `left` more shuffled into the
        /// library (a pass stops), `to_library` once the hand card is chosen.
        AshurPicks,
        /// "A non-titled vampire you control becomes Anarch" (Gilbert Duane):
        /// the player's pick, none if they have none.
        BecomesAnarch,
        /// Anarch Convert entering play: "you can remove him from the game to
        /// make a non-titled vampire you control Anarch" — that vampire chosen
        /// (`chosen`), then "either gain 1 pool or draw 1 card from your
        /// crypt". Before any contest (LSJ 20080526, RTR 20180303): `forced`
        /// when he came out beside a copy his Methuselah controls (no
        /// voluntary self-contest); declined, his contests are staged.
        AnarchConvert,
        /// "Add n blood to a `clan` vampire in your uncontrolled region"
        /// (Hunting the Beast [AUS]): the player's pick, none if they have
        /// none. With no clan, any of them, and optional ("may move a counter
        /// from the bank to a vampire in his or her uncontrolled region",
        /// Flames of Insurrection).
        UncontrolledBlood,
        /// "Lock this card or burn n pool" (Bleeding the Vine): `ResolveRider`
        /// locks it (if unlocked), `BurnPool` pays.
        LockOrPay,
        /// "Burns n pool unless they burn a vampire they control with
        /// capacity `cap` or more to burn this card" (Antediluvian
        /// Awakening): `BurnPool` pays, `ChooseMinion` burns that vampire and
        /// the card.
        PoolOrVampire,
        /// "That Methuselah chooses either to burn n pool or to lose all
        /// transfers during his or her next influence phase" (Leandro):
        /// `BurnPool` burns, `Pass` loses the transfers.
        PoolOrNoTransfers,
        /// "Each anarch burns 1 blood or becomes Camarilla" (Waiting Game):
        /// `BurnBloodToAvoid` burns, `Pass` makes it Camarilla.
        BloodOrCamarilla,
        /// Maabara: a library card of one's ash heap onto the location
        /// (`FindCard`).
        StoreOwnAsh,
        /// Maabara: a card on the location to the top of one's library
        /// (`FindCard`).
        StoredToLibraryTop,
        /// "Search your library for a <filter> card … add it to your hand"
        /// (Fortschritt Library): a library card (`FindCard`), or none
        /// (Pass).
        LibraryToHand,
        /// "Search your crypt for a `clan` vampire … move them to your
        /// uncontrolled region (shuffle afterward)" (Disciple of Lazarus): a
        /// crypt card (`Choice::AshVampire`, a CRYPT index), or none (Pass).
        CryptSearch,
        /// Porto de Santos: one of the crypt's top cards to the uncontrolled
        /// region (`AshVampire`), the others to the bottom.
        CryptTopPick,
        /// Solomon Batanea: the slot of `of`'s uncontrolled region that gives
        /// 1 blood to `of`'s pool (`Choice::Slot`, `of`'s region).
        PreySlotToPool,
        /// Erlik entering play: up to `left` more blood moved from `from` to
        /// `seat`'s uncontrolled `clan` vampires, one at a time
        /// (`Choice::Slot`); Pass stops. His contests are staged after (LSJ
        /// 20080526).
        DistributeFrom,
        /// "Move any amount of blood from the Blood Brothers in the <circle>
        /// to any other Blood Brothers in this circle" (Jerry,
        /// Redistribution): one move at a time among `seat`'s — `from` the
        /// source, `to` the destination, then the amount (`Choice::SetX`),
        /// each move a gain of its own (Slake the Thirst; owner, rules-qa
        /// 68.10), one blood move a pair of them (`paired`, source and
        /// destination); Pass ending the moves. With `equipment`, their
        /// equipment too ("move any amount of blood and equipment",
        /// Redistribution), one at a time, as many as wanted (`moving` the one
        /// picked), only to a minion able to hold it. With no `clan` (no
        /// circle: Rave), from the acting minion only to `seat`'s other
        /// ready vampires, an ally's life moved as blood (its last burning
        /// it).
        CircleBlood,
        /// "Move any number of blood counters from your pool to 1 or more
        /// vampires you control" (Gird Minions): a vampire (`to`), then the
        /// amount (`Choice::SetX`), up to its room (rulebook: no more blood
        /// than capacity); Pass ends the moves.
        PoolToVampires,
        /// Legacy: `minion`'s base version searched for in `seat`'s crypt
        /// (`Choice::AshVampire`, taken from the crypt first, then the ash
        /// heap), uncontrolled region (`Choice::Slot`) and ash heap, and
        /// merged with it; Pass finds none. The crypt shuffled after.
        BaseSearch,
        /// New Blood entering play: the circle he belongs to
        /// (`Choice::ChooseCircle`, among `state::circles`), or his own circle
        /// of one (Pass).
        ChooseCircle,
        /// "Move a wraith or zombie ally from your ash heap to your ready
        /// region" (Split the Veil): the player's pick among the allies
        /// matching one of `of`; with `named`, the pick is named for the
        /// action being declared, put in play as it resolves (Hel-Blá).
        AllyFromAsh,
        /// Victor Donaldson: `card`, canceled as `seat` played it, may move
        /// from their ash heap to their library, shuffled (`ResolvePrinted`).
        MayRecycleCanceled,
        /// Malgorzata: the vampire of `seat`'s uncontrolled region to remove,
        /// another than the action's target (`Choice::Slot`).
        NameUncontrolled,
        /// Lázár Dobrescu: named as the action is announced (rules-qa default
        /// readings) — `from`, a vampire with blood in `of`'s uncontrolled
        /// region, then the one of `seat`'s that gets it (`Choice::Slot`).
        NameSlotPair,
        /// The Great Beast's three Disciplines, one at a time (`Choice::Slot`
        /// into `GREAT_BEAST_DISCIPLINES`).
        BeastDisciplines,
        /// The Erciyes Fragments: the library card of `seat`'s prey's ash heap
        /// to move onto `card`, face down (`Choice::FindCard`).
        StorePreyAsh,
        /// The Sargon Fragment: the library card of `seat`'s ash heap the
        /// action declared names.
        NameOwnAshCard,
        /// Hand of Conrad: the vampire of `seat`'s ash heap the action
        /// declared names (`Choice::AshVampire`).
        NameAshVampire,
        /// Giovanni del Georgio: the card two copies of which in `of`'s ash
        /// heap the action declared names (`Terms::PreyAshPair`).
        NameAshPair,
        /// "You can put this card on this vampire" (Fever Pitch [FOR]/[PRE]):
        /// `ChooseMinion` it, or pass — optional, though never worse than the
        /// ash heap: an agent may take it unasked (owner, 2026-10-08: rules-qa
        /// 53.5).
        MayPutOn,
        /// "You can add 1 counter to this location" (Cursed Abattoir):
        /// `ResolveRider` it, or pass — never worse to add (rules-qa 55.6).
        MayAddCounter,
        /// "You can move any aim card the bearer uses to this card" (Light
        /// Intensifying Goggles): the card just used, from the ash heap onto
        /// it (`ResolveRider`), or pass.
        MayStoreAim,
        /// St. Patrick's Cathedral: the library's top cards just reordered
        /// moved to the bottom in the same order (`ResolveRider`), or pass.
        MayBottomTop,
        /// The Path of Lilith: `seat` may lock `card` to put a torture counter
        /// on `minion` (`ResolveRider`), or pass.
        MayTorture,
        /// "You can gain n pool" printed on `minion` (Matasuntha): Pass, or
        /// `ResolvePrinted` to gain it — optional, never worse.
        MayGainPool,
        /// "You can get +n hand size until the end of the turn" printed on
        /// `minion` (Sascha Vykos), once each turn: Pass, or `ResolvePrinted`.
        MayGainHandSize,
        /// A ready titled vampire of `seat`'s was burned or sent to torpor:
        /// the out-of-turn card played for it (Leadership Vacuum), or pass.
        ReadyTitledLeft,
        /// Legion's action announced: the master Discipline card named, from
        /// hand or ash heap (`find_card`).
        NameMasterDiscipline,
        /// Filchware's Pawn Shop's equip action announced: `minion`'s
        /// equipment named in an ash heap, the heap first (`choose_seat`),
        /// then the card (`find_card`; `seat`: that heap, `detail`:
        /// `named`).
        NameAshEquipment,
        /// A card of the hand put face down on `card` (`find_card`):
        /// Storage Annex's one as it is played, replaced; Gift of Proteus's
        /// announced number as its action resolves, one at a time (`n` left),
        /// not replaced.
        StoreOwnHand,
        /// Aaron Fletcher: up to n more equipment cards of the hand, then of
        /// the ash heap, put face down on the card (`FindCard`), or stop.
        StoreUpTo,
        /// "When it enters play, you may pay n pool to make it <title>"
        /// (Victor Pelletier, `minion`): `SetX(n)` pays n pool for the title
        /// its option's effect names (`role`, `detail`: `primogen`,
        /// `prince_of_paris`…), or pass.
        BuyTitle,
        /// "This acting vampire can burn n blood to move the stolen vampire to
        /// your ready region" (Graverobbing [DOM]): `ChooseMinion` it, or
        /// pass.
        MoveForBlood,
        /// "Once each turn, when you draw a card from your library, you may
        /// place that card on the bottom of your library and draw a new card"
        /// (Blackhorse Tanner, `minion`): `DrawLibrary` to do it with `card`,
        /// just drawn, or pass.
        Redraw,
        /// Imbued `minion` gains a conviction card from `seat`'s hand or ash
        /// heap (its library too, shuffled after, when entering play):
        /// `TakeFrom`, or pass.
        GainConviction,
        /// "[n CONVICTION]": imbued `minion` burns its conviction cards one
        /// at a time, `seat` choosing which (`BurnInPlay`) when they differ.
        BurnConvictions,
        /// "[X CONVICTION]" on an equipment found or named rather than played
        /// (Living Wood Staff through Moise Kasavubu, Angel of Berlin):
        /// imbued `minion` burns its convictions one at a time for `card`'s
        /// X (`BurnInPlay`), a pass stopping.
        XConvictions,
        /// An incapacitated imbued burned: ready imbued `minion` may burn a
        /// conviction (`BurnInPlay`) for 1 unpreventable damage to `to`.
        AvengeImbued,
        /// Acting imbued `minion`'s action "costs 1 conviction": `seat`
        /// names which (`BurnInPlay`), burned at resolution.
        NameConviction,
        /// Imbued `minion` entering play: a power requiring its virtue from
        /// `seat`'s library or hand put on it (`TakeFrom`), or pass; the
        /// library shuffled either way.
        PowerSearch,
        /// `seat` may cancel the combat `minion` is in (`CancelCombat`), or
        /// pass: Foresee's imbued (the action continuing as if unblocked
        /// when it blocked), Stone Travel [MYT]'s blocked acting vampire.
        MayCancelCombat,
        /// Goblinism [MYT]: the haven `card` just searched to `seat`'s hand
        /// put on `minion` instead (`FindCard`), its cost paid, or kept
        /// (Pass).
        PutFoundOn,
        /// Nergal: his action card, announced without his reduction and
        /// unpayable now without it — `minion` may take it as it resolves
        /// (`resolve_printed`, or pass).
        ReductionAtResolution,
        /// Dual Form: several of `minion`'s set left the ready region at
        /// once — `seat` chooses the one kept, the others burned.
        DualFormKept,
        /// Unity: `n` more cards requiring an imbued, a creed or a virtue
        /// moved one at a time from `seat`'s ash heap to the top of their
        /// library (`find_card`).
        AshToLibraryTop,
        /// As `AshToLibraryTop`, to the bottom, up to the number (Academia
        /// de Campeões): `Pass` stops.
        AshToLibraryBottom,
        /// Unity: `seat` may cut their library once, `set_x` the cards
        /// moved from the top to the bottom (a pass: no cut).
        CutLibrary,
        /// Steely Tenacity: `seat` replaces the card by taking it back from
        /// their ash heap (`find_card`) or by drawing (`draw_library`).
        RetakeFromAsh,
        /// Conniver: `seat` may lock the card for 1 blood from the bank on
        /// its vampire (`resolve_rider`), or pass.
        MayLockForBlood,
        /// Weirding Stone: the master card looked at on the active
        /// Methuselah's library, burned for blood of the card's bearer
        /// (`resolve_rider`, `n` the blood), or pass.
        MayBurnLookedMaster,
        /// Bamba: `seat` may move `n` blood from `minion` to the new vampire
        /// `target` (`resolve_printed`), or pass.
        MayMoveBlood,
        /// Familial Bond: the blocking Laibon failed; `seat` may make
        /// `minion`'s action fail (`resolve_printed`), or pass.
        MayFailAction,
        /// Familial Bond: `minion` may lock to enter combat with the acting
        /// `to` (`resolve_printed`), or pass.
        MayLockToFight,
        /// Nkishi: `seat` may take an Aye or an Orun from its library or ash
        /// heap onto `minion` (`take_from`), or pass; Static Virtue: from
        /// its hand or library, the second card of a pair owed (no pass).
        SearchOnto,
        /// Aisata Swanou: `seat` moves a hand card to its ash heap
        /// (`discard`) or the top of its library (`take_from` the hand).
        HandCardAway,
        /// Jara Drory: `minion` may burn 1 blood to exchange the card looked
        /// at with one of that ash heap (`find_card`), or pass.
        ExchangeLooked,
        /// Lucas Halton blocked: `minion` may burn 1 blood instead of
        /// locking (`resolve_printed`), or pass and lock.
        MayBurnForBlock,
        /// Kurt Densch: `minion` may burn `n` blood to move the card its
        /// Methuselah looked at to the bottom of the library
        /// (`resolve_printed`), or pass.
        MayBottomLooked,
        /// Rachel Brandywine: as `seat`'s discard phase ends, the cards it
        /// discarded in it may go to its library, shuffled
        /// (`resolve_printed`, `minion` Rachel), or pass.
        MayReturnDiscards,
        /// Orun and Aye over `minion`'s capacity: which kind burns first
        /// (`burn_in_play`), the rest read again after.
        BurnOverCapacity,
        /// Tapestry of Blood: `seat` looked at the top `n` cards of the
        /// library of `target`'s Methuselah (`seat` in the about); one may
        /// burn (`find_card`), or pass.
        BurnFromLibraryTop,
        /// Virolax Facility: a vampire of capacity below `n` from `seat`'s
        /// crypt to their ready region with 1 blood (`ash_vampire`), or
        /// none (pass); the crypt shuffled.
        CryptToReady,
        /// San Lorenzo de El Escorial, named as the action is announced: the
        /// uncontrolled minion of `seat`'s region (`slot`), then (`detail`:
        /// `named`) the blood, 0 up to `n` (`set_x`), `minion` steals from it.
        StealFromSlot,
        /// Mob Rule: `seat` burns 1 blood of a ready vampire of capacity
        /// above `n` (`choose_minion`) for a vote, two above `m`, or passes;
        /// around the table until all pass.
        BloodForVotes,
        /// The Holds: the card of `target`'s Methuselah's ash heap to move
        /// onto `card` (`find_card`).
        StoreFromAshOf,
        /// Cold Amber's Hold: 1 up to `n` blood from `minion` onto `card`
        /// (`set_x`).
        BloodToCardUpTo,
        /// Elysium: Sforzesco Castle: `seat` may lock `card` instead of its
        /// blocking `minion` (`resolve_rider`), or pass and lock the vampire.
        MayLockCardForBlock,
        /// Afifa, The Herald: a ready vampire of `seat`'s other than
        /// `minion` burns 1 blood (`choose_minion`), or `seat` burns 1 pool
        /// (`burn_pool`).
        BloodOrPool,
        /// Development: `seat` replaces it with a card of their research
        /// area (`find_card`) or by drawing (`draw_library`).
        ReplaceFromResearch,
        /// A master: Discipline put on a vampire rather than played (Agent
        /// of Power by Childe of the Revolution's search): `card`'s
        /// Discipline (`choose_discipline`).
        PlacedDiscipline,
        /// Research: a library card to `seat`'s research area, face down
        /// (`find_card`), `about.n` more at most, or no more (`pass`).
        ResearchSearch,
        /// Off Kilter: `seat` may burn the Edge to gain `about.n` pool
        /// (`resolve_printed`, its acting `minion`), or keep it (`pass`).
        MayBurnEdgeForPool,
        /// Scarlet Lore [myt]: a card of `seat`'s library, revealed, to
        /// its top once it is shuffled (`find_card`), or none (`pass`).
        LibraryToTop,
        /// Dagger: equipped from the hand, another copy of `card` from
        /// `seat`'s hand or ash heap onto `minion` (`take_from`), or none
        /// (`pass`).
        SecondCopyOnto,
        /// Dagger and Cleave: `card` out of play as the action ends; the
        /// active Methuselah returns it before Cleave's burn
        /// (`resolve_rider`), or burns first, the card spared (`pass`).
        ReturnBeforeBurn,
        /// Blissful Agony [VAL] played by both combatants: the striker
        /// whose resolves first (`choose_minion`), the other lost.
        RedirectFirst,
        /// Darkness Within beside a steal strike: its drain first
        /// (`resolve_rider`), or the steals first (`pass`).
        DrainBeforeSteals,
        /// La Viuda Blanca's action: how many cards `seat` draws, 1 up to
        /// `about.n` (`set_x`), the hand then discarded down.
        DrawUpTo,
        /// Grotesque entering play: the location bound to `minion`
        /// (`choose_card`); removed from the game once its controller no
        /// longer controls it.
        BindLocation,
        /// Lord Ephraim Wainwright: another copy of `card`, the action card
        /// `minion` just played, from `seat`'s library to their ash heap,
        /// the library shuffled (`resolve_printed`), or none (`pass`).
        MayMillCopy,
        /// Minions lost together, their controllers each burning pool
        /// (Tension in the Ranks): `seat`, the acting Methuselah, sets
        /// the order, the Methuselah burning next (`choose_seat`) among
        /// those who would burn their last pool, asked while two or more
        /// of them are left to place.
        BurnOrder,
        /// First Tradition: The Masquerade: `seat` may skip their entire
        /// turn before it begins (`skip_turn`), or play it (`pass`).
        MaySkipTurn,
        /// Scrounging: `seat` looked at the top `about.n` cards of their
        /// library and moves `about.m` more of them to hand (`find_card`),
        /// or no more (`pass`); the library then shuffled.
        LookedToHand,
        /// The Becoming: `about.n` more master Discipline cards of `seat`'s
        /// hand put on `minion` (`take_from`), or no more (`pass`).
        MastersFromHand,
        /// Will of the Council: `seat` may burn `card` (`resolve_rider`) for
        /// its bearer to take the title `about.detail` of a prince gone to
        /// torpor, contested; or not (`pass`).
        MayTakeTitle,
        /// Instability: `seat` may take the Edge no Methuselah has
        /// (`choose_seat`, their own), or leave it (`pass`).
        MayTakeEdge,
        /// White Nights Massacre: `seat` burns a vampire in torpor
        /// (`choose_minion`), or every one by locking a ready werewolf ally
        /// of theirs (`choose_minion`) or discarding a copy (`discard`); or
        /// none (`pass`).
        TorporMassacre,
        /// Bounty: `seat` takes 0 to `about.n` counters from `card` to
        /// their pool (`set_x`).
        TakeCountersUpTo,
        /// Malkavian Prank: `seat` guesses the number, 1 to `about.n`, that
        /// `about.seat` secretly holds (`set_x`).
        GuessNumber,
        /// Hostile Takeover: `seat` bids pool for control of `minion`
        /// (`set_x`), above `about.seat`'s high bid of `about.n` if any, or
        /// passes (`pass`).
        Bid,
        /// Charming Lobby: the X of the political action card `minion`'s
        /// action named, chosen as the action succeeds (`set_x`, 0 up to
        /// its blood).
        NamedX,
        /// Precision [CEL]: `minion` may burn `about.m` blood to burn
        /// `about.n` of `about.seat`'s pool (`resolve_printed`), or not
        /// (`pass`).
        MayBurnBloodToBurnPool,
        /// Khazar's Diary's action announced: the minion card named in an
        /// ash heap, the heap first (`choose_seat`), then the card
        /// (`ash_vampire` a crypt card, `find_card` an ally card;
        /// `about.seat` the heap once chosen).
        NameAnyAshMinion,
        /// Spell of Life: up to `about.n` more vampires of `seat`'s
        /// uncontrolled region into play as mummies (`slot`), or no more
        /// (`pass`).
        RepresentPicks,
        /// Spell of Life with more copies in play than it burns: `seat`
        /// picks a copy of `card` to burn (`choose_card`), anyone's,
        /// `about.n` still to pick.
        BurnCopiesPick,
        /// Lady Constancia: the card discarded at random replaced by
        /// another library card of `seat`'s ash heap (`find_card`).
        ReplaceFromAsh,
        /// Fata Amria: `seat` may burn `card` on `minion` instead of
        /// unlocking it as normal (`burn_in_play`), or unlock it (`pass`).
        MayBurnInsteadOfUnlock,
        /// Guardian Ghoul: another Methuselah's card would burn `seat`'s
        /// location `card`: one of their Guardian Ghouls burned instead
        /// (`burn_in_play`), or the location (`pass`).
        MayBurnAllyForLocation,
        /// Goth Band: the card `seat` controls its counter goes to, named
        /// as the action is announced (`choose_card`).
        CounterDestination,
        /// Target Hand: `seat` may burn a weapon `minion` has
        /// (`burn_in_play`), or none (`pass`).
        MayBurnWeapon,
        /// Target Head: `seat` may set the next round's range, close
        /// (`set_x` 0) or long (`set_x` 1), or not (`pass`).
        MaySetNextRange,
        /// `minion`'s block is about to succeed: `seat` may play a card for
        /// the moment (Lesser Boon), or let it succeed (`pass`).
        BlockWouldSucceed,
        /// Paolo Sardenzo: `minion` may gain `about.n` blood as a wraith
        /// enters play (`resolve_printed`), or not (`pass`).
        MayGainBlood,
        /// Retain the Quick Blood, two or more on `minion`: `seat` picks the
        /// one keeping the `about.n` blood `minion` spent on `about.card`
        /// (`choose_card`).
        KeepSpentBlood,
        /// Two or more standing replacements of `minion`'s burn: `seat`,
        /// the acting Methuselah, picks the one applying: `minion`'s own
        /// (`resolve_printed`, Byzar) or a card's in play (`resolve_rider`,
        /// Charigger, The Axe).
        BurnReplacement,
        /// Auto-da-fé: `seat` burns `about.n` pool (`burn_pool`, offered
        /// only while they have it) or lets `minion` burn (`pass`).
        PoolOrMinionBurned,
        /// Cracking the Wall, Malkavian Game: `seat` secretly chooses rock
        /// (`set_x` 1), paper (2) or scissors (3); another viewer is told a
        /// choice was made, not which (as `secret_number`).
        RockPaperScissors,
        /// Courier: after a successful bleed, `seat` may lock `about.card`
        /// (`resolve_rider`) to discard the top card of `about.seat`'s
        /// library it looked at, or pass.
        MayLockToDiscardLooked,
        /// Corrupt Construction entering play: `seat` removes an ally,
        /// retainer or vampire card of their ash heap or hand from the game
        /// (`take_from`, `ash_vampire`), `minion` gaining 1 life, and is
        /// asked again; or stops (`pass`).
        EntryRemoveForLife,
        /// Skin Trap [VIC]: `minion` burns `about.n` blood now
        /// (`burn_blood_to_avoid`), or cannot strike this round (`pass`).
        BloodOrNoStrike,
        /// Nickolai's action announced: the Discipline `minion` gains,
        /// one another ready vampire of the player's has at superior
        /// (`choose_discipline`).
        NameActionDiscipline,
        /// Rico Loco: `card` from the player's hand or ash heap moved onto
        /// `minion`, no cost (`take_from`), or `minion` takes `about.n`
        /// damage (`pass`).
        NamedOntoOrDamage,
        /// Terrifisto, at his referendum's tally: `minion` burns 1 blood to
        /// inflict `about.n` damage on a ready vampire that voted against
        /// (`choose_minion`), or not (`pass`).
        DamageVoterForBlood,
        /// Lucubratio blocked: `seat` may discard a hand card of the
        /// printed kind (`discard`) instead of locking `minion` for the
        /// block, or pass and lock.
        MayDiscardForBlock,
        /// Konrad Fleischer outside his combat: `minion`, about to take
        /// `about.n` aggravated damage, treats 1 of it as normal
        /// (`resolve_printed`) or takes it all aggravated (`pass`).
        MayTakeAggravatedAsNormal,
        /// Duma Rafiki before the strikes resolve: `seat`'s retainer `card`
        /// burns a weapon `minion` has (`burn_in_play`) or inflicts its
        /// damage on it (`pass`).
        RetainerBurnsWeaponOrDamage,
        /// Bima entering play: `seat` puts a master Discipline card from
        /// hand on `minion` (`take_from`), or burns it (`pass`).
        MasterFromHandOrBurn,
        /// Reliquary: Biague: `minion` may burn 1 blood (`resolve_printed`)
        /// for `seat` to look at Methuselah `about.seat`'s hand, or not
        /// (`pass`).
        MayBurnBloodToPeek,
        /// Ohoyo Hopoksia: `seat` may lock the ally `card` to fight the
        /// acting minion instead of `minion` (`resolve_rider`), or not
        /// (`pass`).
        CombatStandIn,
        /// Muricia's Call, Children of Stone [vis]: `seat` searches the
        /// library (and the hand, Children of Stone) for a retainer `minion`
        /// employs, its cost paid (`take_from`), or none (`pass`); the
        /// library shuffled either way.
        RetainerSearch,
        /// Lazarene Inquisitor's action resolving: `seat` sets how much
        /// blood `minion` burns, 1 to `about.n` (`set_x`).
        BurnBloodUpTo,
        /// Igoli's Loyalty: `seat` casts all its vampires' votes and ballots
        /// in favor for `about.n` pool (`set_x`), or declines (`pass`), the
        /// Ishtarri `minion` then burning 1 blood to raise the price.
        FavorAuction,
        /// Olugbenga: `seat` pays the contest of vampire `minion` with 1
        /// pool (`burn_pool`) or 1 blood from it or from Olugbenga
        /// (`burn_blood_from`).
        ContestPayment,
        /// Zhenga's successful action: `minion` recruits or employs one
        /// more ally or retainer from the player's hand, cost and
        /// requirements as normal (`employ_from_hand`), `about.n` the most
        /// it may still bring; or stops (`pass`).
        ExtraHires,
        /// Ravnos Acceptance, Giovanni Acceptance, Invitation Accepted or
        /// Revocation of Tyre in play: vampire `minion` of its clan,
        /// entering play, may join the sect `about.detail` (`choose_minion`)
        /// or not (`pass`). Those in play as the card passes are picked in
        /// the referendum's `choose` step instead.
        MayJoinSect,
        /// Insurance Scam: burn a location the chooser controls
        /// (`choose_card`), `about.n` burned so far; or stop and gain that
        /// much pool (`pass`).
        BurnLocationsForPool,
        /// A trophy moved to a vampire from out of play choosing its clan
        /// (Trophy: Clan Respect): `card`'s clan (`choose_clan`).
        PlacedClan,
        /// Damage on `minion` and on the Ilomba `card` on it at once
        /// (Bloodstorm of Chorazin): which takes it first, the minion
        /// (`choose_minion`) or the Ilomba (`choose_card`).
        RetainerDamageOrder,
        /// Heather Florent: `seat`'s pool from the Edge moved to `minion`
        /// as blood (`resolve_printed`), or put in their pool (`pass`).
        MayMoveEdgePool,
        /// Patrizia Giovanni's action announced: the retainer of the
        /// player's ash heap `minion` will employ, named (`find_card`).
        NameAshRetainer,
        /// Rabbat's hunt: 1 of the blood `minion` gains goes to `seat`'s
        /// pool (`resolve_printed`), or to her (`pass`).
        MayHuntBloodToPool,
        /// A card a search or a storage card puts in play (Magic of the
        /// Smith, Delivery Truck, Muricia's Call; Patrizia Giovanni's named
        /// retainer): the version it enters at (`version`), when `minion`'s
        /// Disciplines meet more than one; `card` the card.
        FoundVersion,
        /// Brothers Grimm taken by `seat`'s Methuselah: its controller may
        /// discard a master card (`discard`) to keep `card`, or pass.
        MayDiscardToKeep,
        /// Extremis Boon: a bid (`set_x`) to keep `seat`'s Methuselah in
        /// the game over the high bid `n` (when given), or a pass for good.
        BoonAuction,
        /// Celestial Harmony: the hand card (`discard`) the player keeps
        /// hidden, the others shown to `seat`'s Methuselah.
        HideOneCard,
        /// Harrod: the card of `seat`'s uncontrolled region the player
        /// looks at (`slot`).
        LookPreySlot,
        /// Path of Death and the Soul `card`, a minion of another Methuselah
        /// burned: lock it for a ready vampire of `seat`'s (`choose_minion`)
        /// to get 1 blood and a Master: Discipline card searched, or pass.
        MayLockForDisciplineSearch,
        /// Kindred Coercion [DOM]'s pick `minion`: it abstains (`pass`) or
        /// its votes go to a side (`cast_votes`).
        CoercedSide,
        /// The Art of Memory: a card `minion` played this action, moved from
        /// `seat`'s ash heap to hand (`find_card`; the action card too).
        PlayedCardToHand,
        /// The library card of `seat`'s ash heap the action names (Imogen's
        /// exchange): `find_card`.
        NameTargetAshCard,
        /// Cancel (`resolve_rider`) this use of `card`, a hunting ground of
        /// the chooser's prey (Klaus van der Veken, `minion`), the use spent;
        /// or let it resolve (`pass`).
        MayCancelHuntingGround,
        /// The Realm of the Black Sun `card`: its controller `seat`'s prey
        /// gained pool in their master phase; `seat` gains `n` pool
        /// (`resolve_rider`) or not (`pass`).
        MayGainPoolForCard,
        /// Tomb of Rameses III `card`, at the end of `seat`'s influence
        /// phase: its chosen vampire to the ready region (`resolve_rider`),
        /// or not (`pass`).
        MayReadyChosen,
        /// Tomb of Rameses III `card`, its control changed: the vampire of
        /// `seat`'s uncontrolled region it now chooses (`slot`).
        ChooseUncontrolledForCard,
        /// The X `minion`'s granted action names as it is announced
        /// (`set_x`, 1 up to the card's counters: The Ghouls of Plaza
        /// Morería).
        ActionX,
        /// Sleight of Hand [CHI]: one of the equipment cards just discarded
        /// from `seat`'s hand to their ash heap put on `minion`
        /// (`find_card`), or none (`pass`).
        MayPutDiscardedOnActor,
        /// A played card's replacement (Agaitas): from `seat`'s own library
        /// (`draw_library`) or their prey's (`choose_seat`), face up.
        PreyReplacement,
        /// `minion` entering out of the uncontrolled region may equip a weapon
        /// card from `seat`'s hand, its cost paid (`employ_from_hand`), or pass
        /// (Jack Dawson).
        EquipFromHandOnEntry,
        /// The clan, any other than `minion`'s, its action names as it is
        /// declared (`choose_clan`; Qadir ul-Ghani).
        NameClan,
        /// Malkavian Time Auction: `seat` bids pool for control of `minion`
        /// or `card` (`set_x`), above `about.seat`'s high bid of `about.n`
        /// if any, or passes (`pass`).
        TimeAuction,
        /// Reliquary: Shango Remains entering play: `seat` removes from the
        /// game a vampire of their ash heap (`ash_vampire`) or, for
        /// `about.n` pool, of their uncontrolled region (`slot`), or burns
        /// `card` (`pass`).
        RemoveClanVampireOrBurn,
        /// Surge out of combat: `minion` takes `about.n` preventable
        /// non-aggravated damage; `seat` burns 0..=min(`about.n`, counters)
        /// counters on `card` (`set_x`) to prevent that much damage.
        MayPreventOutOfCombat,
        /// Zero-counter location `card` is about to burn: `seat` may lock an
        /// unlocked any-time counter-adding card (`use_ability`) to add a
        /// counter first (LSJ 20050105-1), or let it burn (`pass`).
        MaySaveEmptyLocation,
    }
);
ids!(
    /// What a chosen minion or Methuselah becomes for the card choosing it.
    Role {
        /// Does not unlock as normal (Toreador Grand Ball's first).
        DoesNotUnlock,
        /// Its non-bleed actions cannot be blocked (the Grand Ball's second).
        UnblockableNonBleed,
        /// The card's chosen minion, for its later effects.
        Chosen,
        /// Becomes Anarch (Gilbert Duane, Anarch Convert).
        Anarch,
        /// No reactions, blocks or votes this turn (Expel).
        Expelled,
        /// Becomes Camarilla (Waiting Game's anarch not burning blood).
        Camarilla,
    }
);

ids!(
    /// Public state on a minion beyond blood and cards.
    MarkerKind {
        /// Corruption counters (`seat`: whose, `n`).
        Corruption,
        Hostage,
        Nightmare,
        Torture,
        Disease,
        TitleContested,
        Expelled,
        /// A card's lasting effect on it (`card` says which, `n` its
        /// counters).
        Effect,
        /// A Red List minion marked this turn (`seat`: by whom), who may
        /// enter combat with it.
        RedListMark,
        /// Pact counters (`n`; Diabolic Lure).
        Pact,
        /// Taint counters (`n`; Barbaro Lucchese).
        Taint,
        /// Out of play with its cards, its effects remembered (Descent into
        /// Darkness).
        OutOfPlay,
        /// Contested yet in play and usable (a two-player game, §1): 1 pool
        /// in each of its controller's unlock phases, or yielded, burned.
        Contested,
        /// Burn counters (`n`; Byzar: at 3, removed from the game).
        BurnCounters,
        /// Founder counters (`n`; Gwen Brand: at 4, her Disciplines, bleed
        /// and capacity).
        FounderCounters,
        /// Transfusion counters (`seat`: whose, `n`; Transfusion: at 3 of
        /// one Methuselah's, they burn and that Methuselah takes the minion).
        TransfusionCounters,
        /// Research counters (`n`; Nahir: +1 hand size each).
        ResearchCounters,
        /// Seduction counters (`n`; Makarios: it cannot block him).
        SeductionCounters,
        /// Status counters (`n`; Aziz: +1 vote each).
        StatusCounters,
        /// Allegiance counters (`n`; Tegyrius: a Banu Haqim with any is
        /// considered Camarilla).
        AllegianceCounters,
        /// Derangement counters (`n`; Theron: as many as its capacity, a
        /// Malkavian).
        DerangementCounters,
        /// Trap counters (`n`; Unre: +1 intercept each).
        TrapCounters,
        /// Pathos counters on a card it bears (`card`: which, `n`; Grasp the
        /// Ghostly's equipment, Ambrosius's retainer: removed at none).
        PathosCounters,
    }
);

ids!(
    /// Public reason why a card in the deciding seat's hand cannot be played
    /// in the current decision (`Decision::unplayable`).
    UnplayableReason {
        WrongWindow,
        NoMasterPhaseAction,
        MandatoryActionDue,
        OutOfTurnLimit,
        HiddenBySmartPass,
        UniqueInPlay,
        AlreadyPlayedGame,
        AlreadyPlayedTurn,
        LimitedBleedUsed,
        Barred,
        NoActor,
        MissingDiscipline,
        MissingRequirement,
        InsufficientPool,
        InsufficientBlood,
        InsufficientConvictions,
        WrongCombatRange,
        NoPreventableDamage,
        NotNeeded,
        NoTarget,
        ConditionNotMet,
    }
);

ids!(
    /// Specific public condition, requirement, term, or target failure
    /// refining [`UnplayableReason`] (`docs/protocol.md` §8).
    UnplayableCondition {
        NotEnoughOtherMethuselahs,
        NotEnoughMethuselahs,
        NoMethuselahMorePool,
        NoMethuselahWithEdge,
        NoMethuselahWithoutHighCap,
        NoMethuselahWithRecentVp,
        NoUnchosenMethuselah,
        NotEnoughEligibleMinions,
        NotEnoughAshCards,
        NoEligibleCardInPlay,
        NoContestedCard,
        CannotGainTitle,
        NoEquippableInHand,
        NoEmployableInHand,
        NeedTwoTargets,
        NeedPairedClanTargets,
        NoEligibleUncontrolled,
        NeedTwoUncontrolled,
        NoEligibleAshReferendum,
        NoYoungerClanVampire,
        NoValidDestination,
        NoEligibleVampireOfClan,
        NotEnoughDiscardCards,
        NoMatchingAshCard,
        NoDisciplineToGain,
        NoUnlockedHolding,
        RequiresSect,
        RequiresTitle,
        RequiresClan,
        RequiresNotClan,
        RequiresPath,
        RequiresVampire,
        RequiresImbued,
        RequiresAlly,
        RequiresBlackHand,
        RequiresInfernal,
        RequiresRedList,
        RequiresCapacityAtLeast,
        RequiresCapacityAtMost,
        RequiresUnlocked,
        RequiresLocked,
        RequiresReady,
        RequiresInTorpor,
        RequiresEdge,
        RequiresNoEdge,
        RequiresNotOwnTurn,
        RequiresOwnTurn,
        RequiresControlSect,
        RequiresControlTitle,
        RequiresControlClan,
        AlreadyHasCopy,
        RequiresCounters,
        RequiresNoCounters,
        RequiresLibraryCards,
        RequiresCryptCards,
        RequiresGehennaInPlay,
        RequiresNoGehennaInPlay,
        RequiresHandCards,
        RequiresBleedAction,
        RequiresNotBleedAction,
        RequiresPoliticalAction,
        RequiresHuntAction,
        RequiresDirectedAction,
        RequiresDirectedAtYou,
        RequiresUndirectedAction,
        RequiresActionByVampire,
        RequiresActionByYounger,
        RequiresNoBlockAttempt,
        RequiresBlocksDeclined,
        RequiresNoVotesCast,
        RequiresFirstRound,
        RequiresNotFirstRound,
        RequiresOpponentVampire,
        RequiresOpponentAlly,
        RequiresOpponentYounger,
        RequiresDamagePending,
        RequiresNoAimYet,
        RequiresCanAttemptBlock,
        RequiresNoOptionalActionYet,
        RequiresPlayedCardMatch,
        AlreadyPoliticalThisTurn,
        AlreadyUsedAction,
        AlreadyUsedCombat,
        AlreadyUsedPhase,
        CardLocked,
        CardContested,
        HostLocked,
        HostNotReady,
        HostBelowCap,
        AllyCannotPayBlood,
        EnteredThisTurn,
        StolenThisRound,
        WeaponUnusable,
        EquipmentUnusable,
        NoTargetMethuselah,
        NoTargetVampire,
        NoTargetAlly,
        NoTargetMinion,
        NoTargetInTorpor,
        NoTargetYounger,
        NoTargetOwnMinion,
        NoTargetOpposingMinion,
        NoTargetCardInPlay,
        NoTargetUncontrolled,
        NoTargetUnlocked,
        NoTargetLocked,
    }
);

ids!(
    /// Natural timing window hint when `UnplayableReason::WrongWindow`.
    ExpectedWindow {
        MasterPhase,
        MinionPhase,
        ActionAnnounced,
        BlockWindow,
        BlocksDeclined,
        AfterResolution,
        Combat,
        Referendum,
        UnlockPhase,
        DiscardPhase,
        AsPlayed,
        Reaction,
    }
);

ids!(
    /// Contributor kind in a live stat breakdown (`StatPart::kind`).
    StatSourceKind {
        Base,
        Card,
        Modifier,
        Reduction,
        Cap,
    }
);

ids!(
    /// Scope of a public active effect (`ActiveEffectView::scope`).
    ActiveEffectScope {
        Table,
        Seat,
        Minion,
        Action,
        Combat,
    }
);

ids!(
    /// Kind of public active effect or restriction (`ActiveEffectView::kind`).
    ActiveEffectKind {
        TurnsReversed,
        CardBarred,
        ClanBlockBan,
        BlockerClanBan,
        BlindSpot,
        NoModifiers,
        NoMoreModifiers,
        NoDisciplineCards,
        ModifierBar,
        Unblockable,
        BlockRestriction,
        EquipmentBarred,
        RetainersSilenced,
        NoStrikeCards,
        NoFortitudePrevention,
        ForcedBleed,
        LastingEffect,
        TimedModifier,
    }
);
