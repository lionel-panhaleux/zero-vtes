//! Pending mid-resolution choices (`Interrupt`, engine.md §6.2).

use super::DrawSource;
use crate::cards::CardFilter;
use crate::ids::{MinionId, SeatId};
use crate::state::CardId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretGame {
    Numbers,
    /// 1 = rock, 2 = paper, 3 = scissors.
    RockPaperScissors {
        player: SeatId,
        other: SeatId,
        stakes: crate::cards::RpsStakes,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveAmong {
    Circle(&'static str),
    From(MinionId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interrupt {
    /// Move card to another justicar or Inner Circle (even in torpor),
    /// else burn (ANK 20210109: not locked).
    MoveCardToTitled {
        seat: SeatId,
        card: CardId,
    },
    /// Search library for equipment onto `minion`: half cost rounded down
    /// (X as 0, LSJ 20040518, 20100204); shuffle always (LSJ 20050331-2).
    /// `linked`: free matching filter, sets source's chosen card.
    SearchEquipFor {
        seat: SeatId,
        minion: crate::ids::MinionId,
        linked: Option<(CardId, &'static [crate::cards::CardFilter])>,
    },
    ExchangeLooked {
        seat: SeatId,
        of: SeatId,
        card: u16,
        minion: crate::ids::MinionId,
    },
    /// Move a hand card to ash (`Discard`) or library top (`TakeFrom`).
    HandCardAway {
        seat: SeatId,
    },
    /// Take `left` cards (or pairs if `paired`) onto `minion`, closing
    /// `owed` first when paired (LSJ 20051127).
    SearchOnto {
        seat: SeatId,
        minion: crate::ids::MinionId,
        held: &'static [crate::cards::Holding],
        from_hand: bool,
        left: u8,
        paired: bool,
        owed: Option<crate::cards::Holding>,
    },
    MayFailAction {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    MayLockToFight {
        seat: SeatId,
        minion: crate::ids::MinionId,
        acting: crate::ids::MinionId,
    },
    /// Return cards discarded this phase (`Seat::phase_discards`) to library.
    MayReturnDiscards {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    MayBurnForBlock {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    MayBottomLooked {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    MayMoveBlood {
        seat: SeatId,
        from: crate::ids::MinionId,
        to: crate::ids::MinionId,
        n: u8,
    },
    MayUnlock {
        seat: SeatId,
        minion: crate::ids::MinionId,
        once_each_turn: bool,
        blood: u8,
    },
    /// Move `left` filtered ash cards to library top (or `bottom`).
    AshToLibraryTop {
        seat: SeatId,
        left: u8,
        filter: crate::cards::CardFilter,
        bottom: bool,
        up_to: bool,
        /// Only cards just discarded down (`Seat::top_discards`).
        discarded: bool,
    },
    /// Cut library (`SetX(n)` moves top n to bottom; any n, LSJ 20060413).
    CutLibrary {
        seat: SeatId,
    },
    /// Keep one copy leaving ready together and burn the others
    /// (spec §2.4.2).
    DualFormKept {
        seat: SeatId,
        root: crate::ids::MinionId,
        /// First leaving copy (kept by engines before 2.16.0).
        first: crate::ids::MinionId,
    },
    /// Card unpayable without minion's reduction; may take it
    /// (LSJ 20091021-2).
    ReductionAtResolution {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    GiveCardTo {
        seat: SeatId,
        card: CardId,
    },
    BurnOrder {
        seat: SeatId,
    },
    ShortfallPicks {
        seat: SeatId,
        from: crate::ids::MinionId,
        /// One slot per blood allotted (fixed size for `Copy`).
        to: [Option<crate::ids::MinionId>; 8],
    },
    MayPreventForBlood {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    MoveCardToOldest {
        seat: SeatId,
        card: CardId,
    },
    /// Put found card/vampire costing or capacity <= `x` into play (LSJ
    /// 20100204, PIB 20111101).
    PutInPlaySearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        x: u8,
        vampire: bool,
    },
    /// Secretly pick 1..=`max` (`Engine::secret_numbers`); `last` reveals all.
    SecretNumber {
        seat: SeatId,
        max: u8,
        last: bool,
        game: SecretGame,
    },
    /// Move `card` off burned bearer onto another minion, or burn it.
    MoveOffBurnedBearer {
        seat: SeatId,
        card: CardId,
        from: crate::ids::MinionId,
    },
    /// Move 1 blood from `from` to other seat's vampire (or own Anarch).
    GiveBlood {
        seat: SeatId,
        from: MinionId,
        anarchs: bool,
    },
    /// Take victim's holdable equipment (rulebook "Diablerie"); when
    /// `diablerie`, victim burns and transfers blood afterward.
    DiablerieEquipment {
        seat: SeatId,
        diablerist: MinionId,
        victim: MinionId,
        diablerie: bool,
    },
    /// Move blood (excess to bank, ANK 20170804) and holdable cards (LSJ
    /// 19980831) in both directions between `from` and `to`.
    MoveBetween {
        seat: SeatId,
        from: MinionId,
        to: Option<MinionId>,
        blood_done: bool,
        second: bool,
        /// `to`'s blood before leg 1, capping leg 2 so blood cannot bounce
        /// back.
        other_blood: u8,
        how: crate::cards::Moves,
    },
    PayOrBurn {
        seat: SeatId,
        card: CardId,
        pool: u8,
        by: SeatId,
    },
    /// Lock `minion` or discard (replaced at master phase unless `of` set).
    LockOrDiscard {
        seat: SeatId,
        minion: MinionId,
        of: Option<CardFilter>,
    },
    StoreOwnAsh {
        seat: SeatId,
        card: CardId,
    },
    /// Put up to `left` cards from hand (replaced) then ash onto `card`.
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
        earmarked: bool,
        optional: bool,
        /// Only payable cards offered when `payer` is set.
        payer: Option<crate::ids::MinionId>,
    },
    StoredToLibraryTop {
        seat: SeatId,
        card: CardId,
    },
    BloodOrCamarilla {
        seat: SeatId,
        minion: MinionId,
    },
    BloodOrBurned {
        seat: SeatId,
        minion: MinionId,
        n: u8,
        card: Option<CardId>,
    },
    /// Replacement rider beside a draw alternative (ANK 20200905); `except` is
    /// the card replaced.
    Replacement {
        seat: SeatId,
        except: Option<CardId>,
    },
    DrawUp {
        seat: SeatId,
    },
    /// Fixed count of extra draws after hand size rose (not re-read if it
    /// drops meanwhile).
    DrawRise {
        seat: SeatId,
        left: u8,
        may_top: bool,
    },
    Draws {
        seat: SeatId,
        left: u8,
        drawn: u8,
    },
    Bottom {
        seat: SeatId,
        left: u8,
        top: bool,
    },
    StoreSearch {
        seat: SeatId,
        card: CardId,
        left: u8,
        filter: CardFilter,
        from: crate::cards::StoreFrom,
    },
    /// Burn another controlled ally/retainer or itself (RTR 19961113).
    EntryBurn {
        seat: SeatId,
        ally: crate::ids::MinionId,
    },
    /// Choose which over-capacity card on `host` burns first (rules-qa
    /// 109.2).
    BurnOverCapacity {
        seat: SeatId,
        host: crate::ids::MinionId,
    },
    /// Remove ash card(s) or burn entering `ally` (LSJ 20030701-2).
    EntryRemoveOrBurn {
        seat: SeatId,
        ally: crate::ids::MinionId,
        left: u8,
        taken: u8,
        any: bool,
    },
    /// Remove ash/hand cards for +1 life (`Pass` stops; hand not replaced).
    EntryRemoveForLife {
        seat: SeatId,
        ally: crate::ids::MinionId,
    },
    /// Pay `n` blood for block attempt or resign (LSJ 20031121-2; allies
    /// cannot pay).
    BlockToll {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    CancelAttempt {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    MarginPool {
        seat: SeatId,
        left: u8,
        cap: u8,
        clan: &'static str,
    },
    MarginBlood {
        seat: SeatId,
        left: u8,
        next: u32,
        clan: &'static str,
    },
    /// Choose a minion of `of` at resolution for `purpose` (ANK 20240706).
    MinionOf {
        seat: SeatId,
        of: SeatId,
        purpose: MinionPurpose,
    },
    CorruptionOwner {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    AvoidDamage {
        seat: SeatId,
        minion: crate::ids::MinionId,
        blood: u8,
        damage: u8,
    },
    DiscardFromHandOf {
        seat: SeatId,
        of: Option<SeatId>,
        up_to: Option<(u8, u8, crate::cards::CardFilter)>,
    },
    Reorder {
        seat: SeatId,
        total: u8,
        placed: u8,
    },
    /// Discard `left` cards from hand; replace `done` once finished
    /// (advanced rules §6.8.3).
    DiscardChosen {
        seat: SeatId,
        left: u8,
        done: u8,
        of: Option<crate::cards::CardFilter>,
        optional: bool,
        /// Hold replacements until after combat.
        hold: bool,
    },
    /// Remove `left` ash cards (no heap order, LSJ 20090710; burned
    /// vampires count), then `of` burns `pool`.
    RemoveFromAsh {
        seat: SeatId,
        of: SeatId,
        left: u8,
        pool: u8,
    },
    /// Put Discipline master on `minion` without as-played window
    /// (advanced rules 4).
    DisciplineSearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        named: &'static [&'static str],
        left: u8,
        /// Stage contests once done (LSJ 20080526).
        entering: bool,
        hand_or_burn: bool,
        no_hand: bool,
        library_only: bool,
        /// Fires Methuselah-keyed master triggers (rules-qa 131.4).
        by_card: bool,
    },
    /// Optional extra draw; `replaces` drops if replacement didn't draw.
    MayDrawExtra {
        seat: SeatId,
        source: DrawSource,
        replaces: bool,
        group: u32,
    },
    /// Replace `card` from ash (`FindCard`) or draw (`DrawLibrary`); at
    /// most `jet` extra draws from library replacements.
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
    /// Replace from research (`FindCard`) or draw (`DrawLibrary`), `except`
    /// own riders.
    ReplaceFromResearch {
        seat: SeatId,
        except: Option<crate::state::CardId>,
    },
    /// Replace discarded card (not `except`) from ash (`FindCard`) or
    /// normal replacement (`DrawLibrary`).
    ReplaceFromAsh {
        seat: SeatId,
        except: (u16, crate::copies::CopyId),
    },
    PlacedDiscipline {
        seat: SeatId,
        card: crate::state::CardId,
        among: &'static [&'static str],
    },
    /// One replacement with `extra` draws and discards before the next
    /// (ANK 20180925-1).
    PursuitDraw {
        seat: SeatId,
        extra: u8,
    },
    PursuitDiscard {
        seat: SeatId,
        left: u8,
    },
    PurgePick {
        seat: SeatId,
        of: SeatId,
        host: MinionId,
    },
    MoveBloodUpTo {
        seat: SeatId,
        from: MinionId,
        to: MinionId,
        max: u8,
    },
    StealUpTo {
        seat: SeatId,
        from: MinionId,
        to: MinionId,
        max: u8,
    },
    /// Incapacitated imbued burned: burn conviction for 1 unpreventable
    /// damage to `acting` (rulebook "Appendix: Imbued Rules" 5).
    AvengeImbued {
        seat: SeatId,
        imbued: crate::ids::MinionId,
        acting: crate::ids::MinionId,
    },
    /// Choose which conviction pays action's 1-conviction cost
    /// (`ActionCtx::conviction`; RTR 20111202).
    NameConviction {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    PowerSearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        virtue: &'static str,
    },
    MayCancelCombat {
        seat: SeatId,
        minion: crate::ids::MinionId,
        blood: u8,
        unlock: bool,
        burn: Option<CardId>,
    },
    /// Damage `n` to `minion` and `retainer` at once: pick which resolves
    /// first (LSJ 20090617-2).
    RetainerDamageOrder {
        seat: SeatId,
        minion: crate::ids::MinionId,
        retainer: CardId,
        n: u8,
    },
    /// Burn `n` conviction cards from `minion` (RTR 20111202).
    BurnConvictions {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Burn convictions one by one to increment `card`'s X (`Pass` stops).
    XConvictions {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: CardId,
    },
    /// Gain conviction from hand/ash (and `library` if set; rulebook
    /// "Appendix: Imbued Rules" 2).
    GainConviction {
        seat: SeatId,
        minion: crate::ids::MinionId,
        library: bool,
    },
    /// Put ally from library/hand into play, or `recruit` from library.
    AllySearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        recruit: bool,
    },
    /// Remove uncontrolled crypt card; removed cards are public (LSJ
    /// 20080314).
    RemoveUncontrolled {
        seat: SeatId,
    },
    MayPutDiscardedOnActor {
        seat: SeatId,
        from: SeatId,
        minion: crate::ids::MinionId,
        last: u8,
        of: crate::cards::CardFilter,
    },
    MayReadyChosen {
        seat: SeatId,
        card: CardId,
    },
    ChooseUncontrolledForCard {
        seat: SeatId,
        card: CardId,
    },
    ChooseForCard {
        seat: SeatId,
        card: CardId,
        clan: Option<&'static str>,
        second: bool,
        /// Any minion of `of` instead (search-equipped, LSJ 20090506).
        of: Option<SeatId>,
    },
    ExchangeAnarch {
        seat: SeatId,
        ash: Option<u16>,
    },
    PoolForCard {
        seat: SeatId,
        card: CardId,
        n: u8,
    },
    LockForPool {
        seat: SeatId,
        card: CardId,
        n: u8,
    },
    StealForCorruption {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    MakeAnarch {
        seat: SeatId,
        card: CardId,
        minion: crate::ids::MinionId,
    },
    SwapEquipFromPrey {
        seat: SeatId,
        minion: crate::ids::MinionId,
        play: crate::cards::PlayCtx,
    },
    MayNewCombat {
        seat: SeatId,
        card: CardId,
    },
    ChooseCardCircle {
        seat: SeatId,
        card: CardId,
    },
    /// Red List burned: award trophy from library/ash/hand (once:
    /// `searched`) or in play (rulebook "Red List").
    AwardTrophy {
        seat: SeatId,
        minion: crate::ids::MinionId,
        searched: bool,
    },
    /// Moved trophy: take its blood (`ResolveRider`) or burn it (LSJ
    /// 20070309-1).
    TakeChosen {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: CardId,
    },
    MoveClot {
        seat: SeatId,
        card: CardId,
        to: crate::ids::MinionId,
    },
    /// Clot unlock phase: burn `minion` or send/keep in torpor (LSJ
    /// 20080612-3).
    ClotFate {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    GainVictimDiscipline {
        seat: SeatId,
        minion: crate::ids::MinionId,
        victim: crate::ids::MinionId,
    },
    BurnOrFail {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
        card: Option<CardId>,
        by: SeatId,
        to_card: bool,
    },
    BurnBloodToAnarch {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    AshurPicks {
        seat: SeatId,
        left: u8,
        to_library: bool,
    },
    BecomesAnarch {
        seat: SeatId,
    },
    /// Anarch Convert entry: convert another, then +1 pool or crypt draw;
    /// before contests (LSJ 20080526, RTR 20180303).
    AnarchConvert {
        seat: SeatId,
        convert: crate::ids::MinionId,
        forced: bool,
        chosen: Option<crate::ids::MinionId>,
    },
    UncontrolledBlood {
        seat: SeatId,
        clan: Option<&'static str>,
        n: u8,
        may: bool,
        cause: crate::notes::Cause,
        /// Printed capacity strictly above this ("older", spec §5.1).
        older_than: Option<u8>,
    },
    PoolOrVampire {
        seat: SeatId,
        card: CardId,
        pool: u8,
        cap: u8,
    },
    LibraryToHand {
        seat: SeatId,
        filter: crate::cards::CardFilter,
        haven_on: Option<crate::ids::MinionId>,
        top: bool,
        /// Found card revealed to all (PIB 20121028: only when printed).
        shown: bool,
        may: Option<crate::ids::MinionId>,
    },
    ResearchSearch {
        seat: SeatId,
        left: u8,
    },
    PutFoundOn {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
    },
    /// Burn `pool` or lose next influence transfers; no default (LSJ
    /// 20021210-1).
    PoolOrNoTransfers {
        seat: SeatId,
        pool: u8,
    },
    /// Burn `blood` from another ready vampire (LSJ 19971212) or `pool`.
    BloodOrPool {
        seat: SeatId,
        except: crate::ids::MinionId,
        blood: u8,
        pool: u8,
    },
    LockOrPay {
        seat: SeatId,
        card: CardId,
        pool: u8,
    },
    CryptSearch {
        seat: SeatId,
        clan: Option<&'static str>,
        blood: u8,
        below: Option<u8>,
        max_level: Option<(&'static str, u8)>,
        name: Option<&'static str>,
        scarce: bool,
        with: Option<&'static str>,
    },
    CryptTopPick {
        seat: SeatId,
        n: u8,
    },
    PreySlotToPool {
        seat: SeatId,
        of: SeatId,
        transfers: bool,
    },
    /// Distribute up to `left` blood from `from` to uncontrolled `clan`;
    /// stage contests after (LSJ 20080526).
    DistributeFrom {
        seat: SeatId,
        from: MinionId,
        clan: &'static str,
        left: u8,
    },
    /// Move blood (and `equipment`) among minions; each move is a separate
    /// gain (rules-qa 68.10).
    CircleBlood {
        seat: SeatId,
        among: MoveAmong,
        from: Option<MinionId>,
        to: Option<MinionId>,
        equipment: bool,
        moving: Option<CardId>,
        paired: [Option<(MinionId, MinionId)>; 12],
    },
    /// Move pool onto vampires up to capacity (rulebook); `Pass` ends.
    PoolToVampires {
        seat: SeatId,
        to: Option<crate::ids::MinionId>,
    },
    BaseSearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        crypt_only: bool,
    },
    ChooseCircle {
        seat: SeatId,
        minion: MinionId,
    },
    AllyFromAsh {
        seat: SeatId,
        of: &'static [crate::cards::CardFilter],
        named: bool,
    },
    MayRecycleCanceled {
        seat: SeatId,
        minion: MinionId,
        card: u16,
    },
    NameUncontrolled {
        seat: SeatId,
        target: u8,
    },
    /// Name uncontrolled slots at announcement (rules-qa default
    /// readings): source `from` in `of`, then receiver in `seat`.
    NameSlotPair {
        seat: SeatId,
        of: SeatId,
        from: Option<u8>,
    },
    BeastDisciplines {
        seat: SeatId,
        minion: MinionId,
    },
    StorePreyAsh {
        seat: SeatId,
        card: CardId,
    },
    NameOwnAshCard {
        seat: SeatId,
        of: crate::cards::CardFilter,
        upto: bool,
    },
    NameAshVampire {
        seat: SeatId,
        burned: Option<bool>,
    },
    NameAshPair {
        seat: SeatId,
        of: SeatId,
    },
    NameTargetAshCard {
        seat: SeatId,
        of: SeatId,
    },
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
    MayTakeTitle {
        seat: SeatId,
        card: CardId,
        title: crate::crypt::Title,
    },
    MastersFromHand {
        seat: SeatId,
        minion: crate::ids::MinionId,
        left: u8,
    },
    LookedToHand {
        seat: SeatId,
        n: u8,
        left: u8,
    },
    /// Optional placement (`ChooseMinion` or `Pass`; rules-qa 53.5).
    /// `action_card` places the in-flight action card via `place_now`.
    MayPutOn {
        seat: SeatId,
        held: crate::combat::Held,
        action_card: bool,
    },
    /// Add 1 counter or pass; never worse to add (rules-qa 55.6).
    MayAddCounter {
        seat: SeatId,
        card: CardId,
    },
    /// Move used aim card (even if canceled) onto `store`, or pass.
    MayStoreAim {
        seat: SeatId,
        store: CardId,
        card: u16,
    },
    MayBottomTop {
        seat: SeatId,
        card: CardId,
        n: u8,
    },
    MayTorture {
        seat: SeatId,
        card: CardId,
        minion: MinionId,
    },
    MayBurnLookedMaster {
        seat: SeatId,
        card: CardId,
        n: u8,
    },
    MayLockCardForBlock {
        seat: SeatId,
        card: CardId,
        minion: MinionId,
    },
    BloodToCardUpTo {
        seat: SeatId,
        from: MinionId,
        card: CardId,
        least: u8,
        max: u8,
        burn_at: Option<u8>,
    },
    StoreFromAshOf {
        seat: SeatId,
        card: CardId,
        from: SeatId,
        of: crate::library::CardType,
    },
    /// Burn 1 blood for bonus votes around table until all others pass
    /// (LSJ 20030602).
    BloodForVotes {
        seat: SeatId,
        min: u8,
        more: u8,
        votes: u8,
        extra: u8,
        passes: u8,
    },
    /// Accept pool to vote in favor, or `by` pays 1 blood to raise offer
    /// (LSJ 20051026).
    FavorAuction {
        seat: SeatId,
        offer: u8,
        by: crate::ids::MinionId,
    },
    /// Choose uncontrolled slot (named at announcement, D1) and blood to
    /// steal/burn.
    StealFromSlot {
        seat: SeatId,
        of: SeatId,
        to: crate::ids::MinionId,
        n: u8,
        slot: Option<u8>,
        burn: bool,
        affordable: bool,
    },
    CryptToReady {
        seat: SeatId,
        below: u8,
        blood: u8,
    },
    BurnFromLibraryTop {
        seat: SeatId,
        of: SeatId,
        n: u8,
        filter: crate::cards::CardFilter,
        optional: bool,
    },
    MayLockForBlood {
        seat: SeatId,
        card: CardId,
    },
    MayGainPoolForCard {
        seat: SeatId,
        card: CardId,
        n: u8,
    },
    MayGainPool {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    SecondCopyOnto {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
    },
    /// Return card out of play before end-of-action burn (LSJ 20100211-2).
    ReturnBeforeBurn {
        seat: SeatId,
        card: CardId,
    },
    /// Pick which opposing redirect resolves first; the other is lost (PIB
    /// 20120225, LSJ 20011215).
    RedirectFirst {
        seat: SeatId,
        strikers: [crate::ids::MinionId; 2],
    },
    /// Apply drain before steals (`ResolveRider`) or steals first (LSJ
    /// 20020301).
    DrainBeforeSteals {
        seat: SeatId,
        card: CardId,
    },
    MayBurnEdgeForPool {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    NameAnyAshMinion {
        seat: SeatId,
        from: Option<SeatId>,
    },
    /// Pick copies in play to burn, anyone's (LSJ 20090428), then
    /// `RepresentPicks`.
    BurnCopiesPick {
        seat: SeatId,
        card: u16,
        left: u8,
        up_to: u8,
        of: &'static crate::state::Represent,
    },
    /// Pick which copy keeps `n` blood spent in `mode` (rules-qa 121.127).
    KeepSpentBlood {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
        mode: u8,
        n: u8,
    },
    /// Pick which standing burn replacement applies (spec §2.4.1).
    BurnReplacement {
        seat: SeatId,
        minion: crate::ids::MinionId,
        to_torpor: bool,
    },
    RepresentPicks {
        seat: SeatId,
        left: u8,
        of: &'static crate::state::Represent,
    },
    MayBurnBloodToBurnPool {
        seat: SeatId,
        minion: crate::ids::MinionId,
        of: SeatId,
        blood: u8,
        pool: u8,
    },
    ReadyTitledLeft {
        seat: SeatId,
        of: SeatId,
    },
    NameMasterDiscipline {
        seat: SeatId,
    },
    NameAshEquipment {
        seat: SeatId,
        minion: crate::ids::MinionId,
        from: Option<SeatId>,
    },
    BuyTitle {
        seat: SeatId,
        minion: crate::ids::MinionId,
        offers: &'static [(u8, crate::crypt::Title)],
    },
    MayGainHandSize {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    MoveForBlood {
        seat: SeatId,
        payer: crate::ids::MinionId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    Redraw {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
    },
    /// Draw 0..=`max` cards (capped by library) and discard down
    /// (rules-qa 17.4).
    DrawUpTo {
        seat: SeatId,
        max: u8,
    },
    /// Bind location to `minion`; remove from game if none left (LSJ
    /// 20091216).
    BindLocation {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    MayMillCopy {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
    },
    /// Active seat may skip its entire turn before unlock phase (ANK
    /// 20210110).
    MaySkipTurn {
        seat: SeatId,
    },
    MayTakeEdge {
        seat: SeatId,
    },
    TorporMassacre {
        seat: SeatId,
        card: u16,
    },
    TakeCountersUpTo {
        seat: SeatId,
        card: CardId,
        max: u8,
    },
    GuessNumber {
        seat: SeatId,
        of: SeatId,
        max: u8,
        last: bool,
    },
    /// Outbid `high` up to pool (twice pool for controller, LSJ 19990825).
    Bid {
        seat: SeatId,
        target: crate::ids::MinionId,
        high: Option<(SeatId, u8)>,
        passes: u8,
    },
    /// Set granted action's X at announcement (spec §3.1.1).
    ActionX {
        seat: SeatId,
        minion: crate::ids::MinionId,
        max: u8,
    },
    /// Set X of named card as action succeeds (LSJ 20100819).
    NamedX {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    MayBurnAllyForLocation {
        seat: SeatId,
        location: CardId,
        emptied: bool,
    },
    /// Name controlled card destination at announcement (D1).
    CounterDestination {
        seat: SeatId,
        filter: &'static [crate::cards::Requirement],
    },
    MayBurnInsteadOfUnlock {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: CardId,
        unlock: bool,
    },
    MayBurnWeapon {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    MaySetNextRange {
        seat: SeatId,
        may: bool,
    },
    BlockWouldSucceed {
        seat: SeatId,
        blocker: crate::ids::MinionId,
    },
    MayGainBlood {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Burn `pool` (offered only if payable, D3) or burn `minion`.
    PoolOrMinionBurned {
        seat: SeatId,
        minion: crate::ids::MinionId,
        pool: u8,
    },
    MayLockToDiscardLooked {
        seat: SeatId,
        card: CardId,
        of: SeatId,
    },
    BloodOrNoStrike {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    /// Name another ready vampire's superior Discipline (`ActionCtx`; D1).
    NameActionDiscipline {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    NamedOntoOrDamage {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
        damage: u8,
    },
    DamageVoterForBlood {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
    },
    MayDiscardForBlock {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Treat `n` aggravated damage as normal or pass; dealt by `cause`
    /// (rules-qa 122.96).
    MayTakeAggravatedAsNormal {
        seat: SeatId,
        minion: crate::ids::MinionId,
        n: u8,
        cause: Option<crate::notes::Cause>,
    },
    RetainerBurnsWeaponOrDamage {
        seat: SeatId,
        retainer: CardId,
        minion: crate::ids::MinionId,
    },
    MayBurnBloodToPeek {
        seat: SeatId,
        minion: crate::ids::MinionId,
        of: SeatId,
    },
    CombatStandIn {
        seat: SeatId,
        card: CardId,
        acting: crate::ids::MinionId,
        replaced: crate::ids::MinionId,
    },
    /// Target burns 1..=`max` blood chosen at resolution (spec §1.1.1).
    BurnBloodUpTo {
        seat: SeatId,
        from: MinionId,
        max: u8,
    },
    RetainerSearch {
        seat: SeatId,
        minion: crate::ids::MinionId,
        filter: CardFilter,
        extra_life: u8,
        off: u8,
        hand: bool,
    },
    ContestPayment {
        seat: SeatId,
        minion: crate::ids::MinionId,
        left: u8,
    },
    /// Recruit/employ up to `left` allies/retainers from hand (LSJ
    /// 20060530-2); replace `hired` at end (LSJ 20060530-1).
    ExtraHires {
        seat: SeatId,
        minion: crate::ids::MinionId,
        left: u8,
        hired: u8,
    },
    MayJoinSect {
        seat: SeatId,
        minion: crate::ids::MinionId,
        sect: crate::crypt::Sect,
    },
    BurnLocationsForPool {
        seat: SeatId,
        burned: u8,
    },
    PlacedClan {
        seat: SeatId,
        card: crate::state::CardId,
    },
    MayMoveEdgePool {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    NameAshRetainer {
        seat: SeatId,
        minion: crate::ids::MinionId,
        of: CardFilter,
        extra: u8,
    },
    /// Choose mode for found/stored card among eligible Disciplines.
    FoundVersion {
        seat: SeatId,
        ctx: crate::cards::PlayCtx,
        versions: u16,
        then: crate::plays::CostThen,
    },
    /// Move 1 hunt blood to pool (capacity no bar, LSJ 20050331) or minion.
    MayHuntBloodToPool {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    MayDiscardToKeep {
        seat: SeatId,
        card: crate::state::CardId,
        taker: SeatId,
    },
    BoonAuction {
        seat: SeatId,
        target: SeatId,
        card: crate::state::CardId,
        high: Option<(SeatId, u8)>,
        out: crate::ids::SeatSet,
    },
    HideOneCard {
        seat: SeatId,
        viewer: SeatId,
    },
    LookPreySlot {
        seat: SeatId,
        of: SeatId,
    },
    MayLockForDisciplineSearch {
        seat: SeatId,
        card: CardId,
        blood: u8,
    },
    CoercedSide {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    /// Return card played by `minion` this action from ash (LSJ 20041115).
    PlayedCardToHand {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    PreyReplacement {
        seat: SeatId,
        except: Option<CardId>,
    },
    EquipFromHandOnEntry {
        seat: SeatId,
        minion: crate::ids::MinionId,
        filter: crate::cards::CardFilter,
    },
    NameClan {
        seat: SeatId,
        minion: crate::ids::MinionId,
    },
    RemoveClanVampireOrBurn {
        seat: SeatId,
        card: CardId,
        clan: &'static str,
        pool: u8,
    },
    TimeAuction {
        seat: SeatId,
        player: SeatId,
        lot: crate::cards::Target,
        high: Option<(SeatId, u8)>,
        second: Option<(SeatId, u8)>,
        passes: u8,
    },
    MayPreventOutOfCombat {
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: CardId,
        n: u8,
        cause: Option<crate::notes::Cause>,
    },
    /// Zero-counter location about to burn; controller may lock an any-time
    /// counter-adding card to save it first (LSJ 20050105-1).
    MaySaveEmptyLocation {
        seat: SeatId,
        location: CardId,
        by: Option<SeatId>,
        entering: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinionPurpose {
    LockOtherAnarch(crate::ids::MinionId),
    LockYoungerThan(crate::ids::MinionId),
    BurnAllyUpTo(u8),
    MoveOntoAny(CardId, crate::ids::MinionId),
    Rearrange(CardId),
    HealHost(crate::ids::MinionId),
    BlindSpot(crate::ids::MinionId),
    /// Optional lock; an already-locked minion is legal.
    Lock,
    Corrupt,
    LockVampire,
    UnlockAnarch,
    BurnBloodOfClan(&'static str),
    /// Move stolen location onto new controller's minion (RTR 19960112).
    HostCard(CardId),
    /// Lock oldest vampire of clan (even locked, LSJ 20010508).
    LockOldest(&'static str, SeatId),
    BurnOfCrowdedClan(SeatId),
    Damage(u8),
    DamageVampire(u8),
    EquipFoundOn {
        card: u16,
        copy: crate::copies::CopyId,
    },
    BloodTo {
        to: crate::ids::MinionId,
        n: u8,
        not: crate::ids::MinionId,
    },
    StealFromTorpid {
        actor: crate::ids::MinionId,
        more: bool,
        steal: u8,
        younger: bool,
        clan: &'static str,
    },
    DamageImbued {
        n: u8,
        except: crate::ids::MinionId,
    },
    /// Oldest ready vampires gain 1 blood; tie is chooser's.
    OldestHuntingGround(Option<crate::ids::MinionId>),
    BlockMark(crate::ids::MinionId),
    HuntBloodTo {
        hunter: crate::ids::MinionId,
        n: u8,
    },
    JointBlocker(crate::ids::MinionId, crate::ids::MinionId),
    /// Ready vampire takes `n` unpreventable damage from `by` (ANK 20210228).
    DamageVampireBy {
        n: u8,
        by: crate::ids::MinionId,
    },
    HolderAtSuccess(CardId, crate::cards::Holder),
    /// Weapon damage (LSJ 20090304-1); skipped if immune.
    WeaponDamage(u8),
    DamageOtherVampire {
        n: u8,
        except: crate::ids::MinionId,
    },
    GainBlood {
        n: u8,
        below_capacity: bool,
    },
    DamageOtherMinion {
        n: u8,
        except: crate::ids::MinionId,
    },
    /// Mandatory lock of ready minion; already-locked is legal.
    LockReady,
    BecomeCombatant {
        ending: bool,
    },
    CancelManeuver(crate::ids::MinionId),
    BloodFromTo {
        from: crate::ids::MinionId,
        n: u8,
        clan: &'static str,
    },
    /// Name `card`'s hidden chosen; if right, burn `card` (RTR 19941109).
    GuessChosen {
        card: CardId,
        pool: u8,
    },
    /// Place corruption counter on minion of listed seats (ANK 20180515).
    CorruptAmong(crate::ids::SeatSet),
    HostCardOn(CardId, crate::cards::Holder),
    /// Pick city holder for title, or pass to keep made-up city (PIB
    /// 20150306).
    SecessionCity(CardId),
    MoveToYoungerLocked(CardId),
    BloodToBishopNotFull {
        from: crate::ids::MinionId,
        n: u8,
    },
    /// Burn one of two simultaneous incoming copies (LSJ 20030305).
    BurnSelfContested(u16),
    /// Mandatory lock of ready unlocked minion.
    LockReadyUnlocked,
}

impl Interrupt {
    pub(crate) fn seat(self) -> SeatId {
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
            | Interrupt::MaySaveEmptyLocation { seat, .. }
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
