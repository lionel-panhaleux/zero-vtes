//! Options as data (docs/protocol.md §7): derives `ChoiceKey` and
//! effects by card ids and copies (never hand/region indices), using
//! either viewer wire copies or engine copies (for records).

use zvtes::cards::{AbilitySource, ModeDef, Target as T};
use zvtes::copies::CopyId;
use zvtes::crypt::CRYPT;
use zvtes::decision::{Choice, DecisionRequest, Zone as Z};
use zvtes::draws::Interrupt;
use zvtes::game::{Contest, Engine};
use zvtes::ids::{MinionId, SeatId};
use zvtes::library::LIBRARY;
use zvtes::state::{CardId, MinionKind, UncontrolledSlot, CREATED};
use zvtes_api::ids::{DueKind, OptionKind, Role, Zone};
use zvtes_api::message::{About, Due, PlayView};
use zvtes_api::option::{CardRef, ChoiceKey, Effect, EffectKind, On, SlotRef, User, ZoneRef};
use zvtes_api::view::Target;

use crate::effects::{mode as mode_effects, Whom};
use crate::view::{action_kind, minion_copy, mode, snake};

/// How copies are named: a viewer's numbers, or the engine's.
pub trait Names {
    fn copy(&self, c: CopyId) -> Option<u32>;
    /// A card's or minion's in play (`Ctx::card`, `Ctx::minion`; never an
    /// uncontrolled vampire's): as `copy`, or numbered fresh for the
    /// telling (`Telling`).
    fn public(&self, c: CopyId) -> Option<u32> {
        self.copy(c)
    }
}

/// Viewer copy namer for event-told options: numbers newly seen cards or
/// minions on demand (`Numbering::name`), never uncontrolled slots.
pub struct Telling<'a> {
    pub numbering: std::cell::RefCell<&'a mut crate::numbering::Numbering>,
    pub decks: &'a crate::numbering::Decks,
    pub e: &'a Engine,
}

impl Names for Telling<'_> {
    fn copy(&self, c: CopyId) -> Option<u32> {
        self.numbering.borrow().get(c).map(|(w, _)| w)
    }

    fn public(&self, c: CopyId) -> Option<u32> {
        self.copy(c).or_else(|| {
            let st = &self.e.state;
            let (id, crypt) = match st.cards.iter().find(|k| *k.copy == c) {
                Some(k) => (LIBRARY[k.card as usize].id, false),
                None => {
                    let i = (0..st.minions.len()).find(|&i| minion_copy(st, i) == c)?;
                    let (card, crypt) = crate::view::minion_face(&st.minions[i]);
                    let id = match crypt {
                        true => CRYPT[card as usize].id,
                        false => LIBRARY[card as usize].id,
                    };
                    (id, crypt)
                }
            };
            let mut n = self.numbering.borrow_mut();
            n.name(self.decks, c, id, crypt).map(|(w, _)| w)
        })
    }
}

/// The engine's own numbers (records).
pub struct EngineNames;

impl Names for EngineNames {
    fn copy(&self, c: CopyId) -> Option<u32> {
        (c != CopyId::NONE).then_some(c.0 as u32)
    }
}

impl Names for crate::numbering::Numbering {
    fn copy(&self, c: CopyId) -> Option<u32> {
        self.get(c).map(|(w, _)| w)
    }
}

/// Copies not named (out of the namer's sight): a sentinel, never a
/// number given.
const UNSEEN: u32 = u32::MAX;

struct Ctx<'a, N: Names> {
    e: &'a Engine,
    seat: SeatId,
    names: &'a N,
}

impl<N: Names> Ctx<'_, N> {
    fn minion(&self, m: MinionId) -> u32 {
        self.names
            .public(minion_copy(&self.e.state, m.index()))
            .unwrap_or(UNSEEN)
    }

    fn card(&self, c: CardId) -> u32 {
        self.names
            .public(*self.e.state.cards[c.index()].copy)
            .unwrap_or(UNSEEN)
    }

    /// Card in play (`id` + copy); effect-only ash-heap cards omit `copy`
    /// to match the view marker.
    fn in_play(&self, c: CardId) -> CardRef {
        let k = &self.e.state.cards[c.index()];
        CardRef {
            id: Some(LIBRARY[k.card as usize].id),
            copy: (!k.effect_only).then(|| self.card(c)),
            from: None,
        }
    }

    /// Seat whose uncontrolled region a slot index names: from the active
    /// interrupt, `PlayTerms` (`PreySlot` or chosen `ash`), or `self.seat`.
    fn region(&self) -> SeatId {
        match self.e.interrupt() {
            Some(
                Interrupt::NameUncontrolled { seat, .. }
                | Interrupt::UncontrolledBlood { seat, .. },
            ) => seat,
            Some(
                Interrupt::PreySlotToPool { of, .. }
                | Interrupt::NameSlotPair { of, from: None, .. }
                | Interrupt::StealFromSlot { of, slot: None, .. }
                | Interrupt::LookPreySlot { of, .. },
            ) => of,
            // Chosen seat for `UncontrolledSourceAny` is in `PlayTerms::ash`.
            _ => {
                let terms = |p: &zvtes::cards::PlayCtx| {
                    zvtes::cards::lookup(p.card).and_then(|d| d.modes[p.mode as usize].terms)
                };
                match self.e.play_terms() {
                    Some(p) if terms(p) == Some(zvtes::cards::Terms::PreySlot) => {
                        self.e.state.prey(p.seat)
                    }
                    Some(p) if terms(p) == Some(zvtes::cards::Terms::UncontrolledSourceAny) => {
                        p.ash.map_or(self.seat, |(s, _)| s)
                    }
                    _ => self.seat,
                }
            }
        }
    }

    /// An uncontrolled vampire: its card and copy to a viewer who has seen
    /// it (face down to the others).
    fn slot(&self, i: u8) -> CardRef {
        let region = &self.e.state.seats[self.region().index()].uncontrolled;
        let u: &UncontrolledSlot = &region[i as usize];
        let copy = self.names.copy(*u.copy);
        CardRef {
            id: copy.map(|_| slot_id(self.e, u)),
            copy,
            from: None,
        }
    }

    /// An uncontrolled vampire by its place.
    fn slot_ref(&self, i: u8) -> SlotRef {
        SlotRef {
            seat: self.region().0,
            slot: i,
        }
    }

    fn target(&self, t: T) -> Option<Target> {
        Some(match t {
            T::None => return None,
            T::Seat(s) => Target::Seat { seat: s.0 },
            T::Minion(m) => Target::Card {
                copy: self.minion(m),
            },
            T::Card(c) => Target::Card { copy: self.card(c) },
            // Its place told apart (`key`'s `slot`).
            T::Uncontrolled(i) => Target::Card {
                copy: self.slot(i).copy?,
            },
        })
    }

    /// Card in the deciding seat's virtual hand (`id` plus its source card
    /// or minion when played from storage).
    fn hand(&self, i: u8) -> CardRef {
        let (c, stored) = self.e.virtual_hand(self.seat)[i as usize];
        CardRef {
            id: Some(LIBRARY[c as usize].id),
            copy: None,
            // In-play card or minion store; ash heap and library use `zone`.
            from: stored.and_then(|s| match zvtes::state::minion_store_of(s) {
                Some(m) => Some(self.minion(m)),
                None => (!zvtes::state::virtual_source(s)).then(|| self.card(s)),
            }),
        }
    }
}

/// A vampire's card in a slot, and whether a crypt card: its crypt card,
/// or a banished created vampire's library card (`HIDDEN`, not found).
pub(crate) fn slot_face(e: &Engine, u: &UncontrolledSlot) -> (u16, bool) {
    if u.card != CREATED {
        return (u.card, true);
    }
    let card = u
        .banished
        .as_ref()
        .and_then(|b| match e.state.minions[b.minion.index()].kind {
            MinionKind::Created { card, .. } => Some(card),
            _ => None,
        });
    (card.unwrap_or(zvtes::state::HIDDEN), false)
}

/// A slot's card, by KRCG id (0: not found).
pub(crate) fn slot_id(e: &Engine, u: &UncontrolledSlot) -> u32 {
    match slot_face(e, u) {
        (zvtes::state::HIDDEN, _) => 0,
        (c, true) => CRYPT[c as usize].id,
        (c, false) => LIBRARY[c as usize].id,
    }
}

fn library(c: u16) -> CardRef {
    CardRef {
        id: Some(LIBRARY[c as usize].id),
        copy: None,
        from: None,
    }
}

/// Where the card a `Choice::FindCard` of `req` names is: the seat whose
/// library, hand, ash heap or research area it is taken from. None for a card
/// named without taking it (Master: Discipline) or one stored on a card.
fn found_in(e: &Engine, req: &DecisionRequest) -> Option<ZoneRef> {
    use zvtes::cards::Terms;
    use zvtes::decision::WindowLabel as W;
    let at = |seat: SeatId, zone| Some(ZoneRef { seat: seat.0, zone });
    if req.window == W::LibrarySearch {
        return at(req.seat, Zone::Library);
    }
    if let Some(intr) = e.interrupt() {
        return match intr {
            Interrupt::Reorder { seat, .. }
            | Interrupt::LibraryToHand { seat, .. }
            | Interrupt::StoreSearch { seat, .. }
            | Interrupt::LookedToHand { seat, .. }
            | Interrupt::BurnFromLibraryTop { of: seat, .. } => at(seat, Zone::Library),
            Interrupt::DiscardFromHandOf { of: Some(seat), .. }
            | Interrupt::PutFoundOn { seat, .. }
            | Interrupt::StoreOwnHand { seat, .. }
            | Interrupt::StoreUpTo {
                seat,
                from_ash: false,
                ..
            } => at(seat, Zone::Hand),
            Interrupt::RemoveFromAsh { of: seat, .. }
            | Interrupt::AshurPicks { seat, .. }
            | Interrupt::AshToLibraryTop { seat, .. }
            | Interrupt::RetakeFromAsh { seat, .. }
            | Interrupt::ReplaceFromAsh { seat, .. }
            | Interrupt::NameAshEquipment {
                from: Some(seat), ..
            }
            | Interrupt::AllyFromAsh { seat, .. }
            | Interrupt::MayPutDiscardedOnActor { from: seat, .. }
            | Interrupt::StoreOwnAsh { seat, .. }
            | Interrupt::StoreUpTo {
                seat,
                from_ash: true,
                ..
            }
            | Interrupt::NameOwnAshCard { seat, .. }
            | Interrupt::NameAshRetainer { seat, .. }
            | Interrupt::NameAshPair { of: seat, .. }
            | Interrupt::NameTargetAshCard { of: seat, .. }
            | Interrupt::StoreFromAshOf { from: seat, .. }
            | Interrupt::PlayedCardToHand { seat, .. }
            | Interrupt::ExchangeLooked { of: seat, .. }
            | Interrupt::RemoveClanVampireOrBurn { seat, .. } => at(seat, Zone::AshHeap),
            Interrupt::StorePreyAsh { seat, .. } => at(e.state.prey(seat), Zone::AshHeap),
            // Any Methuselah's ash heap chosen first.
            Interrupt::NameAnyAshMinion { from: Some(t), .. } => at(t, Zone::AshHeap),
            Interrupt::SwapEquipFromPrey { seat, .. } => at(e.state.prey(seat), Zone::Hand),
            Interrupt::ReplaceFromResearch { seat, .. } => at(seat, Zone::Research),
            Interrupt::ExchangeAnarch { .. }
            | Interrupt::EntryRemoveOrBurn { .. }
            | Interrupt::EntryRemoveForLife { .. } => at(req.seat, Zone::AshHeap),
            // Handled by `W::LibrarySearch` above, stored on a card, named
            // without taking, or offers no `FindCard`.
            Interrupt::MoveCardToTitled { .. }
            | Interrupt::SearchEquipFor { .. }
            | Interrupt::HandCardAway { .. }
            | Interrupt::SearchOnto { .. }
            | Interrupt::MayFailAction { .. }
            | Interrupt::MayLockToFight { .. }
            | Interrupt::MayReturnDiscards { .. }
            | Interrupt::MayBurnForBlock { .. }
            | Interrupt::MayBottomLooked { .. }
            | Interrupt::MayMoveBlood { .. }
            | Interrupt::MayUnlock { .. }
            | Interrupt::CutLibrary { .. }
            | Interrupt::DualFormKept { .. }
            | Interrupt::ReductionAtResolution { .. }
            | Interrupt::GiveCardTo { .. }
            | Interrupt::BurnOrder { .. }
            | Interrupt::ShortfallPicks { .. }
            | Interrupt::MayPreventForBlood { .. }
            | Interrupt::MoveCardToOldest { .. }
            | Interrupt::PutInPlaySearch { .. }
            | Interrupt::SecretNumber { .. }
            | Interrupt::MoveOffBurnedBearer { .. }
            | Interrupt::GiveBlood { .. }
            | Interrupt::DiablerieEquipment { .. }
            | Interrupt::MoveBetween { .. }
            | Interrupt::PayOrBurn { .. }
            | Interrupt::LockOrDiscard { .. }
            | Interrupt::StoredToLibraryTop { .. }
            | Interrupt::BloodOrCamarilla { .. }
            | Interrupt::BloodOrBurned { .. }
            | Interrupt::Replacement { .. }
            | Interrupt::DrawUp { .. }
            | Interrupt::DrawRise { .. }
            | Interrupt::Draws { .. }
            | Interrupt::Bottom { .. }
            | Interrupt::EntryBurn { .. }
            | Interrupt::BurnOverCapacity { .. }
            | Interrupt::BlockToll { .. }
            | Interrupt::CancelAttempt { .. }
            | Interrupt::MarginPool { .. }
            | Interrupt::MarginBlood { .. }
            | Interrupt::MinionOf { .. }
            | Interrupt::CorruptionOwner { .. }
            | Interrupt::AvoidDamage { .. }
            | Interrupt::DiscardFromHandOf { of: None, .. }
            | Interrupt::DiscardChosen { .. }
            | Interrupt::DisciplineSearch { .. }
            | Interrupt::MayDrawExtra { .. }
            | Interrupt::PlacedDiscipline { .. }
            | Interrupt::PursuitDraw { .. }
            | Interrupt::PursuitDiscard { .. }
            | Interrupt::PurgePick { .. }
            | Interrupt::MoveBloodUpTo { .. }
            | Interrupt::StealUpTo { .. }
            | Interrupt::AvengeImbued { .. }
            | Interrupt::NameConviction { .. }
            | Interrupt::PowerSearch { .. }
            | Interrupt::MayCancelCombat { .. }
            | Interrupt::RetainerDamageOrder { .. }
            | Interrupt::BurnConvictions { .. }
            | Interrupt::XConvictions { .. }
            | Interrupt::GainConviction { .. }
            | Interrupt::AllySearch { .. }
            | Interrupt::RemoveUncontrolled { .. }
            | Interrupt::MayReadyChosen { .. }
            | Interrupt::ChooseUncontrolledForCard { .. }
            | Interrupt::ChooseForCard { .. }
            | Interrupt::PoolForCard { .. }
            | Interrupt::LockForPool { .. }
            | Interrupt::StealForCorruption { .. }
            | Interrupt::MakeAnarch { .. }
            | Interrupt::MayNewCombat { .. }
            | Interrupt::ChooseCardCircle { .. }
            | Interrupt::AwardTrophy { .. }
            | Interrupt::TakeChosen { .. }
            | Interrupt::MoveClot { .. }
            | Interrupt::ClotFate { .. }
            | Interrupt::GainVictimDiscipline { .. }
            | Interrupt::BurnOrFail { .. }
            | Interrupt::BurnBloodToAnarch { .. }
            | Interrupt::BecomesAnarch { .. }
            | Interrupt::AnarchConvert { .. }
            | Interrupt::UncontrolledBlood { .. }
            | Interrupt::PoolOrVampire { .. }
            | Interrupt::ResearchSearch { .. }
            | Interrupt::PoolOrNoTransfers { .. }
            | Interrupt::BloodOrPool { .. }
            | Interrupt::LockOrPay { .. }
            | Interrupt::CryptSearch { .. }
            | Interrupt::CryptTopPick { .. }
            | Interrupt::PreySlotToPool { .. }
            | Interrupt::DistributeFrom { .. }
            | Interrupt::CircleBlood { .. }
            | Interrupt::PoolToVampires { .. }
            | Interrupt::BaseSearch { .. }
            | Interrupt::ChooseCircle { .. }
            | Interrupt::MayRecycleCanceled { .. }
            | Interrupt::NameUncontrolled { .. }
            | Interrupt::NameSlotPair { .. }
            | Interrupt::BeastDisciplines { .. }
            | Interrupt::NameAshVampire { .. }
            | Interrupt::MayCancelHuntingGround { .. }
            | Interrupt::MayTakeTitle { .. }
            | Interrupt::MastersFromHand { .. }
            | Interrupt::MayPutOn { .. }
            | Interrupt::MayAddCounter { .. }
            | Interrupt::MayStoreAim { .. }
            | Interrupt::MayBottomTop { .. }
            | Interrupt::MayTorture { .. }
            | Interrupt::MayBurnLookedMaster { .. }
            | Interrupt::MayLockCardForBlock { .. }
            | Interrupt::BloodToCardUpTo { .. }
            | Interrupt::BloodForVotes { .. }
            | Interrupt::FavorAuction { .. }
            | Interrupt::StealFromSlot { .. }
            | Interrupt::CryptToReady { .. }
            | Interrupt::MayLockForBlood { .. }
            | Interrupt::MayGainPoolForCard { .. }
            | Interrupt::MayGainPool { .. }
            | Interrupt::SecondCopyOnto { .. }
            | Interrupt::ReturnBeforeBurn { .. }
            | Interrupt::RedirectFirst { .. }
            | Interrupt::DrainBeforeSteals { .. }
            | Interrupt::MayBurnEdgeForPool { .. }
            | Interrupt::NameAnyAshMinion { from: None, .. }
            | Interrupt::BurnCopiesPick { .. }
            | Interrupt::KeepSpentBlood { .. }
            | Interrupt::BurnReplacement { .. }
            | Interrupt::RepresentPicks { .. }
            | Interrupt::MayBurnBloodToBurnPool { .. }
            | Interrupt::ReadyTitledLeft { .. }
            | Interrupt::NameMasterDiscipline { .. }
            | Interrupt::NameAshEquipment { from: None, .. }
            | Interrupt::BuyTitle { .. }
            | Interrupt::MayGainHandSize { .. }
            | Interrupt::MoveForBlood { .. }
            | Interrupt::Redraw { .. }
            | Interrupt::DrawUpTo { .. }
            | Interrupt::BindLocation { .. }
            | Interrupt::MayMillCopy { .. }
            | Interrupt::MaySkipTurn { .. }
            | Interrupt::MayTakeEdge { .. }
            | Interrupt::TorporMassacre { .. }
            | Interrupt::TakeCountersUpTo { .. }
            | Interrupt::GuessNumber { .. }
            | Interrupt::Bid { .. }
            | Interrupt::ActionX { .. }
            | Interrupt::NamedX { .. }
            | Interrupt::MayBurnAllyForLocation { .. }
            | Interrupt::MaySaveEmptyLocation { .. }
            | Interrupt::CounterDestination { .. }
            | Interrupt::MayBurnInsteadOfUnlock { .. }
            | Interrupt::MayBurnWeapon { .. }
            | Interrupt::MaySetNextRange { .. }
            | Interrupt::BlockWouldSucceed { .. }
            | Interrupt::MayGainBlood { .. }
            | Interrupt::PoolOrMinionBurned { .. }
            | Interrupt::MayLockToDiscardLooked { .. }
            | Interrupt::BloodOrNoStrike { .. }
            | Interrupt::NameActionDiscipline { .. }
            | Interrupt::NamedOntoOrDamage { .. }
            | Interrupt::DamageVoterForBlood { .. }
            | Interrupt::MayDiscardForBlock { .. }
            | Interrupt::MayTakeAggravatedAsNormal { .. }
            | Interrupt::MayPreventOutOfCombat { .. }
            | Interrupt::RetainerBurnsWeaponOrDamage { .. }
            | Interrupt::MayBurnBloodToPeek { .. }
            | Interrupt::CombatStandIn { .. }
            | Interrupt::BurnBloodUpTo { .. }
            | Interrupt::RetainerSearch { .. }
            | Interrupt::ContestPayment { .. }
            | Interrupt::ExtraHires { .. }
            | Interrupt::MayJoinSect { .. }
            | Interrupt::BurnLocationsForPool { .. }
            | Interrupt::PlacedClan { .. }
            | Interrupt::MayMoveEdgePool { .. }
            | Interrupt::FoundVersion { .. }
            | Interrupt::MayHuntBloodToPool { .. }
            | Interrupt::MayDiscardToKeep { .. }
            | Interrupt::BoonAuction { .. }
            | Interrupt::HideOneCard { .. }
            | Interrupt::LookPreySlot { .. }
            | Interrupt::MayLockForDisciplineSearch { .. }
            | Interrupt::CoercedSide { .. }
            | Interrupt::PreyReplacement { .. }
            | Interrupt::EquipFromHandOnEntry { .. }
            | Interrupt::NameClan { .. }
            | Interrupt::TimeAuction { .. } => None,
        };
    }
    // Exchange action: deciding seat's ash heap.
    if req.window == W::ActionExchange {
        return at(req.seat, Zone::AshHeap);
    }
    // Referendum choosing ash heap cards: caller's ash heap.
    let ash_named = |r: &&zvtes::referendum::ReferendumCtx| {
        matches!(
            r.current_term(),
            Some(zvtes::cards::Term::ChooseAshCards { .. })
        )
    };
    if let Some(r) = e.referendum().filter(ash_named) {
        return at(r.caller, Zone::AshHeap);
    }
    if let Some(p) = e.play_terms() {
        let terms = zvtes::cards::lookup(p.card).and_then(|d| d.modes[p.mode as usize].terms);
        return match terms? {
            // Hand cards chosen for terms: player's hand.
            Terms::XHandCards(_) => at(p.seat, Zone::Hand),
            // Named without taking from a zone.
            Terms::AnyCardName | Terms::NameInPlayOrAsh => None,
            Terms::PreyAshCard => at(e.state.prey(p.seat), Zone::AshHeap),
            Terms::HoldCardOfTarget => match p.target {
                T::Seat(t) => at(t, Zone::AshHeap),
                _ => None,
            },
            Terms::AnyAshAlly
            | Terms::AnyAshBurnedAlly
            | Terms::AnyAshPick(_)
            | Terms::AnyAshUniqueVampireWithBlood
            | Terms::OthersAshReferendum => p.ash.and_then(|(s, _)| at(s, Zone::AshHeap)),
            Terms::AshCards(_)
            | Terms::OwnAshMinionCardBurnedSinceLastTurn
            | Terms::XOwnAshCards(_) => at(p.seat, Zone::AshHeap),
            // Does not offer `FindCard` in `PlayTerms`.
            Terms::BloodRange { .. }
            | Terms::UpToTargetBlood
            | Terms::XBlood
            | Terms::XBloodIn { .. }
            | Terms::XConvictions
            | Terms::XUnlockedHeld(_)
            | Terms::XHeldForTarget(_)
            | Terms::UpToMargin(_)
            | Terms::CopiesControlled
            | Terms::OwnReadyUnlockedOfClan(_)
            | Terms::BurnNamedInPlay(_)
            | Terms::Discard { .. }
            | Terms::DiscardAny { .. }
            | Terms::Count { .. }
            | Terms::LifeFromTarget
            | Terms::AshCard
            | Terms::CombatPlayedAshCard
            | Terms::PreyAshPair
            | Terms::VampireToHoldTarget { .. }
            | Terms::XPool
            | Terms::XCounters
            | Terms::EmployFromHand(_)
            | Terms::EmployFromHandIgnoring(_)
            | Terms::RecruitOrEmployFromHand
            | Terms::DirectedHandCard
            | Terms::EquipFromHand { .. }
            | Terms::StrikeFromHand(_)
            | Terms::TauntPair
            | Terms::OptionalSecondTarget { .. }
            | Terms::OwnOfClan { .. }
            | Terms::OwnAllyOfSubtype(_)
            | Terms::XAnimalsInHand
            | Terms::AnyBlackHandVampire
            | Terms::CirclePicks(_)
            | Terms::OwnOtherMinionsUpTo(_)
            | Terms::SuperiorDiscipline
            | Terms::ActorSuperiorDiscipline
            | Terms::AnyDiscipline
            | Terms::InferiorDiscipline
            | Terms::ActorGain
            | Terms::HandCards(_)
            | Terms::BoonPool
            | Terms::TargetCapacity
            | Terms::OwnAshVampire
            | Terms::OwnAshBurnedVampire { .. }
            | Terms::OwnUncontrolled(_)
            | Terms::CommandPicks
            | Terms::NamePlayedThisCombat
            | Terms::DiscardSameName(_)
            | Terms::ActingHandCard(_)
            | Terms::NamedReferendum
            | Terms::XMinionPicks { .. }
            | Terms::ChooseYoungerClan
            | Terms::XPointsAmongMinions { .. }
            | Terms::RemoveFromAnyAsh { .. }
            | Terms::Discipline
            | Terms::OtherOwnReadySuperiorDiscipline
            | Terms::SecondTarget { .. }
            | Terms::AnyVampireOfClan(_)
            | Terms::OwnContestedVampire
            | Terms::OwnContestedCard
            | Terms::CardDestination(_)
            | Terms::XHandCardsUpTo(_)
            | Terms::RemoveFromPreyAsh { .. }
            | Terms::Clan
            | Terms::MinionPicks { .. }
            | Terms::UncontrolledSourceAny
            | Terms::PreySlot
            | Terms::XBloodToOneAboveIntercept
            | Terms::ActionCombatPlayedAshCard
            | Terms::XPoolUpTo(_)
            | Terms::XCountersAboveTargetCapacity
            | Terms::XBloodWithinHand => None,
        };
    }
    match e.ability_terms()?.1.terms? {
        Terms::AshCard | Terms::CombatPlayedAshCard | Terms::ActionCombatPlayedAshCard => {
            at(req.seat, Zone::AshHeap)
        }
        // Ability terms targeting a chosen or prey's ash heap.
        Terms::RemoveFromAnyAsh { .. } | Terms::RemoveFromPreyAsh { .. } => {
            at(e.ability_terms_heap()?, Zone::AshHeap)
        }
        Terms::DirectedHandCard => at(e.action()?.directed_seat(&e.state)?, Zone::Hand),
        Terms::ActingHandCard(_) => at(e.action()?.seat, Zone::Hand),
        // Does not offer `FindCard` in `AbilityTerms`.
        Terms::BloodRange { .. }
        | Terms::UpToTargetBlood
        | Terms::XBlood
        | Terms::XBloodIn { .. }
        | Terms::XConvictions
        | Terms::XUnlockedHeld(_)
        | Terms::XHeldForTarget(_)
        | Terms::UpToMargin(_)
        | Terms::CopiesControlled
        | Terms::OwnReadyUnlockedOfClan(_)
        | Terms::BurnNamedInPlay(_)
        | Terms::Discard { .. }
        | Terms::DiscardAny { .. }
        | Terms::Count { .. }
        | Terms::LifeFromTarget
        | Terms::PreyAshPair
        | Terms::PreyAshCard
        | Terms::VampireToHoldTarget { .. }
        | Terms::XPool
        | Terms::XCounters
        | Terms::AnyAshAlly
        | Terms::AnyAshBurnedAlly
        | Terms::EmployFromHand(_)
        | Terms::EmployFromHandIgnoring(_)
        | Terms::RecruitOrEmployFromHand
        | Terms::EquipFromHand { .. }
        | Terms::StrikeFromHand(_)
        | Terms::TauntPair
        | Terms::OptionalSecondTarget { .. }
        | Terms::OwnOfClan { .. }
        | Terms::OwnAllyOfSubtype(_)
        | Terms::XAnimalsInHand
        | Terms::AnyBlackHandVampire
        | Terms::CirclePicks(_)
        | Terms::OwnOtherMinionsUpTo(_)
        | Terms::SuperiorDiscipline
        | Terms::ActorSuperiorDiscipline
        | Terms::AnyDiscipline
        | Terms::InferiorDiscipline
        | Terms::ActorGain
        | Terms::HandCards(_)
        | Terms::BoonPool
        | Terms::TargetCapacity
        | Terms::OwnAshVampire
        | Terms::OwnAshBurnedVampire { .. }
        | Terms::OwnUncontrolled(_)
        | Terms::AshCards(_)
        | Terms::CommandPicks
        | Terms::HoldCardOfTarget
        | Terms::NamePlayedThisCombat
        | Terms::DiscardSameName(_)
        | Terms::NamedReferendum
        | Terms::AnyCardName
        | Terms::XMinionPicks { .. }
        | Terms::ChooseYoungerClan
        | Terms::OwnAshMinionCardBurnedSinceLastTurn
        | Terms::NameInPlayOrAsh
        | Terms::AnyAshUniqueVampireWithBlood
        | Terms::XPointsAmongMinions { .. }
        | Terms::Discipline
        | Terms::OtherOwnReadySuperiorDiscipline
        | Terms::SecondTarget { .. }
        | Terms::AnyVampireOfClan(_)
        | Terms::AnyAshPick(_)
        | Terms::OwnContestedVampire
        | Terms::OwnContestedCard
        | Terms::CardDestination(_)
        | Terms::XHandCardsUpTo(_)
        | Terms::XOwnAshCards(_)
        | Terms::XHandCards(_)
        | Terms::Clan
        | Terms::MinionPicks { .. }
        | Terms::OthersAshReferendum
        | Terms::UncontrolledSourceAny
        | Terms::PreySlot
        | Terms::XBloodToOneAboveIntercept
        | Terms::XPoolUpTo(_)
        | Terms::XCountersAboveTargetCapacity
        | Terms::XBloodWithinHand => None,
    }
}

/// True when `PlayTerms` asks to name any library card (`name_card`
/// option, docs/protocol.md §7), after any pre-name payment/titling
/// terms.
pub fn names_any_card(e: &Engine) -> bool {
    e.play_terms().is_some_and(|p| {
        !p.paying
            && !p.titling
            && p.meeting.is_none()
            && zvtes::cards::lookup(p.card).and_then(|d| d.modes[p.mode as usize].terms)
                == Some(zvtes::cards::Terms::AnyCardName)
    })
}

/// The option of a `names_any_card` decision naming the library card
/// `id` (a KRCG id).
pub fn naming(req: &DecisionRequest, id: zvtes_api::ids::KrcgId) -> Option<usize> {
    req.options
        .iter()
        .position(|c| matches!(*c, Choice::FindCard(l) if LIBRARY[l as usize].id == id))
}

/// Copies of `card` in the searched pool represented by a deduplicated
/// `Choice::FindCard`, when greater than 1.
pub fn option_count(e: &Engine, req: &DecisionRequest, choice: &Choice) -> Option<u8> {
    let Choice::FindCard(card) = *choice else {
        return None;
    };
    if names_any_card(e) || names_only(e) {
        return None;
    }
    let count_in = |cards: &[u16]| cards.iter().filter(|&&c| c == card).count();
    let n = match e.interrupt() {
        Some(Interrupt::Reorder {
            seat,
            total,
            placed,
        }) => {
            let lib = &e.state.seats[seat.index()].library;
            let len = lib.len();
            count_in(&lib[len - total as usize..len - placed as usize])
        }
        Some(Interrupt::LookedToHand { seat, n, .. }) => e.state.seats[seat.index()]
            .library
            .iter()
            .rev()
            .take(n as usize)
            .filter(|&&c| c == card)
            .count(),
        Some(Interrupt::BurnFromLibraryTop { of, n, .. }) => e.state.seats[of.index()]
            .library
            .iter()
            .rev()
            .take(n as usize)
            .filter(|&&c| c == card)
            .count(),
        Some(Interrupt::NameOwnAshCard {
            seat, upto: true, ..
        }) => {
            let have = count_in(&e.state.seats[seat.index()].ash);
            let named = e
                .action()
                .map_or(0, |a| a.ash_names.iter().filter(|&&x| x == card).count());
            have.saturating_sub(named)
        }
        _ => match found_in(e, req) {
            Some(ZoneRef {
                seat,
                zone: Zone::Library,
            }) => count_in(&e.state.seats[seat as usize].library),
            Some(ZoneRef {
                seat,
                zone: Zone::Hand,
            }) => count_in(&e.state.seats[seat as usize].hand),
            Some(ZoneRef {
                seat,
                zone: Zone::AshHeap,
            }) => count_in(&e.state.seats[seat as usize].ash),
            Some(ZoneRef {
                seat,
                zone: Zone::Research,
            }) => count_in(&e.state.seats[seat as usize].research),
            _ => 0,
        },
    };
    (n > 1).then(|| n.min(u8::MAX as usize) as u8)
}

/// True when `PlayTerms` names a library or crypt card without taking it.
fn names_only(e: &Engine) -> bool {
    use zvtes::cards::Terms;
    e.play_terms().is_some_and(|p| {
        matches!(
            zvtes::cards::lookup(p.card).and_then(|d| d.modes[p.mode as usize].terms),
            Some(Terms::AnyCardName | Terms::NameInPlayOrAsh)
        )
    })
}

/// Curated effects of `choice` (docs/protocol.md §7): maps plays,
/// abilities, terms, and interrupts, tagging maneuvers with the away
/// range.
pub fn effects(
    e: &Engine,
    req: &DecisionRequest,
    choice: &Choice,
    names: &impl Names,
) -> Vec<Effect> {
    let mut out = effects_of(e, req, choice, names);
    // A maneuver moves away from the range standing.
    if let Some(c) = e.combat() {
        crate::effects::maneuver_to(&mut out, crate::effects::away(c.range));
    }
    out
}

fn effects_of(
    e: &Engine,
    req: &DecisionRequest,
    choice: &Choice,
    names: &impl Names,
) -> Vec<Effect> {
    let x = Ctx {
        e,
        seat: req.seat,
        names,
    };
    let st = &e.state;
    match *choice {
        Choice::Play {
            card,
            mode,
            actor,
            target,
        } => {
            let played = e.virtual_hand(req.seat)[card as usize].0;
            let Some(m) = zvtes::cards::lookup(played).and_then(|d| d.modes.get(mode as usize))
            else {
                return Vec::new();
            };
            let whom = Whom {
                target: x.target(target).and_then(|t| match t {
                    Target::Card { copy } => Some(copy),
                    Target::Seat { .. } => None,
                }),
                actor: actor.map(|a| x.minion(a)),
                id: Some(LIBRARY[played as usize].id),
                ..Whom::default()
            };
            let mut out = mode_effects(m, whom);
            out.extend(second_chosen(m));
            out
        }
        // Second vampire chosen for `PlayTerms`.
        Choice::ChooseMinion(_) if req.window == zvtes::decision::WindowLabel::PlayTerms => e
            .play_terms()
            .and_then(|p| zvtes::cards::lookup(p.card)?.modes.get(p.mode as usize))
            .and_then(second_chosen)
            .map(|r| Effect {
                on: Some(On::Chosen),
                ..r
            })
            .into_iter()
            .chain(cost_payer(e, req))
            .collect(),
        Choice::UseAbility {
            source,
            ability,
            actor,
            target,
        } => {
            let (abilities, host, card) = match source {
                AbilitySource::Card(c) => {
                    let k = &st.cards[c.index()];
                    let abilities = zvtes::cards::lookup(k.card).map_or(&[][..], |d| d.abilities);
                    // Effect-only ash-heap cards have no in-play copy.
                    let card = (!k.effect_only).then(|| x.card(c));
                    (abilities, k.host.map(|m| x.minion(m)), card)
                }
                AbilitySource::Vampire(m) => {
                    let v = &st.minions[m.index()];
                    let abilities = zvtes::cards::vampire_of(v).map_or(&[][..], |d| d.abilities);
                    (abilities, Some(x.minion(m)), None)
                }
            };
            let Some(a) = abilities.get(ability as usize) else {
                return Vec::new();
            };
            let whom = Whom {
                target: x.target(target).and_then(|t| match t {
                    Target::Card { copy } => Some(copy),
                    Target::Seat { .. } => None,
                }),
                host,
                actor: actor.map(|a| x.minion(a)),
                card,
                id: None,
            };
            mode_effects(a, whom)
        }
        Choice::SetX(n) => amount(&x, req, n),
        Choice::UseManeuver => vec![Effect::new(EffectKind::Maneuver)],
        Choice::GainStrength => e
            .combat()
            .and_then(|c| {
                let i = c.side_of(req.seat)?;
                let n = c.sides[i].strength_option;
                (n > 0).then(|| Effect {
                    n: Some(n as i32),
                    on: Some(On::Actor),
                    copy: Some(x.minion(c.sides[i].minion)),
                    ..Effect::new(EffectKind::Strength)
                })
            })
            .into_iter()
            .collect(),
        // Card picked from hand placed on the source instead of discarded.
        Choice::Discard(_)
            if e.ability_terms().is_some_and(|(_, m, _)| {
                m.effects
                    .contains(&zvtes::cards::Effect::StorePickedFromHand)
            }) =>
        {
            let c = e.ability_terms().expect("ability terms").0.card();
            vec![Effect {
                on: Some(On::Card),
                copy: x.in_play(c).copy,
                card: Some(LIBRARY[st.cards[c.index()].card as usize].id),
                to: Some(Zone::InPlay),
                detail: Some("on_source".into()),
                ..Effect::new(EffectKind::Move)
            }]
        }
        // Card picked from hand swapped with a card stored on the source.
        Choice::Discard(_)
            if e.ability_terms().is_some_and(|(_, m, _)| {
                m.effects
                    .contains(&zvtes::cards::Effect::SwapPickedWithStored)
            }) =>
        {
            let c = e.ability_terms().expect("ability terms").0.card();
            vec![Effect {
                on: Some(On::Card),
                copy: x.in_play(c).copy,
                card: Some(LIBRARY[st.cards[c.index()].card as usize].id),
                to: Some(Zone::Stored),
                detail: Some("swap_with_stored".into()),
                ..Effect::new(EffectKind::Move)
            }]
        }
        // Card picked from hand stored face down on the host.
        Choice::Discard(_)
            if e.ability_terms().is_some_and(|(_, m, _)| {
                m.effects.contains(&zvtes::cards::Effect::StorePickedOnHost)
            }) =>
        {
            match e.ability_terms().expect("ability terms").0 {
                zvtes::cards::AbilitySource::Vampire(m) => vec![Effect {
                    on: Some(On::Host),
                    copy: Some(x.minion(m)),
                    to: Some(Zone::Stored),
                    detail: Some("on_source".into()),
                    ..Effect::new(EffectKind::Move)
                }],
                _ => Vec::new(),
            }
        }
        // Round-granted strike from a card.
        Choice::RoundStrike { at: None } => match e.combat().map(|c| (c, c.step)) {
            Some((c, zvtes::combat::Step::ChooseStrike(i))) => c.sides[i]
                .round_strike
                .map(|k| Effect {
                    strike: Some(crate::view::strike(k, None)),
                    ..Effect::new(EffectKind::Strike)
                })
                .into_iter()
                .collect(),
            _ => Vec::new(),
        },
        // The votes a minion casts, with its prisci ballots (spec §3.7.6.1).
        Choice::CastVotes { minion, favor } => {
            let Some(r) = e.referendum() else {
                return Vec::new();
            };
            let mut out = vec![Effect {
                n: Some(r.votes_cast(st, minion, favor) as i32),
                favor: Some(favor),
                ..Effect::new(EffectKind::Votes)
            }];
            if let b @ 1.. = r.ballots_cast(st, minion, favor) {
                out.push(Effect {
                    n: Some(b as i32),
                    favor: Some(favor),
                    detail: Some("prisci_ballot".into()),
                    ..Effect::new(EffectKind::Votes)
                });
            }
            out
        }
        Choice::CastEdge { favor } => e
            .referendum()
            .map(|r| Effect {
                n: Some(r.edge_votes(st, req.seat) as i32),
                favor: Some(favor),
                ..Effect::new(EffectKind::Votes)
            })
            .into_iter()
            .collect(),
        Choice::CastGrantedVotes { favor } => e
            .referendum()
            .and_then(|r| e.granted_votes(r))
            .map(|(_, n, _)| Effect {
                n: Some(n as i32),
                favor: Some(favor),
                ..Effect::new(EffectKind::Votes)
            })
            .into_iter()
            .collect(),
        Choice::BurnForVote { favor, .. } => vec![Effect {
            n: Some(zvtes::referendum::ReferendumCtx::burn_card_votes(st, req.seat) as i32),
            favor: Some(favor),
            ..Effect::new(EffectKind::Votes)
        }],
        // Political card vote, or pooled vote-rate round.
        Choice::CastCardVote { favor } => match e.referendum().and_then(|r| r.pressure.as_ref()) {
            Some(p) => vec![
                Effect {
                    n: Some(-1),
                    cost: true,
                    ..Effect::new(EffectKind::Pool)
                },
                Effect {
                    n: Some(p.rate(req.seat) as i32),
                    favor: Some(favor),
                    ..Effect::new(EffectKind::Votes)
                },
            ],
            None => vec![Effect {
                n: Some(1),
                on: Some(On::Card),
                favor: Some(favor),
                ..Effect::new(EffectKind::Votes)
            }],
        },
        // Cost reduction via card counters or vampire ability.
        Choice::ResolveRider { .. } | Choice::ResolvePrinted { .. }
            if req.window == zvtes::decision::WindowLabel::PlayTerms
                && e.cost_terms().is_some() =>
        {
            match e.cost_term_offer(choice) {
                Some(zvtes::plays::CostTermOffer::Blood(n)) => vec![Effect {
                    n: Some(-(n as i32)),
                    detail: Some("blood".into()),
                    ..Effect::new(EffectKind::Cost)
                }],
                Some(zvtes::plays::CostTermOffer::Cost(n)) => vec![Effect {
                    n: Some(-(n as i32)),
                    ..Effect::new(EffectKind::Cost)
                }],
                Some(zvtes::plays::CostTermOffer::BuyMasterAction) => vec![
                    Effect {
                        n: Some(-1),
                        cost: true,
                        ..Effect::new(EffectKind::Pool)
                    },
                    Effect {
                        n: Some(1),
                        detail: Some("master_phase".into()),
                        ..Effect::new(EffectKind::Action)
                    },
                ],
                Some(zvtes::plays::CostTermOffer::LocationBlood { minion, pool }) => vec![
                    Effect {
                        n: Some(-pool),
                        copy: Some(x.minion(minion)),
                        cost: true,
                        ..Effect::new(EffectKind::Blood)
                    },
                    Effect {
                        n: Some(-pool),
                        ..Effect::new(EffectKind::Cost)
                    },
                ],
                None => vec![Effect::new(EffectKind::Cost)],
            }
        }
        // Discard-phase unlock grant (with or without blood cost).
        Choice::UnlockForBlood { minion }
            if req.window == zvtes::decision::WindowLabel::DiscardPhase =>
        {
            let copy = Some(x.minion(minion));
            let paid = st.minions[minion.index()]
                .discard_unlock
                .map_or(0, |(_, n, _)| n);
            let blood = (paid > 0).then(|| Effect {
                n: Some(-(paid as i32)),
                copy,
                cost: true,
                ..Effect::new(EffectKind::Blood)
            });
            blood
                .into_iter()
                .chain([Effect {
                    copy,
                    ..Effect::new(EffectKind::Unlock)
                }])
                .collect()
        }
        Choice::ContinueAction => e
            .action()
            .and_then(|a| {
                a.continuation
                    .map(|(blood, stealth)| (a.acting, blood, stealth))
            })
            .map(|(acting, blood, stealth)| {
                let mut out = Vec::new();
                if blood > 0 {
                    out.push(Effect {
                        n: Some(-(blood as i32)),
                        copy: Some(x.minion(acting)),
                        cost: true,
                        ..Effect::new(EffectKind::Blood)
                    });
                }
                if stealth > 0 {
                    out.push(Effect {
                        n: Some(stealth as i32),
                        ..Effect::new(EffectKind::Stealth)
                    });
                }
                out
            })
            .unwrap_or_default(),
        _ if req.window == zvtes::decision::WindowLabel::ReferendumTerms => {
            referendum_terms(&x, choice)
        }
        _ => match window_pass(&x, req, choice) {
            Some(f) => vec![f],
            None => e
                .interrupt()
                .map_or_else(Vec::new, |i| asked(&x, i, choice)),
        },
    }
}

/// Effects of `Choice::Pass`: ends a phase, declines block for good
/// (spec §3.3), or lets an own attempt stand (declines if short of
/// stealth, rules-qa 82.1).
fn window_pass(x: &Ctx<impl Names>, req: &DecisionRequest, choice: &Choice) -> Option<Effect> {
    use zvtes::actions::ActionState;
    use zvtes::decision::WindowLabel as W;
    if *choice != Choice::Pass {
        return None;
    }
    let ends = |phase: &str| Effect {
        detail: Some(phase.into()),
        ..Effect::new(EffectKind::EndPhase)
    };
    let declines = || Some("declines".to_string());
    match req.window {
        W::MasterPhase => Some(ends("master")),
        W::MinionPhase => Some(ends("minion")),
        W::InfluenceTransfers => Some(ends("influence")),
        W::DiscardPhase => Some(ends("discard")),
        W::ActionBlock if x.e.pass_declines_block(req.seat) => Some(Effect {
            detail: declines(),
            ..Effect::new(EffectKind::Block)
        }),
        W::ActionBlock => {
            let a = x.e.action()?;
            let ActionState::Attempt(m) = a.state else {
                return None;
            };
            let st = &x.e.state;
            (st.minions[m.index()].owner == req.seat).then(|| Effect {
                copy: Some(x.minion(m)),
                detail: (a.intercept_of(st, m) < a.stealth(st))
                    .then(declines)
                    .flatten(),
                ..Effect::new(EffectKind::Block)
            })
        }
        _ => None,
    }
}

/// What one allocated point does to a recipient (`Allocated.effects` and
/// `Allocation.recipients[].effects`, docs/protocol.md §6–7).
pub(crate) fn allocated_point_effects(e: &Engine, is_card: bool) -> Vec<Effect> {
    let Some(effect) = e.referendum().and_then(|r| r.def).map(|d| d.effect) else {
        return Vec::new();
    };
    allocated_point_effects_for_ref(effect, is_card)
}

/// Pure AST mapping of one allocated point's effect polarity/kind.
pub(crate) fn allocated_point_effects_for_ref(
    effect: zvtes::cards::RefEffect,
    is_card: bool,
) -> Vec<Effect> {
    use zvtes::cards::RefEffect as R;
    match effect {
        R::BurnAllocated
        | R::BurnAllocatedChosenGains(_)
        | R::BurnAllocatedChosenDiscardsUpTo(_) => {
            vec![Effect {
                n: Some(-1),
                ..Effect::new(EffectKind::Pool)
            }]
        }
        R::MoveAllocatedFromChosen => vec![Effect {
            n: Some(1),
            ..Effect::new(EffectKind::Pool)
        }],
        R::LockChosenBurnAllocated if is_card => vec![Effect {
            on: Some(On::Target),
            ..Effect::new(EffectKind::Burn)
        }],
        R::LockChosenBurnAllocated => vec![Effect {
            n: Some(-1),
            ..Effect::new(EffectKind::Pool)
        }],
        _ => Vec::new(),
    }
}

/// What the chosen `seats` or `cards` of a referendum get on passage
/// (`Terms.effects`, docs/protocol.md §6).
pub(crate) fn referendum_chosen_effects(e: &Engine) -> Vec<Effect> {
    let Some(r) = e.referendum() else {
        return Vec::new();
    };
    let Some(def) = r.def else {
        return Vec::new();
    };
    let alloc_sum: u8 = r.terms.alloc.iter().map(|&(_, pts)| pts).sum();
    referendum_chosen_effects_for_ref(def.effect, alloc_sum)
}

/// Pure AST mapping of what a referendum's chosen seats/cards get on passage.
pub(crate) fn referendum_chosen_effects_for_ref(
    effect: zvtes::cards::RefEffect,
    alloc_sum: u8,
) -> Vec<Effect> {
    use zvtes::cards::RefEffect as R;
    let chosen = |kind| Effect {
        on: Some(On::Chosen),
        ..Effect::new(kind)
    };
    let n = |n: i32, e: Effect| Effect { n: Some(n), ..e };
    match effect {
        R::BurnAllocatedChosenGains(g) => vec![n(g as i32, chosen(EffectKind::Pool))],
        R::MoveAllocatedFromChosen => vec![Effect {
            n: (alloc_sum > 0).then_some(-(alloc_sum as i32)),
            detail: Some("allocated".into()),
            ..chosen(EffectKind::Pool)
        }],
        R::BurnAllocatedChosenDiscardsUpTo(k) => vec![n(k as i32, chosen(EffectKind::Discard))],
        R::ChosenTakesChosenCard | R::ChosenVampireTakesChosenCard => {
            vec![chosen(EffectKind::Steal)]
        }
        R::BurnChosenCard | R::BurnChosenCardsControllersBurn(_) => {
            vec![chosen(EffectKind::Burn)]
        }
        R::BurnChosen { base, .. }
        | R::BurnChosenPlusIfBig { base, .. }
        | R::BurnChosenPlusIfTitled { base, .. }
        | R::ChosenBurnsPool(base)
        | R::ChosenBurnOthersGain(base)
        | R::ChosenBurnsPoolCardBurned(base) => vec![n(-(base as i32), chosen(EffectKind::Pool))],
        R::BurnEachPlusChosen { each, more } => {
            vec![n(
                -(i32::from(each) + i32::from(more)),
                chosen(EffectKind::Pool),
            )]
        }
        R::Banish => vec![Effect {
            to: Some(Zone::Removed),
            ..chosen(EffectKind::Move)
        }],
        R::Expel => vec![Effect {
            role: Some(Role::Expelled),
            ..chosen(EffectKind::Role)
        }],
        R::DamageChosen(d) => vec![n(d as i32, chosen(EffectKind::Damage))],
        R::ChosenDamagedByItsVotes => vec![Effect {
            detail: Some("by_votes".into()),
            ..chosen(EffectKind::Damage)
        }],
        R::LockChosenBurnAllocated | R::ChosenSeatLocksAllSkipUnlock | R::LockClanVampires => {
            vec![chosen(EffectKind::Lock)]
        }
        R::UnlockCallerAndChosen => vec![chosen(EffectKind::Unlock)],
        R::PutOnChosen { .. } => vec![Effect {
            to: Some(Zone::InPlay),
            ..chosen(EffectKind::Move)
        }],
        R::BurnChosenMinion | R::BloodHuntChosen | R::PoolOrBurnChosen { .. } => {
            vec![chosen(EffectKind::Burn)]
        }
        R::RemoveChosen => vec![Effect {
            to: Some(Zone::Removed),
            detail: Some("remove".into()),
            ..chosen(EffectKind::Move)
        }],
        R::ChosenGainBlood { n: k, .. } => vec![n(k as i32, chosen(EffectKind::Blood))],
        R::BloodToChosenEach => vec![n(1, chosen(EffectKind::Blood))],
        R::BurnBloodPerPick | R::MoveDistributedFromFirst => {
            vec![n(-1, chosen(EffectKind::Blood))]
        }
        R::ChosenLosesTitle
        | R::BurnEdgeToUntitle(_)
        | R::CallerContestsChosenTitle
        | R::ChosenPrinceLosesCityToChosen => vec![Effect {
            detail: Some("title".into()),
            ..chosen(EffectKind::Role)
        }],
        R::ChosenGainsEdge => vec![Effect {
            detail: Some("edge".into()),
            ..chosen(EffectKind::Role)
        }],
        R::ChosenShuffleFromAsh(k) => vec![Effect {
            to: Some(Zone::Library),
            ..n(k as i32, chosen(EffectKind::Move))
        }],
        R::GainPerClanVampire => vec![Effect {
            detail: Some("per_clan".into()),
            ..n(1, chosen(EffectKind::Pool))
        }],
        R::AshChosenToHand => vec![Effect {
            to: Some(Zone::Hand),
            ..chosen(EffectKind::Move)
        }],
        R::ChosenSeatsYield => vec![Effect {
            detail: Some("yields_contest".into()),
            ..chosen(EffectKind::Role)
        }],
        R::LastingOnChosen
        | R::LastingAgainstEachChosenSeat
        | R::CounterAgainstEachChosenSeat { .. }
        | R::PutInPlay => vec![Effect {
            role: Some(Role::Chosen),
            ..chosen(EffectKind::Role)
        }],
        _ => Vec::new(),
    }
}

/// What choosing does in a referendum's terms, when they choose several
/// things of a kind: the pool a Methuselah burns, gains or gives, what a
/// chosen minion or card gets.
fn referendum_terms(x: &Ctx<impl Names>, choice: &Choice) -> Vec<Effect> {
    use zvtes::cards::{RefEffect as R, Term};
    let Some(r) = x.e.referendum() else {
        return Vec::new();
    };
    let Some(def) = r.def else {
        return Vec::new();
    };
    let Some(&term) = def.terms.get(r.terms.term).or(def.terms.last()) else {
        return Vec::new();
    };
    let chosen = |kind| Effect {
        on: Some(On::Chosen),
        ..Effect::new(kind)
    };
    let n = |n: i32, e: Effect| Effect { n: Some(n), ..e };
    match (*choice, term, def.effect) {
        (Choice::ChooseSeat(_), Term::ChooseSeat(_), R::BurnAllocatedChosenGains(g)) => {
            vec![n(g as i32, chosen(EffectKind::Pool))]
        }
        (Choice::ChooseSeat(_), Term::ChooseSeat(_), R::BurnAllocatedChosenDiscardsUpTo(k)) => {
            vec![n(k as i32, chosen(EffectKind::Discard))]
        }
        // The chosen gives the pool allocated to the others.
        (Choice::ChooseSeat(_), Term::ChooseSeat(_), R::MoveAllocatedFromChosen) => {
            vec![Effect {
                detail: Some("allocated".into()),
                ..chosen(EffectKind::Pool)
            }]
        }
        (Choice::ChooseSeat(_), Term::ChooseSeat(_), R::ChosenTakesChosenCard)
        | (Choice::ChooseMinion(_), _, R::ChosenVampireTakesChosenCard) => {
            vec![chosen(EffectKind::Steal)]
        }
        (Choice::ChooseCard(_), _, R::ChosenTakesChosenCard | R::ChosenVampireTakesChosenCard) => {
            vec![Effect {
                on: Some(On::Card),
                ..Effect::new(EffectKind::Steal)
            }]
        }
        // Burn the chosen card on pass.
        (
            Choice::ChooseCard(_),
            _,
            R::BurnChosenCard
            | R::BurnChosenCardsControllersBurn(_)
            | R::ChosenBurnsPoolCardBurned(_),
        ) => vec![Effect {
            on: Some(On::Card),
            ..Effect::new(EffectKind::Burn)
        }],
        (
            Choice::ChooseSeat(_),
            Term::ChooseSeats { .. }
            | Term::ChooseSeat(_)
            | Term::ChooseSeatsHalfOrMore
            | Term::SeatOrCard { .. },
            R::BurnChosen { base, .. }
            | R::BurnChosenPlusIfBig { base, .. }
            | R::BurnChosenPlusIfTitled { base, .. }
            | R::ChosenBurnsPool(base)
            | R::ChosenBurnOthersGain(base)
            | R::ChosenBurnsPoolCardBurned(base),
        ) => vec![n(-(base as i32), chosen(EffectKind::Pool))],
        (Choice::ChooseSeat(_), Term::ChooseSeat(_), R::BurnEachPlusChosen { each, more }) => {
            vec![n(
                -(i32::from(each) + i32::from(more)),
                chosen(EffectKind::Pool),
            )]
        }
        (Choice::ChooseSeat(_), Term::ChooseSeat(_), R::ChosenGainsEdge) => vec![Effect {
            detail: Some("edge".into()),
            ..chosen(EffectKind::Role)
        }],
        (Choice::ChooseSeat(_), Term::ChooseSeat(_), R::ChosenSeatLocksAllSkipUnlock) => {
            vec![chosen(EffectKind::Lock)]
        }
        (Choice::ChooseSeat(_), Term::ChooseSeats { .. }, R::ChosenShuffleFromAsh(k)) => {
            vec![Effect {
                to: Some(Zone::Library),
                ..n(k as i32, chosen(EffectKind::Move))
            }]
        }
        (
            Choice::AllocateTo { n: a, .. },
            _,
            R::BurnAllocated
            | R::BurnAllocatedChosenGains(_)
            | R::BurnAllocatedChosenDiscardsUpTo(_)
            | R::LockChosenBurnAllocated,
        ) => vec![n(-(a as i32), Effect::new(EffectKind::Pool))],
        // Pool moved from the chosen Methuselah to the one allocated to.
        (Choice::AllocateTo { n: a, .. }, _, R::MoveAllocatedFromChosen) => vec![
            n(a as i32, Effect::new(EffectKind::Pool)),
            Effect {
                seat: r.terms.chosen.map(|s| s.0),
                ..n(-(a as i32), chosen(EffectKind::Pool))
            },
        ],
        (Choice::AllocateToCard { n: a, .. }, _, R::LockChosenBurnAllocated) if a > 0 => {
            vec![Effect {
                on: Some(On::Target),
                ..Effect::new(EffectKind::Burn)
            }]
        }
        (Choice::FindCard(_), _, R::AshChosenToHand) => vec![Effect {
            to: Some(Zone::Hand),
            ..chosen(EffectKind::Move)
        }],
        (Choice::ChooseMinion(_), _, R::DamageChosen(d)) => {
            vec![n(d as i32, chosen(EffectKind::Damage))]
        }
        (Choice::ChooseMinion(_), _, R::ChosenDamagedByItsVotes) => vec![Effect {
            detail: Some("by_votes".into()),
            ..chosen(EffectKind::Damage)
        }],
        (Choice::ChooseMinion(_), _, R::Banish) => vec![Effect {
            to: Some(Zone::Removed),
            ..chosen(EffectKind::Move)
        }],
        (Choice::ChooseMinion(_), _, R::RemoveChosen) => vec![Effect {
            to: Some(Zone::Removed),
            detail: Some("remove".into()),
            ..chosen(EffectKind::Move)
        }],
        (Choice::ChooseMinion(_), _, R::Expel) => vec![Effect {
            role: Some(Role::Expelled),
            ..chosen(EffectKind::Role)
        }],
        // The political action card put on the chosen.
        (Choice::ChooseMinion(_), _, R::PutOnChosen { .. }) => vec![Effect {
            card: x
                .e
                .action()
                .and_then(|a| a.card.as_ref())
                .map(|p| LIBRARY[p.card as usize].id),
            ..chosen(EffectKind::Move)
        }],
        (Choice::ChooseMinion(_), _, R::LockChosenBurnAllocated) => {
            vec![chosen(EffectKind::Lock)]
        }
        (Choice::ChooseMinion(_), _, R::UnlockCallerAndChosen) => {
            vec![chosen(EffectKind::Unlock)]
        }
        (
            Choice::ChooseMinion(_),
            _,
            R::BurnChosenMinion | R::BloodHuntChosen | R::PoolOrBurnChosen { .. },
        ) => vec![chosen(EffectKind::Burn)],
        (Choice::ChooseMinion(_), _, R::ChosenGainBlood { n: k, .. }) => {
            vec![n(k as i32, chosen(EffectKind::Blood))]
        }
        (Choice::ChooseMinion(_), Term::DistributeBlood { .. }, R::BloodToChosenEach) => {
            vec![n(1, chosen(EffectKind::Blood))]
        }
        (Choice::ChooseMinion(_), Term::DistributeBlood { .. }, R::BurnBloodPerPick) => {
            vec![n(-1, chosen(EffectKind::Blood))]
        }
        (Choice::ChooseMinion(_), Term::ChooseMinions { .. }, R::MoveDistributedFromFirst) => {
            vec![Effect {
                detail: Some("blood_source".into()),
                ..n(-1, chosen(EffectKind::Blood))
            }]
        }
        (Choice::ChooseMinion(_), Term::DistributeBlood { .. }, R::MoveDistributedFromFirst) => {
            vec![n(1, chosen(EffectKind::Blood))]
        }
        (Choice::ChooseMinion(_), Term::ChooseMinions { .. }, R::ChosenPrinceLosesCityToChosen) => {
            vec![Effect {
                detail: Some(
                    if r.terms.term == 0 {
                        "new_archbishop"
                    } else {
                        "prince_loses_title"
                    }
                    .into(),
                ),
                ..chosen(EffectKind::Role)
            }]
        }
        (
            Choice::ChooseMinion(_),
            _,
            R::ChosenLosesTitle | R::BurnEdgeToUntitle(_) | R::CallerContestsChosenTitle,
        ) => vec![Effect {
            detail: Some("title".into()),
            ..chosen(EffectKind::Role)
        }],
        _ => Vec::new(),
    }
}

/// Role effect for the second vampire chosen in `OwnOfClan` terms.
fn second_chosen(m: &ModeDef) -> Option<Effect> {
    use zvtes::cards::{Effect as E, Modifier, Terms};
    let Some(Terms::OwnOfClan { clan, .. }) = m.terms else {
        return None;
    };
    let unblockable = m
        .effects
        .contains(&E::Layer(Modifier::SecondChosenUnblockable));
    Some(Effect {
        role: Some(if unblockable {
            Role::UnblockableNonBleed
        } else {
            Role::Chosen
        }),
        clan: Some(snake(clan)),
        ..Effect::new(EffectKind::Role)
    })
}

/// A cost's terms: a vampire paying 1 of the cost in blood.
fn cost_payer(e: &Engine, req: &DecisionRequest) -> Option<Effect> {
    (req.window == zvtes::decision::WindowLabel::PlayTerms && e.cost_terms().is_some()).then(|| {
        Effect {
            n: Some(-1),
            on: Some(On::Chosen),
            cost: true,
            ..Effect::new(EffectKind::Blood)
        }
    })
}

/// What an option does for the choice an effect asks (`Decision::purpose`),
/// where the purpose alone does not say: what the chosen minion gets, where
/// a card goes, what a pass keeps or gains.
fn asked(x: &Ctx<impl Names>, i: Interrupt, choice: &Choice) -> Vec<Effect> {
    use zvtes::draws::MinionPurpose as P;
    let chosen = |kind| Effect {
        on: Some(On::Chosen),
        ..Effect::new(kind)
    };
    let n = |n: i32, e: Effect| Effect { n: Some(n), ..e };
    let library = |c: u16| Some(LIBRARY[c as usize].id);
    match (i, *choice) {
        (Interrupt::MinionOf { purpose, .. }, Choice::ChooseMinion(_)) => vec![match purpose {
            P::Lock
            | P::LockReady
            | P::LockReadyUnlocked
            | P::LockVampire
            | P::LockOtherAnarch(_)
            | P::LockYoungerThan(_) => chosen(EffectKind::Lock),
            P::BecomeCombatant { .. } => Effect {
                detail: Some("become_combatant".into()),
                ..chosen(EffectKind::Move)
            },
            P::CancelManeuver(_) => Effect {
                detail: Some("maneuver".into()),
                ..chosen(EffectKind::Cancel)
            },
            P::BurnAllyUpTo(_) => chosen(EffectKind::Burn),
            P::StealFromTorpid { .. } => chosen(EffectKind::Steal),
            P::EquipFoundOn { .. } => chosen(EffectKind::Move),
            P::Rearrange(_) => chosen(EffectKind::Move),
            P::BloodTo { n: d, .. } => n(-(d as i32), chosen(EffectKind::Blood)),
            P::BloodFromTo { n: d, .. } | P::BloodToBishopNotFull { n: d, .. } => {
                n(d as i32, chosen(EffectKind::Blood))
            }
            P::GuessChosen { pool, .. } => Effect {
                n: Some(-(pool as i32)),
                detail: Some("guess".into()),
                ..Effect::new(EffectKind::Pool)
            },
            P::HealHost(_) => n(-1, chosen(EffectKind::Blood)),
            P::MoveOntoAny(..) | P::MoveToYoungerLocked(_) => chosen(EffectKind::Move),
            P::BlindSpot(_) => Effect {
                detail: Some("blind_spot".into()),
                ..chosen(EffectKind::Lock)
            },
            P::LockOldest(..) => Effect {
                detail: Some("oldest".into()),
                ..chosen(EffectKind::Lock)
            },
            P::Corrupt | P::CorruptAmong(_) => n(1, chosen(EffectKind::Corruption)),
            P::UnlockAnarch => chosen(EffectKind::Unlock),
            P::BurnBloodOfClan(_) => n(-1, chosen(EffectKind::Blood)),
            P::HostCard(card) | P::HolderAtSuccess(card, _) | P::HostCardOn(card, _) => Effect {
                copy: Some(x.card(card)),
                card: Some(LIBRARY[x.e.state.cards[card.index()].card as usize].id),
                ..chosen(EffectKind::Move)
            },
            P::BurnOfCrowdedClan(_) | P::BurnSelfContested(_) => chosen(EffectKind::Burn),
            P::OldestHuntingGround(_) => n(1, chosen(EffectKind::Blood)),
            P::HuntBloodTo { n: d, .. } | P::GainBlood { n: d, .. } => {
                n(d as i32, chosen(EffectKind::Blood))
            }
            P::BlockMark(_) => chosen(EffectKind::Intercept),
            P::JointBlocker(..) => chosen(EffectKind::Block),
            P::SecessionCity(_) => Effect {
                detail: Some("baron_city".into()),
                ..chosen(EffectKind::Role)
            },
            P::Damage(d)
            | P::WeaponDamage(d)
            | P::DamageVampire(d)
            | P::DamageVampireBy { n: d, .. }
            | P::DamageOtherVampire { n: d, .. }
            | P::DamageOtherMinion { n: d, .. }
            | P::DamageImbued { n: d, .. } => n(d as i32, chosen(EffectKind::Damage)),
        }],
        // Ash-heap card placed on top of library.
        (Interrupt::AshToLibraryTop { .. }, Choice::FindCard(c)) => vec![Effect {
            card: library(c),
            to: Some(Zone::Library),
            ..Effect::new(EffectKind::Move)
        }],
        // Ash-heap pick moved to hand or library.
        (Interrupt::AshurPicks { to_library, .. }, Choice::FindCard(c)) => vec![Effect {
            card: library(c),
            to: Some(if to_library {
                Zone::Library
            } else {
                Zone::Hand
            }),
            ..Effect::new(EffectKind::Move)
        }],
        // Ash-heap pick returned to hand.
        (
            Interrupt::RetakeFromAsh { .. } | Interrupt::ReplaceFromAsh { .. },
            Choice::FindCard(c),
        ) => vec![Effect {
            card: library(c),
            to: Some(Zone::Hand),
            ..Effect::new(EffectKind::Move)
        }],
        (Interrupt::ExchangeAnarch { ash: Some(c), .. }, Choice::Discard(_)) => vec![Effect {
            card: library(c),
            to: Some(Zone::Hand),
            ..Effect::new(EffectKind::Move)
        }],
        (Interrupt::BloodOrBurned { minion, n: b, .. }, Choice::BurnBloodToAvoid) => {
            vec![Effect {
                copy: Some(x.minion(minion)),
                cost: true,
                ..n(-(b as i32), Effect::new(EffectKind::Blood))
            }]
        }
        (Interrupt::BloodOrBurned { minion, card, .. }, Choice::Pass) => vec![match card {
            Some(c) => Effect {
                copy: Some(x.card(c)),
                card: Some(LIBRARY[x.e.state.cards[c.index()].card as usize].id),
                ..Effect::new(EffectKind::Burn)
            },
            None => Effect {
                copy: Some(x.minion(minion)),
                ..Effect::new(EffectKind::Burn)
            },
        }],
        // Role assigned to the chosen minion.
        (
            Interrupt::ChooseForCard {
                card, clan, second, ..
            },
            Choice::ChooseMinion(_),
        ) => {
            use zvtes::cards::{Effect as E, Modifier};
            let effects = zvtes::cards::lookup(x.e.state.cards[card.index()].card)
                .and_then(|d| d.modes.first())
                .map_or(&[][..], |m| m.effects);
            let has = |m: Modifier| effects.contains(&E::Layer(m));
            let role = if second && has(Modifier::SecondChosenUnblockable) {
                Role::UnblockableNonBleed
            } else if !second && has(Modifier::FirstChosenDoesNotUnlock) {
                Role::DoesNotUnlock
            } else {
                Role::Chosen
            };
            vec![Effect {
                role: Some(role),
                clan: clan.map(snake),
                ..chosen(EffectKind::Role)
            }]
        }
        // Passes that do more than decline the options beside them.
        (Interrupt::BlockToll { minion, .. }, Choice::Pass) => vec![Effect {
            copy: Some(x.minion(minion)),
            detail: Some("resigned".into()),
            ..Effect::new(EffectKind::Block)
        }],
        (Interrupt::LockOrDiscard { minion, .. }, Choice::Pass)
        | (Interrupt::MayDiscardForBlock { minion, .. }, Choice::Pass) => vec![Effect {
            copy: Some(x.minion(minion)),
            ..Effect::new(EffectKind::Lock)
        }],
        (Interrupt::EntryRemoveOrBurn { ally, .. }, Choice::Pass) => vec![Effect {
            copy: Some(x.minion(ally)),
            ..Effect::new(EffectKind::Burn)
        }],
        (Interrupt::MoveOffBurnedBearer { card, .. }, Choice::Pass) => vec![Effect {
            copy: Some(x.card(card)),
            ..Effect::new(EffectKind::Burn)
        }],
        (Interrupt::BloodOrCamarilla { minion, .. }, Choice::Pass) => vec![Effect {
            copy: Some(x.minion(minion)),
            role: Some(Role::Camarilla),
            ..Effect::new(EffectKind::Role)
        }],
        (Interrupt::AvoidDamage { minion, damage, .. }, Choice::Pass) => vec![Effect {
            copy: Some(x.minion(minion)),
            ..n(damage as i32, Effect::new(EffectKind::Damage))
        }],
        // Skip transfers in the next influence phase.
        (Interrupt::PoolOrNoTransfers { .. }, Choice::Pass) => vec![Effect {
            detail: Some("none_next_influence".into()),
            ..Effect::new(EffectKind::Transfers)
        }],
        // Vampire burns unless pool is paid.
        (Interrupt::PoolOrMinionBurned { minion, .. }, Choice::Pass) => vec![Effect {
            copy: Some(x.minion(minion)),
            ..Effect::new(EffectKind::Burn)
        }],
        // Burn the location, or the ally instead (location still burns if
        // emptied, LSJ 20001121).
        (Interrupt::MayBurnAllyForLocation { location, .. }, Choice::Pass) => vec![Effect {
            copy: Some(x.card(location)),
            ..Effect::new(EffectKind::Burn)
        }],
        (Interrupt::MaySaveEmptyLocation { location, .. }, Choice::Pass) => vec![Effect {
            copy: Some(x.card(location)),
            ..Effect::new(EffectKind::Burn)
        }],
        (
            Interrupt::MayBurnAllyForLocation {
                location, emptied, ..
            },
            Choice::BurnInPlay { card },
        ) => {
            let mut v = vec![Effect {
                copy: Some(x.card(CardId(card))),
                ..Effect::new(EffectKind::Burn)
            }];
            v.push(Effect {
                copy: Some(x.card(location)),
                ..Effect::new(if emptied {
                    EffectKind::Burn
                } else {
                    EffectKind::Keep
                })
            });
            v
        }
        // A card burned unless its pool is paid.
        (Interrupt::PayOrBurn { card, .. }, Choice::Pass) => vec![Effect {
            copy: Some(x.card(card)),
            ..Effect::new(EffectKind::Burn)
        }],
        (Interrupt::PayOrBurn { card, pool, .. }, Choice::PayToCancel) => vec![
            Effect {
                cost: true,
                ..n(-(pool as i32), Effect::new(EffectKind::Pool))
            },
            Effect {
                copy: Some(x.card(card)),
                ..Effect::new(EffectKind::Keep)
            },
        ],
        // Pool price paid and title granted.
        (Interrupt::BuyTitle { offers, .. }, Choice::SetX(p)) => {
            let title = offers.iter().find(|&&(n, _)| n == p).map(|&(_, t)| t);
            vec![
                Effect {
                    cost: true,
                    ..n(-(p as i32), Effect::new(EffectKind::Pool))
                },
                Effect {
                    detail: title.map(crate::view::title_detail),
                    ..chosen(EffectKind::Role)
                },
            ]
        }
        (Interrupt::FavorAuction { offer, .. }, Choice::SetX(_)) => vec![
            n(offer as i32, Effect::new(EffectKind::Pool)),
            Effect {
                favor: Some(true),
                ..Effect::new(EffectKind::Votes)
            },
        ],
        (Interrupt::DistributeFrom { .. }, Choice::Slot(_)) => {
            vec![n(1, chosen(EffectKind::Blood))]
        }
        // Chosen becomes Anarch; once chosen, pass gains 1 pool.
        (Interrupt::AnarchConvert { chosen: None, .. }, Choice::ChooseMinion(_)) => {
            vec![Effect {
                role: Some(Role::Anarch),
                ..chosen(EffectKind::Role)
            }]
        }
        (
            Interrupt::AnarchConvert {
                chosen: Some(_), ..
            },
            Choice::Pass,
        ) => {
            vec![n(1, Effect::new(EffectKind::Pool))]
        }
        _ => Vec::new(),
    }
}

/// What an ability's count (`Terms::Count`) is of: the effect counting it.
pub(crate) fn count_of(mode: &zvtes::cards::ModeDef) -> Option<zvtes::cards::Effect> {
    use zvtes::cards::Effect as E;
    mode.effects.iter().copied().find(|f| {
        matches!(
            f,
            E::DrawThenBottom
                | E::BloodToTargetX
                | E::HandToBottomX
                | E::ActingControllerDiscardsAtRandom
                | E::MoveChosenBloodX
                | E::StealPoolFromControllerX
        )
    })
}

/// How a rider is paid unit by unit (`Flow::RiderTerms`): its card's rider
/// effect.
pub(crate) fn rider_payment(e: &Engine, card: CardId) -> Option<zvtes::cards::Effect> {
    use zvtes::cards::Effect as E;
    let def = zvtes::cards::lookup(e.state.cards[card.index()].card)?;
    def.riders
        .iter()
        .flat_map(|r| r.effects)
        .copied()
        .find(|f| {
            matches!(
                f,
                E::PoolOrBloodPerCounter
                    | E::PoolOrRandomCardsPerCounter
                    | E::PoolOrAshCardsPerCounter
                    | E::BurnSelfUnlessPool(_)
            )
        })
}

/// Minion losing blood in `BloodRange` terms: actor when moving to
/// uncontrolled, else target.
fn blood_from(p: &zvtes::cards::PlayCtx) -> Option<MinionId> {
    use zvtes::cards::Effect as E;
    let mode = zvtes::cards::lookup(p.card)?.modes.get(p.mode as usize)?;
    if mode.effects.contains(&E::MoveBloodXToUncontrolledTarget) {
        p.actor
    } else {
        match p.target {
            zvtes::cards::Target::Minion(m) => Some(m),
            _ => None,
        }
    }
}

/// What an amount chosen does (`set_x`), by the terms asking it: blood
/// paid or moved, pool, counters, cards; `x` where the card calls it X.
fn amount(x: &Ctx<impl Names>, req: &DecisionRequest, n: u8) -> Vec<Effect> {
    use zvtes::cards::{Effect as E, Terms};
    use zvtes::decision::WindowLabel as W;
    let e = x.e;
    let n = n as i32;
    let of = |kind, n| Effect {
        n: Some(n),
        ..Effect::new(kind)
    };
    let per_x = |kind, n| Effect {
        x: true,
        ..of(kind, n)
    };
    match req.window {
        W::PlayTerms => {
            if let Some(p) = e
                .play_terms()
                .filter(|p| p.meeting.is_none() && !p.paying && !p.titling)
            {
                let Some(terms) = zvtes::cards::lookup(p.card)
                    .and_then(|d| d.modes.get(p.mode as usize))
                    .and_then(|m| m.terms)
                else {
                    return Vec::new();
                };
                return match terms {
                    // From `minion` to uncontrolled `to`, else to the pool.
                    Terms::BloodRange { .. } => {
                        let to = match (p.target, x.target(p.target)) {
                            (
                                zvtes::cards::Target::Uncontrolled(_),
                                Some(Target::Card { copy }),
                            ) => Effect {
                                on: Some(On::Uncontrolled),
                                copy: Some(copy),
                                ..of(EffectKind::Blood, n)
                            },
                            _ => of(EffectKind::Pool, n),
                        };
                        vec![
                            Effect {
                                copy: blood_from(p).map(|m| x.minion(m)),
                                ..of(EffectKind::Blood, -n)
                            },
                            to,
                        ]
                    }
                    Terms::EquipFromHand { .. } => vec![of(EffectKind::Blood, -n)],
                    // "Any amount of blood" of the target vampire.
                    Terms::UpToTargetBlood => vec![Effect {
                        on: Some(On::Target),
                        copy: Some(x.minion(p.target.minion())),
                        ..of(EffectKind::Blood, -n)
                    }],
                    Terms::XBlood | Terms::XBloodWithinHand | Terms::XBloodIn { .. } => {
                        vec![per_x(EffectKind::Blood, -1)]
                    }
                    // The referendum's margin, as blood to the pool.
                    Terms::UpToMargin(_) => vec![Effect {
                        detail: Some("from_blood".into()),
                        ..of(EffectKind::Pool, n)
                    }],
                    Terms::BoonPool => vec![Effect {
                        on: Some(On::Target),
                        ..of(EffectKind::Pool, -n)
                    }],
                    _ => Vec::new(),
                };
            }
            // A cost reduced by burning counters.
            if e.cost_terms().is_some() {
                return vec![Effect {
                    cost: true,
                    ..of(EffectKind::Counters, -n)
                }];
            }
            let Some((source, mode, target)) = e.ability_terms() else {
                return Vec::new();
            };
            match mode.terms {
                // What the count is of, by the effect counting it.
                Some(Terms::Count { .. }) => match count_of(mode) {
                    Some(E::DrawThenBottom) => vec![Effect {
                        detail: Some("then_bottom".into()),
                        ..of(EffectKind::Draw, n)
                    }],
                    Some(E::BloodToTargetX) => vec![Effect {
                        on: Some(On::Target),
                        copy: Some(x.minion(target.minion())),
                        ..of(EffectKind::Blood, n)
                    }],
                    // Blood moved between chosen vampires.
                    Some(E::MoveChosenBloodX) => vec![Effect {
                        detail: Some("chosen_blood".into()),
                        ..of(EffectKind::Blood, n)
                    }],
                    Some(E::HandToBottomX) => vec![Effect {
                        to: Some(Zone::Library),
                        detail: Some("hand_to_bottom".into()),
                        ..of(EffectKind::Move, n)
                    }],
                    // Random discard from acting minion's controller's hand.
                    Some(E::ActingControllerDiscardsAtRandom) => vec![Effect {
                        seat: e.action().map(|a| a.seat.0),
                        detail: Some("at_random".into()),
                        ..of(EffectKind::Discard, n)
                    }],
                    // Steal pool from card's controller.
                    Some(E::StealPoolFromControllerX) => vec![Effect {
                        seat: Some(e.state.card_controller(source.card()).0),
                        ..of(EffectKind::Steal, n)
                    }],
                    _ => Vec::new(),
                },
                Some(Terms::XPool) => vec![per_x(EffectKind::Pool, -1)],
                Some(Terms::XCounters | Terms::XCountersAboveTargetCapacity) => {
                    vec![per_x(EffectKind::Counters, 1)]
                }
                // Blood moved from target to host.
                Some(Terms::LifeFromTarget) => vec![Effect {
                    on: Some(On::Host),
                    ..of(EffectKind::Blood, n)
                }],
                _ => Vec::new(),
            }
        }
        // Cards, the rest of the units in pool.
        W::RiderTerms => {
            let Some((card, left)) = e.rider_terms() else {
                return Vec::new();
            };
            let cards = match rider_payment(e, card) {
                // Burned at random from hand.
                Some(E::PoolOrRandomCardsPerCounter) => Effect {
                    detail: Some("hand_at_random".into()),
                    ..of(EffectKind::Burn, n)
                },
                // Removed at random from ash heap.
                Some(E::PoolOrAshCardsPerCounter) => Effect {
                    to: Some(Zone::Removed),
                    detail: Some("ash_at_random".into()),
                    ..of(EffectKind::Move, n)
                },
                _ => return Vec::new(),
            };
            vec![
                cards,
                Effect {
                    cost: true,
                    ..of(EffectKind::Pool, -(left as i32 - n))
                },
            ]
        }
        // Numeric choice for an interrupt.
        _ => e
            .interrupt()
            .map_or_else(Vec::new, |i| asked(x, i, &Choice::SetX(n as u8))),
    }
}

/// An ability's source's abilities, and which of them it is.
fn ability_defs(e: &Engine, choice: &Choice) -> Option<(&'static [ModeDef], usize)> {
    let Choice::UseAbility {
        source, ability, ..
    } = *choice
    else {
        return None;
    };
    let st = &e.state;
    let defs = match source {
        AbilitySource::Card(c) => {
            zvtes::cards::lookup(st.cards[c.index()].card).map_or(&[][..], |d| d.abilities)
        }
        AbilitySource::Vampire(m) => {
            zvtes::cards::vampire_of(&st.minions[m.index()]).map_or(&[][..], |d| d.abilities)
        }
    };
    Some((defs, ability as usize))
}

/// An ability's: how many its source has.
pub fn abilities(e: &Engine, choice: &Choice) -> Option<u8> {
    ability_defs(e, choice).map(|(defs, _)| defs.len() as u8)
}

/// An ability's: what sets it apart from its source's other abilities,
/// offered or not (`OptionView::apart`).
pub fn ability_apart(e: &Engine, choice: &Choice) -> Vec<Effect> {
    let Some((defs, i)) = ability_defs(e, choice) else {
        return Vec::new();
    };
    let Some(own) = defs.get(i) else {
        return Vec::new();
    };
    let siblings = defs.iter().enumerate().filter(|&(j, _)| j != i);
    crate::view::apart_from(own, siblings.map(|(_, d)| d))
}

/// What a minion phase waits for before it may end (`Decision::due`).
pub fn dues(e: &Engine, req: &DecisionRequest, names: &impl Names) -> Vec<Due> {
    use zvtes::actions::Due as D;
    let x = Ctx {
        e,
        seat: req.seat,
        names,
    };
    e.dues(req)
        .into_iter()
        .map(|d| match d {
            D::Hunt(m) => Due {
                kind: DueKind::Hunt,
                copy: x.minion(m),
            },
            D::Action(m) => Due {
                kind: DueKind::Action,
                copy: x.minion(m),
            },
            D::TakeControl(c) => Due {
                kind: DueKind::TakeControl,
                copy: x.card(c),
            },
            D::Bleed(m) => Due {
                kind: DueKind::Bleed,
                copy: x.minion(m),
            },
        })
        .collect()
}

/// An ability's: who uses it (`OptionView::user`).
pub fn ability_user(
    e: &Engine,
    req: &DecisionRequest,
    choice: &Choice,
    names: &impl Names,
) -> Option<User> {
    let (seat, minion) = e.ability_used_by(req.seat, choice)?;
    let x = Ctx {
        e,
        seat: req.seat,
        names,
    };
    Some(match minion {
        Some(m) => User::Minion { copy: x.minion(m) },
        None => User::Methuselah { seat: seat.0 },
    })
}

/// The card whose terms a terms decision chooses, or the in-flight card on
/// `card_as_played` (`Decision::source`).
pub fn source(e: &Engine, req: &DecisionRequest, names: &impl Names) -> Option<CardRef> {
    use zvtes::decision::WindowLabel as W;
    let x = Ctx {
        e,
        seat: req.seat,
        names,
    };
    let crypt = |m: MinionId| {
        let st = &e.state;
        let (card, crypt) = crate::view::minion_face(&st.minions[m.index()]);
        CardRef {
            id: Some(if crypt {
                CRYPT[card as usize].id
            } else {
                LIBRARY[card as usize].id
            }),
            copy: Some(x.minion(m)),
            from: None,
        }
    };
    match req.window {
        W::ReferendumTerms | W::ActionTerms => {
            let a = e.action()?;
            match (&a.card, a.source) {
                (Some(p), _) => Some(CardRef {
                    id: Some(LIBRARY[p.card as usize].id),
                    copy: names.copy(*p.copy),
                    from: None,
                }),
                (None, Some(AbilitySource::Card(c))) => Some(x.in_play(c)),
                (None, Some(AbilitySource::Vampire(m))) => Some(crypt(m)),
                (None, None) => None,
            }
        }
        // The terms being chosen: a play's, a cost's, an ability's.
        W::PlayTerms if e.play_terms().or(e.cost_terms()).is_some() => {
            let p = e.play_terms().or(e.cost_terms())?;
            Some(CardRef {
                id: Some(LIBRARY[p.card as usize].id),
                copy: names.copy(*p.copy),
                from: None,
            })
        }
        W::PlayTerms if e.ability_terms().is_some() => match e.ability_terms()?.0 {
            AbilitySource::Card(c) => Some(x.in_play(c)),
            AbilitySource::Vampire(m) => Some(crypt(m)),
        },
        W::RiderTerms => e.rider_terms().map(|(c, _)| x.in_play(c)),
        W::PlayTerms => e
            .in_flight()
            .into_iter()
            .rev()
            .find(|p| p.seat == req.seat)
            .map(|p| CardRef {
                id: Some(LIBRARY[p.card as usize].id),
                copy: names.copy(*p.copy),
                from: None,
            }),
        W::CardAsPlayed => e.in_flight().last().map(|p| CardRef {
            id: Some(LIBRARY[p.card as usize].id),
            copy: names.copy(*p.copy),
            from: None,
        }),
        _ => None,
    }
}

/// The in-flight card play being responded to (`Decision::play`), on
/// `card_as_played` decisions only.
pub fn play(e: &Engine, req: &DecisionRequest, names: &impl Names) -> Option<PlayView> {
    use zvtes::cards::{Target as T, Terms};
    if req.window != zvtes::decision::WindowLabel::CardAsPlayed {
        return None;
    }
    let p = e.in_flight().last().copied()?;
    let st = &e.state;
    let known_minion = |m: MinionId| {
        st.minions
            .get(m.index())
            .and_then(|_| names.copy(minion_copy(st, m.index())))
    };
    let known_card = |c: CardId| {
        st.cards
            .get(c.index())
            .filter(|k| !k.effect_only)
            .and_then(|k| names.copy(*k.copy))
    };
    let mode_def = zvtes::cards::lookup(p.card).and_then(|d| d.modes.get(p.mode as usize));
    let terms = mode_def.and_then(|m| m.terms);

    let (target, slot) = match p.target {
        T::None => {
            let bleed = mode_def.is_some_and(|m| {
                m.effects.contains(&zvtes::cards::Effect::DeclareAction(
                    zvtes::decision::ActionKind::Bleed,
                ))
            });
            (
                bleed.then(|| Target::Seat {
                    seat: st.prey(p.seat).0,
                }),
                None,
            )
        }
        T::Seat(s) => (Some(Target::Seat { seat: s.0 }), None),
        T::Minion(m) => (known_minion(m).map(|copy| Target::Card { copy }), None),
        T::Card(c) => (known_card(c).map(|copy| Target::Card { copy }), None),
        T::Uncontrolled(i) => {
            let copy = st.seats[p.seat.index()]
                .uncontrolled
                .get(i as usize)
                .and_then(|u| names.copy(*u.copy));
            (
                copy.map(|copy| Target::Card { copy }),
                Some(SlotRef {
                    seat: p.seat.0,
                    slot: i,
                }),
            )
        }
    };

    let has_x = p.x > 0 || terms.is_some_and(Terms::uses_x);
    let x = has_x.then_some(p.x);

    let mut minions = Vec::new();
    let mut points = Vec::new();
    if let Some(c) = p.chosen.and_then(known_minion) {
        minions.push(c);
    }
    let has_points = matches!(terms, Some(Terms::XPointsAmongMinions { .. }));
    for (i, pick) in p.picks.into_iter().enumerate() {
        if let Some(c) = pick.and_then(known_minion) {
            minions.push(c);
            if has_points {
                points.push(p.points[i]);
            }
        }
    }

    let slot_seat = match terms {
        Some(Terms::PreySlot) => st.prey(p.seat),
        Some(Terms::UncontrolledSourceAny) => p.ash.map_or(p.seat, |(s, _)| s),
        _ => p.seat,
    };
    let slots: Vec<SlotRef> = p
        .commanded
        .into_iter()
        .flatten()
        .map(|(slot, _)| SlotRef {
            seat: slot_seat.0,
            slot,
        })
        .collect();

    let mut cards = Vec::new();
    let mut term_seat = None;
    for c in [p.burn, p.chosen_card].into_iter().flatten() {
        let k = &st.cards[c.index()];
        cards.push(CardRef {
            id: Some(LIBRARY[k.card as usize].id),
            copy: known_card(c),
            from: None,
        });
    }
    if let Some((c, _)) = p.visible_named(st, req.seat) {
        cards.push(library(c));
    }
    let uncontrolled_ash = matches!(terms, Some(Terms::PreySlot | Terms::UncontrolledSourceAny));
    if let Some((s, c)) = p.ash {
        if !uncontrolled_ash && c != u16::MAX && c != zvtes::state::HIDDEN {
            let is_crypt = terms.map_or(p.ash_crypt, |t| t.ash_is_crypt(p.ash_crypt));
            let id = if is_crypt {
                CRYPT[c as usize].id
            } else {
                LIBRARY[c as usize].id
            };
            cards.push(CardRef {
                id: Some(id),
                copy: None,
                from: None,
            });
            if !matches!(terms, Some(Terms::NameInPlayOrAsh)) {
                term_seat = Some(s.0);
            }
        }
    }
    for c in p.ash_names.into_iter().flatten() {
        cards.push(library(c));
    }

    let discipline = p.discipline.map(|d| d.to_lowercase());
    let clan = p.clan.map(snake);
    let has_terms = x.is_some()
        || !minions.is_empty()
        || !slots.is_empty()
        || !cards.is_empty()
        || term_seat.is_some()
        || discipline.is_some()
        || clan.is_some();
    let detail = has_terms
        .then(|| mode_def.and_then(play_term_detail).map(str::to_string))
        .flatten();

    Some(PlayView {
        seat: p.seat.0,
        actor: p.actor.and_then(known_minion),
        mode: Some(mode(p.card, p.mode)),
        target,
        slot,
        x,
        detail,
        minions,
        points,
        slots,
        cards,
        term_seat,
        discipline,
        clan,
    })
}

/// What a choice is about (`Decision::about`): the particulars its
/// prompt names, by the effect asking it or the terms chosen.
pub fn about(e: &Engine, req: &DecisionRequest, names: &impl Names) -> Option<About> {
    use zvtes::cards::{Effect as E, Modifier, RefEffect as R, Term, Terms};
    use zvtes::decision::WindowLabel as W;
    use zvtes::draws::MinionPurpose as P;
    use Interrupt as I;
    let x = Ctx {
        e,
        seat: req.seat,
        names,
    };
    let st = &e.state;
    let m = |m: MinionId| Some(x.minion(m));
    let card = |c: CardId| Some(x.in_play(c));
    let named = |c: u16| {
        Some(CardRef {
            id: Some(LIBRARY[c as usize].id),
            copy: None,
            from: None,
        })
    };
    let by_name = |name: &str| {
        LIBRARY
            .iter()
            .position(|c| c.name == name)
            .and_then(|i| named(i as u16))
    };
    let detail = |d: &str| Some(d.to_string());
    let a = About::default;
    if let Some(i) = e.interrupt() {
        return Some(match i {
            I::MaySkipTurn { .. }
            | I::MayTakeEdge { .. }
            | I::TorporMassacre { .. }
            | I::MaySetNextRange { .. } => a(),
            I::FoundVersion { ctx, .. } => About {
                minion: ctx.actor.and_then(m),
                card: named(ctx.card),
                ..a()
            },
            I::RetainerDamageOrder {
                minion, retainer, ..
            } => About {
                minion: m(minion),
                card: card(retainer),
                ..a()
            },
            I::MayJoinSect { minion, sect, .. } => About {
                minion: m(minion),
                detail: Some(format!("{sect:?}").to_lowercase()),
                ..a()
            },
            I::MayBurnInsteadOfUnlock {
                minion, card: c, ..
            } => About {
                minion: m(minion),
                card: card(c),
                ..a()
            },
            I::MayBurnWeapon { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::MayBurnAllyForLocation { location, .. }
            | I::MaySaveEmptyLocation { location, .. } => About {
                card: card(location),
                ..a()
            },
            I::CounterDestination { .. } => a(),
            I::CombatStandIn {
                card: c, replaced, ..
            } => About {
                minion: m(replaced),
                card: card(c),
                ..a()
            },
            I::MayBurnBloodToPeek { minion, of, .. } => About {
                minion: m(minion),
                seat: Some(of.0),
                ..a()
            },
            I::RetainerBurnsWeaponOrDamage {
                retainer, minion, ..
            } => About {
                minion: m(minion),
                card: card(retainer),
                ..a()
            },
            I::BlockWouldSucceed { blocker, .. } => About {
                minion: m(blocker),
                ..a()
            },
            I::MayDiscardToKeep { card: c, taker, .. } => About {
                card: card(c),
                seat: Some(taker.0),
                ..a()
            },
            I::LookPreySlot { of, .. } => About {
                seat: Some(of.0),
                ..a()
            },
            I::HideOneCard { viewer, .. } => About {
                seat: Some(viewer.0),
                ..a()
            },
            I::BoonAuction { target, high, .. } => About {
                seat: Some(target.0),
                n: high.map(|(_, b)| b),
                ..a()
            },
            I::RemoveClanVampireOrBurn { card: c, pool, .. } => About {
                card: card(c),
                n: Some(pool),
                ..a()
            },
            I::TimeAuction { lot, high, .. } => About {
                minion: match lot {
                    zvtes::cards::Target::Minion(t) => m(t),
                    _ => None,
                },
                card: match lot {
                    zvtes::cards::Target::Card(c) => card(c),
                    _ => None,
                },
                seat: high.map(|(s, _)| s.0),
                n: high.map(|(_, b)| b),
                ..a()
            },
            I::Bid { target, high, .. } => About {
                minion: m(target),
                seat: high.map(|(s, _)| s.0),
                n: high.map(|(_, b)| b),
                ..a()
            },
            I::GuessNumber { of, max, .. } => About {
                seat: Some(of.0),
                n: Some(max),
                ..a()
            },
            I::TakeCountersUpTo { card: c, max, .. } => About {
                card: card(c),
                n: Some(max),
                ..a()
            },
            I::LookedToHand { n, left, .. } => About {
                n: Some(n),
                m: Some(left),
                ..a()
            },
            I::MastersFromHand { minion, left, .. } => About {
                minion: m(minion),
                n: Some(left),
                ..a()
            },
            I::MayTakeTitle { card: c, title, .. } => About {
                card: card(c),
                detail: Some(crate::view::title_detail(title)),
                ..a()
            },
            I::MoveCardToTitled { card: c, .. } => About {
                card: card(c),
                ..a()
            },
            I::MoveOffBurnedBearer { card: c, from, .. } => About {
                card: card(c),
                minion: m(from),
                ..a()
            },
            I::GiveBlood { from, .. } => About {
                minion: m(from),
                ..a()
            },
            I::DiablerieEquipment {
                diablerist, victim, ..
            } => About {
                minion: m(victim),
                to: m(diablerist),
                ..a()
            },
            I::MoveBetween {
                from,
                to,
                blood_done,
                ..
            } => About {
                minion: m(from),
                to: to.and_then(m),
                detail: match (to, blood_done) {
                    (None, _) => None,
                    (Some(_), false) => detail("blood"),
                    (Some(_), true) => detail("cards"),
                },
                ..a()
            },
            I::PayOrBurn { card: c, pool, .. } | I::LockOrPay { card: c, pool, .. } => About {
                card: card(c),
                n: Some(pool),
                ..a()
            },
            I::LibraryToHand { may: Some(v), .. } => About {
                minion: m(v),
                detail: detail("may_search"),
                ..a()
            },
            I::LibraryToHand { .. } => a(),
            I::ContestPayment { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::BloodOrCamarilla { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::BloodOrPool {
                except,
                blood,
                pool,
                ..
            } => About {
                minion: m(except),
                n: Some(blood),
                m: Some(pool),
                ..a()
            },
            I::PoolOrNoTransfers { pool, .. } => About {
                n: Some(pool),
                ..a()
            },
            I::PoolOrVampire {
                card: c, pool, cap, ..
            } => About {
                card: card(c),
                n: Some(pool),
                cap: Some(cap),
                ..a()
            },
            I::BloodOrBurned {
                minion, n, card: c, ..
            } => About {
                minion: m(minion),
                n: Some(n),
                card: c.and_then(card),
                ..a()
            },
            I::StoreSearch { card: c, left, .. } => About {
                card: card(c),
                n: Some(left),
                ..a()
            },
            I::ResearchSearch { left, .. } => About {
                n: Some(left),
                ..a()
            },
            I::LockOrDiscard { minion, .. }
            | I::BlockToll { minion, .. }
            | I::CancelAttempt { minion, .. }
            | I::CorruptionOwner { minion, .. }
            | I::DisciplineSearch { minion, .. }
            | I::RetainerSearch { minion, .. }
            | I::AllySearch { minion, .. }
            | I::GainConviction { minion, .. }
            | I::BurnConvictions { minion, .. }
            | I::NameConviction { minion, .. }
            | I::PowerSearch { minion, .. }
            | I::MayCancelCombat { minion, .. }
            | I::StealForCorruption { minion, .. }
            | I::BurnBloodToAnarch { minion, .. }
            | I::ClotFate { minion, .. }
            | I::AwardTrophy { minion, .. }
            | I::BurnOrFail {
                minion, card: None, ..
            }
            | I::GainVictimDiscipline { minion, .. }
            | I::SwapEquipFromPrey { minion, .. }
            | I::ChooseCircle { minion, .. }
            | I::BaseSearch { minion, .. }
            | I::MayTorture { minion, .. }
            | I::CoercedSide { minion, .. }
            | I::PlayedCardToHand { minion, .. }
            | I::EntryBurn { ally: minion, .. }
            | I::BurnOverCapacity { host: minion, .. }
            | I::EntryRemoveOrBurn { ally: minion, .. }
            | I::EntryRemoveForLife { ally: minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::Reorder { total, placed, .. } => About {
                n: Some(total),
                m: Some(placed),
                ..a()
            },
            I::MinionOf { of, purpose, .. } => {
                let (d, clan, c, n) = match purpose {
                    P::Lock | P::LockReady | P::LockReadyUnlocked => ("lock", None, None, None),
                    P::BurnAllyUpTo(k) => ("burn_ally_up_to", None, None, Some(k)),
                    P::HealHost(_) => ("heal_host", None, None, None),
                    P::MoveOntoAny(c, _) => ("move_onto_any", None, card(c), None),
                    P::MoveToYoungerLocked(c) => ("move_to_younger_locked", None, card(c), None),
                    P::LockOtherAnarch(_) => ("lock_other_anarch", None, None, None),
                    P::LockYoungerThan(_) => ("lock_younger", None, None, None),
                    P::StealFromTorpid { steal, .. } => ("siphon", None, None, Some(steal)),
                    P::EquipFoundOn { card: c, .. } => ("equip_found_on", None, named(c), None),
                    P::Rearrange(id) => ("rearrange", None, card(id), None),
                    P::BloodTo { n: d, .. } => ("blood_to_acting", None, None, Some(d)),
                    P::BlindSpot(_) => ("blind_spot", None, None, None),
                    P::Corrupt | P::CorruptAmong(_) => ("corrupt", None, None, None),
                    P::LockVampire => ("lock_vampires", None, None, None),
                    P::UnlockAnarch => ("unlock_anarch", None, None, None),
                    P::BurnBloodOfClan(k) => ("burn_blood", Some(k), None, None),
                    P::HostCard(h) | P::HolderAtSuccess(h, _) | P::HostCardOn(h, _) => {
                        ("host_card", None, card(h), None)
                    }
                    P::LockOldest(k, _) => ("lock_oldest", Some(k), None, None),
                    P::OldestHuntingGround(_) => ("oldest_gain_blood", None, None, None),
                    P::BurnOfCrowdedClan(_) => ("burn_crowded_clan", None, None, None),
                    P::BurnSelfContested(_) => ("burn_self_contested", None, None, None),
                    P::Damage(d)
                    | P::WeaponDamage(d)
                    | P::DamageVampire(d)
                    | P::DamageVampireBy { n: d, .. }
                    | P::DamageOtherVampire { n: d, .. }
                    | P::DamageOtherMinion { n: d, .. } => ("damage", None, None, Some(d)),
                    P::DamageImbued { n: d, .. } => ("damage_imbued", None, None, Some(d)),
                    P::BlockMark(_) => ("block_mark", None, None, None),
                    P::HuntBloodTo { n: d, .. } => ("hunt_blood_to", None, None, Some(d)),
                    P::GainBlood { n: d, .. } => ("gain_blood", None, None, Some(d)),
                    P::JointBlocker(..) => ("joint_blocker", None, None, None),
                    P::BecomeCombatant { .. } => ("become_combatant", None, None, None),
                    P::CancelManeuver(_) => ("cancel_maneuver", None, None, None),
                    P::BloodFromTo { n: d, clan: k, .. } => {
                        ("blood_from_to", Some(k), None, Some(d))
                    }
                    P::BloodToBishopNotFull { n: d, .. } => {
                        ("blood_to_bishop", None, None, Some(d))
                    }
                    P::GuessChosen { card: g, pool } => ("guess_chosen", None, card(g), Some(pool)),
                    P::SecessionCity(h) => ("baron_city", None, card(h), None),
                };
                About {
                    seat: Some(of.0),
                    detail: detail(d),
                    clan: clan.map(snake),
                    card: c,
                    n,
                    ..a()
                }
            }
            I::AvoidDamage {
                minion,
                blood,
                damage,
                ..
            } => About {
                minion: m(minion),
                n: Some(blood),
                m: Some(damage),
                ..a()
            },
            I::DiscardFromHandOf { of, .. } => About {
                seat: of.map(|s| s.0),
                ..a()
            },
            I::PreySlotToPool { of, .. }
            | I::NameAshPair { of, .. }
            | I::NameTargetAshCard { of, .. } => About {
                seat: Some(of.0),
                ..a()
            },
            I::MayPutDiscardedOnActor { from, minion, .. } => About {
                seat: Some(from.0),
                minion: m(minion),
                ..a()
            },
            I::MayReadyChosen { card: c, .. } | I::ChooseUncontrolledForCard { card: c, .. } => {
                About {
                    card: card(c),
                    ..a()
                }
            }
            I::MayGainPoolForCard { card: c, n, .. } => About {
                card: card(c),
                n: Some(n),
                ..a()
            },
            I::MayCancelHuntingGround {
                minion, card: c, ..
            } => About {
                minion: m(minion),
                card: card(c),
                ..a()
            },
            I::NameSlotPair { of, from, .. } => About {
                seat: Some(of.0),
                detail: from.map(|_| "named".to_string()),
                ..a()
            },
            I::DiscardChosen { left, of, .. } => About {
                n: Some(left),
                detail: match of {
                    Some(zvtes::cards::CardFilter::Type(zvtes::library::CardType::Combat)) => {
                        Some("combat".to_string())
                    }
                    Some(zvtes::cards::CardFilter::HasLabel(zvtes::library::Label::Animal)) => {
                        Some("animal".to_string())
                    }
                    _ => None,
                },
                ..a()
            },
            I::RemoveFromAsh { of, left, .. } => About {
                seat: Some(of.0),
                n: Some(left),
                ..a()
            },
            I::MayDrawExtra { source, .. } => match source {
                zvtes::draws::DrawSource::Learjet => About {
                    card: by_name("Learjet"),
                    ..a()
                },
                zvtes::draws::DrawSource::Vampire(v) => About {
                    minion: m(v),
                    ..a()
                },
                zvtes::draws::DrawSource::Card { card, n } => About {
                    card: named(card),
                    n: Some(n),
                    ..a()
                },
            },
            I::PursuitDraw { .. } => About {
                card: by_name("Infernal Pursuit"),
                ..a()
            },
            I::PursuitDiscard { left, .. } => About {
                card: by_name("Infernal Pursuit"),
                n: Some(left),
                ..a()
            },
            I::PurgePick { of, host, .. } => About {
                seat: Some(of.0),
                minion: m(host),
                ..a()
            },
            I::AvengeImbued { imbued, acting, .. } => About {
                minion: m(imbued),
                to: m(acting),
                ..a()
            },
            I::StealUpTo { from, to, max, .. } | I::MoveBloodUpTo { from, to, max, .. } => About {
                minion: m(from),
                to: m(to),
                n: Some(max),
                ..a()
            },
            I::BurnBloodUpTo { from, max, .. } => About {
                minion: m(from),
                n: Some(max),
                ..a()
            },
            I::Redraw {
                minion, card: c, ..
            } => About {
                minion: m(minion),
                card: named(c),
                ..a()
            },
            I::ChooseForCard {
                card: c,
                clan,
                second,
                ..
            } => {
                let effects = zvtes::cards::lookup(st.cards[c.index()].card)
                    .and_then(|d| d.modes.first())
                    .map_or(&[][..], |m| m.effects);
                let has = |m: Modifier| effects.contains(&E::Layer(m));
                About {
                    card: card(c),
                    clan: clan.map(snake),
                    detail: detail(if second && has(Modifier::SecondChosenUnblockable) {
                        "unblockable_non_bleed"
                    } else if !second && has(Modifier::FirstChosenDoesNotUnlock) {
                        "does_not_unlock"
                    } else {
                        "chosen"
                    }),
                    ..a()
                }
            }
            I::ExchangeAnarch { ash, .. } => About {
                card: ash.and_then(named),
                ..a()
            },
            I::TakeChosen {
                minion, card: c, ..
            }
            | I::BurnOrFail {
                minion,
                card: Some(c),
                ..
            } => About {
                minion: m(minion),
                card: card(c),
                ..a()
            },
            I::ExchangeLooked {
                minion, card: c, ..
            } => About {
                minion: m(minion),
                card: Some(CardRef {
                    id: Some(c as u32),
                    copy: None,
                    from: None,
                }),
                ..a()
            },
            I::HandCardAway { .. } => a(),
            I::SearchOnto { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::SecondCopyOnto {
                minion, card: c, ..
            } => About {
                minion: m(minion),
                card: named(c),
                ..a()
            },
            I::ReturnBeforeBurn { card: c, .. } => About {
                card: card(c),
                ..a()
            },
            I::DrawUpTo { max, .. } => About {
                n: Some(max),
                ..a()
            },
            I::BindLocation { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::MayFailAction { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::MayReturnDiscards { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::MayBurnForBlock { minion, .. } | I::MayDiscardForBlock { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::MayBottomLooked { minion, n, .. } => About {
                minion: m(minion),
                n: Some(n),
                ..a()
            },
            I::MayLockToFight { minion, acting, .. } => About {
                minion: m(minion),
                to: m(acting),
                ..a()
            },
            I::MayMoveBlood { from, to, n, .. } => About {
                minion: m(from),
                to: m(to),
                n: Some(n),
                ..a()
            },
            I::MoveClot { card: c, to, .. } => About {
                card: card(c),
                minion: m(to),
                ..a()
            },
            I::MayNewCombat { card: c, .. } | I::ChooseCardCircle { card: c, .. } => About {
                card: card(c),
                ..a()
            },
            I::PoolForCard { card: c, n, .. } | I::LockForPool { card: c, n, .. } => About {
                card: card(c),
                n: Some(n),
                ..a()
            },
            I::MakeAnarch {
                card: c, minion, ..
            } => About {
                card: card(c),
                minion: m(minion),
                ..a()
            },
            I::AshToLibraryTop { left, .. } => About {
                n: Some(left),
                ..a()
            },
            I::CutLibrary { .. } => a(),
            I::RedirectFirst { .. } => a(),
            I::DrainBeforeSteals { card: c, .. } => About {
                card: card(c),
                ..a()
            },
            I::MayLockCardForBlock {
                card: c, minion, ..
            } => About {
                card: card(c),
                minion: m(minion),
                ..a()
            },
            I::BloodToCardUpTo {
                card: c, from, max, ..
            } => About {
                card: card(c),
                minion: m(from),
                n: Some(max),
                ..a()
            },
            I::StoreFromAshOf { card: c, from, .. } => About {
                card: card(c),
                seat: Some(from.0),
                ..a()
            },
            I::FavorAuction { offer, by, .. } => About {
                n: Some(offer),
                minion: m(by),
                ..a()
            },
            I::BloodForVotes { min, more, .. } => About {
                n: Some(min),
                m: Some(more),
                ..a()
            },
            I::StealFromSlot {
                of,
                to,
                n,
                slot,
                burn,
                ..
            } => About {
                seat: Some(of.0),
                minion: m(to),
                n: Some(n),
                detail: match (slot, burn) {
                    (Some(_), _) => detail("named"),
                    (None, true) => detail("burn"),
                    (None, false) => None,
                },
                ..a()
            },
            I::CryptToReady { below, blood, .. } => About {
                n: Some(below),
                m: Some(blood),
                ..a()
            },
            I::BurnFromLibraryTop { of, n, .. } => About {
                seat: Some(of.0),
                n: Some(n),
                ..a()
            },
            I::MayBurnLookedMaster { card: c, n, .. } => About {
                card: card(c),
                n: Some(n),
                ..a()
            },
            I::MayLockToDiscardLooked { card: c, of, .. } => About {
                card: card(c),
                seat: Some(of.0),
                ..a()
            },
            I::MayLockForBlood { card: c, .. } | I::MayLockForDisciplineSearch { card: c, .. } => {
                About {
                    card: card(c),
                    ..a()
                }
            }
            I::RetakeFromAsh { card: c, .. } => About {
                card: named(c),
                ..a()
            },
            I::ReplaceFromResearch { .. } | I::ReplaceFromAsh { .. } => a(),
            I::PlacedDiscipline { card: c, .. } | I::PlacedClan { card: c, .. } => About {
                card: card(c),
                ..a()
            },
            I::BurnLocationsForPool { burned, .. } => About {
                n: Some(burned),
                ..a()
            },
            I::XConvictions {
                minion, card: c, ..
            } => About {
                minion: m(minion),
                card: card(c),
                ..a()
            },
            I::AshurPicks {
                left, to_library, ..
            } => About {
                n: Some(left),
                detail: to_library.then(|| "to_library".to_string()),
                ..a()
            },
            I::AnarchConvert {
                convert, chosen, ..
            } => About {
                minion: m(convert),
                detail: chosen.map(|_| "chosen".to_string()),
                ..a()
            },
            I::UncontrolledBlood { clan, n, .. } => About {
                clan: clan.map(snake),
                n: Some(n),
                ..a()
            },
            I::CryptTopPick { n, .. } => About { n: Some(n), ..a() },
            I::CryptSearch { clan, .. } => About {
                clan: clan.map(snake),
                ..a()
            },
            I::DistributeFrom {
                from, clan, left, ..
            } => About {
                minion: m(from),
                clan: Some(snake(clan)),
                n: Some(left),
                ..a()
            },
            I::CircleBlood {
                among,
                from,
                to,
                moving,
                ..
            } => About {
                clan: match among {
                    zvtes::draws::MoveAmong::Circle(c) => Some(snake(c)),
                    zvtes::draws::MoveAmong::From(_) => None,
                },
                minion: from.and_then(m),
                to: to.and_then(m),
                card: moving.and_then(card),
                ..a()
            },
            I::PoolToVampires { to, .. } => About {
                to: to.and_then(m),
                ..a()
            },
            I::MayRecycleCanceled { card: c, .. } => About {
                card: named(c),
                ..a()
            },
            I::MayMillCopy {
                minion, card: c, ..
            } => About {
                card: named(c),
                minion: m(minion),
                ..a()
            },
            I::MayPutOn { held, .. } => About {
                card: named(held.card),
                minion: m(held.minion),
                ..a()
            },
            I::PutFoundOn { minion, card, .. } => About {
                card: named(card),
                minion: m(minion),
                ..a()
            },
            I::MayStoreAim { card: k, .. } => About {
                card: named(k),
                ..a()
            },
            I::MayAddCounter { card: c, .. }
            | I::MayBottomTop { card: c, .. }
            | I::StorePreyAsh { card: c, .. }
            | I::StoreOwnAsh { card: c, .. }
            | I::StoredToLibraryTop { card: c, .. } => About {
                card: card(c),
                ..a()
            },
            I::StoreUpTo { card: c, left, .. } => About {
                card: card(c),
                n: Some(left),
                ..a()
            },
            I::StoreOwnHand { card: c, left, .. } => About {
                card: card(c),
                n: Some(left),
                ..a()
            },
            I::NameMasterDiscipline { .. } => a(),
            I::ReadyTitledLeft { of, .. } => About {
                seat: Some(of.0),
                ..a()
            },
            I::NameAnyAshMinion { from, .. } => About {
                seat: from.map(|s| s.0),
                ..a()
            },
            I::RepresentPicks { left, .. } => About {
                n: Some(left),
                ..a()
            },
            I::BurnCopiesPick { card: c, left, .. } => About {
                n: Some(left),
                card: named(c),
                ..a()
            },
            I::KeepSpentBlood {
                minion, card: c, n, ..
            } => About {
                minion: m(minion),
                n: Some(n),
                card: named(c),
                ..a()
            },
            I::PoolOrMinionBurned { minion, pool, .. } => About {
                minion: m(minion),
                n: Some(pool),
                ..a()
            },
            I::BurnReplacement { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::BloodOrNoStrike { minion, n, .. } => About {
                minion: m(minion),
                n: Some(n),
                ..a()
            },
            I::NameActionDiscipline { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::NamedOntoOrDamage {
                minion,
                card: c,
                damage,
                ..
            } => About {
                minion: m(minion),
                card: named(c),
                n: Some(damage),
                ..a()
            },
            I::DamageVoterForBlood { minion, n, .. } => About {
                minion: m(minion),
                n: Some(n),
                ..a()
            },
            I::NameAshEquipment { minion, from, .. } => About {
                minion: m(minion),
                seat: from.map(|s| s.0),
                detail: from.map(|_| "named".to_string()),
                ..a()
            },
            I::BuyTitle { minion, .. }
            | I::EquipFromHandOnEntry { minion, .. }
            | I::NameClan { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::MayGainPool { minion, n, .. }
            | I::MayBurnEdgeForPool { minion, n, .. }
            | I::MayGainHandSize { minion, n, .. }
            | I::MayGainBlood { minion, n, .. } => About {
                minion: m(minion),
                n: Some(n),
                ..a()
            },
            I::MayBurnBloodToBurnPool {
                minion,
                of,
                blood,
                pool,
                ..
            } => About {
                minion: m(minion),
                seat: Some(of.0),
                n: Some(pool),
                m: Some(blood),
                ..a()
            },
            I::MoveForBlood {
                payer, minion, n, ..
            } => About {
                minion: m(payer),
                to: m(minion),
                n: Some(n),
                ..a()
            },
            I::Draws { left: n, .. } => About { n: Some(n), ..a() },
            // Cards put on top of library rather than bottom.
            I::Bottom { left: n, top, .. } => About {
                n: Some(n),
                detail: top.then(|| "top".to_string()),
                ..a()
            },
            I::MarginPool {
                left, cap, clan, ..
            } => About {
                n: Some(left),
                cap: Some(cap),
                clan: Some(snake(clan)),
                ..a()
            },
            // The recipient its pass skips.
            I::MarginBlood { left, clan, .. } => About {
                minion: req.options.iter().find_map(|o| match *o {
                    Choice::ChooseMinion(r) => m(r),
                    _ => None,
                }),
                n: Some(left),
                clan: Some(snake(clan)),
                ..a()
            },
            I::Replacement { .. }
            | I::DrawUp { .. }
            | I::DrawRise { .. }
            | I::RemoveUncontrolled { .. }
            | I::BecomesAnarch { .. }
            | I::AllyFromAsh { .. }
            | I::NameUncontrolled { .. }
            | I::BeastDisciplines { .. }
            | I::NameOwnAshCard { .. }
            | I::NameAshVampire { .. }
            | I::PreyReplacement { .. }
            | I::SecretNumber { .. } => return None,
            I::SearchEquipFor { minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::PutInPlaySearch { minion, x, .. } => About {
                minion: m(minion),
                n: Some(x),
                ..a()
            },
            I::MoveCardToOldest { card: c, .. } => About {
                card: card(c),
                ..a()
            },
            I::ExtraHires { minion, left, .. } => About {
                minion: m(minion),
                n: Some(left),
                ..a()
            },
            I::MayPreventForBlood { minion, n, .. }
            | I::MayTakeAggravatedAsNormal { minion, n, .. } => About {
                minion: m(minion),
                n: Some(n),
                ..a()
            },
            I::MayPreventOutOfCombat {
                minion, card: c, n, ..
            } => About {
                minion: m(minion),
                card: card(c),
                n: Some(n),
                ..a()
            },
            I::ShortfallPicks { from, .. } => About {
                minion: m(from),
                ..a()
            },
            I::MayUnlock { minion, .. }
            | I::MayMoveEdgePool { minion, .. }
            | I::NameAshRetainer { minion, .. }
            | I::MayHuntBloodToPool { minion, .. }
            | I::ReductionAtResolution { minion, .. }
            | I::NamedX { minion, .. }
            | I::ActionX { minion, .. }
            | I::DualFormKept { root: minion, .. } => About {
                minion: m(minion),
                ..a()
            },
            I::GiveCardTo { card: c, .. } => About {
                card: card(c),
                ..a()
            },
            I::BurnOrder { .. } => a(),
        });
    }
    match req.window {
        W::PlayTerms => {
            if let Some(p) = e.play_terms() {
                // Card paying for a missing Discipline.
                if p.paying {
                    return Some(About {
                        minion: p.actor.and_then(m),
                        detail: detail("grant_payer"),
                        ..a()
                    });
                }
                // Whether actor pays for a title requirement.
                if p.titling {
                    return Some(About {
                        minion: p.actor.and_then(m),
                        detail: detail("title_grant"),
                        ..a()
                    });
                }
                // Requirement met once for play.
                if let Some(v) = p.meeting {
                    return Some(About {
                        minion: m(v),
                        detail: detail("meet_as"),
                        ..a()
                    });
                }
                let mode = zvtes::cards::lookup(p.card)?.modes.get(p.mode as usize)?;
                // Second vampire chosen for `OwnOfClan`.
                if let Some(Terms::OwnOfClan { clan, .. }) = mode.terms {
                    let unblockable = mode
                        .effects
                        .contains(&E::Layer(Modifier::SecondChosenUnblockable));
                    return Some(About {
                        clan: Some(snake(clan)),
                        detail: detail(if unblockable {
                            "second_unblockable_non_bleed"
                        } else {
                            "second_chosen"
                        }),
                        ..a()
                    });
                }
                return Some(match mode.terms? {
                    // From `minion` to uncontrolled `to`, else to the pool.
                    Terms::BloodRange { .. } => About {
                        detail: detail("blood_range"),
                        minion: blood_from(p).and_then(m),
                        to: match x.target(p.target) {
                            Some(Target::Card { copy })
                                if matches!(p.target, zvtes::cards::Target::Uncontrolled(_)) =>
                            {
                                Some(copy)
                            }
                            _ => None,
                        },
                        ..a()
                    },
                    Terms::UpToTargetBlood => About {
                        detail: detail("up_to_target_blood"),
                        minion: m(p.target.minion()),
                        ..a()
                    },
                    Terms::BurnNamedInPlay(name) => About {
                        detail: detail("burn_named"),
                        card: by_name(name),
                        ..a()
                    },
                    Terms::AnyAshAlly | Terms::AnyAshBurnedAlly => About {
                        detail: detail(match p.ash {
                            None => "ash_heap_ally",
                            Some(_) => "ally",
                        }),
                        ..a()
                    },
                    Terms::AnyAshPick(_) | Terms::OthersAshReferendum => About {
                        detail: detail(match p.ash {
                            None => "ash_heap_pick",
                            Some(_) => "ash_pick",
                        }),
                        ..a()
                    },
                    Terms::AnyAshUniqueVampireWithBlood => About {
                        detail: detail(match p.ash {
                            None => "ash_heap_vampire",
                            Some((_, c)) if c == zvtes::state::HIDDEN => "ash_vampire",
                            Some(_) => "x_blood",
                        }),
                        ..a()
                    },
                    Terms::UncontrolledSourceAny => About {
                        detail: detail(match p.ash {
                            None => "uncontrolled_seat",
                            Some(_) => "uncontrolled_slot",
                        }),
                        seat: p.ash.map(|(s, _)| s.0),
                        ..a()
                    },
                    Terms::EquipFromHand { .. } => match p.named {
                        None => About {
                            detail: detail("equipment"),
                            ..a()
                        },
                        Some(_) => About {
                            detail: detail("equipment_cost"),
                            minion: p.actor.and_then(m),
                            ..a()
                        },
                    },
                    Terms::VampireToHoldTarget { .. } => About {
                        detail: detail("hold_target"),
                        card: match p.target {
                            zvtes::cards::Target::Card(c) => card(c),
                            _ => None,
                        },
                        ..a()
                    },
                    Terms::Discard { n, .. } => About {
                        detail: detail(if mode.effects.contains(&E::SwapPickedWithStored) {
                            "swap_with_stored"
                        } else if mode.effects.contains(&E::StorePickedFromHand)
                            || mode.effects.contains(&E::StorePickedOnHost)
                        {
                            "put_on_source"
                        } else {
                            "discard"
                        }),
                        n: Some(n),
                        ..a()
                    },
                    Terms::AshCards(n) => About {
                        detail: detail("ash_cards"),
                        n: Some(n),
                        ..a()
                    },
                    Terms::OwnOtherMinionsUpTo(n) => About {
                        detail: detail("own_other_minions"),
                        n: Some(n),
                        ..a()
                    },
                    Terms::DiscardSameName(n) => About {
                        detail: detail("discard_same_name"),
                        n: Some(n),
                        ..a()
                    },
                    Terms::XHandCardsUpTo(n) => About {
                        detail: detail("x_hand_cards"),
                        n: Some(n),
                        ..a()
                    },
                    Terms::XPoolUpTo(n) => About {
                        detail: detail("x_pool"),
                        n: Some(n),
                        ..a()
                    },
                    Terms::OwnReadyUnlockedOfClan(clan) | Terms::AnyVampireOfClan(clan) => About {
                        detail: detail(play_term_detail(mode)?),
                        clan: Some(snake(clan)),
                        ..a()
                    },
                    _ => About {
                        detail: detail(play_term_detail(mode)?),
                        ..a()
                    },
                });
            }
            if e.cost_terms().is_some() {
                // The counters of the reduction picked, else which to use.
                return Some(match e.cost_terms_source() {
                    Some(c) => About {
                        detail: detail("cost_counters"),
                        card: Some(x.in_play(c)),
                        ..a()
                    },
                    None => About {
                        detail: detail("cost_reductions"),
                        ..a()
                    },
                });
            }
            let (_, mode, target) = e.ability_terms()?;
            Some(match mode.terms? {
                // Card swapped with stored or placed on source.
                Terms::Discard { n, .. } if mode.effects.contains(&E::SwapPickedWithStored) => {
                    About {
                        detail: detail("swap_with_stored"),
                        n: Some(n),
                        ..a()
                    }
                }
                Terms::Discard { n, .. }
                    if mode.effects.contains(&E::StorePickedFromHand)
                        || mode.effects.contains(&E::StorePickedOnHost) =>
                {
                    About {
                        detail: detail("put_on_source"),
                        n: Some(n),
                        ..a()
                    }
                }
                Terms::Discard { n, .. } => About {
                    detail: detail("discard"),
                    n: Some(n),
                    ..a()
                },
                Terms::DiscardAny { .. } => About {
                    detail: detail("discard_any"),
                    ..a()
                },
                Terms::Count { .. } => match count_of(mode) {
                    Some(E::BloodToTargetX) => About {
                        detail: detail("blood_on_target"),
                        minion: m(target.minion()),
                        ..a()
                    },
                    Some(E::HandToBottomX) => About {
                        detail: detail("hand_to_bottom"),
                        ..a()
                    },
                    Some(E::MoveChosenBloodX) => About {
                        detail: detail("chosen_blood"),
                        ..a()
                    },
                    Some(E::ActingControllerDiscardsAtRandom) => About {
                        detail: detail("discard_at_random"),
                        seat: e.action().map(|a| a.seat.0),
                        ..a()
                    },
                    Some(E::DrawThenBottom) => About {
                        detail: detail("count"),
                        ..a()
                    },
                    Some(E::StealPoolFromControllerX) => About {
                        detail: detail("steal_pool"),
                        ..a()
                    },
                    _ => return None,
                },
                Terms::LifeFromTarget => About {
                    detail: detail("life_from_target"),
                    minion: m(target.minion()),
                    ..a()
                },
                Terms::VampireToHoldTarget { .. } => About {
                    detail: detail("hold_target"),
                    card: match target {
                        zvtes::cards::Target::Card(c) => card(c),
                        _ => None,
                    },
                    ..a()
                },
                Terms::DiscardSameName(n) => About {
                    detail: detail("discard_same_name"),
                    n: Some(n),
                    ..a()
                },
                Terms::XPoolUpTo(n) => About {
                    detail: detail("x_pool"),
                    n: Some(n),
                    ..a()
                },
                Terms::RemoveFromAnyAsh { .. } => About {
                    detail: detail(match e.ability_terms_heap() {
                        None => "remove_ash_heap",
                        Some(_) => "remove_from_ash",
                    }),
                    seat: e.ability_terms_heap().map(|s| s.0),
                    ..a()
                },
                Terms::RemoveFromPreyAsh { .. } => About {
                    detail: detail("remove_from_prey_ash"),
                    seat: e.ability_terms_heap().map(|s| s.0),
                    ..a()
                },
                _ => About {
                    detail: detail(play_term_detail(mode)?),
                    ..a()
                },
            })
        }
        W::ActionTerms => Some(About {
            detail: detail("take_equipment"),
            ..a()
        }),
        W::RiderTerms => {
            let (c, left) = e.rider_terms()?;
            Some(About {
                n: Some(left),
                detail: detail(match rider_payment(e, c)? {
                    E::PoolOrBloodPerCounter => "pool_or_blood",
                    E::PoolOrRandomCardsPerCounter => "pool_or_hand_cards",
                    E::PoolOrAshCardsPerCounter => "pool_or_ash_cards",
                    _ => "pool_or_burn",
                }),
                ..a()
            })
        }
        W::ReferendumTerms => {
            let r = e.referendum()?;
            let def = r.def?;
            let term = *def.terms.get(r.terms.term).or(def.terms.last())?;
            let chosen = r.terms.chosen.map(|s| s.0);
            if matches!(
                (term, def.effect),
                (Term::ChooseYielderPerContest, R::ChosenSeatsYield)
            ) {
                let st = &e.state;
                let item = *st.contested_groups().get(r.terms.yields.len())?.first()?;
                let id = match item {
                    zvtes::game::Contest::Card(m) => {
                        let (card, crypt) = crate::view::minion_face(&st.minions[m.index()]);
                        if crypt {
                            CRYPT[card as usize].id
                        } else {
                            LIBRARY[card as usize].id
                        }
                    }
                    zvtes::game::Contest::Library(c) => {
                        LIBRARY[st.cards[c.index()].card as usize].id
                    }
                    zvtes::game::Contest::Title(_) => return None,
                };
                return Some(About {
                    detail: detail("yields_contest"),
                    card: Some(CardRef {
                        id: Some(id),
                        copy: None,
                        from: None,
                    }),
                    ..a()
                });
            }
            let (d, n, mm, cap) = referendum_term_detail(term, def.effect, r.terms.term)?;
            Some(About {
                detail: detail(d),
                n,
                m: mm,
                cap,
                seat: chosen,
                minion: r.terms.minions.first().and_then(|&v| m(v)),
                ..a()
            })
        }
        _ => None,
    }
}

/// Semantic slot/role code for a play or ability's `Terms`.
pub(crate) fn play_term_detail(mode: &ModeDef) -> Option<&'static str> {
    use zvtes::cards::{Effect as E, Modifier, Terms};
    Some(match mode.terms? {
        Terms::BloodRange { .. } => "blood_range",
        Terms::UpToTargetBlood => "up_to_target_blood",
        Terms::XBlood
        | Terms::XBloodWithinHand
        | Terms::XBloodIn { .. }
        | Terms::XBloodToOneAboveIntercept => "x_blood",
        Terms::XConvictions => "x_convictions",
        Terms::XUnlockedHeld(_) | Terms::XHeldForTarget(_) => "x_held",
        Terms::UpToMargin(_) => "up_to_margin",
        Terms::CopiesControlled => "copies_controlled",
        Terms::OwnReadyUnlockedOfClan(_) => "own_ready_clan",
        Terms::BurnNamedInPlay(_) => "burn_named",
        Terms::Discard { .. } if mode.effects.contains(&E::SwapPickedWithStored) => {
            "swap_with_stored"
        }
        Terms::Discard { .. }
            if mode.effects.contains(&E::StorePickedFromHand)
                || mode.effects.contains(&E::StorePickedOnHost) =>
        {
            "put_on_source"
        }
        Terms::Discard { .. } => "discard",
        Terms::DiscardAny { .. } => "discard_any",
        Terms::Count { .. } => match count_of(mode) {
            Some(E::BloodToTargetX) => "blood_on_target",
            Some(E::HandToBottomX) => "hand_to_bottom",
            Some(E::MoveChosenBloodX) => "chosen_blood",
            Some(E::ActingControllerDiscardsAtRandom) => "discard_at_random",
            Some(E::DrawThenBottom) => "count",
            Some(E::StealPoolFromControllerX) => "steal_pool",
            _ => "count",
        },
        Terms::LifeFromTarget => "life_from_target",
        Terms::AshCard | Terms::CombatPlayedAshCard | Terms::ActionCombatPlayedAshCard => {
            "ash_card"
        }
        Terms::PreyAshPair => "prey_ash_pair",
        Terms::PreyAshCard => "prey_ash_card",
        Terms::VampireToHoldTarget { .. } => "hold_target",
        Terms::XPool | Terms::XPoolUpTo(_) => "x_pool",
        Terms::XCounters | Terms::XCountersAboveTargetCapacity => "x_counters",
        Terms::AnyAshAlly | Terms::AnyAshBurnedAlly => "ash_heap_ally",
        Terms::EmployFromHand(_)
        | Terms::EmployFromHandIgnoring(_)
        | Terms::RecruitOrEmployFromHand
        | Terms::StrikeFromHand(_) => "put_in_play",
        Terms::DirectedHandCard | Terms::ActingHandCard(_) => "hand_card",
        Terms::EquipFromHand { .. } => "equipment",
        Terms::TauntPair => "second_target",
        Terms::OptionalSecondTarget { .. } => "optional_second_target",
        Terms::OwnOfClan { .. } => {
            if mode
                .effects
                .contains(&E::Layer(Modifier::SecondChosenUnblockable))
            {
                "second_unblockable_non_bleed"
            } else {
                "second_chosen"
            }
        }
        Terms::OwnAllyOfSubtype(_) => "own_ally",
        Terms::XAnimalsInHand => "x_animals_in_hand",
        Terms::AnyBlackHandVampire => "black_hand_vampire",
        Terms::CirclePicks(_) => "circle_picks",
        Terms::OwnOtherMinionsUpTo(_) => "own_other_minions",
        Terms::SuperiorDiscipline
        | Terms::ActorSuperiorDiscipline
        | Terms::AnyDiscipline
        | Terms::InferiorDiscipline
        | Terms::Discipline
        | Terms::OtherOwnReadySuperiorDiscipline => "discipline",
        Terms::ActorGain => "actor_gain",
        Terms::HandCards(_) => "hand_cards",
        Terms::BoonPool => "boon_pool",
        Terms::TargetCapacity => "target_capacity",
        Terms::OwnAshVampire | Terms::OwnAshBurnedVampire { .. } => "own_ash_vampire",
        Terms::OwnUncontrolled(_) => "own_uncontrolled",
        Terms::AshCards(_) => "ash_cards",
        Terms::CommandPicks => "command_picks",
        Terms::HoldCardOfTarget => "hold_card",
        Terms::NamePlayedThisCombat => "name_played_combat",
        Terms::DiscardSameName(_) => "discard_same_name",
        Terms::NamedReferendum => "named_referendum",
        Terms::AnyCardName | Terms::NameInPlayOrAsh => "name_card",
        Terms::XMinionPicks { .. } | Terms::MinionPicks { .. } => "choose_minions",
        Terms::ChooseYoungerClan | Terms::Clan => "choose_clan",
        Terms::OwnAshMinionCardBurnedSinceLastTurn => "own_ash_minion",
        Terms::AnyAshUniqueVampireWithBlood => "ash_heap_vampire",
        Terms::XPointsAmongMinions { .. } => "x_points_minions",
        Terms::RemoveFromAnyAsh { .. } => "remove_from_ash",
        Terms::SecondTarget { .. } => "second_target",
        Terms::AnyVampireOfClan(_) => "vampire_of_clan",
        Terms::AnyAshPick(_) | Terms::OthersAshReferendum => "ash_heap_pick",
        Terms::OwnContestedVampire => "contested_vampire",
        Terms::OwnContestedCard => "contested_card",
        Terms::CardDestination(_) => "card_destination",
        Terms::XHandCardsUpTo(_) | Terms::XHandCards(_) => "x_hand_cards",
        Terms::XOwnAshCards(_) => "x_own_ash_cards",
        Terms::RemoveFromPreyAsh { .. } => "remove_from_prey_ash",
        Terms::UncontrolledSourceAny => "uncontrolled_source",
        Terms::PreySlot => "prey_slot",
    })
}

/// Semantic slot/role code and numeric parameters `(detail, n, m, cap)` for a
/// referendum term step (`Window::ReferendumTerms`).
pub(crate) type RefTermDetail = (&'static str, Option<u8>, Option<u8>, Option<u8>);

pub(crate) fn referendum_term_detail(
    term: zvtes::cards::Term,
    effect: zvtes::cards::RefEffect,
    step: usize,
) -> Option<RefTermDetail> {
    use zvtes::cards::{RefEffect as R, Term};
    let (d, n, mm, cap) = match (term, effect) {
        (Term::ChooseSeat(_), R::BurnAllocatedChosenGains(g)) => {
            ("gains_pool", Some(g), None, None)
        }
        (Term::ChooseSeat(_), R::BurnAllocatedChosenDiscardsUpTo(k)) => {
            ("discards_up_to", Some(k), None, None)
        }
        (Term::ChooseSeat(_), R::MoveAllocatedFromChosen) => ("gives_pool", None, None, None),
        (Term::ChooseSeat(_), R::ChosenTakesChosenCard)
        | (Term::ChooseMinions { .. }, R::ChosenVampireTakesChosenCard) => {
            ("takes_card", None, None, None)
        }
        (Term::ChooseCard(_), R::ChosenTakesChosenCard | R::ChosenVampireTakesChosenCard) => {
            ("card_changes_control", None, None, None)
        }
        (Term::ChooseCard(_), R::BurnChosenCard) => ("burn_card", None, None, None),
        (Term::ChooseCardsTitledMore { .. }, R::BurnChosenCardsControllersBurn(k)) => {
            ("burn_cards_burn_pool", Some(k), None, None)
        }
        (
            Term::ChooseSeats { .. },
            R::BurnChosen {
                base,
                young_bonus,
                young_cap,
            },
        ) => (
            "burn_chosen",
            Some(base),
            Some(base + young_bonus),
            Some(young_cap),
        ),
        (Term::ChooseSeats { .. }, R::BurnChosenPlusIfBig { base, bonus, cap }) => {
            ("burn_chosen_big", Some(base), Some(base + bonus), Some(cap))
        }
        (Term::ChooseSeats { .. }, R::BurnChosenPlusIfTitled { base, bonus }) => {
            ("burn_chosen_titled", Some(base), Some(base + bonus), None)
        }
        (Term::ChooseSeats { .. }, R::ChosenShuffleFromAsh(k)) => {
            ("shuffle_from_ash", Some(k), None, None)
        }
        (Term::ChooseSeats { .. }, R::CounterAgainstEachChosenSeat { .. }) => {
            ("counter_against_seat", None, None, None)
        }
        (Term::ChooseSeatsHalfOrMore, R::ChosenBurnOthersGain(k)) => {
            ("burn_others_gain", Some(k), None, None)
        }
        (Term::ChooseSeatsUnchosen { .. }, R::LastingAgainstEachChosenSeat) => {
            ("lasting_against_seat", None, None, None)
        }
        (
            Term::ChooseSeat(_) | Term::ChooseSeats { .. } | Term::ChooseSeatsUnchosen { .. },
            R::PutInPlay,
        ) => ("chosen_for_card", None, None, None),
        (Term::ChooseSeat(_), R::BurnEachPlusChosen { each, more }) => {
            ("burn_extra_pool", Some(each), Some(each + more), None)
        }
        (Term::ChooseSeat(_), R::ChosenBurnsPool(k)) => ("burns_pool", Some(k), None, None),
        (Term::ChooseSeat(_), R::ChosenGainsEdge) => ("gains_edge", None, None, None),
        (Term::ChooseSeat(_), R::ChosenSeatLocksAllSkipUnlock) => {
            ("lock_all_skip_unlock", None, None, None)
        }
        (Term::SeatOrCard { .. }, R::ChosenBurnsPoolCardBurned(k)) => {
            ("burn_pool_or_card", Some(k), None, None)
        }
        (
            Term::Allocate { .. },
            R::BurnAllocated
            | R::BurnAllocatedChosenGains(_)
            | R::BurnAllocatedChosenDiscardsUpTo(_),
        ) => ("burn_allocated", None, None, None),
        (Term::Allocate { .. }, R::MoveAllocatedFromChosen) => ("move_allocated", None, None, None),
        (Term::AllocatePerChosenWithCards { .. }, R::LockChosenBurnAllocated) => {
            ("lock_burn_allocated", None, None, None)
        }
        (Term::ChooseMinions { .. }, R::Banish) => ("banish", None, None, None),
        (Term::ChooseMinions { .. }, R::RemoveChosen) => ("remove_chosen", None, None, None),
        (Term::ChooseMinions { .. }, R::BloodHuntChosen) => ("blood_hunt", None, None, None),
        (Term::ChooseMinions { .. }, R::BurnChosenMinion) => ("burn_minion", None, None, None),
        (Term::ChooseMinions { .. }, R::BurnEdgeToUntitle(k)) => {
            ("burn_edge_untitle", Some(k), None, None)
        }
        (Term::ChooseMinions { .. }, R::CallerContestsChosenTitle) => {
            ("contest_title", None, None, None)
        }
        (Term::ChooseMinions { .. }, R::ChosenDamagedByItsVotes) => {
            ("damage_by_votes", None, None, None)
        }
        (Term::ChooseMinions { .. }, R::ChosenGainBlood { n: k, .. }) => {
            ("gain_blood", Some(k), None, None)
        }
        (Term::ChooseMinions { .. }, R::ChosenLosesTitle) => ("lose_title", None, None, None),
        (Term::ChooseMinions { .. }, R::LastingOnChosen) => ("lasting_on_chosen", None, None, None),
        (Term::ChooseMinions { .. }, R::PoolOrBurnChosen { from }) => {
            ("pool_or_burn_chosen", Some(from), None, None)
        }
        (Term::ChooseMinions { .. }, R::ChosenPrinceLosesCityToChosen) => (
            if step == 0 {
                "new_archbishop"
            } else {
                "prince_loses_title"
            },
            None,
            None,
            None,
        ),
        (Term::ChooseMinions { .. }, R::MoveDistributedFromFirst) => {
            ("blood_source", None, None, None)
        }
        (Term::DistributeBlood { .. }, R::MoveDistributedFromFirst) => {
            ("move_blood_from_first", None, None, None)
        }
        (Term::DistributeBlood { .. }, R::BloodToChosenEach) => ("gain_blood", Some(1), None, None),
        (Term::DistributeBlood { .. }, R::BurnBloodPerPick) => ("burn_blood", Some(1), None, None),
        (Term::ChooseMinionsX { .. }, R::UnlockCallerAndChosen) => {
            ("unlock_chosen", None, None, None)
        }
        (Term::ChooseAshCards { n, .. }, R::AshChosenToHand) => {
            ("ash_to_hand", Some(n), None, None)
        }
        (Term::ChooseMinions { .. }, R::DamageChosen(d)) => ("damage_chosen", Some(d), None, None),
        (Term::ChooseMinions { max, .. }, R::Expel) => ("expel", Some(max), None, None),
        (Term::ChooseMinions { .. }, R::PutOnChosen { .. }) => ("put_on_chosen", None, None, None),
        (Term::ChooseMinions { .. }, R::LockChosenBurnAllocated) => {
            ("lock_chosen", None, None, None)
        }
        (Term::ChooseClan, R::GainPerClanVampire) => ("gain_per_clan", None, None, None),
        (Term::ChooseClan, R::LockClanVampires) => ("lock_clan", None, None, None),
        (Term::ChooseNumber { .. }, R::NextOustPool) => ("next_oust_pool", None, None, None),
        (Term::ChooseYielderPerContest, R::ChosenSeatsYield) => {
            ("yields_contest", None, None, None)
        }
        _ => return None,
    };
    Some((d, n, mm, cap))
}

/// The key of `choice`, offered to `req.seat`.
pub fn key(e: &Engine, req: &DecisionRequest, choice: &Choice, names: &impl Names) -> ChoiceKey {
    let x = Ctx {
        e,
        seat: req.seat,
        names,
    };
    let mut k = ChoiceKey {
        kind: kind(choice),
        card: None,
        actor: None,
        minion: None,
        target: None,
        action: None,
        mode: None,
        amount: None,
        favor: None,
        blood: None,
        zone: None,
        value: None,
        ability: None,
        slot: None,
    };
    // The deciding seat's minion in the combat, the action's acting one.
    let combatant = || {
        let c = e.combat()?;
        let i = match c.step {
            zvtes::combat::Step::ChooseStrike(i) => i,
            _ => c.side_of(req.seat)?,
        };
        Some(x.minion(c.sides[i].minion))
    };
    let acting = || e.action().map(|a| x.minion(a.acting));
    match *choice {
        Choice::Pass
        | Choice::BurnEdge
        | Choice::WithdrawFromGame
        | Choice::SkipTurn
        | Choice::BurnPool
        | Choice::DrawLibrary
        | Choice::DrawCrypt
        | Choice::PayBlockToll
        | Choice::PayToCancel
        | Choice::BurnBloodToAvoid => {}
        Choice::HandStrike
        | Choice::UseManeuver
        | Choice::UsePress
        | Choice::UsePrevent
        | Choice::StrikeCombatEnds
        | Choice::CommittedStrike
        | Choice::EndCombat
        | Choice::CancelCombat => k.actor = combatant(),
        Choice::GainStrength => {
            k.actor = combatant();
            k.card = e.action().and_then(|a| {
                a.card.as_ref().map(|p| CardRef {
                    id: Some(LIBRARY[p.card as usize].id),
                    copy: names.copy(*p.copy),
                    from: None,
                })
            });
        }
        Choice::TakeDamageAfterResolution
        | Choice::TorporAfterResolution
        | Choice::ContinueAction => k.actor = acting(),
        // The torpid acting vampire, by the vampire that blocked it.
        Choice::Diablerise => {
            k.actor = e.action().and_then(|a| a.blocker).map(|m| x.minion(m));
            k.minion = acting();
        }
        Choice::PayContest(c) | Choice::YieldContest(c) => match c {
            Contest::Card(m) => k.minion = Some(x.minion(m)),
            Contest::Title(m) => {
                k.minion = Some(x.minion(m));
                k.value = Some("title".into());
            }
            Contest::Library(c) => k.card = Some(x.in_play(c)),
        },
        Choice::Play {
            card,
            mode: m,
            actor,
            target,
        } => {
            let r = x.hand(card);
            k.card = Some(r);
            let (played, from) = e.virtual_hand(req.seat)[card as usize];
            k.mode = Some(mode(played, m));
            // Card played from own/other ash heap or library.
            if let Some(f) = from {
                if zvtes::state::from_ash(f) {
                    k.zone = Some(ZoneRef {
                        seat: zvtes::state::others_ash(f)
                            .or_else(|| zvtes::state::mirrored_ash(f))
                            .unwrap_or(req.seat)
                            .0,
                        zone: Zone::AshHeap,
                    });
                } else if f == zvtes::state::LIBRARY_PLAY {
                    k.zone = Some(ZoneRef {
                        seat: req.seat.0,
                        zone: Zone::Library,
                    });
                }
            }
            k.actor = actor.map(|a| x.minion(a));
            k.target = x.target(target);
            if let zvtes::cards::Target::Uncontrolled(i) = target {
                k.slot = Some(x.slot_ref(i));
            }
        }
        Choice::UseAbility {
            source,
            ability,
            actor,
            target,
        } => {
            match source {
                // The card, and the minion it is on (its lasting effect's,
                // the card in the ash heap).
                AbilitySource::Card(c) => {
                    k.card = Some(x.in_play(c));
                    k.minion = e.state.cards[c.index()].host.map(|m| x.minion(m));
                }
                AbilitySource::Vampire(m) => k.minion = Some(x.minion(m)),
            }
            k.ability = Some(ability);
            k.actor = actor.map(|a| x.minion(a));
            k.target = x.target(target);
            if let zvtes::cards::Target::Uncontrolled(i) = target {
                k.slot = Some(x.slot_ref(i));
            }
        }
        Choice::ResolveRider { card }
        | Choice::BurnInPlay { card }
        | Choice::TakeEquipment { card }
        | Choice::ChooseCard(card)
        | Choice::BurnWeaponStrike { weapon: card } => k.card = Some(x.in_play(CardId(card))),
        Choice::RoundStrike { at } => {
            k.card = at.map(|c| x.in_play(c));
            k.actor = combatant();
        }
        Choice::ResolvePrinted { minion }
        | Choice::BurnBloodFrom { minion }
        | Choice::DeclareBlock { minion }
        | Choice::ChooseMinion(minion)
        | Choice::BurnBloodForIntercept { minion }
        | Choice::UnlockForBlood { minion }
        | Choice::UnlockInfernal { minion }
        | Choice::BurnCorruptionToFail { minion }
        | Choice::BurnCorruptionToUnlock { minion } => k.minion = Some(x.minion(minion)),
        Choice::SetX(n) => k.amount = Some(n),
        Choice::Discard(i) | Choice::Bottom(i) => k.card = Some(x.hand(i)),
        Choice::BurnForVote { card, favor } => {
            k.card = Some(x.hand(card));
            k.favor = Some(favor);
        }
        Choice::FindCard(c) => {
            k.card = Some(library(c));
            k.zone = found_in(e, req);
        }
        Choice::TakeFrom { zone, card } => {
            k.card = Some(library(card));
            k.zone = Some(ZoneRef {
                seat: req.seat.0,
                zone: match zone {
                    Z::Library => Zone::Library,
                    Z::Hand => Zone::Hand,
                    Z::AshHeap => Zone::AshHeap,
                },
            });
        }
        // Discipline slot from `GREAT_BEAST_DISCIPLINES`.
        Choice::Slot(i) if matches!(e.interrupt(), Some(Interrupt::BeastDisciplines { .. })) => {
            k.value = zvtes::cards::GREAT_BEAST_DISCIPLINES
                .get(i as usize)
                .map(|d| d.to_lowercase())
        }
        Choice::Slot(i) => {
            k.card = Some(x.slot(i)).filter(|c| c.copy.is_some());
            k.slot = Some(x.slot_ref(i));
        }
        Choice::Transfer { slot }
        | Choice::Withdraw { slot }
        | Choice::InfluenceOut { slot }
        | Choice::Merge { slot } => {
            k.target = x.slot(slot).copy.map(|copy| Target::Card { copy });
            k.slot = Some(x.slot_ref(slot));
        }
        Choice::AshVampire(c) => {
            k.card = Some(CardRef {
                id: Some(CRYPT[c as usize].id),
                copy: None,
                from: None,
            });
            // Crypt searches and crypt-merge lookups pull from crypt if there.
            let crypt = match e.interrupt() {
                Some(Interrupt::CryptSearch { .. }) => true,
                Some(
                    Interrupt::BaseSearch { seat, .. } | Interrupt::PutInPlaySearch { seat, .. },
                ) => e.state.seats[seat.index()].crypt.contains(&c),
                _ => false,
            };
            // Else ash heap (prey's if scoped), or `None` when naming only.
            k.zone = if crypt {
                Some(ZoneRef {
                    seat: req.seat.0,
                    zone: Zone::Crypt,
                })
            } else if names_only(e) {
                None
            } else {
                Some(found_in(e, req).unwrap_or(ZoneRef {
                    seat: req.seat.0,
                    zone: Zone::AshHeap,
                }))
            };
        }
        Choice::DrawStored { card, stored } => {
            k.card = Some(CardRef {
                from: Some(x.card(CardId(card))),
                ..library(stored)
            })
        }
        Choice::TakeAction {
            minion,
            action,
            target,
        } => {
            k.actor = Some(x.minion(minion));
            k.action = Some(action_kind(action));
            k.target = match (target, action) {
                (Some(t), _) => Some(Target::Card { copy: x.minion(t) }),
                // A bleed with no target bleeds the prey.
                (None, zvtes::decision::ActionKind::Bleed) => Some(Target::Seat {
                    seat: e.state.prey(req.seat).0,
                }),
                (None, _) => None,
            };
        }
        Choice::PayRescue { from_acting } => k.amount = Some(from_acting),
        Choice::CastVotes { minion, favor } => {
            k.minion = Some(x.minion(minion));
            k.favor = Some(favor);
        }
        Choice::CastEdge { favor }
        | Choice::CastCardVote { favor }
        | Choice::CastGrantedVotes { favor } => k.favor = Some(favor),
        Choice::AllocateTo { seat, n } => {
            k.target = Some(Target::Seat { seat: seat.0 });
            k.amount = Some(n);
        }
        Choice::AllocateToCard { card, n } => {
            k.target = Some(Target::Card {
                copy: x.card(CardId(card)),
            });
            k.amount = Some(n);
        }
        Choice::ChooseSeat(s) => k.target = Some(Target::Seat { seat: s.0 }),
        Choice::ChooseClan(v) | Choice::ChooseCircle(v) | Choice::ChooseDiscipline(v) => {
            k.value = Some(snake(v))
        }
        Choice::FollowPath { minion, path } => {
            k.minion = Some(x.minion(minion));
            k.value = Some(snake(zvtes::state::SABBAT_PATHS[path as usize]));
        }
        Choice::MeetAs { minion, key } => {
            k.minion = Some(x.minion(minion));
            k.value = Some(met_value(key));
        }
        Choice::EmployFromHand { card, mode: m } | Choice::Version { card, mode: m } => {
            k.card = Some(library(card));
            k.mode = Some(mode(card, m));
        }
    }
    k
}

/// A requirement met once (`Choice::MeetAs`) as an option's `value`: the
/// clan, sect, title or trait in snake_case.
fn met_value(k: zvtes::cards::MetKey) -> String {
    use zvtes::cards::MetKey as M;
    match k {
        M::Clan(c) | M::Path(c) => snake(c),
        M::Sect(s) => snake(&format!("{s:?}")),
        M::Title(t) => {
            let t = format!("{t:?}");
            let mut out = String::new();
            for (i, ch) in t.chars().enumerate() {
                if ch.is_uppercase() && i > 0 {
                    out.push('_');
                }
                out.extend(ch.to_lowercase());
            }
            out
        }
        M::BlackHand => "black_hand".into(),
        M::Seraph => "seraph".into(),
        M::Flight => "flight".into(),
        M::Votes => "votes".into(),
        M::Slave => "slave".into(),
        M::Circle => "circle".into(),
        M::Untitled => "untitled".into(),
        M::NotRedList => "not_red_list".into(),
        M::NotSterile => "not_sterile".into(),
    }
}

pub fn kind(c: &Choice) -> OptionKind {
    use OptionKind as K;
    match c {
        Choice::Pass => K::Pass,
        Choice::BurnEdge => K::EdgePool,
        Choice::WithdrawFromGame => K::WithdrawFromGame,
        Choice::SkipTurn => K::SkipTurn,
        Choice::FollowPath { .. } => K::FollowPath,
        Choice::PayContest(_) => K::PayContest,
        Choice::YieldContest(_) => K::YieldContest,
        Choice::Play { .. } => K::Play,
        Choice::UseAbility { .. } => K::UseAbility,
        Choice::ResolveRider { .. } => K::ResolveRider,
        Choice::ResolvePrinted { .. } => K::ResolvePrinted,
        Choice::BurnInPlay { .. } => K::BurnInPlay,
        Choice::BurnPool => K::BurnPool,
        Choice::BurnBloodFrom { .. } => K::BurnBloodFrom,
        Choice::SetX(_) => K::SetX,
        Choice::Discard(_) => K::Discard,
        Choice::FindCard(_) => K::FindCard,
        Choice::TakeFrom { .. } => K::TakeFrom,
        Choice::Slot(_) => K::Slot,
        Choice::AshVampire(_) => K::AshVampire,
        Choice::DrawLibrary => K::DrawLibrary,
        Choice::DrawStored { .. } => K::DrawStored,
        Choice::Bottom(_) => K::Bottom,
        Choice::TakeEquipment { .. } => K::TakeEquipment,
        Choice::TakeAction { .. } => K::TakeAction,
        Choice::DeclareBlock { .. } => K::DeclareBlock,
        Choice::PayRescue { .. } => K::PayRescue,
        Choice::CastVotes { .. } => K::CastVotes,
        Choice::CastEdge { .. } => K::CastEdge,
        Choice::CastCardVote { .. } => K::CastCardVote,
        Choice::CastGrantedVotes { .. } => K::CastGrantedVotes,
        Choice::BurnForVote { .. } => K::BurnForVote,
        Choice::AllocateTo { .. } => K::AllocateTo,
        Choice::ChooseSeat(_) => K::ChooseSeat,
        Choice::ChooseMinion(_) => K::ChooseMinion,
        Choice::ChooseClan(_) => K::ChooseClan,
        Choice::ChooseCircle(_) => K::ChooseCircle,
        Choice::ChooseDiscipline(_) => K::ChooseDiscipline,
        Choice::ChooseCard(_) => K::ChooseCard,
        Choice::AllocateToCard { .. } => K::AllocateToCard,
        Choice::Transfer { .. } => K::Transfer,
        Choice::Withdraw { .. } => K::TransferBack,
        Choice::DrawCrypt => K::DrawCrypt,
        Choice::InfluenceOut { .. } => K::InfluenceOut,
        Choice::Merge { .. } => K::Merge,
        Choice::HandStrike => K::HandStrike,
        Choice::UseManeuver => K::UseManeuver,
        Choice::UsePress => K::UsePress,
        Choice::UsePrevent => K::UsePrevent,
        Choice::PayBlockToll => K::PayBlockToll,
        Choice::PayToCancel => K::PayToCancel,
        Choice::StrikeCombatEnds => K::StrikeCombatEnds,
        Choice::RoundStrike { .. } => K::RoundStrike,
        Choice::TakeDamageAfterResolution => K::TakeDamageAfterResolution,
        Choice::TorporAfterResolution => K::TorporAfterResolution,
        Choice::MeetAs { .. } => K::MeetAs,
        Choice::CommittedStrike => K::CommittedStrike,
        Choice::BurnWeaponStrike { .. } => K::BurnWeaponStrike,
        Choice::EmployFromHand { .. } => K::EmployFromHand,
        Choice::Version { .. } => K::Version,
        Choice::BurnBloodForIntercept { .. } => K::BurnBloodForIntercept,
        Choice::UnlockForBlood { .. } => K::UnlockForBlood,
        Choice::UnlockInfernal { .. } => K::UnlockInfernal,
        Choice::ContinueAction => K::ContinueAction,
        Choice::GainStrength => K::GainStrength,
        Choice::BurnBloodToAvoid => K::BurnBloodToAvoid,
        Choice::BurnCorruptionToFail { .. } => K::BurnCorruptionToFail,
        Choice::BurnCorruptionToUnlock { .. } => K::BurnCorruptionToUnlock,
        Choice::Diablerise => K::Diablerise,
        Choice::CancelCombat => K::CancelCombat,
        Choice::EndCombat => K::EndCombat,
    }
}

fn map_unplayable_reason(k: zvtes::explain::UnplayableKind) -> zvtes_api::ids::UnplayableReason {
    use zvtes::explain::UnplayableKind as Uk;
    use zvtes_api::ids::UnplayableReason as Ur;
    match k {
        Uk::WrongWindow => Ur::WrongWindow,
        Uk::NoMasterPhaseAction => Ur::NoMasterPhaseAction,
        Uk::MandatoryActionDue => Ur::MandatoryActionDue,
        Uk::OutOfTurnLimit => Ur::OutOfTurnLimit,
        Uk::UniqueInPlay => Ur::UniqueInPlay,
        Uk::AlreadyPlayedGame => Ur::AlreadyPlayedGame,
        Uk::AlreadyPlayedTurn => Ur::AlreadyPlayedTurn,
        Uk::LimitedBleedUsed => Ur::LimitedBleedUsed,
        Uk::Barred => Ur::Barred,
        Uk::NoActor => Ur::NoActor,
        Uk::MissingDiscipline => Ur::MissingDiscipline,
        Uk::MissingRequirement => Ur::MissingRequirement,
        Uk::InsufficientPool => Ur::InsufficientPool,
        Uk::InsufficientBlood => Ur::InsufficientBlood,
        Uk::InsufficientConvictions => Ur::InsufficientConvictions,
        Uk::WrongCombatRange => Ur::WrongCombatRange,
        Uk::NoPreventableDamage => Ur::NoPreventableDamage,
        Uk::NotNeeded => Ur::NotNeeded,
        Uk::NoTarget => Ur::NoTarget,
        Uk::ConditionNotMet => Ur::ConditionNotMet,
    }
}

fn map_unplayable_condition(
    c: zvtes::explain::UnplayableCond,
) -> zvtes_api::ids::UnplayableCondition {
    use zvtes::explain::UnplayableCond as Ec;
    use zvtes_api::ids::UnplayableCondition as Uc;
    match c {
        Ec::NotEnoughOtherMethuselahs => Uc::NotEnoughOtherMethuselahs,
        Ec::NotEnoughMethuselahs => Uc::NotEnoughMethuselahs,
        Ec::NoMethuselahMorePool => Uc::NoMethuselahMorePool,
        Ec::NoMethuselahWithEdge => Uc::NoMethuselahWithEdge,
        Ec::NoMethuselahWithoutHighCap => Uc::NoMethuselahWithoutHighCap,
        Ec::NoMethuselahWithRecentVp => Uc::NoMethuselahWithRecentVp,
        Ec::NoUnchosenMethuselah => Uc::NoUnchosenMethuselah,
        Ec::NotEnoughEligibleMinions => Uc::NotEnoughEligibleMinions,
        Ec::NotEnoughAshCards => Uc::NotEnoughAshCards,
        Ec::NoEligibleCardInPlay => Uc::NoEligibleCardInPlay,
        Ec::NoContestedCard => Uc::NoContestedCard,
        Ec::CannotGainTitle => Uc::CannotGainTitle,
        Ec::NoEquippableInHand => Uc::NoEquippableInHand,
        Ec::NoEmployableInHand => Uc::NoEmployableInHand,
        Ec::NeedTwoTargets => Uc::NeedTwoTargets,
        Ec::NeedPairedClanTargets => Uc::NeedPairedClanTargets,
        Ec::NoEligibleUncontrolled => Uc::NoEligibleUncontrolled,
        Ec::NeedTwoUncontrolled => Uc::NeedTwoUncontrolled,
        Ec::NoEligibleAshReferendum => Uc::NoEligibleAshReferendum,
        Ec::NoYoungerClanVampire => Uc::NoYoungerClanVampire,
        Ec::NoValidDestination => Uc::NoValidDestination,
        Ec::NoEligibleVampireOfClan => Uc::NoEligibleVampireOfClan,
        Ec::NotEnoughDiscardCards => Uc::NotEnoughDiscardCards,
        Ec::NoMatchingAshCard => Uc::NoMatchingAshCard,
        Ec::NoDisciplineToGain => Uc::NoDisciplineToGain,
        Ec::NoUnlockedHolding => Uc::NoUnlockedHolding,
        Ec::RequiresSect => Uc::RequiresSect,
        Ec::RequiresTitle => Uc::RequiresTitle,
        Ec::RequiresClan => Uc::RequiresClan,
        Ec::RequiresNotClan => Uc::RequiresNotClan,
        Ec::RequiresPath => Uc::RequiresPath,
        Ec::RequiresVampire => Uc::RequiresVampire,
        Ec::RequiresImbued => Uc::RequiresImbued,
        Ec::RequiresAlly => Uc::RequiresAlly,
        Ec::RequiresBlackHand => Uc::RequiresBlackHand,
        Ec::RequiresInfernal => Uc::RequiresInfernal,
        Ec::RequiresRedList => Uc::RequiresRedList,
        Ec::RequiresCapacityAtLeast => Uc::RequiresCapacityAtLeast,
        Ec::RequiresCapacityAtMost => Uc::RequiresCapacityAtMost,
        Ec::RequiresUnlocked => Uc::RequiresUnlocked,
        Ec::RequiresLocked => Uc::RequiresLocked,
        Ec::RequiresReady => Uc::RequiresReady,
        Ec::RequiresInTorpor => Uc::RequiresInTorpor,
        Ec::RequiresEdge => Uc::RequiresEdge,
        Ec::RequiresNoEdge => Uc::RequiresNoEdge,
        Ec::RequiresNotOwnTurn => Uc::RequiresNotOwnTurn,
        Ec::RequiresOwnTurn => Uc::RequiresOwnTurn,
        Ec::RequiresControlSect => Uc::RequiresControlSect,
        Ec::RequiresControlTitle => Uc::RequiresControlTitle,
        Ec::RequiresControlClan => Uc::RequiresControlClan,
        Ec::AlreadyHasCopy => Uc::AlreadyHasCopy,
        Ec::RequiresCounters => Uc::RequiresCounters,
        Ec::RequiresNoCounters => Uc::RequiresNoCounters,
        Ec::RequiresLibraryCards => Uc::RequiresLibraryCards,
        Ec::RequiresCryptCards => Uc::RequiresCryptCards,
        Ec::RequiresGehennaInPlay => Uc::RequiresGehennaInPlay,
        Ec::RequiresNoGehennaInPlay => Uc::RequiresNoGehennaInPlay,
        Ec::RequiresHandCards => Uc::RequiresHandCards,
        Ec::RequiresBleedAction => Uc::RequiresBleedAction,
        Ec::RequiresNotBleedAction => Uc::RequiresNotBleedAction,
        Ec::RequiresPoliticalAction => Uc::RequiresPoliticalAction,
        Ec::RequiresHuntAction => Uc::RequiresHuntAction,
        Ec::RequiresDirectedAction => Uc::RequiresDirectedAction,
        Ec::RequiresDirectedAtYou => Uc::RequiresDirectedAtYou,
        Ec::RequiresUndirectedAction => Uc::RequiresUndirectedAction,
        Ec::RequiresActionByVampire => Uc::RequiresActionByVampire,
        Ec::RequiresActionByYounger => Uc::RequiresActionByYounger,
        Ec::RequiresNoBlockAttempt => Uc::RequiresNoBlockAttempt,
        Ec::RequiresBlocksDeclined => Uc::RequiresBlocksDeclined,
        Ec::RequiresNoVotesCast => Uc::RequiresNoVotesCast,
        Ec::RequiresFirstRound => Uc::RequiresFirstRound,
        Ec::RequiresNotFirstRound => Uc::RequiresNotFirstRound,
        Ec::RequiresOpponentVampire => Uc::RequiresOpponentVampire,
        Ec::RequiresOpponentAlly => Uc::RequiresOpponentAlly,
        Ec::RequiresOpponentYounger => Uc::RequiresOpponentYounger,
        Ec::RequiresDamagePending => Uc::RequiresDamagePending,
        Ec::RequiresNoAimYet => Uc::RequiresNoAimYet,
        Ec::RequiresCanAttemptBlock => Uc::RequiresCanAttemptBlock,
        Ec::RequiresNoOptionalActionYet => Uc::RequiresNoOptionalActionYet,
        Ec::RequiresPlayedCardMatch => Uc::RequiresPlayedCardMatch,
        Ec::AlreadyPoliticalThisTurn => Uc::AlreadyPoliticalThisTurn,
        Ec::AlreadyUsedAction => Uc::AlreadyUsedAction,
        Ec::AlreadyUsedCombat => Uc::AlreadyUsedCombat,
        Ec::AlreadyUsedPhase => Uc::AlreadyUsedPhase,
        Ec::CardLocked => Uc::CardLocked,
        Ec::CardContested => Uc::CardContested,
        Ec::HostLocked => Uc::HostLocked,
        Ec::HostNotReady => Uc::HostNotReady,
        Ec::HostBelowCap => Uc::HostBelowCap,
        Ec::AllyCannotPayBlood => Uc::AllyCannotPayBlood,
        Ec::EnteredThisTurn => Uc::EnteredThisTurn,
        Ec::StolenThisRound => Uc::StolenThisRound,
        Ec::WeaponUnusable => Uc::WeaponUnusable,
        Ec::EquipmentUnusable => Uc::EquipmentUnusable,
        Ec::NoTargetMethuselah => Uc::NoTargetMethuselah,
        Ec::NoTargetVampire => Uc::NoTargetVampire,
        Ec::NoTargetAlly => Uc::NoTargetAlly,
        Ec::NoTargetMinion => Uc::NoTargetMinion,
        Ec::NoTargetInTorpor => Uc::NoTargetInTorpor,
        Ec::NoTargetYounger => Uc::NoTargetYounger,
        Ec::NoTargetOwnMinion => Uc::NoTargetOwnMinion,
        Ec::NoTargetOpposingMinion => Uc::NoTargetOpposingMinion,
        Ec::NoTargetCardInPlay => Uc::NoTargetCardInPlay,
        Ec::NoTargetUncontrolled => Uc::NoTargetUncontrolled,
        Ec::NoTargetUnlocked => Uc::NoTargetUnlocked,
        Ec::NoTargetLocked => Uc::NoTargetLocked,
    }
}

/// Public/viewer-known reasons why hand cards in `req.seat`'s hand are not
/// offered in `shown` (checking Smart Pass filtering before engine gates).
pub fn unplayable(
    e: &Engine,
    req: &DecisionRequest,
    shown: &[usize],
) -> Vec<zvtes_api::message::UnplayableCard> {
    use zvtes::explain::ExpectedTiming as Et;
    use zvtes_api::ids::{ExpectedWindow as Ew, UnplayableReason as Ur};

    let seat = req.seat;
    let hand = &e.state.seats[seat.index()].hand;
    if hand.is_empty() {
        return Vec::new();
    }
    let hand_len = hand.len();
    let hand_card_of = |c: &Choice| -> Option<u16> {
        match *c {
            Choice::Play { card, .. } | Choice::BurnForVote { card, .. }
                if (card as usize) < hand_len =>
            {
                Some(hand[card as usize])
            }
            Choice::Discard(i) | Choice::Bottom(i) if (i as usize) < hand_len => {
                Some(hand[i as usize])
            }
            Choice::TakeFrom {
                zone: zvtes::decision::Zone::Hand,
                card,
            }
            | Choice::EmployFromHand { card, .. } => Some(card),
            _ => None,
        }
    };

    let mut shown_cards = std::collections::HashSet::new();
    for &idx in shown {
        if let Some(c) = req.options.get(idx).and_then(hand_card_of) {
            shown_cards.insert(c);
        }
    }
    let mut legal_cards = std::collections::HashSet::new();
    for opt in &req.options {
        if let Some(c) = hand_card_of(opt) {
            legal_cards.insert(c);
        }
    }

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for &card in hand.iter() {
        if !seen.insert(card) || shown_cards.contains(&card) {
            continue;
        }
        let id = LIBRARY[card as usize].id;
        if legal_cards.contains(&card) {
            out.push(zvtes_api::message::UnplayableCard {
                id,
                reason: Ur::HiddenBySmartPass,
                expected: None,
                condition: None,
                source: None,
                detail: None,
                n: None,
            });
            continue;
        }
        let diag = e.explain_unplayable_card(req, card);
        out.push(zvtes_api::message::UnplayableCard {
            id,
            reason: map_unplayable_reason(diag.reason),
            expected: diag.expected.map(|et| match et {
                Et::MasterPhase => Ew::MasterPhase,
                Et::MinionPhase => Ew::MinionPhase,
                Et::ActionAnnounced => Ew::ActionAnnounced,
                Et::BlockWindow => Ew::BlockWindow,
                Et::BlocksDeclined => Ew::BlocksDeclined,
                Et::AfterResolution => Ew::AfterResolution,
                Et::Combat => Ew::Combat,
                Et::Referendum => Ew::Referendum,
                Et::UnlockPhase => Ew::UnlockPhase,
                Et::DiscardPhase => Ew::DiscardPhase,
                Et::AsPlayed => Ew::AsPlayed,
                Et::Reaction => Ew::Reaction,
            }),
            condition: diag.condition.map(map_unplayable_condition),
            source: diag.source.map(|s| LIBRARY[s as usize].id),
            detail: diag.detail,
            n: diag.n,
        });
    }
    out
}

/// Per-actor reasons why a hand card offered for another minion cannot be
/// played by a staged candidate minion (`Decision::unplayable_by_actor`).
pub fn unplayable_by_actor(
    e: &Engine,
    req: &DecisionRequest,
    shown: &[usize],
    names: &impl Names,
) -> Vec<zvtes_api::message::UnplayableActorCard> {
    use zvtes_api::ids::UnplayableReason as Ur;

    let st = &e.state;
    let seat = req.seat;
    let hand = &st.seats[seat.index()].hand;
    if hand.is_empty() {
        return Vec::new();
    }
    let hand_len = hand.len();
    let mut staged_minions: Vec<MinionId> = Vec::new();
    let mut shown_play_cards: Vec<u16> = Vec::new();
    let mut shown_pairs = std::collections::HashSet::new();
    let mut legal_pairs = std::collections::HashSet::new();

    for opt in &req.options {
        if let Choice::Play {
            card,
            actor: Some(m),
            ..
        } = *opt
        {
            if (card as usize) < hand_len {
                legal_pairs.insert((m, hand[card as usize]));
            }
        }
    }

    for &idx in shown {
        let Some(opt) = req.options.get(idx) else {
            continue;
        };
        let minion_opt = match *opt {
            Choice::Play {
                card,
                actor: Some(m),
                ..
            } if (card as usize) < hand_len => {
                let c = hand[card as usize];
                if !shown_play_cards.contains(&c) {
                    shown_play_cards.push(c);
                }
                shown_pairs.insert((m, c));
                Some(m)
            }
            Choice::TakeAction { minion, .. }
            | Choice::DeclareBlock { minion }
            | Choice::UseAbility {
                actor: Some(minion),
                ..
            } => Some(minion),
            Choice::UseAbility {
                source: zvtes::cards::AbilitySource::Vampire(minion),
                actor: None,
                ..
            } => Some(minion),
            Choice::UseAbility {
                source: zvtes::cards::AbilitySource::Card(id),
                actor: None,
                ..
            } => st.cards.get(id.index()).and_then(|c| c.bearer()),
            _ => None,
        };
        if let Some(m) = minion_opt {
            if st.minions.get(m.index()).is_some_and(|v| v.owner == seat)
                && !staged_minions.contains(&m)
            {
                staged_minions.push(m);
            }
        }
    }

    if staged_minions.len() < 2 || shown_play_cards.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    for &m in &staged_minions {
        let Some(minion_copy_id) = names.copy(minion_copy(st, m.index())) else {
            continue;
        };
        for &card in &shown_play_cards {
            if shown_pairs.contains(&(m, card)) {
                continue;
            }
            let id = LIBRARY[card as usize].id;
            if legal_pairs.contains(&(m, card)) {
                out.push(zvtes_api::message::UnplayableActorCard {
                    minion: minion_copy_id,
                    id,
                    reason: Ur::HiddenBySmartPass,
                    condition: None,
                    source: None,
                    detail: None,
                    n: None,
                });
                continue;
            }
            let Some(diag) = e.explain_unplayable_for_actor(req, card, m) else {
                continue;
            };
            out.push(zvtes_api::message::UnplayableActorCard {
                minion: minion_copy_id,
                id,
                reason: map_unplayable_reason(diag.reason),
                condition: diag.condition.map(map_unplayable_condition),
                source: diag.source.map(|s| LIBRARY[s as usize].id),
                detail: diag.detail,
                n: diag.n,
            });
        }
    }
    out
}

/// Public/viewer-known reasons why own in-play cards or minions with active
/// abilities in `req.window` cannot use them right now
/// (`Decision::unplayable_in_play`).
pub fn unplayable_in_play(
    e: &Engine,
    req: &DecisionRequest,
    shown: &[usize],
    names: &impl Names,
) -> Vec<zvtes_api::message::UnplayableInPlay> {
    use zvtes::cards::AbilitySource;
    use zvtes_api::ids::UnplayableReason as Ur;

    let st = &e.state;
    let seat = req.seat;
    let mut shown_sources = std::collections::HashSet::new();
    for &idx in shown {
        if let Some(Choice::UseAbility { source, .. }) = req.options.get(idx) {
            shown_sources.insert(*source);
        }
    }
    let mut legal_sources = std::collections::HashSet::new();
    for opt in &req.options {
        if let Choice::UseAbility { source, .. } = *opt {
            legal_sources.insert(source);
        }
    }

    let mut seen_copies = std::collections::HashSet::new();
    let mut out = Vec::new();

    for (ci, c) in st.cards.iter().enumerate() {
        let id = CardId(ci as u32);
        if !c.in_play || c.out_of_play || c.effect_only {
            continue;
        }
        let source = AbilitySource::Card(id);
        if shown_sources.contains(&source) {
            continue;
        }
        let Some(copy_id) = names.copy(*c.copy) else {
            continue;
        };
        if legal_sources.contains(&source) {
            if seen_copies.insert(copy_id) {
                out.push(zvtes_api::message::UnplayableInPlay {
                    copy: copy_id,
                    reason: Ur::HiddenBySmartPass,
                    condition: None,
                    source: None,
                    detail: None,
                    n: None,
                });
            }
            continue;
        }
        if let Some(diag) = e.explain_in_play_card(req, id) {
            if seen_copies.insert(copy_id) {
                out.push(zvtes_api::message::UnplayableInPlay {
                    copy: copy_id,
                    reason: map_unplayable_reason(diag.reason),
                    condition: diag.condition.map(map_unplayable_condition),
                    source: diag.source.map(|s| LIBRARY[s as usize].id),
                    detail: diag.detail,
                    n: diag.n,
                });
            }
        }
    }

    for (mi, v) in st.minions.iter().enumerate() {
        if !v.present() || v.owner != seat {
            continue;
        }
        let m = MinionId(mi as u32);
        let source = AbilitySource::Vampire(m);
        if shown_sources.contains(&source) {
            continue;
        }
        let Some(copy_id) = names.copy(minion_copy(st, mi)) else {
            continue;
        };
        if legal_sources.contains(&source) {
            if seen_copies.insert(copy_id) {
                out.push(zvtes_api::message::UnplayableInPlay {
                    copy: copy_id,
                    reason: Ur::HiddenBySmartPass,
                    condition: None,
                    source: None,
                    detail: None,
                    n: None,
                });
            }
            continue;
        }
        if let Some(diag) = e.explain_in_play_minion(req, m) {
            if seen_copies.insert(copy_id) {
                out.push(zvtes_api::message::UnplayableInPlay {
                    copy: copy_id,
                    reason: map_unplayable_reason(diag.reason),
                    condition: diag.condition.map(map_unplayable_condition),
                    source: diag.source.map(|s| LIBRARY[s as usize].id),
                    detail: diag.detail,
                    n: diag.n,
                });
            }
        }
    }

    out
}
