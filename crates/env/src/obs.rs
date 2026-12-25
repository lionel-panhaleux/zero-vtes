//! Observations (DESIGN §5, §11.2): a decision request as the policy sees
//! it, from the deciding seat's legal view only: entity tokens and option
//! rows (integer ids, float features), pointers as token index + 1 (0 =
//! none), so a new card is a new vocabulary id, never a new output.
//! `tests/obs.rs` pins it: the full state encodes as its legal view.

use zvtes::actions::ActionState;
use zvtes::cards::{AbilitySource, StrikeKind, Target};
use zvtes::combat::Range;
use zvtes::crypt::{Title, CRYPT};
use zvtes::decision::{ActionKind, Choice, DecisionRequest, WindowLabel, Zone};
use zvtes::game::{Contest, Engine};
use zvtes::ids::{MinionId, SeatId};
use zvtes::library::{CardType, LIBRARY};
use zvtes::state::{CardId, GameState, MinionKind, CREATED, HIDDEN};

/// Token and option id widths.
pub const TOK_IDS: usize = 4;
pub const OPT_IDS: usize = 6;
/// Packed ash-heap entry width (`obs=6`: `[rel_seat, vocab_id, copies]`).
pub const ASH_IDS: usize = 3;
/// Token and option feature widths.
pub const TOK_F: usize = 72;
pub const OPT_F: usize = 32;

/// Token types (`ids[0]`).
pub const T_SEAT: i32 = 1;
pub const T_MINION: i32 = 2;
pub const T_HAND: i32 = 3;
pub const T_CARD: i32 = 4;
pub const T_SLOT: i32 = 5;
pub const T_CONTEXT: i32 = 6;
/// A card remaining in the viewer's own library or crypt, with its copies.
pub const T_DECK: i32 = 7;
/// The political referendum under way: the card calling it (the political
/// action card, or the card in play granting the action), the votes cast
/// so far; a second one names a chosen clan.
pub const T_REFERENDUM: i32 = 8;

/// A card in a seat's ash heap, with its copies (`V2`–`V5`; pooled in `V6`).
pub const T_ASH: i32 = 9;
/// A public choice (`Engine::history`, `V2`): `T_EVENT` + its choice kind
/// (`opt_ids[0]`), a token type per kind.
pub const T_EVENT: i32 = 10;
/// A card revealed to all (`Engine::reveals`, `V4`): the event type of no
/// choice kind (kinds are 1-based), so the type table keeps its rows.
pub const T_REVEAL: i32 = T_EVENT;
/// Public action card in flight (`V6`, docs/bot-v2.md §7.3).
pub const T_ACTION_CARD: i32 = 76;
const _: () = assert!(T_ACTION_CARD >= T_EVENT + N_CHOICE_KINDS as i32);

/// The encoding's version: what a network was trained to read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Version {
    /// Every network trained before 2026-10-03.
    #[default]
    V1,
    /// `V1` plus the ash heaps' contents and the last public choices.
    V2,
    /// `V2` lighter (owner, 2026-10-05): the deck out of the tokens
    /// (`Obs::deck_ids`), others' face-down vampires as counts, the
    /// transfers left.
    V3,
    /// `V3` plus the cards revealed to all (`T_REVEAL`), as a human sees
    /// them told.
    V4,
    /// `V4` plus `Minion::path` one-hot on minions and dedicated
    /// `Choice::FollowPath` encoding (`Bot v2`, docs/bot-v2.md).
    V5,
    /// `V5` + `TableView` parity (live action/block/combat/minion/slot/hand),
    /// `T_ACTION_CARD`, `opt_ids[5]` `mode_id`, packed `ash_ids` pooling,
    /// `SEAT_CTX`, and `observed_mech` (`MECH_DIM`) on `T_SEAT[0..N]`.
    V6,
    /// `V6` + tactical/role parity: `F_PREY`/`F_PREDATOR` on `T_MINION` and
    /// `T_CARD`, action bleed/role/unlocked features on `T_CONTEXT` (`C7_*`),
    /// and option target-role / remaining-unlocked / `DeclareBlock` reach on
    /// `OPT_F` (`O7_*`).
    V7,
    /// `V7` + `T_MINION` combatant-side / attachment-count slots (`M8_*`),
    /// `T_EVENT` `UseAbility` card-source pointer preservation, and tightened
    /// `hand_playability`.
    V8,
    /// `V8` + `OPT_F[28..32]` target-ownership and AST target-polarity
    /// alignment (`O9_*`), paired with `MECH_DIM` polarity columns `108..110`.
    V9,
    /// `V9` + free-slot tactical features (`M10_*`, `C10_*`, `R10_*`,
    /// `O10_*` on `DrawCrypt`, wake block-reach/margin), `SEAT_CTX[73]`
    /// mandatory unlock drain, and `MECH_DIM` scalar magnitudes + controller
    /// upkeep (`110..117`).
    V10,
}

/// The vocabulary of `ids[1]`: 0 none, then the crypt, the library, a
/// hidden card, the windows, the clans, the circles, the Disciplines.
pub const V_CRYPT: i32 = 1;
pub const V_LIBRARY: i32 = V_CRYPT + CRYPT.len() as i32;
pub const V_HIDDEN: i32 = V_LIBRARY + LIBRARY.len() as i32;
pub const V_WINDOW: i32 = V_HIDDEN + 1;
pub const N_WINDOWS: usize = WindowLabel::CombatEndOfRound as usize + 1;
pub const V_CLAN: i32 = V_WINDOW + N_WINDOWS as i32;
pub const N_ACTION_KINDS: usize = ActionKind::Ability as usize + 1;

/// An action kind's one-hot slot: Become Anarch and the Red List hunt
/// share the granted actions', an imbued's power the equip action's (no
/// schema change for trained networks).
fn action_slot(kind: ActionKind) -> usize {
    match kind {
        ActionKind::BecomeAnarch | ActionKind::RedListHunt => ActionKind::Ability as usize,
        ActionKind::Power => ActionKind::Equip as usize,
        ActionKind::BurnImbued => ActionKind::Diablerie as usize,
        k => k as usize,
    }
}

/// Seats at most (relative-seat one-hots).
const SEATS: usize = 6;

// Token feature offsets.
const F_REL: usize = 0; // relative seat one-hot (the seat, or the controller)
const F_POOL: usize = 6;
const F_OUSTED: usize = 7;
const F_VPS: usize = 8;
const F_EDGE: usize = 9;
const F_HAND: usize = 10;
const F_LIBRARY: usize = 11;
const F_CRYPT: usize = 12;
const F_ASH: usize = 13;
const F_ACTIVE: usize = 14;
const F_PREY: usize = 15;
const F_PREDATOR: usize = 16;
pub const F_BLOOD: usize = 17; // a minion's blood or life, a card's or slot's counters, a deck card's copies
const F_CAPACITY: usize = 18;
const F_LOCKED: usize = 19;
const F_TORPOR: usize = 20;
const F_CONTESTED: usize = 21;
const F_TITLED: usize = 22;
const F_ALLY: usize = 23;
const F_BLED: usize = 24;
const F_POLITICAL: usize = 25;
const F_RECRUITED: usize = 26;
const F_EXPELLED: usize = 27;
const F_CORRUPTION: usize = 28;
const F_MARKERS: usize = 29;
const F_MODE: usize = 30;
const F_POSITION: usize = 31;
const F_TURN: usize = 32;
const F_MPA: usize = 33;
const F_HELD: usize = 34;
const F_UNCONTROLLED: usize = 35;
const F_ACTION: usize = 36; // action kind one-hot (context)
const F_LONG: usize = F_ACTION + N_ACTION_KINDS;
const F_ROUND: usize = F_LONG + 1;
const F_POLITICAL_REF: usize = F_ROUND + 1;
const F_BLOOD_HUNT: usize = F_POLITICAL_REF + 1;
const F_STEALTH: usize = F_BLOOD_HUNT + 1;
const F_BLEED_AMOUNT: usize = F_STEALTH + 1;
const F_CALLER: usize = F_BLEED_AMOUNT + 1; // referendum caller, relative one-hot

// The context token's action one-hot slots, reused on the other tokens: the
// terms on the tokens they name, the votes so far on the referendum token.
const F_TERM_POINTS: usize = F_ACTION;
const F_TERM_CHOSEN: usize = F_ACTION + 1;
const F_VOTES_FOR: usize = F_ACTION + 2;
const F_VOTES_AGAINST: usize = F_ACTION + 3;
const R10_VIEWER_VOTED_FOR: usize = F_ACTION + 4;
const R10_VIEWER_VOTED_AGAINST: usize = F_ACTION + 5;
/// Sabbat path one-hot on `T_MINION` (`V5`, `SABBAT_PATHS` order).
const F_PATH: usize = F_ACTION + 4;
const _: () = assert!(R10_VIEWER_VOTED_AGAINST < F_LONG);
const _: () = assert!(F_PATH + zvtes::state::SABBAT_PATHS.len() <= F_LONG);
// An event token's features: the seat that chose (`F_REL`), how far back
// (choices, game turns), then the option's features.
const E_AGE: usize = SEATS;
const E_TURNS: usize = E_AGE + 1;
const E_OPT: usize = E_TURNS + 1;
const _: () = assert!(E_OPT + OPT_F <= TOK_F);

// Option feature offsets.
const O_N: usize = 0;
const O_FAVOR: usize = 1;
const O_MODE: usize = 2;
const O_ZONE: usize = 3;
const O_TITLE: usize = 4;
const O_ACTION: usize = 5; // action kind one-hot
const O7_TARGET_PREY: usize = 20;
const O7_TARGET_PREDATOR: usize = 21;
const O7_TARGET_CROSS: usize = 22;
const O7_UNLOCKED_AFTER: usize = 23;
const O7_BLOCK_REACHES: usize = 24;
const O7_BLOCK_MARGIN: usize = 25;
const O10_EMPTY_UNC: usize = 26;
const O10_STRANDED_CRYPT: usize = 27;
const O9_TARGET_SELF: usize = 28;
const O9_TARGET_OPP: usize = 29;
const O9_POLARITY_MATCH: usize = 30;
const O9_POLARITY_MISMATCH: usize = 31;
const _: () = assert!(O_ACTION + N_ACTION_KINDS <= O7_TARGET_PREY);
const _: () = assert!(O7_BLOCK_MARGIN < O10_EMPTY_UNC);
const _: () = assert!(O10_STRANDED_CRYPT < O9_TARGET_SELF);
const _: () = assert!(O9_POLARITY_MISMATCH < OPT_F);

// `V6` feature offsets reusing unused slots within `TOK_F = 64`, plus `V7`
// tactical/role slots in `64..72` (zero-padded when loading `<= V6` weights):
// `T_CONTEXT` (`6..32`, `34..36`; `F_ACTION` `36..51`, `F_CALLER` `57..63`).
const C6_INTERCEPT: usize = 6;
const C6_BLOCK_REACHES: usize = 7;
const C6_STATE: usize = 8; // 5-way ActionState one-hot (8..13)
const C6_PENDING_NORMAL: usize = 13; // [2] (13..15)
const C6_PENDING_AGG: usize = 15; // [2] (15..17)
const C6_EFF_STRENGTH: usize = 17; // [2] (17..19)
const C6_MANEUVERS: usize = 19; // [2] (19..21)
const C6_PRESSES: usize = 21; // [2] (21..23)
const C6_NO_SCE: usize = 23; // [2] (23..25)
const C6_EVADE: usize = 25; // [2] (25..27)
const C6_STRIKE_DMG: usize = 27; // [2] (27..29)
const C6_STRIKE_AGG: usize = 29; // [2] (29..31)
const C6_HAND_ONLY: usize = 31;
const C6_TURNS_LEFT: usize = 34; // Critic-only
const C6_NEAR_TIMEOUT: usize = 35; // Critic-only
const C7_BLEED_BOUNCED: usize = 64;
const C7_ACTOR_PREY: usize = 65;
const C7_ACTOR_PREDATOR: usize = 66;
const C7_BLEED_LETHAL: usize = 67;
const C7_BLEED_FRAC: usize = 68;
const C7_VIEWER_UNLOCKED: usize = 69;
const C10_ALIVE_SEATS: usize = 70;
const C10_OWN_TURN: usize = 71;
const _: () = assert!(C6_HAND_ONLY < F_TURN);
const _: () = assert!(C6_NEAR_TIMEOUT < F_ACTION);
const _: () = assert!(F_CALLER + SEATS <= C7_BLEED_BOUNCED);
const _: () = assert!(C10_OWN_TURN < TOK_F);

// `T_MINION` (`6..15` unused; `M6_*` in `6..10`, `M8_*` in `10..13`,
// `M10_*` in `13..15`).
const M6_STRENGTH: usize = 6;
const M6_BLEED: usize = 7;
const M6_INTERCEPT: usize = 8;
const M6_VOTES: usize = 9;
const M8_IS_SIDE0: usize = 10;
const M8_IS_SIDE1: usize = 11;
const M8_ATTACHMENT_COUNT: usize = 12;
const M10_WOKEN: usize = 13;
const M10_HUNTS_TO_TORPOR: usize = 14;
const _: () = assert!(M10_HUNTS_TO_TORPOR < F_PREY);

// `T_SLOT` (`6..10` unused)
const S6_DEFICIT: usize = 6;
const S6_CAN_INFLUENCE: usize = 7;
const S6_SELF_DUP: usize = 8;
const S6_TABLE_CONTESTED: usize = 9;

// `T_HAND` (`6..9` unused)
const H6_PLAYABLE_READY: usize = 6;
const H6_PLAYABLE_UNC: usize = 7;
const H6_COPIES: usize = 8;

/// One observation: tokens and options, row by row; with `V3`, the
/// viewer's library and crypt apart (`T_DECK` rows the network pools into
/// the context token, or `T_SEAT[0..N]` in `V6`), empty before; in `V1`–`V5`,
/// `ctx` (`context::LEN`) holds flat seat context; in `V6+`, `ash_ids`
/// (`[A, 3]`), `seat_ctx` (`[N, SEAT_CTX_LEN]`), and `obs_mech`
/// (`[N, MECH_DIM]`) pool ash heaps and per-seat context onto `T_SEAT[0..N]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Obs {
    pub tok_ids: Vec<[i32; TOK_IDS]>,
    pub tok_f: Vec<[f32; TOK_F]>,
    pub opt_ids: Vec<[i32; OPT_IDS]>,
    pub opt_f: Vec<[f32; OPT_F]>,
    pub deck_ids: Vec<[i32; TOK_IDS]>,
    pub deck_f: Vec<[f32; TOK_F]>,
    pub ctx: Vec<f32>,
    pub ash_ids: Vec<[i32; ASH_IDS]>,
    pub seat_ctx: Vec<[f32; crate::context::SEAT_CTX_LEN]>,
    pub obs_mech: Vec<[f32; crate::mech::MECH_DIM]>,
}

/// Token indices of the entities, for pointers (index + 1; 0 = none).
#[derive(Clone)]
struct Index {
    seats: Vec<i32>,
    minions: Vec<i32>,
    cards: Vec<i32>,
    hand: Vec<i32>,
    /// The viewer's uncontrolled slots.
    slots: Vec<i32>,
    /// Every seat's uncontrolled slots (events name another seat's).
    seat_slots: Vec<Vec<i32>>,
}

fn at(v: &[i32], i: usize) -> i32 {
    v.get(i).copied().unwrap_or(0)
}

impl Index {
    fn minion(&self, m: MinionId) -> i32 {
        at(&self.minions, m.index())
    }
    fn card(&self, c: CardId) -> i32 {
        at(&self.cards, c.index())
    }
    fn seat(&self, s: SeatId) -> i32 {
        at(&self.seats, s.index())
    }
    fn target(&self, t: Target) -> i32 {
        match t {
            Target::None => 0,
            Target::Minion(m) => self.minion(m),
            Target::Seat(s) => self.seat(s),
            Target::Uncontrolled(i) => at(&self.slots, i as usize),
            Target::Card(c) => self.card(c),
        }
    }
    fn source(&self, s: AbilitySource) -> i32 {
        match s {
            AbilitySource::Card(c) => self.card(c),
            AbilitySource::Vampire(m) => self.minion(m),
        }
    }
}

fn crypt_id(card: u16) -> i32 {
    if card == HIDDEN {
        V_HIDDEN
    } else {
        assert!((card as usize) < CRYPT.len(), "crypt card {card}");
        V_CRYPT + card as i32
    }
}

fn library_id(card: u16) -> i32 {
    if card == HIDDEN {
        V_HIDDEN
    } else {
        assert!((card as usize) < LIBRARY.len(), "library card {card}");
        V_LIBRARY + card as i32
    }
}

fn minion_id(kind: MinionKind) -> i32 {
    match kind {
        MinionKind::Vampire(c) | MinionKind::Imbued(c) | MinionKind::CryptAlly(c) => crypt_id(c),
        MinionKind::Represented {
            card, crypt: true, ..
        } => crypt_id(card),
        MinionKind::Represented { card, .. }
        | MinionKind::Ally { card, .. }
        | MinionKind::Created { card, .. }
        | MinionKind::GreatBeast { card, .. }
        | MinionKind::Fury { card, .. }
        | MinionKind::Token { card, .. } => library_id(card),
    }
}

/// The viewer-relative seat: 0 the viewer, 1 the next seat clockwise, …
fn rel(st: &GameState, viewer: SeatId, s: SeatId) -> usize {
    let n = st.seats.len();
    (s.index() + n - viewer.index()) % n
}

fn flag(b: bool) -> f32 {
    b as u8 as f32
}

fn minion_meets_traits(st: &GameState, m: MinionId, c: u16) -> bool {
    let lib = &LIBRARY[c as usize];
    if !lib.clans.is_empty()
        && !st.minions[m.index()]
            .clan()
            .is_some_and(|cl| lib.clans.contains(&cl))
    {
        return false;
    }
    if let Some(p) = lib.path {
        if st.minions[m.index()].path() != Some(p) {
            return false;
        }
    }
    true
}

fn minion_meets_card(st: &GameState, m: MinionId, c: u16) -> bool {
    if !minion_meets_traits(st, m, c) {
        return false;
    }
    let lib = &LIBRARY[c as usize];
    if lib.disciplines.is_empty() {
        return true;
    }
    if lib.modes.is_empty() {
        return lib
            .disciplines
            .iter()
            .any(|&d| st.discipline_level(m, d) > 0);
    }
    lib.modes.iter().any(|md| {
        md.tags.iter().all(|&tag| {
            let lower = tag.to_ascii_lowercase();
            if !zvtes::cards::is_discipline(&lower) {
                return true;
            }
            let need = if tag.bytes().any(|b| b.is_ascii_uppercase()) {
                2
            } else {
                1
            };
            st.discipline_level(m, &lower) >= need
        })
    })
}

fn crypt_meets_card(crypt_idx: u16, c: u16) -> bool {
    let lib = &LIBRARY[c as usize];
    let card = &CRYPT[crypt_idx as usize];
    if !lib.clans.is_empty() && !lib.clans.contains(&card.clan) {
        return false;
    }
    if let Some(p) = lib.path {
        if card.path != Some(p) {
            return false;
        }
    }
    if lib.disciplines.is_empty() {
        return true;
    }
    let level = |d: &str| -> u8 {
        let mut best = 0u8;
        for &cd in card.disciplines {
            if cd.eq_ignore_ascii_case(d) {
                best = best.max(if cd.bytes().any(|b| b.is_ascii_uppercase()) {
                    2
                } else {
                    1
                });
            }
        }
        best
    };
    if lib.modes.is_empty() {
        return lib.disciplines.iter().any(|&d| level(d) > 0);
    }
    lib.modes.iter().any(|md| {
        md.tags.iter().all(|&tag| {
            let lower = tag.to_ascii_lowercase();
            if !zvtes::cards::is_discipline(&lower) {
                return true;
            }
            let need = if tag.bytes().any(|b| b.is_ascii_uppercase()) {
                2
            } else {
                1
            };
            level(&lower) >= need
        })
    })
}

fn static_req_holds(
    st: &GameState,
    seat: SeatId,
    actor: Option<MinionId>,
    req: zvtes::cards::Requirement,
) -> bool {
    use zvtes::cards::Requirement as R;
    match req {
        R::AnyOf(alts) => alts
            .iter()
            .any(|reqs| reqs.iter().all(|&r| static_req_holds(st, seat, actor, r))),
        R::ControlsReadyTitled(_)
        | R::ControlsReadySect(_)
        | R::ControlsReadyOfSect(_, _)
        | R::ControlsReadyClan(_, _)
        | R::ControlsReadyOnPath(_, _)
        | R::ControlsReadyVampires(_)
        | R::ControlsReadyImbued
        | R::ControlsReadyBlackHand
        | R::ControlsReadySeraph
        | R::ControlsReadySectCapacityAtLeast(_, _) => {
            zvtes::cards::holds(req, st, seat, actor, None, None, None, None, true)
        }
        R::ActorVampire
        | R::ActorImbued
        | R::ActorCryptVampire
        | R::ActorClan(_)
        | R::ActorNotClan(_)
        | R::ActorSectIn(_)
        | R::ActorTitleIn(_)
        | R::ActorTitleNotIn(_)
        | R::ActorClaimsTitleIn(_)
        | R::ActorUntitled
        | R::ActorCapacityAtLeast(_)
        | R::ActorCapacityAtMost(_)
        | R::ActorBlackHand
        | R::ActorNotBlackHand
        | R::ActorSeraph
        | R::ActorInfernal
        | R::ActorHasDiscipline(_)
        | R::ActorHasSuperior
        | R::ActorAllyOf(_)
        | R::ActorAllyCard(_)
        | R::ActorMonster
        | R::ActorRedList => {
            actor.is_some()
                && zvtes::cards::holds(req, st, seat, actor, None, None, None, None, true)
        }
        _ => true,
    }
}

fn hand_playability(st: &GameState, seat: SeatId, card: u16, v: Version) -> (bool, bool) {
    if (card as usize) >= LIBRARY.len() {
        return (false, false);
    }
    let lib = &LIBRARY[card as usize];
    let unc_ok = st.seats[seat.index()].uncontrolled.iter().any(|slot| {
        slot.card != HIDDEN
            && slot.card != CREATED
            && (slot.card as usize) < CRYPT.len()
            && crypt_meets_card(slot.card, card)
    });
    if v >= Version::V8 {
        // Pool <= 0 under `defer_oust` still allows zero-cost cards.
        let pcost = zvtes::cards::pool_cost(st, seat, card, Target::None);
        if pcost > 0 && pcost > st.seats[seat.index()].pool {
            return (false, unc_ok);
        }
        if let Some(def) = zvtes::cards::lookup(card) {
            let has_traits =
                !lib.clans.is_empty() || !lib.disciplines.is_empty() || lib.path.is_some();
            let ready_ok = def.modes.iter().enumerate().any(|(mi, md)| {
                use zvtes::cards::{Actor, Requirement as R, TargetKind};
                if matches!(md.actor, Actor::Methuselah | Actor::Controller) {
                    if !md
                        .requires
                        .iter()
                        .all(|&r| static_req_holds(st, seat, None, r))
                    {
                        return false;
                    }
                    if has_traits
                        && !st
                            .minions_of(seat)
                            .filter(|&m| st.minions[m.index()].ready())
                            .any(|m| minion_meets_card(st, m, card))
                    {
                        return false;
                    }
                    if let Some(ts) = md.target {
                        match ts.kind {
                            TargetKind::Minion if ts.filter.contains(&R::Controlled) => {
                                let in_torpor = ts.filter.contains(&R::TargetInTorpor);
                                let want_ready = ts.filter.contains(&R::ActorReady);
                                let want_vamp = ts.filter.contains(&R::TargetVampire);
                                let want_imb = ts.filter.contains(&R::TargetImbued);
                                if !st.minions_of(seat).any(|m| {
                                    let mn = &st.minions[m.index()];
                                    (if in_torpor {
                                        mn.in_torpor
                                    } else if want_ready {
                                        mn.ready()
                                    } else {
                                        true
                                    }) && (!want_vamp || mn.is_vampire())
                                        && (!want_imb || mn.is_imbued())
                                }) {
                                    return false;
                                }
                            }
                            TargetKind::Uncontrolled
                                if st.seats[seat.index()].uncontrolled.is_empty() =>
                            {
                                return false;
                            }
                            _ => {}
                        }
                    }
                    true
                } else {
                    let torpor_actor = md.requires.contains(&R::ActorInTorpor);
                    st.minions_of(seat).any(|m| {
                        let mn = &st.minions[m.index()];
                        (if torpor_actor {
                            mn.in_torpor
                        } else {
                            mn.ready()
                        }) && minion_meets_traits(st, m, card)
                            && zvtes::cards::has_disciplines(st, m, card, mi)
                            && md
                                .requires
                                .iter()
                                .all(|&r| static_req_holds(st, seat, Some(m), r))
                    })
                }
            });
            return (ready_ok, unc_ok);
        }
    }
    let ready_ok = if (lib.types.contains(&CardType::Master)
        || lib.types.contains(&CardType::Event))
        && lib.clans.is_empty()
        && lib.disciplines.is_empty()
        && lib.path.is_none()
    {
        true
    } else {
        st.minions_of(seat)
            .filter(|&m| st.minions[m.index()].ready())
            .any(|m| minion_meets_card(st, m, card))
    };
    (ready_ok, unc_ok)
}

/// True if another seat publicly has a copy of unique crypt `card` in play or
/// in a public banished slot (never reads opponents' face-down uncontrolled).
fn table_contested_unique(st: &GameState, owner: SeatId, card: u16) -> bool {
    if card == HIDDEN || card == CREATED || (card as usize) >= CRYPT.len() {
        return false;
    }
    let c = &CRYPT[card as usize];
    if !c.unique || zvtes::cards::prints(card, zvtes::cards::Stat::NeverContested) {
        return false;
    }
    let name = c.name;
    let in_play = st
        .minions
        .iter()
        .any(|m| m.in_play && m.owner != owner && m.name() == name);
    if in_play {
        return true;
    }
    st.seats
        .iter()
        .enumerate()
        .filter(|&(s, _)| SeatId(s as u8) != owner)
        .any(|(_, seat)| {
            seat.uncontrolled.iter().any(|u| {
                u.banished.is_some()
                    && u.card != HIDDEN
                    && u.card != CREATED
                    && (u.card as usize) < CRYPT.len()
                    && CRYPT[u.card as usize].name == name
            })
        })
}

/// Public per-seat copy-weighted `observed_mech` (`[N, MECH_DIM]`) over each
/// seat's ash library cards and owned in-play `T_CARD`s, in relative order.
fn observed_mech(st: &GameState, viewer: SeatId) -> Vec<[f32; crate::mech::MECH_DIM]> {
    let table = crate::mech::vocab_mech();
    let n = st.seats.len();
    let mut out = vec![[0.0f32; crate::mech::MECH_DIM]; n];
    for (k, dst) in out.iter_mut().enumerate() {
        let s = SeatId(((viewer.index() + k) % n) as u8);
        for &c in &st.seats[s.index()].ash {
            if (c as usize) < LIBRARY.len() {
                let row = &table[V_LIBRARY as usize + c as usize];
                for (a, &b) in dst.iter_mut().zip(row) {
                    *a += b / 10.0;
                }
            }
        }
    }
    for c in &st.cards {
        if c.in_play && (c.card as usize) < LIBRARY.len() {
            let k = rel(st, viewer, c.owner);
            let row = &table[V_LIBRARY as usize + c.card as usize];
            for (a, &b) in out[k].iter_mut().zip(row) {
                *a += b / 10.0;
            }
        }
    }
    out
}

fn push_deck_rows(o: &mut Obs, st: &GameState, seat: SeatId, rel_seat: usize, v: Version) {
    let s = &st.seats[seat.index()];
    for (cards, crypt) in [(&s.library, false), (&s.crypt, true)] {
        let mut left = std::collections::BTreeMap::new();
        for &c in cards {
            *left.entry(c).or_insert(0u32) += 1;
        }
        for (c, n) in left {
            let mut f = [0.0; TOK_F];
            f[F_REL + rel_seat.min(SEATS - 1)] = 1.0;
            f[F_BLOOD] = n as f32 / 10.0;
            let id = if crypt {
                f[F_CAPACITY] = CRYPT[c as usize].capacity as f32 / 11.0;
                crypt_id(c)
            } else {
                library_id(c)
            };
            let rel_id = if v >= Version::V6 { rel_seat as i32 } else { 0 };
            if v >= Version::V3 {
                o.deck_ids.push([T_DECK, id, rel_id, 0]);
                o.deck_f.push(f);
            } else {
                o.tok_ids.push([T_DECK, id, 0, 0]);
                o.tok_f.push(f);
            }
        }
    }
}

/// Encode `req` as `req.seat` sees it.
pub fn encode(e: &Engine, req: &DecisionRequest, v: Version) -> Obs {
    encode_as(e, req, req.seat, v, false)
}

/// The omniscient critic's encoding (training only, DESIGN §5 "asymmetric
/// critic"): `encode`'s tokens plus every other Methuselah's hand (hand
/// tokens of their relative seat) and face-down uncontrolled vampires face
/// up. The policy never sees it.
pub fn encode_critic(e: &Engine, req: &DecisionRequest, v: Version) -> Obs {
    encode_as(e, req, req.seat, v, true)
}

/// Omniscient critic encoding rotated to an arbitrary `viewer` seat (for
/// perspective randomization on sidecar snapshots).
pub fn encode_critic_as(e: &Engine, req: &DecisionRequest, viewer: SeatId, v: Version) -> Obs {
    encode_as(e, req, viewer, v, true)
}

fn encode_as(
    e: &Engine,
    req: &DecisionRequest,
    viewer: SeatId,
    v: Version,
    omniscient: bool,
) -> Obs {
    let st = &e.state;
    let clans = zvtes::referendum::clans();
    let political = e
        .referendum()
        .filter(|r| matches!(r.kind, zvtes::referendum::RefKind::Political));
    let terms = political.map(|r| &r.terms);
    let card_v = |c: CardId| library_id(st.cards[c.index()].card);
    let mut o = Obs::default();
    let mut ix = Index {
        seats: vec![0; st.seats.len()],
        minions: vec![0; st.minions.len()],
        cards: vec![0; st.cards.len()],
        hand: Vec::new(),
        slots: Vec::new(),
        seat_slots: vec![Vec::new(); st.seats.len()],
    };
    let push = |o: &mut Obs, ids: [i32; TOK_IDS], f: [f32; TOK_F]| {
        o.tok_ids.push(ids);
        o.tok_f.push(f);
        o.tok_ids.len() as i32
    };

    // Seats, in relative order.
    for k in 0..st.seats.len() {
        let s = SeatId(((viewer.index() + k) % st.seats.len()) as u8);
        let seat = &st.seats[s.index()];
        let mut f = [0.0; TOK_F];
        f[F_REL + k.min(SEATS - 1)] = 1.0;
        f[F_POOL] = seat.pool as f32 / 30.0;
        f[F_OUSTED] = flag(seat.ousted);
        f[F_VPS] = seat.half_vps as f32 / 10.0;
        f[F_EDGE] = flag(seat.has_edge);
        f[F_HAND] = seat.hand.len() as f32 / 10.0;
        f[F_LIBRARY] = seat.library.len() as f32 / 80.0;
        f[F_CRYPT] = seat.crypt.len() as f32 / 12.0;
        f[F_ASH] = (seat.ash.len() + seat.ash_crypt.len()) as f32 / 40.0;
        f[F_ACTIVE] = flag(st.active == s);
        f[F_PREY] = flag(!seat.ousted && s != viewer && st.prey(viewer) == s);
        f[F_PREDATOR] = flag(!seat.ousted && s != viewer && st.predator(viewer) == s);
        f[F_TURN] = st.turn as f32 / 100.0;
        f[F_MPA] = (seat.mpa + seat.dpa) as f32 / 3.0;
        f[F_HELD] = seat.held.total() as f32 / 5.0;
        f[F_UNCONTROLLED] = seat.uncontrolled.len() as f32 / 6.0;
        if v >= Version::V3 {
            // The face-down vampires' counters (public), their slots no
            // tokens.
            let hidden: u32 = (seat.uncontrolled.iter())
                .filter(|slot| !(omniscient || s == viewer || slot.banished.is_some()))
                .map(|slot| slot.counters as u32)
                .sum();
            f[F_BLOOD] = hidden as f32 / 20.0;
        }
        if let Some(t) = terms {
            let points: u32 = (t.alloc.iter().chain(&t.realloc))
                .filter(|&&(to, _)| to == s)
                .map(|&(_, n)| n as u32)
                .sum();
            f[F_TERM_POINTS] = points as f32 / 5.0;
            f[F_TERM_CHOSEN] = flag(t.chosen == Some(s) || t.seats.contains(&s));
        }
        ix.seats[s.index()] = push(&mut o, [T_SEAT, 0, 0, 0], f);
    }

    // Minions in play (contested ones included: face down, identity public).
    let (combat_sides, attach_counts) = if v >= Version::V8 {
        let sides = e
            .combat()
            .map(|c| (c.combatant_side(0).minion, c.combatant_side(1).minion));
        let mut counts = vec![0u16; st.minions.len()];
        for c in &st.cards {
            if c.in_play {
                if let Some(m) = c.bearer() {
                    counts[m.index()] += 1;
                }
            }
        }
        (sides, counts)
    } else {
        (None, Vec::new())
    };
    for (i, m) in st.minions.iter().enumerate() {
        if !m.in_play {
            continue;
        }
        let id = MinionId(i as u32);
        let mut f = [0.0; TOK_F];
        f[F_REL + rel(st, viewer, m.owner).min(SEATS - 1)] = 1.0;
        f[F_BLOOD] = m.blood as f32 / 10.0;
        f[F_CAPACITY] = st.capacity_of(id).unwrap_or(0) as f32 / 11.0;
        f[F_LOCKED] = flag(m.locked);
        // Incapacitated: an imbued's torpor (no schema change).
        f[F_TORPOR] = flag(m.in_torpor || m.incapacitated);
        // Out of play (Descent into Darkness) shares the face-down flag; a
        // two-player contest in play, the contest's.
        f[F_CONTESTED] =
            flag(m.contested || m.contested_in_play || m.title_contested || m.out_of_play);
        f[F_TITLED] = flag(m.is_vampire() && st.title_of(id) != Title::None);
        f[F_ALLY] = flag(!m.is_vampire());
        f[F_TERM_CHOSEN] = flag(terms.is_some_and(|t| t.minions.contains(&id)));
        f[F_BLED] = flag(m.bled_this_turn);
        f[F_POLITICAL] = flag(m.political_this_turn);
        f[F_RECRUITED] = flag(m.recruited);
        f[F_EXPELLED] = flag(m.is_expelled());
        f[F_CORRUPTION] = m.corruption.iter().map(|&(_, n)| n as f32).sum::<f32>() / 5.0;
        f[F_MARKERS] = (m.hostage + m.nightmare + m.torture + u8::from(m.disease)) as f32 / 5.0;
        if v >= Version::V5 {
            if let Some(path) = m.path() {
                if let Some(p) = zvtes::state::SABBAT_PATHS.iter().position(|&s| s == path) {
                    f[F_PATH + p] = 1.0;
                }
            }
        }
        if v >= Version::V6 {
            f[M6_STRENGTH] = crate::context::live_strength(st, id) as f32 / 6.0;
            f[M6_BLEED] = crate::context::live_bleed(st, id) as f32 / 5.0;
            f[M6_INTERCEPT] = crate::context::live_intercept(st, id) as f32 / 4.0;
            f[M6_VOTES] = st.votes_held(id) as f32 / 4.0;
        }
        if v >= Version::V7 {
            let owner = m.owner;
            let live = !st.seats[owner.index()].ousted && owner != viewer;
            f[F_PREY] = flag(live && st.prey(viewer) == owner);
            f[F_PREDATOR] = flag(live && st.predator(viewer) == owner);
        }
        if v >= Version::V8 {
            if let Some((s0, s1)) = combat_sides {
                f[M8_IS_SIDE0] = flag(s0 == id);
                f[M8_IS_SIDE1] = flag(s1 == id);
            }
            f[M8_ATTACHMENT_COUNT] = attach_counts[i] as f32 / 4.0;
        }
        if v >= Version::V10 {
            f[M10_WOKEN] = flag(e.action().is_some_and(|a| a.woken.contains(&id)));
            f[M10_HUNTS_TO_TORPOR] = flag(st.hunts_to_torpor(id).is_some());
        }
        ix.minions[i] = push(&mut o, [T_MINION, minion_id(m.kind), 0, 0], f);
    }

    // The viewer's hand, as `Choice::Play` indexes it (with Fleshforge
    // Chamber's cards).
    let vhand = e.virtual_hand(viewer);
    for (k, &(card, _)) in vhand.iter().enumerate() {
        let mut f = [0.0; TOK_F];
        f[F_REL] = 1.0;
        f[F_POSITION] = k as f32 / 10.0;
        if v >= Version::V6 {
            let (pr, pu) = hand_playability(st, viewer, card, v);
            let copies = vhand.iter().filter(|&&(c, _)| c == card).count();
            f[H6_PLAYABLE_READY] = flag(pr);
            f[H6_PLAYABLE_UNC] = flag(pu);
            f[H6_COPIES] = copies as f32 / 4.0;
        }
        let t = push(&mut o, [T_HAND, library_id(card), 0, 0], f);
        ix.hand.push(t);
    }
    if omniscient {
        for s in 0..st.seats.len() {
            let seat = SeatId(s as u8);
            if seat == viewer {
                continue;
            }
            let hand = &st.seats[s].hand;
            for (k, &card) in hand.iter().enumerate() {
                let mut f = [0.0; TOK_F];
                f[F_REL + rel(st, viewer, seat).min(SEATS - 1)] = 1.0;
                f[F_POSITION] = k as f32 / 10.0;
                if v >= Version::V6 {
                    let (pr, pu) = hand_playability(st, seat, card, v);
                    let copies = hand.iter().filter(|&&c| c == card).count();
                    f[H6_PLAYABLE_READY] = flag(pr);
                    f[H6_PLAYABLE_UNC] = flag(pu);
                    f[H6_COPIES] = copies as f32 / 4.0;
                }
                push(&mut o, [T_HAND, library_id(card), 0, 0], f);
            }
        }
    }

    // Cards in play, then their hosts as pointers (a host is a minion,
    // indexed above).
    for (i, c) in st.cards.iter().enumerate() {
        if !c.in_play {
            continue;
        }
        let id = CardId(i as u32);
        let mut f = [0.0; TOK_F];
        let ctrl = st.card_controller(id);
        f[F_REL + rel(st, viewer, ctrl).min(SEATS - 1)] = 1.0;
        if v >= Version::V7 {
            let live = !st.seats[ctrl.index()].ousted && ctrl != viewer;
            f[F_PREY] = flag(live && st.prey(viewer) == ctrl);
            f[F_PREDATOR] = flag(live && st.predator(viewer) == ctrl);
        }
        f[F_BLOOD] = c.counters as f32 / 10.0;
        f[F_LOCKED] = flag(c.locked);
        f[F_CONTESTED] = flag(c.contested || c.out_of_play);
        f[F_MODE] = c.mode as f32;
        f[F_MARKERS] = flag(c.effect_only);
        if let Some(t) = terms {
            f[F_TERM_CHOSEN] = flag(t.cards.contains(&id));
            let points: u32 = (t.card_alloc.iter())
                .filter(|&&(to, _)| to == id)
                .map(|&(_, n)| n as u32)
                .sum();
            f[F_TERM_POINTS] = points as f32 / 5.0;
        }
        let host = c.bearer().map_or(0, |m| ix.minion(m));
        ix.cards[i] = push(&mut o, [T_CARD, library_id(c.card), host, 0], f);
    }

    // Uncontrolled regions: the viewer's vampires face up to them, the
    // others' face down but a banished one.
    for s in 0..st.seats.len() {
        let seat = SeatId(s as u8);
        for (k, slot) in st.seats[s].uncontrolled.iter().enumerate() {
            let seen = omniscient || seat == viewer || slot.banished.is_some();
            if v >= Version::V3 && !seen {
                ix.seat_slots[s].push(0);
                continue;
            }
            let mut f = [0.0; TOK_F];
            f[F_REL + rel(st, viewer, seat).min(SEATS - 1)] = 1.0;
            f[F_BLOOD] = slot.counters as f32 / 10.0;
            f[F_POSITION] = k as f32 / 10.0;
            if seen && slot.card != HIDDEN {
                let cap = st.slot_vampire(seat, k).0;
                f[F_CAPACITY] = cap as f32 / 11.0;
                if v >= Version::V6 {
                    let self_dup = slot.card != CREATED
                        && (slot.card as usize) < CRYPT.len()
                        && st.controls_copy(seat, slot.card);
                    let contested = table_contested_unique(st, seat, slot.card);
                    f[S6_DEFICIT] = cap.saturating_sub(slot.counters) as f32 / 11.0;
                    f[S6_CAN_INFLUENCE] = flag(slot.counters >= cap && !self_dup);
                    f[S6_SELF_DUP] = flag(self_dup);
                    f[S6_TABLE_CONTESTED] = flag(contested);
                }
            }
            // A banished vampire is its arena entry (a created one has no
            // crypt card: `CREATED`).
            let card = match &slot.banished {
                Some(b) => minion_id(st.minions[b.minion.index()].kind),
                None if seen => crypt_id(slot.card),
                None => V_HIDDEN,
            };
            let t = push(&mut o, [T_SLOT, card, 0, 0], f);
            if seat == viewer {
                ix.slots.push(t);
            }
            ix.seat_slots[s].push(t);
        }
    }

    // What remains of the viewer's own library and crypt (and every seat's
    // in `V6` omniscient Critic): a row per card, with its copies.
    if v >= Version::V6 && omniscient {
        let n_seats = st.seats.len();
        for k in 0..n_seats {
            let s = SeatId(((viewer.index() + k) % n_seats) as u8);
            if !st.seats[s.index()].ousted {
                push_deck_rows(&mut o, st, s, k, v);
            }
        }
    } else {
        push_deck_rows(&mut o, st, viewer, 0, v);
    }

    // The political referendum: its card and the votes so far (the terms
    // are on the tokens they name, above).
    if let Some(r) = political {
        {
            let card = e.action().map_or(0, |a| match (a.card, a.source) {
                (Some(play), _) => library_id(play.card),
                (None, Some(zvtes::cards::AbilitySource::Card(c))) => card_v(c),
                (None, Some(zvtes::cards::AbilitySource::Vampire(m))) => {
                    minion_id(st.minions[m.index()].kind)
                }
                (None, None) => 0,
            });
            let (yes, no) = r.tally(st);
            let mut f = [0.0; TOK_F];
            f[F_VOTES_FOR] = yes as f32 / 5.0;
            f[F_VOTES_AGAINST] = no as f32 / 5.0;
            if v >= Version::V10 {
                let (mut v_for, mut v_against) = (false, false);
                for rec in &r.records {
                    if !rec.canceled && rec.by_methuselah() && rec.seat == viewer {
                        if rec.favor {
                            v_for = true;
                        } else {
                            v_against = true;
                        }
                    }
                }
                f[R10_VIEWER_VOTED_FOR] = flag(v_for);
                f[R10_VIEWER_VOTED_AGAINST] = flag(v_against);
            }
            push(&mut o, [T_REFERENDUM, card, 0, 0], f);
            if let Some(clan) = r.terms.clan {
                let k = clans.iter().position(|&c| c == clan).expect("a clan");
                push(
                    &mut o,
                    [T_REFERENDUM, V_CLAN + k as i32, 0, 0],
                    [0.0; TOK_F],
                );
            }
        }
    }

    if v != Version::V1 {
        // Ash heaps: tokens in `V2`–`V5`, packed `ash_ids` (`[rel, vid, n]`)
        // pooled out of self-attention onto `T_SEAT[0..N]` in `V6`.
        for s in 0..st.seats.len() {
            let seat = &st.seats[s];
            let rel_s = rel(st, viewer, SeatId(s as u8)).min(SEATS - 1);
            for (cards, crypt) in [(&seat.ash, false), (&seat.ash_crypt, true)] {
                let mut heap = std::collections::BTreeMap::new();
                for &c in cards {
                    *heap.entry(c).or_insert(0u32) += 1;
                }
                for (c, n) in heap {
                    let id = if crypt { crypt_id(c) } else { library_id(c) };
                    if v >= Version::V6 {
                        o.ash_ids.push([rel_s as i32, id, n as i32]);
                    } else {
                        let mut f = [0.0; TOK_F];
                        f[F_REL + rel_s] = 1.0;
                        f[F_BLOOD] = n as f32 / 4.0;
                        push(&mut o, [T_ASH, id, 0, 0], f);
                    }
                }
            }
        }
        // The last public choices, oldest first: each as the option it
        // was, pointing at the tokens it named that are still here.
        // Two pointers: the actor (else the card or minion the choice
        // names) and the target.
        let n = e.history.len();
        let mut evix = ix.clone();
        evix.hand.clear();
        for (k, ev) in e.history.iter().enumerate() {
            evix.slots.clone_from(&ix.seat_slots[ev.seat.index()]);
            let (ids, of) = option(e, ev.seat, &evix, &clans, &ev.choice, ev.card, v, true, 0);
            let mut f = [0.0; TOK_F];
            f[F_REL + rel(st, viewer, ev.seat).min(SEATS - 1)] = 1.0;
            f[E_AGE] = (n - k) as f32 / zvtes::game::HISTORY as f32;
            f[E_TURNS] = st.turn.saturating_sub(ev.turn) as f32 / 10.0;
            f[E_OPT..E_OPT + OPT_F].copy_from_slice(&of);
            let (a, b) = if v >= Version::V8
                && matches!(
                    ev.choice,
                    Choice::UseAbility {
                        source: AbilitySource::Card(_),
                        ..
                    }
                )
                && ids[2] != 0
            {
                if ids[4] != 0 {
                    (ids[2], ids[4])
                } else if ids[3] != 0 {
                    (ids[3], ids[2])
                } else {
                    (ids[2], 0)
                }
            } else {
                let a = if ids[3] != 0 { ids[3] } else { ids[2] };
                (a, ids[4])
            };
            push(&mut o, [T_EVENT + ids[0], ids[1], a, b], f);
        }
    }
    if v >= Version::V4 {
        // The cards revealed to all, oldest first: whose, how far back.
        let n = e.reveals.len();
        for (k, &(turn, r)) in e.reveals.iter().enumerate() {
            let mut f = [0.0; TOK_F];
            f[F_REL + rel(st, viewer, r.seat).min(SEATS - 1)] = 1.0;
            f[E_AGE] = (n - k) as f32 / zvtes::game::REVEALS as f32;
            f[E_TURNS] = st.turn.saturating_sub(turn) as f32 / 10.0;
            let id = if r.crypt {
                crypt_id(r.card)
            } else {
                library_id(r.card)
            };
            push(&mut o, [T_REVEAL, id, 0, 0], f);
        }
    }
    if v >= Version::V6 {
        // Redacted public action card in flight (matches `TableView`).
        if let Some(a) = e.action() {
            let active_card = if a.lobby.is_some() && !a.named_played {
                a.lobby.as_ref()
            } else {
                a.card.as_ref()
            };
            if let Some(p) = active_card {
                let mut f = [0.0; TOK_F];
                f[F_REL + rel(st, viewer, a.seat).min(SEATS - 1)] = 1.0;
                f[F_MODE] = p.mode as f32;
                let act_ptr = ix.minion(a.acting);
                let tgt_ptr = ix.target(p.target);
                push(
                    &mut o,
                    [T_ACTION_CARD, library_id(p.card), act_ptr, tgt_ptr],
                    f,
                );
            }
        }
    }

    // The context: window, action, combat, referendum.
    let mut f = [0.0; TOK_F];
    let (mut a_ptr, mut b_ptr) = (0, 0);
    f[F_TURN] = st.turn as f32 / 100.0;
    if let Some(left) = e.influence_transfers_left().filter(|_| v >= Version::V3) {
        f[F_MPA] = left as f32 / 4.0;
    }
    if v >= Version::V6 && omniscient {
        let rem = e.time_limit.saturating_sub(st.turn);
        f[C6_TURNS_LEFT] = rem as f32 / 90.0;
        f[C6_NEAR_TIMEOUT] = flag(rem <= 10);
    }
    let viewer_unlocked = if v >= Version::V7 {
        let u = st
            .minions_of(viewer)
            .filter(|&m| st.minions[m.index()].ready() && !st.minions[m.index()].locked)
            .count();
        f[C7_VIEWER_UNLOCKED] = u as f32 / 4.0;
        u
    } else {
        0
    };
    if v >= Version::V10 {
        let alive = st.seats.iter().filter(|s| !s.ousted).count();
        f[C10_ALIVE_SEATS] = alive as f32 / 5.0;
        f[C10_OWN_TURN] = flag(st.active == viewer);
    }
    if let Some(a) = e.action() {
        f[F_ACTION + action_slot(a.kind)] = 1.0;
        if let Some(t) = a.bleed_target {
            f[F_REL + rel(st, viewer, t).min(SEATS - 1)] = 1.0;
        }
        let stealth = a.stealth(st);
        let bleed = a.bleed_amount(st);
        f[F_STEALTH] = stealth as f32 / 5.0;
        f[F_BLEED_AMOUNT] = bleed as f32 / 5.0;
        a_ptr = ix.minion(a.acting);
        if v >= Version::V7 {
            let act_live = !st.seats[a.seat.index()].ousted && a.seat != viewer;
            f[C7_ACTOR_PREY] = flag(act_live && st.prey(viewer) == a.seat);
            f[C7_ACTOR_PREDATOR] = flag(act_live && st.predator(viewer) == a.seat);
            if let Some(t) = a.bleed_target {
                f[C7_BLEED_BOUNCED] = flag(t != st.prey(a.seat));
                let target_seat = &st.seats[t.index()];
                if !target_seat.ousted && bleed > 0 {
                    f[C7_BLEED_LETHAL] = flag(i32::from(bleed) >= target_seat.pool);
                    f[C7_BLEED_FRAC] = (bleed as f32 / target_seat.pool.max(1) as f32).min(2.0);
                }
            }
        }
        if v >= Version::V6 {
            let directed = a.directed_seats(st);
            for s in 0..st.seats.len() {
                let sid = SeatId(s as u8);
                if directed.contains(sid) {
                    f[F_REL + rel(st, viewer, sid).min(SEATS - 1)] = 1.0;
                }
            }
            match a.state {
                ActionState::Open => f[C6_STATE] = 1.0,
                ActionState::Attempt(m) => {
                    let ic = a.intercept_of(st, m);
                    f[C6_INTERCEPT] = ic as f32 / 5.0;
                    f[C6_BLOCK_REACHES] = flag(ic >= stealth);
                    f[C6_STATE + 1] = 1.0;
                }
                ActionState::Blocked(m) => {
                    let ic = a.intercept_of(st, m);
                    f[C6_INTERCEPT] = ic as f32 / 5.0;
                    f[C6_BLOCK_REACHES] = flag(ic >= stealth);
                    f[C6_STATE + 2] = 1.0;
                }
                ActionState::Declined => f[C6_STATE + 3] = 1.0,
                ActionState::WouldSucceed => f[C6_STATE + 4] = 1.0,
                _ => {}
            }
            if e.combat().is_none() && e.referendum().is_none() {
                let active_card = if a.lobby.is_some() && !a.named_played {
                    a.lobby.as_ref()
                } else {
                    a.card.as_ref()
                };
                b_ptr = match a.state {
                    ActionState::Attempt(m) | ActionState::Blocked(m) => ix.minion(m),
                    _ => a
                        .torpor_target
                        .map(|m| ix.minion(m))
                        .filter(|&p| p > 0)
                        .or_else(|| Some(ix.target(a.target)).filter(|&p| p > 0))
                        .or_else(|| active_card.map(|p| ix.target(p.target)).filter(|&p| p > 0))
                        .or_else(|| a.combat_target(st).map(|m| ix.minion(m)))
                        .unwrap_or(0),
                };
            }
        }
    }
    if let Some(c) = e.combat() {
        let range = if v >= Version::V6 {
            c.combat_range()
        } else {
            c.range
        };
        f[F_LONG] = flag(range == Range::Long);
        f[F_ROUND] = c.round as f32 / 5.0;
        if v >= Version::V6 {
            let s0 = c.combatant_side(0);
            let s1 = c.combatant_side(1);
            a_ptr = ix.minion(s0.minion);
            b_ptr = ix.minion(s1.minion);
            for i in 0..2 {
                let side = c.combatant_side(i);
                f[C6_PENDING_NORMAL + i] = side.pending.normal as f32 / 6.0;
                f[C6_PENDING_AGG + i] = side.pending.aggravated as f32 / 4.0;
                f[C6_EFF_STRENGTH + i] = c.combatant_strength_now(st, e.action(), i) as f32 / 6.0;
                f[C6_MANEUVERS + i] = side.maneuvers as f32 / 3.0;
                f[C6_PRESSES + i] = side.presses as f32 / 3.0;
                f[C6_NO_SCE + i] =
                    flag(side.no_combat_ends_combat || side.no_combat_ends_round == Some(c.round));
                if side.chosen {
                    if let Some(k) = side.strike {
                        match k {
                            StrikeKind::Dodge => f[C6_EVADE + i] = -1.0,
                            StrikeKind::CombatEnds { .. } => f[C6_EVADE + i] = 1.0,
                            _ => {}
                        }
                        let standing = c.second_swap.as_ref().is_none_or(|sw| sw.0 != i);
                        if standing && side.strike_at.is_none() && !side.strike_at_second {
                            if let Some(hit) = c.strike_told(st, e.action(), i, k) {
                                f[C6_STRIKE_DMG + i] = hit.n as f32 / 6.0;
                                f[C6_STRIKE_AGG + i] = flag(hit.aggravated);
                            }
                        }
                    }
                }
            }
            f[C6_HAND_ONLY] = flag(c.only_hand_strikes);
        } else {
            a_ptr = ix.minion(c.sides[0].minion);
            b_ptr = ix.minion(c.sides[1].minion);
        }
    }
    if let Some(r) = e.referendum() {
        f[F_CALLER + rel(st, viewer, r.caller).min(SEATS - 1)] = 1.0;
        let in_combat = v >= Version::V6 && e.combat().is_some();
        match r.kind {
            zvtes::referendum::RefKind::Political => f[F_POLITICAL_REF] = 1.0,
            zvtes::referendum::RefKind::BloodHunt { diablerist } => {
                f[F_BLOOD_HUNT] = 1.0;
                if !in_combat {
                    b_ptr = ix.minion(diablerist);
                }
            }
        }
        if let Some(m) = r.calling {
            if !in_combat {
                b_ptr = ix.minion(m);
            }
        }
    }
    let window = V_WINDOW + req.window as i32;
    push(&mut o, [T_CONTEXT, window, a_ptr, b_ptr], f);

    if !omniscient || viewer == req.seat {
        for choice in &req.options {
            let (ids, f) = option(
                e,
                viewer,
                &ix,
                &clans,
                choice,
                None,
                v,
                false,
                viewer_unlocked,
            );
            o.opt_ids.push(ids);
            o.opt_f.push(f);
        }
    }
    // Public: the critic reads the policy's (`ctx`) when `viewer == req.seat`.
    if !omniscient || (viewer != req.seat && v < Version::V6) {
        o.ctx = crate::context::features(e, viewer);
    }
    if v >= Version::V6 {
        let mut seat_ctx = crate::context::seat_features(e, viewer);
        if v < Version::V10 {
            for row in &mut seat_ctx {
                row[73] = 0.0;
            }
        }
        o.seat_ctx = seat_ctx;
        o.obs_mech = observed_mech(st, viewer);
    }
    o
}

/// Choice variant ids (`opt_ids[0]`) are 1-based: `N_CHOICE_KINDS` counts the
/// padding 0.
pub const N_CHOICE_KINDS: usize = 66;

/// `choice` as `viewer` would be offered it; `played`: the card its hand
/// index named, for a past choice (`Event::card`).
#[allow(clippy::too_many_arguments)]
fn option(
    e: &Engine,
    viewer: SeatId,
    ix: &Index,
    clans: &[&str],
    choice: &Choice,
    played: Option<u16>,
    v: Version,
    is_event: bool,
    viewer_unlocked: usize,
) -> ([i32; OPT_IDS], [f32; OPT_F]) {
    let mut f = [0.0; OPT_F];
    let hand = |i: u8| at(&ix.hand, i as usize);
    let slot = |i: u8| at(&ix.slots, i as usize);
    let hand_card = |i: u8| library_id(played.unwrap_or_else(|| e.playable_card(viewer, i)));
    // A referenced card or minion also carries its identity: it may have
    // left play (a rider pending as its card leaves), naming no token.
    let card_v = |c: u32| library_id(e.state.cards[c as usize].card);
    let minion_v = |m: MinionId| minion_id(e.state.minions[m.index()].kind);
    let mut n = |x: u8| f[O_N] = x as f32 / 10.0;
    // [kind, vocabulary, pointer a, pointer b, pointer c]
    let base: [i32; 5] = match *choice {
        Choice::Pass => [1, 0, 0, 0, 0],
        Choice::BurnEdge => [2, 0, 0, 0, 0],
        Choice::PayContest(c) | Choice::YieldContest(c) => {
            let k = if matches!(choice, Choice::PayContest(_)) {
                3
            } else {
                4
            };
            let (v, p, title) = match c {
                Contest::Card(m) => (minion_v(m), ix.minion(m), false),
                Contest::Title(m) => (minion_v(m), ix.minion(m), true),
                Contest::Library(id) => (card_v(id.0), ix.card(id), false),
            };
            f[O_TITLE] = flag(title);
            [k, v, p, 0, 0]
        }
        Choice::Play {
            card,
            mode,
            actor,
            target,
        } => {
            f[O_MODE] = mode as f32;
            let actor = actor.map_or(0, |m| ix.minion(m));
            [5, hand_card(card), hand(card), actor, ix.target(target)]
        }
        Choice::UseAbility {
            source,
            ability,
            actor,
            target,
        } => {
            f[O_MODE] = ability as f32;
            let vocab = match source {
                AbilitySource::Card(c) => library_id(e.state.cards[c.index()].card),
                AbilitySource::Vampire(m) => minion_id(e.state.minions[m.index()].kind),
            };
            let actor = actor.map_or(0, |m| ix.minion(m));
            [6, vocab, ix.source(source), actor, ix.target(target)]
        }
        Choice::ResolveRider { card } => [7, card_v(card), ix.card(CardId(card)), 0, 0],
        Choice::ResolvePrinted { minion } => [8, minion_v(minion), ix.minion(minion), 0, 0],
        Choice::BurnInPlay { card } => [9, card_v(card), ix.card(CardId(card)), 0, 0],
        Choice::BurnPool => [10, 0, 0, 0, 0],
        Choice::BurnBloodFrom { minion } => [11, minion_v(minion), ix.minion(minion), 0, 0],
        Choice::SetX(x) => {
            n(x);
            [12, 0, 0, 0, 0]
        }
        Choice::Discard(i) => [13, hand_card(i), hand(i), 0, 0],
        Choice::FindCard(c) => [14, library_id(c), 0, 0, 0],
        Choice::TakeFrom { zone, card } => {
            f[O_ZONE] = match zone {
                Zone::Library => 0.0,
                Zone::Hand => 0.5,
                Zone::AshHeap => 1.0,
            };
            [15, library_id(card), 0, 0, 0]
        }
        Choice::Slot(i) => [16, 0, slot(i), 0, 0],
        Choice::AshVampire(c) => [17, crypt_id(c), 0, 0, 0],
        Choice::DrawLibrary => [18, 0, 0, 0, 0],
        Choice::DrawStored { card, stored } => {
            [19, library_id(stored), ix.card(CardId(card)), 0, 0]
        }
        Choice::Bottom(i) => [20, hand_card(i), hand(i), 0, 0],
        Choice::TakeEquipment { card } => [21, card_v(card), ix.card(CardId(card)), 0, 0],
        Choice::TakeAction {
            minion,
            action,
            target,
        } => {
            f[O_ACTION + action_slot(action)] = 1.0;
            let t = target.map_or(0, |m| ix.minion(m));
            [22, minion_v(minion), ix.minion(minion), 0, t]
        }
        Choice::DeclareBlock { minion } => [23, minion_v(minion), ix.minion(minion), 0, 0],
        Choice::PayRescue { from_acting } => {
            n(from_acting);
            [24, 0, 0, 0, 0]
        }
        Choice::CastVotes { minion, favor } => {
            f[O_FAVOR] = flag(favor);
            [25, minion_v(minion), ix.minion(minion), 0, 0]
        }
        Choice::CastEdge { favor } => {
            f[O_FAVOR] = flag(favor);
            [26, 0, 0, 0, 0]
        }
        Choice::CastCardVote { favor } => {
            f[O_FAVOR] = flag(favor);
            [27, 0, 0, 0, 0]
        }
        Choice::BurnForVote { card, favor } => {
            f[O_FAVOR] = flag(favor);
            [28, hand_card(card), hand(card), 0, 0]
        }
        Choice::AllocateTo { seat, n: k } => {
            n(k);
            [29, 0, ix.seat(seat), 0, 0]
        }
        Choice::ChooseSeat(s) => [30, 0, ix.seat(s), 0, 0],
        Choice::ChooseMinion(m) => [31, minion_v(m), ix.minion(m), 0, 0],
        Choice::ChooseClan(c) => {
            let k = clans.iter().position(|&x| x == c).unwrap_or(0) as i32;
            [32, V_CLAN + k, 0, 0, 0]
        }
        // A Discipline: its token after the circles'.
        Choice::ChooseDiscipline(d) => {
            let k = zvtes::state::disciplines()
                .iter()
                .position(|&x| x == d)
                .unwrap_or(0);
            let base = clans.len() + zvtes::state::circles().len();
            [32, V_CLAN + (base + k) as i32, 0, 0, 0]
        }
        // A circle: its token after the clans'.
        Choice::ChooseCircle(c) => {
            let k = zvtes::state::circles()
                .iter()
                .position(|&x| x == c)
                .unwrap_or(0);
            [32, V_CLAN + (clans.len() + k) as i32, 0, 0, 0]
        }
        Choice::ChooseCard(c) => [33, card_v(c), ix.card(CardId(c)), 0, 0],
        Choice::AllocateToCard { card, n: k } => {
            n(k);
            [34, card_v(card), ix.card(CardId(card)), 0, 0]
        }
        Choice::Transfer { slot: i } => [35, 0, slot(i), 0, 0],
        Choice::Withdraw { slot: i } => [36, 0, slot(i), 0, 0],
        Choice::DrawCrypt => {
            let seat_ptr = if v >= Version::V10 {
                ix.seat(viewer)
            } else {
                0
            };
            [37, 0, seat_ptr, 0, 0]
        }
        // A merge shares influencing out's kind: never both on one slot
        // (the other version controlled masks influencing it out).
        Choice::InfluenceOut { slot: i } | Choice::Merge { slot: i } => [38, 0, slot(i), 0, 0],
        Choice::HandStrike => [39, 0, 0, 0, 0],
        Choice::UseManeuver => [40, 0, 0, 0, 0],
        Choice::UsePress => [41, 0, 0, 0, 0],
        Choice::UsePrevent => [42, 0, 0, 0, 0],
        Choice::PayBlockToll => [43, 0, 0, 0, 0],
        Choice::PayToCancel => [44, 0, 0, 0, 0],
        Choice::StrikeCombatEnds => [45, 0, 0, 0, 0],
        Choice::RoundStrike { at } => match at {
            Some(c) => [46, card_v(c.0), ix.card(c), 0, 0],
            None => [46, 0, 0, 0, 0],
        },
        Choice::TakeDamageAfterResolution => [47, 0, 0, 0, 0],
        Choice::CommittedStrike => [48, 0, 0, 0, 0],
        Choice::BurnWeaponStrike { weapon } => [49, card_v(weapon), ix.card(CardId(weapon)), 0, 0],
        Choice::EmployFromHand { card, mode } => {
            f[O_MODE] = mode as f32;
            [50, library_id(card), 0, 0, 0]
        }
        Choice::BurnBloodForIntercept { minion } => [51, minion_v(minion), ix.minion(minion), 0, 0],
        // A paid unlock, as UnlockForBlood (no schema change).
        Choice::UnlockForBlood { minion } | Choice::UnlockInfernal { minion } => {
            [52, minion_v(minion), ix.minion(minion), 0, 0]
        }
        // CancelCombat folded into 53, no schema change: never offered
        // beside ContinueAction (an interrupt of its own).
        Choice::ContinueAction | Choice::CancelCombat => [53, 0, 0, 0, 0],
        Choice::GainStrength => [54, 0, 0, 0, 0],
        Choice::BurnBloodToAvoid => [55, 0, 0, 0, 0],
        Choice::BurnCorruptionToFail { minion } => [56, minion_v(minion), ix.minion(minion), 0, 0],
        Choice::BurnCorruptionToUnlock { minion } => {
            [57, minion_v(minion), ix.minion(minion), 0, 0]
        }
        // WithdrawFromGame folded into 58 (masked for networks,
        // `zvtes_policy::untrained`); FollowPath has its own kind (65).
        Choice::Diablerise | Choice::WithdrawFromGame => [58, 0, 0, 0, 0],
        Choice::FollowPath { minion, path } => {
            f[O_MODE] = path as f32;
            f[O_ACTION + (path as usize).min(zvtes::state::SABBAT_PATHS.len() - 1)] = 1.0;
            [65, minion_v(minion), ix.minion(minion), 0, 0]
        }
        // Offered beside TakeDamageAfterResolution (LSJ 20040120-2): a kind
        // of its own.
        Choice::TorporAfterResolution => [59, 0, 0, 0, 0],
        Choice::SkipTurn => [60, 0, 0, 0, 0],
        // A clan by its token; a sect or title by its index in the count.
        Choice::MeetAs { minion, key } => {
            use zvtes::cards::MetKey as M;
            let clan = match key {
                M::Clan(c) => clans
                    .iter()
                    .position(|&x| x == c)
                    .map(|k| V_CLAN + k as i32),
                _ => None,
            };
            n(match key {
                M::Clan(_) => 0,
                M::Sect(s) => 10 + s as u8,
                M::Title(t) => 20 + t as u8,
                M::Votes => 40,
                M::BlackHand => 41,
                M::Seraph => 42,
                M::Slave => 43,
                M::Circle => 44,
                M::Path(_) => 45,
                M::Flight => 46,
                M::Untitled => 47,
                M::NotRedList => 48,
                M::NotSterile => 49,
            });
            [61, clan.unwrap_or(0), ix.minion(minion), 0, 0]
        }
        Choice::EndCombat => [62, 0, 0, 0, 0],
        Choice::CastGrantedVotes { favor } => {
            f[O_FAVOR] = flag(favor);
            [63, 0, 0, 0, 0]
        }
        Choice::Version { card, mode } => {
            f[O_MODE] = mode as f32;
            [64, library_id(card), 0, 0, 0]
        }
    };
    let mode_id = if v >= Version::V6 {
        match *choice {
            Choice::Play { card, mode, .. } => {
                let id = played.unwrap_or_else(|| e.playable_card(viewer, card));
                crate::mech::library_play_mode_id(id, mode)
            }
            Choice::UseAbility {
                source, ability, ..
            } => crate::mech::ability_mode_id(&e.state, source, ability),
            Choice::EmployFromHand { card, mode } | Choice::Version { card, mode } => {
                crate::mech::library_play_mode_id(card, mode)
            }
            _ => 0,
        }
    } else {
        0
    };
    if v >= Version::V7 && !is_event {
        let st = &e.state;
        let play_effects = |card: u8, mode: u8| {
            zvtes::cards::lookup(e.playable_card(viewer, card))
                .and_then(|d| d.modes.get(mode as usize))
                .map(|md| md.effects)
        };
        let target_seat = match *choice {
            Choice::Play {
                card, mode, target, ..
            } => match target {
                Target::Seat(s) => Some(s),
                Target::Minion(m) => Some(st.minions[m.index()].owner),
                Target::Card(c) => Some(st.card_controller(c)),
                Target::None
                    if play_effects(card, mode).is_some_and(|eff| {
                        eff.contains(&zvtes::cards::Effect::DeclareAction(ActionKind::Bleed))
                    }) =>
                {
                    Some(st.prey(viewer))
                }
                Target::Uncontrolled(_) | Target::None => None,
            },
            Choice::UseAbility {
                source,
                ability,
                target,
                ..
            } => match target {
                Target::Seat(s) => Some(s),
                Target::Minion(m) => Some(st.minions[m.index()].owner),
                Target::Card(c) => Some(st.card_controller(c)),
                Target::None
                    if source
                        .mode(st, ability)
                        .effects
                        .contains(&zvtes::cards::Effect::DeclareAction(ActionKind::Bleed)) =>
                {
                    Some(st.prey(viewer))
                }
                Target::Uncontrolled(_) | Target::None => None,
            },
            Choice::TakeAction {
                target: Some(m), ..
            } => Some(st.minions[m.index()].owner),
            Choice::TakeAction {
                action: ActionKind::Bleed,
                target: None,
                ..
            } => Some(st.prey(viewer)),
            Choice::DeclareBlock { .. } => e.action().map(|a| a.seat),
            Choice::BurnInPlay { card }
            | Choice::ChooseCard(card)
            | Choice::AllocateToCard { card, .. }
            | Choice::TakeEquipment { card } => Some(st.card_controller(CardId(card))),
            Choice::ChooseMinion(m)
            | Choice::BurnBloodFrom { minion: m }
            | Choice::BurnCorruptionToFail { minion: m }
            | Choice::BurnCorruptionToUnlock { minion: m } => Some(st.minions[m.index()].owner),
            Choice::AllocateTo { seat, .. } | Choice::ChooseSeat(seat) => Some(seat),
            _ => None,
        };
        if let Some(ts) = target_seat {
            if ts != viewer && !st.seats[ts.index()].ousted {
                let is_prey = st.prey(viewer) == ts;
                let is_pred = st.predator(viewer) == ts;
                f[O7_TARGET_PREY] = flag(is_prey);
                f[O7_TARGET_PREDATOR] = flag(is_pred);
                f[O7_TARGET_CROSS] = flag(!is_prey && !is_pred);
            }
        }
        if v >= Version::V9 {
            let target_self = target_seat == Some(viewer);
            let target_opp =
                target_seat.is_some_and(|ts| ts != viewer && !st.seats[ts.index()].ousted);
            f[O9_TARGET_SELF] = flag(target_self);
            f[O9_TARGET_OPP] = flag(target_opp);
            let (ben, hos) = if mode_id > 0 {
                crate::mech::mode_id_target_polarity(mode_id)
            } else {
                match *choice {
                    Choice::TakeAction {
                        action: ActionKind::Rescue,
                        target: Some(_),
                        ..
                    } => (true, false),
                    Choice::TakeAction {
                        action:
                            ActionKind::Diablerie | ActionKind::BurnImbued | ActionKind::RedListHunt,
                        target: Some(_),
                        ..
                    } => (false, true),
                    _ => (false, false),
                }
            };
            if ben ^ hos {
                f[O9_POLARITY_MATCH] = flag((ben && target_self) || (hos && target_opp));
                f[O9_POLARITY_MISMATCH] = flag((ben && target_opp) || (hos && target_self));
            }
        }
        let locks_actor_mode = |md: &zvtes::cards::ModeDef| {
            use zvtes::cards::{Effect as E, Window as W};
            md.windows.contains(&W::ActionDeclare)
                || md.effects.iter().any(|ef| {
                    matches!(
                        ef,
                        E::DeclareAction(_)
                            | E::LockActor
                            | E::LockActorHeld(..)
                            | E::LockActorHeldX(..)
                    )
                })
        };
        let locks_host_mode = |md: &zvtes::cards::ModeDef| {
            use zvtes::cards::Effect as E;
            md.effects.iter().any(|ef| {
                matches!(
                    ef,
                    E::LockHost
                        | E::LockHostHeld(..)
                        | E::LockHostHeldX(..)
                        | E::LockHostSkipNextUnlock(..)
                )
            })
        };
        let locks_minion = match *choice {
            Choice::TakeAction { minion, .. } | Choice::DeclareBlock { minion } => Some(minion),
            Choice::Play {
                card,
                mode,
                actor: Some(minion),
                ..
            } if zvtes::cards::lookup(e.playable_card(viewer, card))
                .and_then(|d| d.modes.get(mode as usize))
                .is_some_and(locks_actor_mode) =>
            {
                Some(minion)
            }
            Choice::UseAbility {
                source,
                ability,
                actor,
                ..
            } => {
                let md = source.mode(st, ability);
                if let Some(m) = actor.filter(|_| locks_actor_mode(md)) {
                    Some(m)
                } else if locks_host_mode(md) {
                    match source {
                        AbilitySource::Vampire(m) => Some(m),
                        AbilitySource::Card(c) => st.cards[c.index()].bearer(),
                    }
                } else {
                    None
                }
            }
            _ => None,
        };
        let will_lock = locks_minion.is_some_and(|m| {
            let mn = &st.minions[m.index()];
            mn.owner == viewer && mn.ready() && !mn.locked
        });
        f[O7_UNLOCKED_AFTER] = viewer_unlocked.saturating_sub(usize::from(will_lock)) as f32 / 4.0;
        if let Choice::DeclareBlock { minion } = *choice {
            if let Some(a) = e.action() {
                let stealth = a.stealth(st);
                let ic = a.intercept_of(st, minion);
                f[O7_BLOCK_REACHES] = flag(ic >= stealth);
                f[O7_BLOCK_MARGIN] = ((stealth - ic) as f32 / 5.0).clamp(-2.0, 2.0);
            }
        }
        if v >= Version::V10 {
            if matches!(*choice, Choice::DrawCrypt) {
                let empty_unc = st.seats[viewer.index()].uncontrolled.is_empty();
                let no_ready = !st.minions_of(viewer).any(|m| st.minions[m.index()].ready());
                f[O10_EMPTY_UNC] = flag(empty_unc);
                f[O10_STRANDED_CRYPT] = flag(empty_unc && no_ready);
            }
            if let Some(a) = e.action() {
                let wake_info = match *choice {
                    Choice::Play {
                        card,
                        mode,
                        actor,
                        target,
                    } => play_effects(card, mode)
                        .and_then(|eff| wake_target_and_ic(eff, actor, target)),
                    Choice::UseAbility {
                        source,
                        ability,
                        actor,
                        target,
                    } => wake_target_and_ic(source.mode(st, ability).effects, actor, target),
                    _ => None,
                };
                if let Some((minion, bonus_ic)) = wake_info {
                    let stealth = a.stealth(st);
                    let ic = a.intercept_of(st, minion) + bonus_ic;
                    f[O7_BLOCK_REACHES] = flag(ic >= stealth);
                    f[O7_BLOCK_MARGIN] = ((stealth - ic) as f32 / 5.0).clamp(-2.0, 2.0);
                }
            }
        }
    }
    ([base[0], base[1], base[2], base[3], base[4], mode_id], f)
}

fn wake_target_and_ic(
    effects: &[zvtes::cards::Effect],
    actor: Option<MinionId>,
    target: Target,
) -> Option<(MinionId, i32)> {
    use zvtes::cards::Effect as E;
    let woken = if effects.contains(&E::Wake) {
        actor
    } else if effects.contains(&E::WakeTarget) {
        match target {
            Target::Minion(m) => Some(m),
            _ => None,
        }
    } else {
        None
    }?;
    let bonus_ic: i32 = effects
        .iter()
        .map(|ef| match *ef {
            E::AddIntercept(n) => i32::from(n),
            E::AttemptingIntercept(n) | E::AttemptingVampireIntercept(n) if n > 0 => i32::from(n),
            _ => 0,
        })
        .sum();
    Some((woken, bonus_ic))
}

/// A stable key per vocabulary id (the id is its index): `crypt:<KRCG
/// id>`, `library:<KRCG id>`, `window:<label index>`, `clan:<name>`. A
/// trained network's embedding rows follow their key when the pool grows
/// and the ids shift (`train/model.py`, `remap_vocab`).
pub fn vocab_keys() -> Vec<String> {
    let mut keys = vec!["none".to_string()];
    keys.extend(CRYPT.iter().map(|c| format!("crypt:{}", c.id)));
    keys.extend(LIBRARY.iter().map(|c| format!("library:{}", c.id)));
    keys.push("hidden".into());
    keys.extend((0..N_WINDOWS).map(|w| format!("window:{w}")));
    keys.extend(
        zvtes::referendum::clans()
            .into_iter()
            .map(|c| format!("clan:{c}")),
    );
    keys.extend(
        zvtes::state::circles()
            .into_iter()
            .map(|c| format!("circle:{c}")),
    );
    keys.extend(
        zvtes::state::disciplines()
            .into_iter()
            .map(|d| format!("discipline:{d}")),
    );
    debug_assert_eq!(keys.len(), vocab_len());
    keys
}

/// The token vocabulary: cards, windows, clans, circles, then Disciplines.
fn vocab_len() -> usize {
    V_CLAN as usize
        + zvtes::referendum::clans().len()
        + zvtes::state::circles().len()
        + zvtes::state::disciplines().len()
}

/// The encoding's shape, for the Python side (never hardcode a width):
/// id and feature widths, vocabulary and kind counts, token types.
pub fn schema_json() -> String {
    let vocab = vocab_len();
    format!(
        "{{\"tok_ids\": {TOK_IDS}, \"tok_f\": {TOK_F}, \"opt_ids\": {OPT_IDS}, \
         \"opt_f\": {OPT_F}, \"ash_ids\": {ASH_IDS}, \"vocab\": {vocab}, \
         \"choice_kinds\": {N_CHOICE_KINDS}, \"token_types\": {}, \"windows\": {N_WINDOWS}, \
         \"action_kinds\": {N_ACTION_KINDS}, \"ctx\": {}, \"ctx_slots\": {}, \
         \"seat_ctx\": {}, \"mech_dim\": {}, \"mech_dim_v5\": {}, \"mode_mech\": {}, \
         \"opp_deck_dim\": {}, \"opp_hand_dim\": {}, \"f_blood\": {F_BLOOD}, \
         \"t_seat\": {T_SEAT}, \"t_card\": {T_CARD}}}",
        T_ACTION_CARD + 1,
        crate::context::LEN,
        crate::context::SLOTS,
        crate::context::SEAT_CTX_LEN,
        crate::mech::MECH_DIM,
        crate::mech::MECH_DIM_V5,
        crate::mech::mode_mech().len(),
        crate::mech::OPP_DECK_DIM,
        crate::mech::OPP_HAND_DIM,
    )
}
