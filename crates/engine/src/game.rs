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

/// A mandatory unlock-phase effect the active Methuselah has yet to
/// settle, in the order they choose (rules-qa 6.1, 7.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    /// A card in play's "during their unlock phase" rider.
    Rider(CardId),
    /// A vampire's printed one ("if Aemilius is ready during your unlock
    /// phase", Gnaeus Aemilius Augustinus).
    Printed(crate::ids::MinionId),
    /// Contest upkeep: pay or yield.
    Contest(Contest),
}

/// A standing replacement of a minion's burn (`Engine::burn_replacements`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurnReplacement {
    /// The burning minion's own (Byzar).
    Own,
    /// The Book of Going Forth by Night stealing an ally.
    Book(CardId),
    /// Charigger, The Axe removing a minion of its controller's prey.
    Remover(CardId),
    /// The Name Forgotten removing its vampire and every other of its name.
    Forgotten(CardId),
}

impl BurnReplacement {
    /// Its option for `minion`'s burn.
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
    /// Master phase: an offer window for the active seat's master phase
    /// actions (rulebook "Master Phase").
    MasterPhase,
    /// Numeric terms of a play, chosen as it is announced (rules-qa 3.5).
    PlayTerms {
        ctx: PlayCtx,
        resume: Box<Flow>,
    },
    /// The cost reductions announced with a card (The Line, The Shard,
    /// Ravnos Carnival, Ravnos Cache): the sources picked one at a time,
    /// a counter source's number next (`pending`).
    CostTerms {
        ctx: PlayCtx,
        resume: Box<Flow>,
        pending: Option<crate::state::CardId>,
        /// What follows the reductions.
        then: crate::plays::CostThen,
    },
    /// As-played windows of pending plays, innermost last; `resume` is the
    /// flow to return to once the stack empties.
    AsPlayed {
        stack: Vec<PendingPlay>,
        resume: Box<Flow>,
    },
    /// Terms of an in-play ability being used (the master cards Tension in
    /// the Ranks' burn discards), chosen one at a time; then the ability
    /// resolves and `resume` goes on.
    AbilityTerms {
        source: crate::cards::AbilitySource,
        ability: u8,
        /// The target chosen with the use (Alicia Cortez).
        target: crate::cards::Target,
        /// The seat that chose to use it.
        seat: SeatId,
        /// The minion using it, if any (Alamut's vampire).
        user: Option<MinionId>,
        picked: Vec<u8>,
        /// The ash heap picked from, its card next
        /// (`Terms::RemoveFromAnyAsh`).
        heap: Option<SeatId>,
        resume: Box<Flow>,
    },
    /// The impulse rotation closing one of the active Methuselah's phases
    /// (rules-qa 7.9): `resume` is the phase it returns to, or ends.
    PhaseRotation {
        resume: Box<Flow>,
        window: OrderedWindow,
    },
    /// A mandatory rider resolving with choices (Smiling Jack): `left`
    /// units still to pay by the active Methuselah, then `resume`.
    RiderTerms {
        card: CardId,
        left: u8,
        resume: Box<Flow>,
    },
    /// In-play abilities usable during any Methuselah's unlock phase.
    Abilities {
        window: OrderedWindow,
        /// Mandatory unlock-phase effects the active seat has yet to settle.
        pending: Vec<Pending>,
        /// The Edge's pool was gained this phase (once: the Edge stays).
        edge_taken: bool,
    },
    /// Minion phase: offer actions for the active seat's ready minions.
    MinionPhase,
    /// Another Methuselah's vampire acts in the active one's minion phase
    /// (Enkil Cog, rules-qa 49.6): `seat` picks `minion`'s action or passes.
    CogAction {
        seat: SeatId,
        minion: MinionId,
    },
    /// An equip action from another minion being announced: the
    /// equipment `minion` takes from `giver`, picked one at a time.
    ActionTerms {
        minion: MinionId,
        giver: MinionId,
        picked: Vec<CardId>,
    },
    /// A successful action's library search (Magic of the Smith): the
    /// equipment `minion` equips with, chosen at resolution (spec §1.14.1).
    LibrarySearch {
        minion: MinionId,
        /// Filters an equipment found must match (Dark Web Procurer).
        equip: &'static [crate::cards::CardFilter],
        /// A card of this kind moved to hand (Sakhar), not equipped, and
        /// whether it is revealed to all (the card says so).
        to_hand: Option<(crate::cards::CardFilter, bool)>,
        /// Equipped at no cost (Lambach).
        free: bool,
        /// A master archetype put on `minion` (Guide and Mentor).
        archetype: bool,
        /// The hand searched too, an equipment from it offered as
        /// `EmployFromHand` (Moise Kasavubu).
        hand: bool,
        /// A card of these put in play, paid (Bindusara); empty otherwise.
        in_play: &'static [crate::cards::CardFilter],
    },
    /// The cards an exchange action names as it is announced (Lenelle):
    /// the ash card, then the hand card.
    Exchange {
        ash: Option<u16>,
    },
    /// An action is under way (`Engine::action`).
    Action,
    /// A combat is under way inside the action (`Engine::combat`).
    Combat,
    /// A blocked leave-torpor: the blocking vampire may diablerise the
    /// acting vampire (rulebook "Leave Torpor").
    TorporBlock,
    /// Rescue resolved unblocked: split the 2-blood cost (paid at resolution).
    RescueCost,
    /// A referendum is under way (`Engine::referendum`): the blood hunt
    /// after a diablerie, or a political action's (inside the action).
    Referendum,
    Influence {
        left: u8,
    },
    /// Discard phase: an offer window for the discard phase action.
    Discard,
    GameOver,
}

impl Flow {
    /// The flow a terms window or a phase's rotation resumes: the phase
    /// under way.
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
    /// The action under way, if any (`Flow::Action` and its sub-windows).
    pub(crate) action: Option<ActionCtx>,
    /// The combat under way inside the action, if any (`Flow::Combat`).
    pub(crate) combat: Option<CombatCtx>,
    /// The referendum under way, if any (`Flow::Referendum`).
    pub(crate) referendum: Option<ReferendumCtx>,
    /// Set when a play's resolution ousted its player: the as-played stack
    /// must not resume the ousted seat's phase.
    pub(crate) ousted_during_play: bool,
    /// A play resolving in another card's as-played window: its
    /// replacement (`replace`) and extra draws (`offer_extra_draw`) wait
    /// for that window to close. Set only while `as_played_advance`
    /// resolves it: a window card's replacement made later, by an
    /// interrupt, would not wait, nor one of a card canceled as it is
    /// played into the window (`open_as_played`: Andrew Stuart's reveal);
    /// no wake or cancel in the pool reaches either.
    pub(crate) in_as_played: bool,
    /// The extra draws `offer_extra_draw` held in an as-played window:
    /// (seat, source, a replacement's, group), offered as it closes.
    pub(crate) window_draws: Vec<(SeatId, crate::draws::DrawSource, bool, u32)>,
    /// The Methuselahs whose minions an action card's effects burn as it
    /// resolves, its context out of `action` meanwhile: folded into the
    /// action's `burned_owners` (Smash and Grab [ani] for Predator's
    /// Transformation [ABO] and the Trophies; ANK 20220507), with the
    /// titles of the vampires burned (Monty Coven).
    pub(crate) card_burns: Option<Vec<(SeatId, crate::crypt::Title, Option<u8>)>>,
    /// The card entering play now contests nothing (Horrid Reality's
    /// weapon; `enter_library_contest`).
    pub(crate) uncontested_entry: bool,
    /// A play being opened, before its as-played window: in flight for the
    /// copy census, a play canceled as it is announced (Andrew Stuart, Two
    /// Wrongs) included.
    pub(crate) opening: Option<crate::cards::PlayCtx>,
    /// Choices about cards drawn, moved or stored, served in order before
    /// any other decision (`draws`).
    pub(crate) interrupts: Vec<Interrupt>,
    /// Methuselahs about to be ousted while someone may save them with a
    /// Life Boon (`ousting`): the oust waits on that decision.
    pub(crate) ousting: Option<crate::ousting::Ousting>,
    /// Pool burns waiting on the order the acting Methuselah sets
    /// (`Interrupt::BurnOrder`).
    pub(crate) burn_order: Option<crate::ousting::BurnOrder>,
    /// An event losing several minions is under way
    /// (`Engine::lost_together`): its pool burns wait for its end.
    pub(crate) burns_collected: bool,
    /// Baltimore Purge's vampires chosen so far (`Interrupt::PurgePick`),
    /// sent to torpor together once every pick is made.
    pub(crate) purge_picks: Vec<MinionId>,
    /// Game of Malkav's secret picks so far, revealed together
    /// (`Interrupt::SecretNumber`): outside the state, so no view shows
    /// them.
    pub(crate) secret_numbers: Vec<(SeatId, u8)>,
    /// Malkavian Prank's guesses: the Methuselah guessed and the number
    /// (`Interrupt::GuessNumber`).
    pub(crate) guesses: Vec<(SeatId, u8)>,
    /// How the most recent action ended (tests).
    pub last_outcome: Option<crate::actions::Outcome>,
    /// What happened, in order, for a narrator (`notes::Note`): `None`,
    /// the default, keeps nothing; the taker drains it (`take_notes`).
    pub notes: Option<Vec<crate::notes::Note>>,
    /// Closed combat summaries when enabled (`Some(Vec::new())`), outside
    /// `GameState` so state hashes stay unchanged.
    pub combat_outcomes: Option<Vec<crate::combat::CombatOutcome>>,
    /// The last table noted (`notes::Ledger`).
    pub(crate) noted: Option<Box<crate::notes::Ledger>>,
    /// What the table's changes are noted as made by (`caused`).
    pub(crate) cause: Option<crate::notes::Cause>,
    /// The interrupts queued under a cause, with it (`notes`).
    pub(crate) interrupt_causes: Vec<(Interrupt, Option<crate::notes::Cause>)>,
    /// Each block attempt failed short of the stealth, its blocker's
    /// decline (rules-qa 82.1): the seats an engine before it asked again
    /// (`Reasked`), for a record reader. `None`, the default, keeps
    /// nothing.
    pub short_declines: Option<Vec<Vec<Reasked>>>,
    /// Each window `run` elided at a lone Pass, its seat and window, for a
    /// record reader: an engine offering that seat more there asked it (a
    /// second Wall of Filth before rules-qa 99.1). `None`, the default,
    /// keeps nothing.
    pub elided_passes: Option<Vec<(SeatId, WindowLabel)>>,
    /// A pair's strikes note waiting for the strike a first strike held
    /// back (`CombatCtx::held_strike`): one note a pair.
    pub(crate) held_note: Option<crate::combat::CombatNote>,
    /// Where `held_note` goes among the notes (`insert_note`).
    pub(crate) held_at: Option<(usize, u64)>,
    /// How many times the notes were drained (`take_notes`).
    pub(crate) notes_drained: u64,
    /// Per-(seat, zone) keyed ChaCha8 sub-streams (or legacy SplitMix64 for
    /// pre-2.42 records).
    pub(crate) rng: GameRng,
    /// The last [`HISTORY`] public choices, oldest first (observations'
    /// memory, `zvtes_env::obs::Version::V2`).
    pub history: std::collections::VecDeque<Event>,
    /// The last [`REVEALS`] cards revealed to all, oldest first, each with
    /// the game turn it was revealed on (observations' memory,
    /// `zvtes_env::obs::Version::V4`): kept whether or not `notes` are.
    pub reveals: std::collections::VecDeque<(u32, Reveal)>,
    /// Each seat's public play over the whole game, counted (`profile`,
    /// the observations' seats' context).
    pub profiles: Vec<crate::profile::Profile>,
    #[cfg(feature = "snapshot")]
    pub(crate) capture_checkpoints: bool,
    #[cfg(feature = "snapshot")]
    pub(crate) pending_checkpoints: Vec<crate::snapshot::TurnSnapshot>,
}

/// How many public choices [`Engine::history`] keeps.
pub const HISTORY: usize = 32;

/// How many reveals [`Engine::reveals`] keeps.
pub const REVEALS: usize = 8;

/// A public choice: who made it, on which game turn, and the card a hand
/// index named (`Play`, `Discard`, `BurnForVote`: the index is dead once
/// the card has left the hand).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Event {
    pub seat: SeatId,
    pub turn: u32,
    pub choice: Choice,
    pub card: Option<u16>,
}

/// Whether every seat sees `c` made, and all it names (plays, actions,
/// blocks, strikes, votes, targets, discards). Never a search, a draw, a
/// hidden zone, nor a Pass (the most frequent choice, it says little).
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

/// Cards of `seat`'s looked at by another (SchreckNET, Vaticination): as
/// they stood (LIBRARY indices, CRYPT ones from a crypt), for the viewer
/// alone; a hand's look ends with the action (`GameState::peeks`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub viewer: SeatId,
    pub seat: SeatId,
    pub cards: Vec<u16>,
    pub zone: LookedZone,
}

/// Where a `Look`'s cards are: the hand, or the top of a library (Anna
/// "Dictatrix11" Suljic, Patterns in the Chaos) or of a crypt (Sabbat
/// Inquisitor), top first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookedZone {
    Hand,
    Library,
    Crypt,
    /// A card of an uncontrolled region (Harrod): a crypt card, else a
    /// banished created vampire's own library card.
    Uncontrolled {
        crypt: bool,
    },
}

/// A seat an engine before rules-qa 82.1 asked again after a block attempt
/// failed short of the stealth, as it reopened the block window at the
/// acting Methuselah (`Engine::short_declines`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reasked {
    pub seat: SeatId,
    /// Offered only attempts that cannot reach the stealth: not asked
    /// before rules-qa 73.8 either.
    pub futile: bool,
}

/// A play finished, for a narrator: resolved (its mode's effects; an
/// action card's end is its action's), or canceled (spec §1.8.3: still
/// played, to the ash heap).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayNote {
    pub seat: SeatId,
    pub card: u16,
    pub copy: crate::copies::CopyId,
    pub mode: u8,
    pub actor: Option<crate::ids::MinionId>,
    pub target: crate::cards::Target,
    pub canceled: bool,
    /// Its effects not applied (canceled, its payer burned paying).
    pub no_effect: bool,
    /// The combat's range as it resolves, before its effects: a maneuver
    /// moves away from it (noted now, the combat perhaps over before the
    /// narrator reads it).
    pub range: Option<crate::combat::Range>,
}

impl Engine {
    /// Ananasi Vampirephile: its "once each turn" play as a vampire spent
    /// once the play resolved, its Raven Spy met by the same use (LSJ
    /// 20080205-2), or as it is canceled.
    pub(crate) fn spend_turn_grant(&mut self, ctx: &crate::cards::PlayCtx) {
        if let Some(m) = ctx.actor {
            if crate::cards::plays_card_as_vampire(&self.state, m, ctx.card, ctx.mode as usize)
                .is_some_and(|g| g.once_per_turn)
            {
                self.state.minions[m.index()].as_vampire_turn.0 = Some(self.state.turn);
            }
        }
    }

    /// A play finished, noted for a narrator.
    pub(crate) fn note_play(
        &mut self,
        ctx: &crate::cards::PlayCtx,
        canceled: bool,
        no_effect: bool,
    ) {
        // Ghouled: its "once each combat" play as a vampire, spent; Shadow
        // Court Satyr's use too.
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

    /// `seat`'s crypt or library top card revealed to all.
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

    /// `viewer` sees `seat`'s hand until the action ends
    /// (`hand_visible_to`), the look noted for a narrator.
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

    /// `viewer` sees `seat`'s hand until the turn ends (`turn_peeks`), the
    /// look noted as `peek`'s.
    pub(crate) fn peek_this_turn(&mut self, viewer: SeatId, seat: SeatId) {
        if !self.state.turn_peeks.0.contains(&(viewer, seat)) {
            self.state.turn_peeks.0.push((viewer, seat));
        }
        self.peek(viewer, seat);
    }

    /// `viewer` looks at the top `n` cards of `seat`'s library (its own, or
    /// the active Methuselah's: Weirding Stone), noted for a narrator to
    /// tell it alone.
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

    /// A card of `seat`'s crypt or library revealed to all: kept in
    /// `reveals`, noted for a narrator.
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
            secret_numbers: Vec::new(),
            guesses: Vec::new(),
            rng,
            last_outcome: None,
            notes: None,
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
            secret_numbers: Vec::new(),
            guesses: Vec::new(),
            rng: snap.rng,
            last_outcome: None,
            notes: None,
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

    /// Test fixture: put the vampire (or imbued) `card`, a CRYPT index, into play for
    /// `owner`, ready and unlocked (or in torpor), with `blood`. Contests
    /// are *not* entered — use [`Engine::stage_contests`] to stage one.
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
        let m = self.recruit_ally(owner, card, crate::copies::CopyId::NONE, mode, 0);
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
    /// (master phase actions granted per rules-qa 3.3).
    pub fn at_master_phase(&mut self) {
        self.start_master_phase();
    }

    /// Unlock `m`: a disease counter's blood burned as it unlocks, told as
    /// the disease's whatever unlocks it (Vampiric Disease).
    pub(crate) fn unlock_minion(&mut self, m: MinionId) {
        let v = &self.state.minions[m.index()];
        if v.locked && v.disease {
            let disease = Cause::Effect(Source::Rule(Rule::Disease));
            self.caused(disease, |e| e.state.unlock(m));
        } else {
            self.state.unlock(m);
        }
    }

    /// Conniver: a Methuselah's prey lost pool on a turn neither's — its
    /// player may lock it for 1 blood on its vampire.
    fn settle_pool_losses(&mut self) {
        // A loss whose oust waits on a Life Boon settles once the oust
        // does: saved, still the prey; ousted, no longer (rules-qa 106.18).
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

    /// Pathos counters in `s`'s unlock phase, their card's controller's or
    /// its `pathos_seat`: 1 burned, the card removed from the game with none
    /// left (Ambrosius's retainers, after he left play too: rules-qa 74.2,
    /// rules-digest D33; Grasp the Ghostly's player's, 127.104).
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

    /// The Realm of the Black Sun: the active Methuselah gained pool in
    /// their master phase — once a phase (rules-digest D7), each predator's
    /// copy offered its gain.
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

    /// Count Jocalo: once a discard phase action is done (the phase's
    /// rotation back, its replacement drawn), his ready controller looks at
    /// the hand of the predator or prey who used it.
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

    /// "If you control 4 or more True Brujah, burn Al-Muntathir": a printed
    /// burn read live as each step settles (`Stat::BurnsWhile`; Infernal
    /// Servitor's timing, rules-qa 70.19); a contested vampire gives nothing.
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
        // Grotesque: removed once its controller no longer controls its
        // location (gone, contested or taken).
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

    /// High Museum of Art, Atlanta: control of the card gained or lost
    /// since last seen, read live — burned, removed, stolen, moved, or
    /// contested (no one controls it then); its entry gain is its play's.
    /// Its ousted controller pays nothing.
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

    /// The burns bound to a condition, read live: a card whose host's attempt
    /// to block a vampire failed (No Secrets From the Magaji); The Becoming's
    /// vampire holding no Discipline card once its picks are over; a card whose
    /// host unlocked (Anima Gathering); one bound to its chosen minion or
    /// uncontrolled vampire (Tomb of Rameses III), a Seraph or a Gehenna card;
    /// one burning "if this vampire changes sect" whose host is no longer of
    /// the sect it made it, an override landing too (Field Training, The Red
    /// Question; LSJ 20100811); one whose host is no longer infernal
    /// (Maleficia), or is (True Faith); a card a Martinelli's Ring on its host
    /// shuns; a haven on Lynn Thompson; the vampire under an Infernal Familiar
    /// with more counters than its capacity; a card with as many counters as
    /// the Methuselahs in the game (Strained Vitae Supply); a mortal under
    /// Mercy for Seth; Glass Walker Pact; a location with vandal counters
    /// reaching its cost while a Dominique G2 is in play. Read with them: The
    /// Treatment's damage on its prince's unlock, Betrayer's `against`
    /// following its chosen.
    fn settle_bound_burns(&mut self) {
        for c in self.failed_block_burns() {
            self.burn_card_in_play(c);
        }
        let unlocked = std::mem::take(&mut self.state.unlocked_now.0);
        // The Treatment: each unlock of its prince, read as one now (LSJ
        // 19980209); nothing on an empty torpid one (TOM 19960423).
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
        // Betrayer: against its chosen's controller, none while contested
        // (RTR 19941109).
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
        // The Becoming: once its picks are over.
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
                // Infernal Familiar: its counters above its vampire's
                // capacity, read live (a capacity lowered later too).
                cards::Modifier::HostBurnedOverCounters if st.layer_active(l) => {
                    let c = &st.cards[l.source.index()];
                    c.host.filter(|&h| {
                        st.minions[h.index()].present()
                            && st.capacity_of(h).is_some_and(|cap| c.counters > cap)
                    })
                }
                // Mercy for Seth: "If the attached minion is a mortal, they
                // are burned", read live.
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
                // Glass Walker Pact: an ally of the subtype, another
                // Methuselah's (rules-qa 124.4).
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
        // Martinelli's Ring: the shunned cards on its bearer burn, those
        // there as it arrives and those arriving later.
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
        // Lynn Thompson: "any haven that she would receive is burned".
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
        // Dominique G2: her text, while she is in play (in torpor too); the
        // cost read now, at least 1 (LSJ 20001118).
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
                // Her controller's card burning it: a Guardian Ghoul saving it
                // leaves it at its cost, offered again (rules-qa 128.43).
                let by = st.minions[d.index()].owner;
                let cause = crate::notes::Cause::Effect(crate::notes::Source::Minion(d));
                for c in vandalized {
                    self.caused(cause, |e| e.burn_location_by(c, by));
                }
            }
        }
    }

    /// Familial Bond: its Laibon's block failed: the acting Methuselah may
    /// make the action fail, asked once.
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

    /// A card burning by its host's holdings (more such cards than its
    /// capacity: Orun, Aye; Mundane, Transcendent Laibon) or its host's
    /// controller's pool (Lesser Boon): one at a time, the rest read again
    /// after each burn; of two kinds, the host's controller picks which
    /// (rules-qa 109.2).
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

    /// The cards `h` holds over its capacity (Orun, Aye), the newest of
    /// each kind (copies are alike); none under capacity or out of the sect.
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

    /// `m` becomes Anarch (the Become Anarch action, Anarch Convert, Gilbert
    /// Duane, Twilight Camp): an Anarch already stays one, nothing arrives.
    pub(crate) fn make_anarch(&mut self, m: MinionId) {
        let was = self.state.sect_of(m) == Some(crate::crypt::Sect::Anarch);
        self.state.minions[m.index()].sect_override = Some(crate::crypt::Sect::Anarch);
        if !was {
            let seat = self.state.minions[m.index()].owner;
            self.anarch_arrives(seat);
        }
    }

    /// An Anarch came into play under `seat`'s control or became one: the
    /// cards counting it (Hackerspace).
    pub(crate) fn anarch_arrives(&mut self, seat: SeatId) {
        let hook = Hook::OwnAnarchArrives;
        for (id, r) in self.fired_riders(hook, &HookAt::of(seat)) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, hook);
            }
        }
    }

    /// Test fixture: enter the card and title contests `m` would have
    /// entered on coming into play.
    pub fn stage_contests(&mut self, m: MinionId) {
        self.enter_card_contest(m);
        self.enter_title_contest(m);
    }

    /// The card a `Choice::Play` index names: the hand, then the cards on
    /// the seat's Fleshforge Chambers.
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
        // Topaz's equipment, waiting on her swap.
        out.extend(self.interrupts.iter().filter_map(|i| match i {
            Interrupt::SwapEquipFromPrey { play, .. } => Some(play),
            _ => None,
        }));
        out
    }

    /// The action under way, if any (read-only).
    pub fn action(&self) -> Option<&ActionCtx> {
        self.action.as_ref()
    }

    /// The play whose terms are being chosen, if any (read-only): what a
    /// client names the choice for (Toreador Grand Ball's second Toreador).
    pub fn play_terms(&self) -> Option<&PlayCtx> {
        match &self.flow {
            Flow::PlayTerms { ctx, .. } => Some(ctx),
            _ => None,
        }
    }

    /// The cost reductions being announced with a play, if any.
    pub fn cost_terms(&self) -> Option<&PlayCtx> {
        match &self.flow {
            Flow::CostTerms { ctx, .. } => Some(ctx),
            _ => None,
        }
    }

    /// The cost reduction whose counters are being counted with a play
    /// (Ravnos Carnival, Ravnos Cache, Hackerspace), if any.
    pub fn cost_terms_source(&self) -> Option<CardId> {
        match &self.flow {
            Flow::CostTerms { pending, .. } => *pending,
            _ => None,
        }
    }

    /// The in-play ability whose terms are being chosen, if any: its
    /// source, its definition and the target chosen with the use.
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

    /// The ash heap an in-play ability's terms picked, its card named next
    /// (`Terms::RemoveFromAnyAsh`, Luna Giovanni), if any.
    pub fn ability_terms_heap(&self) -> Option<SeatId> {
        match &self.flow {
            Flow::AbilityTerms { heap, .. } => *heap,
            _ => None,
        }
    }

    /// The rider being paid (Smiling Jack), if any: the card, the units
    /// left.
    pub fn rider_terms(&self) -> Option<(CardId, u8)> {
        match &self.flow {
            Flow::RiderTerms { card, left, .. } => Some((*card, *left)),
            _ => None,
        }
    }

    /// The choice an effect asks as it resolves, if one is pending: it
    /// comes before anything else the engine asks, but an oust
    /// (`asking_queued`): none while it waits behind one.
    pub fn interrupt(&self) -> Option<Interrupt> {
        self.interrupts
            .first()
            .copied()
            .filter(|_| self.asking_queued())
    }

    /// Are the queued choices (interrupts, a control change, a hunt burn,
    /// a discard down) asked and settled now? Not while an oust is
    /// pending: between a pool reaching 0 and its oust nothing is asked
    /// but the Boon and its play (ANK 20220210).
    pub(crate) fn asking_queued(&self) -> bool {
        self.ousting.is_none()
            || self.ousting.as_ref().is_some_and(|o| o.playing)
                && matches!(
                    self.interrupts.first(),
                    Some(crate::draws::Interrupt::BoonAuction { .. })
                )
    }

    /// The referendum under way, if any (read-only).
    pub fn referendum(&self) -> Option<&ReferendumCtx> {
        self.referendum.as_ref()
    }

    /// The current pair's strikes note while a first strike holds the
    /// opposing strike back (between the two resolutions).
    pub fn waiting_strikes(&self) -> Option<&crate::combat::CombatNote> {
        self.held_note.as_ref()
    }

    /// The combat under way, if any (read-only).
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
        loop {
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
            if self.asking_queued() {
                self.settle_interrupts();
            }
            if self.interrupts.is_empty() && self.asking_queued() {
                self.settle_answers();
                self.settle_commands();
            }
            self.settle_ousting();
            self.settle_acting_ousted();
            self.settle_combat_diablerie();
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
            if matches!(self.flow, Flow::GameOver) {
                // An action and a combat the game's end cut short end with
                // it (rules-qa 45.4), the action's card placed as it would
                // have been.
                self.cut_combat();
                self.abort_referendum();
                self.place_action_card();
                self.drop_action();
                // Gambit Accepted: its victory points to its standing player.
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
                return Step::Over(self.state.seats.iter().map(|s| s.half_vps).collect());
            }
            self.note_blood_gains();
            let mut next = self.request();
            if let Some(req) = next.as_ref().filter(|r| r.options.len() > 1) {
                if self.settle_gain_window(req.window) {
                    next = self.request();
                }
            }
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
                        return Step::Decision(req);
                    }
                }
            }
        }
    }

    /// Notes the blood gained since the last look (Slake the Thirst: "only
    /// usable after this Blood Brother gains blood"), and taken (The Oath).
    fn note_blood_gains(&mut self) {
        let st = &mut self.state;
        for (m, n) in std::mem::take(&mut st.gains_pending) {
            st.blood_gains.push((m, n, None));
        }
        for (t, f) in std::mem::take(&mut st.taken_pending.0) {
            st.blood_taken.0.push((t, f, None));
        }
    }

    /// A gain, or blood taken (The Oath), stays usable while the real
    /// decisions stay in the window of the first one after it (rules-qa
    /// 68.2); whether the record changed.
    fn settle_gain_window(&mut self, window: WindowLabel) -> bool {
        // A play's own terms and as-played window, an effect's choices as
        // it resolves (Redistribution's moves), are the same moment.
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

    /// Answer the pending decision request by option index.
    pub fn choose(&mut self, idx: usize) {
        let req = self.request().expect("no pending decision");
        assert!(idx < req.options.len(), "option index out of range");
        self.log.push(idx);
        self.decisions += 1;
        let choice = req.options[idx];
        self.record(&req, &choice);
        self.settle_ash_play(&req, &choice);
        self.apply(&choice);
    }

    /// Spiritual Guidance's (or Reality Mirror's) play from the ash heap is
    /// its player's next decision, forced (`Engine::ash_play_due`, rules-qa
    /// 67.4): a decision other than it (the play no longer possible) lets it
    /// lapse.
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

    /// A hand size risen draws at once, in an action or a combat too (spec
    /// §6.8.1): by the rise alone, a hand short of its size then may be
    /// short of a card in flight, not drawn for early. A combat left for
    /// another in one step calls it itself: to this read, the size lowered
    /// again never rose (Raptor [ANI]; LSJ 20030530). True when the draw was
    /// queued as a draw choice.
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

    /// The pending decision, an option listed twice offered once: one
    /// card or ability reachable from two of its windows at once (Helena,
    /// during a block attempt) is one choice.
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
        if let Some(req) = self.ousting_request() {
            return Some(req);
        }
        let queued = self.asking_queued();
        // Draws first: a hand is discarded down once its draws are done
        // (Heart of Nizchetus: "without discarding"); any other choice
        // pending waits for the discard, at once (rulebook "Drawing Cards":
        // Flurry of Action's draw before Curse of Nitocris's pick).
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
            Flow::PhaseRotation { resume, window } => self.phase_rotation_request(resume, window),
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
            Flow::GameOver => None,
        }
    }

    /// Deterministic transitions for states with no decision to offer.
    fn advance(&mut self) {
        let flow = std::mem::replace(&mut self.flow, Flow::GameOver);
        match flow {
            Flow::AsPlayed { stack, resume } => self.as_played_advance(stack, resume),
            Flow::PhaseRotation { resume, .. } => self.close_phase(*resume),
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
    fn discards_first(&self) -> bool {
        // Goblinism [MYT]'s haven goes on the vampire "instead" of the
        // hand: chosen before the discard; Scrounging's "discard
        // afterward".
        if matches!(
            self.interrupts.first(),
            Some(
                crate::draws::Interrupt::PutFoundOn { .. }
                    | crate::draws::Interrupt::LookedToHand { .. }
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
            // Pandora's Whisper [MYT]: once down, its discards may go on top.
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
            // The Cog's action let go: the Cog stays locked, the active
            // Methuselah's phase goes on (LSJ 20081213-1).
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
            // An action card or a granted action canceled as it is played
            // leaves the Cog's action to take again (LSJ 20081213-1).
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
                // The equipment taken is announced with the action.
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
                // A granted action opens its action; an untimed ability
                // (The Coven) leaves the minion phase where it was.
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
            (Flow::PhaseRotation { resume, window }, c) => {
                self.phase_rotation_apply(resume, window, c)
            }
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

    /// The unlock-phase effects window (rules-qa 3.7, 6.1, 7.8): the active
    /// Methuselah's mandatory effects in their chosen order (each copy of a
    /// card in play, whoever controls it, spec §1.15), those read as the
    /// phase ends as they pass (88.5), then the others'; Uriah Winter's
    /// defection before any of them.
    pub(crate) fn start_unlock_effects(&mut self) {
        // Blade Clot: an ally cannot go to torpor, it burns (LSJ 20080612-3).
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
        // Uriah Winter: to a richer prey, compared as the phase begins, in
        // torpor too (RTR 19941109), before any unlock-phase effect.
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
        // A shattered counter: no card behind it, it outlasts its giver
        // (Shatter the Gate; LSJ 20100206-2).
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
        // Web of Knives Recruit, in the uncontrolled region: a training
        // counter to burn (`Engine::train`).
        pending.extend(
            self.state
                .cards
                .iter()
                .enumerate()
                .filter(|(_, c)| c.training && c.controller == s && c.counters > 0)
                .map(|(i, _)| Pending::Rider(CardId(i as u32))),
        );
        // Any Methuselah's vampire, its rider's scope deciding (Arika's:
        // in her controller's prey's unlock phase).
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

    /// `m` out of play to the bottom of its owner's crypt, not burned (Chain
    /// of Command): its blood to the bank, the cards on it burned.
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

    /// Byzar's burn counters for removal, if his own replacement applies
    /// (`replace_burn`), else 0.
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

    /// The standing replacements of `m`'s burn applying now, read live: its
    /// own (Byzar), Book of Going Forth by Night's, Charigger's, The Name
    /// Forgotten's.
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

    /// Whether a standing replacement takes `m`'s burn: one applies at
    /// once; with two or more the acting Methuselah, or the one whose turn
    /// it is outside an action, chooses which (`Interrupt::BurnReplacement`;
    /// advanced rules §2.4.1; owner, rules-qa 121.19), and the burn waits
    /// for the answer. `to_torpor` as in `replace_burn`.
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

    /// "If Byzar would be burned, instead put 1 burn counter on him and move
    /// him to torpor. If he has 3 burn counters, remove him from the game"
    /// (`Stat::TorporInsteadOfBurn`): a replacement while controlled (LSJ
    /// 20100423), nothing keyed to his burn fires (LSJ 20091217). Whether
    /// it replaced the burn. Short of his last counter and not `to_torpor`,
    /// the caller moves him to torpor (Amaranth's going-to-torpor step
    /// again, ANK 20210424).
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

    /// Burned in combat against `foe`: Hector Trelane's pool to `foe`'s
    /// controller, Mr. Noir's to his own, Angela Decker's burned from hers (a
    /// blood hunt's burn in it too, LSJ 20091210); Aziz's counter on `foe`.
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
        // Nakova: the damage at once, in the combat (LSJ 19980427), Dawn
        // Operation's aggravated too (LSJ 19980413); after the whole of an
        // Amaranth's diablerie, its blood hunt included (LSJ 20020411).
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
        // Mr. Noir: "you gain 2 pool", his controller as he burns.
        let own = self.state.printed_mod(
            m,
            cards::Stat::ControllerGainsPoolIfBurnedInCombat,
            Default::default(),
        );
        if own > 0 {
            let s = self.state.minions[m.index()].owner;
            self.state.gain_pool(s, own);
        }
        // Angela Decker: "burn 2 pool", her controller as she burns, an oust
        // read at once (Sandra White's burn).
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
        // Aziz, Unre: a counter on the vampire in combat with it, even if it
        // left in the same event (advanced rules §6.4.4).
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

    /// Young Bloods: burned in combat with `foe` or by the effect of an action
    /// as it succeeds, the burning vampire of another Methuselah gains blood
    /// (advanced rules §5.4.1); after the strike's damage, mended already
    /// (LSJ 20080212).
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

    /// A minion is burned, the cards on it to their owners' ash heaps
    /// (spec §1.12.1); "after a ready minion is burned" riders if it was ready.
    pub(crate) fn burn_minion(&mut self, m: MinionId) {
        // Asked of its controller (Abandoning the Flesh), or two
        // replacements asked: the minion stays in play until the answer, the
        // rest of the burning effect going on meanwhile.
        if !self.ask_burn(m, crate::control::BurnThen::Burn) {
            self.burn_minion_now(m);
        }
    }

    /// `burn_minion`, its controller's card asked already or not to be
    /// (a blood hunt's burn, LSJ 20070417; a diablerie's, asked before it).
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
        // Burned by a directed action, out of combat (Predator's
        // Transformation [ABO]).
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
        // "After a zombie (ally or retainer) you control is burned, you can
        // add 1 counter to this location" (Cursed Abattoir; rules-qa 55.6).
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
        // FBI Special Affairs Division: an ally burned in combat with the
        // acting vampire, the one considered acting in the combat (not an
        // ally made the acting minion by Nar-Sheptha, ANK 20180913-2).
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
        // A contested vampire yielded is no controlled vampire burned
        // (advanced rules §1.13.3; rules-qa 124.94): no Mina, no Virolax.
        let (burned_vampire, burned_owner) = {
            let v = &self.state.minions[m.index()];
            (v.in_play && v.is_vampire() && !v.contested, v.owner)
        };
        let burned_from_play = self.state.minions[m.index()].in_play;
        let burned_capacity = self.state.capacity_of(m).unwrap_or(0);
        // The Capuchin: to his owner's uncontrolled region, a new vampire,
        // his controller's transfers next influence phase (ANK 20200417).
        let capuchin = self.state.minions[m.index()].in_play.then(|| {
            self.state.printed_mod(
                m,
                crate::cards::Stat::ToUncontrolledWhenBurned,
                crate::state::PrintedCtx::default(),
            )
        });
        let capuchin = capuchin.filter(|&n| n > 0);
        // Sundervere: his controller as he burns, ready or in torpor.
        let toll = self.state.minions[m.index()].in_play.then(|| {
            self.state.printed_mod(
                m,
                crate::cards::Stat::ControllerBurnsPoolWhenBurned,
                crate::state::PrintedCtx::default(),
            )
        });
        let toll = toll.filter(|&n| n > 0);
        // Sonja Blue: burned, then removed from the game, every burn
        // trigger fired (advanced rules §1.10.1).
        let removed = self.removed_on_leaving(m);
        // The cards on it kept from its burn: Soul Gem of Etrius on a
        // vampire, then drawn for (LSJ 20010729: whatever kept it from using
        // equipment); Charnas the Imp, its controller's choice next
        // (`Interrupt::MoveOffBurnedBearer`), unless that controller is out.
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
                        // Bounty: burned in combat, its opponent's whatever
                        // the cause (advanced rules §5.4.1, LSJ 20090922), or
                        // by a diablerie action.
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
        // 2026-10-09: rules-qa 60.18).
        let gem_ctx = gem.map(|g| {
            let v = &self.state.minions[m.index()];
            (g, v.owner, self.state.capacity_of(m).unwrap_or(1))
        });
        if let Some(g) = gem {
            self.state.cards[g.index()].host = None;
        }
        // Shell Break: to the vampire that played it, if still in play, a
        // retainer from now; else it burns with its bearer.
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
            // Hukros's cards burn with him (LSJ 2006-10-10), to their
            // owners' ash heaps (`foreign`).
            let stash = std::mem::take(&mut v.stored.0);
            let controller = v.owner;
            for (card, copy) in stash.pairs() {
                self.state.seats[controller.index()].to_ash(card, copy);
            }
            let v = &mut self.state.minions[m.index()];
            // Absimiliard's Army's ghoul: burned, then removed from the game
            // (LSJ 20090920).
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
        // The cards on it, and an ally's own card, to their owners' ash
        // heaps.
        let controlled = !self.state.minions[m.index()].contested;
        for ci in 0..self.state.cards.len() {
            let c = &self.state.cards[ci];
            // "If she is burned, shuffle her into her owner's library"
            // (Saatet-ta).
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
                // An ally burned from play as itself (Pressing Flesh; LSJ
                // 20100325-2).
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
        // "Whenever a vampire controlled by your predator or prey is
        // burned, Mina gains 3 blood" — from torpor too.
        if burned_vampire {
            self.neighbor_vampire_burned(burned_owner);
            // Virolax Facility: one of its controller's, big enough.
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
        // Betrayer: "If the vampire chosen for Betrayer is burned, so is
        // Betrayer" (RTR 19941109).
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
        // "After a unique minion in play is burned" (Khazar's Diary): any
        // Methuselah's, ready or torpid.
        if unique_burned {
            for (id, r) in self.fired_riders(Hook::UniqueMinionBurned, &HookAt::ANY) {
                for &e in r.effects {
                    self.apply_rider_effect(id, e, Hook::UniqueMinionBurned);
                }
            }
        }
        // "When a minion controlled by another Methuselah is burned" (Path
        // of Death and the Soul): ready or torpid, any burn from play.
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

    /// The slots of `s`'s uncontrolled region holding a vampire (Spell of
    /// Life): not an imbued, a created vampire or a banished one.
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

    /// `card` (CRYPT if `crypt`, else LIBRARY; `owner`'s) into `s`'s ready
    /// region representing `of`: put in play, not recruited, able to act
    /// (LSJ 20080426), contesting as it enters when unique; its starting
    /// life `of`'s, else its card's (a crypt card's capacity), plus any
    /// entrant bonus (`GameState::entrant_life_bonus`).
    pub(crate) fn raise_represented(
        &mut self,
        s: SeatId,
        card: u16,
        crypt: bool,
        owner: SeatId,
        copy: crate::copies::Untracked<crate::copies::CopyId>,
        of: &'static crate::state::Represent,
    ) -> MinionId {
        // A library card's printed life (Demdemeh's retainer).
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

    /// Unleash Hell's Fury's token is in play only while it attempts to
    /// block.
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

    /// Call the Great Beast `id` with 11 ritual counters or more: off its
    /// Baali, who burns, it enters its controller's ready region as the
    /// Great Beast, 9 blood, unlocked; three Disciplines chosen next.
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

    /// Soul Gem of Etrius, its vampire of capacity `cap` burned: a younger
    /// crypt top card enters ready with the Gem (a new vampire, LSJ 20100213;
    /// burned again, the Gem draws again, RTR 20010711), else the Gem burns.
    fn soul_gem(&mut self, g: CardId, seat: SeatId, cap: u8) {
        let drawn = self.state.seats[seat.index()].crypt.take_top();
        // A copy of a vampire already theirs: it burns as it would enter,
        // and the Gem draws again against it (RTR 20010711; 58.19).
        if let Some((card, copy)) = drawn.filter(|&(c, _)| {
            crate::crypt::CRYPT[c as usize].capacity < cap && self.state.controls_copy(seat, c)
        }) {
            self.state.seats[seat.index()].burn_vampire(card, copy, None);
            return self.soul_gem(g, seat, crate::crypt::CRYPT[card as usize].capacity);
        }
        match drawn {
            Some((card, copy)) if crate::crypt::CRYPT[card as usize].capacity < cap => {
                // An imbued gets no life: incapacitated at once (rulebook
                // "Appendix: Imbued Rules", card rulings).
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
                // Put in play: its entry effects as any (Gran Madre di Dio,
                // Dr. Solomon Grey), the Anarch count, the contest.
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

    /// Minions go to torpor, their riders (Guardian Angel, Fame) at once
    /// (rules-qa 6.4); an ally is burned instead (advanced rules 5.3.3), an
    /// imbued incapacitated (rules-qa 87.2); a vampire another Methuselah
    /// may save (Minor Boon) waits first (`defer_torpor`).
    pub(crate) fn minions_to_torpor(&mut self, ms: &[MinionId]) {
        let ms = self.defer_torpor(ms);
        self.torpor_now(&ms);
    }

    /// `minions_to_torpor`, no Methuselah left to save them: lost together
    /// (the acting Methuselah orders their pool burns).
    pub(crate) fn torpor_now(&mut self, ms: &[MinionId]) {
        self.lost_together(|e| e.torpor_together(ms));
    }

    fn torpor_together(&mut self, ms: &[MinionId]) {
        // Who went to torpor during the combat under way (Yawp Court: out of
        // it again at once, still not ready at its end, LSJ 20090325-1).
        if let Some(c) = self.combat.as_mut() {
            c.torpored.extend(ms.iter().copied());
        }
        // "Until a titled vampire goes to torpor": replaced before any other
        // effect (LSJ 20100527: before Fame's pool).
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
        // Will of the Council: the princes going to torpor, their titles
        // read as they go.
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

    /// Unlock minion `m` by an effect — not during an action that forbids
    /// it (`ActionCtx::no_unlock`).
    pub(crate) fn effect_unlock(&mut self, m: MinionId) {
        if !self.action.as_ref().is_some_and(|a| a.no_unlock) {
            self.unlock_minion(m);
        }
    }

    /// Unlock a card in play — an ally's own card unlocks the ally.
    pub(crate) fn unlock_card(&mut self, id: CardId) {
        match self.state.cards[id.index()].body {
            Some(m) => self.effect_unlock(m),
            None => self.state.cards[id.index()].locked = false,
        }
    }

    /// Lock a card in play — an ally's own card locks the ally.
    pub(crate) fn lock_card(&mut self, id: CardId) {
        match self.state.cards[id.index()].body {
            Some(m) => self.state.minions[m.index()].locked = true,
            None => self.state.cards[id.index()].locked = true,
        }
    }

    /// Retainer `card` loses `n` life, burned with none left; Ilomba's host
    /// pays each point instead (ANK 20180525).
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

    /// The controller of a present card on `id` returning it to hand
    /// instead of its burn (`Effect::ReturnsHostCardToHand`).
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

    /// The present host of a card whose life its host pays (Ilomba).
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

    /// `h` burns a blood or life for its Ilomba, burned if it has none: is
    /// it still in play?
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

    /// Burn every card in play, any Methuselah's, whose library card
    /// matches `f`.
    pub(crate) fn burn_in_play_where(&mut self, f: impl Fn(&crate::library::LibraryCard) -> bool) {
        for i in 0..self.state.cards.len() {
            let c = &self.state.cards[i];
            if c.present() && !c.effect_only && f(&crate::library::LIBRARY[c.card as usize]) {
                self.burn_card_in_play(CardId(i as u32));
            }
        }
    }

    /// Burn a card in play: to its owner's ash heap with the cards on it
    /// (LSJ 20021128), its layers dropped; returned to a hand instead
    /// (Permanency [CHI]), the cards on it still burned.
    pub(crate) fn burn_card_in_play(&mut self, id: CardId) {
        // Ilomba "would otherwise be burned": its host pays instead.
        if let Some(h) = self.life_from_host(id) {
            self.host_pays_life(h);
            return;
        }
        // Permanency [CHI]: to its controller's hand instead, the cards on
        // it burned as it leaves play (LSJ 20021128).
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
        // An ally's card burned is the ally burned (its card with it).
        if let Some(m) = self.state.cards[id.index()].body {
            if self.state.minions[m.index()].in_play {
                self.burn_minion(m);
                return;
            }
        }
        // A retainer's burn may be answered (Consume the Dead).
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

    /// A zombie `owner` controls burned, an ally or a retainer: Cursed
    /// Abattoir's riders (rules-qa 55.6).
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

    /// `burn_card_in_play`, its retainer's answer given or not asked.
    pub(crate) fn burn_card_in_play_now(&mut self, id: CardId) {
        // Eye of Hazimel: unpreventable environmental damage on the bearer,
        // San Nicolás's on a Lasombra, read before it goes (rules-qa 9.1).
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
        // Vial of Zapathasura's Vitae: its bearer to torpor.
        let torpor = c.host.filter(|_| {
            cards::lookup(c.card).is_some_and(|d| {
                d.modes.iter().any(|md| {
                    md.effects
                        .contains(&cards::Effect::BurnedSendsBearerToTorpor)
                })
            })
        });
        // Mind of a Killer [DEM]: in the mode it was played in.
        let lock = c.host.filter(|_| {
            cards::lookup(c.card).is_some_and(|d| {
                d.modes[c.mode as usize]
                    .effects
                    .contains(&cards::Effect::BurnedLocksBearer)
            })
        });
        // Canopic Jar [SER]: its chosen minion, whoever burns it (rules-qa
        // 125.142's shape).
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
        // Zombie: a zombie retainer burned (Cursed Abattoir).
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

    /// Remove a (non-minion) card in play from the game (Ashur Tablets):
    /// as burned, but to its owner's removed cards.
    pub(crate) fn remove_card_in_play(&mut self, id: CardId) {
        self.card_leaves_play(id, true);
    }

    /// Remove a minion from the game (Permanent Vacation, Golconda): its
    /// card to its owner's removed cards (a vampire's, a crypt card; an
    /// ally's or a created vampire's, its body), the cards on it burned;
    /// not burned, so no burn rider fires.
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

    /// Is `m`, in play, removed from the game as it leaves play (Sonja
    /// Blue's `Stat::RemovedOnLeavingPlay`)?
    pub(crate) fn removed_on_leaving(&self, m: MinionId) -> bool {
        self.state.printed_mod(
            m,
            crate::cards::Stat::RemovedOnLeavingPlay,
            crate::state::PrintedCtx::default(),
        ) > 0
    }

    /// A vampire of `owner`'s was burned: the vampires in play whose
    /// controller has `owner` for predator or prey gain what their
    /// `Hook::NeighborVampireBurned` rider says (Mina Grotius: 3 blood).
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
        // Magazine: burned with the gun it is on (LSJ 20021128: the card
        // on it with it).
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
        // Derange gone: back to the underlying clan and sect (RTR 20201130),
        // or the latest other Feral Spirit's on it; any clan override gone.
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
        // Field Training's, The Red Question's sect change ends with the
        // card, unless another replaced it (owner, 2026-10-28: rules-qa
        // 104.3).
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
        // Raw Recruit: its vampire burned with it (LSJ 20021128).
        if let Some((v, vcopy, vowner)) = c.held_vampire.take() {
            self.state.seats[vowner.index()].burn_vampire(v, vcopy.0, None);
        }
        let c = &mut self.state.cards[id.index()];
        // The Erciyes Fragments: the card on it burns to its owner's.
        let stored_to = c.stored_owner.unwrap_or(owner);
        self.remove_ghouls_of(id);
        // "Do not replace as long as this card is in play".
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
        // A lingering effect ends; its card is already in the ash heap.
        if !self.state.cards[id.index()].effect_only {
            // A retainer burned from play as itself (Compel the Spirit),
            // Charnas the Imp off its burned employer too.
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

    /// The Meddling of Semsith gone mid-phase (burned, or removed with its
    /// ousted player: LSJ 20021008), its effect ends: the replacements it
    /// held are drawn at once (rules-qa 88.8), unless another copy still
    /// holds them.
    fn release_unmeddled(&mut self) {
        for i in 0..self.state.seats.len() {
            let s = SeatId(i as u8);
            let seat = &self.state.seats[i];
            if seat.held[Release::MinionPhaseEnd] > 0 && !seat.ousted && !self.state.meddled(s) {
                self.replace_held(s, Release::MinionPhaseEnd, 0, None);
            }
        }
    }

    /// Absimiliard's Army `id` leaving play (burned, or removed with its
    /// ousted controller): its ghouls are removed from the game, not burned
    /// (LSJ 20090920); the cards on them are burned.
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

    /// A card in play shuffled into its owner's library (Aranthebes, The
    /// Immortal), an ousted owner's out of the game; the cards stored on it
    /// to the ash heap.
    pub(crate) fn shuffle_into_library(&mut self, id: CardId) {
        let c = &mut self.state.cards[id.index()];
        if !c.in_play {
            return;
        }
        c.in_play = false;
        let (owner, card, copy) = (c.owner, c.card, *c.copy);
        let stored = std::mem::take(&mut c.stored);
        let seat = &mut self.state.seats[owner.index()];
        seat.to_ash_all(stored);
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
        };
    }

    /// The Frontal Assaults, Social Ladders and Choirs still due: a mandatory
    /// influence-phase effect, resolved when its controller chooses before
    /// they pass (owner, 2026-09-26: rules-qa 28.9).
    pub(crate) fn influence_burns_due(&self) -> Vec<CardId> {
        let s = self.state.active;
        (0..self.state.cards.len())
            .map(|ci| CardId(ci as u32))
            .filter(|&id| {
                let c = &self.state.cards[id.index()];
                // Hanging Fermata: no card of the name burns this influence
                // phase.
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

    /// Resolve one mandatory influence-phase effect: Frontal Assault's burn,
    /// the prey's ready minions counted now, Social Ladder's host removed,
    /// or a card burning itself (Choir). True if it ousted the active
    /// Methuselah (the turn passed).
    pub(crate) fn influence_burn(&mut self, id: CardId) -> bool {
        let s = self.state.active;
        let c = &self.state.cards[id.index()];
        // Social Ladder: its host removed, ready or not, the blood read now.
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
        // Choir [mel]: the card burns, nothing else.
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

    /// The Book of Going Forth by Night stealing `m` as it would burn: the
    /// Book and the life it leaves.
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

    /// The Book of Going Forth by Night: an ally opposing its vampire in
    /// combat, about to burn, is stolen and locked instead, 1 life if it had
    /// none; the control change ends the combat (LSJ 20020618).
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

    /// Pulled Fangs, Antithesis: in its controller's minion phase, a ready
    /// unlocked bearer that must hunt goes to torpor instead, read live.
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

    /// Everyone passed: the phase ends.
    pub(crate) fn close_phase(&mut self, phase: Flow) {
        self.state.equipped_off_action.0.clear();
        match phase {
            Flow::MasterPhase => {
                self.master_phase_end_riders();
                self.state.phase_actions = 0;
                self.state.optional_action = false;
                self.state.in_minion_phase = true;
                self.state.in_master_phase = crate::state::Sparse(0);
                self.minion_phase_start_riders();
                self.flow = Flow::MinionPhase
            }
            Flow::MinionPhase => {
                self.end_minion_phase();
                // "During your influence phase" abilities: once per phase.
                self.state.phase_uses.clear();
                self.state.phase_uses_on.0.clear();
                let a = self.state.active;
                let earned = transfers_for_turn(self.state.turn, self.state.format)
                    + self.state.transfer_bonus(a)
                    + std::mem::take(&mut self.state.seats[a.index()].transfers_next);
                // Leandro: all of them lost, this phase.
                let none = std::mem::take(&mut self.state.seats[a.index()].no_transfers_next);
                self.flow = Flow::Influence {
                    left: if none { 0 } else { earned },
                };
                self.state.in_influence_phase = crate::state::Unhashed(true);
                // The Meddling of Semsith's held replacements.
                self.release_held(Release::MinionPhaseEnd);
                // "Do not replace until your influence phase" (Lupine
                // Assault): as it begins.
                if self.state.seats[a.index()].held[Release::InfluencePhase] > 0 {
                    self.replace_held(a, Release::InfluencePhase, 0, None);
                }
            }
            Flow::Influence { left } => {
                if self.offer_influence_end_moves() {
                    // The phase ends once they are answered.
                    let a = self.state.active;
                    self.flow = Flow::PhaseRotation {
                        resume: Box::new(Flow::Influence { left }),
                        window: OrderedWindow::after(vec![a], a),
                    };
                } else {
                    self.end_influence();
                }
            }
            Flow::Discard => {
                // Rachel Brandywine, ready as the phase ends: asked once,
                // the turn ending as it is answered.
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

    /// The active Methuselah's minion phase ends: its end effects, before
    /// the influence phase or Last Stand's cut (`settle_turn_cut`).
    fn end_minion_phase(&mut self) {
        self.state.in_minion_phase = false;
        // Chameleon: the minions in play so far entered before it.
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

    /// Thirst: as the minion phase ends, each ready vampire of the active
    /// Methuselah with capacity below the Gehenna events in play that did
    /// not hunt this turn burns 1 blood (an unsuccessful hunt counts, LSJ
    /// 20050727).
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

    /// "At the end of your master phase" (Winchester Mansion): the active
    /// seat's cards' riders.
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

    /// The active Methuselah's minion phase begins: its cards' riders, a
    /// torpid host fed (Faithful Servant), mandatory.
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

    /// A minion phase over: the retainers summoned until it ends burn
    /// (Summon Spirit Beast); gone already, nothing.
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

    /// Last Stand's cut, once no action, combat or referendum is under way
    /// (LSJ 20090731: post-resolution plays first): the minion phase ends,
    /// no influence or discard phase follows, the turn ends.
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
            // Code of Samiel's unlock answered first; the turn ends after.
            if !self.interrupts.is_empty() {
                return true;
            }
        }
        self.state.in_master_phase = crate::state::Sparse(0);
        self.state.in_influence_phase = crate::state::Unhashed(false);
        self.end_turn();
        true
    }

    /// "After the end of your minion phase, burn Tupdog and move the top
    /// card from your crypt to your uncontrolled region": each such vampire
    /// of the active Methuselah, in torpor too; an empty crypt moves
    /// nothing.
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
        // "Burn this card at the end of this minion phase" (Oppugnant
        // Night): any Methuselah's copy.
        let hook = cards::Hook::MinionPhaseEnd;
        for (id, r) in self.fired_riders(hook, &HookAt::of(s)) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, hook);
            }
        }
    }

    /// The vampires that earned an unlock after this minion phase (Code of
    /// Samiel): each offered it, if still present and locked.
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

    /// The Uncoiling `u`, in its controller's discard phase: another event
    /// in play burned at random.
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

    /// The mandatory discard-phase effects due now for the active
    /// Methuselah, read live: The Uncoiling (its controller's), Dragonbound
    /// (every Methuselah's) — one played during this discard phase applies
    /// in it (rules-qa 57.5) — less those resolved this phase.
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
        // "During your discard phase, burn 1 counter from this card" (Palla
        // Grande): the controller's own, not The Coven's predator's.
        let mut own: Vec<CardId> = self
            .fired_riders(Hook::DiscardPhase, &HookAt::of(s))
            .into_iter()
            .filter(|&(id, r)| {
                // Sensory Overload: "their discard phase", its host's
                // controller's though the card is another's.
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

    /// "At the end of your influence phase, … you may move the vampire to
    /// the ready region" (Tomb of Rameses III: the phase's end part, RT
    /// 20080809): each Tomb whose counters and its vampire's reach that
    /// vampire's capacity, not a copy its player controls. Once a phase.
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

    /// End of the influence phase: on to the discard phase.
    pub(crate) fn end_influence(&mut self) {
        self.state.in_influence_phase = crate::state::Unhashed(false);
        self.state.influence_end_asked = crate::state::Unhashed(false);
        let s = self.state.active;
        // Legendary Vampire: the vampires in play so far entered by now.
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
        // The Uncoiling's and Dragonbound's effects: due again this phase.
        self.state.seats[s.index()].discard_resolved.clear();
        self.state.seats[s.index()].phase_discards = Some(Vec::new());
        let printed = self.state.printed_discard_actions(s);
        self.state.seats[s.index()].dpa = (1 + printed).max(0) as u8;
        // Ruins of Charizel: "during your predator's discard phase, burn all
        // the counters from this card".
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
        // Fotini Katsikaris's bonus ends as the discard phase begins
        // (rules-qa 53.4).
        self.state.seats[s.index()]
            .timed
            .expire(Expiry::DiscardPhase);
        // "Unlock this vampire during the next discard phase" (Feral Hound,
        // Crusade: Istanbul, Crusade: Rome; rules-qa 69.9, 26.5).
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

    /// End of the discard phase: "until the end of the turn" effects end
    /// (the hand size bonus, LSJ 20100812; cards over size stay), and the
    /// turn passes.
    pub(crate) fn end_turn(&mut self) {
        let s = self.state.active;
        // "Burn this card at the end of the turn" (Loup); "of your next
        // turn" (Bestow Vigor: scoped to its controller).
        for (id, r) in self.fired_riders(Hook::EndOfTurn, &HookAt::of(s)) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, Hook::EndOfTurn);
            }
        }
        // Temporary control "until the end of your turn" (Puppet Master
        // [DOM]) ends: the minion returns as it is, in torpor included (LSJ
        // 20010119) — removed from the game if its Methuselah was ousted
        // meanwhile (ANK 20181110).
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
        // Resilient Mind: the immunity to a card ends with the turn once
        // the card is out of play (kept through its own resolution: Form
        // of Corruption burns itself before it steals).
        let cards = &self.state.cards;
        self.state
            .immune_to
            .0
            .retain(|&(copy, _)| cards.iter().any(|c| c.in_play && *c.copy == copy));
        // Dreams of the Sphinx's hand size (LSJ 20100812); any Methuselah's,
        // gained in another's turn too (Sascha Vykos, Shahid).
        for seat in &mut self.state.seats {
            seat.timed.expire(Expiry::EndOfTurn);
        }
        // Fiendish Tongue's and Crusade: Rome's unlock: that discard phase
        // only.
        for m in &mut self.state.minions {
            if m.owner == s {
                m.discard_unlock = None;
            }
        }
        self.next_turn();
    }

    /// Descent into Darkness: `m`, its cards but `card` and its counters out
    /// of play, temporary control broken — it and `card` to its permanent
    /// controller (LSJ 20040526).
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

    /// Back from Descent into Darkness: `m` and its cards in play, the
    /// cards unlocked (LSJ 20060908), `m` unlocked or locked, `card`
    /// burned.
    pub(crate) fn ascend(&mut self, m: MinionId, card: CardId, unlocked: bool) {
        let v = &mut self.state.minions[m.index()];
        v.out_of_play = false;
        v.locked = !unlocked;
        self.cards_back_with(m);
        self.burn_card_in_play(card);
        // Back in its contests, its titles' too (rules-qa 78.54).
        self.enter_card_contest(m);
        self.enter_title_contest(m);
    }

    /// Control taken "until the end of the minion phase" (Miguel
    /// Cordovera) ends: back as it is, in torpor included.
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

    /// `m` to its last permanent controller's uncontrolled region, a
    /// temporary control broken first (Banishment, ANK 20200408-2; Yavu
    /// Matebo).
    pub(crate) fn banish_home(&mut self, m: MinionId) {
        if let Some(back) = self.state.minions[m.index()].temp_from() {
            self.return_temporary(m.index(), back);
        }
        // Removed from the game, its Methuselah ousted meanwhile.
        let v = &self.state.minions[m.index()];
        if v.in_play {
            let owner = v.owner;
            self.banish(m, owner);
        }
    }

    /// `m` to its owner's uncontrolled region ("to his or her owner's":
    /// Exile [PRE], Pit of Contemplation), a temporary control broken first;
    /// removed from the game if that owner was ousted (ANK 20181110).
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
        // "Burn"; rules-qa 27.4 superseded).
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

    /// Oust these Methuselahs at once (simultaneous pool losses,
    /// spec §6.5.4), unless a Life Boon may save one (`ousting`). The turn
    /// does not pass: on the ousted one's turn, the caller passes it
    /// (`oust_and_pass`; a play's pool burn: `resolve_play`).
    pub(crate) fn oust_batch(&mut self, seats: &[SeatId]) {
        if self.defer_oust(seats) {
            return;
        }
        self.oust_now(seats);
    }

    /// The oust itself: each predator scores the victory point even if
    /// ousted in the same batch; the 6 pool (Political Flux's amount to
    /// every one paid, owner, rules-qa 124.173) goes only to surviving
    /// predators, and only for their own prey.
    pub(crate) fn oust_now(&mut self, seats: &[SeatId]) {
        // Last Stand: another Methuselah's oust, its controller standing.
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
        // Political Seizure: an ousted Methuselah yields all, the seized
        // cards taken (LSJ 19980811).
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
            // The first ousted clockwise from the active one's left, the
            // active one last: its predator now (LSJ 20050808).
            let n = self.state.seats.len();
            let active = self.state.active.index();
            let first = (1..=n)
                .map(|k| SeatId(((active + k) % n) as u8))
                .find(|s| seats.contains(s))
                .expect("an ousted seat");
            self.state.turn_cut.0 = Some(self.state.predator(first));
        }
        // "Do not replace until a Methuselah is ousted" (Absimiliard's Army).
        self.release_held(Release::MethuselahOusted);
        // "After a Methuselah is ousted, burn this card."
        if let Some(army) = self.state.global(crate::cards::Modifier::GhoulArmy) {
            self.burn_card_in_play(army);
        }
        for (pred, n) in gambits {
            self.gain_half_vps(pred, 2 * n);
        }
        // Political Flux: each predator paid in this oust takes it (LSJ
        // 20010612, LSJ 20100116), used up once one is.
        let flux = self.state.next_oust_pool.0;
        if preds.iter().any(|(_, pred)| !seats.contains(pred)) {
            self.state.next_oust_pool.0 = None;
        }
        for (_, pred) in &preds {
            self.gain_half_vps(*pred, 2);
            if !seats.contains(pred) {
                // "Do not replace until your prey is ousted" (The Rising).
                self.replace_held(*pred, Release::PreyOusted, 0, None);
                let oust = Cause::Effect(Source::Rule(Rule::Oust));
                let reward = flux.map_or(6, i32::from);
                self.caused(oust, |e| e.state.gain_pool(*pred, reward));
                // "If your prey is ousted, you gain 4 additional pool"
                // (Khabar: Glory), per copy.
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
                // "After your prey is ousted, burn this card" (War of Ages).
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

    /// Gambit Accepted: its predator's victory points as `s` leaves the
    /// game.
    fn gambits_of(&self, s: SeatId) -> u32 {
        self.state
            .controlled_layers(s)
            .map(|l| match l.modifier {
                cards::Modifier::PredatorVpIfOusted(n) => n as u32,
                _ => 0,
            })
            .sum()
    }

    /// The game's end as Methuselahs leave it (an oust, a withdrawal).
    fn last_standing(&mut self) {
        match self.state.living() {
            // The last Methuselah standing gains one additional VP.
            1 => {
                let survivor = (0..self.state.seats.len())
                    .find(|&i| !self.state.seats[i].ousted)
                    .expect("one seat must survive");
                self.gain_half_vps(SeatId(survivor as u8), 2);
                self.flow = Flow::GameOver;
            }
            // Everyone ousted at once (rules-qa 6.9): the prey VPs stand,
            // nobody is last standing; the game win, if any, follows from
            // the VPs (`GameState::game_win`).
            0 => self.flow = Flow::GameOver,
            _ => {}
        }
    }

    /// `s` withdraws: out of the game as an ousted Methuselah is, with half
    /// a victory point (rules-qa 90.9); the predator gains nothing, and
    /// nothing waiting on an oust follows (rulebook "Withdrawing from the
    /// Game").
    pub(crate) fn withdraw(&mut self, s: SeatId) {
        // Set before `remove_seat`: the ledger `caused` takes around it
        // tells the host `withdrew`, not `ousted`.
        self.state.seats[s.index()].withdrew = true;
        let (pred, gambits) = (self.state.predator(s), self.gambits_of(s));
        self.gain_half_vps(pred, 2 * gambits);
        let rule = Cause::Effect(Source::Rule(Rule::Withdrawal));
        self.caused(rule, |e| e.remove_seat(s));
        self.release_unmeddled();
        self.gain_half_vps(s, 1);
        self.last_standing();
    }

    /// An ally leaves play shuffled into its owner's library, not burned
    /// (Mulher de Branco): the cards on it burned.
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

    /// Rulebook "Ending the Game": all the cards the ousted Methuselah
    /// controls are removed from the game — with the layers they carried.
    fn remove_seat(&mut self, s: SeatId) {
        // Polled no more in a combat going on.
        if let Some(c) = self.combat.as_mut() {
            c.ring.retain(|&o| o != s);
            c.window.remove(s);
        }
        // Losing the Edge as it leaves (Sennadurek).
        self.lose_edge(s);
        // Another's card in the hand (Agaitas's draw from the prey) is
        // removed to its owner, as another's card in play.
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
        // Polled no more in a referendum going on.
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
        // What the Methuselah controlled is removed, not burned
        // (spec §6.1.2, §1.10); another's card on a removed minion burns
        // (owner, 2026-09-06).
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
                // Another Methuselah's cards on it (The Erciyes Fragments)
                // burn to their owner's ash heap, as the cards on a
                // removed minion (owner, 2026-09-06; rules-qa 67.1).
                let stored = std::mem::take(&mut self.state.cards[ci].stored);
                match self.state.cards[ci].stored_owner {
                    Some(o) if o != s => self.state.seats[o.index()].to_ash_all(stored),
                    _ => {}
                }
                // Absimiliard's Army: the other Methuselahs' ghouls too.
                self.remove_ghouls_of(id);
            } else if c
                .host
                .is_some_and(|h| self.state.minions[h.index()].owner == s)
                || c.on_slot.is_some_and(|(r, _)| r == s)
            {
                self.burn_card_in_play(id);
            }
        }
        let cards = &self.state.cards;
        self.state
            .layers
            .retain(|l| l.scope == crate::cards::Scope::Action || cards[l.source.index()].in_play);
    }

    pub(crate) fn next_turn(&mut self) {
        // A minion phase cut short (its Methuselah ousted): over, its held
        // replacements due (The Meddling of Semsith).
        if std::mem::take(&mut self.state.in_minion_phase) {
            self.release_held(Release::MinionPhaseEnd);
            self.minion_phase_controls_end();
            self.summoned_phase_end();
        }
        self.release_held(Release::EndOfTurn);
        // The end of the turn: the Red List marks lapse, the bonuses until
        // then too (Andre LeRoux's bleed), Enkidu unlocks.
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
        // An action cannot outlive the turn (the acting Methuselah ousted
        // by its own referendum or a cost): its scoped state goes with it.
        self.abort_referendum();
        if self.drop_action().is_some() {
            self.release_action_scope();
        }
        self.cut_combat();
        // A passed blood hunt's burn wait ends with its referendum (Count
        // Zaroff's cancel paid with the last pool, in his own action).
        self.state.hunt_burn = None;
        self.state
            .layers
            .retain(|l| l.scope != crate::cards::Scope::Action);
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

    /// Seat `s`'s turn starts: made active only as it begins (a turn it
    /// skips never begins, the previous turn's seat and phase standing
    /// while the skip is asked).
    fn start_turn(&mut self, s: SeatId) {
        // A withdrawal kept until this unlock phase: out of the game.
        let withdrawal = std::mem::take(&mut self.state.seats[s.index()].withdrawal);
        let forced = std::mem::take(&mut self.state.seats[s.index()].withdrawal_forced);
        if withdrawal != crate::state::Withdrawal::None || forced {
            self.state.active = s;
        }
        if withdrawal == crate::state::Withdrawal::Announced {
            // Brinksmanship: "if any Methuselah successfully withdraws,
            // you are ousted."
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
        // Brinksmanship: the forced withdrawal failed.
        if forced && withdrawal == crate::state::Withdrawal::Broken {
            self.oust_now(&[s]);
            if self.state.living() > 1 {
                self.start_turn(self.state.next_in_turn(s));
            }
            return;
        }
        // First Tradition: The Masquerade: the skip is decided before the
        // unlock phase (ANK 20210110).
        if self
            .state
            .in_play_layers()
            .any(|l| matches!(l.modifier, cards::Modifier::TurnSkippable { .. }))
        {
            self.interrupts
                .push(crate::draws::Interrupt::MaySkipTurn { seat: s });
            // The previous turn's last phase stands until it is decided (the
            // flow is out while a choice applies).
            self.flow = Flow::Discard;
            return;
        }
        self.begin_turn(s);
    }

    /// Seat `s`'s turn begins, not skipped: it becomes active, the unlock
    /// phase.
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
        // Malkavian Dementia: back as this unlock phase begins, before any
        // unlock or contest (ANK 20200629-2), as it is (LSJ 20010119).
        for i in 0..self.state.minions.len() {
            let m = &self.state.minions[i];
            match m.temp {
                Some(crate::state::TempControl {
                    from,
                    until: crate::state::TempUntil::Unlock,
                }) if m.owner == s => {
                    self.return_temporary(i, from);
                }
                // Parmenides: his giver's unlock phase (LSJ 20010622).
                Some(crate::state::TempControl {
                    from,
                    until: crate::state::TempUntil::GiversUnlock,
                }) if from == s && m.in_play => {
                    self.return_temporary(i, from);
                }
                _ => {}
            }
        }
        // Juliet Parr's and Babalawo Alafin's hand sizes, Sunset Strip's
        // hunt stealth last until this unlock phase.
        self.state.seats[s.index()]
            .timed
            .expire(Expiry::UnlockPhase);
        for m in &mut self.state.minions {
            m.timed
                .retain(|&(_, until, seat)| (until, seat) != (Expiry::UnlockPhase, s));
        }
        self.state.seats[s.index()].training_burned = 0;
        // Marks last until their vampire's controller's unlock.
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
        // Veil the Legions lasts the turn.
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
        // "If Club Zombie is unlocked at the start of your turn": read
        // before anything unlocks, kept only for a card whose rider reads it.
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
                // An ally's own card: the ally's lock (Caiaphas Smith).
                let locked = c
                    .body
                    .map_or(c.locked, |m| self.state.minions[m.index()].locked);
                c.in_play && !locked && self.state.card_controller(id) == s && reads(c.card)
            })
            .collect();
        // Dr. Jest's: the same moment, for a vampire whose text reads it.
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
        // "If Bartholomew is unlocked at the beginning of your turn, you gain
        // 1 pool": read before anything unlocks.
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
        // Unlock phase: the active seat's minions unlock (torpor included).
        for i in 0..self.state.minions.len() {
            let id = MinionId(i as u32);
            let m = &self.state.minions[i];
            if m.owner != s || !m.in_play || m.out_of_play {
                continue;
            }
            // Fata Amria, Putrefaction: "can burn this card … instead of
            // unlocking as normal", unlocked or not (LSJ 20010814-3, LSJ
            // 20020109); held from unlocking, Putrefaction only (RTR
            // 20070707; Fata Amria not, Sensory Deprivation: LSJ
            // 20020109): passing, it unlocks only if it would.
            let fata = self.state.borne(id).find_map(|l| match l.modifier {
                cards::Modifier::MayBurnInsteadOfUnlock { held } => Some((l.source, held)),
                _ => None,
            });
            if let Some((card, asked_held)) = fata.filter(|_| !self.state.unlocks_as_infernal(id)) {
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
            // Stolen Police Cruiser: "does not unlock as normal".
            if m.skip_unlock {
                self.state.minions[i].skip_unlock = false;
                continue;
            }
            // Rowan Ring, Wooden Stake: while in torpor (LSJ 19980831); an
            // infernal one may still pay to unlock (LSJ 20050114).
            if m.in_torpor && m.no_unlock_in_torpor.0 > 0 {
                continue;
            }
            // Infernal: not as normal; its controller may pay instead.
            if self.state.unlocks_as_infernal(id) {
                continue;
            }
            // "Does not unlock as normal" (Puppet Master [DOM]).
            if self.state.does_not_unlock(id) {
                continue;
            }
            // "You may choose not to unlock this minion as normal" (Anima
            // Gathering): asked, in the unlock phase.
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
            // Extortion [ser]: its blood to unlock, burned; an ally or an
            // empty vampire stays locked (LSJ 20020604, LSJ 20011004).
            let toll: u8 = self
                .state
                .borne(id)
                .map(|l| match l.modifier {
                    cards::Modifier::HostBloodToUnlock(n) => n,
                    _ => 0,
                })
                .sum::<u8>()
                // Whispers of the Nictuku: every vampire of the clan, read
                // live.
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
            // "Burns 1 counter from this card instead of unlocking as normal"
            // (Touch of Oblivion): a substitution, also for an unlocked
            // minion (advanced rules §5.2.2).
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
        // … and the cards they control, but "this card doesn't unlock as
        // normal" (Corporal Reservoir).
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

    /// `s` skips their entire turn (First Tradition: The Masquerade): a
    /// counter on each copy they control, burned at its count (LSJ
    /// 20031011, RTR 19941222); nothing of the turn happens, the next
    /// Methuselah's begins (`next_in_turn`).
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
    // (rules-qa 17.3).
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
        // Full, but more can go on (rules-qa 28.3).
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

    /// Rules-qa 28.3 (owner, 2026-09-26): any amount can go on an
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

    // rules-qa 6.9: the game win needs 2 VP and a strict lead, ousted or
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
    /// vampire's breaks it (rules-qa 95.2).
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

    /// A library left: no withdrawal, the turn begun short or not (rules-qa
    /// 95.3).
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
    /// (rules-qa 98.1).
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
        // Edge's pool (rules-qa 7.8: an optional unlock effect).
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
}
