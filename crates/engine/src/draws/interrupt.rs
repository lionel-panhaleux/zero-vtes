//! Pending mid-resolution choices (`Interrupt`, engine.md §6.2).

use super::DrawSource;
use crate::cards::CardFilter;
use crate::ids::{MinionId, SeatId};
use crate::state::CardId;

/// What the hidden picks of `Interrupt::SecretNumber` are revealed for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretGame {
    /// Numbers (Game of Malkav's reveal; Malkavian Prank's guesses).
    Numbers,
    /// Rock (1), paper (2), scissors (3) between `player` and `other`
    /// (Cracking the Wall, Malkavian Game).
    RockPaperScissors {
        player: SeatId,
        other: SeatId,
        stakes: crate::cards::RpsStakes,
    },
}

/// Whom an `Interrupt::CircleBlood` moves blood and equipment among.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveAmong {
    /// A circle's Blood Brothers, from any to any (Redistribution, Jerry).
    Circle(&'static str),
    /// From this minion to its Methuselah's other ready vampires (Rave).
    From(MinionId),
}

/// A pending choice about cards drawn, moved or stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interrupt {
    /// Fear of Mekhet moves to another justicar or Inner Circle member, in
    /// torpor too, else burns (ANK 20210109; rules-qa 49.4: not locked).
    MoveCardToTitled { seat: SeatId, card: CardId },
    /// Alastor: `seat` may search their library for an equipment to put on
    /// `minion`, requirements ignored, inferior, half its cost rounded down
    /// (the blood the vampire's, X as 0: LSJ 20040518, 20100204); shuffled
    /// afterward, found or not (LSJ 20050331-2). `linked`: Bauble's, at no
    /// cost, of the filters, the card found its chosen one.
    SearchEquipFor {
        seat: SeatId,
        minion: crate::ids::MinionId,
        linked: Option<(CardId, &'static [crate::cards::CardFilter])>,
    },
    /// Jara Drory: `card` looked at in `of`'s hand; `minion` may burn 1
    /// blood to exchange it with a card of `of`'s ash heap (`FindCard`).
    ExchangeLooked {
        seat: SeatId,
        of: SeatId,
        card: u16,
        minion: crate::ids::MinionId,
    },
    /// Aisata Swanou: `seat` moves a hand card to its ash heap (`Discard`)
    /// or the top of its library (`TakeFrom` the hand).
    HandCardAway { seat: SeatId },
    /// Nkishi: `seat` may take a card of these kinds from its library or
    /// ash heap onto `minion`; with `from_hand`, from its hand or library,
    /// `left` cards, or `left` pairs of `held`'s two kinds, the kind `owed`
    /// to close a pair offered alone (Static Virtue; LSJ 20051127).
    SearchOnto {
        seat: SeatId,
        minion: crate::ids::MinionId,
        held: &'static [crate::cards::Holding],
        from_hand: bool,
        left: u8,
        paired: bool,
        owed: Option<crate::cards::Holding>,
    },
    /// Familial Bond: its Laibon's block failed; the acting Methuselah
    /// `seat` may make the action of `minion` fail.
    MayFailAction {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Familial Bond: the action successful, `minion` may lock to enter
    /// combat with `acting`.
    MayLockToFight {
        seat: SeatId,
        minion: crate::ids::MinionId,
        acting: crate::ids::MinionId,
    },
    /// Rachel Brandywine: as `seat`'s discard phase ends, the cards it
    /// discarded in it (`Seat::phase_discards`) may go to its library,
    /// shuffled (`resolve_printed`), or pass; the turn then ends.
    MayReturnDiscards {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Lucas Halton blocked: `minion` burns a blood instead of locking
    /// (`resolve_printed`), or passes and locks.
    MayBurnForBlock {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Kurt Densch: `seat` looked at its library's top card; `minion` may
    /// burn `n` blood to move it to the bottom (`resolve_printed`), or
    /// pass.
    MayBottomLooked {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Bamba: `seat` may move `n` blood from `from` to the new vampire
    /// `to`.
    MayMoveBlood {
        seat: SeatId,
        from: crate::ids::MinionId,
        to: crate::ids::MinionId,
        n: u8,
    },
    /// Baba Yaga (`once_each_turn`), Code of Samiel, Anima Gathering's
    /// unlock phase: `minion`, locked, may unlock.
    MayUnlock {
        seat: SeatId,
        minion: crate::ids::MinionId,
        once_each_turn: bool,
        /// The blood it burns to unlock (Carrion Coffin).
        blood: u8,
    },
    /// `left` cards of the filter moved one at a time from `seat`'s ash
    /// heap to the top of their library (Unity), the bottom with `bottom`,
    /// `Pass` ending it with `up_to` (Academia de Campeões).
    AshToLibraryTop {
        seat: SeatId,
        left: u8,
        filter: crate::cards::CardFilter,
        bottom: bool,
        up_to: bool,
        /// Only the cards just discarded down (`Seat::top_discards`:
        /// Pandora's Whisper [MYT]).
        discarded: bool,
    },
    /// `seat` may cut their library once: the top n cards to the bottom
    /// (Unity; any n, LSJ 20060413).
    CutLibrary { seat: SeatId },
    /// Dual Form: several of `root`'s set left the ready region at once —
    /// `seat` keeps one of those still in play, the others burned
    /// (rules-qa 96.1).
    DualFormKept {
        seat: SeatId,
        root: crate::ids::MinionId,
        /// The first of them leaving, the one an engine before 2.16.0 kept
        /// (a replay's).
        first: crate::ids::MinionId,
    },
    /// Nergal: his card, announced without his reduction, unpayable now
    /// without it — he may take it (rules-qa 96.3).
    ReductionAtResolution {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Curse of Nitocris: `seat`, its controller, picks the Methuselah,
    /// any, who takes control of `card`.
    GiveCardTo { seat: SeatId, card: CardId },
    /// Pool burns owed by separate triggers of one event
    /// (`Engine::burn_order`): `seat`, the acting Methuselah, picks who
    /// burns next.
    BurnOrder { seat: SeatId },
    /// Public Vilification short of blood: `seat` picks, one blood at a
    /// time, which of the vampires allotted it receive from `from`.
    ShortfallPicks {
        seat: SeatId,
        from: crate::ids::MinionId,
        /// One slot per blood allotted (Public Vilification's 3), fixed for
        /// `Copy`.
        to: [Option<crate::ids::MinionId>; 8],
    },
    /// Superior Mettle [FOR], Stunt Cycle's opponent: `minion` may burn `n`
    /// blood to prevent the opposing strike's damage this round.
    MayPreventForBlood {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Osebo Kholo: its title card moves to the oldest ready untitled vampire
    /// of its clan and sect, `seat` (its controller) choosing among equals.
    MoveCardToOldest { seat: SeatId, card: CardId },
    /// Summon History: `seat` may put in play for `minion` a card found
    /// costing or of capacity `x` or less (LSJ 20100204, PIB 20111101).
    PutInPlaySearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        x: u8,
        vampire: bool,
    },
    /// Game of Malkav: `seat` secretly chooses a number from 1 to `max`
    /// (`Choice::SetX`, kept apart from the state, `Engine::secret_numbers`);
    /// the `last` pick reveals them all at once, as `game` says.
    SecretNumber {
        seat: SeatId,
        max: u8,
        last: bool,
        game: SecretGame,
    },
    /// Charnas the Imp: its employer about to be burned, `seat` (the
    /// employer's controller) may put `card` on another minion in play, any
    /// Methuselah's; declined, it burns.
    MoveOffBurnedBearer {
        seat: SeatId,
        card: CardId,
        from: crate::ids::MinionId,
    },
    /// Blood Trade: 1 blood from `from` to a vampire of another
    /// Methuselah's, the player's choice; with `anarchs`, to another ready
    /// Anarch of the player's (The Status Perfectus).
    GiveBlood {
        seat: SeatId,
        from: MinionId,
        anarchs: bool,
    },
    /// Diablerie step 2 (rulebook "Diablerie"): the diablerist may take
    /// any equipment on the victim it can hold, a card at a time; as it
    /// ends, step 3 (the victim burns, its blood to the diablerist). Not
    /// `diablerie`: Sacrificial Lamb's burn, blood as the victim's capacity.
    DiablerieEquipment {
        seat: SeatId,
        diablerist: MinionId,
        victim: MinionId,
        diablerie: bool,
    },
    /// Heidelberg Castle: `to` first, then blood (excess to the bank, ANK
    /// 20170804), then equipment and retainers `to` can hold (LSJ 19980831).
    MoveBetween {
        seat: SeatId,
        from: MinionId,
        to: Option<MinionId>,
        blood_done: bool,
        how: crate::cards::Moves,
    },
    /// "Burned unless its controller burns n pool" (Conquest of Humanity):
    /// `seat` pays or lets `card` burn.
    PayOrBurn {
        seat: SeatId,
        card: CardId,
        pool: u8,
        by: SeatId,
    },
    /// Nightmares upon Nightmares: `minion` locks unless its Methuselah
    /// discards (not replaced until their master phase); with `of`, a card
    /// matching it, replaced at once (Pariah).
    LockOrDiscard {
        seat: SeatId,
        minion: MinionId,
        of: Option<CardFilter>,
    },
    /// Maabara: a library card of `seat`'s ash heap moved onto `card`.
    StoreOwnAsh { seat: SeatId, card: CardId },
    /// Storage Annex as it is played: a card of `seat`'s hand put face down
    /// on `card`, replaced; Gift of Proteus: `left` cards of the filter, one
    /// at a time, not replaced.
    /// Aaron Fletcher as he enters play: up to `left` more equipment cards
    /// of `seat`'s hand (replaced), then of their ash heap, face down on
    /// `card` (`FindCard`), `Pass` going on to the ash heap, then ending.
    StoreUpTo {
        seat: SeatId,
        card: CardId,
        left: u8,
        from_ash: bool,
    },
    StoreOwnHand {
        seat: SeatId,
        card: CardId,
        left: u8,
        of: crate::cards::CardFilter,
        replace: bool,
        /// Only the action's `earmarked` cards (Gift of Proteus).
        earmarked: bool,
        /// "You can": a `Pass` beside the cards (Shadow Court Satyr).
        optional: bool,
        /// Its cost paid by this vampire and `seat` as it is stored, only
        /// payable cards offered (Inscription).
        payer: Option<crate::ids::MinionId>,
    },
    /// Maabara: a card on `card` moved to the top of `seat`'s library.
    StoredToLibraryTop { seat: SeatId, card: CardId },
    /// Waiting Game: an anarch burns 1 blood (`BurnBloodToAvoid`) or
    /// becomes Camarilla (`Pass`, the only way with no blood).
    BloodOrCamarilla { seat: SeatId, minion: MinionId },
    /// Society of Leopold: `minion` burns `n` blood or is burned (Pass); or
    /// `card` burns instead (Robert Carter: "or Carter is burned").
    BloodOrBurned {
        seat: SeatId,
        minion: MinionId,
        n: u8,
        card: Option<CardId>,
    },
    /// Visit from the Capuchin's replacement beside a draw alternative: one
    /// or the other (ANK 20200905; rules-qa 9.4); `except` the card replaced.
    Replacement {
        seat: SeatId,
        except: Option<CardId>,
    },
    /// Draw up to hand size, each card from the library or a draw
    /// alternative.
    DrawUp { seat: SeatId },
    /// A hand size risen: `left` cards still to draw, each so. A count, not
    /// a read of the size: a combat begun meanwhile may lower it again.
    /// Pandora's Whisper's draw after the others' too, `may_top` its [MYT]
    /// discards.
    DrawRise {
        seat: SeatId,
        left: u8,
        may_top: bool,
    },
    /// Heart of Nizchetus: `left` cards still to draw, `drawn` so far; the
    /// same number then goes to the bottom of the library.
    Draws { seat: SeatId, left: u8, drawn: u8 },
    /// `left` cards still to move from hand to the bottom of the library,
    /// to its top with `top` (Hourglass of the Mind [tem]).
    Bottom { seat: SeatId, left: u8, top: bool },
    /// A search onto `card` (Black Market Cache, Mokolé Blood, Inceptor):
    /// `left` more cards matching `filter`, from the zones `from` names.
    StoreSearch {
        seat: SeatId,
        card: CardId,
        left: u8,
        filter: CardFilter,
        from: crate::cards::StoreFrom,
    },
    /// War Ghoul's entry burn: another ally or retainer, else itself (RTR
    /// 19961113).
    EntryBurn {
        seat: SeatId,
        ally: crate::ids::MinionId,
    },
    /// Orun and Aye over `host`'s capacity: its controller picks which
    /// kind burns first (rules-qa 109.2).
    BurnOverCapacity {
        seat: SeatId,
        host: crate::ids::MinionId,
    },
    /// Rotting Behemoth: remove an ally or vampire from the ash heap, or
    /// decline and it burns (LSJ 20030701-2).
    EntryRemoveOrBurn {
        seat: SeatId,
        ally: crate::ids::MinionId,
        /// Cards still to remove; `taken` removed so far (no burn then).
        left: u8,
        taken: u8,
        /// Any card, not only an ally or a vampire (Mulher de Branco).
        any: bool,
    },
    /// Corrupt Construction: `seat` removes an ally, retainer or vampire
    /// card of their ash heap or hand from the game (`TakeFrom`,
    /// `AshVampire`), `ally` gaining 1 life, and is asked again; or stops
    /// (`Pass`). A hand card is not replaced (not played).
    EntryRemoveForLife {
        seat: SeatId,
        ally: crate::ids::MinionId,
    },
    /// A toll landing on a block attempt under way (Where the Veil Thins
    /// [OBL], Tenebrous Form [OBT]): pay `n` blood or resign (LSJ
    /// 20031121-2); an ally cannot burn blood.
    BlockToll {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Dawn Operation [for]: the vampire attempting to block may cancel its
    /// attempt (`ChooseMinion` it, or pass).
    CancelAttempt {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Amici Noctis: of `left` blood, how much to the pool (at most `cap`);
    /// the rest to the ready `clan` vampires.
    MarginPool {
        seat: SeatId,
        left: u8,
        cap: u8,
        clan: &'static str,
    },
    /// Amici Noctis: 1 blood each to the ready `clan` vampires below
    /// capacity, from minion `next`; a skip only while enough are left.
    MarginBlood {
        seat: SeatId,
        left: u8,
        next: u32,
        clan: &'static str,
    },
    /// A minion of `of`'s chosen at resolution, for `purpose` (Break the
    /// Bonds [obf], The Platinum Protocol [pro]; ANK 20240706).
    MinionOf {
        seat: SeatId,
        of: SeatId,
        purpose: MinionPurpose,
    },
    /// Whose corruption counter on `minion` burns, several Methuselahs'
    /// being on it (Aniel).
    CorruptionOwner {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// `minion` burns `blood` to be immune to `damage` unpreventable
    /// aggravated damage, or takes it (Rutor's Hand [THA]).
    AvoidDamage {
        seat: SeatId,
        minion: crate::ids::MinionId,
        blood: u8,
        damage: u8,
    },
    /// Revelations [aus]: `seat` discards a card from `of`'s hand, which `of`
    /// replaces; `of` none: the hand chosen first, among every hand looked
    /// at (Vaticination). `up_to` (left, done, filter): up to `left` more
    /// of the filter, a pass stopping, the `done` replaced once over
    /// (Alicia Barrows).
    DiscardFromHandOf {
        seat: SeatId,
        of: Option<SeatId>,
        up_to: Option<(u8, u8, crate::cards::CardFilter)>,
    },
    /// Eulogio Sánchez de los Reyes: the top `total` library cards
    /// reordered, `placed` chosen so far from the top down.
    Reorder { seat: SeatId, total: u8, placed: u8 },
    /// Shroud of Decay [obl]: `left` more discards from hand; the `done`
    /// replaced once all are made (advanced rules §6.8.3).
    DiscardChosen {
        seat: SeatId,
        left: u8,
        done: u8,
        /// Of this kind only: combat cards (Target Vitals' cancel: "discard
        /// two combat cards"), animals (Call the Wild Hunt).
        of: Option<crate::cards::CardFilter>,
        /// "Up to": a pass stops (Reliquary: Trinket).
        optional: bool,
        /// Replaced after combat, not now (The Death of My Conscience).
        hold: bool,
    },
    /// `left` more cards removed from `of`'s ash heap, then `of` burns `pool`
    /// (Shroud of Decay [OBL], LSJ 20090710: no order to the ash heap;
    /// Marchesa Liliana's own, pool 0). Burned vampires count (rules-qa 42.7).
    RemoveFromAsh {
        seat: SeatId,
        of: SeatId,
        left: u8,
        pool: u8,
    },
    /// A Discipline master from library, hand or ash heap put on `minion`,
    /// with no as-played window: Childe of the Revolution's new vampire, a
    /// diablerist of an older vampire (advanced rules 4); `named`, one of
    /// these from the library only (Lord Ashton).
    DisciplineSearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        named: &'static [&'static str],
        /// Picks left, a pass ending them, the library shuffled after the
        /// last (Seterpenre's four).
        left: u8,
        /// Its vampire entering play: its contests staged once done (LSJ
        /// 20080526).
        entering: bool,
        /// From the hand only, a pass burning `minion` (Bima).
        hand_or_burn: bool,
        /// From the library and the ash heap only (Deviki Prasanta).
        no_hand: bool,
        /// From the library only (Husamettin).
        library_only: bool,
        /// Put in play by a card (not rulebook diablerie): triggers
        /// Methuselah-keyed master plays (owner, rules-qa 131.4).
        by_card: bool,
    },
    /// Learjet, Ira Rivers, Duality: `seat` may draw an additional card
    /// (`DrawLibrary`), the hand then discarded down; or pass.
    /// `replaces`: keyed to a replacement, dropped if that took no draw.
    MayDrawExtra {
        seat: SeatId,
        source: DrawSource,
        replaces: bool,
        /// The card it comes with: its draws go or stay together.
        group: u32,
    },
    /// Steely Tenacity: `seat` replaces `card` by taking it from its ash
    /// heap (`FindCard`) or by drawing (`DrawLibrary`); then the next such
    /// card due `at`, else the `rest` of its replacements due and the
    /// `draws` chosen so far, drawn at once, with up to `jet` of Learjet's
    /// draws: "each time you draw to replace", none for a card taken back.
    RetakeFromAsh {
        seat: SeatId,
        card: u16,
        copy: crate::copies::CopyId,
        rest: u8,
        draws: u8,
        jet: u8,
        except: Option<crate::state::CardId>,
        at: crate::state::Release,
    },
    /// Development: `seat` replaces it with a card of its research area
    /// (`FindCard`) or by drawing (`DrawLibrary`), `except` its own riders.
    ReplaceFromResearch {
        seat: SeatId,
        except: Option<crate::state::CardId>,
    },
    /// Lady Constancia: `seat` replaces the card it discarded, `except`,
    /// with another library card of its ash heap (`FindCard`), or as the
    /// rules do beside a replacement rider (`DrawLibrary`: Visit from the
    /// Capuchin).
    ReplaceFromAsh {
        seat: SeatId,
        except: (u16, crate::copies::CopyId),
    },
    /// A master: Discipline choosing its Discipline, put on rather than
    /// played (Agent of Power by Childe of the Revolution's search): `card`'s
    /// Discipline, one its host lacks at superior (`ChooseDiscipline`).
    PlacedDiscipline {
        seat: SeatId,
        card: crate::state::CardId,
        /// Only these, whatever the level (Reliquary: Akunanse Remains);
        /// empty, any.
        among: &'static [&'static str],
    },
    /// Infernal Pursuit [CEL]: one replacement and its `extra` draws, then
    /// as many discards, before the next (ANK 20180925-1).
    PursuitDraw { seat: SeatId, extra: u8 },
    /// Those `left` extra cards of `seat`'s discarded, not replaced.
    PursuitDiscard { seat: SeatId, left: u8 },
    /// Baltimore Purge: a ready vampire of `of`'s not older than `host`, sent
    /// to torpor with it once every Methuselah's is chosen.
    PurgePick {
        seat: SeatId,
        of: SeatId,
        host: MinionId,
    },
    /// Third Tradition: Progeny: 0 to `max` blood from `from` to `to`
    /// (`SetX`).
    MoveBloodUpTo {
        seat: SeatId,
        from: MinionId,
        to: MinionId,
        max: u8,
    },
    /// François Villon G2's "steal up to n blood": 1 to `max` (`SetX`).
    StealUpTo {
        seat: SeatId,
        from: MinionId,
        to: MinionId,
        max: u8,
    },
    /// An incapacitated imbued burned: `imbued`, ready, may burn a
    /// conviction for 1 unpreventable damage to `acting` (rulebook
    /// "Appendix: Imbued Rules" 5).
    AvengeImbued {
        seat: SeatId,
        imbued: crate::ids::MinionId,
        acting: crate::ids::MinionId,
    },
    /// An action "that costs 1 conviction": which of acting imbued
    /// `minion`'s it pays with, named as announced (`ActionCtx::conviction`;
    /// RTR 20111202).
    NameConviction {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// A power requiring `virtue` from `seat`'s library (shuffled after) or
    /// hand put on imbued `minion` (Inez "Nurse216" Villagrande), or none.
    PowerSearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        virtue: &'static str,
    },
    /// `seat` may cancel the combat `minion` is in (`CancelCombat`): Foresee's
    /// imbued (blocking, the action continues as if unblocked), Stone Travel
    /// [MYT]'s blocked acting vampire; Sowing Dissension's, burning
    /// `blood` and unlocking if `unlock`.
    MayCancelCombat {
        seat: SeatId,
        minion: crate::ids::MinionId,
        blood: u8,
        unlock: bool,
        /// Burned to cancel it (Ghoul Escort).
        burn: Option<CardId>,
    },
    /// `n` damage on `minion` and on its Ilomba `retainer` at once: `seat`,
    /// its controller, picks which resolves first (`ChooseMinion` or
    /// `ChooseCard`; LSJ 20090617-2).
    RetainerDamageOrder {
        seat: SeatId,
        minion: crate::ids::MinionId,
        retainer: CardId,
        n: u8,
    },
    /// "[n CONVICTION]": imbued `minion` burns n of its conviction cards,
    /// one at a time, `seat` choosing among their names (RTR 20111202).
    BurnConvictions {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// "[X CONVICTION]" on an equipment found or named rather than played
    /// (Living Wood Staff through Moise Kasavubu or Angel of Berlin): `seat`
    /// burns `minion`'s convictions one at a time, each adding 1 to the
    /// card's X; a pass stops.
    XConvictions {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: CardId,
    },
    /// An imbued gains a conviction card from the player's hand or ash
    /// heap, `library` too (shuffled if taken from it), or none (rulebook
    /// "Appendix: Imbued Rules" 2: as it enters play with none; Erick, Leaf,
    /// Abjure).
    GainConviction {
        seat: SeatId,
        minion: crate::ids::MinionId,
        library: bool,
    },
    /// Antonio d'Erlette: a mage ally he could play, from library or hand,
    /// put in play paid (Pass: none); the library shuffled. `recruit`: any
    /// ally of the library `minion` could recruit, its requirements and
    /// cost as normal, recruited by it (The Summoning [PRE]).
    AllySearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        recruit: bool,
    },
    /// Wider View: an uncontrolled crypt card removed, its counters to the
    /// bank; removed cards are public (LSJ 20080314).
    RemoveUncontrolled { seat: SeatId },
    /// Sleight of Hand [CHI]: one of the `last` cards of `from`'s ash heap
    /// matching `of`, just discarded, onto `minion` (`FindCard`), or none
    /// (Pass).
    MayPutDiscardedOnActor {
        seat: SeatId,
        from: SeatId,
        minion: crate::ids::MinionId,
        last: u8,
        of: crate::cards::CardFilter,
    },
    /// Tomb of Rameses III `card`: its chosen vampire to `seat`'s ready
    /// region (`ResolveRider`), or not (Pass).
    MayReadyChosen { seat: SeatId, card: CardId },
    /// Tomb of Rameses III `card`, its control changed: a vampire of the new
    /// controller `seat`'s uncontrolled region (`Slot`), if any.
    ChooseUncontrolledForCard { seat: SeatId, card: CardId },
    /// The Rack: a ready vampire of the new controller's, if any.
    ChooseForCard {
        seat: SeatId,
        card: CardId,
        /// Of this clan only (Toreador Grand Ball, Priority Contract).
        clan: Option<&'static str>,
        /// A second choice, other than the first (Toreador Grand Ball).
        second: bool,
        /// Any minion this Methuselah controls instead (Incriminating
        /// Videotape equipped by a search: LSJ 20090506).
        of: Option<SeatId>,
    },
    /// Garibaldi-Meucci Museum: the ash heap card requiring an Anarch, then
    /// the hand card it is exchanged for.
    ExchangeAnarch { seat: SeatId, ash: Option<u16> },
    /// "If the attached minion is about to leave the ready region, you can
    /// burn this card to gain n pool" (Priority Contract).
    PoolForCard { seat: SeatId, card: CardId, n: u8 },
    /// "You can lock this card … to gain n pool" (The Black Throne).
    LockForPool { seat: SeatId, card: CardId, n: u8 },
    /// "You can burn those counters to steal that minion" (Cave of Apples).
    StealForCorruption {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// "You can burn 1 blood from this card to make that vampire Anarch"
    /// (Twilight Camp).
    MakeAnarch {
        seat: SeatId,
        card: CardId,
        minion: crate::ids::MinionId,
    },
    /// "May take an equipment from it instead (discard the original
    /// equipment card)" (Topaz): `card`, just put on `minion`, swapped.
    SwapEquipFromPrey {
        seat: SeatId,
        minion: crate::ids::MinionId,
        play: crate::cards::PlayCtx,
    },
    /// Haven Hunting may burn for another combat of these two.
    MayNewCombat { seat: SeatId, card: CardId },
    /// Achilles' Heel: the circle chosen.
    ChooseCardCircle { seat: SeatId, card: CardId },
    /// A vampire burned a Red List minion: `seat` may search library, ash
    /// heap and hand for a trophy (`TakeFrom`, once: `searched`), move those
    /// in play not yet awarded (`ResolveRider`), or pass (rulebook "Red
    /// List").
    AwardTrophy {
        seat: SeatId,
        minion: crate::ids::MinionId,
        searched: bool,
    },
    /// Trophy: Chosen moved to `minion`: it takes its blood (`ResolveRider`)
    /// or burns the card (pass; LSJ 20070309-1).
    TakeChosen {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: CardId,
    },
    /// Blade Clot: a clot counter from `card` to `to`, or pass.
    MoveClot {
        seat: SeatId,
        card: CardId,
        to: crate::ids::MinionId,
    },
    /// A clot counter's unlock phase: `minion` burns (`ChooseMinion`), or goes
    /// to or stays in torpor (pass; LSJ 20080612-3).
    ClotFate {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Marie-Pierre may lock to enter combat with the opposing minion, in
    /// place of side `side`'s combatant, as that combat ends.
    MayJoinCombat {
        seat: SeatId,
        minion: crate::ids::MinionId,
        side: u8,
    },
    /// Cloak of Blood: `minion` may gain a level of a Discipline `victim`
    /// had (`ChooseDiscipline`), or pass.
    GainVictimDiscipline {
        seat: SeatId,
        minion: crate::ids::MinionId,
        victim: crate::ids::MinionId,
    },
    /// The action fails unless `minion` burns `n` blood (Detect Authority
    /// [ani]): `BurnBloodToAvoid`, or pass.
    BurnOrFail {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
        /// Not the action: this card burns instead (Drink the Blood of
        /// Ahriman).
        card: Option<CardId>,
        /// The card's player, hindering the action.
        by: SeatId,
        /// The blood moves onto `card` (Polaris Coach).
        to_card: bool,
    },
    /// "That vampire may burn a blood to become anarch" (Jack Drake).
    BurnBloodToAnarch {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Ashur Tablets: the ash heap card to hand, then (`to_library`) up to
    /// `left` more shuffled into the library; a pass skips or stops.
    AshurPicks {
        seat: SeatId,
        left: u8,
        to_library: bool,
    },
    /// Gilbert Duane: a non-titled vampire of the player's becomes Anarch.
    BecomesAnarch { seat: SeatId },
    /// Anarch Convert's entry: the vampire made Anarch, then 1 pool or a
    /// crypt draw; before any contest (LSJ 20080526, RTR 20180303), `forced`
    /// beside a copy his Methuselah controls (no voluntary self-contest).
    AnarchConvert {
        seat: SeatId,
        convert: crate::ids::MinionId,
        forced: bool,
        chosen: Option<crate::ids::MinionId>,
    },
    /// `n` blood to an uncontrolled `clan` vampire (Hunting the Beast
    /// [AUS]); no clan and optional with `may` (Flames of Insurrection).
    UncontrolledBlood {
        seat: SeatId,
        clan: Option<&'static str>,
        n: u8,
        may: bool,
        /// What the counters are told added by.
        cause: crate::notes::Cause,
        /// Only a vampire of printed capacity above this (Social Ladder's
        /// "older", rules-qa 60.18).
        older_than: Option<u8>,
    },
    /// Antediluvian Awakening: `BurnPool` pays, `ChooseMinion` burns a
    /// capacity `cap`+ vampire and the card.
    PoolOrVampire {
        seat: SeatId,
        card: CardId,
        pool: u8,
        cap: u8,
    },
    /// Fortschritt Library: a `filter` card searched to hand (`FindCard`) or
    /// none (Pass); the library shuffled. With `haven_on`, a haven found may
    /// then go on that vampire (Goblinism [MYT]: `PutFoundOn`).
    LibraryToHand {
        seat: SeatId,
        filter: crate::cards::CardFilter,
        haven_on: Option<crate::ids::MinionId>,
        /// To the top of the library once it is shuffled, not the hand
        /// (Scarlet Lore [myt]).
        top: bool,
        /// The found card shown to all (PIB 20121028: only when printed).
        shown: bool,
        /// "You can search" printed on this vampire (Porphyrion): first
        /// searched (`ResolvePrinted`) or not at all, no shuffle (Pass).
        may: Option<crate::ids::MinionId>,
    },
    /// Research: `left` more cards of the library, by card, face down to
    /// the research area (`FindCard`), or no more (Pass); the library
    /// shuffled after.
    ResearchSearch { seat: SeatId, left: u8 },
    /// Goblinism [MYT]: the haven `card` just searched to `seat`'s hand may
    /// be put on `minion` instead (`FindCard`), its cost paid, or stay
    /// (Pass).
    PutFoundOn {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
    },
    /// Leandro: `BurnPool` burns, `Pass` loses the next influence phase's
    /// transfers; no default (LSJ 20021210-1).
    PoolOrNoTransfers { seat: SeatId, pool: u8 },
    /// Afifa, The Herald: `ChooseMinion` burns `blood` from a ready
    /// vampire of `seat`'s other than `except` that has some (LSJ
    /// 19971212), `BurnPool` burns `pool`.
    BloodOrPool {
        seat: SeatId,
        except: crate::ids::MinionId,
        blood: u8,
        pool: u8,
    },
    /// Bleeding the Vine: `ResolveRider` locks it (if unlocked), `BurnPool`
    /// pays.
    LockOrPay {
        seat: SeatId,
        card: CardId,
        pool: u8,
    },
    /// Disciple of Lazarus: a `clan` crypt card (None: any vampire, no
    /// imbued) to the uncontrolled region (`AshVampire`, a CRYPT index) with
    /// `blood` from the bank (Coroner's Contact), or none (Pass). `below`:
    /// capacity below it; `max_level`: that Discipline at most at this level
    /// (Soul Scan).
    CryptSearch {
        seat: SeatId,
        clan: Option<&'static str>,
        blood: u8,
        below: Option<u8>,
        max_level: Option<(&'static str, u8)>,
        /// A crypt card of this name, any version, an imbued too (Gramle).
        name: Option<&'static str>,
        /// A scarce vampire only (The Stranger Among Us).
        scarce: bool,
        /// With this Discipline, either level (Summon the Serpent).
        with: Option<&'static str>,
    },
    /// Porto de Santos: one of `seat`'s top `n` crypt cards to their
    /// uncontrolled region (`AshVampire`), the others to the crypt's
    /// bottom.
    CryptTopPick { seat: SeatId, n: u8 },
    /// Solomon Batanea: the slot of `of`'s uncontrolled region that gives 1
    /// blood to `of`'s pool (`Choice::Slot`, `of`'s region).
    PreySlotToPool {
        seat: SeatId,
        of: SeatId,
        transfers: bool,
    },
    /// Erlik's entry: up to `left` more blood from `from` to uncontrolled
    /// `clan` vampires (`Slot`); contests staged after (LSJ 20080526).
    DistributeFrom {
        seat: SeatId,
        from: MinionId,
        clan: &'static str,
        left: u8,
    },
    /// Blood (and with `equipment`, equipment) moved `among` a circle's
    /// Blood Brothers (Jerry, Redistribution) or from one minion to the
    /// seat's other ready vampires (Rave): `from`, `to`, then the amount;
    /// each move a gain of its own (rules-qa 68.10), one per pair (`paired`).
    CircleBlood {
        seat: SeatId,
        among: MoveAmong,
        from: Option<MinionId>,
        to: Option<MinionId>,
        equipment: bool,
        moving: Option<CardId>,
        paired: [Option<(MinionId, MinionId)>; 12],
    },
    /// Gird Minions: pool to vampires, `to` then the amount (`SetX`) up to
    /// capacity (rulebook); Pass ends.
    PoolToVampires {
        seat: SeatId,
        to: Option<crate::ids::MinionId>,
    },
    /// Merging an advanced vampire: its base searched in crypt and ash heap
    /// (`AshVampire`) or uncontrolled region (`Slot`), the crypt only if
    /// `crypt_only` (Gift of Experience); the crypt shuffled.
    BaseSearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        crypt_only: bool,
    },
    /// New Blood's entry: his circle (`ChooseCircle`), or one of his own
    /// (Pass).
    ChooseCircle { seat: SeatId, minion: MinionId },
    /// An ally matching `of` from the ash heap to play (Split the Veil);
    /// `named` at declaration, put in play at resolution (Hel-Blá).
    AllyFromAsh {
        seat: SeatId,
        of: &'static [crate::cards::CardFilter],
        named: bool,
    },
    /// Victor Donaldson: `card`, canceled as `seat` played it, may move
    /// from their ash heap to their library, shuffled (`ResolvePrinted`).
    MayRecycleCanceled {
        seat: SeatId,
        minion: MinionId,
        card: u16,
    },
    /// Malgorzata: the vampire of `seat`'s uncontrolled region to remove,
    /// another than the action's target (`Choice::Slot`).
    NameUncontrolled { seat: SeatId, target: u8 },
    /// Lázár Dobrescu, named at announcement (rules-qa default readings):
    /// `from` in `of`'s uncontrolled region, then `seat`'s receiver.
    NameSlotPair {
        seat: SeatId,
        of: SeatId,
        from: Option<u8>,
    },
    /// The Great Beast's three Disciplines, one at a time (`Choice::Slot`
    /// into `GREAT_BEAST_DISCIPLINES`).
    BeastDisciplines { seat: SeatId, minion: MinionId },
    /// The Erciyes Fragments: the library card of `seat`'s prey's ash heap
    /// to move onto `card`, face down (`Choice::FindCard`).
    StorePreyAsh { seat: SeatId, card: CardId },
    /// The Sargon Fragment: the ash heap card matching `of` the action
    /// names (Drozodny: a political action card).
    NameOwnAshCard {
        seat: SeatId,
        of: crate::cards::CardFilter,
        /// One of "up to" several names (Pochtli): a pass ends them, the
        /// names gathered in `ActionCtx::ash_names`.
        upto: bool,
    },
    /// Hand of Conrad: the vampire of `seat`'s ash heap the action declared
    /// names (`Choice::AshVampire`); Augustus Giovanni: one `burned` from
    /// play (`Some(true)`: while the seat controlled it, since its last turn).
    NameAshVampire { seat: SeatId, burned: Option<bool> },
    /// Giovanni del Georgio: the card two copies of which in `of`'s ash
    /// heap the action declared names (`Terms::PreyAshPair`).
    NameAshPair { seat: SeatId, of: SeatId },
    /// Imogen: the library card of `of`'s ash heap the action declared
    /// names (`Effect::ExchangeRandomHandForNamedAsh`).
    NameTargetAshCard { seat: SeatId, of: SeatId },
    /// Klaus van der Veken: `seat` may cancel (`ResolveRider`) this use of
    /// `card`'s ability `ability`, a hunting ground of their prey's, the use
    /// spent; or let it resolve (`Pass`).
    MayCancelHuntingGround {
        seat: SeatId,
        minion: MinionId,
        card: CardId,
        ability: u8,
        target: crate::cards::Target,
        x: u8,
        user_seat: SeatId,
        user: Option<MinionId>,
    },
    /// Will of the Council: `seat` may burn `card` (`ResolveRider`) for its
    /// host to take `title`, a prince's gone to torpor, contested; or pass.
    MayTakeTitle {
        seat: SeatId,
        card: CardId,
        title: crate::crypt::Title,
    },
    /// The Becoming: `left` more master Discipline cards of `seat`'s hand
    /// put on `minion` (`TakeFrom` the hand), replaced, or no more (`Pass`).
    MastersFromHand {
        seat: SeatId,
        minion: crate::ids::MinionId,
        left: u8,
    },
    /// Scrounging: `seat` looked at the top `n` cards of their library and
    /// moves `left` more of them to hand (`FindCard`), or no more (`Pass`);
    /// the library then shuffled.
    LookedToHand { seat: SeatId, n: u8, left: u8 },
    /// Fever Pitch [FOR]/[PRE]'s optional placement: `ChooseMinion` or pass
    /// (owner, 2026-10-08: rules-qa 53.5).
    MayPutOn {
        seat: SeatId,
        held: crate::combat::Held,
    },
    /// "You can add 1 counter to this location" (Cursed Abattoir):
    /// `ResolveRider` it, or pass — never worse to add (rules-qa 55.6).
    MayAddCounter { seat: SeatId, card: CardId },
    /// Light Intensifying Goggles: `seat` may move `card`, its bearer's aim
    /// card just used (canceled too), from their ash heap onto `store`
    /// (`ResolveRider`), or pass (owner, 2026-10-18: asked each time).
    MayStoreAim {
        seat: SeatId,
        store: CardId,
        card: u16,
    },
    /// St. Patrick's Cathedral: `seat` may move its library's top `n` cards
    /// (just reordered) to the bottom, in the same order (`ResolveRider`
    /// on `card`), or pass.
    MayBottomTop { seat: SeatId, card: CardId, n: u8 },
    /// The Path of Lilith: `seat` may lock `card` to put a torture counter
    /// on `minion` (`ResolveRider`), or pass.
    MayTorture {
        seat: SeatId,
        card: CardId,
        minion: MinionId,
    },
    /// Weirding Stone: the master card `seat` looked at on the active
    /// Methuselah's library, burned for `n` blood of `card`'s bearer
    /// (`ResolveRider`), or pass.
    MayBurnLookedMaster { seat: SeatId, card: CardId, n: u8 },
    /// Elysium: Sforzesco Castle: `seat` may lock `card` instead of its
    /// blocking `minion` (`ResolveRider`), or pass and lock the vampire.
    MayLockCardForBlock {
        seat: SeatId,
        card: CardId,
        minion: MinionId,
    },
    /// Cold Amber's Hold, Powerbase: Rome: `least` up to `max` blood
    /// (`SetX`) from `from` onto `card` as counters, which burns at
    /// `burn_at`.
    BloodToCardUpTo {
        seat: SeatId,
        from: MinionId,
        card: CardId,
        least: u8,
        max: u8,
        burn_at: Option<u8>,
    },
    /// The Holds: the card of type `of` in `from`'s ash heap `seat` moves
    /// onto `card`, face up (`Choice::FindCard`).
    StoreFromAshOf {
        seat: SeatId,
        card: CardId,
        from: SeatId,
        of: crate::library::CardType,
    },
    /// Mob Rule's resolution: `seat` burns 1 blood of a ready vampire of
    /// theirs of capacity above `min` for `votes` (`extra` more above
    /// `more`), or passes; around the table until `passes` Methuselahs in a
    /// row pass (LSJ 20030602).
    BloodForVotes {
        seat: SeatId,
        min: u8,
        more: u8,
        votes: u8,
        extra: u8,
        passes: u8,
    },
    /// Igoli's Loyalty: `seat` casts all its vampires' votes and ballots in
    /// favor for `offer` pool (`SetX`), or declines, the Ishtarri `by` then
    /// burning 1 blood to raise it for the next Methuselah with a ready
    /// titled vampire; it ends on an accept or a blood it cannot burn (LSJ
    /// 20051026: the acting Methuselah too, declining at will).
    FavorAuction {
        seat: SeatId,
        offer: u8,
        by: crate::ids::MinionId,
    },
    /// San Lorenzo de El Escorial, named as the action is announced (D1):
    /// the uncontrolled minion of `of`'s region (`Slot`), then the blood
    /// (`SetX`, 0 to `n`) `to` steals from it; with `burn`, the n it burns
    /// (Cairo Int'l Airport), no amount asked.
    StealFromSlot {
        seat: SeatId,
        of: SeatId,
        to: crate::ids::MinionId,
        n: u8,
        slot: Option<u8>,
        burn: bool,
        /// Only a card with no more blood than `to` has (Gisela Harden).
        affordable: bool,
    },
    /// Virolax Facility: a vampire of capacity below `below` from `seat`'s
    /// crypt (`AshVampire`) to their ready region with 1 blood, not acting
    /// this turn, or none (Pass); the crypt shuffled.
    CryptToReady { seat: SeatId, below: u8, blood: u8 },
    /// Tapestry of Blood: `seat` looked at the top `n` cards of `of`'s
    /// library and may burn one (`FindCard`), or pass.
    /// `filter` and `optional`: Scrying of Secrets [AUS]'s discard of a
    /// bleed action card (Tapestry: any, optional).
    BurnFromLibraryTop {
        seat: SeatId,
        of: SeatId,
        n: u8,
        filter: crate::cards::CardFilter,
        optional: bool,
    },
    /// Conniver, Curmudgeon: `seat` may lock `card` to move 1 blood from
    /// the bank to its vampire (`ResolveRider`), or pass.
    MayLockForBlood { seat: SeatId, card: CardId },
    /// The Realm of the Black Sun's optional "gain n pool": `ResolveRider`
    /// or Pass.
    MayGainPoolForCard { seat: SeatId, card: CardId, n: u8 },
    /// Matasuntha's optional "gain n pool": `ResolvePrinted` or Pass.
    MayGainPool {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Dagger: equipped from hand, another copy from `seat`'s hand or ash
    /// heap may go on `minion` (`TakeFrom`), or none (Pass).
    SecondCopyOnto {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
    },
    /// A weapon out of play until the action's end that the action's end
    /// also burns (Dagger and Cleave): the active Methuselah returns it
    /// first, the burn then reaching it (`ResolveRider`), or burns first
    /// (Pass; LSJ 20100211-2).
    ReturnBeforeBurn { seat: SeatId, card: CardId },
    /// Blissful Agony [VAL] played by both combatants: the acting
    /// Methuselah picks the striker whose resolves first (`ChooseMinion`),
    /// the other lost (PIB 20120225, LSJ 20011215).
    RedirectFirst {
        seat: SeatId,
        strikers: [crate::ids::MinionId; 2],
    },
    /// Darkness Within beside a steal strike: the acting Methuselah has
    /// `card`'s drain first (`ResolveRider`) or the steals first (Pass;
    /// LSJ 20020301).
    DrainBeforeSteals { seat: SeatId, card: CardId },
    /// Off Kilter's "you can burn the Edge to gain n additional pool", its
    /// acting `minion`'s: `ResolvePrinted` or Pass.
    MayBurnEdgeForPool {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Khazar's Diary's action announced: the minion card named in an ash
    /// heap, the heap first (`ChooseSeat`), then the card (`AshVampire` a
    /// crypt card, `FindCard` an ally card).
    NameAnyAshMinion { seat: SeatId, from: Option<SeatId> },
    /// Spell of Life with more copies in play than it burns: `seat` picks
    /// `left` more copies of `card` to burn (`ChooseCard`), anyone's (LSJ
    /// 20090428), then `RepresentPicks` for `up_to`.
    BurnCopiesPick {
        seat: SeatId,
        card: u16,
        left: u8,
        up_to: u8,
        of: &'static crate::state::Represent,
    },
    /// Retain the Quick Blood, two or more on `minion`: `seat` picks the one
    /// keeping the `n` blood it spent on `card` in mode `mode`
    /// (`ChooseCard`; rules-qa 121.127).
    KeepSpentBlood {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
        mode: u8,
        n: u8,
    },
    /// Two or more standing replacements of `minion`'s burn: `seat`, the
    /// acting Methuselah (else the active one), picks the one applying
    /// (`ResolvePrinted` its own, `ResolveRider` a card's; rules-qa
    /// 121.19); `to_torpor` as in `Engine::replace_burn`.
    BurnReplacement {
        seat: SeatId,
        minion: crate::ids::MinionId,
        to_torpor: bool,
    },
    /// Spell of Life: up to `left` more of `seat`'s uncontrolled vampires
    /// into play representing `of` (`Slot`), or no more (Pass).
    RepresentPicks {
        seat: SeatId,
        left: u8,
        of: &'static crate::state::Represent,
    },
    /// Precision [CEL]: `minion` may burn `blood` to burn `pool` of `of`'s
    /// pool (`ResolvePrinted`), or not (Pass).
    MayBurnBloodToBurnPool {
        seat: SeatId,
        minion: crate::ids::MinionId,
        of: SeatId,
        blood: u8,
        pool: u8,
    },
    /// A ready titled vampire of `of`'s left the ready region: `seat` may
    /// play a card for it (Leadership Vacuum), or pass.
    ReadyTitledLeft { seat: SeatId, of: SeatId },
    /// Legion's action announced: the master Discipline card named, from
    /// hand or ash heap (`FindCard`).
    NameMasterDiscipline { seat: SeatId },
    /// Filchware's Pawn Shop's action announced: `minion`'s equipment named
    /// in an ash heap, the heap first (`ChooseSeat`), then the card
    /// (`FindCard`).
    NameAshEquipment {
        seat: SeatId,
        minion: crate::ids::MinionId,
        from: Option<SeatId>,
    },
    /// Victor Pelletier entering play: `SetX(n)` pays n pool for the title
    /// offered at that price, or Pass; his contests staged after.
    BuyTitle {
        seat: SeatId,
        minion: crate::ids::MinionId,
        offers: &'static [(u8, crate::crypt::Title)],
    },
    /// Sascha Vykos's optional "+n hand size until the end of the turn",
    /// once each turn: `ResolvePrinted` or Pass (a pass spends nothing).
    MayGainHandSize {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Graverobbing [DOM]: `payer` burns `n` blood to ready the stolen
    /// vampire (`ChooseMinion`), or pass.
    MoveForBlood {
        seat: SeatId,
        payer: crate::ids::MinionId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Blackhorse Tanner: `card`, just drawn, to the library bottom and a
    /// new draw (`DrawLibrary`), or pass.
    Redraw {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
    },
    /// La Viuda Blanca: 0 up to `max` cards drawn (`SetX`), capped by the
    /// library, the hand then discarded down (rules-qa 130.2).
    DrawUpTo { seat: SeatId, max: u8 },
    /// Grotesque entering play: the location bound to `minion`
    /// (`ChooseCard`); none left, it is removed from the game (LSJ
    /// 20091216).
    BindLocation {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Lord Ephraim Wainwright: another copy of `card`, the action card he
    /// just played, may move from `seat`'s library to their ash heap, the
    /// library shuffled (`ResolvePrinted`).
    MayMillCopy {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
    },
    /// The active Methuselah may skip their entire turn, decided before the
    /// unlock phase (First Tradition: The Masquerade; ANK 20210110).
    MaySkipTurn { seat: SeatId },
    /// Instability: `seat` may take the Edge no Methuselah has
    /// (`ChooseSeat` itself), or not (Pass).
    MayTakeEdge { seat: SeatId },
    /// White Nights Massacre: `seat` burns a vampire in torpor
    /// (`ChooseMinion`), or every one by locking a ready werewolf ally of
    /// theirs (`ChooseMinion`) or discarding a copy of `card` (`Discard`),
    /// or none (Pass).
    TorporMassacre { seat: SeatId, card: u16 },
    /// Bounty: `seat` takes 0 to `max` counters from `card` to their pool
    /// (`SetX`); the card burns once it has none.
    TakeCountersUpTo { seat: SeatId, card: CardId, max: u8 },
    /// Malkavian Prank: `seat` guesses the number `of` holds, 1 to `max`
    /// (`SetX`); the `last` guess reveals them all.
    GuessNumber {
        seat: SeatId,
        of: SeatId,
        max: u8,
        last: bool,
    },
    /// Hostile Takeover's auction for `target`: `seat` outbids the `high`
    /// bid (`SetX`), up to their pool, twice it for the target's controller
    /// (LSJ 19990825), or passes; `passes` in a row since the last bid.
    Bid {
        seat: SeatId,
        target: crate::ids::MinionId,
        high: Option<(SeatId, u8)>,
        passes: u8,
    },
    /// A granted action's X, 1 to `max`, named as it is announced
    /// (`SetX`; The Ghouls of Plaza Morería, rules-qa 3.5).
    ActionX {
        seat: SeatId,
        minion: crate::ids::MinionId,
        max: u8,
    },
    /// Charming Lobby: the X of the card it named, chosen as the action
    /// succeeds (`SetX`; LSJ 20100819).
    NamedX {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Guardian Ghoul: another Methuselah's card would burn `seat`'s
    /// `location`: one of their Guardian Ghouls burned instead
    /// (`BurnInPlay`, the ally's card), or the location (`Pass`).
    MayBurnAllyForLocation {
        seat: SeatId,
        location: CardId,
        emptied: bool,
    },
    /// Goth Band: the card in play `seat` controls the counter goes to,
    /// named as the action is announced (`ChooseCard`; rules-digest D1),
    /// meeting `filter`.
    CounterDestination {
        seat: SeatId,
        filter: &'static [crate::cards::Requirement],
    },
    /// Fata Amria, Putrefaction: `seat` may burn `card` instead of
    /// unlocking `minion` as normal (`BurnInPlay`), or unlock it (`Pass`).
    MayBurnInsteadOfUnlock {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: CardId,
        /// Passing unlocks it: nothing else holds it (Putrefaction).
        unlock: bool,
    },
    /// Target Hand: `seat` may burn a weapon `minion` has (`BurnInPlay`).
    MayBurnWeapon {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Target Head: `seat` may set the next round's range, `SetX(0)` close,
    /// `SetX(1)` long; Ananasi Vampirephile: sets it (`may` false, no Pass).
    MaySetNextRange { seat: SeatId, may: bool },
    /// `blocker`'s block is about to succeed: its controller `seat` may play
    /// a card for the moment (Lesser Boon), or pass (block resolution).
    BlockWouldSucceed {
        seat: SeatId,
        blocker: crate::ids::MinionId,
    },
    /// Paolo Sardenzo's optional "gain n blood" as a wraith enters play:
    /// `ResolvePrinted` or Pass.
    MayGainBlood {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Auto-da-fé: `seat` burns `pool` (`BurnPool`, offered only while they
    /// have it: rules-digest D3) or `minion` is burned (`Pass`).
    PoolOrMinionBurned {
        seat: SeatId,
        minion: crate::ids::MinionId,
        pool: u8,
    },
    /// Courier: `seat` may lock `card` (`ResolveRider`) to burn the top card
    /// of `of`'s library, the one it looked at, or pass.
    MayLockToDiscardLooked {
        seat: SeatId,
        card: CardId,
        of: SeatId,
    },
    /// Skin Trap [VIC]: `minion` burns `n` blood now (`BurnBloodToAvoid`)
    /// or cannot strike this round (Pass).
    BloodOrNoStrike {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Nickolai's action announced: the Discipline it gains, one another
    /// ready vampire of `seat`'s has at superior (`ChooseDiscipline`;
    /// `ActionCtx::named_discipline`, D1).
    NameActionDiscipline {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Rico Loco: a `card` from `seat`'s hand or ash heap moved onto
    /// `minion`, no cost (`TakeFrom`), or `minion` takes `damage` (Pass).
    NamedOntoOrDamage {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
        damage: u8,
    },
    /// Terrifisto, at his referendum's tally: `minion` burns 1 blood to
    /// inflict `n` damage on a ready vampire that cast votes against it
    /// (`ChooseMinion`), or not (Pass).
    DamageVoterForBlood {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Lucubratio blocked: `seat` may discard a hand card of his printed
    /// filter instead of locking him (`Discard`), or pass and lock.
    MayDiscardForBlock {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Konrad Fleischer or Jalan-Aajav outside his combat: `minion`, about to
    /// take `n` aggravated damage, may treat some as normal (`ResolvePrinted`,
    /// Jalan for 1 blood), or takes it all aggravated (Pass); the damage waits
    /// for the answer, dealt by `cause` (owner, rules-qa 122.96).
    MayTakeAggravatedAsNormal {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
        cause: Option<crate::notes::Cause>,
    },
    /// Duma Rafiki, before the strikes resolve at close range: `seat`'s
    /// `retainer` burns a weapon `minion` has (`BurnInPlay`), or inflicts its
    /// damage on it (Pass).
    RetainerBurnsWeaponOrDamage {
        seat: SeatId,
        retainer: CardId,
        minion: crate::ids::MinionId,
    },
    /// Reliquary: Biague: `minion` may burn 1 blood (`ResolvePrinted`) for
    /// `seat` to look at `of`'s hand.
    MayBurnBloodToPeek {
        seat: SeatId,
        minion: crate::ids::MinionId,
        of: SeatId,
    },
    /// Ohoyo Hopoksia: `seat` may lock the ally whose `card` this is
    /// (`ResolveRider`) to fight `acting` instead of `replaced`, or not
    /// (Pass): a blocker before its combat, any other in the combat just
    /// begun (`Engine::settle_rush_stand_in`).
    CombatStandIn {
        seat: SeatId,
        card: CardId,
        acting: crate::ids::MinionId,
        replaced: crate::ids::MinionId,
    },
    /// Lazarene Inquisitor's "burn up to n blood": `from` burns 1 to `max`
    /// (`SetX`), chosen by `seat` as the action resolves (rules-qa 62.4).
    BurnBloodUpTo {
        seat: SeatId,
        from: MinionId,
        max: u8,
    },
    /// Muricia's Call, Children of Stone [vis]: a retainer of `seat`'s
    /// library (and hand with `hand`) matching `filter` that `minion`
    /// employs, its requirements and cost as normal less `off`, at the
    /// version its player chooses (`found_version`), `extra_life` more life
    /// (Pass: none); the library shuffled either way.
    RetainerSearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        filter: CardFilter,
        extra_life: u8,
        off: u8,
        hand: bool,
    },
    /// Olugbenga: `seat` pays its contest of vampire `minion` 1 at a time,
    /// `left` still owed (Democritus's toll), with 1 pool (`BurnPool`) or 1
    /// blood from it or from an Olugbenga of theirs (`BurnBloodFrom`;
    /// `Engine::contest_blood_sources`).
    ContestPayment {
        seat: SeatId,
        minion: crate::ids::MinionId,
        left: u8,
    },
    /// Zhenga's successful action: `seat` may recruit or employ up to `left`
    /// more allies and retainers from hand with `minion`, requirements and
    /// cost as normal, one at a time (`EmployFromHand`, Pass ending), not
    /// played in the normal way (LSJ 20060530-2); the `hired` cards are
    /// replaced once it ends (LSJ 20060530-1).
    ExtraHires {
        seat: SeatId,
        minion: crate::ids::MinionId,
        left: u8,
        hired: u8,
    },
    /// "As any Ravnos enters play, they can choose to become Camarilla"
    /// (Ravnos Acceptance, the other `Modifier::ClanMayJoinSect` cards):
    /// `seat` picks the entering `minion` to join `sect`, or passes.
    MayJoinSect {
        seat: SeatId,
        minion: crate::ids::MinionId,
        sect: crate::crypt::Sect,
    },
    /// Insurance Scam: `seat` burns locations it controls one at a time
    /// (`ChooseCard`), then gains as much pool as `burned` (pass).
    BurnLocationsForPool { seat: SeatId, burned: u8 },
    /// A trophy choosing a clan, moved to a vampire from out of play
    /// (Trophy: Clan Respect): `card`'s clan (`ChooseClan`).
    PlacedClan {
        seat: SeatId,
        card: crate::state::CardId,
    },
    /// Heather Florent: `seat`'s pool from the Edge moved to `minion` as
    /// blood (`ResolvePrinted`) or put in their pool (Pass).
    MayMoveEdgePool {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Patrizia Giovanni's action announced: the retainer of `seat`'s ash
    /// heap matching `of` that `minion` will employ, named (`FindCard`)
    /// among those it may employ, the action's `extra` blood more.
    NameAshRetainer {
        seat: SeatId,
        minion: crate::ids::MinionId,
        of: CardFilter,
        extra: u8,
    },
    /// The version `ctx`'s card enters at (`Choice::Version`), among the
    /// modes of `versions` (a bit a mode) its vampire's Disciplines meet,
    /// then `then` (owner, 2026-11-19: a searched or stored card's
    /// version is its player's choice, as from hand).
    FoundVersion {
        seat: SeatId,
        ctx: crate::cards::PlayCtx,
        versions: u16,
        then: crate::plays::CostThen,
    },
    /// Rabbat's hunt: 1 of the blood it gains goes to `seat`'s pool
    /// (`ResolvePrinted`), its capacity no bar (LSJ 20050331), or to her
    /// (Pass).
    MayHuntBloodToPool {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Brothers Grimm taken: its controller `seat` may discard a master
    /// card (`Discard`) to keep `card`, or pass and `taker` takes it.
    MayDiscardToKeep {
        seat: SeatId,
        card: crate::state::CardId,
        taker: SeatId,
    },
    /// Extremis Boon's auction to keep `target` in the game: `seat` bids
    /// (`SetX`) over the `high` bid, or passes for good (`out`).
    BoonAuction {
        seat: SeatId,
        target: SeatId,
        card: crate::state::CardId,
        high: Option<(SeatId, u8)>,
        out: crate::ids::SeatSet,
    },
    /// Celestial Harmony: `seat` keeps one hand card hidden (`Discard`, a
    /// first copy) and shows `viewer` the others.
    HideOneCard { seat: SeatId, viewer: SeatId },
    /// Harrod: `seat` looks at the card of `of`'s uncontrolled region they
    /// pick (`Slot`).
    LookPreySlot { seat: SeatId, of: SeatId },
    /// Path of Death and the Soul: `seat` may lock `card` and choose a ready
    /// vampire of theirs (`ChooseMinion`) to get `blood` from the bank and
    /// a Master: Discipline card searched (`DisciplineSearch`), or pass.
    MayLockForDisciplineSearch {
        seat: SeatId,
        card: CardId,
        blood: u8,
    },
    /// Kindred Coercion [DOM]: `seat` makes `minion` abstain (Pass) or
    /// changes its votes to a side (`CastVotes`), pick by pick.
    CoercedSide {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// The Art of Memory: `seat` moves a card `minion` played during the
    /// action from their ash heap to hand (`FindCard`), the action card
    /// still bound for it included (LSJ 20041115).
    PlayedCardToHand {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Agaitas: the played card's replacement drawn from `seat`'s own
    /// library (`DrawLibrary`) or its prey's (`ChooseSeat`), face up.
    PreyReplacement {
        seat: SeatId,
        except: Option<CardId>,
    },
    /// Jack Dawson, entering out of the uncontrolled region: a card of
    /// `filter` from `seat`'s hand equipped on `minion`, its cost paid
    /// (`EmployFromHand`), or pass; its contests staged after.
    EquipFromHandOnEntry {
        seat: SeatId,
        minion: crate::ids::MinionId,
        filter: crate::cards::CardFilter,
    },
    /// Qadir ul-Ghani: the clan, any other than his, his action names
    /// (`ChooseClan`), as it is declared.
    NameClan {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Reliquary: Shango Remains entering play: `seat` removes from the
    /// game a vampire of `clan` of their ash heap (`AshVampire`), or of
    /// their uncontrolled region for `pool` pool (`Slot`), or burns `card`
    /// (`Pass`).
    RemoveClanVampireOrBurn {
        seat: SeatId,
        card: CardId,
        clan: &'static str,
        pool: u8,
    },
    /// Malkavian Time Auction: `seat`, another Methuselah than `player`,
    /// outbids the `high` bid for control of `lot` (`SetX`, up to their
    /// pool) or passes; `second` the best bid of another seat than the
    /// high bidder's, `passes` in a row since the last bid.
    TimeAuction {
        seat: SeatId,
        player: SeatId,
        lot: crate::cards::Target,
        high: Option<(SeatId, u8)>,
        second: Option<(SeatId, u8)>,
        passes: u8,
    },
    /// Surge out of combat: `minion` takes `n` preventable non-aggravated
    /// damage; `seat` chooses how many counters on `card` to burn (`SetX`, 0
    /// up to `n` and `card`'s counters), preventing that much damage.
    MayPreventOutOfCombat {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: CardId,
        n: u8,
        cause: Option<crate::notes::Cause>,
    },
}

/// What a minion chosen at resolution is for (`Interrupt::MinionOf`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinionPurpose {
    /// "One other unlocked ready anarch you control" (Power of All):
    /// mandatory.
    LockOtherAnarch(crate::ids::MinionId),
    /// "Each other Methuselah locks an unlocked ready younger vampire he or
    /// she controls" (Sowing Dissension): younger than the acting minion,
    /// mandatory.
    LockYoungerThan(crate::ids::MinionId),
    /// "You can burn an ally controlled by your prey whose cost is not
    /// greater than the bleed amount" (Keystone Kine): optional.
    BurnAllyUpTo(u8),
    /// "That anarch can move this card onto any minion" (Blood Turnip):
    /// mandatory, any Methuselah's, not that anarch.
    MoveOntoAny(CardId, crate::ids::MinionId),
    /// The ready minion of theirs the equipment goes to, its present one
    /// to keep it (Nod).
    Rearrange(CardId),
    /// "If Grey has only 1 life, any ready anarch may burn a blood to add 1
    /// life to him": optional.
    HealHost(crate::ids::MinionId),
    /// "An ally or younger vampire controlled by your prey" (Blind Spot),
    /// younger than the vampire it is chosen with: mandatory.
    BlindSpot(crate::ids::MinionId),
    /// "You can lock a minion": optional; a locked one is a legal choice.
    Lock,
    /// "Put 1 corruption counter on a minion": mandatory.
    Corrupt,
    /// "Lock up to two vampires they control": optional, vampires only.
    LockVampire,
    /// "You can unlock a ready Anarch" (Powerbase: Los Angeles): optional,
    /// the user's own.
    UnlockAnarch,
    /// A ready vampire of the clan the user controls, with blood, burns 1
    /// (Chantry's cost): mandatory.
    BurnBloodOfClan(&'static str),
    /// A stolen location on a minion moves onto one of the new controller's
    /// (Dominate Kine [DOM]; RTR 19960112): mandatory.
    HostCard(CardId),
    /// One of the oldest vampires of the clan (Brujah Debate): mandatory,
    /// locked or not (LSJ 20010508); "oldest" as the card's player reads
    /// capacities (Orun's).
    LockOldest(&'static str, SeatId),
    /// A vampire of a clan the user controls 3 or more of, burned
    /// (Recalled to the Founder): mandatory; its capacity as the card's
    /// player reads it.
    BurnOfCrowdedClan(SeatId),
    /// A ready minion of the chooser's, which takes n unpreventable damage
    /// (Gnaeus Aemilius Augustinus): mandatory.
    Damage(u8),
    /// A ready vampire of theirs takes n damage (Becoming of Ennoia).
    DamageVampire(u8),
    /// The minion the found equipment goes on (Repo Man): mandatory.
    EquipFoundOn {
        card: u16,
        copy: crate::copies::CopyId,
    },
    /// A vampire of theirs other than `not`, n of its blood moved to `to`
    /// (Loose Cannon [tha]): mandatory.
    BloodTo {
        to: crate::ids::MinionId,
        n: u8,
        not: crate::ids::MinionId,
    },
    /// A vampire in torpor, any Methuselah's, not chosen yet this action,
    /// younger than the actor (if `younger`) while no Gehenna event is in
    /// play; `steal` blood stolen from it (`Effect::StealFromTorpid`). The
    /// first is mandatory; `more` offers Pass.
    StealFromTorpid {
        actor: crate::ids::MinionId,
        more: bool,
        steal: u8,
        younger: bool,
        clan: &'static str,
    },
    /// Another ready imbued of the chooser's than `except`, which takes n
    /// unpreventable damage (Béatrice "Oracle171" Tremblay): mandatory.
    DamageImbued { n: u8, except: crate::ids::MinionId },
    /// Gurchon Hall: one of the two oldest ready vampires gains 1 blood,
    /// mandatory; a tie is the chooser's (rules-qa 69.1).
    OldestHuntingGround(Option<crate::ids::MinionId>),
    /// Any Methuselah's ready minion, marked for this vampire's blocks
    /// (Christopher Houghton): mandatory.
    BlockMark(crate::ids::MinionId),
    /// Another vampire of the hunter's controller's, ready or in torpor,
    /// gains the n blood the hunt held back; Pass, or none left, gives it
    /// to the hunter (Azrael, `Engine::hunt_gain`).
    HuntBloodTo { hunter: crate::ids::MinionId, n: u8 },
    /// One of the two vampires of a successful joint block, the blocking
    /// one (Coterie Tactics): mandatory.
    JointBlocker(crate::ids::MinionId, crate::ids::MinionId),
    /// A ready vampire of theirs takes n unpreventable damage from the ally
    /// `by`, none if immune to it (Wendell Delburton; ANK 20210228): mandatory.
    DamageVampireBy { n: u8, by: crate::ids::MinionId },
    /// A minion of theirs (as the `Holder` admits) able to hold this card,
    /// not its host, recorded to receive it as the action under way
    /// succeeds (Arcane Appraiser, Dauntain Black Magician): mandatory.
    HolderAtSuccess(CardId, crate::cards::Holder),
    /// As `Damage`, the damage a weapon's (Talbot's Chainsaw; LSJ
    /// 20090304-1): none on a minion immune to it (Mictlantecuhtli).
    WeaponDamage(u8),
    /// Another ready vampire of the chooser's than `except`, which takes n
    /// unpreventable damage (Shiloh Marie): mandatory.
    DamageOtherVampire { n: u8, except: crate::ids::MinionId },
    /// A ready vampire of the chooser's gains n blood, a full one legal
    /// (Club Zombie), or one `below_capacity` only (Doyle Fincher): mandatory.
    GainBlood { n: u8, below_capacity: bool },
    /// Another ready minion of the chooser's than `except`, which takes n
    /// damage (Rico Loco): mandatory.
    DamageOtherMinion { n: u8, except: crate::ids::MinionId },
    /// "Lock a ready minion": mandatory; a locked one is a legal choice
    /// (Spirit Marionette [obe]).
    LockReady,
    /// A ready Blood Brother Free Fight locked becomes the chooser's
    /// combatant, the combat going on; `ending`: as its combatant left the
    /// ready region (`CombatCtx::free_fight`): optional.
    BecomeCombatant { ending: bool },
    /// The opposing combatant whose maneuver the chooser cancels (Rigor
    /// Mortis [THN]): optional.
    CancelManeuver(crate::ids::MinionId),
    /// A ready vampire of `clan`, any Methuselah's, other than `from`: n
    /// blood moves from `from` to it (Glass Walker Pact): mandatory.
    BloodFromTo {
        from: crate::ids::MinionId,
        n: u8,
        clan: &'static str,
    },
    /// A vampire of the chooser's named as `card`'s hidden chosen, `pool`
    /// paid; right, the card burns (Betrayer; RTR 19941109): optional.
    GuessChosen { card: CardId, pool: u8 },
    /// A minion of any of these Methuselahs gets the chooser's corruption
    /// counter (Weigh the Heart [AUS][SER]; ANK 20180515): mandatory.
    CorruptAmong(crate::ids::SeatSet),
    /// A minion of theirs (as the `Holder` admits) able to hold this card,
    /// not its host, which it moves onto now (Shepherd's Innocence
    /// [ANI]): mandatory.
    HostCardOn(CardId, crate::cards::Holder),
    /// The vampire in play whose city the title card `CardId` makes its
    /// bearer baron of (Anarch Secession played by Vlad Tepes, "as a
    /// Prince of any city, even a made-up one": PIB 20150306): optional,
    /// a pass keeping the made-up city.
    SecessionCity(CardId),
    /// A locked vampire younger than its host, any Methuselah's, torpid
    /// too, the card `CardId` moves onto (Kindred Society Games):
    /// mandatory.
    MoveToYoungerLocked(CardId),
    /// A vampire of `of`'s with the bishop title below its capacity, torpid
    /// too, not `from`: n blood moves from `from` to it (Rigby): mandatory.
    BloodToBishopNotFull { from: crate::ids::MinionId, n: u8 },
    /// One of the chooser's two copies of the crypt card, both incoming
    /// at once, burned, the other kept (Parmenides; LSJ 20030305):
    /// mandatory.
    BurnSelfContested(u16),
}

impl Interrupt {
    pub(super) fn seat(self) -> SeatId {
        match self {
            Interrupt::GiveBlood { seat, .. }
            | Interrupt::MaySkipTurn { seat }
            | Interrupt::MayTakeEdge { seat }
            | Interrupt::TorporMassacre { seat, .. }
            | Interrupt::TakeCountersUpTo { seat, .. }
            | Interrupt::GuessNumber { seat, .. }
            | Interrupt::Bid { seat, .. }
            | Interrupt::TimeAuction { seat, .. }
            | Interrupt::RemoveClanVampireOrBurn { seat, .. }
            | Interrupt::DiablerieEquipment { seat, .. }
            | Interrupt::MoveBetween { seat, .. }
            | Interrupt::PayOrBurn { seat, .. }
            | Interrupt::LockOrDiscard { seat, .. }
            | Interrupt::BloodOrBurned { seat, .. }
            | Interrupt::BloodOrCamarilla { seat, .. }
            | Interrupt::Replacement { seat, .. }
            | Interrupt::DrawUp { seat }
            | Interrupt::DrawRise { seat, .. }
            | Interrupt::Redraw { seat, .. }
            | Interrupt::PreyReplacement { seat, .. }
            | Interrupt::Draws { seat, .. }
            | Interrupt::Bottom { seat, .. }
            | Interrupt::StoreSearch { seat, .. }
            | Interrupt::EntryBurn { seat, .. }
            | Interrupt::BurnOverCapacity { seat, .. }
            | Interrupt::EntryRemoveOrBurn { seat, .. }
            | Interrupt::EntryRemoveForLife { seat, .. }
            | Interrupt::BlockToll { seat, .. }
            | Interrupt::CancelAttempt { seat, .. }
            | Interrupt::MarginPool { seat, .. }
            | Interrupt::MarginBlood { seat, .. }
            | Interrupt::MinionOf { seat, .. }
            | Interrupt::CorruptionOwner { seat, .. }
            | Interrupt::DiscardChosen { seat, .. }
            | Interrupt::Reorder { seat, .. }
            | Interrupt::AvoidDamage { seat, .. }
            | Interrupt::MayTakeAggravatedAsNormal { seat, .. }
            | Interrupt::MayPreventOutOfCombat { seat, .. }
            | Interrupt::ExtraHires { seat, .. }
            | Interrupt::DiscardFromHandOf { seat, .. }
            | Interrupt::RemoveFromAsh { seat, .. }
            | Interrupt::DisciplineSearch { seat, .. }
            | Interrupt::AllySearch { seat, .. }
            | Interrupt::RetainerSearch { seat, .. }
            | Interrupt::GainConviction { seat, .. }
            | Interrupt::BurnConvictions { seat, .. }
            | Interrupt::XConvictions { seat, .. }
            | Interrupt::AvengeImbued { seat, .. }
            | Interrupt::NameConviction { seat, .. }
            | Interrupt::PowerSearch { seat, .. }
            | Interrupt::MayCancelCombat { seat, .. }
            | Interrupt::RetainerDamageOrder { seat, .. }
            | Interrupt::PutInPlaySearch { seat, .. }
            | Interrupt::MoveCardToOldest { seat, .. }
            | Interrupt::MayPreventForBlood { seat, .. }
            | Interrupt::MayBurnBloodToPeek { seat, .. }
            | Interrupt::CombatStandIn { seat, .. }
            | Interrupt::ShortfallPicks { seat, .. }
            | Interrupt::MayUnlock { seat, .. }
            | Interrupt::MayMoveBlood { seat, .. }
            | Interrupt::MayFailAction { seat, .. }
            | Interrupt::SearchOnto { seat, .. }
            | Interrupt::HandCardAway { seat }
            | Interrupt::ExchangeLooked { seat, .. }
            | Interrupt::MayLockToFight { seat, .. }
            | Interrupt::MayBurnForBlock { seat, .. }
            | Interrupt::MayDiscardForBlock { seat, .. }
            | Interrupt::MayDiscardToKeep { seat, .. }
            | Interrupt::BoonAuction { seat, .. }
            | Interrupt::HideOneCard { seat, .. }
            | Interrupt::LookPreySlot { seat, .. }
            | Interrupt::MayReturnDiscards { seat, .. }
            | Interrupt::MayBottomLooked { seat, .. }
            | Interrupt::AshToLibraryTop { seat, .. }
            | Interrupt::CutLibrary { seat }
            | Interrupt::ReductionAtResolution { seat, .. }
            | Interrupt::NamedX { seat, .. }
            | Interrupt::ActionX { seat, .. }
            | Interrupt::MayBurnInsteadOfUnlock { seat, .. }
            | Interrupt::MayBurnAllyForLocation { seat, .. }
            | Interrupt::CounterDestination { seat, .. }
            | Interrupt::MayBurnWeapon { seat, .. }
            | Interrupt::MaySetNextRange { seat, .. }
            | Interrupt::BlockWouldSucceed { seat, .. }
            | Interrupt::DualFormKept { seat, .. }
            | Interrupt::GiveCardTo { seat, .. }
            | Interrupt::BurnOrder { seat }
            | Interrupt::StealUpTo { seat, .. }
            | Interrupt::BurnBloodUpTo { seat, .. }
            | Interrupt::MoveBloodUpTo { seat, .. }
            | Interrupt::PurgePick { seat, .. }
            | Interrupt::MayDrawExtra { seat, .. }
            | Interrupt::RetakeFromAsh { seat, .. }
            | Interrupt::ReplaceFromResearch { seat, .. }
            | Interrupt::ReplaceFromAsh { seat, .. }
            | Interrupt::PlacedDiscipline { seat, .. }
            | Interrupt::PursuitDraw { seat, .. }
            | Interrupt::PursuitDiscard { seat, .. }
            | Interrupt::RemoveUncontrolled { seat }
            | Interrupt::ChooseForCard { seat, .. }
            | Interrupt::MayReadyChosen { seat, .. }
            | Interrupt::MayPutDiscardedOnActor { seat, .. }
            | Interrupt::ChooseUncontrolledForCard { seat, .. }
            | Interrupt::ExchangeAnarch { seat, .. }
            | Interrupt::PoolForCard { seat, .. }
            | Interrupt::LockForPool { seat, .. }
            | Interrupt::MakeAnarch { seat, .. }
            | Interrupt::BurnBloodToAnarch { seat, .. }
            | Interrupt::MayJoinSect { seat, .. }
            | Interrupt::BurnLocationsForPool { seat, .. }
            | Interrupt::PlacedClan { seat, .. }
            | Interrupt::BurnOrFail { seat, .. }
            | Interrupt::MayNewCombat { seat, .. }
            | Interrupt::GainVictimDiscipline { seat, .. }
            | Interrupt::MayJoinCombat { seat, .. }
            | Interrupt::SwapEquipFromPrey { seat, .. }
            | Interrupt::StealForCorruption { seat, .. }
            | Interrupt::UncontrolledBlood { seat, .. }
            | Interrupt::CryptSearch { seat, .. }
            | Interrupt::CryptTopPick { seat, .. }
            | Interrupt::LockOrPay { seat, .. }
            | Interrupt::PoolOrVampire { seat, .. }
            | Interrupt::PoolOrNoTransfers { seat, .. }
            | Interrupt::PoolOrMinionBurned { seat, .. }
            | Interrupt::BloodOrPool { seat, .. }
            | Interrupt::ContestPayment { seat, .. }
            | Interrupt::LibraryToHand { seat, .. }
            | Interrupt::ResearchSearch { seat, .. }
            | Interrupt::PutFoundOn { seat, .. }
            | Interrupt::PreySlotToPool { seat, .. }
            | Interrupt::DistributeFrom { seat, .. }
            | Interrupt::ChooseCircle { seat, .. }
            | Interrupt::ChooseCardCircle { seat, .. }
            | Interrupt::MoveClot { seat, .. }
            | Interrupt::ClotFate { seat, .. }
            | Interrupt::AwardTrophy { seat, .. }
            | Interrupt::TakeChosen { seat, .. }
            | Interrupt::CircleBlood { seat, .. }
            | Interrupt::PoolToVampires { seat, .. }
            | Interrupt::BaseSearch { seat, .. }
            | Interrupt::BecomesAnarch { seat }
            | Interrupt::AnarchConvert { seat, .. }
            | Interrupt::AshurPicks { seat, .. }
            | Interrupt::AllyFromAsh { seat, .. }
            | Interrupt::NameAshPair { seat, .. }
            | Interrupt::NameTargetAshCard { seat, .. }
            | Interrupt::MayCancelHuntingGround { seat, .. }
            | Interrupt::LookedToHand { seat, .. }
            | Interrupt::MastersFromHand { seat, .. }
            | Interrupt::MayTakeTitle { seat, .. }
            | Interrupt::NameUncontrolled { seat, .. }
            | Interrupt::NameSlotPair { seat, .. }
            | Interrupt::NameOwnAshCard { seat, .. }
            | Interrupt::NameClan { seat, .. }
            | Interrupt::NameAshVampire { seat, .. }
            | Interrupt::StorePreyAsh { seat, .. }
            | Interrupt::StoreOwnAsh { seat, .. }
            | Interrupt::StoreOwnHand { seat, .. }
            | Interrupt::StoreUpTo { seat, .. }
            | Interrupt::StoredToLibraryTop { seat, .. }
            | Interrupt::BeastDisciplines { seat, .. }
            | Interrupt::MayRecycleCanceled { seat, .. }
            | Interrupt::MayMillCopy { seat, .. }
            | Interrupt::MayPutOn { seat, .. }
            | Interrupt::MayAddCounter { seat, .. }
            | Interrupt::MayStoreAim { seat, .. }
            | Interrupt::MayBottomTop { seat, .. }
            | Interrupt::MayTorture { seat, .. }
            | Interrupt::MayLockForBlood { seat, .. }
            | Interrupt::BurnFromLibraryTop { seat, .. }
            | Interrupt::CryptToReady { seat, .. }
            | Interrupt::StealFromSlot { seat, .. }
            | Interrupt::BloodForVotes { seat, .. }
            | Interrupt::FavorAuction { seat, .. }
            | Interrupt::StoreFromAshOf { seat, .. }
            | Interrupt::BloodToCardUpTo { seat, .. }
            | Interrupt::MayLockCardForBlock { seat, .. }
            | Interrupt::MayBurnLookedMaster { seat, .. }
            | Interrupt::MayLockToDiscardLooked { seat, .. }
            | Interrupt::MayGainPool { seat, .. }
            | Interrupt::MayGainPoolForCard { seat, .. }
            | Interrupt::MayBurnEdgeForPool { seat, .. }
            | Interrupt::MayBurnBloodToBurnPool { seat, .. }
            | Interrupt::NameAnyAshMinion { seat, .. }
            | Interrupt::RepresentPicks { seat, .. }
            | Interrupt::BurnCopiesPick { seat, .. }
            | Interrupt::KeepSpentBlood { seat, .. }
            | Interrupt::BurnReplacement { seat, .. }
            | Interrupt::BloodOrNoStrike { seat, .. }
            | Interrupt::NameActionDiscipline { seat, .. }
            | Interrupt::NamedOntoOrDamage { seat, .. }
            | Interrupt::DamageVoterForBlood { seat, .. }
            | Interrupt::SecondCopyOnto { seat, .. }
            | Interrupt::DrawUpTo { seat, .. }
            | Interrupt::BindLocation { seat, .. }
            | Interrupt::ReturnBeforeBurn { seat, .. }
            | Interrupt::RedirectFirst { seat, .. }
            | Interrupt::DrainBeforeSteals { seat, .. }
            | Interrupt::RetainerBurnsWeaponOrDamage { seat, .. }
            | Interrupt::MayGainHandSize { seat, .. }
            | Interrupt::MayGainBlood { seat, .. }
            | Interrupt::MayMoveEdgePool { seat, .. }
            | Interrupt::NameAshRetainer { seat, .. }
            | Interrupt::FoundVersion { seat, .. }
            | Interrupt::MayHuntBloodToPool { seat, .. }
            | Interrupt::MayLockForDisciplineSearch { seat, .. }
            | Interrupt::CoercedSide { seat, .. }
            | Interrupt::PlayedCardToHand { seat, .. }
            | Interrupt::BuyTitle { seat, .. }
            | Interrupt::EquipFromHandOnEntry { seat, .. }
            | Interrupt::NameAshEquipment { seat, .. }
            | Interrupt::NameMasterDiscipline { seat }
            | Interrupt::ReadyTitledLeft { seat, .. }
            | Interrupt::MoveForBlood { seat, .. }
            | Interrupt::MoveCardToTitled { seat, .. }
            | Interrupt::MoveOffBurnedBearer { seat, .. }
            | Interrupt::SecretNumber { seat, .. }
            | Interrupt::SearchEquipFor { seat, .. } => seat,
        }
    }
}
