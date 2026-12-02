//! Options as data (docs/protocol.md §7): each engine `Choice` as its
//! `ChoiceKey` — what identifies it among the decision's options, by
//! card ids and copies, never by a position in a hand or a region.
//!
//! One derivation, two namings: a viewer's wire copies (the options a
//! seat is shown) or the engine's own (the record's keys).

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
use zvtes_api::message::{About, Due};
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

/// The viewer's numbers for an option told in an event: a card or minion
/// the viewer has not numbered yet (it came into play since the last
/// view, or came and went) numbered fresh, as the events name one
/// (`Numbering::name`); an uncontrolled vampire never (face down).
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

    /// A card in play: its KRCG id and copy; a lasting effect whose card
    /// is in the ash heap (Inner Essence) its id alone, as the view's
    /// marker names it.
    fn in_play(&self, c: CardId) -> CardRef {
        let k = &self.e.state.cards[c.index()];
        CardRef {
            id: Some(LIBRARY[k.card as usize].id),
            copy: (!k.effect_only).then(|| self.card(c)),
            from: None,
        }
    }

    /// The region an uncontrolled-slot index points into: the
    /// interrupt's seat's (a vampire of another Methuselah named), else
    /// the one a play's terms chose first (Undue Influence) or its
    /// player's prey's (Brainwash, Memory's Fading Glimpse), else the
    /// deciding seat's.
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
            // Undue Influence's chosen seat rides in `PlayTerms::ash`.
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

    /// A card in the deciding seat's hand (copies alike are one option):
    /// its KRCG id, and the card (or minion: Hukros) it is stored on when
    /// played from there.
    fn hand(&self, i: u8) -> CardRef {
        let (c, stored) = self.e.virtual_hand(self.seat)[i as usize];
        CardRef {
            id: Some(LIBRARY[c as usize].id),
            copy: None,
            // From a card in play; from the ash heap, no card (the key's
            // `zone` says it).
            // Hukros's: the minion they are on.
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
            // Khazar's Diary: the heap chosen first, any Methuselah's.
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
            | Interrupt::MayJoinCombat { .. }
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
    // Lenelle's exchange; Psychophagia's heap once chosen, Sudario
    // Refraction's own.
    if req.window == W::ActionExchange {
        return at(req.seat, Zone::AshHeap);
    }
    // Undele's referendum: its caller's heap.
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
            // Shock Troops: the player's hand.
            Terms::XHandCards(_) => at(p.seat, Zone::Hand),
            // Precision, Gramle: names without taking.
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
        // Luna Giovanni: the heap picked first; Prejudice: his prey's.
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

/// A play's terms naming any library card (Precision): its one `FindCard`
/// per name shown as one `name_card` option, answered with the card
/// (docs/protocol.md §7). Not its payer or Vidal Jarbeaux's requirement,
/// asked before the name under the same terms (`terms_request`).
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

/// A play's terms naming a card, taking none: its library or crypt card in
/// no zone (Precision, Gramle).
fn names_only(e: &Engine) -> bool {
    use zvtes::cards::Terms;
    e.play_terms().is_some_and(|p| {
        matches!(
            zvtes::cards::lookup(p.card).and_then(|d| d.modes[p.mode as usize].terms),
            Some(Terms::AnyCardName | Terms::NameInPlayOrAsh)
        )
    })
}

/// What taking `choice` does (docs/protocol.md §7): an ability's
/// effects, a play's mode's, each naming whom it applies to by copy; a
/// play choosing a second vampire after its target says its role; a
/// maneuver, the range it moves to.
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
        // The second vampire a play chooses (Toreador Grand Ball's).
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
                    // A lasting effect whose card is in the ash heap (Deploy
                    // the Hand's target counter, its burn): no copy.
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
        // Fleshforge Chamber: the card picked put on it, not discarded.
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
        // Hukros: the card picked put on him face down.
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
        // The strike a card granted for the round (Hunger of Marduk).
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
        // The votes a minion casts, with its prisci ballots (rules-qa 52.9).
        Choice::CastVotes { minion, favor } => {
            let mut out: Vec<Effect> = e
                .referendum()
                .map(|r| Effect {
                    n: Some(r.votes_cast(st, minion, favor) as i32),
                    favor: Some(favor),
                    ..Effect::new(EffectKind::Votes)
                })
                .into_iter()
                .collect();
            if let b @ 1.. = st.ballots(minion) {
                out.push(Effect {
                    n: Some(b as i32),
                    favor: Some(favor),
                    detail: Some("prisci_ballot".into()),
                    ..Effect::new(EffectKind::Votes)
                });
            }
            out
        }
        // The political action card's vote; Business Pressure's round: a
        // pool burned for its rate of votes.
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
        // A cost's terms: a card's counters, a vampire's own (Nergal, Jack)
        // reducing it.
        Choice::ResolveRider { .. } | Choice::ResolvePrinted { .. }
            if req.window == zvtes::decision::WindowLabel::PlayTerms
                && e.cost_terms().is_some() =>
        {
            vec![Effect::new(EffectKind::Cost)]
        }
        // A discard-phase unlock grant's blood: Fiendish Tongue's 1,
        // Crusade: Rome's none.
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

/// What a pass does by its window: ends the phase; in the block window,
/// declines to block for good (rules-qa 1.3), or, the seat's own attempt
/// pending, lets it stand: it blocks if it meets the stealth when the
/// round ends, else it is the decline (rules-qa 82.1).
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
        // The chosen gives the pool allocated to the others.
        (Choice::ChooseSeat(_), Term::ChooseSeat(_), R::MoveAllocatedFromChosen) => {
            vec![Effect {
                detail: Some("allocated".into()),
                ..chosen(EffectKind::Pool)
            }]
        }
        (Choice::ChooseSeat(_), Term::ChooseSeat(_), R::ChosenTakesChosenCard) => {
            vec![chosen(EffectKind::Steal)]
        }
        (Choice::ChooseCard(_), _, R::ChosenTakesChosenCard) => vec![Effect {
            on: Some(On::Card),
            ..Effect::new(EffectKind::Steal)
        }],
        // Montecalme: the chosen location burns, passed.
        (Choice::ChooseCard(_), _, R::BurnChosenCard) => vec![Effect {
            on: Some(On::Card),
            ..Effect::new(EffectKind::Burn)
        }],
        (Choice::ChooseSeat(_), Term::ChooseSeats { .. }, R::BurnChosen { base, .. }) => {
            vec![n(-(base as i32), chosen(EffectKind::Pool))]
        }
        (
            Choice::AllocateTo { n: a, .. },
            _,
            R::BurnAllocated | R::BurnAllocatedChosenGains(_) | R::LockChosenBurnAllocated,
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
        (Choice::ChooseMinion(_), _, R::Banish) => vec![Effect {
            to: Some(Zone::Removed),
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
        _ => Vec::new(),
    }
}

/// The second vampire a play chooses, of its clan (Toreador Grand Ball):
/// what it becomes.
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
        // Unity: on top of the library.
        (Interrupt::AshToLibraryTop { .. }, Choice::FindCard(c)) => vec![Effect {
            card: library(c),
            to: Some(Zone::Library),
            ..Effect::new(EffectKind::Move)
        }],
        // Ashur Tablets: to the hand, then into the library.
        (Interrupt::AshurPicks { to_library, .. }, Choice::FindCard(c)) => vec![Effect {
            card: library(c),
            to: Some(if to_library {
                Zone::Library
            } else {
                Zone::Hand
            }),
            ..Effect::new(EffectKind::Move)
        }],
        // Steely Tenacity, Lady Constancia: to the hand.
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
        // What the card does with its chosen vampire (Toreador Grand
        // Ball's two, Priority Contract's).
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
        // Leandro: no transfers in the next influence phase.
        (Interrupt::PoolOrNoTransfers { .. }, Choice::Pass) => vec![Effect {
            detail: Some("none_next_influence".into()),
            ..Effect::new(EffectKind::Transfers)
        }],
        // Auto-da-fé: the vampire burned unless its pool is paid.
        (Interrupt::PoolOrMinionBurned { minion, .. }, Choice::Pass) => vec![Effect {
            copy: Some(x.minion(minion)),
            ..Effect::new(EffectKind::Burn)
        }],
        // Guardian Ghoul: the location burned, or the ghoul instead (and
        // the location still, if emptied: LSJ 20001121).
        (Interrupt::MayBurnAllyForLocation { location, .. }, Choice::Pass) => vec![Effect {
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
        // Victor Pelletier: the price paid, the title it buys.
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
        (Interrupt::DistributeFrom { .. }, Choice::Slot(_)) => {
            vec![n(1, chosen(EffectKind::Blood))]
        }
        // Gilbert Duane: the chosen becomes Anarch; once chosen, a pass
        // gains 1 pool.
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

/// The vampire a play's blood range moves blood from: Villein's target
/// (to its Methuselah's pool), Grooming the Protégé's actor (to the
/// uncontrolled target).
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
                    // From the vampire it moves from (`blood_from`), to the
                    // uncontrolled target (Grooming the Protégé) or the pool.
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
                    // Jake Washington.
                    Some(E::BloodToTargetX) => vec![Effect {
                        on: Some(On::Target),
                        copy: Some(x.minion(target.minion())),
                        ..of(EffectKind::Blood, n)
                    }],
                    // King's Favor: between the vampires the card chose.
                    Some(E::MoveChosenBloodX) => vec![Effect {
                        detail: Some("chosen_blood".into()),
                        ..of(EffectKind::Blood, n)
                    }],
                    // Nehemiah.
                    Some(E::HandToBottomX) => vec![Effect {
                        to: Some(Zone::Library),
                        detail: Some("hand_to_bottom".into()),
                        ..of(EffectKind::Move, n)
                    }],
                    // Ilonka: from the acting minion's controller's hand.
                    Some(E::ActingControllerDiscardsAtRandom) => vec![Effect {
                        seat: e.action().map(|a| a.seat.0),
                        detail: Some("at_random".into()),
                        ..of(EffectKind::Discard, n)
                    }],
                    // Extremis Boon: from the card's controller.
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
                // The Vozhd: blood from the target to the host.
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
                // Constant Revolution: burned at random from the hand.
                Some(E::PoolOrRandomCardsPerCounter) => Effect {
                    detail: Some("hand_at_random".into()),
                    ..of(EffectKind::Burn, n)
                },
                // The Gate of Acheron: ash heap cards removed at random.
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
        // An interrupt's number (Victor Pelletier's price).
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

/// The card whose terms a terms decision chooses (`Decision::source`):
/// the action's card or what grants it, the card being played.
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
        _ => None,
    }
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
            I::MayBurnAllyForLocation { location, .. } => About {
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
            | I::MayJoinCombat { minion, .. }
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
                    P::Lock | P::LockReady => ("lock", None, None, None),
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
            // Hourglass of the Mind [tem]: to the library's top.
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
                // The card paying the Discipline its vampire lacks
                // (Infernal Familiar, Amulet of Temporal Perception).
                if p.paying {
                    return Some(About {
                        minion: p.actor.and_then(m),
                        detail: detail("grant_payer"),
                        ..a()
                    });
                }
                // Whether its vampire pays for a title it meets otherwise
                // (Matteus).
                if p.titling {
                    return Some(About {
                        minion: p.actor.and_then(m),
                        detail: detail("title_grant"),
                        ..a()
                    });
                }
                // The requirement its vampire meets once (Vidal Jarbeaux).
                if let Some(v) = p.meeting {
                    return Some(About {
                        minion: m(v),
                        detail: detail("meet_as"),
                        ..a()
                    });
                }
                let mode = zvtes::cards::lookup(p.card)?.modes.get(p.mode as usize)?;
                // A second vampire chosen (Toreador Grand Ball).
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
                    // From `minion` to `to` (Grooming the Protégé's
                    // uncontrolled vampire), else to the pool (Villein).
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
                    Terms::XBlood | Terms::XBloodWithinHand | Terms::XBloodIn { .. } => About {
                        detail: detail("x_blood"),
                        ..a()
                    },
                    Terms::XConvictions => About {
                        detail: detail("x_convictions"),
                        ..a()
                    },
                    Terms::UpToMargin(_) => About {
                        detail: detail("up_to_margin"),
                        ..a()
                    },
                    Terms::BoonPool => About {
                        detail: detail("boon_pool"),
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
                    Terms::OwnContestedVampire => About {
                        detail: detail("contested_vampire"),
                        ..a()
                    },
                    Terms::OwnContestedCard => About {
                        detail: detail("contested_card"),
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
                    Terms::EmployFromHand(_)
                    | Terms::EmployFromHandIgnoring(_)
                    | Terms::RecruitOrEmployFromHand
                    | Terms::StrikeFromHand(_) => About {
                        detail: detail("put_in_play"),
                        ..a()
                    },
                    Terms::CommandPicks => About {
                        detail: detail("command_picks"),
                        ..a()
                    },
                    Terms::HoldCardOfTarget => About {
                        detail: detail("hold_card"),
                        ..a()
                    },
                    _ => return None,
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
                // Fleshforge Chamber: the card put on it, not discarded.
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
                Terms::XPool => About {
                    detail: detail("x_pool"),
                    ..a()
                },
                Terms::XCounters | Terms::XCountersAboveTargetCapacity => About {
                    detail: detail("x_counters"),
                    ..a()
                },
                Terms::LifeFromTarget => About {
                    detail: detail("life_from_target"),
                    minion: m(target.minion()),
                    ..a()
                },
                Terms::AshCard => About {
                    detail: detail("ash_card"),
                    ..a()
                },
                Terms::DirectedHandCard | Terms::ActingHandCard(_) => About {
                    detail: detail("hand_card"),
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
                _ => return None,
            })
        }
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
            let mut cap = None;
            let (d, n, mm) = match (term, def.effect) {
                (Term::ChooseSeat(_), R::BurnAllocatedChosenGains(g)) => {
                    ("gains_pool", Some(g), None)
                }
                (Term::ChooseSeat(_), R::MoveAllocatedFromChosen) => ("gives_pool", None, None),
                (Term::ChooseSeat(_), R::ChosenTakesChosenCard) => ("takes_card", None, None),
                (Term::ChooseCard(_), R::ChosenTakesChosenCard) => {
                    ("card_changes_control", None, None)
                }
                (
                    Term::ChooseSeats { .. },
                    R::BurnChosen {
                        base,
                        young_bonus,
                        young_cap,
                    },
                ) => {
                    cap = Some(young_cap);
                    ("burn_chosen", Some(base), Some(base + young_bonus))
                }
                (Term::Allocate { .. }, R::BurnAllocated | R::BurnAllocatedChosenGains(_)) => {
                    ("burn_allocated", None, None)
                }
                (Term::Allocate { .. }, R::MoveAllocatedFromChosen) => {
                    ("move_allocated", None, None)
                }
                (Term::AllocatePerChosenWithCards { .. }, R::LockChosenBurnAllocated) => {
                    ("lock_burn_allocated", None, None)
                }
                (Term::ChooseMinions { .. }, R::Banish) => ("banish", None, None),
                (Term::ChooseAshCards { n, .. }, R::AshChosenToHand) => {
                    ("ash_to_hand", Some(n), None)
                }
                (Term::ChooseMinions { .. }, R::DamageChosen(d)) => {
                    ("damage_chosen", Some(d), None)
                }
                (Term::ChooseMinions { max, .. }, R::Expel) => ("expel", Some(max), None),
                (Term::ChooseMinions { .. }, R::PutOnChosen { .. }) => {
                    ("put_on_chosen", None, None)
                }
                (Term::ChooseMinions { .. }, R::LockChosenBurnAllocated) => {
                    ("lock_chosen", None, None)
                }
                (Term::ChooseClan, R::GainPerClanVampire) => ("gain_per_clan", None, None),
                // Praxis Solomon: the contested card the step is for, by name
                // (face down).
                (Term::ChooseYielderPerContest, R::ChosenSeatsYield) => {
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
                _ => return None,
            };
            Some(About {
                detail: detail(d),
                n,
                m: mm,
                cap,
                seat: chosen,
                ..a()
            })
        }
        _ => None,
    }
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
        | Choice::GainStrength
        | Choice::EndCombat
        | Choice::CancelCombat => k.actor = combatant(),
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
            // Spiritual Guidance, a conviction: played from the ash heap;
            // Vestgeir, Reality Mirror: from another Methuselah's.
            if let Some(f) = from.filter(|&f| zvtes::state::from_ash(f)) {
                k.zone = Some(ZoneRef {
                    seat: zvtes::state::others_ash(f)
                        .or_else(|| zvtes::state::mirrored_ash(f))
                        .unwrap_or(req.seat)
                        .0,
                    zone: Zone::AshHeap,
                });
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
        // The Great Beast's Disciplines: the one this slot of the list is.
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
            // A crypt search takes it from the crypt; Legacy's merge from
            // the crypt if there.
            let crypt = match e.interrupt() {
                Some(Interrupt::CryptSearch { .. }) => true,
                Some(
                    Interrupt::BaseSearch { seat, .. } | Interrupt::PutInPlaySearch { seat, .. },
                ) => e.state.seats[seat.index()].crypt.contains(&c),
                _ => false,
            };
            // Else the ash heap it is taken from, another seat's too
            // (Shroud of Decay: the prey's); a name only, none (Gramle).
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
        Choice::Withdraw { .. } => K::Withdraw,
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
