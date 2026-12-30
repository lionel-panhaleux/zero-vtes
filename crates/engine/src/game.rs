//! The decision-request engine: flow states, the run/choose loop with
//! window elision (DESIGN §4.3), turn structure, ousting and scoring. Phase
//! and window logic lives in the sibling modules (`actions`, `contests`,
//! `influence`, `referendum`), which extend `Engine`.

use crate::actions::ActionCtx;
use crate::cards::{self, Hook, PlayCtx};
use crate::combat::CombatCtx;
use crate::copies::{CopyCounter, Untracked};
use crate::crypt::PRECONS;
use crate::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use crate::decks::{expand, CardList, Deck};
use crate::draws::Interrupt;
use crate::ids::{MinionId, SeatId};
use crate::influence::transfers_for_turn;
use crate::notes::{Cause, Rule, Source};
use crate::plays::{HookAt, PendingPlay};
use crate::referendum::ReferendumCtx;
use crate::rng::GameRng;
use crate::state::{
    CardId, Expiry, GameState, Minion, MinionKind, Release, Seat, UncontrolledSlot, HAND_SIZE,
    START_POOL, UNCONTROLLED_START,
};
use crate::window::OrderedWindow;

/// Time-limit stand-in in player turns (owner, 2026-09-02: a tournament game
/// rarely exceeds 20 rounds), checked at the turn boundary; training tables
/// draw their own (60–90, owner 2026-09-28: `crates/py`).
pub const TURN_LIMIT: u32 = 100;

/// One contested object of the active seat, resolved during its unlock
/// phase (rulebook "Contested Cards" / "Contested Titles").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Contest {
    Card(MinionId),
    Title(MinionId),
    /// A unique library card in play (rulebook "Contested Cards").
    Library(CardId),
}

/// Mandatory unlock-phase effect the active seat must settle in chosen
/// order (spec §1.1.2; spec §5.2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    Rider(CardId),
    /// Printed vampire unlock-phase rider.
    Printed(crate::ids::MinionId),
    Contest(Contest),
}

/// Standing replacement of a minion's burn (`Engine::burn_replacements`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurnReplacement {
    /// Burning minion's own printed replacement.
    Own,
    /// Card in play stealing an ally instead of burning.
    Book(CardId),
    /// Card in play removing a prey's minion instead of burning.
    Remover(CardId),
    /// Card in play removing its vampire and same-named copies.
    Forgotten(CardId),
}

impl BurnReplacement {
    pub(crate) fn choice(self, minion: crate::ids::MinionId) -> crate::decision::Choice {
        match self {
            Self::Own => crate::decision::Choice::ResolvePrinted { minion },
            Self::Book(c) | Self::Remover(c) | Self::Forgotten(c) => {
                crate::decision::Choice::ResolveRider { card: c.0 }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Flow {
    MasterPhase,
    /// Numeric terms of a play, chosen as announced (spec §3.1.1).
    PlayTerms {
        ctx: PlayCtx,
        resume: Box<Flow>,
    },
    /// Cost reductions announced with a card (`pending`: counter source
    /// awaiting its count).
    CostTerms {
        ctx: PlayCtx,
        resume: Box<Flow>,
        pending: Option<crate::state::CardId>,
        then: crate::plays::CostThen,
    },
    /// As-played windows of pending plays, innermost last; resumes `resume`
    /// once empty.
    AsPlayed {
        stack: Vec<PendingPlay>,
        resume: Box<Flow>,
    },
    /// In-play ability terms chosen one at a time before resolving.
    AbilityTerms {
        source: crate::cards::AbilitySource,
        ability: u8,
        target: crate::cards::Target,
        seat: SeatId,
        /// Minion using the ability, if any.
        user: Option<MinionId>,
        picked: Vec<u8>,
        /// Ash heap picked for `Terms::RemoveFromAnyAsh`.
        heap: Option<SeatId>,
        resume: Box<Flow>,
    },
    /// Impulse rotation (`WindowLabel::PhaseImpulse`): closes `resume` when
    /// `closing` (rules-qa 7.9), or rotates between minion-phase actions
    /// before resuming `Flow::MinionPhase` (ANK 20210608; spec §2.1.3).
    PhaseRotation {
        resume: Box<Flow>,
        window: OrderedWindow,
        closing: bool,
    },
    /// Mandatory rider choices: `left` units for active seat, then `resume`.
    RiderTerms {
        card: CardId,
        left: u8,
        resume: Box<Flow>,
    },
    Abilities {
        window: OrderedWindow,
        pending: Vec<Pending>,
        /// Edge pool gained this phase (Edge stays).
        edge_taken: bool,
    },
    MinionPhase,
    /// Another seat's vampire acts in active seat's minion phase (rules-qa
    /// 49.6).
    CogAction {
        seat: SeatId,
        minion: MinionId,
    },
    /// Equip-from-minion terms: equipment `minion` takes from `giver`.
    ActionTerms {
        minion: MinionId,
        giver: MinionId,
        picked: Vec<CardId>,
    },
    /// Successful action's library search at resolution (spec §1.14.1).
    LibrarySearch {
        minion: MinionId,
        /// Filters found equipment must match.
        equip: &'static [crate::cards::CardFilter],
        /// Move matching card to hand (`bool`: reveal to all) instead of equip.
        to_hand: Option<(crate::cards::CardFilter, bool)>,
        free: bool,
        /// Place master archetype on `minion`.
        archetype: bool,
        /// Also search hand, offering equipment via `EmployFromHand`.
        hand: bool,
        /// Put matching card in play (paid); empty otherwise.
        in_play: &'static [crate::cards::CardFilter],
    },
    /// Exchange action terms: ash card first, then hand card.
    Exchange {
        ash: Option<u16>,
    },
    Action,
    Combat,
    /// Blocked leave-torpor: blocker may diablerise actor (rulebook "Leave
    /// Torpor").
    TorporBlock,
    /// Unblocked rescue: split 2-blood cost at resolution.
    RescueCost,
    /// Referendum under way (`Engine::referendum`: blood hunt or political).
    Referendum,
    Influence {
        left: u8,
    },
    Discard,
    /// Deferred post-scene-end continuation (`run_stepping` yields before it).
    SceneResume(Box<SceneResume>),
    GameOver,
}

#[derive(Clone, Debug)]
pub(crate) enum SceneResume {
    NextTurn(Phase),
    FinishNextTurn(Phase),
    QueuedCombat,
    AfterResolutionCombat,
    HuntedCombat,
    NextCombat(Box<PendingCombat>),
}

#[derive(Clone, Debug)]
pub(crate) enum PendingCombat {
    Psyche(crate::actions::PsycheNext),
    Coordinate {
        m: MinionId,
        opposing: MinionId,
        i: usize,
        at_resolution: bool,
        after_resolution: bool,
        queued: bool,
        maneuver: bool,
        bar: crate::cards::FirstRoundBar,
    },
    Illusion {
        m: MinionId,
        opposing: MinionId,
        i: usize,
        at_resolution: bool,
        after_resolution: bool,
        queued: bool,
    },
    Redirect {
        m: MinionId,
        opposing: MinionId,
        at_resolution: bool,
        after_resolution: bool,
        queued: bool,
    },
}

impl Flow {
    /// Inner phase/flow behind any open terms or rotation frames.
    pub(crate) fn resumed(&self) -> &Flow {
        match self {
            Flow::PlayTerms { resume, .. }
            | Flow::CostTerms { resume, .. }
            | Flow::AsPlayed { resume, .. }
            | Flow::AbilityTerms { resume, .. }
            | Flow::PhaseRotation { resume, .. }
            | Flow::RiderTerms { resume, .. } => resume.resumed(),
            f => f,
        }
    }
}

/// The turn's phases (rulebook "Turn Sequence"), plus the game's end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    Unlock,
    Master,
    Minion,
    Influence,
    Discard,
    Over,
}

pub enum Step {
    Decision(DecisionRequest),
    /// Final VPs per seat, in half-point units.
    Over(Vec<u32>),
}

/// Result of `Engine::run_stepping`: includes opt-in scene-end yields.
pub enum RunStep {
    Decision(DecisionRequest),
    SceneEnd,
    Over(Vec<u32>),
}

/// Cloneable: search (perft, rollouts) branches on copies.
#[derive(Clone)]
pub struct Engine {
    pub state: GameState,
    /// Chosen option indices for real (non-elided) decisions only.
    pub log: Vec<usize>,
    pub decisions: u64,
    /// The time limit, in player turns (`TURN_LIMIT` by default): the game
    /// ends at the turn boundary once `state.turn` reaches it.
    pub time_limit: u32,
    pub(crate) flow: Flow,
    pub(crate) action: Option<ActionCtx>,
    pub(crate) combat: Option<CombatCtx>,
    pub(crate) referendum: Option<ReferendumCtx>,
    /// Play resolution ousted its seat; do not resume its phase.
    pub(crate) ousted_during_play: bool,
    /// Set while `as_played_advance` resolves a nested play so replacements
    /// and extra draws defer until the window closes (excludes interrupts
    /// and plays canceled as announced).
    pub(crate) in_as_played: bool,
    /// Extra draws held until an as-played window closes.
    pub(crate) window_draws: Vec<(SeatId, crate::draws::DrawSource, bool, u32)>,
    /// Minion burns from resolving action card effects, folded into
    /// `ActionCtx::burned_owners` (ANK 20220507).
    pub(crate) card_burns: Option<Vec<(SeatId, crate::crypt::Title, Option<u8>)>>,
    /// Next card entering play skips library contests.
    pub(crate) uncontested_entry: bool,
    /// Play being opened before as-played window (keeps canceled plays in
    /// copy census).
    pub(crate) opening: Option<crate::cards::PlayCtx>,
    /// Interrupt choices served in order before any other decision (`draws`).
    pub(crate) interrupts: Vec<Interrupt>,
    /// Pending ousts waiting on `Window::Ousting` plays (`ousting`).
    pub(crate) ousting: Option<crate::ousting::Ousting>,
    /// Pool burns waiting on acting seat's order (`Interrupt::BurnOrder`).
    pub(crate) burn_order: Option<crate::ousting::BurnOrder>,
    /// Set during `lost_together` so pool burns wait until the event ends.
    pub(crate) burns_collected: bool,
    /// Minions picked so far for `Interrupt::PurgePick`, torpored together.
    pub(crate) purge_picks: Vec<MinionId>,
    /// Cards moved in leg 1 of `Interrupt::MoveBetween`, excluded from leg 2.
    pub(crate) move_between_moved: Vec<CardId>,
    /// Secret picks for `Interrupt::SecretNumber`, hidden from views.
    pub(crate) secret_numbers: Vec<(SeatId, u8)>,
    /// Guesses for `Interrupt::GuessNumber`: `(target_seat, number)`.
    pub(crate) guesses: Vec<(SeatId, u8)>,
    /// Most recent action outcome (tests).
    pub last_outcome: Option<crate::actions::Outcome>,
    /// Ordered narrator log (`take_notes` drains it; `None` by default).
    pub notes: Option<Vec<crate::notes::Note>>,
    /// Set when an action, combat, or referendum ends (`run_stepping` yields).
    pub(crate) scene_ended: bool,
    /// True only while executing `run_stepping` or `choose_stepping`.
    pub(crate) yield_scenes: bool,
    /// Deferred `as_played_closed()` awaiting `Flow::SceneResume` completion.
    pub(crate) deferred_as_played_close: bool,
    /// Closed combat summaries outside `GameState` so state hashes stay
    /// unchanged.
    pub combat_outcomes: Option<Vec<crate::combat::CombatOutcome>>,
    pub(crate) noted: Option<Box<crate::notes::Ledger>>,
    pub(crate) cause: Option<crate::notes::Cause>,
    /// Interrupts tagged with the cause under which they were queued.
    pub(crate) interrupt_causes: Vec<(Interrupt, Option<crate::notes::Cause>)>,
    /// Failed short block attempts recorded for pre-rules-qa 82.1 record
    /// readers (`None` by default).
    pub short_declines: Option<Vec<Vec<Reasked>>>,
    /// Lone-Pass windows elided by `run`, for pre-spec §1.1.3 record
    /// readers (`None` by default).
    pub elided_passes: Option<Vec<(SeatId, WindowLabel)>>,
    /// Strikes note held until a first strike's opponent strike resolves.
    pub(crate) held_note: Option<crate::combat::CombatNote>,
    /// Insertion index and drain count for `held_note`.
    pub(crate) held_at: Option<(usize, u64)>,
    pub(crate) notes_drained: u64,
    /// Per-(seat, zone) keyed ChaCha8 sub-streams (or legacy SplitMix64 for
    /// pre-2.42 records).
    pub(crate) rng: GameRng,
    /// Last `HISTORY` public choices, oldest first (obs V2).
    pub history: std::collections::VecDeque<Event>,
    /// Last `REVEALS` public reveals with game turn, oldest first (obs V4).
    pub reveals: std::collections::VecDeque<(u32, Reveal)>,
    /// Per-seat public play counts (`profile`).
    pub profiles: Vec<crate::profile::Profile>,
    #[cfg(feature = "snapshot")]
    pub(crate) capture_checkpoints: bool,
    #[cfg(feature = "snapshot")]
    pub(crate) pending_checkpoints: Vec<crate::snapshot::TurnSnapshot>,
}

pub const HISTORY: usize = 32;

pub const REVEALS: usize = 8;

/// Public choice with turn and resolved card id (hand indices are dead once
/// the card leaves hand).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Event {
    pub seat: SeatId,
    pub turn: u32,
    pub choice: Choice,
    pub card: Option<u16>,
}

/// True if every seat sees `c` and its parameters (excludes searches,
/// draws, hidden zones, and `Pass`).
pub fn public_choice(c: &Choice) -> bool {
    use Choice::*;
    matches!(
        c,
        BurnEdge
            | WithdrawFromGame
            | PayContest(_)
            | YieldContest(_)
            | Play { .. }
            | UseAbility { .. }
            | ResolveRider { .. }
            | ResolvePrinted { .. }
            | BurnInPlay { .. }
            | BurnPool
            | BurnBloodFrom { .. }
            | Discard(_)
            | TakeEquipment { .. }
            | TakeAction { .. }
            | DeclareBlock { .. }
            | PayRescue { .. }
            | CastVotes { .. }
            | CastEdge { .. }
            | CastCardVote { .. }
            | CastGrantedVotes { .. }
            | BurnForVote { .. }
            | AllocateTo { .. }
            | ChooseSeat(_)
            | ChooseMinion(_)
            | ChooseClan(_)
            | ChooseCircle(_)
            | ChooseDiscipline(_)
            | ChooseCard(_)
            | AllocateToCard { .. }
            | Transfer { .. }
            | Withdraw { .. }
            | InfluenceOut { .. }
            | Merge { .. }
            | HandStrike
            | UseManeuver
            | UsePress
            | UsePrevent
            | PayBlockToll
            | PayToCancel
            | StrikeCombatEnds
            | RoundStrike { .. }
            | TakeDamageAfterResolution
            | TorporAfterResolution
            | CommittedStrike
            | BurnWeaponStrike { .. }
            | BurnBloodForIntercept { .. }
            | UnlockForBlood { .. }
            | UnlockInfernal { .. }
            | ContinueAction
            | GainStrength
            | EndCombat
            | BurnBloodToAvoid
            | BurnCorruptionToFail { .. }
            | BurnCorruptionToUnlock { .. }
            | Diablerise
            | CancelCombat
    )
}

/// A card an effect revealed to every Methuselah, from `seat`'s crypt or
/// library (its index in the crypt or library table): public that moment,
/// wherever it goes after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Reveal {
    pub seat: SeatId,
    pub card: u16,
    pub crypt: bool,
}

/// Cards looked at (for `viewer` only; hand peeks end with the action).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub viewer: SeatId,
    pub seat: SeatId,
    pub cards: Vec<u16>,
    pub zone: LookedZone,
}

/// Zone of a `Look` (library/crypt ordered top first).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookedZone {
    Hand,
    Library,
    Crypt,
    /// Uncontrolled slot card (crypt, or banished created vampire's own).
    Uncontrolled {
        crypt: bool,
    },
}

/// Seat reasked by a pre-rules-qa 82.1 engine after a failed short block
/// attempt (`Engine::short_declines`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reasked {
    pub seat: SeatId,
    /// Only futile attempts offered (not asked before rules-qa 73.8).
    pub futile: bool,
}

/// Finished play for narrator (canceled plays still enter ash heap, spec
/// §1.8.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayNote {
    pub seat: SeatId,
    pub card: u16,
    pub copy: crate::copies::CopyId,
    pub mode: u8,
    pub actor: Option<crate::ids::MinionId>,
    pub target: crate::cards::Target,
    pub canceled: bool,
    pub no_effect: bool,
    /// Range before effects resolve (maneuvers may alter/end combat).
    pub range: Option<crate::combat::Range>,
}

impl Engine {
    /// Spend "once each turn" play-as-vampire grant on resolution or
    /// cancellation (LSJ 20080205-2).
    pub(crate) fn spend_turn_grant(&mut self, ctx: &crate::cards::PlayCtx) {
        if let Some(m) = ctx.actor {
            if crate::cards::plays_card_as_vampire(&self.state, m, ctx.card, ctx.mode as usize)
                .is_some_and(|g| g.once_per_turn)
            {
                self.state.minions[m.index()].as_vampire_turn.0 = Some(self.state.turn);
            }
        }
    }

    pub(crate) fn note_play(
        &mut self,
        ctx: &crate::cards::PlayCtx,
        canceled: bool,
        no_effect: bool,
    ) {
        // Spend any "once each combat" play-as-vampire grant.
        if let Some(m) = ctx.actor {
            if crate::cards::plays_card_as_vampire(&self.state, m, ctx.card, ctx.mode as usize)
                .is_some_and(|g| g.once_per_combat)
            {
                self.state.minions[m.index()].as_vampire_spent = true;
            }
        }
        if canceled {
            self.spend_turn_grant(ctx);
        }
        self.push_note(crate::notes::Note::Play(PlayNote {
            seat: ctx.seat,
            card: ctx.card,
            copy: *ctx.copy,
            mode: ctx.mode,
            actor: ctx.actor,
            target: ctx.target,
            canceled,
            no_effect,
            range: self.combat.as_ref().map(|c| c.range),
        }));
    }

    pub(crate) fn reveal_top(&mut self, seat: SeatId, crypt: bool) {
        let zone = &self.state.seats[seat.index()];
        let top = if crypt {
            zone.crypt.last()
        } else {
            zone.library.last()
        };
        if let Some(&card) = top {
            self.reveal(seat, card, crypt);
        }
    }

    /// Grant `viewer` hand visibility until action ends and note `Look`.
    pub(crate) fn peek(&mut self, viewer: SeatId, seat: SeatId) {
        self.state.peeks.push((viewer, seat));
        if self.notes.is_some() {
            let cards = self.state.seats[seat.index()].hand.to_vec();
            self.push_note(crate::notes::Note::Look(Look {
                viewer,
                seat,
                cards,
                zone: LookedZone::Hand,
            }));
        }
    }

    /// Grant `viewer` hand visibility until turn ends and note `Look`.
    pub(crate) fn peek_this_turn(&mut self, viewer: SeatId, seat: SeatId) {
        if !self.state.turn_peeks.0.contains(&(viewer, seat)) {
            self.state.turn_peeks.0.push((viewer, seat));
        }
        self.peek(viewer, seat);
    }

    /// Note `viewer` looking at top `n` cards of `seat`'s library.
    pub(crate) fn look_library_top(&mut self, viewer: SeatId, seat: SeatId, n: u8) {
        if self.notes.is_some() {
            let cards = self.state.seats[seat.index()]
                .library
                .iter()
                .rev()
                .take(n as usize)
                .copied()
                .collect();
            self.push_note(crate::notes::Note::Look(Look {
                viewer,
                seat,
                cards,
                zone: LookedZone::Library,
            }));
        }
    }

    pub(crate) fn reveal(&mut self, seat: SeatId, card: u16, crypt: bool) {
        let r = Reveal { seat, card, crypt };
        if self.reveals.len() == REVEALS {
            self.reveals.pop_front();
        }
        self.reveals.push_back((self.state.turn, r));
        self.push_note(crate::notes::Note::Reveal(r));
    }

    /// A new game: each seat gets a random full-size V5 precon (rulebook
    /// "Setup", as [`Engine::with_decks`]).
    pub fn new(seed: u64, n_seats: usize) -> Self {
        assert!((2..=6).contains(&n_seats));
        let mut rng = GameRng::new(seed as u128, n_seats);
        let mut copies = CopyCounter::default();
        let seats = (0..n_seats)
            .map(|i| {
                let precon = rng.effect().below(PRECONS.len());
                Self::seat_from(
                    &mut rng,
                    SeatId(i as u8),
                    &mut copies,
                    &Deck::precon(precon),
                )
            })
            .collect();
        Self::from_seats(rng, copies, seats)
    }

    /// A new game with these decks, one per seat in seating order
    /// (rulebook "Setup").
    pub fn with_decks(seed: u64, decks: &[Deck]) -> Self {
        let lists: Vec<_> = decks.iter().map(|d| (d.crypt, d.library)).collect();
        Self::with_lists(seed, &lists)
    }

    /// As [`Engine::with_decks`], from decklists that need not be static
    /// (a decklist a client submits): per seat, crypt and library as
    /// (CRYPT / LIBRARY index, copies).
    pub fn with_lists(seed: u64, lists: &[(CardList, CardList)]) -> Self {
        Self::with_lists_128(seed as u128, lists)
    }

    /// As [`Engine::with_lists`], from a 128-bit seed using per-(seat, zone)
    /// keyed ChaCha8 sub-streams.
    pub fn with_lists_128(seed: u128, lists: &[(CardList, CardList)]) -> Self {
        assert!((2..=6).contains(&lists.len()));
        let mut rng = GameRng::new(seed, lists.len());
        let mut copies = CopyCounter::default();
        let seats = lists
            .iter()
            .enumerate()
            .map(|(i, &(crypt, library))| {
                Self::seat_from_lists(
                    &mut rng,
                    SeatId(i as u8),
                    &mut copies,
                    expand(crypt),
                    expand(library),
                )
            })
            .collect();
        Self::from_seats(rng, copies, seats)
    }

    /// Legacy single-stream SplitMix64 deal for pre-2.42 record replay.
    pub fn with_lists_legacy(seed: u64, lists: &[(CardList, CardList)]) -> Self {
        assert!((2..=6).contains(&lists.len()));
        let mut rng = GameRng::legacy(seed);
        let mut copies = CopyCounter::default();
        let seats = lists
            .iter()
            .enumerate()
            .map(|(i, &(crypt, library))| {
                Self::seat_from_lists(
                    &mut rng,
                    SeatId(i as u8),
                    &mut copies,
                    expand(crypt),
                    expand(library),
                )
            })
            .collect();
        Self::from_seats(rng, copies, seats)
    }

    fn seat_from(rng: &mut GameRng, seat: SeatId, copies: &mut CopyCounter, deck: &Deck) -> Seat {
        Self::seat_from_lists(rng, seat, copies, deck.crypt_cards(), deck.library_cards())
    }

    /// A seat dealt from its decklists: copies numbered in the lists'
    /// order (`copies`), then crypt and library shuffled.
    fn seat_from_lists(
        rng: &mut GameRng,
        seat: SeatId,
        copies: &mut CopyCounter,
        crypt: Vec<u16>,
        library: Vec<u16>,
    ) -> Seat {
        let mut crypt = copies.number(crypt);
        let mut library = copies.number(library);
        crypt.shuffle(rng.crypt(seat));
        let uncontrolled = (0..UNCONTROLLED_START)
            .map(|_| {
                let (card, copy) = crypt.take_top().expect("crypt larger than initial draw");
                UncontrolledSlot {
                    card,
                    copy: Untracked(copy),
                    counters: 0,
                    banished: None,
                }
            })
            .collect();
        library.shuffle(rng.library(seat));
        let hand = library.take_from(library.len() - HAND_SIZE);
        Seat {
            pool: START_POOL,
            crypt,
            uncontrolled,
            library,
            hand,
            ..Default::default()
        }
    }

    pub(crate) fn shuffle_library(&mut self, seat: SeatId) {
        self.state.seats[seat.index()]
            .library
            .shuffle(self.rng.library(seat));
    }

    pub(crate) fn shuffle_library_top(&mut self, seat: SeatId, n: usize) {
        self.state.seats[seat.index()]
            .library
            .shuffle_top(n, self.rng.library(seat));
    }

    pub(crate) fn shuffle_crypt(&mut self, seat: SeatId) {
        self.state.seats[seat.index()]
            .crypt
            .shuffle(self.rng.crypt(seat));
    }

    fn from_seats(rng: GameRng, copies: CopyCounter, seats: Vec<Seat>) -> Self {
        let format = match seats.len() {
            2 => crate::state::Format::TwoPlayer,
            _ => crate::state::Format::Standard,
        };
        let n = seats.len();
        let mut engine = Self {
            state: GameState {
                format,
                seats,
                copy_counter: Untracked(copies),
                printable: Untracked(Some([0; 4])),
                ..Default::default()
            },
            log: Vec::new(),
            decisions: 0,
            time_limit: TURN_LIMIT,
            flow: Flow::GameOver, // replaced by start_turn
            action: None,
            card_burns: None,
            uncontested_entry: false,
            combat: None,
            referendum: None,
            ousted_during_play: false,
            in_as_played: false,
            window_draws: Vec::new(),
            opening: None,
            interrupts: Vec::new(),
            ousting: None,
            burn_order: None,
            burns_collected: false,
            purge_picks: Vec::new(),
            move_between_moved: Vec::new(),
            secret_numbers: Vec::new(),
            guesses: Vec::new(),
            rng,
            last_outcome: None,
            notes: None,
            scene_ended: false,
            yield_scenes: false,
            deferred_as_played_close: false,
            combat_outcomes: None,
            noted: None,
            cause: None,
            interrupt_causes: Vec::new(),
            short_declines: None,
            elided_passes: None,
            held_note: None,
            held_at: None,
            notes_drained: 0,
            history: Default::default(),
            reveals: Default::default(),
            profiles: vec![Default::default(); n],
            #[cfg(feature = "snapshot")]
            capture_checkpoints: false,
            #[cfg(feature = "snapshot")]
            pending_checkpoints: Vec::new(),
        };
        engine.start_turn(engine.state.active);
        engine
    }

    #[cfg(feature = "snapshot")]
    pub fn enable_checkpoints(&mut self) {
        self.capture_checkpoints = true;
    }

    #[cfg(feature = "snapshot")]
    pub fn take_checkpoints(&mut self) -> Vec<crate::snapshot::TurnSnapshot> {
        std::mem::take(&mut self.pending_checkpoints)
    }

    #[cfg(feature = "snapshot")]
    pub fn clear_checkpoints(&mut self) {
        self.pending_checkpoints.clear();
    }

    /// Restore an engine at a turn's Unlock boundary from a serialized
    /// [`crate::snapshot::TurnSnapshot`].
    #[cfg(feature = "snapshot")]
    pub fn from_snapshot(mut snap: crate::snapshot::TurnSnapshot) -> Self {
        let n = snap.state.seats.len();
        // Recompute `printable` from the current engine's vampire definitions
        // so cross-version `Stat` enum shifts never hide a printed stat.
        let mut printable = Some([0u64; 4]);
        for m in &snap.state.minions {
            if let Some(card) = m.crypt_card() {
                crate::cards::widen(&mut printable, card);
            }
            if let Some(base) = m.merged {
                crate::cards::widen(&mut printable, base);
            }
        }
        snap.state.printable = crate::copies::Untracked(printable);
        let profiles = if snap.profiles.len() == n {
            snap.profiles
        } else {
            vec![Default::default(); n]
        };
        let mut engine = Self {
            state: snap.state,
            log: vec![0; snap.decision as usize],
            decisions: snap.decisions,
            time_limit: snap.time_limit,
            flow: Flow::GameOver,
            action: None,
            card_burns: None,
            uncontested_entry: false,
            combat: None,
            referendum: None,
            ousted_during_play: false,
            in_as_played: false,
            window_draws: Vec::new(),
            opening: None,
            interrupts: Vec::new(),
            ousting: None,
            burn_order: None,
            burns_collected: false,
            purge_picks: Vec::new(),
            move_between_moved: Vec::new(),
            secret_numbers: Vec::new(),
            guesses: Vec::new(),
            rng: snap.rng,
            last_outcome: None,
            notes: None,
            scene_ended: false,
            yield_scenes: false,
            deferred_as_played_close: false,
            combat_outcomes: None,
            noted: None,
            cause: None,
            interrupt_causes: Vec::new(),
            short_declines: None,
            elided_passes: None,
            held_note: None,
            held_at: None,
            notes_drained: 0,
            history: snap.history,
            reveals: snap.reveals,
            profiles,
            capture_checkpoints: false,
            pending_checkpoints: Vec::new(),
        };
        engine.start_turn(snap.next_seat);
        engine
    }

    /// Clone for determinized search rollouts (`B5`): scrubs hidden zones to
    /// `viewer`'s legal view, reseeds RNG, clears private scratch buffers, and
    /// enables `combat_outcomes`.
    pub fn rollout_clone(&self, viewer: SeatId, seed: u64) -> Self {
        let mut sim = self.clone();
        sim.state = self.state.legal_view(viewer);
        sim.rng = GameRng::new(seed as u128, sim.state.seats.len());
        sim.log.clear();
        sim.secret_numbers.clear();
        sim.guesses.clear();
        sim.notes = None;
        sim.noted = None;
        sim.cause = None;
        sim.interrupt_causes.clear();
        sim.short_declines = None;
        sim.elided_passes = None;
        sim.held_note = None;
        sim.held_at = None;
        sim.notes_drained = 0;
        sim.combat_outcomes = Some(Vec::new());
        // Scrub unplayed hidden hand cards outside `GameState::legal_view`.
        if let Some(a) = &mut sim.action {
            if a.seat != viewer && !self.state.hand_visible_to(a.seat, viewer) {
                a.exchange = None;
                if a.lobby.is_some() && !a.named_played {
                    a.card = None;
                }
            }
            if let Some(p) = &mut a.card {
                p.named = p.visible_named(&self.state, viewer);
            }
            if let Some(l) = &mut a.lobby {
                if !a.named_played {
                    l.named = l.visible_named(&self.state, viewer);
                }
            }
        }
        if let Some(p) = &mut sim.opening {
            p.named = p.visible_named(&self.state, viewer);
        }
        fn scrub_flow(flow: &mut Flow, state: &GameState, viewer: SeatId) {
            match flow {
                Flow::PlayTerms { ctx, resume } | Flow::CostTerms { ctx, resume, .. } => {
                    ctx.named = ctx.visible_named(state, viewer);
                    scrub_flow(resume, state, viewer);
                }
                Flow::AsPlayed { stack, resume } => {
                    for p in stack {
                        p.ctx.named = p.ctx.visible_named(state, viewer);
                    }
                    scrub_flow(resume, state, viewer);
                }
                Flow::AbilityTerms { resume, .. }
                | Flow::PhaseRotation { resume, .. }
                | Flow::RiderTerms { resume, .. } => scrub_flow(resume, state, viewer),
                _ => {}
            }
        }
        scrub_flow(&mut sim.flow, &self.state, viewer);
        #[cfg(feature = "snapshot")]
        {
            sim.capture_checkpoints = false;
            sim.pending_checkpoints.clear();
        }
        sim
    }

    /// Reseed the engine RNG for a determinized rollout clone (`B5`).
    pub fn reseed(&mut self, seed: u64) {
        self.rng = GameRng::new(seed as u128, self.state.seats.len());
    }

    /// Test fixture: `n_seats` empty seats, at seat 0's minion phase on
    /// turn 1 (populate with [`Engine::add_minion`] and hands), under the
    /// standard rules whatever the seats (`state.format` to change).
    pub fn bare(n_seats: usize) -> Self {
        Self::bare_seeded(0, n_seats)
    }

    /// As `bare`, from a chosen seed: random effects (a coin flip, a random
    /// discard) differ per seed.
    pub fn bare_seeded(seed: u64, n_seats: usize) -> Self {
        let mut e = Self::new(seed, n_seats);
        for seat in &mut e.state.seats {
            seat.crypt.clear();
            seat.uncontrolled.clear();
            seat.library.clear();
            seat.hand.clear();
        }
        e.state.printable = Untracked(None);
        e.flow = Flow::MinionPhase;
        e.state.in_minion_phase = true;
        e.state.format = crate::state::Format::Standard;
        e
    }

    /// Test fixture: put vampire/imbued `card` (CRYPT index) into play for
    /// `owner`; contests are *not* entered (use [`Engine::stage_contests`]).
    pub fn add_minion(&mut self, owner: SeatId, card: u16, blood: u8, in_torpor: bool) -> MinionId {
        let kind = if crate::crypt::CRYPT[card as usize].imbued {
            MinionKind::Imbued(card)
        } else {
            MinionKind::Vampire(card)
        };
        self.state.minions.push(Minion {
            in_torpor,
            ..Minion::new(owner, kind, blood)
        });
        crate::cards::widen(&mut self.state.printable.0, card);
        MinionId(self.state.minions.len() as u32 - 1)
    }

    /// Test fixture: put the ally `card` (a LIBRARY index) into play for
    /// `owner`, ready and unlocked, with its printed life and able to act
    /// (as one put in play other than by recruiting). Contests are entered.
    pub fn add_ally(&mut self, owner: SeatId, card: u16) -> MinionId {
        self.add_ally_version(owner, card, 0)
    }

    /// As [`Engine::add_ally`], in the version of `mode` (its superior
    /// version with 1).
    pub fn add_ally_version(&mut self, owner: SeatId, card: u16, mode: u8) -> MinionId {
        let m = self.recruit_ally(owner, card, crate::copies::CopyId::NONE, mode, 0, None);
        self.state.minions[m.index()].recruited = false;
        m
    }

    /// Test fixture: `n` unpreventable damage to `m` outside combat, with
    /// what it sets off.
    pub fn damage(&mut self, m: MinionId, n: u8) {
        self.damage_out_of_combat(m, n, false);
    }

    /// Test fixture: burn a minion, with everything its burning sets off.
    pub fn burn(&mut self, m: MinionId) {
        self.burn_minion(m);
    }

    /// Test fixture: burn a card in play, with everything its leaving play
    /// sets off (replacements held until it leaves, its layers ending).
    pub fn burn_card(&mut self, id: CardId) {
        self.burn_card_in_play(id);
    }

    /// Test fixture: the turn passes now, as an oust passes it mid-combat.
    pub fn at_next_turn(&mut self) {
        self.next_turn();
    }

    /// Test fixture: position the game at the active seat's master phase
    /// (master phase actions granted per spec §6.7.1).
    pub fn at_master_phase(&mut self) {
        self.start_master_phase();
    }

    /// Unlock `m`, noting any disease counter blood burn as `Rule::Disease`.
    pub(crate) fn unlock_minion(&mut self, m: MinionId) {
        let v = &self.state.minions[m.index()];
        if v.locked && v.disease {
            let disease = Cause::Effect(Source::Rule(Rule::Disease));
            self.caused(disease, |e| e.state.unlock(m));
        } else {
            self.state.unlock(m);
        }
    }

    /// Trigger `Hook::PreyLosesPool` for non-active seats that lost pool.
    fn settle_pool_losses(&mut self) {
        // A loss whose oust waits on a Life Boon settles once the oust
        // does: saved, still the prey; ousted, no longer.
        let lost: Vec<SeatId> = (0..self.state.seats.len())
            .map(|i| SeatId(i as u8))
            .filter(|s| {
                let seat = &mut self.state.seats[s.index()];
                !seat.oust_pending && std::mem::take(&mut seat.lost_pool)
            })
            .collect();
        let active = self.state.active;
        for s in lost.into_iter().filter(|&s| s != active) {
            for (id, _) in self.fired_riders(Hook::PreyLosesPool, &HookAt::ANY) {
                let c = &self.state.cards[id.index()];
                let seat = self.state.card_controller(id);
                if !c.locked
                    && seat != active
                    && self.state.prey(seat) == s
                    && !self.state.seats[seat.index()].ousted
                {
                    self.interrupts
                        .push(Interrupt::MayLockForBlood { seat, card: id });
                }
            }
        }
    }

    /// Burn 1 pathos counter in `s`'s unlock phase (`pathos_seat` or
    /// controller), removing the card at 0 (rules-digest D33;
    /// spec §2.5.3; LSJ 20060209).
    fn wane_pathos(&mut self, s: SeatId) {
        let waning: Vec<CardId> = (0..self.state.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&id| {
                let c = &self.state.cards[id.index()];
                c.pathos.0 > 0
                    && c.present()
                    && c.pathos_seat
                        .0
                        .unwrap_or_else(|| self.state.card_controller(id))
                        == s
            })
            .collect();
        for id in waning {
            let c = &mut self.state.cards[id.index()];
            c.pathos.0 -= 1;
            if c.pathos.0 == 0 {
                self.remove_card_in_play(id);
            }
        }
    }

    /// Once per master phase (rules-digest D7), offer predators'
    /// `Hook::PreyGainsPoolInMasterPhase` riders.
    fn settle_master_pool_gain(&mut self) {
        if self.state.master_pool_gain.0 != 1 {
            return;
        }
        self.state.master_pool_gain = crate::state::Unhashed(2);
        let active = self.state.active;
        for (id, r) in self.fired_riders(Hook::PreyGainsPoolInMasterPhase, &HookAt::of(active)) {
            let seat = self.state.card_controller(id);
            for e in r.effects {
                if let cards::Effect::MayGainPool(n) = *e {
                    self.interrupts
                        .push(Interrupt::MayGainPoolForCard { seat, card: id, n });
                }
            }
        }
    }

    /// After a discard-phase action settles, apply ready minions'
    /// `Stat::LooksAfterDiscardAction` peeks.
    fn settle_discard_looks(&mut self) {
        if self.state.discard_actions_used.is_empty() || !matches!(self.flow, Flow::Discard) {
            return;
        }
        for s in std::mem::take(&mut self.state.discard_actions_used) {
            let viewers: Vec<SeatId> = (0..self.state.seats.len())
                .map(|i| SeatId(i as u8))
                .filter(|&o| {
                    o != s
                        && (self.state.predator(o) == s || self.state.prey(o) == s)
                        && self.state.minions_of(o).any(|m| {
                            self.state.minions[m.index()].ready()
                                && self.state.printed_mod(
                                    m,
                                    cards::Stat::LooksAfterDiscardAction,
                                    Default::default(),
                                ) > 0
                        })
                })
                .collect();
            for o in viewers {
                self.peek(o, s);
            }
        }
    }

    /// Burn minions whose live `Stat::BurnsWhile` is positive as each
    /// step settles.
    fn settle_printed_burns(&mut self) {
        let st = &self.state;
        let burns = st.printed_in_play(cards::Stat::BurnsWhile);
        let burned: Vec<MinionId> = (0..st.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                burns
                    && st.minions[m.index()].present()
                    && st.printed_mod(m, cards::Stat::BurnsWhile, Default::default()) > 0
            })
            .collect();
        self.lost_together(|e| {
            for m in burned {
                if e.state.minions[m.index()].present() {
                    e.burn_minion(m);
                }
            }
        });
        // Remove minions whose bound location is no longer controlled.
        let st = &self.state;
        let unbound: Vec<MinionId> = (0..st.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &st.minions[m.index()];
                v.present()
                    && v.bound_location
                        .0
                        .is_some_and(|c| !st.controls_location(v.owner, c))
            })
            .collect();
        for m in unbound {
            self.remove_from_game(m);
        }
    }

    /// Settle `Modifier::ControlToll` on live control changes (entry gain
    /// is from play; ousted controller pays nothing).
    fn settle_control_tolls(&mut self) {
        for l in &self.state.layers {
            if matches!(l.modifier, cards::Modifier::ControlToll { .. })
                && !self
                    .state
                    .control_tolls
                    .0
                    .iter()
                    .any(|&(c, _)| c == l.source)
            {
                let seat = self.state.card_controller(l.source);
                self.state.control_tolls.0.push((l.source, Some(seat)));
            }
        }
        let mut loss = vec![0; self.state.seats.len()];
        let mut i = 0;
        while i < self.state.control_tolls.0.len() {
            let (id, was) = self.state.control_tolls.0[i];
            let c = &self.state.cards[id.index()];
            let now = c.present().then(|| self.state.card_controller(id));
            let gone = !c.in_play;
            if now != was {
                let toll = cards::lookup(c.card)
                    .into_iter()
                    .flat_map(|d| d.modes.iter().flat_map(|m| m.effects))
                    .find_map(|e| match *e {
                        cards::Effect::Layer(cards::Modifier::ControlToll { gain, loss }) => {
                            Some((gain, loss))
                        }
                        _ => None,
                    });
                if let Some((gain, lost)) = toll {
                    if let Some(s) = was {
                        loss[s.index()] += lost as i32;
                    }
                    if let Some(s) = now {
                        self.state.gain_pool(s, gain as i32);
                    }
                }
                self.state.control_tolls.0[i].1 = now;
            }
            if gone {
                self.state.control_tolls.0.remove(i);
            } else {
                i += 1;
            }
        }
        // A toll to 0 ousts (a bare `lose_pool` would not).
        self.burn_pool_batch(&loss);
    }

    /// Settle live condition-bound burns (`settle_bound_burns`; LSJ
    /// 20100811), prince-unlock damage, and `against` tracking.
    fn settle_bound_burns(&mut self) {
        for c in self.failed_block_burns() {
            self.burn_card_in_play(c);
        }
        let unlocked = std::mem::take(&mut self.state.unlocked_now.0);
        // `UnlockPrinceDamage`: each prince unlock read live (LSJ 19980209);
        // nothing on an empty torpid prince (TOM 19960423).
        let st = &self.state;
        let treated: Vec<(MinionId, u8, CardId)> = st
            .in_play_layers()
            .filter_map(|l| match l.modifier {
                cards::Modifier::HostDamagedOnUnlock { n, title } => {
                    let c = &st.cards[l.source.index()];
                    c.host
                        .filter(|h| {
                            c.present()
                                && unlocked.contains(h)
                                && st.minions[h.index()].present()
                                && title.matches(st.title_of(*h))
                        })
                        .map(|h| (h, n, l.source))
                }
                _ => None,
            })
            .collect();
        for (h, n, c) in treated {
            let card = crate::notes::Cause::Effect(crate::notes::Source::Card(c));
            self.caused(card, |e| e.damage_out_of_combat(h, n, false));
        }
        // `FollowsChosenController`: none while contested (RTR 19941109).
        let follow: Vec<(CardId, crate::ids::SeatSet)> = self
            .state
            .in_play_layers()
            .filter(|l| l.modifier == cards::Modifier::AgainstFollowsChosen)
            .filter_map(|l| {
                let m = *self.state.cards[l.source.index()].chosen.first()?;
                let v = &self.state.minions[m.index()];
                let against = if v.present() {
                    crate::ids::SeatSet::single(v.owner)
                } else {
                    Default::default()
                };
                Some((l.source, against))
            })
            .collect();
        for (c, against) in follow {
            self.state.cards[c.index()].against = against;
        }
        // Burn if `NeedsDisciplineCard` holds none once picks finish.
        let picking: Vec<MinionId> = self
            .interrupts
            .iter()
            .filter_map(|i| match *i {
                crate::draws::Interrupt::MastersFromHand { minion, .. } => Some(minion),
                _ => None,
            })
            .collect();
        let st = &self.state;
        let bare: Vec<MinionId> = st
            .layers
            .iter()
            .filter_map(|l| match l.modifier {
                cards::Modifier::BodyBurnedWithoutDisciplineCards if st.layer_active(l) => {
                    st.cards[l.source.index()].body.filter(|&m| {
                        st.minions[m.index()].present()
                            && !picking.contains(&m)
                            && !st.has_discipline_cards(m)
                    })
                }
                // Read live (a capacity lowered later also triggers it).
                cards::Modifier::HostBurnedOverCounters if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    c.host.filter(|&h| {
                        st.minions[h.index()].present()
                            && st.capacity_of(h).is_some_and(|cap| c.counters > cap)
                    })
                }
                cards::Modifier::HostBurnedIfMortal if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    c.host.filter(|&h| {
                        c.in_play && st.minions[h.index()].present() && st.is_mortal(h)
                    })
                }
                _ => None,
            })
            .collect();
        self.lost_together(|e| {
            for m in bare {
                if e.state.minions[m.index()].present() {
                    e.burn_minion(m);
                }
            }
        });
        let st = &self.state;
        let due: Vec<CardId> = st
            .layers
            .iter()
            .filter_map(|l| match l.modifier {
                cards::Modifier::HostUnlockBound if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    c.host
                        .filter(|h| c.in_play && unlocked.contains(h))
                        .map(|_| l.source)
                }
                cards::Modifier::ChosenBound if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    (c.in_play
                        && c.chosen
                            .first()
                            .is_some_and(|&m| !st.minions[m.index()].ready()))
                    .then_some(l.source)
                }
                cards::Modifier::SeraphBound if st.layer_active(l) => {
                    let owner = st.card_controller(l.source);
                    let seraph = st
                        .minions_of(owner)
                        .any(|m| st.minions[m.index()].ready() && st.is_seraph(m));
                    (!seraph && st.cards[l.source.index()].in_play).then_some(l.source)
                }
                cards::Modifier::GehennaBound if st.layer_active(l) => {
                    (st.cards[l.source.index()].in_play && st.gehenna_in_play() == 0)
                        .then_some(l.source)
                }
                cards::Modifier::BurnAtMethuselahCounters if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    (c.in_play && c.counters as usize >= st.living()).then_some(l.source)
                }
                cards::Modifier::InfernalBound if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    c.host
                        .filter(|&h| c.in_play && !st.is_infernal(h))
                        .map(|_| l.source)
                }
                cards::Modifier::ChosenUncontrolledBound if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    (c.in_play && c.chosen_crypt.is_some() && st.chosen_slot(l.source).is_none())
                        .then_some(l.source)
                }
                cards::Modifier::NonInfernalBound if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    c.host
                        .filter(|&h| c.in_play && st.is_infernal(h))
                        .map(|_| l.source)
                }
                // Controlled by another seat (LSJ 20001114).
                cards::Modifier::BurnIfOthersControlSubtype(label) if st.layer_active(l) => {
                    let owner = st.card_controller(l.source);
                    (st.cards[l.source.index()].in_play
                        && (0..st.minions.len()).any(|i| {
                            let m = MinionId(i as u32);
                            let v = &st.minions[i];
                            v.present()
                                && v.owner != owner
                                && v.is_ally()
                                && st.has_subtype(m, label)
                        }))
                    .then_some(l.source)
                }
                cards::Modifier::SectBound(sect) if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    c.host
                        .filter(|&h| c.in_play && st.sect_of(h) != Some(sect))
                        .map(|_| l.source)
                }
                _ => None,
            })
            .collect();
        let shunned = st
            .layers
            .iter()
            .filter(|l| {
                matches!(l.modifier, cards::Modifier::BearerShunsRequiring { .. })
                    && st.layer_active(l)
                    && st.cards[l.source.index()].present()
            })
            .filter_map(|l| st.cards[l.source.index()].bearer());
        let due: Vec<CardId> = due
            .into_iter()
            .chain(shunned.flat_map(|b| {
                st.cards.iter().enumerate().filter_map(move |(i, c)| {
                    (c.present() && c.host == Some(b) && st.shuns_held(b, c.card))
                        .then_some(CardId(i as u32))
                })
            }))
            .collect();
        let st = &self.state;
        let havens = st.cards.iter().enumerate().filter_map(|(i, c)| {
            (c.present()
                && crate::library::LIBRARY[c.card as usize]
                    .labels
                    .contains(&crate::library::Label::Haven)
                && c.host.is_some_and(|h| {
                    st.minions[h.index()].present()
                        && st.printed_mod(h, cards::Stat::BurnsHavensReceived, Default::default())
                            > 0
                }))
            .then_some(CardId(i as u32))
        });
        let due: Vec<CardId> = due.into_iter().chain(havens).collect();
        for id in due {
            if !self.state.cards[id.index()].present() {
                continue;
            }
            self.burn_card_in_play(id);
        }
        // `Stat::VandalBurns` (in torpor too); cost read live, min 1 (LSJ
        // 20001118).
        if self.state.printed_in_play(cards::Stat::VandalBurns) {
            let st = &self.state;
            let dominique = (0..st.minions.len())
                .map(|i| MinionId(i as u32))
                .find(|&m| {
                    st.minions[m.index()].present()
                        && st.printed_mod(m, cards::Stat::VandalBurns, Default::default()) > 0
                });
            if let Some(d) = dominique {
                let vandalized: Vec<CardId> = (0..st.cards.len())
                    .map(|i| CardId(i as u32))
                    .filter(|&c| {
                        let card = &st.cards[c.index()];
                        card.present()
                            && card.vandal.0 > 0
                            && card.vandal.0 >= st.location_cost(c).max(1)
                    })
                    .collect();
                // Controller's card burns it; if saved, stays at cost and
                // triggers again (LSJ 20001121).
                let by = st.minions[d.index()].owner;
                let cause = crate::notes::Cause::Effect(crate::notes::Source::Minion(d));
                for c in vandalized {
                    self.caused(cause, |e| e.burn_location_by(c, by));
                }
            }
        }
    }

    /// Ask acting seat once if a Laibon block failed.
    fn settle_bond_failed(&mut self) {
        if let Some(a) = self
            .action
            .as_mut()
            .filter(|a| a.bond_failed && !a.bond_asked)
        {
            a.bond_asked = true;
            let (seat, minion) = (a.seat, a.acting);
            self.interrupts
                .push(crate::draws::Interrupt::MayFailAction { seat, minion });
        }
    }

    /// Burn cards over host capacity or controller's pool one at a time,
    /// re-reading after each (host's controller picks ties, rules-qa 109.2).
    fn settle_over_capacity(&mut self) {
        loop {
            let st = &self.state;
            let due = st.layers.iter().rev().find_map(|l| match l.modifier {
                cards::Modifier::BurnUnlessHostHolds { held, n } if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    c.host
                        .filter(|&m| {
                            c.in_play
                                && (!st.minions[m.index()].ready()
                                    || held.iter().any(|&h| st.holds_count(m, h) < n))
                        })
                        .map(|_| (l.source, None))
                }
                cards::Modifier::BurnWhileHostControllerPoolBelow(n) if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    c.host
                        .filter(|&m| {
                            c.in_play
                                && st.seats[st.minions[m.index()].owner.index()].pool < i32::from(n)
                        })
                        .map(|_| (l.source, None))
                }
                cards::Modifier::BurnWhileHostHolds(h) if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    c.host
                        .filter(|&m| c.in_play && st.holds_count(m, h) > 0)
                        .map(|_| (l.source, None))
                }
                cards::Modifier::BurnOverCapacity(..) if st.layer_active(l) => {
                    let h = st.cards[l.source.index()].host?;
                    let asked = self.interrupts.iter().any(
                        |i| matches!(i, Interrupt::BurnOverCapacity { host, .. } if *host == h),
                    );
                    let kinds = self.over_capacity_burns(h);
                    (!asked && !kinds.is_empty()).then_some((l.source, Some((h, kinds))))
                }
                _ => None,
            });
            let Some((id, over)) = due else { break };
            match over {
                Some((host, kinds)) if kinds.len() > 1 => {
                    let seat = self.state.minions[host.index()].owner;
                    self.interrupts
                        .push(Interrupt::BurnOverCapacity { seat, host });
                }
                Some((_, kinds)) => self.burn_card_in_play(kinds[0]),
                None => self.burn_card_in_play(id),
            }
        }
    }

    /// Cards `h` holds over capacity, newest per kind.
    pub(crate) fn over_capacity_burns(&self, h: MinionId) -> Vec<CardId> {
        let st = &self.state;
        let mut kinds: Vec<CardId> = Vec::new();
        for l in st.layers.iter().rev() {
            let cards::Modifier::BurnOverCapacity(held, sect) = l.modifier else {
                continue;
            };
            let c = &st.cards[l.source.index()];
            if !st.layer_active(l) || !c.in_play || c.host != Some(h) {
                continue;
            }
            if st.sect_of(h) != Some(sect) {
                continue;
            }
            let n: u8 = held.iter().map(|&k| st.holds_count(h, k)).sum();
            if st.capacity_of(h).is_some_and(|cap| n > cap)
                && !kinds.iter().any(|k| st.cards[k.index()].card == c.card)
            {
                kinds.push(l.source);
            }
        }
        kinds
    }

    /// Make `m` Anarch; no-op if already Anarch.
    pub(crate) fn make_anarch(&mut self, m: MinionId) {
        let was = self.state.sect_of(m) == Some(crate::crypt::Sect::Anarch);
        self.state.minions[m.index()].sect_override = Some(crate::crypt::Sect::Anarch);
        if !was {
            let seat = self.state.minions[m.index()].owner;
            self.anarch_arrives(seat);
        }
    }

    /// Record an Anarch entering play or becoming Anarch under `seat`.
    pub(crate) fn anarch_arrives(&mut self, seat: SeatId) {
        let hook = Hook::OwnAnarchArrives;
        for (id, r) in self.fired_riders(hook, &HookAt::of(seat)) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, hook);
            }
        }
    }

    /// Test fixture: stage card and title contests for `m`.
    pub fn stage_contests(&mut self, m: MinionId) {
        self.enter_card_contest(m);
        self.enter_title_contest(m);
    }

    /// Card id for `Choice::Play` index (hand, then stored playable cards).
    pub fn playable_card(&self, seat: SeatId, index: u8) -> u16 {
        self.virtual_hand(seat)[index as usize].0
    }

    /// The active Methuselah's current phase (rulebook "Turn Sequence"),
    /// for clients: the outermost flow under any play, terms or rotation.
    pub fn phase(&self) -> Phase {
        match self.flow.resumed() {
            Flow::Abilities { .. } => Phase::Unlock,
            Flow::MasterPhase => Phase::Master,
            Flow::MinionPhase
            | Flow::CogAction { .. }
            | Flow::ActionTerms { .. }
            | Flow::LibrarySearch { .. }
            | Flow::Exchange { .. }
            | Flow::Action
            | Flow::Combat
            | Flow::TorporBlock
            | Flow::RescueCost
            | Flow::Referendum => Phase::Minion,
            Flow::Influence { .. } => Phase::Influence,
            Flow::Discard => Phase::Discard,
            Flow::SceneResume(r) => match r.as_ref() {
                SceneResume::NextTurn(p) | SceneResume::FinishNextTurn(p) => *p,
                SceneResume::QueuedCombat
                | SceneResume::AfterResolutionCombat
                | SceneResume::HuntedCombat
                | SceneResume::NextCombat(_) => Phase::Minion,
            },
            Flow::GameOver => Phase::Over,
            Flow::PlayTerms { .. }
            | Flow::CostTerms { .. }
            | Flow::AsPlayed { .. }
            | Flow::AbilityTerms { .. }
            | Flow::PhaseRotation { .. }
            | Flow::RiderTerms { .. } => unreachable!("resumed() looks through it"),
        }
    }

    /// The cards being played and not resolved yet, outermost first;
    /// public, except a card named from hand (`PlayCtx::named`).
    pub fn in_flight(&self) -> Vec<&PlayCtx> {
        fn walk<'a>(flow: &'a Flow, out: &mut Vec<&'a PlayCtx>) {
            match flow {
                Flow::PlayTerms { ctx, resume } | Flow::CostTerms { ctx, resume, .. } => {
                    walk(resume, out);
                    out.push(ctx);
                }
                Flow::AsPlayed { stack, resume } => {
                    walk(resume, out);
                    out.extend(stack.iter().map(|p| &p.ctx));
                }
                Flow::AbilityTerms { resume, .. }
                | Flow::PhaseRotation { resume, .. }
                | Flow::RiderTerms { resume, .. } => walk(resume, out),
                _ => {}
            }
        }
        let mut out = Vec::new();
        walk(&self.flow, &mut out);
        // Equipment awaiting equip-swap interrupt.
        out.extend(self.interrupts.iter().filter_map(|i| match i {
            Interrupt::SwapEquipFromPrey { play, .. } => Some(play),
            _ => None,
        }));
        out
    }

    pub fn action(&self) -> Option<&ActionCtx> {
        self.action.as_ref()
    }

    /// Play whose numeric/card terms are being chosen.
    pub fn play_terms(&self) -> Option<&PlayCtx> {
        match &self.flow {
            Flow::PlayTerms { ctx, .. } => Some(ctx),
            _ => None,
        }
    }

    pub fn cost_terms(&self) -> Option<&PlayCtx> {
        match &self.flow {
            Flow::CostTerms { ctx, .. } => Some(ctx),
            _ => None,
        }
    }

    /// Innermost pending play currently in its as-played window.
    pub fn top_play(&self) -> Option<&PlayCtx> {
        match &self.flow {
            Flow::AsPlayed { stack, .. } => stack.last().map(|p| &p.ctx),
            _ => None,
        }
    }

    /// Cost reduction source currently awaiting its counter count.
    pub fn cost_terms_source(&self) -> Option<CardId> {
        match &self.flow {
            Flow::CostTerms { pending, .. } => *pending,
            _ => None,
        }
    }

    pub fn ability_terms(
        &self,
    ) -> Option<(cards::AbilitySource, &'static cards::ModeDef, cards::Target)> {
        match &self.flow {
            Flow::AbilityTerms {
                source,
                ability,
                target,
                ..
            } => Some((*source, source.mode(&self.state, *ability), *target)),
            _ => None,
        }
    }

    /// Ash heap picked for `Terms::RemoveFromAnyAsh`.
    pub fn ability_terms_heap(&self) -> Option<SeatId> {
        match &self.flow {
            Flow::AbilityTerms { heap, .. } => *heap,
            _ => None,
        }
    }

    /// Mandatory rider being paid (`(card, units_left)`).
    pub fn rider_terms(&self) -> Option<(CardId, u8)> {
        match &self.flow {
            Flow::RiderTerms { card, left, .. } => Some((*card, *left)),
            _ => None,
        }
    }

    /// Pending interrupt choice; runs before other decisions except ousts.
    pub fn interrupt(&self) -> Option<Interrupt> {
        self.interrupts
            .first()
            .copied()
            .filter(|_| self.asking_queued())
    }

    /// True if queued choices run now; false during an oust wait where only
    /// Boons and their plays run (ANK 20220210).
    pub(crate) fn asking_queued(&self) -> bool {
        self.ousting.is_none()
            || self.ousting.as_ref().is_some_and(|o| o.playing)
                && matches!(
                    self.interrupts.first(),
                    Some(crate::draws::Interrupt::BoonAuction { .. })
                )
    }

    pub fn referendum(&self) -> Option<&ReferendumCtx> {
        self.referendum.as_ref()
    }

    /// Strikes note held while a first strike holds back the opposing strike.
    pub fn waiting_strikes(&self) -> Option<&crate::combat::CombatNote> {
        self.held_note.as_ref()
    }

    pub fn combat(&self) -> Option<&CombatCtx> {
        self.combat.as_ref()
    }

    pub(crate) fn record_combat_outcome(&mut self, c: &CombatCtx) {
        let Some(out) = &mut self.combat_outcomes else {
            return;
        };
        let combatants = [c.combatant_side(0).minion, c.combatant_side(1).minion];
        let blood_after = combatants.map(|m| {
            let v = &self.state.minions[m.index()];
            if v.in_play {
                v.blood
            } else {
                0
            }
        });
        let down = combatants.map(|m| {
            let v = &self.state.minions[m.index()];
            !v.in_play || v.in_torpor || v.incapacitated
        });
        out.push(crate::combat::CombatOutcome {
            combatants,
            blood_before: c.start_blood,
            blood_after,
            down,
        });
    }

    /// Advance until a real decision is needed or the game is over. Windows
    /// with a single legal option are elided (DESIGN §4.3): auto-applied and
    /// not logged.
    pub fn run(&mut self) -> Step {
        match self.run_inner::<false>() {
            RunStep::Decision(req) => Step::Decision(req),
            RunStep::Over(vps) => Step::Over(vps),
            RunStep::SceneEnd => unreachable!(),
        }
    }

    /// Opt-in stepper for `views: steps`: yields `RunStep::SceneEnd` right
    /// after an action, combat, or referendum ends before advancing further.
    pub fn run_stepping(&mut self) -> RunStep {
        self.run_inner::<true>()
    }

    /// `ActionView` requires a live acting seat (`docs/protocol.md` §6).
    fn can_yield_scene(&self) -> bool {
        self.scene_ended
            && !matches!(self.flow, Flow::GameOver)
            && !self
                .action
                .as_ref()
                .is_some_and(|a| self.state.seats[a.seat.index()].ousted)
    }

    fn take_scene_yield(&mut self) -> bool {
        if !self.can_yield_scene() {
            return false;
        }
        self.scene_ended = false;
        self.yield_scenes = false;
        true
    }

    fn run_inner<const YIELD: bool>(&mut self) -> RunStep {
        self.yield_scenes = YIELD;
        loop {
            if matches!(self.flow, Flow::SceneResume(_)) {
                let Flow::SceneResume(resume) = std::mem::replace(&mut self.flow, Flow::GameOver)
                else {
                    unreachable!()
                };
                self.scene_ended = false;
                self.resume_scene(*resume);
                if !matches!(self.flow, Flow::SceneResume(_))
                    && std::mem::take(&mut self.deferred_as_played_close)
                {
                    self.as_played_closed();
                }
                if YIELD && self.take_scene_yield() {
                    return RunStep::SceneEnd;
                }
                continue;
            }
            self.scene_ended = false;
            self.rest_fury_tokens();
            self.pay_press_toll();
            self.settle_anathema();
            self.settle_moving_titles();
            self.settle_handed_off();
            self.settle_burn_to_prevent();
            self.state.settle_entries();
            self.settle_servitors();
            self.settle_printed_burns();
            self.settle_hunts_to_torpor();
            self.settle_bound_burns();
            self.settle_control_tolls();
            self.settle_over_capacity();
            self.settle_bond_failed();
            self.settle_discard_looks();
            self.settle_unlocked_holds();
            self.settle_pool_losses();
            self.settle_master_pool_gain();
            self.state.settle_foreign_cards();
            self.state.settle_counter_clans();
            // Twice: here so `asking_queued` sees an oust that just ended,
            // below for one the settling in between deferred.
            self.settle_ousting();
            if YIELD && matches!(self.flow, Flow::SceneResume(_)) {
                if self.take_scene_yield() {
                    return RunStep::SceneEnd;
                }
                continue;
            }
            if self.asking_queued() {
                self.settle_interrupts();
            }
            if self.interrupts.is_empty() && self.asking_queued() {
                self.settle_answers();
                self.settle_commands();
            }
            if YIELD && matches!(self.flow, Flow::SceneResume(_)) {
                if self.take_scene_yield() {
                    return RunStep::SceneEnd;
                }
                continue;
            }
            self.settle_ousting();
            if YIELD && matches!(self.flow, Flow::SceneResume(_)) {
                if self.take_scene_yield() {
                    return RunStep::SceneEnd;
                }
                continue;
            }
            self.settle_acting_ousted();
            if YIELD && matches!(self.flow, Flow::SceneResume(_)) {
                if self.take_scene_yield() {
                    return RunStep::SceneEnd;
                }
                continue;
            }
            self.settle_combat_diablerie();
            if YIELD && self.take_scene_yield() {
                return RunStep::SceneEnd;
            }
            if YIELD && matches!(self.flow, Flow::SceneResume(_)) {
                continue;
            }
            if self.settle_turn_cut() {
                continue;
            }
            if self.settle_draw_up() {
                continue;
            }
            let capacity = Cause::Effect(Source::Rule(Rule::Capacity));
            self.caused(capacity, |e| e.state.drain_all_excess());
            self.state.release_hostages();
            self.state.release_torture();
            if self.interrupts.is_empty()
                && self.ousting.is_none()
                && !self.answer_pending()
                && self.settle_hand_rises()
            {
                continue;
            }
            if matches!(self.flow, Flow::GameOver)
                || (self.ousting.is_none()
                    && self.state.seats.len() > 1
                    && self.state.living() <= 1)
            {
                // An action and a combat the game's end cut short end with
                // it (ANK 20220210), the action's card placed as it would
                // have been.
                self.cut_combat();
                self.abort_referendum();
                self.place_action_card();
                self.drop_action();
                // Pay end-of-game bonus VP once.
                if !std::mem::replace(&mut self.state.end_bonus_paid, true) {
                    let due: Vec<(SeatId, u8)> = (0..self.state.seats.len())
                        .map(|i| SeatId(i as u8))
                        .filter(|s| !self.state.seats[s.index()].ousted)
                        .flat_map(|s| {
                            self.state
                                .controlled_layers(s)
                                .filter_map(move |l| match l.modifier {
                                    cards::Modifier::VpAtGameEndIfStanding(n) => Some((s, n)),
                                    _ => None,
                                })
                        })
                        .collect();
                    for (s, n) in due {
                        self.gain_half_vps(s, 2 * n as u32);
                    }
                }
                self.yield_scenes = false;
                return RunStep::Over(self.state.seats.iter().map(|s| s.half_vps).collect());
            }
            self.note_blood_gains();
            let mut next = self.request();
            if let Some(req) = next.as_ref().filter(|r| r.options.len() > 1) {
                if self.settle_gain_window(req.window) {
                    next = self.request();
                }
            }
            let had_ref = YIELD && self.referendum.is_some();
            match next {
                None => self.advance(),
                Some(req) => {
                    debug_assert!(
                        !req.options.is_empty(),
                        "empty {:?} {:?}",
                        req.window,
                        self.flow
                    );
                    if req.options.len() == 1 {
                        let choice = req.options[0];
                        if let Some(notes) = self.elided_passes.as_mut() {
                            if choice == Choice::Pass {
                                notes.push((req.seat, req.window));
                            }
                        }
                        self.record(&req, &choice);
                        self.settle_ash_play(&req, &choice);
                        self.apply(&choice);
                    } else {
                        self.yield_scenes = false;
                        return RunStep::Decision(req);
                    }
                }
            }
            if YIELD && had_ref && self.referendum.is_none() {
                self.scene_ended = true;
            }
            if YIELD && self.take_scene_yield() {
                return RunStep::SceneEnd;
            }
        }
    }

    pub(crate) fn defer_scene(&mut self, resume: SceneResume) {
        self.flow = Flow::SceneResume(Box::new(resume));
    }

    fn resume_scene(&mut self, resume: SceneResume) {
        match resume {
            SceneResume::NextTurn(_) => self.next_turn(),
            SceneResume::FinishNextTurn(phase) => self.finish_next_turn(phase),
            SceneResume::QueuedCombat => self.resume_queued_combat(),
            SceneResume::AfterResolutionCombat => self.resume_after_resolution_combat(),
            SceneResume::HuntedCombat => {
                self.resume_hunted_combat();
            }
            SceneResume::NextCombat(pending) => self.start_pending_combat(*pending),
        }
    }

    /// True while a post-scene continuation is deferred for `views: steps`.
    pub fn has_scene_resume(&self) -> bool {
        matches!(self.flow, Flow::SceneResume(_))
    }

    /// Execute one deferred post-scene continuation without entering `run`.
    /// Returns `Some((scene_ended, more_deferred))` when a continuation ran.
    pub fn resume_pending_scene(&mut self) -> Option<(bool, bool)> {
        if !matches!(self.flow, Flow::SceneResume(_)) {
            return None;
        }
        let Flow::SceneResume(resume) = std::mem::replace(&mut self.flow, Flow::GameOver) else {
            unreachable!()
        };
        self.scene_ended = false;
        self.yield_scenes = true;
        self.resume_scene(*resume);
        self.yield_scenes = false;
        if !matches!(self.flow, Flow::SceneResume(_))
            && std::mem::take(&mut self.deferred_as_played_close)
        {
            self.as_played_closed();
        }
        let yielded = self.take_scene_yield();
        self.scene_ended = false;
        Some((yielded, self.has_scene_resume()))
    }

    /// Record blood gained or taken since last check.
    fn note_blood_gains(&mut self) {
        let st = &mut self.state;
        for (m, n) in std::mem::take(&mut st.gains_pending) {
            st.blood_gains.push((m, n, None));
        }
        for (t, f) in std::mem::take(&mut st.taken_pending.0) {
            st.blood_taken.0.push((t, f, None));
        }
    }

    /// Keep blood gain/take flags while real decisions stay in the same
    /// window (LSJ 20100206-2); returns true if flags changed.
    fn settle_gain_window(&mut self, window: WindowLabel) -> bool {
        // Play terms, as-played window, and effect choices share one moment.
        if matches!(
            window,
            WindowLabel::PlayTerms
                | WindowLabel::CardAsPlayed
                | WindowLabel::RiderTerms
                | WindowLabel::ResolutionChoice
        ) {
            return false;
        }
        let taken = &mut self.state.blood_taken.0;
        let taken_before = taken.len();
        taken.retain(|&(_, _, w)| w.is_none_or(|w| w == window));
        for t in taken.iter_mut() {
            t.2 = Some(window);
        }
        let taken_changed = taken.len() != taken_before;
        let gains = &mut self.state.blood_gains;
        let before = gains.len();
        gains.retain(|&(_, _, w)| w.is_none_or(|w| w == window));
        for g in gains.iter_mut() {
            g.2 = Some(window);
        }
        gains.len() != before || taken_changed
    }

    pub fn choose(&mut self, idx: usize) {
        self.choose_inner::<false>(idx);
    }

    /// Opt-in choice application for `views: steps`: defers post-scene
    /// continuations so the host can cut the scene-end `TableView` first.
    pub fn choose_stepping(&mut self, idx: usize) {
        self.choose_inner::<true>(idx);
    }

    fn choose_inner<const YIELD: bool>(&mut self, idx: usize) {
        let req = self.request().expect("no pending decision");
        assert!(idx < req.options.len(), "option index out of range");
        self.log.push(idx);
        self.decisions += 1;
        let choice = req.options[idx];
        self.record(&req, &choice);
        self.settle_ash_play(&req, &choice);
        self.yield_scenes = YIELD;
        self.apply(&choice);
        self.yield_scenes = false;
        self.scene_ended = false;
    }

    /// Clear forced ash-play flag unless this choice is the due ash play
    /// (`Engine::ash_play_due`, rules-qa 67.4).
    fn settle_ash_play(&mut self, req: &DecisionRequest, choice: &Choice) {
        let s = req.seat;
        let seat = &self.state.seats[s.index()];
        if !seat.ash_combat_play && seat.mirror_play.0.is_none() {
            return;
        }
        let from_ash = matches!(*choice, Choice::Play { card, .. }
            if self.virtual_hand(s).get(card as usize).and_then(|&(_, f)| f)
                .is_some_and(crate::state::ash_play_source));
        if !from_ash {
            let seat = &mut self.state.seats[s.index()];
            seat.ash_combat_play = false;
            seat.mirror_play.0 = None;
        }
    }

    /// Keep `choice` in the history and count it in its seat's profile if
    /// it is public (before it applies: a hand index still names its card).
    fn record(&mut self, req: &DecisionRequest, choice: &Choice) {
        if !public_choice(choice) {
            return;
        }
        let counted = crate::profile::counts(self, req.seat, choice);
        self.profiles[req.seat.index()].add_all(counted);
        let card = match *choice {
            Choice::Play { card, .. }
            | Choice::Discard(card)
            | Choice::BurnForVote { card, .. } => Some(self.playable_card(req.seat, card)),
            _ => None,
        };
        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(Event {
            seat: req.seat,
            turn: self.state.turn,
            choice: *choice,
            card,
        });
    }

    /// The first Methuselah, clockwise from the active one, holding more
    /// cards than their hand size (rulebook "Drawing Cards": "immediately
    /// discard down").
    fn discard_down_seat(&self) -> Option<SeatId> {
        let st = &self.state;
        st.clockwise_from(st.active)
            .into_iter()
            .find(|&s| !st.seats[s.index()].hand.is_empty() && st.hand_excess(s) > 0)
    }

    /// Draw immediately when hand size rises (spec §6.8.1), including in
    /// combat; a transient rise dropping again in one step never triggers
    /// (LSJ 20030530). True if a draw choice was queued.
    pub(crate) fn settle_hand_rises(&mut self) -> bool {
        if matches!(self.flow, Flow::GameOver) {
            return false;
        }
        let queued = self.interrupts.len();
        for s in self.state.clockwise_from(self.state.active) {
            let size = self.state.hand_size(s);
            let seen = self.state.seats[s.index()]
                .settled_hand_size
                .0
                .replace(size)
                .unwrap_or(size);
            let rise = size
                .saturating_sub(seen)
                .min(size.saturating_sub(self.state.hand_load(s)));
            if rise > 0 {
                self.draw_rise(s, rise);
            }
        }
        self.interrupts.len() > queued
    }

    /// Draw up a hand below its hand size (rulebook "Drawing Cards"),
    /// between plays only: a card not yet replaced is never drawn for early.
    /// True when a draw-up was queued as a draw choice.
    fn settle_draw_up(&mut self) -> bool {
        let quiet = self.interrupts.is_empty()
            && self.ousting.is_none()
            && !self.answer_pending()
            && self.action.is_none()
            && self.combat.is_none()
            && self.referendum.is_none()
            && matches!(
                self.flow,
                Flow::MasterPhase
                    | Flow::MinionPhase
                    | Flow::Influence { .. }
                    | Flow::Discard
                    | Flow::Abilities { .. }
                    | Flow::PhaseRotation { .. }
            );
        if !quiet {
            return false;
        }
        for s in self.state.clockwise_from(self.state.active) {
            let seat = &self.state.seats[s.index()];
            if seat.library.is_empty() || self.state.hand_load(s) >= self.state.hand_size(s) {
                continue;
            }
            self.draw_up(s);
            if !self.interrupts.is_empty() {
                return true;
            }
        }
        false
    }

    /// Next pending decision, deduplicating options reachable from multiple
    /// windows at once.
    fn request(&self) -> Option<DecisionRequest> {
        let mut req = self.raw_request()?;
        let mut seen = Vec::with_capacity(req.options.len());
        req.options.retain(|c| {
            let fresh = !seen.contains(c);
            if fresh {
                seen.push(*c);
            }
            fresh
        });
        Some(req)
    }

    fn raw_request(&self) -> Option<DecisionRequest> {
        let st = &self.state;
        debug_assert!(st.seats.iter().all(|s| s.resolving.0 == 0));
        if let Some(req) = self.ousting_request() {
            return Some(req);
        }
        let queued = self.asking_queued();
        // Draws settle before discarding down (rulebook "Drawing Cards");
        // other pending choices wait for the discard.
        if !self.discards_first() {
            if let Some(req) = self.interrupt_request().filter(|_| queued) {
                return Some(req);
            }
            if let Some(req) = self.answer_request().filter(|_| queued) {
                return Some(req);
            }
        }
        if let Some(s) = self.discard_down_seat().filter(|_| queued) {
            return Some(DecisionRequest {
                seat: s,
                window: WindowLabel::DiscardDown,
                options: (0..st.seats[s.index()].hand.len())
                    .filter(|&i| crate::state::first_copy(&st.seats[s.index()].hand, i))
                    .map(|i| Choice::Discard(i as u8))
                    .collect(),
            });
        }
        match &self.flow {
            Flow::MasterPhase => Some(self.master_request()),
            Flow::PlayTerms { ctx, .. } => Some(self.terms_request(ctx)),
            Flow::CostTerms { ctx, pending, .. } => Some(self.cost_terms_request(ctx, *pending)),
            Flow::AsPlayed { stack, .. } => self.as_played_request(stack),
            Flow::MinionPhase => Some(DecisionRequest::new(
                st.active,
                WindowLabel::MinionPhase,
                self.minion_phase_options(),
            )),
            Flow::CogAction { seat, minion } => Some(DecisionRequest::new(
                *seat,
                WindowLabel::MinionPhase,
                self.action_options(*seat, Some(*minion)),
            )),
            Flow::AbilityTerms {
                source,
                ability,
                picked,
                target,
                seat,
                user,
                heap,
                ..
            } => Some(
                self.ability_terms_request(*source, *ability, *target, *seat, *user, picked, *heap),
            ),
            Flow::RiderTerms { card, left, .. } => Some(self.rider_terms_request(*card, *left)),
            Flow::ActionTerms {
                minion,
                giver,
                picked,
            } => Some(self.action_terms_request(*minion, *giver, picked)),
            Flow::PhaseRotation {
                resume,
                window,
                closing,
            } => self.phase_rotation_request(resume, window, *closing),
            Flow::Abilities {
                window,
                pending,
                edge_taken,
            } => self.abilities_request(window, pending, *edge_taken),
            Flow::LibrarySearch { in_play, .. } if !in_play.is_empty() => {
                Some(self.in_play_search_request(in_play))
            }
            Flow::LibrarySearch {
                minion,
                equip,
                to_hand,
                free,
                archetype: false,
                hand,
                ..
            } => Some(self.search_request(*minion, equip, to_hand.map(|(f, _)| f), *free, *hand)),
            Flow::LibrarySearch {
                minion,
                archetype: true,
                ..
            } => Some(self.archetype_search_request(*minion)),
            Flow::Exchange { ash } => Some(self.exchange_request(*ash)),
            Flow::Action => self.action_request(),
            Flow::Combat => self.combat_request(),
            Flow::TorporBlock => Some(self.torpor_block_request()),
            Flow::RescueCost => Some(self.rescue_request()),
            Flow::Referendum => self.referendum_request(),
            Flow::Influence { left } => Some(self.influence_request(*left)),
            Flow::Discard => Some(self.discard_request()),
            Flow::SceneResume(_) | Flow::GameOver => None,
        }
    }

    fn advance(&mut self) {
        let flow = std::mem::replace(&mut self.flow, Flow::GameOver);
        match flow {
            Flow::AsPlayed { stack, resume } => self.as_played_advance(stack, resume),
            Flow::PhaseRotation {
                resume, closing, ..
            } => {
                if closing {
                    self.close_phase(*resume);
                } else {
                    self.flow = *resume;
                }
            }
            Flow::Abilities { window, .. } => {
                debug_assert!(window.is_closed());
                self.start_master_phase();
            }
            Flow::Action => self.action_advance(),
            Flow::Combat => self.combat_advance(),
            Flow::Referendum => self.referendum_advance(),
            other => unreachable!("advance() with a pending decision: {other:?}"),
        }
    }

    /// A hand over size waits for no pending choice but a draw's own.
    pub(crate) fn discards_first(&self) -> bool {
        // Atomic multi-pick resolution finishes before discarding down (spec
        // §2.1.3).
        if matches!(
            self.interrupts.first(),
            Some(
                crate::draws::Interrupt::PutFoundOn { .. }
                    | crate::draws::Interrupt::LookedToHand { .. }
                    | crate::draws::Interrupt::AshurPicks { .. }
            )
        ) {
            return false;
        }
        self.asking_queued()
            && self.discard_down_seat().is_some()
            && self.interrupt_request().is_some_and(|r| {
                !matches!(
                    r.window,
                    WindowLabel::Draw | WindowLabel::BottomCards | WindowLabel::DiscardDown
                )
            })
    }

    fn apply(&mut self, choice: &Choice) {
        self.apply_now(choice);
        // The step's state is what a view shows, before `run` goes on.
        self.settle_acting_ousted();
    }

    fn apply_now(&mut self, choice: &Choice) {
        let discards_first = self.discards_first();
        if self.ousting.as_ref().is_some_and(|o| !o.playing) {
            self.ousting_apply(choice);
            return;
        }
        let queued = self.asking_queued();
        if queued && !self.interrupts.is_empty() && !discards_first {
            self.interrupt_apply(choice);
            return;
        }
        if queued && !discards_first && self.answer_apply(choice) {
            return;
        }
        if let Some(s) = self.discard_down_seat().filter(|_| queued) {
            let Choice::Discard(i) = choice else {
                unreachable!("illegal discard-down choice {choice:?}");
            };
            let seat = &mut self.state.seats[s.index()];
            let (card, copy) = seat.hand.take(*i as usize);
            seat.to_ash(card, copy);
            // Once down to hand size, discards may go on top.
            if seat.discards_may_top.0 > 0 {
                seat.top_discards.0.push(copy);
                if self.state.hand_excess(s) == 0 {
                    self.end_top_discards(s);
                }
            }
            return;
        }
        let flow = std::mem::replace(&mut self.flow, Flow::GameOver);
        match (flow, choice) {
            (Flow::MasterPhase, c) => self.master_apply(c),
            (Flow::PlayTerms { ctx, resume }, c) => self.terms_apply(ctx, *resume, c),
            (
                Flow::CostTerms {
                    ctx,
                    resume,
                    pending,
                    then,
                },
                c,
            ) => self.cost_terms_apply(ctx, *resume, pending, then, c),
            (Flow::AsPlayed { stack, resume }, c) => self.as_played_apply(stack, resume, c),
            (Flow::Discard, c) => self.discard_apply(c),
            (Flow::MinionPhase, Choice::Pass) => self.open_phase_rotation(Flow::MinionPhase),
            // Pass ends extra minion's action; minion stays locked (LSJ
            // 20081213-1).
            (Flow::CogAction { .. }, Choice::Pass) => self.flow = Flow::MinionPhase,
            (
                Flow::CogAction { .. },
                Choice::TakeAction {
                    minion,
                    action,
                    target,
                },
            ) => match action {
                ActionKind::EquipFrom => {
                    self.flow = Flow::ActionTerms {
                        minion: *minion,
                        giver: target.expect("minion to equip from"),
                        picked: Vec::new(),
                    }
                }
                _ => self.declare_action(*minion, *action, *target, None, None),
            },
            // Canceled action card/ability leaves extra action available (LSJ
            // 20081213-1).
            (
                Flow::CogAction { seat, minion },
                Choice::UseAbility {
                    source,
                    ability,
                    actor,
                    target,
                },
            ) => {
                let back = Flow::CogAction { seat, minion };
                if !self.use_ability(seat, *source, *ability, *actor, *target, back.clone()) {
                    self.flow = back;
                }
            }
            (
                Flow::CogAction { seat, minion },
                Choice::Play {
                    card,
                    mode,
                    actor,
                    target,
                },
            ) => {
                let back = Flow::CogAction { seat, minion };
                self.announce_play(seat, *card, *mode, *actor, *target, back);
            }
            (
                Flow::MinionPhase,
                Choice::TakeAction {
                    minion,
                    action,
                    target,
                },
            ) => match action {
                ActionKind::EquipFrom => {
                    self.flow = Flow::ActionTerms {
                        minion: *minion,
                        giver: target.expect("minion to equip from"),
                        picked: Vec::new(),
                    }
                }
                _ => self.declare_action(*minion, *action, *target, None, None),
            },
            (
                Flow::ActionTerms {
                    minion,
                    giver,
                    picked,
                },
                c,
            ) => self.action_terms_apply(minion, giver, picked, c),
            (
                Flow::MinionPhase,
                Choice::UseAbility {
                    source,
                    ability,
                    actor,
                    target,
                },
            ) => {
                // Granted action opens Action; untimed ability stays in phase.
                let s = self.state.active;
                if !self.use_ability(s, *source, *ability, *actor, *target, Flow::MinionPhase) {
                    self.flow = Flow::MinionPhase;
                }
            }
            (
                Flow::MinionPhase,
                Choice::Play {
                    card,
                    mode,
                    actor,
                    target,
                },
            ) => {
                let s = self.state.active;
                self.announce_play(s, *card, *mode, *actor, *target, Flow::MinionPhase);
            }
            (
                Flow::AbilityTerms {
                    source,
                    ability,
                    target,
                    seat,
                    user,
                    picked,
                    resume,
                    ..
                },
                Choice::Discard(i),
            ) => self.ability_terms_apply(source, ability, target, seat, user, picked, resume, *i),
            (
                Flow::AbilityTerms {
                    source,
                    ability,
                    target,
                    seat,
                    user,
                    picked,
                    resume,
                    ..
                },
                Choice::ChooseSeat(heap),
            ) => {
                self.flow = Flow::AbilityTerms {
                    source,
                    ability,
                    target,
                    seat,
                    user,
                    picked,
                    heap: Some(*heap),
                    resume,
                };
            }
            (
                Flow::AbilityTerms {
                    source,
                    ability,
                    target,
                    seat,
                    user,
                    picked,
                    heap: Some(heap),
                    resume,
                },
                Choice::FindCard(card),
            ) => self.ability_ash_removal_apply(
                source, ability, target, seat, user, picked, heap, resume, *card,
            ),
            (
                Flow::AbilityTerms {
                    source,
                    ability,
                    target,
                    seat,
                    user,
                    picked,
                    resume,
                    ..
                },
                Choice::Pass,
            ) => self.ability_discards_done(source, ability, target, seat, user, picked, resume),
            (
                Flow::AbilityTerms {
                    source,
                    ability,
                    target,
                    seat,
                    user,
                    resume,
                    ..
                },
                Choice::SetX(x),
            ) => self.ability_count_apply(source, ability, target, seat, user, *resume, *x),
            (
                Flow::AbilityTerms {
                    source,
                    ability,
                    target,
                    seat,
                    user,
                    resume,
                    ..
                },
                Choice::ChooseDiscipline(d),
            ) => self.ability_discipline_apply(source, ability, target, seat, user, *resume, d),
            (
                Flow::AbilityTerms {
                    source,
                    ability,
                    target,
                    seat,
                    user,
                    resume,
                    ..
                },
                Choice::FindCard(card) | Choice::AshVampire(card),
            ) => self.ability_card_apply(source, ability, target, seat, user, *resume, *card),
            (
                Flow::AbilityTerms {
                    source,
                    ability,
                    target,
                    seat,
                    user,
                    resume,
                    ..
                },
                Choice::ChooseMinion(m),
            ) => self.ability_minion_apply(source, ability, target, seat, user, *resume, *m),
            (
                Flow::AbilityTerms {
                    source,
                    ability,
                    target,
                    seat,
                    user,
                    resume,
                    ..
                },
                Choice::EmployFromHand { card, mode },
            ) => self.ability_employ_apply(
                source,
                ability,
                target,
                seat,
                user,
                *resume,
                (*card, *mode),
            ),
            (Flow::RiderTerms { card, left, resume }, c) => {
                self.rider_terms_apply(card, left, resume, c)
            }
            (
                Flow::PhaseRotation {
                    resume,
                    window,
                    closing,
                },
                c,
            ) => self.phase_rotation_apply(resume, window, closing, c),
            (
                Flow::Abilities {
                    window,
                    pending,
                    edge_taken,
                },
                c,
            ) => self.abilities_apply(window, pending, edge_taken, c),
            (Flow::LibrarySearch { in_play, .. }, c) if !in_play.is_empty() => {
                self.in_play_search_apply(c)
            }
            (
                Flow::LibrarySearch {
                    minion,
                    archetype: true,
                    ..
                },
                c,
            ) => self.archetype_search_apply(minion, c),
            (
                Flow::LibrarySearch {
                    minion,
                    to_hand,
                    free,
                    hand,
                    ..
                },
                c,
            ) => self.search_apply(minion, to_hand, free, hand, c),
            (Flow::Exchange { ash }, c) => self.exchange_apply(ash, c),
            (Flow::Action, c) => self.action_apply(c),
            (Flow::Combat, c) => self.combat_apply(c),
            (Flow::TorporBlock, c) => self.torpor_block_apply(c),
            (Flow::RescueCost, Choice::PayRescue { from_acting }) => {
                self.rescue_declare(*from_acting)
            }
            (Flow::Referendum, c) => self.referendum_apply(c),
            (
                Flow::Influence { left },
                c @ (Choice::Transfer { .. } | Choice::Withdraw { .. } | Choice::DrawCrypt),
            ) => {
                let transfer = Cause::Effect(Source::Rule(Rule::Transfer));
                self.caused(transfer, |e| e.influence_apply(left, c))
            }
            (Flow::Influence { left }, c) => self.influence_apply(left, c),
            (flow, choice) => unreachable!("illegal choice {choice:?} in {flow:?}"),
        }
    }

    /// Unlock-phase effects window (spec §1.15; spec §1.1.2; spec §5.2.1; LSJ
    /// 20080106; rules-qa 3.7): richer-prey defection runs first, then active
    /// seat orders mandatory effects before passing impulse.
    pub(crate) fn start_unlock_effects(&mut self) {
        // Ally cannot go to torpor: burns instead (LSJ 20080612-3).
        let s = self.state.active;
        for m in self.state.minions_of(s).collect::<Vec<_>>() {
            let v = &self.state.minions[m.index()];
            if v.clots > 0 {
                if v.is_ally() {
                    self.burn_minion(m);
                } else {
                    self.interrupts
                        .push(crate::draws::Interrupt::ClotFate { seat: s, minion: m });
                }
            }
        }
        self.state.unlock_phase = true;
        self.state.in_master_phase = crate::state::Sparse(0);
        self.state.in_influence_phase = crate::state::Unhashed(false);
        let s = self.state.active;
        // `DefectsToRicherPrey`: moves to richer prey before unlock effects
        // (in torpor too, RTR 19941109).
        if self.state.printed_in_play(cards::Stat::DefectsToRicherPrey) {
            let ctx = crate::state::PrintedCtx::default();
            let defecting: Vec<MinionId> = self
                .state
                .minions_of(s)
                .filter(|&m| {
                    self.state
                        .printed_mod(m, cards::Stat::DefectsToRicherPrey, ctx)
                        > 0
                })
                .collect();
            let prey = self.state.prey(s);
            for m in defecting {
                self.take_control(m, prey, crate::control::ControlTerm::ForGood);
            }
        }
        for seat in &mut self.state.seats {
            seat.burn_option_used = false;
        }
        // Shattered counters outlast their source (LSJ 20100206-2).
        let shattered = self.state.seats[s.index()].shattered.0;
        if shattered > 0 {
            self.state.seats[s.index()].lose_pool(shattered as i32);
            self.note_pool_burned(s);
            if self.state.seats[s.index()].pool <= 0 && self.oust_and_pass(s) {
                return;
            }
        }
        let mut pending = Vec::new();
        for item in self.collect_contests() {
            match self.contest_choices(item).len() {
                0 => self.release_contest(item),
                1 => {
                    if self.settle_contest(item, false) {
                        return; // ousted: the turn has passed
                    }
                }
                _ => pending.push(Pending::Contest(item)),
            }
        }
        self.wane_pathos(s);
        let mut riders: Vec<CardId> = self
            .fired_riders(Hook::UnlockPhase, &HookAt::of(s))
            .into_iter()
            .chain(self.fired_riders(Hook::UnlockPhaseEnd, &HookAt::of(s)))
            .map(|(id, _)| id)
            .collect();
        riders.dedup();
        pending.extend(riders.into_iter().map(Pending::Rider));
        // Training cards in uncontrolled region burn a counter
        // (`Engine::train`).
        pending.extend(
            self.state
                .cards
                .iter()
                .enumerate()
                .filter(|(_, c)| c.training && c.controller == s && c.counters > 0)
                .map(|(i, _)| Pending::Rider(CardId(i as u32))),
        );
        // Printed unlock riders across seats, filtered by rider scope.
        let printed: Vec<Pending> = (0..self.state.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| !self.printed_unlock_riders(m).is_empty())
            .map(Pending::Printed)
            .collect();
        pending.extend(printed);
        let order = self.state.clockwise_from(s);
        self.flow = Flow::Abilities {
            window: OrderedWindow::new(order),
            pending,
            edge_taken: false,
        };
    }

    /// Move `m` to bottom of owner's crypt without burning; cards on it burn.
    pub(crate) fn minion_to_crypt_bottom(&mut self, m: MinionId) {
        self.titled_leaving(&[m]);
        self.about_to_leave_ready(&[m]);
        self.state.users_last_controller(m);
        let v = &mut self.state.minions[m.index()];
        v.in_play = false;
        v.clear_blood();
        v.corruption.clear();
        if let Some(card) = v.crypt_card() {
            let owner = v.owner_seat();
            let copy = *v.copy;
            let merged = v.merged.map(|b| (b, *v.merged_copy));
            let crypt = &mut self.state.seats[owner.index()].crypt;
            crypt.put_at(0, card, copy);
            if let Some((base, copy)) = merged {
                crypt.put_at(0, base, copy);
            }
        }
        for ci in 0..self.state.cards.len() {
            let c = &self.state.cards[ci];
            if c.in_play && (c.host == Some(m) || c.body == Some(m)) {
                self.burn_card_in_play(CardId(ci as u32));
            }
        }
    }

    /// Burn counters for removal under `Stat::TorporInsteadOfBurn`, else 0.
    fn own_burn_replacement(&self, m: MinionId) -> i32 {
        let v = &self.state.minions[m.index()];
        if !(v.present() && v.is_vampire()) {
            return 0;
        }
        self.state.printed_mod(
            m,
            cards::Stat::TorporInsteadOfBurn,
            crate::state::PrintedCtx::default(),
        )
    }

    /// Active standing burn replacements for `m`, read live.
    pub(crate) fn burn_replacements(&self, m: MinionId) -> Vec<BurnReplacement> {
        let mut v = Vec::new();
        if self.own_burn_replacement(m) > 0 {
            v.push(BurnReplacement::Own);
        }
        if let Some((c, _)) = self.book_steal(m) {
            v.push(BurnReplacement::Book(c));
        }
        if let Some(c) = self.prey_burn_remover(m) {
            v.push(BurnReplacement::Remover(c));
        }
        if self.state.minions[m.index()].present() {
            if let Some(l) = self
                .state
                .hosted(m)
                .find(|l| l.modifier == crate::cards::Modifier::HostForgottenWhenBurned)
            {
                v.push(BurnReplacement::Forgotten(l.source));
            }
        }
        v
    }

    /// Apply standing burn replacement for `m` (`to_torpor` as in
    /// `replace_burn`); if >=2 apply, acting/active seat chooses
    /// (`Interrupt::BurnReplacement`, spec §2.4.1).
    pub(crate) fn burn_replaced(&mut self, m: MinionId, to_torpor: bool) -> bool {
        match self.burn_replacements(m)[..] {
            [] => false,
            [r] => {
                self.apply_burn_replacement(m, r, to_torpor);
                true
            }
            _ => {
                let seat = self.action.as_ref().map_or(self.state.active, |a| a.seat);
                self.interrupts
                    .push(crate::draws::Interrupt::BurnReplacement {
                        seat,
                        minion: m,
                        to_torpor,
                    });
                true
            }
        }
    }

    pub(crate) fn apply_burn_replacement(
        &mut self,
        m: MinionId,
        r: BurnReplacement,
        to_torpor: bool,
    ) {
        match r {
            BurnReplacement::Own => {
                self.replace_burn(m, to_torpor);
            }
            BurnReplacement::Book(_) => {
                self.book_takes_ally(m);
            }
            BurnReplacement::Remover(src) => {
                self.state.cards[src.index()].counters += 1;
                self.remove_from_game(m);
            }
            // Every copy found (LSJ 20050611), the crypts shuffled.
            BurnReplacement::Forgotten(_) => {
                let name = self.state.minions[m.index()].name();
                self.remove_from_game(m);
                let same = |c: u16| {
                    c != crate::state::CREATED && crate::crypt::CRYPT[c as usize].name == name
                };
                for t in 0..self.state.seats.len() {
                    let seat = SeatId(t as u8);
                    let s = &mut self.state.seats[t];
                    let crypt = s.crypt.take_unless(|c| !same(c));
                    let ash = s.ash_crypt.take_unless(|c| !same(c));
                    s.removed_crypt.put_all(crypt.into_iter().chain(ash));
                    let mut i = 0;
                    while i < self.state.seats[t].uncontrolled.len() {
                        if same(self.state.seats[t].uncontrolled[i].card) {
                            self.remove_uncontrolled(seat, i);
                        } else {
                            i += 1;
                        }
                    }
                    self.shuffle_crypt(SeatId(t as u8));
                }
            }
        }
    }

    /// `Stat::TorporInsteadOfBurn`: add 1 burn counter and send to torpor
    /// (3 removes; only while controlled, LSJ 20100423; no burn triggers,
    /// LSJ 20091217; re-triggers torpor step if `!to_torpor`, ANK 20210424).
    pub(crate) fn replace_burn(&mut self, m: MinionId, to_torpor: bool) -> bool {
        let n = self.own_burn_replacement(m);
        if n <= 0 {
            return false;
        }
        self.state.minions[m.index()].add_counter(cards::MinionCounter::Burn, 1);
        let left = self.state.minions[m.index()].counter(cards::MinionCounter::Burn) < n as u8;
        if left && !to_torpor {
            return true;
        }
        if self.state.minions[m.index()].ready() {
            self.minions_to_torpor(&[m]);
        }
        if !left && self.state.minions[m.index()].in_play {
            self.remove_from_game(m);
        }
        true
    }

    /// Combat burn pool/counter triggers against `foe` (blood hunt burns
    /// included, LSJ 20091210).
    pub(crate) fn burned_in_combat_gift(&mut self, m: MinionId, foe: MinionId) {
        let outer = self.begin_cause(Cause::Effect(crate::notes::Source::Minion(m)));
        let gift = self.state.printed_mod(
            m,
            cards::Stat::PoolToOpponentIfBurnedInCombat,
            Default::default(),
        );
        if gift > 0 {
            let s = self.state.minions[foe.index()].owner;
            self.state.gain_pool(s, gift);
        }
        // Combat-burn damage at once (LSJ 19980427; aggravated too, LSJ
        // 19980413), after full diablerie and blood hunt (LSJ 20020411).
        let n = self.state.printed_mod(
            m,
            cards::Stat::DamageToOpponentIfBurnedInCombat,
            Default::default(),
        );
        if n > 0 {
            let c = self.combat.as_mut().expect("combat context");
            let aggravated = c.all_aggravated && self.state.minions[foe.index()].is_vampire();
            if c.diablerizing {
                c.after_hunt_damage.push((foe, n as u8, aggravated, m));
            } else {
                self.damage_out_of_combat(foe, n as u8, aggravated);
            }
        }
        let own = self.state.printed_mod(
            m,
            cards::Stat::ControllerGainsPoolIfBurnedInCombat,
            Default::default(),
        );
        if own > 0 {
            let s = self.state.minions[m.index()].owner;
            self.state.gain_pool(s, own);
        }
        // Controller burns pool on combat burn; oust checked immediately.
        let n = self.state.printed_mod(
            m,
            cards::Stat::ControllerBurnsPoolIfBurnedInCombat,
            Default::default(),
        );
        if n > 0 {
            let mut loss = vec![0; self.state.seats.len()];
            loss[self.state.minions[m.index()].owner.index()] = n;
            self.burn_pool_batch(&loss);
        }
        // Counter on opposing vampire even if it left in same event (advanced
        // rules §6.4.4).
        let vampire = self.state.minions[m.index()].is_vampire();
        for r in self.printed_riders(foe, Hook::CombatOpponentBurned, None) {
            if r.requires.contains(&cards::Requirement::OpponentVampire) && !vampire {
                continue;
            }
            for e in r.effects {
                match *e {
                    cards::Effect::HostCounter(k) => {
                        self.state.minions[foe.index()].add_counter(k, 1)
                    }
                    other => unreachable!("not a burned-opponent rider effect: {other:?}"),
                }
            }
        }
        self.end_cause(outer);
    }

    /// Opposing burning vampire grants blood in combat or succeeding action
    /// (advanced rules §5.4.1; after strike damage mends, LSJ 20080212).
    fn burner_gains_blood(&mut self, m: MinionId, foe: Option<MinionId>) {
        let n: u8 = self
            .state
            .borne(m)
            .map(|l| match l.modifier {
                cards::Modifier::BurnerVampireGainsBlood(n) => n,
                _ => 0,
            })
            .sum();
        if n == 0 {
            return;
        }
        let burner = match foe {
            Some(f) => Some(f),
            None if self.combat.is_none() => self
                .action
                .as_ref()
                .filter(|a| a.outcome == Some(crate::actions::Outcome::Successful))
                .map(|a| a.acting)
                // An action card's effects resolving, the action out of
                // `Engine::action` (`card_burns` collecting).
                .or(self.state.acting.filter(|_| self.card_burns.is_some())),
            None => None,
        };
        let owner = self.state.minions[m.index()].owner;
        if let Some(b) = burner {
            let v = &self.state.minions[b.index()];
            if v.present() && v.is_vampire() && v.owner != owner {
                self.state.gain_blood(b, n);
            }
        }
    }

    /// Burn `m`, returning hosted cards to owners' ash heaps (spec §1.12.1).
    pub(crate) fn burn_minion(&mut self, m: MinionId) {
        // Wait if controller or >=2 replacements apply; minion stays in play
        // until answered.
        if !self.ask_burn(m, crate::control::BurnThen::Burn) {
            self.burn_minion_now(m);
        }
    }

    /// `burn_minion` skipping `ask_burn` (already asked or unreplaceable,
    /// e.g. blood hunt LSJ 20070417).
    pub(crate) fn burn_minion_now(&mut self, m: MinionId) {
        if !self.state.minions[m.index()].in_play {
            return;
        }
        if self.burn_replaced(m, true) {
            return;
        }
        let contract = self.state.minions[m.index()].is_vampire() && self.state.bears_contract(m);
        let blood = self.state.minions[m.index()].blood;
        let vampire = self.state.minions[m.index()].is_vampire();
        let owner = self.state.minions[m.index()].owner;
        let capacity = vampire.then(|| self.state.capacity_by(m, owner)).flatten();
        self.host_burned_or_to_torpor(&[m]);
        let foe = self.combat.as_mut().and_then(|c| {
            let i = c.side_of_minion(m)?;
            if vampire {
                c.sides[i].burned_blood = Some(blood);
                c.sides[i].burned_capacity = capacity;
            }
            Some(c.sides[1 - i].minion)
        });
        if let Some(f) = foe {
            self.burned_in_combat_gift(m, f);
        }
        self.burner_gains_blood(m, foe);
        // Burned out of combat by a directed action.
        if self.combat.is_none() {
            let owner = self.state.minions[m.index()].owner;
            let st = &self.state;
            let title = if st.minions[m.index()].is_vampire() {
                st.title_of(m)
            } else {
                crate::crypt::Title::None
            };
            if let Some(a) = self.action.as_mut() {
                if a.directed_seat(st).is_some() {
                    a.burned_owners.push((owner, title, capacity));
                    a.burned_contracted |= contract;
                }
            } else if let Some(burns) = self.card_burns.as_mut() {
                burns.push((owner, title, capacity));
            }
        }
        // Controlled zombie (ally or retainer) burned trigger (rules-qa 55.6).
        let zombie = self.state.minions[m.index()]
            .kind
            .ally_card()
            .is_some_and(|c| {
                crate::library::LIBRARY[c as usize]
                    .labels
                    .contains(&crate::library::Label::Zombie)
            });
        if zombie && self.state.minions[m.index()].in_play {
            let owner = self.state.minions[m.index()].owner;
            self.zombie_burned(owner);
        }
        // Ally burned in combat with acting vampire (not an ally acting via
        // swap, ANK 20180913-2).
        if self.state.minions[m.index()].is_ally() {
            let acting = self
                .combat
                .as_ref()
                .zip(self.action.as_ref())
                .map(|(c, a)| c.acting_in(a));
            let fbi = self.state.ally_burned_in_combat();
            if let (Some(c), Some(a), Some((f, damage, _))) = (self.combat.as_mut(), acting, fbi) {
                let pair = [c.sides[0].minion, c.sides[1].minion];
                if pair.contains(&m)
                    && pair.contains(&a)
                    && a != m
                    && self.state.minions[a.index()].is_vampire()
                {
                    c.fbi_damage += damage;
                    c.fbi_card = Some(f);
                    self.state.cards[f.index()].counters += 1;
                }
            }
        }
        let was_ready = self.state.minions[m.index()].ready();
        let unique_burned =
            self.state.minions[m.index()].present() && self.state.is_unique_minion(m);
        // Yielded contested vampire is not a controlled burn (advanced rules
        // §1.13.3; LSJ 20020429).
        let (burned_vampire, burned_owner) = {
            let v = &self.state.minions[m.index()];
            (v.in_play && v.is_vampire() && !v.contested, v.owner)
        };
        let burned_from_play = self.state.minions[m.index()].in_play;
        let burned_capacity = self.state.capacity_of(m).unwrap_or(0);
        // Returns to owner's uncontrolled region as a new vampire (ANK
        // 20200417).
        let capuchin = self.state.minions[m.index()].in_play.then(|| {
            self.state.printed_mod(
                m,
                crate::cards::Stat::ToUncontrolledWhenBurned,
                crate::state::PrintedCtx::default(),
            )
        });
        let capuchin = capuchin.filter(|&n| n > 0);
        let toll = self.state.minions[m.index()].in_play.then(|| {
            self.state.printed_mod(
                m,
                crate::cards::Stat::ControllerBurnsPoolWhenBurned,
                crate::state::PrintedCtx::default(),
            )
        });
        let toll = toll.filter(|&n| n > 0);
        // Burned first, then removed from game after all burn triggers
        // (advanced rules §1.10.1).
        let removed = self.removed_on_leaving(m);
        // Cards kept from burn: `SoulGemDraw` draws after (even if barred
        // from equipment, LSJ 20010729); `MoveOffBurnedBearer` unless
        // controller is out.
        let (mut gem, mut movers, mut breaks) = (None, Vec::new(), Vec::new());
        if self.state.minions[m.index()].in_play {
            let on = |c: &crate::state::CardInPlay| c.host == Some(m);
            let vampire = self.state.minions[m.index()].is_vampire();
            let ousted = self.state.seats[self.state.minions[m.index()].owner.index()].ousted;
            for (id, r) in self.fired_riders(Hook::BearerBurned, &HookAt::on(&on)) {
                for e in r.effects {
                    match *e {
                        crate::cards::Effect::SoulGemDraw => {
                            if vampire && gem.is_none() {
                                gem = Some(id);
                            }
                        }
                        crate::cards::Effect::MayMoveOffBurnedBearer => {
                            if !ousted {
                                movers.push(id);
                            }
                        }
                        crate::cards::Effect::BecomesRetainerOnBy {
                            life,
                            subtype,
                            layers,
                        } => breaks.push((id, life, subtype, layers)),
                        // Combat burn grants counters to opponent regardless of
                        // cause (advanced rules §5.4.1; LSJ 20090922), or on
                        // diablerie action.
                        crate::cards::Effect::CountersToVanquisher { up_to: None } => {
                            let diablerist = self
                                .action
                                .as_ref()
                                .filter(|a| {
                                    a.kind == ActionKind::Diablerie && a.torpor_target == Some(m)
                                })
                                .map(|a| a.acting);
                            if let Some(t) = foe.or(diablerist) {
                                let seat = self.state.minions[t.index()].owner;
                                let n = std::mem::take(&mut self.state.cards[id.index()].counters);
                                self.state.gain_pool(seat, n as i32);
                            }
                        }
                        other => unreachable!("not a bearer-burned rider effect: {other:?}"),
                    }
                }
            }
        }
        // "Younger": the burned vampire's capacity in game (Discipline
        // cards included) against the drawn card's printed one (owner,
        // 2026-10-09: spec §5.1).
        let gem_ctx = gem.map(|g| {
            let v = &self.state.minions[m.index()];
            (g, v.owner, self.state.capacity_of(m).unwrap_or(1))
        });
        if let Some(g) = gem {
            self.state.cards[g.index()].host = None;
        }
        // Retainer returning to its player as a retainer if still in play.
        for (id, life, subtype, layers) in breaks {
            let to = self.state.cards[id.index()].by.filter(|&b| {
                let v = &self.state.minions[b.index()];
                b != m && v.in_play && !v.out_of_play && !v.contested
            });
            if let Some(b) = to {
                let c = &mut self.state.cards[id.index()];
                c.host = Some(b);
                c.controller = self.state.minions[b.index()].owner;
                c.counters = life;
                c.became = crate::state::SparseOption(Some(subtype));
                for &modifier in layers {
                    self.state.layers.push(crate::cards::Layer {
                        scope: crate::cards::Scope::InPlay,
                        modifier,
                        source: id,
                    });
                }
            }
        }
        for &id in &movers {
            // Off its employer, still its employer's controller's.
            self.state.cards[id.index()].host = None;
            self.state.cards[id.index()].controller = self.state.minions[m.index()].owner;
            self.interrupts
                .push(crate::draws::Interrupt::MoveOffBurnedBearer {
                    seat: self.state.minions[m.index()].owner,
                    card: id,
                    from: m,
                });
        }
        self.titled_leaving(&[m]);
        self.about_to_leave_ready(&[m]);
        self.state.users_last_controller(m);
        {
            let v = &mut self.state.minions[m.index()];
            v.in_play = false;
            v.clear_blood();
            v.corruption.clear();
            // A burned vampire goes to its owner's ash heap, whoever
            // controls it (an ally's card goes with the cards on it, below).
            if let Some(card) = v.crypt_card() {
                let owner = v.owner_seat();
                if let Some(n) = capuchin {
                    let controller = v.owner;
                    self.state.seats[owner.index()].uncontrolled.push(
                        crate::state::UncontrolledSlot {
                            card,
                            copy: v.copy,
                            counters: 0,
                            banished: None,
                        },
                    );
                    self.state.seats[controller.index()].transfers_next += n as u8;
                } else if removed {
                    let out = &mut self.state.seats[owner.index()].removed_crypt;
                    out.put(card, *v.copy);
                    if let Some(base) = v.merged {
                        out.put(base, *v.merged_copy);
                    }
                } else {
                    let from_play = (!v.contested).then_some((self.state.turn, v.owner));
                    let heap = &mut self.state.seats[owner.index()];
                    heap.burn_vampire(card, *v.copy, from_play);
                    // Merged: both cards (rulebook "Advanced").
                    if let Some(base) = v.merged {
                        heap.burn_vampire(base, *v.merged_copy, from_play);
                    }
                }
            }
            // Stored cards burn to owners' ash heaps (`foreign`, LSJ
            // 2006-10-10).
            let stash = std::mem::take(&mut v.stored.0);
            let controller = v.owner;
            for (card, copy) in stash.pairs() {
                self.state.seats[controller.index()].to_ash(card, copy);
            }
            let v = &mut self.state.minions[m.index()];
            // Token burned then removed from the game (LSJ 20090920).
            if let crate::state::MinionKind::Token { card, .. } = v.kind {
                let owner = v.owner_seat();
                self.state.seats[owner.index()].removed.put(card, *v.copy);
            }
            // A represented minion's card to its owner's ash heap, never
            // burned from play (PIB 20130128-2, LSJ 20100325-2).
            if let crate::state::MinionKind::Represented { card, crypt, .. } = v.kind {
                let heap = &mut self.state.seats[v.owner_seat().index()];
                if crypt {
                    heap.ash_crypt.put(card, *v.copy);
                } else {
                    heap.ash.put(card, *v.copy);
                }
            }
        }
        let controlled = !self.state.minions[m.index()].contested;
        for ci in 0..self.state.cards.len() {
            let c = &self.state.cards[ci];
            let shuffled = c.body == Some(m)
                && crate::cards::lookup(c.card).is_some_and(|d| {
                    d.riders.iter().any(|r| {
                        r.hook == Hook::SelfBurned
                            && r.effects
                                .contains(&crate::cards::Effect::ShuffleSourceIntoLibrary)
                    })
                });
            if shuffled {
                self.shuffle_into_library(CardId(ci as u32));
            } else if c.host == Some(m) || c.body == Some(m) {
                // Ally burned from play recorded as itself (LSJ 20100325-2).
                let ally = c.body == Some(m)
                    && controlled
                    && crate::library::LIBRARY[c.card as usize]
                        .types
                        .contains(&crate::library::CardType::Ally);
                let (owner, copy) = (c.owner, *c.copy);
                let controller = self.state.minions[m.index()].owner;
                self.burn_card_in_play(CardId(ci as u32));
                let turn = self.state.turn;
                let heap = &mut self.state.seats[owner.index()];
                if ally && heap.ash.pairs().any(|(_, k)| k == copy) {
                    heap.burned_allies.0.push(copy);
                    heap.burned_minion_cards.0.push((copy, turn, controller));
                }
            }
        }
        if was_ready {
            self.leave_riders(Hook::ReadyMinionBurnedOrTorpor, &[m]);
        }
        // Predator/prey vampire burn triggers (from torpor too).
        if burned_vampire {
            self.neighbor_vampire_burned(burned_owner);
            for (id, r) in self.fired_riders(Hook::OwnVampireBurned, &HookAt::of(burned_owner)) {
                for e in r.effects {
                    match *e {
                        crate::cards::Effect::CryptVampireToReady {
                            burned_above,
                            below,
                            blood,
                        } => {
                            if burned_capacity > burned_above
                                && self.state.cards[id.index()].in_play
                            {
                                self.burn_card_in_play(id);
                                self.interrupts.push(Interrupt::CryptToReady {
                                    seat: burned_owner,
                                    below,
                                    blood,
                                });
                            }
                        }
                        other => unreachable!("not an own-vampire-burned effect: {other:?}"),
                    }
                }
            }
        }
        // Cards burning when their chosen vampire burns (RTR 19941109).
        let with: Vec<CardId> = self
            .state
            .in_play_layers()
            .filter(|l| {
                l.modifier == crate::cards::Modifier::BurnsWithChosen
                    && self.state.cards[l.source.index()].chosen.first() == Some(&m)
            })
            .map(|l| l.source)
            .collect();
        for c in with {
            if self.state.cards[c.index()].present() {
                self.burn_card_in_play(c);
            }
        }
        if unique_burned {
            for (id, r) in self.fired_riders(Hook::UniqueMinionBurned, &HookAt::ANY) {
                for &e in r.effects {
                    self.apply_rider_effect(id, e, Hook::UniqueMinionBurned);
                }
            }
        }
        if burned_from_play {
            for (id, r) in self.fired_riders(Hook::MinionBurned, &HookAt::of(burned_owner)) {
                for e in r.effects {
                    match *e {
                        crate::cards::Effect::MayLockForDisciplineSearch { blood } => {
                            let seat = self.state.card_controller(id);
                            self.interrupts.push(Interrupt::MayLockForDisciplineSearch {
                                seat,
                                card: id,
                                blood,
                            });
                        }
                        other => unreachable!("not a minion-burned effect: {other:?}"),
                    }
                }
            }
        }
        if let Some((g, seat, cap)) = gem_ctx {
            self.soul_gem(g, seat, cap);
        }
        if let Some(n) = toll {
            let mut loss = vec![0; self.state.seats.len()];
            loss[burned_owner.index()] = n;
            self.burn_separately(loss, Some(crate::notes::Source::Minion(m)));
        }
    }

    /// Slots in `s`'s uncontrolled region holding a representable vampire.
    pub(crate) fn represent_slots(&self, s: SeatId) -> Vec<usize> {
        let seat = &self.state.seats[s.index()];
        (0..seat.uncontrolled.len())
            .filter(|&i| {
                let u = &seat.uncontrolled[i];
                u.card != crate::state::CREATED
                    && u.banished.is_none()
                    && crate::state::vampire_card(u.card)
            })
            .collect()
    }

    /// Place `card` in `s`'s ready region representing `of`: able to act
    /// (LSJ 20080426), contesting if unique, using `of`'s life or card's
    /// capacity/life plus entrant bonus.
    pub(crate) fn raise_represented(
        &mut self,
        s: SeatId,
        card: u16,
        crypt: bool,
        owner: SeatId,
        copy: crate::copies::Untracked<crate::copies::CopyId>,
        of: &'static crate::state::Represent,
    ) -> MinionId {
        // Library card's printed life.
        let life = of.life.unwrap_or_else(|| {
            if crypt {
                crate::crypt::CRYPT[card as usize].capacity
            } else {
                crate::library::LIBRARY[card as usize]
                    .body
                    .map_or(0, |b| b.life)
            }
        });
        let life = life
            + self
                .state
                .entrant_life_bonus(std::slice::from_ref(&of.subtype));
        let body = crate::library::Body {
            life,
            strength: of.strength,
            bleed: of.bleed,
        };
        let m = MinionId(self.state.minions.len() as u32);
        let mut v = crate::state::Minion::new(
            s,
            crate::state::MinionKind::Represented {
                card,
                crypt,
                body,
                of,
            },
            life,
        );
        v.copy = copy;
        v.origin = (owner != s).then_some(owner);
        self.state.minions.push(v);
        self.enter_card_contest(m);
        m
    }

    /// Remove fury tokens from play once no longer attempting to block.
    fn rest_fury_tokens(&mut self) {
        let attempting = self.action.as_ref().and_then(|a| match a.state {
            crate::actions::ActionState::Attempt(m) => Some(m),
            _ => None,
        });
        for i in 0..self.state.minions.len() {
            let v = &mut self.state.minions[i];
            if v.in_play
                && matches!(v.kind, crate::state::MinionKind::Fury { .. })
                && attempting != Some(MinionId(i as u32))
            {
                v.in_play = false;
            }
        }
    }

    /// Transform ritual host with >=11 counters: burns Baali, enters ready
    /// with 9 blood unlocked, then picks 3 Disciplines.
    pub(crate) fn great_beast_at_eleven(&mut self, id: CardId) {
        let c = &self.state.cards[id.index()];
        if !c.present() || c.counters < 11 {
            return;
        }
        let (seat, card, baali) = (self.state.card_controller(id), c.card, c.host);
        self.state.cards[id.index()].host = None;
        self.state.cards[id.index()].counters = 0;
        if let Some(b) = baali {
            self.burn_minion(b);
        }
        let m = MinionId(self.state.minions.len() as u32);
        self.state.minions.push(crate::state::Minion::new(
            seat,
            crate::state::MinionKind::GreatBeast { card, id },
            9,
        ));
        self.state.cards[id.index()].body = Some(m);
        self.interrupts
            .push(crate::draws::Interrupt::BeastDisciplines { seat, minion: m });
        self.stage_contests(m);
    }

    /// On burned vampire (`cap`): younger crypt top card enters ready with
    /// card (LSJ 20100213; repeats if it burns, RTR 20010711), else burns.
    fn soul_gem(&mut self, g: CardId, seat: SeatId, cap: u8) {
        let drawn = self.state.seats[seat.index()].crypt.take_top();
        // Already controlled copy burns on entry and repeats (RTR 20010711;
        // LSJ 20030304).
        if let Some((card, copy)) = drawn.filter(|&(c, _)| {
            crate::crypt::CRYPT[c as usize].capacity < cap && self.state.controls_copy(seat, c)
        }) {
            self.state.seats[seat.index()].burn_vampire(card, copy, None);
            return self.soul_gem(g, seat, crate::crypt::CRYPT[card as usize].capacity);
        }
        match drawn {
            Some((card, copy)) if crate::crypt::CRYPT[card as usize].capacity < cap => {
                // Imbued gets no life and incapacitates at once (rulebook
                // "Appendix: Imbued Rules").
                let imbued = crate::crypt::CRYPT[card as usize].imbued;
                let capacity = if imbued {
                    0
                } else {
                    crate::crypt::CRYPT[card as usize].capacity
                };
                let v = self.add_minion(seat, card, capacity, false);
                if imbued {
                    self.state.minions[v.index()].incapacitated = true;
                }
                self.state.minions[v.index()].copy = Untracked(copy);
                self.state.set_host(g, v);
                // Put in play: entry effects, Anarch count, and contest.
                self.vampire_entered(seat, v, card, false);
            }
            other => {
                if let Some((card, copy)) = other {
                    self.state.seats[seat.index()].uncontrolled.push(
                        crate::state::UncontrolledSlot {
                            card,
                            copy: Untracked(copy),
                            counters: 0,
                            banished: None,
                        },
                    );
                }
                self.burn_card_in_play(g);
            }
        }
    }

    /// An ally with no life left: burned; an imbued incapacitated instead
    /// (rulebook "Appendix: Imbued Rules" 1, 5).
    pub(crate) fn lifeless(&mut self, m: MinionId) {
        if self.state.minions[m.index()].is_imbued() {
            self.incapacitate(&[m]);
        } else {
            self.burn_minion(m);
        }
    }

    /// Imbued to the incapacitated region, their life gone (rulebook
    /// "Appendix: Imbued Rules" 5).
    pub(crate) fn incapacitate(&mut self, ms: &[MinionId]) {
        let ms: Vec<MinionId> = ms
            .iter()
            .copied()
            .filter(|&m| self.state.minions[m.index()].ready())
            .collect();
        self.about_to_leave_ready(&ms);
        for &m in &ms {
            self.state.minions[m.index()].incapacitated = true;
        }
        self.leave_riders(Hook::HostIncapacitated, &ms);
    }

    /// Imbued `m` leaves the incapacitated region, gaining 1 life up to its
    /// starting life (rulebook "Appendix: Imbued Rules" 5).
    pub(crate) fn recover(&mut self, m: MinionId) {
        let life = self.state.ally_body(m).map_or(1, |b| b.life);
        let v = &mut self.state.minions[m.index()];
        if v.present() && v.incapacitated {
            v.incapacitated = false;
            v.raise_blood((v.blood + 1).min(life.max(v.blood)));
        }
    }

    /// Send minions to torpor (allies burn, adv. 5.3.3; imbued
    /// incapacitate, spec §5.3; riders fire at once, spec §2.1.3).
    pub(crate) fn minions_to_torpor(&mut self, ms: &[MinionId]) {
        let ms = self.defer_torpor(ms);
        self.torpor_now(&ms);
    }

    /// Finalize torpors as `lost_together` once no seat can save them.
    pub(crate) fn torpor_now(&mut self, ms: &[MinionId]) {
        self.lost_together(|e| e.torpor_together(ms));
    }

    fn torpor_together(&mut self, ms: &[MinionId]) {
        // Track combat torpors even if rescued before end (LSJ 20090325-1).
        if let Some(c) = self.combat.as_mut() {
            c.torpored.extend(ms.iter().copied());
        }
        // Titled-torpor replacement fires before other riders (LSJ 20100527).
        if ms.iter().any(|&m| {
            let v = &self.state.minions[m.index()];
            v.is_vampire() && !v.in_torpor && self.state.title_of(m) != crate::crypt::Title::None
        }) {
            self.release_held(Release::TitledToTorpor);
        }
        let (allies, ms): (Vec<MinionId>, Vec<MinionId>) = ms
            .iter()
            .partition(|m| self.state.minions[m.index()].is_ally());
        for m in allies {
            self.lifeless(m);
        }
        let ms = &ms[..];
        // Read princes' titles before they enter torpor.
        let princes: Vec<(MinionId, crate::crypt::Title)> = ms
            .iter()
            .map(|&m| (m, self.state.claimed_title(m)))
            .filter(|&(m, t)| {
                !self.state.minions[m.index()].in_torpor
                    && crate::cards::TitleClass::Prince.matches(t)
            })
            .collect();
        self.titled_leaving(ms);
        self.about_to_leave_ready(ms);
        let going: Vec<MinionId> = ms
            .iter()
            .copied()
            .filter(|&m| !self.state.minions[m.index()].in_torpor)
            .collect();
        self.host_burned_or_to_torpor(&going);
        for &m in ms {
            self.state.minions[m.index()].in_torpor = true;
        }
        if let Some(a) = self.action.as_mut() {
            a.actor_torpored |= ms.contains(&a.acting);
        }
        self.leave_riders(Hook::HostToTorpor, ms);
        self.leave_riders(Hook::ReadyMinionBurnedOrTorpor, ms);
        for (prince, title) in princes {
            let wills: Vec<(SeatId, CardId)> = self
                .state
                .layers
                .iter()
                .filter(|l| {
                    matches!(
                        l.modifier,
                        crate::cards::Modifier::MayTakeTorporedPrinceTitle { .. }
                    ) && self.state.cards[l.source.index()].host != Some(prince)
                        && self.state.may_take_princes_title(l.source)
                })
                .map(|l| (self.state.card_controller(l.source), l.source))
                .collect();
            for (seat, card) in wills {
                self.interrupts
                    .push(crate::draws::Interrupt::MayTakeTitle { seat, card, title });
            }
        }
        for &m in ms {
            let v = &self.state.minions[m.index()];
            let in_combat = self
                .combat
                .as_ref()
                .is_some_and(|c| c.side_of_minion(m).is_some());
            if v.in_play
                && v.in_torpor
                && (self
                    .state
                    .printed_mod(m, cards::Stat::BurnedAfterTorpor, Default::default())
                    > 0
                    || in_combat
                        && self.state.printed_mod(
                            m,
                            cards::Stat::PoolToOpponentIfBurnedInCombat,
                            Default::default(),
                        ) > 0)
            {
                self.burn_minion(m);
            }
        }
    }

    /// Unlock `m` by effect unless blocked by `ActionCtx::no_unlock`.
    pub(crate) fn effect_unlock(&mut self, m: MinionId) {
        if !self.action.as_ref().is_some_and(|a| a.no_unlock) {
            self.unlock_minion(m);
        }
    }

    pub(crate) fn unlock_card(&mut self, id: CardId) {
        match self.state.cards[id.index()].body {
            Some(m) => self.effect_unlock(m),
            None => self.state.cards[id.index()].locked = false,
        }
    }

    pub(crate) fn lock_card(&mut self, id: CardId) {
        match self.state.cards[id.index()].body {
            Some(m) => self.state.minions[m.index()].locked = true,
            None => self.state.cards[id.index()].locked = true,
        }
    }

    /// Retainer `card` loses `n` life (host pays if `life_from_host`, ANK
    /// 20180525).
    pub(crate) fn retainer_loses_life(&mut self, card: CardId, n: u8) {
        if let Some(h) = self.life_from_host(card) {
            for _ in 0..n {
                if !self.host_pays_life(h) {
                    break;
                }
            }
            return;
        }
        let k = &mut self.state.cards[card.index()].counters;
        *k = k.saturating_sub(n);
        if *k == 0 {
            self.burn_card_in_play(card);
        }
    }

    fn returned_instead_of_burned(&self, id: CardId) -> Option<SeatId> {
        let st = &self.state;
        (0..st.cards.len()).find_map(|i| {
            let c = &st.cards[i];
            let returns = c.present()
                && c.on_card == Some(id)
                && cards::lookup(c.card).is_some_and(|d| {
                    d.modes[c.mode as usize]
                        .effects
                        .contains(&cards::Effect::ReturnsHostCardToHand)
                });
            returns.then(|| st.card_controller(CardId(i as u32)))
        })
    }

    pub(crate) fn life_from_host(&self, card: CardId) -> Option<MinionId> {
        let st = &self.state;
        let c = &st.cards[card.index()];
        let h = c
            .host
            .filter(|h| c.present() && st.minions[h.index()].present())?;
        st.layers
            .iter()
            .any(|l| {
                l.source == card
                    && st.layer_active(l)
                    && l.modifier == cards::Modifier::LifeFromHost
            })
            .then_some(h)
    }

    /// Host burns 1 blood/life for its retainer; true if still in play.
    fn host_pays_life(&mut self, h: MinionId) -> bool {
        if self.state.minions[h.index()].blood == 0 {
            self.burn_minion(h);
            return false;
        }
        if self.state.burn_blood_or_life(h, 1) {
            self.lifeless(h);
        }
        self.state.minions[h.index()].present()
    }

    pub(crate) fn burn_in_play_where(&mut self, f: impl Fn(&crate::library::LibraryCard) -> bool) {
        for i in 0..self.state.cards.len() {
            let c = &self.state.cards[i];
            if c.present() && !c.effect_only && f(&crate::library::LIBRARY[c.card as usize]) {
                self.burn_card_in_play(CardId(i as u32));
            }
        }
    }

    /// Burn `id` to owner's ash heap (cards on it too, LSJ 20021128), or
    /// return to hand if `returned_instead_of_burned`.
    pub(crate) fn burn_card_in_play(&mut self, id: CardId) {
        // Host pays life instead of burning.
        if let Some(h) = self.life_from_host(id) {
            self.host_pays_life(h);
            return;
        }
        // Returned to hand instead; hosted cards still burn (LSJ 20021128).
        if let Some(to) = self.returned_instead_of_burned(id) {
            let c = &self.state.cards[id.index()];
            let (owner, card, copy) = (c.owner, c.card, *c.copy);
            self.card_leaves_play(id, false);
            let ash = &mut self.state.seats[owner.index()].ash;
            let at = (0..ash.len())
                .rev()
                .find(|&i| ash[i] == card && ash.copy(i) == copy);
            if let Some(i) = at {
                let (card, copy) = ash.take(i);
                self.state.seats[to.index()].hand.put(card, copy);
            }
            return;
        }
        if let Some(m) = self.state.cards[id.index()].body {
            if self.state.minions[m.index()].in_play {
                self.burn_minion(m);
                return;
            }
        }
        // Retainer's burn may be replaced.
        if let Some(h) = self.state.cards[id.index()]
            .host
            .filter(|_| self.state.is_retainer(id))
        {
            if self.ask_burn(h, crate::control::BurnThen::Retainer(id)) {
                return;
            }
        }
        self.burn_card_in_play_now(id);
    }

    /// Controlled zombie burned trigger (rules-qa 55.6).
    fn zombie_burned(&mut self, owner: SeatId) {
        for (id, r) in self.fired_riders(Hook::OwnZombieBurned, &HookAt::of(owner)) {
            for e in r.effects {
                match *e {
                    // "You can": its controller's choice (rules-qa 55.6).
                    crate::cards::Effect::MayAddCounter => {
                        self.interrupts
                            .push(crate::draws::Interrupt::MayAddCounter {
                                seat: owner,
                                card: id,
                            })
                    }
                    other => unreachable!("not a zombie rider effect: {other:?}"),
                }
            }
        }
    }

    pub(crate) fn burn_card_in_play_now(&mut self, id: CardId) {
        // Unpreventable damage on bearer/clan, read before leaving
        // (ANK 20180719-3).
        let c = &self.state.cards[id.index()];
        let hit = c.host.and_then(|h| {
            cards::lookup(c.card)?
                .modes
                .iter()
                .flat_map(|md| md.effects)
                .find_map(|e| match *e {
                    cards::Effect::BurnedDamagesBearer { n, who } if who.is(&self.state, h) => {
                        Some((h, n))
                    }
                    _ => None,
                })
        });
        let torpor = c.host.filter(|_| {
            cards::lookup(c.card).is_some_and(|d| {
                d.modes.iter().any(|md| {
                    md.effects
                        .contains(&cards::Effect::BurnedSendsBearerToTorpor)
                })
            })
        });
        let lock = c.host.filter(|_| {
            cards::lookup(c.card).is_some_and(|d| {
                d.modes[c.mode as usize]
                    .effects
                    .contains(&cards::Effect::BurnedLocksBearer)
            })
        });
        // Chosen minion burns blood regardless of who burns it.
        let chosen_burns = cards::lookup(c.card).and_then(|d| {
            d.modes[c.mode as usize]
                .effects
                .iter()
                .find_map(|e| match e {
                    cards::Effect::BurnedChosenBurnsBlood(n) => Some(*n),
                    _ => None,
                })
        });
        let chosen = c.chosen.first().copied();
        // Zombie retainer burned.
        let zombie = (c.present()
            && self.state.is_retainer(id)
            && crate::library::LIBRARY[c.card as usize]
                .labels
                .contains(&crate::library::Label::Zombie))
        .then(|| self.state.card_controller(id));
        self.card_leaves_play(id, false);
        if let Some(owner) = zombie {
            self.zombie_burned(owner);
        }
        if let Some(h) = lock.filter(|h| self.state.minions[h.index()].present()) {
            self.state.minions[h.index()].locked = true;
        }
        if let (Some(n), Some(m)) = (chosen_burns, chosen) {
            if self.state.minions[m.index()].present() && self.state.burn_blood_or_life(m, n) {
                self.burn_minion(m);
            }
        }
        if let Some((h, n)) = hit {
            if self.state.minions[h.index()].present() {
                self.damage_out_of_combat(h, n, false);
            }
        }
        if let Some(h) = torpor {
            let v = &self.state.minions[h.index()];
            if v.present() && v.ready() {
                self.minions_to_torpor(&[h]);
            }
        }
    }

    /// Remove non-minion `id` from the game (as burned, to removed pile).
    pub(crate) fn remove_card_in_play(&mut self, id: CardId) {
        self.card_leaves_play(id, true);
    }

    /// Remove minion `m` from the game (cards on it burn; not burned, so
    /// no burn riders fire).
    pub(crate) fn remove_from_game(&mut self, m: MinionId) {
        if !self.state.minions[m.index()].in_play {
            return;
        }
        self.about_to_leave_ready(&[m]);
        self.state.users_last_controller(m);
        let v = &mut self.state.minions[m.index()];
        v.in_play = false;
        v.corruption.clear();
        if let Some(c) = v.crypt_card() {
            let (owner, copy) = (v.owner_seat(), *v.copy);
            let merged = v.merged.map(|base| (base, *v.merged_copy));
            let removed = &mut self.state.seats[owner.index()].removed_crypt;
            removed.put(c, copy);
            if let Some((base, base_copy)) = merged {
                removed.put(base, base_copy);
            }
        }
        let stash = std::mem::take(&mut v.stored.0);
        let controller = v.owner;
        for (card, copy) in stash.pairs() {
            self.state.seats[controller.index()].to_ash(card, copy);
        }
        let v = &self.state.minions[m.index()];
        match v.kind {
            crate::state::MinionKind::Token { card, .. } => {
                let (owner, copy) = (v.owner_seat(), *v.copy);
                self.state.seats[owner.index()].removed.put(card, copy);
            }
            crate::state::MinionKind::Represented { card, crypt, .. } => {
                let (owner, copy) = (v.owner_seat(), *v.copy);
                if crypt {
                    self.state.seats[owner.index()]
                        .removed_crypt
                        .put(card, copy);
                } else {
                    self.state.seats[owner.index()].removed.put(card, copy);
                }
            }
            _ => {}
        }
        for ci in 0..self.state.cards.len() {
            let c = &self.state.cards[ci];
            if !c.in_play {
                continue;
            }
            if c.body == Some(m) {
                self.card_leaves_play(CardId(ci as u32), true);
            } else if c.host == Some(m) {
                self.burn_card_in_play(CardId(ci as u32));
            }
        }
    }

    pub(crate) fn removed_on_leaving(&self, m: MinionId) -> bool {
        self.state.printed_mod(
            m,
            crate::cards::Stat::RemovedOnLeavingPlay,
            crate::state::PrintedCtx::default(),
        ) > 0
    }

    /// Fire `Hook::NeighborVampireBurned` for `owner`'s predator and prey.
    fn neighbor_vampire_burned(&mut self, owner: SeatId) {
        let mut gains = Vec::new();
        for (i, v) in self.state.minions.iter().enumerate() {
            if !v.present() || v.owner == owner {
                continue;
            }
            if self.state.predator(v.owner) != owner && self.state.prey(v.owner) != owner {
                continue;
            }
            let m = MinionId(i as u32);
            for r in self.printed_riders(m, Hook::NeighborVampireBurned, None) {
                for e in r.effects {
                    match *e {
                        crate::cards::Effect::AddHostBlood(n) => gains.push((m, n)),
                        other => unreachable!("not a neighbor-burned rider effect: {other:?}"),
                    }
                }
            }
        }
        for (m, n) in gains {
            let own = crate::notes::Cause::Effect(crate::notes::Source::Minion(m));
            self.caused(own, |e| e.state.gain_blood(m, n));
        }
    }

    fn card_leaves_play(&mut self, id: CardId, removed: bool) {
        let c = &mut self.state.cards[id.index()];
        if !c.in_play {
            return;
        }
        // Cards hosted on burned card burn with it (LSJ 20021128).
        let on: Vec<CardId> = (0..self.state.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&o| {
                let x = &self.state.cards[o.index()];
                x.in_play && x.on_card == Some(id)
            })
            .collect();
        for o in on {
            self.burn_card_in_play(o);
        }
        // Sect override gone: revert to underlying or latest other override
        // (RTR 20201130); clan override gone.
        for v in &mut self.state.minions {
            v.clan_overrides.0.retain(|&(_, c)| c != id);
            if v.clan_overrides.0.len() == 1
                && v.deranged
                    .is_some_and(|(.., d)| Some(d) == v.clan_overrides.0.first().map(|o| o.1))
            {
                v.clan_overrides.0.clear();
            }
        }
        for i in 0..self.state.minions.len() {
            if self.state.minions[i]
                .deranged
                .is_some_and(|(.., d)| d == id)
            {
                let m = MinionId(i as u32);
                self.state.minions[i].deranged = self.state.override_without(m, id);
            }
        }
        let c = &mut self.state.cards[id.index()];
        // Sect change ends with the card unless another replaced it (owner,
        // 2026-10-28: rules-qa 104.3).
        if let (Some((before, wrote)), Some(h)) = (c.sect_change.take(), c.host) {
            let v = &mut self.state.minions[h.index()];
            if v.sect_override == Some(wrote) {
                v.sect_override = before;
            }
        }
        let c = &mut self.state.cards[id.index()];
        if let (Some((before, wrote)), Some(h)) = (c.clan_change.0.take(), c.host) {
            let v = &mut self.state.minions[h.index()];
            if v.clan_change == Some(wrote) {
                v.clan_change = before;
            }
        }
        let c = &mut self.state.cards[id.index()];
        c.in_play = false;
        let removed = removed || c.removed_when_burned;
        let (owner, card, copy) = (c.owner, c.card, *c.copy);
        let stored = std::mem::take(&mut c.stored);
        // Held vampire burns with it (LSJ 20021128).
        if let Some((v, vcopy, vowner)) = c.held_vampire.take() {
            self.state.seats[vowner.index()].burn_vampire(v, vcopy.0, None);
        }
        let c = &mut self.state.cards[id.index()];
        // Stored cards burn to `stored_owner` or controller.
        let stored_to = c.stored_owner.unwrap_or(owner);
        self.remove_ghouls_of(id);
        for i in 0..self.state.seats.len() {
            if let Some(k) = self.state.seats[i]
                .held_in_play
                .iter()
                .position(|&h| h == id)
            {
                self.state.seats[i].held_in_play.remove(k);
                if !self.state.seats[i].ousted {
                    self.replace(SeatId(i as u8), 1, None);
                }
            }
        }
        // Lingering effect's card is already in the ash heap.
        if !self.state.cards[id.index()].effect_only {
            // Retainer burned from play recorded as itself.
            let retainer = crate::library::LIBRARY[card as usize]
                .types
                .contains(&crate::library::CardType::Retainer);
            let turn = self.state.turn;
            let controller = self.state.card_controller(id);
            let seat = &mut self.state.seats[owner.index()];
            if removed {
                seat.removed.put(card, copy);
            } else {
                seat.to_ash(card, copy);
                if retainer {
                    seat.burned_minion_cards.0.push((copy, turn, controller));
                }
            }
        }
        if !self.state.cards[id.index()].effect_only {
            self.state.seats[stored_to.index()].to_ash_all(stored);
        }
        self.state
            .layers
            .retain(|l| l.scope == crate::cards::Scope::Action || l.source != id);
        self.release_unmeddled();
    }

    /// Release `Release::MinionPhaseEnd` draws if the last holding card
    /// left mid-phase (LSJ 20021008).
    fn release_unmeddled(&mut self) {
        for i in 0..self.state.seats.len() {
            let s = SeatId(i as u8);
            let seat = &self.state.seats[i];
            if seat.held[Release::MinionPhaseEnd] > 0 && !seat.ousted && !self.state.meddled(s) {
                self.replace_held(s, Release::MinionPhaseEnd, 0, None);
            }
        }
    }

    /// Remove ghouls created by `id` from the game without burning them
    /// (LSJ 20090920); cards on them burn.
    fn remove_ghouls_of(&mut self, id: CardId) {
        for i in 0..self.state.minions.len() {
            let v = &self.state.minions[i];
            if let crate::state::MinionKind::Token {
                card: t, source, ..
            } = v.kind
            {
                if source == id && v.in_play {
                    let owner = v.owner_seat();
                    let v = &mut self.state.minions[i];
                    v.in_play = false;
                    v.clear_blood();
                    let copy = *v.copy;
                    self.state.seats[owner.index()].removed.put(t, copy);
                    for ci in 0..self.state.cards.len() {
                        if self.state.cards[ci].host == Some(MinionId(i as u32)) {
                            self.burn_card_in_play(CardId(ci as u32));
                        }
                    }
                }
            }
        }
    }

    /// Shuffle `id` into owner's library (or removed if ousted); stored burn.
    pub(crate) fn shuffle_into_library(&mut self, id: CardId) {
        let c = &mut self.state.cards[id.index()];
        if !c.in_play {
            return;
        }
        c.in_play = false;
        let (owner, card, copy, stored_to) =
            (c.owner, c.card, *c.copy, c.stored_owner.unwrap_or(c.owner));
        let stored = std::mem::take(&mut c.stored);
        if !self.state.seats[stored_to.index()].ousted {
            self.state.seats[stored_to.index()].to_ash_all(stored);
        }
        let seat = &mut self.state.seats[owner.index()];
        if seat.ousted {
            seat.removed.put(card, copy);
        } else {
            seat.library.put(card, copy);
            self.shuffle_library(owner);
        }
        self.state
            .layers
            .retain(|l| l.scope == crate::cards::Scope::Action || l.source != id);
        self.release_unmeddled();
    }

    /// The active Methuselah passed out of a phase: the impulse goes round
    /// the other seats (rules-qa 7.9) before the phase ends.
    pub(crate) fn open_phase_rotation(&mut self, phase: Flow) {
        let mut window = OrderedWindow::new(self.state.clockwise_from(self.state.active));
        window.pass();
        self.flow = Flow::PhaseRotation {
            resume: Box::new(phase),
            window,
            closing: true,
        };
    }

    /// Between-actions impulse rotation in the minion phase (ANK 20210608;
    /// spec §2.1.3): active seat first, resuming `Flow::MinionPhase` on pass.
    pub(crate) fn open_between_actions(&mut self) {
        self.flow = Flow::PhaseRotation {
            resume: Box::new(Flow::MinionPhase),
            window: OrderedWindow::new(self.state.clockwise_from(self.state.active)),
            closing: false,
        };
    }

    pub(crate) fn phase_rotation_closing(&self) -> bool {
        matches!(self.flow, Flow::PhaseRotation { closing: true, .. })
    }

    pub fn is_between_actions(&self) -> bool {
        matches!(self.flow, Flow::PhaseRotation { closing: false, .. })
    }

    /// Mandatory influence-phase effects resolved before passing (owner,
    /// 2026-09-26: spec §1.1.2).
    pub(crate) fn influence_burns_due(&self) -> Vec<CardId> {
        let s = self.state.active;
        (0..self.state.cards.len())
            .map(|ci| CardId(ci as u32))
            .filter(|&id| {
                let c = &self.state.cards[id.index()];
                // Spared by `spared_at_influence` this phase.
                let spared = self.state.seats[s.index()]
                    .spared_at_influence
                    .0
                    .is_some_and(|(name, turn)| {
                        turn == self.state.turn
                            && crate::library::LIBRARY[c.card as usize].name == name
                    });
                c.present()
                    && self.state.card_controller(id) == s
                    && crate::cards::lookup(c.card).is_some_and(|d| {
                        let effects = d.modes[c.mode as usize].effects;
                        effects.contains(&crate::cards::Effect::BurnAtInfluencePerPreyReady)
                            || effects
                                .contains(&crate::cards::Effect::HostOutBloodToOlderUncontrolled)
                            || effects.contains(&crate::cards::Effect::BurnAtInfluence) && !spared
                    })
            })
            .collect()
    }

    /// Resolve one mandatory influence-phase effect; true if active seat
    /// was ousted and turn passed.
    pub(crate) fn influence_burn(&mut self, id: CardId) -> bool {
        let s = self.state.active;
        let c = &self.state.cards[id.index()];
        // Host removed regardless of readiness; blood read live.
        if let Some(h) = c.host.filter(|_| {
            crate::cards::lookup(c.card).is_some_and(|d| {
                d.modes[c.mode as usize]
                    .effects
                    .contains(&crate::cards::Effect::HostOutBloodToOlderUncontrolled)
            })
        }) {
            let blood = self.state.minions[h.index()].blood;
            let capacity = self
                .state
                .capacity_of(h)
                .expect("Social Ladder's host is a vampire");
            self.remove_from_game(h);
            if blood > 0 {
                self.interrupts.push(Interrupt::UncontrolledBlood {
                    seat: s,
                    clan: None,
                    n: blood,
                    may: false,
                    cause: Cause::Effect(Source::Card(id)),
                    older_than: Some(capacity),
                });
            }
            return false;
        }
        if crate::cards::lookup(c.card).is_some_and(|d| {
            d.modes[c.mode as usize]
                .effects
                .contains(&crate::cards::Effect::BurnAtInfluence)
        }) {
            self.burn_card_in_play(id);
            return false;
        }
        let prey = self.state.prey(s);
        let loss = self
            .state
            .minions_of(prey)
            .filter(|m| self.state.minions[m.index()].ready())
            .count() as i32;
        self.burn_card_in_play(id);
        self.state.seats[s.index()].lose_pool(loss);
        loss > 0 && self.state.seats[s.index()].pool <= 0 && self.oust_and_pass(s)
    }

    /// Card in play stealing `m` on burn, and the life it leaves.
    fn book_steal(&self, m: MinionId) -> Option<(CardId, u8)> {
        let c = self.combat.as_ref()?;
        let st = &self.state;
        let i = c.side_of_minion(m)?;
        let opp = c.sides[1 - i].minion;
        let book = st.borne(opp).find_map(|l| match l.modifier {
            crate::cards::Modifier::HostStealsOpposingAllyOnBurn(n) => Some((l.source, n)),
            _ => None,
        })?;
        (st.minions[m.index()].is_ally()
            && st.minions[m.index()].in_play
            && st.minions[opp.index()].is_vampire())
        .then_some(book)
    }

    /// Opposing ally about to burn is stolen locked (1 life if 0), ending
    /// combat (LSJ 20020618).
    fn book_takes_ally(&mut self, m: MinionId) -> bool {
        let Some((_, life)) = self.book_steal(m) else {
            return false;
        };
        let c = self.combat.as_ref().expect("combat");
        let i = c.side_of_minion(m).expect("in the combat");
        let opp = c.sides[1 - i].minion;
        let to = self.state.minions[opp.index()].owner;
        let v = &mut self.state.minions[m.index()];
        v.take_for_good(to);
        v.locked = true;
        v.raise_blood(v.blood.max(life));
        self.enter_card_contest(m);
        let c = self.combat.as_mut().expect("combat");
        c.round_over = true;
        c.press_continue = false;
        true
    }

    /// The card removing `m` from the game as it would burn: `m`'s
    /// controller the prey of that card's controller, read now.
    fn prey_burn_remover(&self, m: MinionId) -> Option<CardId> {
        let st = &self.state;
        let v = &st.minions[m.index()];
        if !v.present() {
            return None;
        }
        st.in_play_layers()
            .find(|l| {
                l.modifier == crate::cards::Modifier::RemovesPreyBurningMinions
                    && st.prey(st.card_controller(l.source)) == v.owner
            })
            .map(|l| l.source)
    }

    /// Send ready unlocked bearers that must hunt to torpor, read live.
    fn settle_hunts_to_torpor(&mut self) {
        if !matches!(self.flow, Flow::MinionPhase) || self.action.is_some() || self.combat.is_some()
        {
            return;
        }
        let st = &self.state;
        let due: Vec<MinionId> = st
            .ready_unlocked(st.active)
            .into_iter()
            .filter(|&m| st.must_hunt(m) && st.hunts_to_torpor(m).is_some())
            .collect();
        for &m in &due {
            if self.state.hunts_to_torpor(m) == Some(true) {
                self.state.minions[m.index()].locked = true;
            }
        }
        if !due.is_empty() {
            self.minions_to_torpor(&due);
        }
    }

    pub(crate) fn close_phase(&mut self, phase: Flow) {
        self.state.equipped_off_action.0.clear();
        match phase {
            Flow::MasterPhase => {
                self.master_phase_end_riders();
                self.state.phase_uses.clear();
                self.state.phase_uses_on.0.clear();
                self.state.phase_actions = 0;
                self.state.optional_action = false;
                self.state.in_minion_phase = true;
                self.state.in_master_phase = crate::state::Sparse(0);
                self.minion_phase_start_riders();
                self.flow = Flow::MinionPhase
            }
            Flow::MinionPhase => {
                self.end_minion_phase();
                self.state.phase_uses.clear();
                self.state.phase_uses_on.0.clear();
                let a = self.state.active;
                let earned = transfers_for_turn(self.state.turn, self.state.format)
                    + self.state.transfer_bonus(a)
                    + std::mem::take(&mut self.state.seats[a.index()].transfers_next);
                let none = std::mem::take(&mut self.state.seats[a.index()].no_transfers_next);
                self.flow = Flow::Influence {
                    left: if none { 0 } else { earned },
                };
                self.state.in_influence_phase = crate::state::Unhashed(true);
                self.release_held(Release::MinionPhaseEnd);
                if self.state.seats[a.index()].held[Release::InfluencePhase] > 0 {
                    self.replace_held(a, Release::InfluencePhase, 0, None);
                }
            }
            Flow::Influence { left } => {
                if self.offer_influence_end_moves() {
                    let a = self.state.active;
                    self.flow = Flow::PhaseRotation {
                        resume: Box::new(Flow::Influence { left }),
                        window: OrderedWindow::after(vec![a], a),
                        closing: true,
                    };
                } else {
                    self.end_influence();
                }
            }
            Flow::Discard => {
                // End-of-discard choice on ready minion; turn ends after
                // answer.
                let a = self.state.active;
                let discards = self.state.seats[a.index()].phase_discards.take();
                let rachel = self.state.minions_of(a).find(|&m| {
                    self.state.minions[m.index()].ready()
                        && self.state.printed_mod(
                            m,
                            crate::cards::Stat::DiscardsToLibrary,
                            crate::state::PrintedCtx::default(),
                        ) > 0
                });
                match (rachel, discards) {
                    (Some(minion), Some(cards)) if !cards.is_empty() => {
                        self.state.seats[a.index()].phase_discards = Some(cards);
                        self.flow = Flow::Discard;
                        self.interrupts
                            .push(crate::draws::Interrupt::MayReturnDiscards { seat: a, minion });
                    }
                    _ => self.end_turn(),
                }
            }
            other => unreachable!("not a phase: {other:?}"),
        }
    }

    /// Run minion-phase end effects before influence or turn cut.
    fn end_minion_phase(&mut self) {
        self.state.in_minion_phase = false;
        // Settle entered-this-turn markers before end effects.
        self.state.settle_entries();
        self.state.entry_clock += 1;
        let a = self.state.active;
        self.state.seats[a.index()].minion_phase_end = self.state.entry_clock;
        self.thirst();
        self.minion_phase_end_riders();
        self.summoned_phase_end();
        self.minion_phase_controls_end();
        self.unlocks_after_minion_phase();
    }

    /// Burn 1 blood on ready vampires below Gehenna count that did not hunt
    /// this turn (failed hunts count, LSJ 20050727).
    fn thirst(&mut self) {
        let Some(thirst) = self.state.global(crate::cards::Modifier::Thirst) else {
            return;
        };
        let n = self.state.gehenna_in_play();
        let s = self.state.active;
        let ms: Vec<MinionId> = self.state.minions_of(s).collect();
        for m in ms {
            let v = &self.state.minions[m.index()];
            if v.ready()
                && v.is_vampire()
                && !v.hunted
                && (self
                    .state
                    .capacity_by(m, self.state.cards[thirst.index()].owner)
                    .unwrap_or(0) as usize)
                    < n
                && !self.state.gehenna_immune(m)
            {
                let card = Cause::Effect(Source::Card(thirst));
                self.caused(card, |e| e.state.burn_blood(m, 1));
            }
        }
    }

    fn master_phase_end_riders(&mut self) {
        let s = self.state.active;
        let hook = cards::Hook::MasterPhaseEnd;
        for (id, r) in self.fired_riders(hook, &HookAt::of(s)) {
            for &e in r.effects {
                match e {
                    cards::Effect::HostBurnBlood(n) => {
                        if let Some(m) = self.state.cards[id.index()].bearer() {
                            let card = Cause::Effect(Source::Card(id));
                            self.caused(card, |e| e.state.burn_blood(m, n));
                        }
                    }
                    cards::Effect::HeldVampireToReadyAtCapacity => {
                        let c = &self.state.cards[id.index()];
                        let Some((v, copy, _)) = c.held_vampire.filter(|_| c.present()) else {
                            continue;
                        };
                        if c.counters < crate::crypt::CRYPT[v as usize].capacity {
                            continue;
                        }
                        let blood = c.counters;
                        self.state.cards[id.index()].held_vampire = None;
                        let forced = self.state.controls_copy(s, v);
                        let m = self.add_minion(s, v, blood, false);
                        self.state.minions[m.index()].copy = copy;
                        self.vampire_entered(s, m, v, forced);
                        self.burn_card_in_play(id);
                    }
                    other => self.apply_rider_effect(id, other, hook),
                }
            }
        }
    }

    /// Minion-phase start riders (including mandatory torpid feeds).
    fn minion_phase_start_riders(&mut self) {
        let s = self.state.active;
        let hook = cards::Hook::MinionPhaseStart;
        for (id, r) in self.fired_riders(hook, &HookAt::of(s)) {
            for &e in r.effects {
                match e {
                    cards::Effect::AddHostBlood(n) => {
                        if let Some(m) = self.state.cards[id.index()].bearer() {
                            let card = Cause::Effect(Source::Card(id));
                            self.caused(card, |e| e.state.gain_blood(m, n));
                        }
                    }
                    other => self.apply_rider_effect(id, other, hook),
                }
            }
        }
    }

    /// Burn retainers summoned until minion phase ends.
    fn summoned_phase_end(&mut self) {
        let active = self.state.active;
        let mut due = Vec::new();
        for e in &mut self.state.summoned.0 {
            if e.1 == active {
                e.2 -= 1;
                if e.2 == 0 {
                    due.push(e.0);
                }
            }
        }
        self.state.summoned.0.retain(|e| e.2 > 0);
        for id in due {
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
    }

    /// Cut turn after minion phase if triggered (post-resolution plays run
    /// first, LSJ 20090731).
    fn settle_turn_cut(&mut self) -> bool {
        let idle = matches!(
            self.flow,
            Flow::MasterPhase
                | Flow::MinionPhase
                | Flow::Influence { .. }
                | Flow::Discard
                | Flow::Abilities { .. }
        );
        if self.state.turn_cut.0.is_none()
            || !idle
            || self.action.is_some()
            || self.combat.is_some()
            || self.referendum.is_some()
            || !self.interrupts.is_empty()
            || self.ousting.is_some()
        {
            return false;
        }
        if self.state.in_minion_phase {
            self.end_minion_phase();
            self.release_held(Release::MinionPhaseEnd);
            // Wait for post-phase unlock interrupts before ending turn.
            if !self.interrupts.is_empty() {
                return true;
            }
        }
        self.state.in_master_phase = crate::state::Sparse(0);
        self.state.in_influence_phase = crate::state::Unhashed(false);
        self.end_turn();
        true
    }

    /// Active seat's minion-phase end riders (in torpor too; empty crypt
    /// moves nothing).
    fn minion_phase_end_riders(&mut self) {
        let s = self.state.active;
        let ms: Vec<MinionId> = self.state.minions_of(s).collect();
        for m in ms {
            if !self.state.minions[m.index()].present() {
                continue;
            }
            for r in self.printed_riders(m, cards::Hook::MinionPhaseEnd, None) {
                for e in r.effects {
                    match *e {
                        cards::Effect::BurnHostCryptTopOut => {
                            self.burn_minion(m);
                            let seat = &mut self.state.seats[s.index()];
                            if let Some((card, copy)) = seat.crypt.take_top() {
                                seat.uncontrolled.push(crate::state::UncontrolledSlot {
                                    card,
                                    copy: Untracked(copy),
                                    counters: 0,
                                    banished: None,
                                });
                            }
                        }
                        cards::Effect::HostBurnBlood(n) => {
                            let own = Cause::Effect(Source::Minion(m));
                            self.caused(own, |e| e.state.burn_blood(m, n));
                        }
                        cards::Effect::LockHost => self.state.minions[m.index()].locked = true,
                        other => unreachable!("not a minion-phase-end rider effect: {other:?}"),
                    }
                }
            }
        }
        let hook = cards::Hook::MinionPhaseEnd;
        for (id, r) in self.fired_riders(hook, &HookAt::of(s)) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, hook);
            }
        }
    }

    fn unlocks_after_minion_phase(&mut self) {
        for i in 0..self.state.minions.len() {
            let v = &mut self.state.minions[i];
            let before = v.timed.len();
            v.timed
                .retain(|&(l, ..)| l != crate::cards::Lasting::MayUnlockAfterMinionPhase);
            if v.timed.len() < before && v.present() && v.locked {
                let seat = v.owner;
                self.interrupts.push(crate::draws::Interrupt::MayUnlock {
                    seat,
                    minion: MinionId(i as u32),
                    once_each_turn: false,
                    blood: 0,
                });
            }
        }
    }

    /// Burn another random event in play.
    pub(crate) fn uncoiling(&mut self, u: CardId) {
        if !self.state.cards[u.index()].present() {
            return;
        }
        let events: Vec<CardId> = (0..self.state.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&c| {
                let k = &self.state.cards[c.index()];
                c != u
                    && k.present()
                    && !k.effect_only
                    && crate::library::LIBRARY[k.card as usize]
                        .types
                        .contains(&crate::library::CardType::Event)
            })
            .collect();
        if !events.is_empty() {
            let i = self.rng.effect().below(events.len());
            self.burn_card_in_play(events[i]);
        }
    }

    /// Pending discard-phase mandatory cards for active seat (includes
    /// cards played this discard phase, spec §1.1.2).
    pub(crate) fn discard_dues(&self) -> Vec<CardId> {
        let s = self.state.active;
        let mut due: Vec<CardId> = self
            .state
            .layers
            .iter()
            .filter(|l| match l.modifier {
                crate::cards::Modifier::BurnsAnEventEachDiscard => {
                    self.state.card_controller(l.source) == s
                }
                crate::cards::Modifier::TorporPoolBurn => true,
                _ => false,
            })
            .map(|l| l.source)
            .filter(|&c| {
                self.state.cards[c.index()].present()
                    && !self.state.seats[s.index()].discard_resolved.contains(&c)
            })
            .collect();
        due.dedup();
        // Only controller's own counters (not predator's).
        let mut own: Vec<CardId> = self
            .fired_riders(Hook::DiscardPhase, &HookAt::of(s))
            .into_iter()
            .filter(|&(id, r)| {
                // Host's controller's discard phase, even if card is another's.
                (self.state.card_controller(id) == s
                    || r.requires
                        .contains(&crate::cards::Requirement::HostControllerActive))
                    && !self.state.seats[s.index()].discard_resolved.contains(&id)
                    && !r
                        .effects
                        .contains(&crate::cards::Effect::PredatorTakesControl)
                    && !r.effects.is_empty()
            })
            .map(|(id, _)| id)
            .collect();
        own.dedup();
        due.extend(own);
        due
    }

    /// Offer once-per-phase influence-end moves to ready (RTR 20080809)
    /// where counters + vampire's reach capacity and no copy is controlled.
    fn offer_influence_end_moves(&mut self) -> bool {
        if std::mem::replace(
            &mut self.state.influence_end_asked,
            crate::state::Unhashed(true),
        )
        .0
        {
            return false;
        }
        let st = &self.state;
        let s = st.active;
        let due: Vec<CardId> = st
            .in_play_layers()
            .filter(|l| {
                l.modifier == cards::Modifier::CounterPerOwnTransfer
                    && st.card_controller(l.source) == s
            })
            .filter_map(|l| {
                let i = st.chosen_slot(l.source)?;
                let u = &st.seats[s.index()].uncontrolled[i];
                let total = u.counters + st.cards[l.source.index()].counters;
                (total >= crate::crypt::CRYPT[u.card as usize].capacity
                    && !st.controls_copy(s, u.card))
                .then_some(l.source)
            })
            .collect();
        for card in &due {
            self.interrupts.push(Interrupt::MayReadyChosen {
                seat: s,
                card: *card,
            });
        }
        !due.is_empty()
    }

    pub(crate) fn end_influence(&mut self) {
        self.state.in_influence_phase = crate::state::Unhashed(false);
        self.state.influence_end_asked = crate::state::Unhashed(false);
        self.state.phase_uses.clear();
        self.state.phase_uses_on.0.clear();
        let s = self.state.active;
        // Settle entered-this-turn markers.
        self.state.settle_entries();
        self.state.entry_clock += 1;
        self.state.seats[s.index()].influence_end = self.state.entry_clock;
        let spent = self.state.ash_return_copies(s);
        self.state.seats[s.index()].ash_return_spent.0.extend(spent);
        // "Do not replace until your next discard phase": replaced as the
        // phase begins, ahead of anything else in it (spec §1.9.2).
        if self.state.seats[s.index()].held[Release::NextDiscardPhase] > 0 {
            self.replace_held(s, Release::NextDiscardPhase, 0, None);
        }
        self.release_held(Release::TurnDiscardPhase);
        self.state.seats[s.index()].discard_resolved.clear();
        self.state.seats[s.index()]
            .discard_resolved_minions
            .0
            .clear();
        self.state.seats[s.index()].phase_discards = Some(Vec::new());
        let printed = self.state.printed_discard_actions(s);
        self.state.seats[s.index()].dpa = (1 + printed).max(0) as u8;
        let wiped: Vec<CardId> = self
            .state
            .in_play_layers()
            .filter(|l| {
                l.modifier == crate::cards::Modifier::CountersBurnedInPredatorsDiscardPhase
                    && self.state.predator(self.state.card_controller(l.source)) == s
            })
            .map(|l| l.source)
            .collect();
        for c in wiped {
            self.state.cards[c.index()].counters = 0;
        }
        self.state.seats[s.index()].granted_dpa = 0;
        self.state.seats[s.index()].event_played = false;
        self.state.seats[s.index()].gehenna_put = false;
        // Discard-phase bonus ends (spec §6.8.2).
        self.state.seats[s.index()]
            .timed
            .expire(Expiry::DiscardPhase);
        // Next-discard-phase unlocks (spec §2.1.1).
        for i in 0..self.state.minions.len() {
            let v = &mut self.state.minions[i];
            match v.pending_discard_unlock.take() {
                Some(crate::state::PendingDiscardUnlock::Always) => {
                    self.unlock_minion(MinionId(i as u32));
                }
                Some(crate::state::PendingDiscardUnlock::IfClan(c)) if v.clan() == Some(c) => {
                    self.unlock_minion(MinionId(i as u32));
                }
                Some(crate::state::PendingDiscardUnlock::MayIfClan(clan)) => {
                    v.discard_unlock = Some((clan, 0, crate::copies::Untracked(None)));
                }
                _ => {}
            }
        }
        self.flow = Flow::Discard;
    }

    /// End-of-turn cleanup (hand size bonus ends, LSJ 20100812; cards over
    /// size stay) and pass turn.
    pub(crate) fn end_turn(&mut self) {
        let s = self.state.active;
        for (id, r) in self.fired_riders(Hook::EndOfTurn, &HookAt::of(s)) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, Hook::EndOfTurn);
            }
        }
        // End-of-turn temporary control returns minion as-is (torpor
        // included, LSJ 20010119), or removes if owner ousted (ANK
        // 20181110).
        for i in 0..self.state.minions.len() {
            let m = &self.state.minions[i];
            let Some(t) = m.temp.filter(|_| m.owner == s && m.in_play) else {
                continue;
            };
            match t.until {
                crate::state::TempUntil::Unlock | crate::state::TempUntil::GiversUnlock => {
                    continue;
                }
                crate::state::TempUntil::EndOfTurn(skip) if skip > 0 => {
                    self.state.minions[i].temp.as_mut().unwrap().until =
                        crate::state::TempUntil::EndOfTurn(skip - 1);
                    continue;
                }
                _ => self.return_temporary(i, t.from),
            }
        }
        self.state.forced_bleeds.0.clear();
        self.state.cardless_bleeds.0.clear();
        // Immunity ends with turn once source is out of play (kept through its
        // own resolution).
        let cards = &self.state.cards;
        self.state
            .immune_to
            .0
            .retain(|&(copy, _)| cards.iter().any(|c| c.in_play && *c.copy == copy));
        // Turn-scoped hand-size bonuses end across all seats (LSJ 20100812).
        for seat in &mut self.state.seats {
            seat.timed.expire(Expiry::EndOfTurn);
        }
        // Next-discard-phase unlock flag lasts one discard phase.
        for m in &mut self.state.minions {
            if m.owner == s {
                m.discard_unlock = None;
            }
        }
        self.next_turn();
    }

    /// Move `m`, its cards (but `card`), and counters out of play; breaks
    /// temporary control to permanent controller (LSJ 20040526).
    pub(crate) fn descend(&mut self, m: MinionId, card: CardId) {
        if let Some(t) = self.state.minions[m.index()].temp.take() {
            self.state.minions[m.index()].owner = t.from;
        }
        let owner = self.state.minions[m.index()].owner;
        self.state.cards[card.index()].controller = owner;
        if self.removed_on_leaving(m) {
            self.remove_from_game(m);
            return;
        }
        self.about_to_leave_ready(&[m]);
        self.state.minions[m.index()].out_of_play = true;
        self.cards_out_with(m, Some(card));
        self.leave_contests(m);
    }

    /// Return `m` and its cards to play (cards unlocked, LSJ 20060908),
    /// burning `card`.
    pub(crate) fn ascend(&mut self, m: MinionId, card: CardId, unlocked: bool) {
        let v = &mut self.state.minions[m.index()];
        v.out_of_play = false;
        v.locked = !unlocked;
        self.cards_back_with(m);
        self.burn_card_in_play(card);
        // Back in its contests, its titles' too (LSJ 20080816).
        self.enter_card_contest(m);
        self.enter_title_contest(m);
    }

    /// End minion-phase temporary control (returns as-is, torpor included).
    fn minion_phase_controls_end(&mut self) {
        for i in 0..self.state.minions.len() {
            let m = &self.state.minions[i];
            if let Some(t) = m
                .temp
                .filter(|t| t.until == crate::state::TempUntil::MinionPhaseEnd && m.in_play)
            {
                self.return_temporary(i, t.from);
            }
        }
    }

    /// Return `m` to last permanent controller's uncontrolled region,
    /// breaking temporary control first (ANK 20200408-2).
    pub(crate) fn banish_home(&mut self, m: MinionId) {
        if let Some(back) = self.state.minions[m.index()].temp_from() {
            self.return_temporary(m.index(), back);
        }
        let v = &self.state.minions[m.index()];
        if v.in_play {
            let owner = v.owner;
            self.banish(m, owner);
        }
    }

    /// Return `m` to owner's uncontrolled region, breaking temporary
    /// control first (removed from game if owner ousted, ANK 20181110).
    pub(crate) fn banish_to_owner(&mut self, m: MinionId) {
        if let Some(back) = self.state.minions[m.index()].temp_from() {
            self.return_temporary(m.index(), back);
        }
        let v = &self.state.minions[m.index()];
        if !v.in_play {
            return;
        }
        let owner = v.owner_seat();
        if self.state.seats[owner.index()].ousted {
            self.remove_from_game(m);
            return;
        }
        self.banish(m, owner);
        let v = &mut self.state.minions[m.index()];
        v.owner = owner;
        v.origin = None;
    }

    /// Minion `i` under temporary control goes back to `back`: removed from
    /// the game if `back` was ousted meanwhile (ANK 20181110).
    pub(crate) fn return_temporary(&mut self, i: usize, back: SeatId) {
        let m = &mut self.state.minions[i];
        m.temp = None;
        m.owner = back;
        self.state.forced_bleeds.0.retain(|&(f, _)| f.index() != i);
        self.state
            .cardless_bleeds
            .0
            .retain(|&(f, ..)| f.index() != i);
        // Removed: every card on it burned, its owner's too (rulebook
        // "Burn"; ANK 20181110 superseded).
        if self.state.seats[back.index()].ousted {
            self.remove_from_game(MinionId(i as u32));
        }
    }

    /// Pool reached 0 on the seat's own turn: ousted, and the turn passes.
    /// False when the oust waits on a Life Boon (`ousting`).
    pub(crate) fn oust_and_pass(&mut self, s: SeatId) -> bool {
        self.oust(s);
        if !self.state.seats[s.index()].ousted {
            return false;
        }
        if self.state.living() > 1 {
            self.next_turn();
        }
        true
    }

    pub(crate) fn oust(&mut self, s: SeatId) {
        self.oust_batch(&[s]);
    }

    /// Oust `seats` simultaneously (spec §6.5.4), deferring if a Life Boon
    /// can save one; does not pass the turn (caller handles active-seat
    /// oust).
    pub(crate) fn oust_batch(&mut self, seats: &[SeatId]) {
        if self.defer_oust(seats) {
            return;
        }
        self.oust_now(seats);
    }

    /// Oust `seats`: all predators score VPs, but only surviving
    /// predators gain 6 + bonus pool for their own prey (LSJ 20010612).
    pub(crate) fn oust_now(&mut self, seats: &[SeatId]) {
        // `TurnEndsOnOtherOust` seats standing at another's oust.
        let stands: Vec<CardId> = self
            .state
            .in_play_layers()
            .filter(|l| l.modifier == cards::Modifier::TurnEndsOnOtherOust)
            .map(|l| l.source)
            .filter(|&c| !seats.contains(&self.state.card_controller(c)))
            .collect();
        let preds: Vec<(SeatId, SeatId)> =
            seats.iter().map(|&s| (s, self.state.predator(s))).collect();
        let gambits: Vec<(SeatId, u32)> = preds
            .iter()
            .map(|&(s, pred)| (pred, self.gambits_of(s)))
            .collect();
        // Ousted seat yields all contests; seized cards transfer (LSJ
        // 19980811).
        for &s in seats {
            let seized: Vec<(CardId, CardId)> = (0..self.state.cards.len())
                .map(|i| CardId(i as u32))
                .filter(|&c| {
                    self.state.cards[c.index()].in_play && self.state.card_controller(c) == s
                })
                .filter_map(|c| Some((c, self.seizer_of(c)?)))
                .filter(|&(_, by)| !seats.contains(&self.state.card_controller(by)))
                .collect();
            for (c, by) in seized {
                self.seize(c, by);
            }
        }
        let oust = Cause::Effect(Source::Rule(Rule::Oust));
        for &s in seats {
            self.caused(oust, |e| e.remove_seat(s));
        }
        self.release_unmeddled();
        if !stands.is_empty() && self.state.living() > 1 {
            for c in stands {
                self.burn_card_in_play(c);
            }
            // First ousted clockwise from active's left, active last: its
            // predator now (LSJ 20050808).
            let n = self.state.seats.len();
            let active = self.state.active.index();
            let first = (1..=n)
                .map(|k| SeatId(((active + k) % n) as u8))
                .find(|s| seats.contains(s))
                .expect("an ousted seat");
            self.state.turn_cut.0 = Some(self.state.predator(first));
        }
        self.release_held(Release::MethuselahOusted);
        if let Some(army) = self.state.global(crate::cards::Modifier::GhoulArmy) {
            self.burn_card_in_play(army);
        }
        for (pred, n) in gambits {
            self.gain_half_vps(pred, 2 * n);
        }
        // One-shot oust pool bonus shared across predators in this oust (LSJ
        // 20010612, LSJ 20100116).
        let flux = self.state.next_oust_pool.0;
        if preds.iter().any(|(_, pred)| !seats.contains(pred)) {
            self.state.next_oust_pool.0 = None;
        }
        for (_, pred) in &preds {
            self.gain_half_vps(*pred, 2);
            if !seats.contains(pred) {
                self.replace_held(*pred, Release::PreyOusted, 0, None);
                let oust = Cause::Effect(Source::Rule(Rule::Oust));
                let reward = flux.map_or(6, i32::from);
                self.caused(oust, |e| e.state.gain_pool(*pred, reward));
                let extra: Vec<(CardId, i32)> = self
                    .fired_riders(Hook::PreyOusted, &HookAt::of(*pred))
                    .into_iter()
                    .flat_map(|(id, r)| r.effects.iter().map(move |e| (id, e)))
                    .map(|(id, e)| match *e {
                        cards::Effect::GainPool(n) => (id, n as i32),
                        cards::Effect::BurnSelf => (id, 0),
                        other => unreachable!("not a prey-ousted rider effect: {other:?}"),
                    })
                    .filter(|&(_, n)| n > 0)
                    .collect();
                for (id, n) in extra {
                    let glory = Cause::Effect(Source::Card(id));
                    self.caused(glory, |e| e.state.gain_pool(*pred, n));
                }
                let burned: Vec<CardId> = self
                    .fired_riders(Hook::PreyOusted, &HookAt::of(*pred))
                    .into_iter()
                    .filter(|&(_, r)| r.effects.contains(&cards::Effect::BurnSelf))
                    .map(|(id, _)| id)
                    .collect();
                for id in burned {
                    self.burn_card_in_play(id);
                }
            }
        }
        self.last_standing();
    }

    /// Predator VPs due as `s` leaves the game.
    fn gambits_of(&self, s: SeatId) -> u32 {
        self.state
            .controlled_layers(s)
            .map(|l| match l.modifier {
                cards::Modifier::PredatorVpIfOusted(n) => n as u32,
                _ => 0,
            })
            .sum()
    }

    fn last_standing(&mut self) {
        match self.state.living() {
            1 => {
                let survivor = (0..self.state.seats.len())
                    .find(|&i| !self.state.seats[i].ousted)
                    .expect("one seat must survive");
                self.gain_half_vps(SeatId(survivor as u8), 2);
                self.flow = Flow::GameOver;
            }
            // Everyone ousted at once (rules-qa 90.9): prey VPs stand, nobody
            // is last standing.
            0 => self.flow = Flow::GameOver,
            _ => {}
        }
    }

    /// `s` withdraws (rulebook "Withdrawing from the Game"): 0.5 VP (rules-qa
    /// 90.9), no predator reward or oust triggers.
    pub(crate) fn withdraw(&mut self, s: SeatId) {
        // Set before `remove_seat` so ledger distinguishes withdrew vs ousted.
        self.state.seats[s.index()].withdrew = true;
        let (pred, gambits) = (self.state.predator(s), self.gambits_of(s));
        self.gain_half_vps(pred, 2 * gambits);
        let rule = Cause::Effect(Source::Rule(Rule::Withdrawal));
        self.caused(rule, |e| e.remove_seat(s));
        self.release_unmeddled();
        self.gain_half_vps(s, 1);
        self.last_standing();
    }

    /// Shuffle ally `m` into owner's library without burning; hosted burn.
    pub(crate) fn shuffle_ally_into_library(&mut self, m: MinionId) {
        self.about_to_leave_ready(&[m]);
        let v = &mut self.state.minions[m.index()];
        v.in_play = false;
        v.clear_blood();
        v.corruption.clear();
        for ci in 0..self.state.cards.len() {
            let c = &self.state.cards[ci];
            if c.in_play && c.body == Some(m) {
                self.shuffle_into_library(CardId(ci as u32));
            } else if c.in_play && c.host == Some(m) {
                self.burn_card_in_play(CardId(ci as u32));
            }
        }
    }

    /// Rulebook "Ending the Game": remove all cards controlled by `s`.
    fn remove_seat(&mut self, s: SeatId) {
        fn remove_from_flow(flow: &mut Flow, s: SeatId) {
            match flow {
                Flow::PhaseRotation { resume, window, .. } => {
                    window.remove(s);
                    remove_from_flow(resume, s);
                }
                Flow::Abilities { window, .. } => window.remove(s),
                Flow::PlayTerms { resume, .. }
                | Flow::CostTerms { resume, .. }
                | Flow::AsPlayed { resume, .. }
                | Flow::AbilityTerms { resume, .. }
                | Flow::RiderTerms { resume, .. } => remove_from_flow(resume, s),
                _ => {}
            }
        }
        remove_from_flow(&mut self.flow, s);
        if let Some(c) = self.combat.as_mut() {
            c.ring.retain(|&o| o != s);
            c.window.remove(s);
        }
        self.lose_edge(s);
        // Foreign cards in hand return to owner.
        let st = &mut self.state;
        for k in (0..st.seats[s.index()].hand.len()).rev() {
            let copy = st.seats[s.index()].hand.copies()[k];
            let owner = st
                .foreign
                .iter()
                .find(|(c, _)| copy != crate::copies::CopyId::NONE && c.0 == copy)
                .map(|&(_, o)| o);
            if let Some(o) = owner.filter(|&o| o != s) {
                let (card, copy) = st.seats[s.index()].hand.take(k);
                st.seats[o.index()].removed.put(card, copy);
                st.foreign.retain(|(c, _)| c.0 != copy);
            }
        }
        let own_banished: Vec<CardId> = self.state.seats[s.index()]
            .uncontrolled
            .iter()
            .filter_map(|u| u.banished.as_ref())
            .flat_map(|b| b.cards.iter().copied())
            .collect();
        {
            let seat = &mut self.state.seats[s.index()];
            seat.ousted = true;
            seat.set_pool(0);
            seat.crypt.clear();
            seat.uncontrolled.clear();
            seat.library.clear();
            seat.hand.clear();
            seat.ash.clear();
        }
        // Cards attached to banished vampires follow the same oust rules
        // (controlled by `s` removed; another's on `s`'s banished burns).
        let mut banished_removed = Vec::new();
        for si in 0..self.state.seats.len() {
            for slot in &self.state.seats[si].uncontrolled {
                let Some(b) = slot.banished.as_ref() else {
                    continue;
                };
                for &c in &b.cards {
                    if self.state.card_controller(c) == s {
                        banished_removed.push(c);
                    }
                }
            }
        }
        if !banished_removed.is_empty() {
            for seat in &mut self.state.seats {
                for slot in &mut seat.uncontrolled {
                    if let Some(b) = slot.banished.as_mut() {
                        b.cards.retain(|c| !banished_removed.contains(c));
                    }
                }
            }
        }
        for id in own_banished {
            if self.state.card_controller(id) == s {
                banished_removed.push(id);
            } else {
                let c = &self.state.cards[id.index()];
                let (owner, card, copy, effect_only, removed_when_burned) = (
                    c.owner,
                    c.card,
                    *c.copy,
                    c.effect_only,
                    c.removed_when_burned,
                );
                if owner != s && !effect_only {
                    if removed_when_burned {
                        self.state.seats[owner.index()].removed.put(card, copy);
                    } else {
                        self.state.seats[owner.index()].to_ash(card, copy);
                    }
                }
                let stored = std::mem::take(&mut self.state.cards[id.index()].stored);
                let stored_owner = self.state.cards[id.index()].stored_owner.unwrap_or(owner);
                if stored_owner != s {
                    self.state.seats[stored_owner.index()].to_ash_all(stored);
                }
            }
        }
        for id in banished_removed {
            let c = &self.state.cards[id.index()];
            let (owner, card, copy, effect_only) = (c.owner, c.card, *c.copy, c.effect_only);
            if owner != s && !effect_only {
                self.state.seats[owner.index()].removed.put(card, copy);
            }
            let stored = std::mem::take(&mut self.state.cards[id.index()].stored);
            let stored_owner = self.state.cards[id.index()].stored_owner.unwrap_or(owner);
            if stored_owner != s {
                self.state.seats[stored_owner.index()].to_ash_all(stored);
            }
            self.remove_ghouls_of(id);
        }
        if let Some(r) = self.referendum.as_mut() {
            r.window.remove(s);
            if let Some(w) = r.pre_vote.as_mut() {
                w.remove(s);
            }
            if let Some(p) = r.pressure.as_mut() {
                let live = self.state.seats.iter().filter(|x| !x.ousted).count();
                if live == 0 || p.passes >= live {
                    r.pressure = None;
                } else if p.turn == s {
                    let n = self.state.seats.len();
                    p.turn = (1..=n)
                        .map(|k| SeatId(((s.index() + k) % n) as u8))
                        .find(|x| !self.state.seats[x.index()].ousted)
                        .expect("a Methuselah in the game");
                }
            }
        }
        // Controlled cards removed (not burned, spec §6.1.2, §1.10);
        // another's card on a removed minion burns (owner, 2026-09-06).
        let leaving: Vec<MinionId> = self.state.minions_of(s).collect();
        self.about_to_leave_ready(&leaving);
        for &m in &leaving {
            self.state.users_last_controller(m);
        }
        for m in &mut self.state.minions {
            if m.owner == s {
                m.in_play = false;
                m.corruption.clear();
            }
        }
        for ci in 0..self.state.cards.len() {
            let id = CardId(ci as u32);
            let c = &self.state.cards[ci];
            if c.training {
                if self.state.card_controller(id) == s {
                    let (owner, card, copy, effect_only) =
                        (c.owner, c.card, *c.copy, c.effect_only);
                    self.state.cards[ci].training = false;
                    if owner != s && !effect_only {
                        self.state.seats[owner.index()].removed.put(card, copy);
                    }
                }
                continue;
            }
            if !c.in_play {
                continue;
            }
            if self.state.card_controller(id) == s {
                let (owner, card, copy, effect_only) = (c.owner, c.card, *c.copy, c.effect_only);
                self.state.cards[ci].in_play = false;
                // A lingering effect's card is already in the ash heap.
                if owner != s && !effect_only {
                    self.state.seats[owner.index()].removed.put(card, copy);
                }
                // Another seat's stored cards burn to owner's ash heap (owner,
                // 2026-09-06; spec §6.5.2).
                let stored = std::mem::take(&mut self.state.cards[ci].stored);
                let stored_owner = self.state.cards[ci].stored_owner.unwrap_or(owner);
                if stored_owner != s {
                    self.state.seats[stored_owner.index()].to_ash_all(stored);
                }
                // Also remove ghouls controlled by other seats.
                self.remove_ghouls_of(id);
            } else if c
                .host
                .is_some_and(|h| self.state.minions[h.index()].owner == s)
                || c.on_slot.is_some_and(|(r, _)| r == s)
            {
                self.burn_card_in_play(id);
            }
        }
        // Preserve layers of cards suspended on living seats' banished
        // vampires (they keep `in_play == false` until influenced back).
        let cards = &self.state.cards;
        let seats = &self.state.seats;
        self.state.layers.retain(|l| {
            l.scope == crate::cards::Scope::Action
                || cards[l.source.index()].in_play
                || seats.iter().any(|seat| {
                    seat.uncontrolled.iter().any(|slot| {
                        slot.banished
                            .as_ref()
                            .is_some_and(|b| b.cards.contains(&l.source))
                    })
                })
        });
    }

    pub(crate) fn next_turn(&mut self) {
        // Cut-short minion phase releases its held replacements.
        if std::mem::take(&mut self.state.in_minion_phase) {
            self.release_held(Release::MinionPhaseEnd);
            self.minion_phase_controls_end();
            self.summoned_phase_end();
        }
        self.release_held(Release::EndOfTurn);
        // End-of-turn cleanup: Red List marks, turn bonuses, unlocks.
        self.state.red_list_marks.clear();
        self.state.blind_spots.clear();
        self.state.clan_block_bans.0.clear();
        self.state.blocker_clan_bans.0.clear();
        self.state.turn_peeks.0.clear();
        self.state.chosen_this_turn.clear();
        self.state.clan_bleed_this_turn.clear();
        self.state.seat_bleed_this_turn.0.clear();
        self.state.no_bleed_this_turn.0.clear();
        for i in 0..self.state.minions.len() {
            self.state.minions[i].next_action_stealth = 0;
            let unlocks = self.state.minions[i].timed.iter().any(|&(l, until, _)| {
                l == crate::cards::Lasting::UnlockAtEndOfTurn && until == Expiry::EndOfTurn
            });
            self.state.minions[i]
                .timed
                .retain(|&(_, until, _)| until != Expiry::EndOfTurn);
            if unlocks && self.state.minions[i].present() {
                self.unlock_minion(MinionId(i as u32));
            }
        }
        if self.state.turn >= self.time_limit {
            // Time limit (tournament rules 3.7): 0.5 VP per survivor.
            for i in 0..self.state.seats.len() {
                if !self.state.seats[i].ousted {
                    self.gain_half_vps(SeatId(i as u8), 1);
                }
            }
            self.flow = Flow::GameOver;
            return;
        }
        // An action cannot outlive the turn; clean up scoped state.
        let phase = match self.phase() {
            Phase::Over => Phase::Minion,
            p => p,
        };
        self.finish_next_turn(phase);
    }

    fn finish_next_turn(&mut self, phase: Phase) {
        let closed = self.referendum.is_some() || self.combat.is_some() || self.action.is_some();
        self.abort_referendum();
        self.cut_combat();
        if self.action.is_some() {
            self.flush_action_end_cards();
            if self
                .action
                .as_ref()
                .is_some_and(|a| !self.state.seats[a.seat.index()].ousted)
            {
                self.place_action_card();
            }
            self.drop_action();
            self.release_action_scope();
        }
        if self.state.living() <= 1 {
            self.flow = Flow::GameOver;
            return;
        }
        // Clear blood-hunt burn wait if referendum aborted.
        self.state.hunt_burn = None;
        self.state
            .layers
            .retain(|l| l.scope != crate::cards::Scope::Action);
        let more_ousts = self.ousting.as_ref().is_some_and(|o| o.batches.len() > 1);
        if closed && self.yield_scenes && !more_ousts {
            self.defer_scene(SceneResume::FinishNextTurn(phase));
            return;
        }
        // The turn's end noted apart from the next turn's start.
        self.checkpoint();
        let next = self
            .state
            .turn_cut
            .0
            .take()
            .unwrap_or_else(|| self.state.next_in_turn(self.state.active));
        #[cfg(feature = "snapshot")]
        if self.capture_checkpoints
            && self.interrupts.is_empty()
            && self.ousting.is_none()
            && self.burn_order.is_none()
            && self.opening.is_none()
            && self.window_draws.is_empty()
        {
            self.pending_checkpoints
                .push(crate::snapshot::TurnSnapshot {
                    turn: self.state.turn + 1,
                    decision: self.log.len() as u64,
                    next_seat: next,
                    time_limit: self.time_limit,
                    decisions: self.decisions,
                    state: self.state.clone(),
                    rng: self.rng.clone(),
                    history: self.history.clone(),
                    reveals: self.reveals.clone(),
                    profiles: self.profiles.clone(),
                });
        }
        self.start_turn(next);
    }

    /// `state.active` stays on the previous seat until the turn actually
    /// begins (a skipped turn never flips `active` while its skip is asked).
    fn start_turn(&mut self, s: SeatId) {
        let withdrawal = std::mem::take(&mut self.state.seats[s.index()].withdrawal);
        let forced = std::mem::take(&mut self.state.seats[s.index()].withdrawal_forced);
        if withdrawal != crate::state::Withdrawal::None || forced {
            self.state.active = s;
        }
        if withdrawal == crate::state::Withdrawal::Announced {
            // Lose if `ForcedWithdrawals` is active on successful withdrawal.
            let losers: Vec<SeatId> = self
                .state
                .in_play_layers()
                .filter(|l| l.modifier == cards::Modifier::ForcedWithdrawals)
                .map(|l| self.state.card_controller(l.source))
                .filter(|&c| c != s)
                .collect();
            self.withdraw(s);
            let mut losers: Vec<SeatId> = losers
                .into_iter()
                .filter(|c| !self.state.seats[c.index()].ousted)
                .collect();
            losers.sort_unstable();
            losers.dedup();
            if self.state.living() > 1 && !losers.is_empty() {
                self.oust_now(&losers);
            }
            if self.state.living() > 1 {
                self.start_turn(self.state.next_in_turn(s));
            }
            return;
        }
        // Forced withdrawal failed.
        if forced && withdrawal == crate::state::Withdrawal::Broken {
            self.oust_now(&[s]);
            if self.state.living() > 1 {
                self.start_turn(self.state.next_in_turn(s));
            }
            return;
        }
        // Turn skip is decided before unlock phase (ANK 20210110).
        if self
            .state
            .in_play_layers()
            .any(|l| matches!(l.modifier, cards::Modifier::TurnSkippable { .. }))
        {
            self.interrupts
                .push(crate::draws::Interrupt::MaySkipTurn { seat: s });
            // Previous turn's last phase stands while skip is asked.
            self.flow = Flow::Discard;
            return;
        }
        self.begin_turn(s);
    }

    pub(crate) fn begin_turn(&mut self, s: SeatId) {
        self.state.active = s;
        let short = self.state.seats[s.index()].library.is_empty()
            && self.state.hand_load(s) < self.state.hand_size(s);
        self.state.seats[s.index()].began_short = short;
        if self
            .state
            .global(cards::Modifier::ForcedWithdrawals)
            .is_some()
            && self.state.may_announce_withdrawal(s)
        {
            let seat = &mut self.state.seats[s.index()];
            seat.withdrawal = crate::state::Withdrawal::Announced;
            seat.withdrawal_forced = true;
        }
        self.state.turn += 1;
        let seat = &mut self.state.seats[s.index()];
        seat.turns_taken += 1;
        seat.previous_turn = std::mem::replace(&mut seat.this_turn, self.state.turn);
        for seat in &mut self.state.seats {
            seat.forbidden_political.clear();
        }
        self.state.turn_played.clear();
        self.state.barred_this_turn.clear();
        self.state.barred_for_minion.clear();
        self.state.turn_plays.clear();
        self.state.turn_successes.clear();
        for seat in &mut self.state.seats {
            seat.auto_pass_pending = false;
            seat.auto_pass_next = false;
            seat.sabbat_referendum_called = false;
        }
        // Until-unlock temporary control returns before unlock/contests (ANK
        // 20200629-2), as-is (LSJ 20010119).
        for i in 0..self.state.minions.len() {
            let m = &self.state.minions[i];
            match m.temp {
                Some(crate::state::TempControl {
                    from,
                    until: crate::state::TempUntil::Unlock,
                }) if m.owner == s => {
                    self.return_temporary(i, from);
                }
                // Until giver's unlock phase (LSJ 20010622).
                Some(crate::state::TempControl {
                    from,
                    until: crate::state::TempUntil::GiversUnlock,
                }) if from == s && m.in_play => {
                    self.return_temporary(i, from);
                }
                _ => {}
            }
        }
        // Until-unlock hand-size and hunt-stealth modifiers expire.
        self.state.seats[s.index()]
            .timed
            .expire(Expiry::UnlockPhase);
        for m in &mut self.state.minions {
            m.timed
                .retain(|&(_, until, seat)| (until, seat) != (Expiry::UnlockPhase, s));
        }
        self.state.seats[s.index()].training_burned = 0;
        let st = &self.state;
        let keep: Vec<_> = st
            .unlock_marks
            .iter()
            .copied()
            .filter(|&(_, _, d)| st.minions[d.index()].owner != s)
            .collect();
        self.state.unlock_marks = keep;
        self.state.phase_uses.clear();
        self.state.phase_uses_on.0.clear();
        self.state.turn_uses.clear();
        self.state.veil_superior = false;
        // "Do not replace until your next unlock phase": drawn before
        // unlocking (ANK 20200129).
        self.replace_held(s, Release::NextUnlockPhase, 0, None);
        for seat in &mut self.state.seats {
            seat.veil_left = 0;
            seat.acted_this_turn = false;
        }
        self.state.titled_left.clear();
        for m in &mut self.state.minions {
            m.bled_this_turn = false;
            m.attempted_this_turn = false;
            m.succeeded_this_turn = false;
            m.extra_bleeds = 0;
            m.referendum_passed_turn = false;
            m.political_this_turn = false;
            m.recruited_ally_this_turn = false;
            m.hired_this_turn = crate::state::Unhashed(false);
            m.equipped_this_turn.0.clear();
            m.equip_action_this_turn = crate::state::Unhashed(false);
            m.hunting_ground_fed = false;
            m.conviction_played = false;
            m.hunted = false;
            m.acted.clear();
            m.repeats.clear();
            m.recruited = false;
            m.recruits_this_turn = 0;
            m.must_hunt = false;
            if m.owner == s && m.in_play {
                m.played_since_unlock.clear();
            }
        }
        // Read start-of-turn lock state before unlocking.
        let reads = |c: u16| {
            cards::lookup(c).is_some_and(|d| {
                d.riders.iter().any(|r| {
                    r.requires
                        .contains(&cards::Requirement::CardUnlockedAtTurnStart)
                })
            })
        };
        self.state.unlocked_at_turn_start.0 = (0..self.state.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&id| {
                let c = &self.state.cards[id.index()];
                // Ally's lock tracks its own card.
                let locked = c
                    .body
                    .map_or(c.locked, |m| self.state.minions[m.index()].locked);
                c.in_play && !locked && self.state.card_controller(id) == s && reads(c.card)
            })
            .collect();
        // Same moment for printed vampire riders.
        let reads = |m: MinionId| {
            self.state.minions[m.index()]
                .crypt_card()
                .and_then(cards::vampire)
                .is_some_and(|d| {
                    d.abilities.iter().any(|a| {
                        a.requires
                            .contains(&cards::Requirement::HostUnlockedAtTurnStart)
                    })
                })
        };
        self.state.vampires_unlocked_at_turn_start.0 = self
            .state
            .minions_of(s)
            .filter(|&m| !self.state.minions[m.index()].locked && reads(m))
            .collect();
        // Read start-of-turn unlocked pool gains before unlocking.
        let gains: Vec<(MinionId, i32)> = self
            .state
            .minions_of(s)
            .map(|m| {
                let n = self.state.printed_mod(
                    m,
                    cards::Stat::PoolAtTurnStart,
                    crate::state::PrintedCtx::default(),
                );
                (m, n)
            })
            .filter(|&(_, n)| n > 0)
            .collect();
        for (m, n) in gains {
            let gain = Cause::Effect(Source::Minion(m));
            self.caused(gain, |e| e.state.gain_pool(s, n));
        }
        for i in 0..self.state.minions.len() {
            let id = MinionId(i as u32);
            let m = &self.state.minions[i];
            if m.owner != s || !m.in_play || m.out_of_play {
                continue;
            }
            // `MayBurnInsteadOfUnlock`: whether locked or not (LSJ
            // 20010814-3, LSJ 20020109); if held, `held` gates whether it
            // still fires (RTR 20070707; LSJ 20020109).
            let fata = self.state.borne(id).find_map(|l| match l.modifier {
                cards::Modifier::MayBurnInsteadOfUnlock { held } => Some((l.source, held)),
                _ => None,
            });
            if let Some((card, asked_held)) = fata.filter(|_| !self.state.is_infernal(id)) {
                let m = &self.state.minions[i];
                let held = m.skip_unlock
                    || m.in_torpor && m.no_unlock_in_torpor.0 > 0
                    || self.state.does_not_unlock(id);
                if !held || asked_held {
                    self.state.minions[i].skip_unlock = false;
                    self.interrupts
                        .push(crate::draws::Interrupt::MayBurnInsteadOfUnlock {
                            seat: s,
                            minion: id,
                            card,
                            unlock: !held,
                        });
                    continue;
                }
            }
            let m = &self.state.minions[i];
            if m.skip_unlock {
                self.state.minions[i].skip_unlock = false;
                continue;
            }
            // Torpor no-unlock (LSJ 19980831); infernal may still pay (LSJ
            // 20050114).
            if m.in_torpor && m.no_unlock_in_torpor.0 > 0 {
                continue;
            }
            if self.state.is_infernal(id) {
                continue;
            }
            if self.state.does_not_unlock(id) {
                continue;
            }
            if m.locked
                && self
                    .state
                    .bears(id, crate::cards::Modifier::HostMayStayLocked)
            {
                self.interrupts.push(crate::draws::Interrupt::MayUnlock {
                    seat: s,
                    minion: id,
                    once_each_turn: false,
                    blood: 0,
                });
                continue;
            }
            // Unlock blood toll; allies and empty vampires stay locked (LSJ
            // 20020604, LSJ 20011004).
            let toll: u8 = self
                .state
                .borne(id)
                .map(|l| match l.modifier {
                    cards::Modifier::HostBloodToUnlock(n) => n,
                    _ => 0,
                })
                .sum::<u8>()
                // Live count of same-clan vampires.
                + self
                    .state
                    .in_play_layers()
                    .map(|l| match l.modifier {
                        cards::Modifier::ClanBloodToUnlock { clan, n }
                            if self.state.minions[i].is_vampire()
                                && self.state.minions[i].clan() == Some(clan) =>
                        {
                            n
                        }
                        _ => 0,
                    })
                    .sum::<u8>();
            if toll > 0 && self.state.minions[i].locked {
                let v = &self.state.minions[i];
                if v.is_vampire() && v.blood >= toll {
                    self.state.burn_blood(id, toll);
                    self.unlock_minion(id);
                }
                continue;
            }
            // `counter_instead_of_unlock` substitutes even when already
            // unlocked (advanced rules §5.2.2).
            let substitutes = self.state.counter_instead_of_unlock(id);
            if substitutes.is_empty() {
                self.unlock_minion(id);
                continue;
            }
            for c in substitutes {
                let card = &mut self.state.cards[c.index()];
                card.counters = card.counters.saturating_sub(1);
                if card.counters == 0 {
                    self.burn_card_in_play(c);
                }
            }
        }
        for ci in 0..self.state.cards.len() {
            let id = CardId(ci as u32);
            if self.state.cards[ci].in_play
                && self.state.card_controller(id) == s
                && std::mem::take(&mut self.state.cards[ci].skip_unlock.0) == 0
                && !self.state.layers.iter().any(|l| {
                    l.source == id
                        && l.modifier == crate::cards::Modifier::CardDoesNotUnlock
                        && self.state.layer_active(l)
                })
            {
                self.state.cards[ci].locked = false;
            }
        }
        self.start_unlock_effects();
    }

    /// Skip `s`'s entire turn (LSJ 20031011, RTR 19941222), advancing to
    /// `next_in_turn`.
    pub(crate) fn skip_turn(&mut self, s: SeatId) {
        let copies: Vec<(CardId, u8)> = self
            .state
            .in_play_layers()
            .filter_map(|l| match l.modifier {
                cards::Modifier::TurnSkippable { burn_after }
                    if self.state.card_controller(l.source) == s =>
                {
                    Some((l.source, burn_after))
                }
                _ => None,
            })
            .collect();
        for (c, burn_after) in copies {
            let card = &mut self.state.cards[c.index()];
            card.counters += 1;
            if card.counters >= burn_after {
                self.burn_card_in_play(c);
            }
        }
        self.start_turn(self.state.next_in_turn(s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypt::{Sect, Title, CRYPT};
    use crate::decision::ActionKind;
    use crate::state::find_card;

    /// Untitled vampires for generic fixtures.
    fn plain(i: usize) -> u16 {
        find_card(["Abraham DuSable", "Abraham Mellon", "Abaddon"][i])
    }

    /// 3 seats. Seat 0 has two ready vampires (`MinionId(0)`, `MinionId(1)`)
    /// so `run()` always halts at seat 0's minion phase instead of eliding
    /// through to the next turn; seat 1 has one (`MinionId(2)`).
    fn bare() -> Engine {
        let mut e = Engine::bare(3);
        e.add_minion(SeatId(0), plain(0), 5, false);
        e.add_minion(SeatId(0), plain(1), 5, false);
        e.add_minion(SeatId(1), plain(2), 5, false);
        e
    }

    fn act(minion: MinionId, action: ActionKind) -> Choice {
        Choice::TakeAction {
            minion,
            action,
            target: None,
        }
    }

    fn request(e: &mut Engine) -> DecisionRequest {
        match e.run() {
            Step::Decision(req) => req,
            Step::Over(_) => panic!("game over while expecting a decision"),
        }
    }

    /// An unlock phase offering only a withdrawal (a bare seat's empty
    /// library and hand), passed on the way.
    fn withdrawal_only(req: &DecisionRequest) -> bool {
        req.window == WindowLabel::UnlockAbilities
            && req.options == [Choice::Pass, Choice::WithdrawFromGame]
    }

    fn pick(e: &mut Engine, want: Choice) {
        let mut req = request(e);
        while !req.options.contains(&want) && withdrawal_only(&req) {
            e.choose(0);
            req = request(e);
        }
        let idx = req
            .options
            .iter()
            .position(|o| *o == want)
            .unwrap_or_else(|| panic!("option {want:?} not in {:?}", req.options));
        e.choose(idx);
    }

    fn expect(e: &mut Engine, seat: SeatId, window: WindowLabel) -> DecisionRequest {
        let mut req = request(e);
        while (req.seat, req.window) != (seat, window) && withdrawal_only(&req) {
            e.choose(0);
            req = request(e);
        }
        assert_eq!((req.seat, req.window), (seat, window), "{:?}", req.options);
        req
    }

    /// Declines the block windows offering only attempts that cannot reach
    /// the stealth (offered all the same, rules-qa 73.8); how many.
    fn decline_futile(e: &mut Engine) -> usize {
        let mut n = 0;
        loop {
            let req = request(e);
            if !e.futile_blocks(&req) {
                return n;
            }
            e.choose(0);
            n += 1;
        }
    }

    // A blocked rush continued as if unblocked (Form of Mist's shape, set
    // directly: no rush vampire has Protean) reaches its resolution and
    // enters combat with its target; the unblocked combat's after-combat
    // window offers no continuation and leads to after resolution
    // (spec §3.7.5).
    #[test]
    fn a_blocked_rush_continued_as_if_unblocked_enters_combat() {
        let textless = |nth: usize| {
            (0..CRYPT.len() as u16)
                .filter(|&c| crate::cards::vampire(c).is_none() && CRYPT[c as usize].capacity >= 4)
                .nth(nth)
                .expect("textless vampire")
        };
        let mut e = Engine::bare(2);
        e.state.turn = 4;
        let theo = e.add_minion(SeatId(0), find_card("Theo Bell"), 5, false);
        e.add_minion(SeatId(0), textless(0), 4, false);
        let target = e.add_minion(SeatId(1), textless(1), 4, false);
        let blocker = e.add_minion(SeatId(1), textless(2), 4, false);
        pick(
            &mut e,
            Choice::UseAbility {
                source: crate::cards::AbilitySource::Vampire(theo),
                ability: 0,
                actor: Some(theo),
                target: crate::cards::Target::Minion(target),
            },
        );
        pick(&mut e, Choice::DeclareBlock { minion: blocker });
        e.action.as_mut().expect("action").continuation = Some((0, 0));
        let (mut continued, mut offered_after_rush) = (0, 0);
        loop {
            let req = request(&mut e);
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                break;
            }
            if req.options.contains(&Choice::ContinueAction) {
                if e.action.as_ref().expect("action").resolved {
                    offered_after_rush += 1;
                } else {
                    continued += 1;
                    let i = req
                        .options
                        .iter()
                        .position(|o| *o == Choice::ContinueAction);
                    e.choose(i.expect("continue"));
                    continue;
                }
            }
            let i = req
                .options
                .iter()
                .position(|o| matches!(o, Choice::Pass | Choice::HandStrike))
                .unwrap_or(0);
            e.choose(i);
        }
        assert_eq!((continued, offered_after_rush), (1, 0));
        // Both combats fought: the blocker's, then the target's.
        assert!(e.state.minions[blocker.index()].blood < 4);
        assert!(e.state.minions[target.index()].blood < 4);
        assert_eq!(e.last_outcome, Some(crate::actions::Outcome::Successful));
    }

    #[test]
    fn crypt_data_is_complete() {
        // The 200 V5 vampires, then the owner's legacy additions.
        assert_eq!(CRYPT.len(), 1820);
        assert_eq!(PRECONS.len(), 14);
        for (name, list) in PRECONS.iter() {
            let n: u32 = list.iter().map(|&(_, k)| k as u32).sum();
            assert_eq!(n, 12, "{name}");
        }
        let horst = &CRYPT[find_card("Horst von Brühl") as usize];
        assert_eq!(horst.title, Title::Prince("Mannheim"));
        assert_eq!(horst.sect, Some(Sect::Camarilla));
        let aline = &CRYPT[find_card("Aline Gädeke") as usize];
        assert_eq!(aline.title, Title::Baron("Mannheim"));
        assert_eq!(aline.sect, Some(Sect::Anarch));
        let hartmut = &CRYPT[find_card("Hartmut Stover") as usize];
        assert_eq!(hartmut.title, Title::Archbishop("Berlin"));
        assert_eq!(hartmut.sect, Some(Sect::Sabbat));
        let stanislava = &CRYPT[find_card("Stanislava") as usize];
        assert_eq!(stanislava.title, Title::InnerCircle("Gangrel"));
        let xaviar = &CRYPT[find_card("Xaviar") as usize];
        assert!(xaviar.adv);
        assert_eq!(xaviar.title, Title::Justicar("Gangrel"));
    }

    #[test]
    fn new_game_deals_four_crypt_cards_from_a_precon() {
        let e = Engine::new(3, 4);
        for s in &e.state.seats {
            assert_eq!(s.uncontrolled.len(), 4);
            assert_eq!(s.crypt.len(), 8);
        }
    }

    #[test]
    fn hunt_has_stealth_so_its_block_attempts_cannot_reach() {
        let mut e = bare();
        e.state.minions[0].blood = 3;
        pick(&mut e, act(MinionId(0), ActionKind::Hunt));
        // +1 stealth: the attempts are offered, none can reach it (rules-qa
        // 73.8); declined, the hunt resolves.
        assert_eq!(e.action().unwrap().stealth(&e.state), 1);
        assert!(decline_futile(&mut e) > 0);
        expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(e.state.minions[0].blood, 4);
    }

    #[test]
    fn leave_torpor_has_stealth_and_pays_at_resolution() {
        let mut e = bare();
        let t = e.add_minion(SeatId(0), find_card("Alice Chen"), 3, true);
        let poor = e.add_minion(SeatId(0), find_card("Alexa Draper"), 1, true);
        let req = request(&mut e);
        assert!(req.options.contains(&act(t, ActionKind::LeaveTorpor)));
        assert!(!req.options.contains(&act(poor, ActionKind::LeaveTorpor))); // cannot pay
        pick(&mut e, act(t, ActionKind::LeaveTorpor));
        // +1 stealth: no attempt can reach it; the cost is paid at
        // resolution.
        assert_eq!(e.action().unwrap().stealth(&e.state), 1);
        assert!(decline_futile(&mut e) > 0);
        expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        let m = &e.state.minions[t.index()];
        assert!((!m.in_torpor, m.blood, m.locked) == (true, 1, true));
    }

    #[test]
    fn mandatory_hunt_gates_the_whole_minion_phase() {
        let mut e = bare();
        e.state.minions[0].blood = 0;
        e.state.minions[1].blood = 0;
        // Two starving vampires: only their hunts, in either order, no Pass.
        let req = request(&mut e);
        assert_eq!(
            req.options,
            vec![
                act(MinionId(0), ActionKind::Hunt),
                act(MinionId(1), ActionKind::Hunt)
            ]
        );
        pick(&mut e, act(MinionId(1), ActionKind::Hunt));
        // One left: a single mandatory option is elided, not offered; the
        // futile attempts on both hunts declined (rules-qa 73.8).
        let logged = e.log.len();
        let declined = decline_futile(&mut e);
        let req = request(&mut e);
        assert_eq!(e.log.len(), logged + declined);
        assert_eq!(e.state.minions[0].blood, 1);
        assert!(e.state.minions[0].locked);
        assert!(req.options.contains(&Choice::Pass));
    }

    #[test]
    fn rescue_of_another_controllers_vampire_is_directed_at_them() {
        let mut e = bare();
        let t = e.add_minion(SeatId(2), find_card("Alice Chen"), 3, true);
        let guard = e.add_minion(SeatId(2), find_card("Alexa Draper"), 5, false);
        pick(
            &mut e,
            Choice::TakeAction {
                minion: MinionId(0),
                action: ActionKind::Rescue,
                target: Some(t),
            },
        );
        // Who pays, chosen as it is announced (rules-qa 48.8): 2/1/0 from
        // the acting vampire.
        let req = expect(&mut e, SeatId(0), WindowLabel::RescueCost);
        assert_eq!(req.options.len(), 3);
        pick(&mut e, Choice::PayRescue { from_acting: 0 });
        // Directed at seat 2 (not the prey): seat 2 alone may block.
        let req = expect(&mut e, SeatId(2), WindowLabel::ActionBlock);
        assert!(req
            .options
            .contains(&Choice::DeclareBlock { minion: guard }));
        assert!(!req.options.contains(&Choice::DeclareBlock { minion: t })); // torpor cannot block
        pick(&mut e, Choice::Pass);
        // Paid at resolution, as chosen.
        request(&mut e);
        assert!(!e.state.minions[t.index()].in_torpor);
        assert_eq!(e.state.minions[t.index()].blood, 1);
        assert_eq!(e.state.minions[0].blood, 5);
        assert!(!e.state.minions[t.index()].locked);
    }

    #[test]
    fn rescue_of_own_vampire_has_stealth_and_forced_split_elides() {
        let mut e = bare();
        let t = e.add_minion(SeatId(0), find_card("Alice Chen"), 1, true);
        e.state.minions[0].blood = 1;
        pick(
            &mut e,
            Choice::TakeAction {
                minion: MinionId(0),
                action: ActionKind::Rescue,
                target: Some(t),
            },
        );
        // Only split 1/1 is payable → elided; +1 stealth, no attempt can
        // reach it. The rescued vampire comes out ready at 0 blood, so its
        // mandatory hunt is elided too, straight away.
        let logged = e.log.len();
        request(&mut e);
        assert_eq!(e.log.len(), logged);
        assert_eq!(e.action().unwrap().stealth(&e.state), 1);
        decline_futile(&mut e);
        let logged = e.log.len();
        expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(e.log.len(), logged);
        assert_eq!(e.state.minions[0].blood, 0);
        assert!(!e.state.minions[t.index()].in_torpor);
        assert_eq!(e.state.minions[t.index()].blood, 1);
        assert!(e.state.minions[t.index()].locked);
    }

    #[test]
    fn diablerie_moves_blood_burns_victim_and_calls_the_blood_hunt() {
        let mut e = bare();
        let victim = e.add_minion(SeatId(1), find_card("Alice Chen"), 4, true);
        // Seat 1's ready vampire is a Prince: 2 votes.
        let prince = e.add_minion(SeatId(1), find_card("Horst von Brühl"), 5, false);
        e.state.minions[0].blood = 6;
        pick(
            &mut e,
            Choice::TakeAction {
                minion: MinionId(0),
                action: ActionKind::Diablerie,
                target: Some(victim),
            },
        );
        pick(&mut e, Choice::Pass); // seat 1 declines to block
                                    // Polling: seat 0 has no source (elided), seat 1 is asked.
        expect(&mut e, SeatId(1), WindowLabel::BloodHuntPolling);
        assert!(!e.state.minions[victim.index()].in_play);
        assert_eq!(e.state.minions[0].blood, 8); // 6 + 4 capped at capacity 8
        pick(
            &mut e,
            Choice::CastVotes {
                minion: prince,
                favor: true,
            },
        );
        // Full quiet rotation closes; 2 for > 0 against: diablerist burned.
        expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!e.state.minions[0].in_play);
    }

    #[test]
    fn blood_hunt_with_no_vote_source_fails_silently() {
        let mut e = bare();
        let victim = e.add_minion(SeatId(1), find_card("Alice Chen"), 0, true);
        let logged = e.log.len();
        pick(
            &mut e,
            Choice::TakeAction {
                minion: MinionId(0),
                action: ActionKind::Diablerie,
                target: Some(victim),
            },
        );
        pick(&mut e, Choice::Pass);
        expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(e.log.len(), logged + 2); // the whole referendum elided
        assert!(e.state.minions[0].in_play);
    }

    #[test]
    fn transfers_ramp_by_game_turn_not_by_seat() {
        use crate::state::Format::{Standard, TwoPlayer};
        assert_eq!(transfers_for_turn(1, Standard), 1);
        assert_eq!(transfers_for_turn(2, Standard), 2);
        assert_eq!(transfers_for_turn(3, Standard), 3);
        assert_eq!(transfers_for_turn(4, Standard), 4);
        assert_eq!(transfers_for_turn(9, Standard), 4);
        assert_eq!(transfers_for_turn(1, TwoPlayer), 3);
        assert_eq!(transfers_for_turn(2, TwoPlayer), 4);
        // Seat 1's first influence phase is game turn 2: two transfers.
        // (Empty hands keep the master and discard phases elided.)
        let mut e = Engine::new(7, 3);
        for seat in &mut e.state.seats {
            seat.library.clear();
            seat.hand.clear();
        }
        let req = expect(&mut e, SeatId(0), WindowLabel::InfluenceTransfers);
        assert!(!req.options.contains(&Choice::DrawCrypt)); // needs 4 transfers
        pick(&mut e, Choice::Transfer { slot: 0 });
        expect(&mut e, SeatId(1), WindowLabel::InfluenceTransfers);
        pick(&mut e, Choice::Transfer { slot: 0 });
        let req = expect(&mut e, SeatId(1), WindowLabel::InfluenceTransfers);
        assert!(req.options.contains(&Choice::Transfer { slot: 1 }));
        assert!(!req.options.contains(&Choice::Withdraw { slot: 0 })); // needs 2 transfers
    }

    #[test]
    fn crypt_draw_costs_four_transfers_and_one_pool() {
        let mut e = bare();
        e.state.seats[0].crypt = vec![plain(2), find_card("Alice Chen")].into();
        e.state.turn = 4;
        pick(&mut e, Choice::Pass); // end minion phase: 4 transfers
        pick(&mut e, Choice::DrawCrypt);
        assert_eq!(e.state.seats[0].pool, START_POOL - 1);
        assert_eq!(e.state.seats[0].crypt, vec![plain(2)]);
        assert_eq!(
            e.state.seats[0].uncontrolled[0].card,
            find_card("Alice Chen")
        );
        // No transfers left: only Pass remains and the phase elides away.
        expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
    }

    #[test]
    fn influence_out_is_explicit_withdraw_costs_two_and_no_self_contest() {
        let mut e = bare();
        // Seat 0 already controls Abraham DuSable (MinionId(0)): a second
        // copy cannot be moved out (no voluntary self-contest).
        e.state.seats[0].uncontrolled.push(UncontrolledSlot {
            card: plain(0),
            copy: Default::default(),
            counters: CRYPT[plain(0) as usize].capacity,
            banished: None,
        });
        let alice = find_card("Alice Chen");
        let cap = CRYPT[alice as usize].capacity;
        e.state.seats[0].uncontrolled.push(UncontrolledSlot {
            card: alice,
            copy: Default::default(),
            counters: cap,
            banished: None,
        });
        e.state.turn = 4;
        pick(&mut e, Choice::Pass); // end minion phase
        let req = expect(&mut e, SeatId(0), WindowLabel::InfluenceTransfers);
        assert!(!req.options.contains(&Choice::InfluenceOut { slot: 0 }));
        assert!(req.options.contains(&Choice::InfluenceOut { slot: 1 }));
        assert!(req.options.contains(&Choice::Withdraw { slot: 1 }));
        // Full, but more can go on (spec §5.1.1).
        assert!(req.options.contains(&Choice::Transfer { slot: 1 }));
        pick(&mut e, Choice::Withdraw { slot: 1 });
        assert_eq!(e.state.seats[0].pool, START_POOL + 1);
        let req = request(&mut e);
        assert!(!req.options.contains(&Choice::InfluenceOut { slot: 1 }));
        pick(&mut e, Choice::Transfer { slot: 1 });
        pick(&mut e, Choice::InfluenceOut { slot: 1 });
        let id = MinionId(e.state.minions.len() as u32 - 1);
        let m = &e.state.minions[id.index()];
        assert_eq!(m.name(), "Alice Chen");
        assert_eq!(
            (m.owner, m.blood, e.state.title_votes_of(id), m.in_torpor),
            (SeatId(0), cap, 2, false)
        );
        assert_eq!(e.state.seats[0].uncontrolled.len(), 1);
    }

    /// Spec §5.1.1 (owner, 2026-09-26): any amount can go on an
    /// uncontrolled vampire; the excess drains off to the bank only as it
    /// is influenced out.
    #[test]
    fn transfers_go_over_capacity_and_drain_on_influence_out() {
        let mut e = bare();
        let alice = find_card("Alice Chen");
        let cap = CRYPT[alice as usize].capacity;
        e.state.seats[0].uncontrolled.push(UncontrolledSlot {
            card: alice,
            copy: Default::default(),
            counters: cap,
            banished: None,
        });
        e.state.turn = 4;
        pick(&mut e, Choice::Pass);
        pick(&mut e, Choice::Transfer { slot: 0 });
        pick(&mut e, Choice::Transfer { slot: 0 });
        assert_eq!(e.state.seats[0].uncontrolled[0].counters, cap + 2);
        pick(&mut e, Choice::InfluenceOut { slot: 0 });
        let id = MinionId(e.state.minions.len() as u32 - 1);
        assert_eq!(e.state.minions[id.index()].blood, cap);
    }

    #[test]
    fn card_contest_pay_yield_and_return() {
        // Seat 1 brings out Abraham Mellon while seat 0 has one (MinionId(1)):
        // both go face down; seat 0 pays, seat 1 yields, seat 0's returns.
        let mut e = bare();
        e.state.seats[1].uncontrolled.push(UncontrolledSlot {
            card: plain(1),
            copy: Default::default(),
            counters: CRYPT[plain(1) as usize].capacity,
            banished: None,
        });
        e.state.turn = 4;
        pick(&mut e, Choice::Pass); // seat 0 minion phase; its influence elides
        expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
        pick(&mut e, Choice::Pass);
        pick(&mut e, Choice::InfluenceOut { slot: 0 });
        let copy = MinionId(3);
        assert!(e.state.minions[1].contested && e.state.minions[copy.index()].contested);
        // Seat 2 has nothing and elides; seat 0's unlock phase: upkeep.
        let item = Contest::Card(MinionId(1));
        let req = expect(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
        assert_eq!(
            req.options,
            vec![
                Choice::PayContest(item),
                Choice::YieldContest(item),
                Choice::WithdrawFromGame
            ]
        );
        pick(&mut e, Choice::PayContest(item));
        assert_eq!(e.state.seats[0].pool, START_POOL - 1);
        assert!(e.state.minions[1].contested);
        // Contested copies are out of play: seat 0 cannot act with it.
        let req = expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!req
            .options
            .iter()
            .any(|o| matches!(o, Choice::TakeAction { minion, .. } if *minion == MinionId(1))));
        pick(&mut e, Choice::Pass);
        // Seat 1 yields: its copy is burned.
        expect(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
        pick(&mut e, Choice::YieldContest(Contest::Card(copy)));
        assert!(!e.state.minions[copy.index()].in_play);
        expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
        pick(&mut e, Choice::Pass);
        // Seat 0's next unlock: no rival left, the copy returns for free.
        let req = expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!e.state.minions[1].contested);
        assert!(req.options.contains(&act(MinionId(1), ActionKind::Hunt)));
    }

    #[test]
    fn title_contest_prince_and_baron_of_one_city() {
        let mut e = bare();
        let horst = e.add_minion(SeatId(0), find_card("Horst von Brühl"), 4, false);
        let aline = e.add_minion(SeatId(1), find_card("Aline Gädeke"), 2, false);
        e.stage_contests(aline);
        assert!(e.state.minions[horst.index()].title_contested);
        assert_eq!(e.state.title_votes_of(horst), 0);
        assert_eq!(e.state.title_votes_of(aline), 0);
        e.state.turn = 4;
        pick(&mut e, Choice::Pass); // seat 0 minion phase
                                    // Seat 1's unlock: Aline pays 1 blood.
        expect(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
        pick(&mut e, Choice::PayContest(Contest::Title(aline)));
        assert_eq!(e.state.minions[aline.index()].blood, 1);
        expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
        pick(&mut e, Choice::Pass);
        // Seat 0's unlock: Horst pays too.
        expect(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
        pick(&mut e, Choice::PayContest(Contest::Title(horst)));
        assert_eq!(e.state.minions[horst.index()].blood, 3);
        expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, Choice::Pass);
        // Seat 1's unlock: Aline yields — titleless for the rest of the game.
        expect(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
        pick(&mut e, Choice::YieldContest(Contest::Title(aline)));
        let a = &e.state.minions[aline.index()];
        assert!(a.title_lost && !a.title_contested && a.in_play);
        expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
        pick(&mut e, Choice::Pass);
        // Seat 0's unlock: no rival left, Horst acquires the title for free.
        expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!e.state.minions[horst.index()].title_contested);
        assert_eq!(e.state.title_votes_of(horst), 2);
    }

    #[test]
    fn title_contest_torpor_and_no_blood_force_a_yield() {
        let mut e = bare();
        let horst = e.add_minion(SeatId(0), find_card("Horst von Brühl"), 0, false);
        let aline = e.add_minion(SeatId(1), find_card("Aline Gädeke"), 3, true);
        e.stage_contests(aline);
        e.state.minions[0].blood = 0; // keep Horst from being the only starving one
        e.state.turn = 4;
        // Seat 0's minion phase: mandatory hunts for the two starving
        // vampires; take Horst's first.
        pick(&mut e, act(horst, ActionKind::Hunt));
        decline_futile(&mut e);
        pick(&mut e, Choice::Pass);
        // Seat 1's unlock: Aline in torpor must yield, no choice of it.
        let req = expect(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
        assert_eq!(req.options, [Choice::Pass, Choice::WithdrawFromGame]);
        assert!(e.state.minions[aline.index()].title_lost);
        // Horst (now at 1 blood, but that is beside the point: no rival) is
        // titled again at his next unlock phase.
        expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
        pick(&mut e, Choice::Pass);
        expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(e.state.title_votes_of(horst), 2);
    }

    #[test]
    fn time_limit_awards_half_a_vp_per_survivor() {
        let mut e = bare();
        e.state.turn = TURN_LIMIT;
        e.state.seats[2].ousted = true;
        e.state.seats[0].half_vps = 2;
        pick(&mut e, Choice::Pass);
        match e.run() {
            Step::Over(v) => assert_eq!(v, vec![3, 1, 0]),
            Step::Decision(_) => panic!("expected time-out"),
        }
    }

    // A time-out's 0.5 VP counts toward the game win: 2 VP + 0.5 = 2.5,
    // a strict lead (owner, 2026-09-28); 1.5 would not be enough. The
    // limit is the engine's (`time_limit`), drawn per game in training.
    #[test]
    fn time_limit_survival_counts_toward_the_game_win() {
        let mut e = bare();
        e.time_limit = 60;
        e.state.turn = 60;
        e.state.seats[0].half_vps = 4;
        e.state.seats[1].half_vps = 2;
        pick(&mut e, Choice::Pass);
        match e.run() {
            Step::Over(v) => assert_eq!(v, vec![5, 3, 1]),
            Step::Decision(_) => panic!("expected time-out"),
        }
        assert_eq!(e.state.game_win(), Some(SeatId(0)));
    }

    // rules-qa 90.9: the game win needs 2 VP and a strict lead, ousted or
    // not; ties are draws.
    #[test]
    fn game_win_needs_two_vps_and_a_strict_lead() {
        let mut e = Engine::bare(4);
        let set = |e: &mut Engine, vps: [u32; 4]| {
            for (s, v) in e.state.seats.iter_mut().zip(vps) {
                s.half_vps = v;
            }
        };
        set(&mut e, [6, 4, 0, 0]); // 3 VP (ousted) vs 2: the 3 wins
        e.state.seats[0].ousted = true;
        assert_eq!(e.state.game_win(), Some(SeatId(0)));
        set(&mut e, [4, 4, 0, 0]); // two at 2 VP: a draw
        assert_eq!(e.state.game_win(), None);
        set(&mut e, [2, 2, 2, 2]); // all at 1 VP: a draw
        assert_eq!(e.state.game_win(), None);
        set(&mut e, [3, 2, 1, 0]); // 1.5 VP leads but is under 2
        assert_eq!(e.state.game_win(), None);
        set(&mut e, [4, 2, 0, 0]);
        assert_eq!(e.state.game_win(), Some(SeatId(0)));
    }

    #[test]
    fn a_withdrawal_breaks_as_its_minion_enters_combat() {
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(2), find_card("Alexa Draper"), 5, false);
        let b = e.add_minion(SeatId(0), find_card("Abaddon"), 5, false);
        e.state.seats[0].withdrawal = crate::state::Withdrawal::Announced;
        e.start_combat(a, b);
        assert_eq!(
            e.state.seats[0].withdrawal,
            crate::state::Withdrawal::Broken
        );
        assert_eq!(e.state.minions[b.index()].blood, 5);
    }

    /// An ally's life is not blood: lost, the withdrawal holds; a
    /// vampire's breaks it (spec §5.5.1).
    #[test]
    fn an_allys_life_lost_keeps_a_withdrawal() {
        let mut e = Engine::bare(3);
        let ally = e.add_ally(SeatId(0), crate::state::find_library("Double Deuce"));
        let v = e.add_minion(SeatId(0), find_card("Abaddon"), 5, false);
        e.state.minions[ally.index()].blood = 3;
        e.state.seats[0].withdrawal = crate::state::Withdrawal::Announced;
        e.state.lose_blood(ally, 1);
        assert_eq!(
            e.state.seats[0].withdrawal,
            crate::state::Withdrawal::Announced
        );
        e.state.lose_blood(v, 1);
        assert_eq!(
            e.state.seats[0].withdrawal,
            crate::state::Withdrawal::Broken
        );
    }

    /// A library left: no withdrawal, the turn begun short or not
    /// (rules-qa 90.9).
    #[test]
    fn no_withdrawal_with_a_library_left() {
        let mut e = Engine::bare(3);
        e.state.seats[0].began_short = true;
        assert!(e.state.may_announce_withdrawal(SeatId(0)));
        e.state.seats[0]
            .library
            .push(crate::state::find_library("Form of Mist"));
        assert!(!e.state.may_announce_withdrawal(SeatId(0)));
    }

    /// An ousted Methuselah is polled no more in a combat going on
    /// (spec §2.1.1).
    #[test]
    fn an_ousted_methuselah_is_polled_no_more() {
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), find_card("Abraham DuSable"), 4, false);
        let b = e.add_minion(SeatId(1), find_card("Abaddon"), 4, false);
        e.start_combat(a, b);
        assert_eq!(e.combat().expect("combat").ring.len(), 3);
        e.remove_seat(SeatId(2));
        let c = e.combat().expect("combat");
        assert_eq!(c.ring, vec![SeatId(0), SeatId(1)]);
        assert_eq!(c.window.current(), Some(SeatId(0)));
    }

    #[test]
    fn edge_pool_is_offered_on_unlock() {
        let mut e = bare();
        e.state.seats[0].has_edge = false;
        e.state.seats[1].has_edge = true;
        // Seat 0 passes its minion phase; the empty influence phase elides
        // and the turn passes to seat 1, whose unlock effects offer the
        // Edge's pool (spec §5.2.1: an optional unlock effect).
        pick(&mut e, Choice::Pass);
        let req = expect(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
        assert_eq!(
            req.options,
            vec![Choice::Pass, Choice::BurnEdge, Choice::WithdrawFromGame]
        );
        let pool = e.state.seats[1].pool;
        pick(&mut e, Choice::BurnEdge);
        // "If you have the Edge, you may gain 1 pool": the Edge stays,
        // the pool is gained once.
        assert_eq!(e.state.seats[1].pool, pool + 1);
        assert!(e.state.seats[1].has_edge);
        // Not offered again.
        let req = expect(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
        assert!(!req.options.contains(&Choice::BurnEdge));
    }

    #[test]
    fn rollout_clone_redacts_hidden_action_and_play_cards() {
        use crate::cards::Target;
        use crate::state::find_library;
        let lobby = find_library("Charming Lobby");
        let krc = find_library("Kine Resources Contested");
        let ash = find_library("Blood Doll");
        let held = find_library("Deflection");
        let weapon = find_library(".44 Magnum");
        let disguised = find_library("Disguised Weapon");

        // 1. Charming Lobby pre-resolution (`a.card.named`) and post-lobby
        //    unplayed (`a.card` + `a.lobby.named`), plus `a.exchange` held
        //    card and `opening.named` / `Flow::PlayTerms` `ctx.named`.
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), find_card("Arika"), 11, false);
        e.add_minion(SeatId(1), find_card("Theo Bell"), 6, false);
        e.state.seats[0].hand.push(lobby);
        e.state.seats[0].hand.push(krc);
        e.state.seats[0].hand.push(held);
        e.state.seats[0].ash.push(ash);
        let play_lobby = PlayCtx {
            named: Some((krc, 0)),
            ..PlayCtx::new(SeatId(0), lobby, 0, Some(a), Target::None, 0)
        };
        let mut act = ActionCtx {
            seat: SeatId(0),
            acting: a,
            kind: ActionKind::Political,
            card: Some(play_lobby),
            exchange: Some((ash, held)),
            ..ActionCtx::default()
        };
        e.action = Some(act.clone());
        e.opening = Some(PlayCtx {
            named: Some((weapon, 0)),
            ..PlayCtx::new(SeatId(0), disguised, 0, Some(a), Target::None, 0)
        });
        e.flow = Flow::PlayTerms {
            ctx: PlayCtx {
                named: Some((weapon, 0)),
                ..PlayCtx::new(SeatId(0), disguised, 0, Some(a), Target::None, 0)
            },
            resume: Box::new(Flow::Action),
        };

        let other = e.rollout_clone(SeatId(1), 7);
        let oa = other.action.as_ref().expect("action");
        assert_eq!(oa.card.expect("card").named, None);
        assert_eq!(oa.exchange, None);
        assert_eq!(other.opening.expect("opening").named, None);
        assert_eq!(other.play_terms().expect("flow ctx").named, None);

        // Acting seat keeps its own hidden cards.
        let own = e.rollout_clone(SeatId(0), 7);
        let sa = own.action.as_ref().expect("action");
        assert_eq!(sa.card.expect("card").named, Some((krc, 0)));
        assert_eq!(sa.exchange, Some((ash, held)));
        assert_eq!(own.opening.expect("opening").named, Some((weapon, 0)));
        assert_eq!(own.play_terms().expect("flow ctx").named, Some((weapon, 0)));

        // Post-lobby substitution before `named_played`: clear `a.card` too.
        act.lobby = Some(play_lobby);
        act.card = Some(PlayCtx::new(SeatId(0), krc, 0, Some(a), Target::None, 0));
        act.named_played = false;
        e.action = Some(act);
        let post = e.rollout_clone(SeatId(1), 7);
        let pa = post.action.as_ref().expect("action");
        assert_eq!(pa.card, None);
        assert_eq!(pa.lobby.expect("lobby").named, None);

        // Once `named_played` is true, the referendum card is public.
        e.action.as_mut().expect("action").named_played = true;
        let pub_sim = e.rollout_clone(SeatId(1), 7);
        assert_eq!(
            pub_sim
                .action
                .as_ref()
                .expect("action")
                .card
                .expect("card")
                .card,
            krc
        );
    }

    #[test]
    fn rollout_clone_redacted_charming_lobby_resolves_without_panic() {
        use crate::state::find_library;
        let lobby = find_library("Charming Lobby");
        let krc = find_library("Kine Resources Contested");
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), find_card("Arika"), 11, false);
        e.add_minion(SeatId(1), find_card("Theo Bell"), 6, false);
        e.state.seats[0].hand.push(lobby);
        e.state.seats[0].hand.push(krc);
        let req = expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        let play = req
            .options
            .iter()
            .position(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == a))
            .expect("play Charming Lobby");
        e.choose(play);
        // Only one political action card in hand: PlayTerms elides directly
        // to ActionBlock with KRC named on `a.card`.
        let _ = expect(&mut e, SeatId(1), WindowLabel::ActionBlock);
        assert_eq!(
            e.action.as_ref().expect("action").card.expect("card").named,
            Some((krc, 0))
        );
        let mut sim = e.rollout_clone(SeatId(1), 42);
        assert_eq!(
            sim.action
                .as_ref()
                .expect("action")
                .card
                .expect("card")
                .named,
            None
        );
        // Passing through unblocked resolution fizzles cleanly, never panics.
        for _ in 0..16 {
            let Step::Decision(r) = sim.run() else {
                break;
            };
            if sim.action.is_none() {
                break;
            }
            let pass = r
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            sim.choose(pass);
        }
        assert!(sim.action.is_none());

        // Redacted EquipNamed (Disguised Weapon) in Flow::AsPlayed resolves
        // without panicking when stepped from `rollout_clone`.
        let mut e2 = Engine::bare(2);
        let a2 = e2.add_minion(SeatId(0), find_card("Arika"), 11, false);
        e2.add_minion(SeatId(1), find_card("Theo Bell"), 6, false);
        let disguised = find_library("Disguised Weapon");
        let magnum = find_library(".44 Magnum");
        e2.state.seats[0].hand.push(disguised);
        e2.state.seats[0].hand.push(magnum);
        let ctx = PlayCtx {
            named: Some((magnum, 0)),
            ..PlayCtx::new(
                SeatId(0),
                disguised,
                0,
                Some(a2),
                crate::cards::Target::None,
                0,
            )
        };
        e2.flow = Flow::AsPlayed {
            stack: vec![crate::plays::PendingPlay {
                ctx,
                window: crate::window::OrderedWindow::new(vec![SeatId(1)]),
                canceled: false,
                cost_paid: true,
            }],
            resume: Box::new(Flow::MinionPhase),
        };
        let mut sim2 = e2.rollout_clone(SeatId(1), 99);
        assert_eq!(sim2.in_flight()[0].named, None);
        let Step::Decision(r) = sim2.run() else {
            panic!("as-played decision");
        };
        let pass = r.options.iter().position(|o| *o == Choice::Pass).unwrap();
        sim2.choose(pass);
        let _ = sim2.run();
        assert!(sim2.in_flight().is_empty());
    }
}
