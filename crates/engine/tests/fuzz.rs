//! Random-legal fuzzing with invariants and replay determinism (DESIGN §7):
//! every game terminates within a decision budget, invariants hold at every
//! decision point, and (seed, decision log) resimulation (every 4th seed)
//! reproduces the exact final state hash. Starting positions: the rulebook
//! opening, and seeded mid-game tables that reach the torpor / referendum /
//! contest / oust / card-play paths random play from the opening rarely or
//! never gets to. Every game is pinned in `tests/golden/<test>.txt` (golden replays,
//! DESIGN §7.3; `GOLDEN_BLESS=1` rewrites them).

use std::collections::{HashMap, HashSet};

mod common;

use common::tables::{table, ALLY_SLICE, PRECON_SLICE, SLICE};
use zvtes::agent::RandomLegal;
use zvtes::cards::AbilitySource;
use zvtes::copies::{census, CopyId};
use zvtes::crypt::{CryptCard, CRYPT};
use zvtes::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use zvtes::game::{Engine, Step, TURN_LIMIT};
use zvtes::ids::{MinionId, SeatId};
use zvtes::library::LIBRARY;
use zvtes::state::{find_card, CardId};

/// The openings' seeds; a fixture's own (`Fixture::seeds`): DESIGN §7.2.
const SEEDS: u64 = 300;
/// Every `REPLAY_EVERY`th seed is replayed from its decision log alone (the
/// goldens pin the rest across runs).
const REPLAY_EVERY: u64 = 4;
const DECISION_BUDGET: u64 = 200_000;
/// `FUZZ_QUICK=1`'s seeds a fixture: DESIGN §7.2.
const QUICK_SEEDS: u64 = 16;

fn quick() -> bool {
    std::env::var("FUZZ_QUICK").is_ok()
}

/// `FUZZ_STATS=<file>`: a line a fixture appended to it (whole lines: the
/// fixtures run at once), what `Fixture::seeds` is tuned from.
fn stats(line: String) {
    use std::io::Write;
    if let Ok(path) = std::env::var("FUZZ_STATS") {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        f.write_all(format!("{line}\n").as_bytes()).unwrap();
    }
}

/// Library-card conservation baseline per seat (library, hand, ash heap,
/// removed, research area, cards in play), fixed at the start of a game.
fn zone_totals(e: &Engine) -> Vec<usize> {
    // Cards out of play on a banished vampire (Banishment: they stay with
    // it), gathered once.
    let banished: Vec<CardId> = e
        .state
        .seats
        .iter()
        .flat_map(|s| &s.uncontrolled)
        .filter_map(|u| u.banished.as_ref())
        .flat_map(|b| b.cards.iter().copied())
        .collect();
    let banished = |id: usize| banished.contains(&CardId(id as u32));
    e.state
        .seats
        .iter()
        .enumerate()
        .map(|(i, s)| {
            // A card in play with the library cards stored on it (their
            // owner's: an Inscription on another Methuselah's vampire, its
            // inscribed card used to equip there), or out of play on a
            // banished vampire.
            let in_play: usize = e
                .state
                .cards
                .iter()
                .enumerate()
                // An effect-only card is a lingering effect; its card is in
                // the ash heap.
                .filter(|(ci, c)| !c.effect_only && (c.in_play || banished(*ci)))
                .map(|(_, c)| {
                    usize::from(c.owner.index() == i)
                        + if c.stored_owner.unwrap_or(c.owner).index() == i {
                            c.stored.len()
                        } else {
                            0
                        }
                })
                .sum();
            // An Absimiliard's Army ghoul: its card, in play as the minion.
            let tokens = e
                .state
                .minions
                .iter()
                .filter(|m| {
                    m.in_play
                        && matches!(m.kind, zvtes::state::MinionKind::Token { .. })
                        && m.owner_seat().index() == i
                })
                .count();
            // Cards stored face down on a minion (Hukros), its
            // controller's, or their owner's on a taken one (`foreign`).
            let on_minions = e
                .state
                .minions
                .iter()
                .filter(|m| m.in_play)
                .flat_map(|m| {
                    m.stored.0.copies().iter().map(move |&copy| {
                        e.state
                            .foreign
                            .iter()
                            .find(|(c, _)| c.0 == copy)
                            .map_or(m.owner, |&(_, s)| s)
                    })
                })
                .filter(|s| s.index() == i)
                .count();
            // A hand card drawn from another's library (Agaitas) is its
            // owner's (`foreign`): its owner ousted, it is in none.
            let hand: usize = e
                .state
                .seats
                .iter()
                .enumerate()
                .map(|(j, t)| {
                    t.hand
                        .copies()
                        .iter()
                        .filter(|&&c| {
                            let owner = e
                                .state
                                .foreign
                                .iter()
                                .find(|(f, _)| c != CopyId::NONE && f.0 == c)
                                .map_or(j, |&(_, o)| o.index());
                            owner == i
                        })
                        .count()
                })
                .sum();
            s.library.len()
                + hand
                + s.ash.len()
                + s.removed.len()
                + s.research.len()
                + in_play
                + tokens
                + on_minions
        })
        .collect()
}

/// The dealt copies (`zvtes::copies`): each copy's card and the
/// Methuselah whose deck it came from, at the start of a game.
fn dealt_copies(e: &Engine) -> HashMap<CopyId, (u16, usize)> {
    use zvtes::copies::Place;
    census(e)
        .into_iter()
        .map(|(copy, card, place)| {
            let seat = match place {
                Place::Zone(s, _) | Place::Uncontrolled(s) => s as usize,
                Place::Card { id, .. } => e.state.cards[id as usize].owner.index(),
                Place::Minion { id, .. } | Place::MinionStored(id) => {
                    let m = &e.state.minions[id as usize];
                    m.owner_seat().index()
                }
                Place::InFlight(s) | Place::Banished { seat: s, .. } | Place::Training(s) => {
                    s as usize
                }
            };
            (copy, (card, seat))
        })
        .collect()
}

/// Copies are conserved: each in one place, still its card, and every
/// dealt copy somewhere until its Methuselah is ousted — or the game ends
/// (`over`: a play under way is dropped).
fn copies_conserved(
    e: &Engine,
    dealt: &HashMap<CopyId, (u16, usize)>,
    last: &mut HashMap<CopyId, zvtes::copies::Place>,
    over: bool,
    seed: u64,
) {
    let mut seen = HashMap::new();
    for (copy, card, place) in census(e) {
        // Every card was numbered at the start (`number_unnumbered`): a
        // card without a copy was put in place by the engine without one.
        assert!(
            copy != CopyId::NONE,
            "card {card} at {place:?} has no copy (seed {seed}, decision {})",
            e.log.len()
        );
        if let Some(before) = seen.insert(copy, place) {
            panic!(
                "copy {copy:?} twice: {before:?} and {place:?} (seed {seed}, decision {})",
                e.log.len()
            );
        }
        if let Some(&(dealt, _)) = dealt.get(&copy) {
            assert_eq!(
                card,
                dealt,
                "copy {copy:?} changed card at {place:?} (seed {seed}, decision {})",
                e.log.len()
            );
        }
    }
    // An ousted Methuselah's cards leave the game with them (rulebook
    // "Ending the Game"), theirs and those they controlled.
    let ousted_had = |place: Option<&zvtes::copies::Place>| {
        use zvtes::copies::Place;
        let seat = match place {
            Some(
                Place::Zone(s, _)
                | Place::Uncontrolled(s)
                | Place::InFlight(s)
                | Place::Banished { seat: s, .. }
                | Place::Training(s),
            ) => *s as usize,
            Some(Place::Minion { id, .. } | Place::MinionStored(id)) => {
                e.state.minions[*id as usize].owner.index()
            }
            Some(Place::Card { id, .. }) => e.state.card_controller(CardId(*id)).index(),
            _ => return false,
        };
        e.state.seats[seat].ousted
    };
    // The census is sampled: a minion taken from another's ash heap (The
    // Eternal Mask) may leave with its ousted controller before one sees it.
    let left_with_ousted = |copy: &CopyId| {
        e.state
            .minions
            .iter()
            .any(|m| *m.copy == *copy && e.state.seats[m.owner.index()].ousted)
    };
    for (copy, &(card, seat)) in dealt {
        assert!(
            over || seen.contains_key(copy)
                || e.state.seats[seat].ousted
                || ousted_had(last.get(copy))
                || left_with_ousted(copy),
            "copy {copy:?} (card {card} of seat {seat}, last at {:?}) lost (seed {seed}, decision {}); \
             in play as {:?}",
            last.get(copy),
            e.log.len(),
            e.state
                .cards
                .iter()
                .enumerate()
                .filter(|(_, c)| c.card == card)
                .map(|(i, c)| (i, c.in_play, c.effect_only, c.copy.0, c.body, c.host, c.training))
                .collect::<Vec<_>>()
        );
    }
    // The copies gone with an ousted Methuselah keep their last place.
    for (copy, place) in last.drain() {
        seen.entry(copy).or_insert(place);
    }
    *last = seen;
}

fn invariants(e: &Engine, totals: &[usize], seed: u64, req: &DecisionRequest) {
    let (st, window) = (&e.state, req.window);
    // Each present minion's printed stats lie inside `GameState::printable`:
    // one past it would read nothing.
    if let Some(gate) = *st.printable {
        for (i, v) in st.minions.iter().enumerate().filter(|(_, v)| v.present()) {
            let prints = zvtes::cards::minion_stats(v).copied().unwrap_or_default();
            assert!(
                prints.iter().zip(&gate).all(|(p, g)| p & !g == 0),
                "minion {i} prints past the gate (seed {seed})"
            );
        }
    }
    // First Tradition's skip is asked before the turn begins, the previous
    // turn's seat still active, ousted perhaps.
    assert!(
        !st.seats[st.active.index()].ousted || req.options.contains(&Choice::SkipTurn),
        "active seat is ousted (seed {seed})"
    );
    let mut edges = 0;
    for (i, s) in st.seats.iter().enumerate() {
        // Below 0 only while about to be ousted, a Life Boon pending (what
        // it owes, RTR 19970630).
        assert!(
            s.pool >= 0 || s.oust_pending,
            "negative pool at seat {i} (seed {seed})"
        );
        // At 0 only while ousted or about to be: the last pool paid ousts
        // at once, so a seat left at 0 shows a payment no oust followed —
        // but the action's own, held for its effect (`oust_held`), while
        // the action is under way: with none, no oust is held.
        let held = e
            .action()
            .is_some_and(|a| a.oust_held && a.seat.index() == i);
        assert!(
            s.pool > 0 || s.ousted || s.oust_pending || held,
            "a living seat at 0 pool: seat {i} (seed {seed}, decision {}, {window:?})",
            e.log.len()
        );
        if s.ousted {
            assert_eq!(s.pool, 0, "ousted seat {i} kept pool (seed {seed})");
            assert!(!s.has_edge, "ousted seat {i} kept the Edge (seed {seed})");
        }
        if s.has_edge {
            edges += 1;
        }
        // Never over hand size — the cards not replaced yet counting
        // against it — except while discarding down (rulebook "Drawing
        // Cards": at once) or while Heart of Nizchetus draws "without
        // discarding" and moves as many back: over size, a draw choice can
        // only be one of its draws (a draw-up or a replacement is asked
        // below size).
        let size = st.hand_size(zvtes::ids::SeatId(i as u8));
        assert!(
            s.ousted
                || s.hand.len() + s.held.total() <= size
                || window == WindowLabel::DiscardDown
                || window == WindowLabel::Draw
                // Goblinism [MYT]: the haven on the vampire "instead" of
                // the hand, chosen before the discard.
                || matches!(e.interrupt(), Some(zvtes::draws::Interrupt::PutFoundOn { .. }))
                || window == WindowLabel::BottomCards,
            "hand over size at seat {i} (seed {seed}): {} cards + {} held, size {size}, at {window:?}",
            s.hand.len(),
            s.held.total(),
        );
        // Never under hand size between plays with a library to draw from
        // (rulebook "Drawing Cards": a hand-size change draws up at once).
        let quiet = e.action().is_none()
            && matches!(
                window,
                WindowLabel::MasterPhase
                    | WindowLabel::MinionPhase
                    | WindowLabel::InfluenceTransfers
                    | WindowLabel::DiscardPhase
            );
        assert!(
            s.ousted || !quiet || s.library.is_empty() || st.hand_load(zvtes::ids::SeatId(i as u8)) >= size,
            "hand under size at seat {i} (seed {seed}): {} cards + {} held, size {size}, at {window:?}",
            s.hand.len(),
            s.held.total(),
        );
    }
    // An equipment bar lives with its combat (rules-qa 76.16).
    assert!(
        e.combat().is_some() || st.equipment_barred.is_empty(),
        "equipment bar outside combat (seed {seed})"
    );
    // Every card in play is controlled by a living Methuselah.
    for ci in 0..st.cards.len() {
        if st.cards[ci].in_play {
            assert!(
                !st.seats[st.card_controller(CardId(ci as u32)).index()].ousted,
                "card in play controlled by an ousted seat (seed {seed}): {:?}",
                st.cards[ci]
            );
        }
    }
    let now = zone_totals(e);
    for i in 0..now.len() {
        if st.seats[i].ousted {
            // An oust removes what the Methuselah controlled (spec §6.1.2):
            // their cards another Methuselah controls (a minion card on
            // that Methuselah's minion, The Coven taken) stay in play.
            let stray = st.cards.iter().enumerate().any(|(ci, c)| {
                c.owner.index() == i
                    && c.in_play
                    && st.seats[st.card_controller(CardId(ci as u32)).index()].ousted
            });
            assert!(!stray, "ousted seat {i} kept library cards (seed {seed})");
            assert!(
                st.seats[i].library.is_empty() && st.seats[i].hand.is_empty(),
                "ousted seat {i} kept a library or hand (seed {seed})"
            );
            continue;
        }
    }
    // Pending plays are out of every zone until they settle: allow a
    // couple of cards in flight per seat (a play and its cancel). Counted
    // over the living seats together: a card stored on another
    // Methuselah's equipment and drawn from it (Shilmulo Tarot taken by
    // another Ravnos) moves to the drawer's zones — a hand does not track
    // its cards' owners (a known gap).
    let living: Vec<usize> = (0..now.len()).filter(|&i| !st.seats[i].ousted).collect();
    let a: usize = living.iter().map(|&i| now[i]).sum();
    let b: usize = living.iter().map(|&i| totals[i]).sum();
    // Cards taken from another's ash heap (The Erciyes Fragments) may
    // leave an ousted seat counted in a living one's zones.
    assert!(
        a <= b + st.taken_across as usize && a + 2 * living.len() >= b,
        "library cards not conserved: {a} vs {b} (seed {seed}): {now:?} vs {totals:?}"
    );
    assert!(edges <= 1, "multiple Edges (seed {seed})");
    for (i, m) in st.minions.iter().enumerate() {
        // Present: out of play (contested too, rules-qa 108.1), cards on
        // it give nothing, and the blood they let it hold stays (advanced
        // rules 5.1.1).
        assert!(
            !m.present()
                || st
                    .capacity_of(MinionId(i as u32))
                    .is_none_or(|c| m.blood <= c),
            "blood over capacity (seed {seed}): {:?} {:?}",
            m,
            st.capacity_of(MinionId(i as u32))
        );
        if m.in_play {
            assert!(
                !st.seats[m.owner.index()].ousted,
                "minion of an ousted seat in play (seed {seed})"
            );
            // Uniqueness: a seat never has two copies of a vampire, or of a
            // unique ally, in play (a created vampire, an Absimiliard's
            // Army ghoul or a Khazar's Diary wraith is non-unique; Illusions
            // of the Kindred's vampire contests nothing, rules-qa 127.116).
            let created = match m.kind {
                zvtes::state::MinionKind::Created { .. }
                | zvtes::state::MinionKind::Token { .. } => true,
                zvtes::state::MinionKind::Represented { of, .. } => !of.named,
                _ => false,
            };
            let unique = !created
                && m.kind.ally_card().is_none_or(|c| {
                    zvtes::library::LIBRARY[c as usize]
                        .labels
                        .contains(&zvtes::library::Label::Unique)
                });
            let illusion = |k: usize| st.illusions.0.contains(&MinionId(k as u32));
            let dup = unique
                && !illusion(i)
                && st.minions.iter().enumerate().any(|(j, o)| {
                    j != i
                        && !illusion(j)
                        && o.owner == m.owner
                        && o.in_play
                        && o.name() == m.name()
                });
            assert!(!dup, "seat holds two copies of {} (seed {seed})", m.name());
        }
        // A contest is over a title still claimed: a lost printed title
        // is not contested unless a title card or a stolen title replaced
        // it (out of play, a vampire's title card is out of play too).
        if m.in_play && m.title_contested {
            assert!(
                st.claimed_title(MinionId(i as u32)) != zvtes::crypt::Title::None,
                "lost title still contested (seed {seed}): {}",
                m.name()
            );
        }
    }
    // 1 VP per oust, +1 for the last survivor, or 0.5 per survivor at time:
    // never more than one VP per seat, in half-points.
    let half_vps: u32 = st.seats.iter().map(|s| s.half_vps).sum();
    assert!(
        half_vps <= 2 * st.seats.len() as u32,
        "more VPs than seats (seed {seed})"
    );
}

/// Coverage key of a chosen option: which kind of decision it was; card
/// plays are keyed by the card's printed name (`play`, `Some(Name)`), the rest
/// by kind alone (`pass`, `None`). Allocation-free: taken at every decision.
type Key = (&'static str, Option<&'static str>);

fn kind(e: &Engine, seat: SeatId, c: &Choice) -> Key {
    match c {
        Choice::Play { card, .. } => {
            let id = e.playable_card(seat, *card);
            ("play", Some(LIBRARY[id as usize].name))
        }
        Choice::UseAbility { source, .. } => match source {
            AbilitySource::Card(c) => {
                let id = e.state.cards[c.index()].card;
                ("ability", Some(LIBRARY[id as usize].name))
            }
            AbilitySource::Vampire(m) => ("ability", Some(e.state.minions[m.index()].name())),
        },
        Choice::ResolveRider { card } => {
            let id = e.state.cards[*card as usize].card;
            ("rider", Some(LIBRARY[id as usize].name))
        }
        _ => (kind_of(c), None),
    }
}

/// A key as the fixtures spell it: `play:Name`, or the kind alone.
fn spell((kind, name): Key) -> String {
    match name {
        Some(name) => format!("{kind}:{name}"),
        None => kind.to_string(),
    }
}

fn kind_of(c: &Choice) -> &'static str {
    match c {
        Choice::Pass => "pass",
        Choice::BurnEdge => "burn_edge",
        Choice::WithdrawFromGame => "withdraw_from_game",
        Choice::SkipTurn => "skip_turn",
        Choice::FollowPath { .. } => "follow_path",
        Choice::PayContest(_) => "pay_contest",
        Choice::YieldContest(_) => "yield_contest",
        Choice::Play { .. } => "play",
        Choice::UseAbility { .. } => "use_ability",
        Choice::ResolvePrinted { .. } => "resolve_printed",
        Choice::ResolveRider { .. } => "resolve_rider",
        Choice::BurnInPlay { .. } => "burn_in_play",
        Choice::BurnPool => "burn_pool",
        Choice::BurnBloodFrom { .. } => "burn_blood_from",
        Choice::SetX(_) => "set_x",
        Choice::Discard(_) => "discard",
        Choice::TakeAction { action, .. } => match action {
            ActionKind::Bleed => "bleed",
            ActionKind::Hunt => "hunt",
            ActionKind::LeaveTorpor => "leave_torpor",
            ActionKind::Rescue => "rescue",
            ActionKind::Diablerie => "diablerie",
            ActionKind::Employ => "employ",
            ActionKind::Recruit => "recruit",
            ActionKind::Political => "political",
            ActionKind::Card => "card_action",
            ActionKind::BurnCard => "burn_card",
            ActionKind::StealCard => "steal_card",
            ActionKind::Equip => "equip",
            ActionKind::EquipFrom => "equip_from",
            ActionKind::EquipFound => "equip_found",
            ActionKind::Ability => "ability_action",
            ActionKind::BecomeAnarch => "become_anarch",
            ActionKind::RedListHunt => "red_list_hunt",
            ActionKind::Power => "power",
            ActionKind::BurnImbued => "burn_imbued",
        },
        Choice::FindCard(_) => "find_card",
        Choice::TakeFrom { .. } => "take_from",
        Choice::Slot(_) => "slot",
        Choice::AshVampire(_) => "ash_vampire",
        Choice::DrawLibrary => "draw_library",
        Choice::DrawStored { .. } => "draw_stored",
        Choice::Bottom(_) => "bottom",
        Choice::TakeEquipment { .. } => "take_equipment",
        Choice::DeclareBlock { .. } => "declare_block",
        Choice::PayRescue { .. } => "pay_rescue",
        Choice::CastVotes { .. } => "cast_votes",
        Choice::CastEdge { .. } => "cast_edge",
        Choice::CastCardVote { .. } => "cast_card_vote",
        Choice::CastGrantedVotes { .. } => "cast_granted_votes",
        Choice::Version { .. } => "version",
        Choice::BurnForVote { .. } => "burn_for_vote",
        Choice::AllocateTo { .. } => "allocate_to",
        Choice::ChooseSeat(_) => "choose_seat",
        Choice::ChooseMinion(_) => "choose_minion",
        Choice::ChooseClan(_) => "choose_clan",
        Choice::ChooseCard(_) => "choose_card",
        Choice::AllocateToCard { .. } => "allocate_to_card",
        Choice::Transfer { .. } => "transfer",
        Choice::Withdraw { .. } => "withdraw",
        Choice::DrawCrypt => "draw_crypt",
        Choice::InfluenceOut { .. } => "influence_out",
        Choice::Merge { .. } => "merge",
        Choice::HandStrike => "hand_strike",
        Choice::UseManeuver => "use_maneuver",
        Choice::UsePrevent => "use_prevent",
        Choice::UnlockForBlood { .. } => "unlock_for_blood",
        Choice::BurnBloodForIntercept { .. } => "burn_blood_for_intercept",
        Choice::StrikeCombatEnds => "strike_combat_ends",
        Choice::RoundStrike { .. } => "round_strike",
        Choice::CommittedStrike => "committed_strike",
        Choice::TakeDamageAfterResolution => "take_damage_after_resolution",
        Choice::TorporAfterResolution => "torpor_after_resolution",
        Choice::MeetAs { .. } => "meet_as",
        Choice::BurnWeaponStrike { .. } => "burn_weapon_strike",
        Choice::EmployFromHand { .. } => "employ_from_hand",
        Choice::PayBlockToll => "pay_block_toll",
        Choice::PayToCancel => "pay_to_cancel",
        Choice::UsePress => "use_press",
        Choice::ContinueAction => "continue_action",
        Choice::BurnCorruptionToFail { .. } => "burn_corruption_to_fail",
        Choice::GainStrength => "gain_strength",
        Choice::EndCombat => "end_combat",
        Choice::BurnBloodToAvoid => "burn_blood_to_avoid",
        Choice::BurnCorruptionToUnlock { .. } => "burn_corruption_to_unlock",
        Choice::Diablerise => "diablerise_blocked",
        Choice::CancelCombat => "cancel_combat",
        Choice::UnlockInfernal { .. } => "unlock_infernal",
        Choice::ChooseCircle(_) => "choose_circle",
        Choice::ChooseDiscipline(_) => "choose_discipline",
    }
}

/// Opening position: the rulebook start, 4 seats, random precon crypts and
/// libraries.
fn opening(seed: u64) -> Engine {
    Engine::new(seed, 4)
}

/// One played game: the final engine, its VPs, the decision kinds taken,
/// and its golden checkpoints (`Trail`).
struct Played {
    e: Engine,
    vps: Vec<u32>,
    chosen: HashSet<Key>,
    trail: Trail,
}

fn play(seed: u64, start: &dyn Fn(u64) -> Engine) -> Played {
    let mut e = start(seed);
    // Fixture tables put cards in place with no copy: numbered here, so
    // every game follows its copies.
    zvtes::copies::number_unnumbered(&mut e);
    let totals = zone_totals(&e);
    let dealt = dealt_copies(&e);
    let mut last = HashMap::new();
    let mut agent = RandomLegal::new(seed ^ 0x00c0_ffee);
    let mut chosen = HashSet::new();
    let mut trail = Trail::default();
    let trace = std::env::var("FUZZ_TRACE").is_ok();
    loop {
        assert!(
            e.decisions < DECISION_BUDGET,
            "decision budget exhausted (seed {seed})"
        );
        match e.run() {
            Step::Decision(req) => {
                // A decision's phase is the turn's, never the game's end.
                assert_ne!(
                    e.phase(),
                    zvtes::game::Phase::Over,
                    "a decision in no phase (seed {seed}, {:?})",
                    req.window
                );
                assert!(
                    !e.state.seats[req.seat.index()].ousted,
                    "decision requested from an ousted seat (seed {seed}, {:?})",
                    req.window
                );
                invariants(&e, &totals, seed, &req);
                // Nothing is asked between a pool reaching 0 and its oust
                // but the Boons and their plays (ANK 20220210), Extremis
                // Boon's bids among them.
                if e.state.seats.iter().any(|s| s.oust_pending) {
                    let boon = |c: &Choice| {
                        matches!(kind(&e, req.seat, c).1, Some("Life Boon" | "Extremis Boon"))
                    };
                    let bids = matches!(
                        e.interrupt(),
                        Some(zvtes::draws::Interrupt::BoonAuction { .. })
                    );
                    assert!(
                        match req.window {
                            WindowLabel::ResolutionChoice => bids || req.options.iter().any(boon),
                            w => matches!(w, WindowLabel::PlayTerms | WindowLabel::CardAsPlayed),
                        },
                        "asked before an oust: {:?} (seed {seed}, decision {})",
                        req.window,
                        e.log.len()
                    );
                }
                // At every decision of the replayed seeds, every 16th of the
                // others (the census is the fuzz's dearest check).
                if seed.is_multiple_of(REPLAY_EVERY) || e.decisions.is_multiple_of(16) {
                    copies_conserved(&e, &dealt, &mut last, false, seed);
                }
                for o in &req.options {
                    if let Choice::UseAbility {
                        source: AbilitySource::Card(card),
                        ..
                    } = o
                    {
                        // Spec §1.13.3: nothing printed on a contested card
                        // applies (its suspended layers are the scenario
                        // tests' claim, tests/mechanics/contests.rs).
                        assert!(
                            !e.state.cards[card.index()].contested,
                            "ability offered from a contested card (seed {seed})"
                        );
                    }
                    if let Choice::UseAbility {
                        source: AbilitySource::Vampire(m),
                        ..
                    } = o
                    {
                        assert!(
                            !e.state.minions[m.index()].contested,
                            "ability offered from a contested vampire (seed {seed})"
                        );
                    }
                }
                // A withdrawal (offered at most unlock phases once a
                // fixture's library is empty) is taken on one seed in eight,
                // a path (any legacy Sabbat vampire's) on another, with no
                // draw; otherwise the draw is among the rest as before they
                // existed, a lone option without a draw (elided then).
                let withdraw = req
                    .options
                    .iter()
                    .position(|o| *o == Choice::WithdrawFromGame);
                let path = req
                    .options
                    .iter()
                    .position(|o| matches!(o, Choice::FollowPath { .. }));
                let late =
                    |o: &Choice| matches!(o, Choice::WithdrawFromGame | Choice::FollowPath { .. });
                let rest: Vec<usize> = (0..req.options.len())
                    .filter(|&i| !late(&req.options[i]))
                    .collect();
                let idx = match (seed % 8, withdraw, path, rest.len()) {
                    (7, Some(w), _, _) => w,
                    (6, _, Some(p), _) => p,
                    (.., n) if n == req.options.len() => agent.choose(&req),
                    (.., 1) => rest[0],
                    (.., n) => rest[agent.rng.below(n)],
                };
                if trace {
                    eprintln!(
                        "#{} {:?} {:?} -> {:?} {}",
                        e.log.len() + 1,
                        req.seat,
                        req.window,
                        req.options[idx],
                        spell(kind(&e, req.seat, &req.options[idx]))
                    );
                }
                chosen.insert(kind(&e, req.seat, &req.options[idx]));
                trail.step(&e, &req, idx);
                e.choose(idx);
            }
            Step::Over(vps) => {
                // A game ends for a legal reason only: one Methuselah (or
                // none) left, or the time limit (a flow left on the
                // game-over placeholder would end it silently).
                assert!(
                    e.state.living() <= 1 || e.state.turn >= TURN_LIMIT,
                    "game over with {} Methuselahs at turn {} (seed {seed})",
                    e.state.living(),
                    e.state.turn
                );
                copies_conserved(&e, &dealt, &mut last, true, seed);
                return Played {
                    e,
                    vps,
                    chosen,
                    trail,
                };
            }
        }
    }
}

/// Plays `seeds` seeds (replaying every `REPLAY_EVERY`th) across threads,
/// each seed its own game, then checks the games against the golden file of
/// `name` in seed order (not under `FUZZ_QUICK`): the decision kinds taken,
/// each with the first seed taking it, and whether a game ended before the
/// time limit with an oust and a full VP awarded.
fn fuzz(
    name: &str,
    seeds: u64,
    start: &(dyn Fn(u64) -> Engine + Sync),
) -> (HashMap<String, u64>, bool) {
    let began = std::time::Instant::now();
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
    // `SEED_FROM=n` starts the sweep at seed n (debugging one failure).
    let from = std::env::var("SEED_FROM").ok().and_then(|v| v.parse().ok());
    let sweep = std::env::var("FUZZ_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok());
    let seeds = match quick() {
        true => seeds.min(QUICK_SEEDS),
        false => sweep.unwrap_or(seeds),
    };
    // A trace is one game's decisions in order: one thread.
    let threads = match std::env::var("FUZZ_TRACE") {
        Ok(_) => 1,
        Err(_) => cores(),
    };
    let next = AtomicU64::new(from.unwrap_or(0));
    // Seeds are taken in order: when one fails every lower one is taken
    // already, so the lowest failure is found; no higher seed starts after.
    let failed = AtomicU64::new(u64::MAX);
    let mut games: Vec<SeedRun> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut games = Vec::new();
                    loop {
                        let _core = Core::take();
                        let seed = next.fetch_add(1, SeqCst);
                        if seed >= seeds || seed > failed.load(SeqCst) {
                            return games;
                        }
                        let t = std::time::Instant::now();
                        let one = std::panic::AssertUnwindSafe(|| one_seed(seed, start));
                        let game = std::panic::catch_unwind(one).map_err(|p| {
                            failed.fetch_min(seed, SeqCst);
                            let what = p
                                .downcast_ref::<String>()
                                .map(String::as_str)
                                .or_else(|| p.downcast_ref::<&str>().copied())
                                .unwrap_or("a panic");
                            // A panic inside the engine (an index out of
                            // range) knows no seed: name it.
                            if what.contains("(seed ") {
                                what.to_string()
                            } else {
                                format!("{what} (seed {seed})")
                            }
                        });
                        games.push((seed, t.elapsed(), game));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    games.sort_by_key(|&(seed, ..)| seed);
    let (mut seen, mut ousted, mut lines) = (HashMap::new(), false, Vec::new());
    let mut spent = std::time::Duration::ZERO;
    for (seed, took, game) in games {
        let game = game.unwrap_or_else(|what| panic!("{what}"));
        spent += took;
        for k in game.seen {
            seen.entry(k).or_insert(seed);
        }
        ousted |= game.ousted;
        lines.push(game.line);
    }
    if from.is_none() && !quick() {
        golden(name, &lines, sweep.is_none());
    }
    stats(format!(
        "{name} seeds={seeds} core_s={:.1} wall_s={:.1}",
        spent.as_secs_f64(),
        began.elapsed().as_secs_f64()
    ));
    (seen, ousted)
}

fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// A core held while a seed plays: the fixtures run in parallel too, and
/// a seed per core across them all keeps the machine busy without
/// oversubscribing it (each fixture's workers wait their turn).
struct Core;

static FREE: std::sync::Mutex<Option<usize>> = std::sync::Mutex::new(None);
static FREED: std::sync::Condvar = std::sync::Condvar::new();

impl Core {
    fn take() -> Core {
        let mut free = FREE.lock().unwrap();
        while *free.get_or_insert_with(cores) == 0 {
            free = FREED.wait(free).unwrap();
        }
        *free = Some(free.unwrap() - 1);
        Core
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        let mut free = FREE.lock().unwrap();
        *free = free.map(|n| n + 1);
        FREED.notify_one();
    }
}

/// One seed's game: the decision kinds it took, whether it ended with an
/// oust and a full VP, its golden line.
struct Seed {
    seen: HashSet<String>,
    ousted: bool,
    line: String,
}

/// A seed, its wall time (a core's, `FUZZ_STATS`) and its game or failure.
type SeedRun = (u64, std::time::Duration, Result<Seed, String>);

/// One seed of `fuzz`: played, replayed every `REPLAY_EVERY`th.
fn one_seed(seed: u64, start: &dyn Fn(u64) -> Engine) -> Seed {
    let Played {
        e: played,
        vps,
        chosen,
        trail,
    } = play(seed, start);
    let game = Seed {
        seen: chosen.into_iter().map(spell).collect(),
        ousted: played.state.seats.iter().any(|s| s.ousted) && vps.iter().any(|&v| v >= 2),
        line: trail.line(seed, &played, &vps),
    };
    let hash = played.state.hash();
    if !seed.is_multiple_of(REPLAY_EVERY) {
        return game;
    }

    // Replay: the recorded decision log reproduces the identical game.
    // Numbered as `play` numbers it: rules read copies (Steely Tenacity's
    // retake, Gift of Proteus' earmark; an unnumbered one matches any
    // copy), and the state hash skips them (`Pile`, `Untracked`): a replay
    // without them diverges under equal hashes.
    let mut replayed = start(seed);
    zvtes::copies::number_unnumbered(&mut replayed);
    let mut cursor = 0;
    let replayed_vps = loop {
        match replayed.run() {
            Step::Decision(_) => {
                replayed.choose(played.log[cursor]);
                cursor += 1;
            }
            Step::Over(v) => break v,
        }
    };
    assert_eq!(
        cursor,
        played.log.len(),
        "log length mismatch (seed {seed})"
    );
    assert_eq!(replayed_vps, vps, "VP mismatch on replay (seed {seed})");
    assert_eq!(
        replayed.state.hash(),
        hash,
        "state hash mismatch on replay (seed {seed})"
    );
    game
}

// ---- Golden replays (DESIGN §7.3) ---------------------------------------------

/// Real decisions between two golden checkpoints.
const CHECKPOINT: usize = 64;

/// A game's golden trail: an FNV-1a fold of every real decision (seat,
/// window, option count, chosen index) and, every `CHECKPOINT` decisions,
/// of the state hash; the fold's low 32 bits are kept at each checkpoint to
/// localize a divergence.
struct Trail {
    fold: u64,
    checkpoints: Vec<u32>,
}

impl Default for Trail {
    fn default() -> Self {
        Trail {
            fold: 0xcbf2_9ce4_8422_2325,
            checkpoints: Vec::new(),
        }
    }
}

impl std::hash::Hasher for Trail {
    fn finish(&self) -> u64 {
        self.fold
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.fold = (self.fold ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

impl Trail {
    /// Before `e` takes option `idx` of `req`. The window by name: a label
    /// added elsewhere in the enum leaves the trail as it was.
    fn step(&mut self, e: &Engine, req: &DecisionRequest, idx: usize) {
        use std::hash::Hasher;
        // The label's `Debug` name, streamed (no allocation).
        struct Name<'a>(&'a mut Trail);
        impl std::fmt::Write for Name<'_> {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                self.0.write(s.as_bytes());
                Ok(())
            }
        }
        std::fmt::Write::write_fmt(&mut Name(self), format_args!("{:?}", req.window)).unwrap();
        self.write_u64(req.seat.index() as u64);
        self.write_u64(req.options.len() as u64);
        self.write_u64(idx as u64);
        if (e.log.len() + 1).is_multiple_of(CHECKPOINT) {
            self.write_u64(e.state.hash());
            self.checkpoints.push(self.fold as u32);
        }
    }

    /// `seed decisions turn vps final-hash : checkpoints…` (VPs in half
    /// points).
    fn line(&self, seed: u64, e: &Engine, vps: &[u32]) -> String {
        let vps: Vec<String> = vps.iter().map(u32::to_string).collect();
        let mut line = format!(
            "{seed} {} {} {} {:016x} :",
            e.log.len(),
            e.state.turn,
            vps.join(","),
            e.state.hash()
        );
        for c in &self.checkpoints {
            line.push_str(&format!(" {c:08x}"));
        }
        line
    }
}

/// Compare a sweep's lines with `tests/golden/<name>.txt` (the seeds both
/// have; all of them unless `FUZZ_SEEDS` changed the count, `full`), or
/// rewrite it under `GOLDEN_BLESS=1`.
fn golden(name: &str, lines: &[String], full: bool) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden");
    let path = format!("{dir}/{name}.txt");
    let header =
        format!("# seed decisions turn vps final-hash : a checkpoint every {CHECKPOINT} decisions");
    let bless = "GOLDEN_BLESS=1 cargo test --profile ci --test fuzz";
    if std::env::var("GOLDEN_BLESS").is_ok() {
        assert!(
            full,
            "{name}: FUZZ_SEEDS set; bless the fixture's own seeds"
        );
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(&path, format!("{header}\n{}\n", lines.join("\n"))).unwrap();
        return;
    }
    let Ok(text) = std::fs::read_to_string(&path) else {
        panic!(
            "{name}: no golden file {path}; if the games are meant to change, re-bless: {bless}"
        );
    };
    let mut want = text.lines();
    assert_eq!(
        want.next(),
        Some(header.as_str()),
        "{name}: golden header differs (checkpoint interval changed?); re-bless: {bless}"
    );
    let want: Vec<&str> = want.collect();
    let differ = lines.iter().zip(&want).filter(|(g, w)| g != w).count();
    if let Some((got, want)) = lines.iter().zip(&want).find(|(g, w)| g != w) {
        let seed = got.split(' ').next().unwrap();
        let cps = |l: &str| -> Vec<String> {
            let tail = l.split(" :").nth(1).unwrap_or("");
            tail.split_whitespace().map(String::from).collect()
        };
        let (g, w) = (cps(got), cps(want));
        let first = g.iter().zip(&w).take_while(|(a, b)| a == b).count();
        let range = if first < g.len().min(w.len()) {
            format!("{}..={}", first * CHECKPOINT + 1, (first + 1) * CHECKPOINT)
        } else {
            format!("{}.. (after the last checkpoint)", first * CHECKPOINT + 1)
        };
        panic!(
            "{name}: golden replay diverges at seed {seed} ({differ} of {} seeds differ), \
             first in decisions {range}\n  \
             golden: {}\n  now:    {}\n\
             inspect: FUZZ_TRACE=1 SEED_FROM={seed} cargo test --profile ci --test fuzz {name}\n\
             if the change is intended, re-bless: {bless}",
            lines.len(),
            want.split(" :").next().unwrap(),
            got.split(" :").next().unwrap(),
        );
    }
    assert!(
        !full || lines.len() == want.len(),
        "{name}: {} games, golden has {}; re-bless: {bless}",
        lines.len(),
        want.len()
    );
}

/// Coverage: random play must actually take every listed kind of decision,
/// or the invariants are not being exercised there (not under
/// `FUZZ_QUICK`); the seed taking the last one first, to `FUZZ_STATS`.
fn covers(name: &str, seen: &HashMap<String, u64>, kinds: &[&str]) {
    let last = kinds
        .iter()
        .filter_map(|k| seen.get(*k).map(|&s| (s, *k)))
        .max();
    stats(format!("{name} last_key={last:?}"));
    if quick() {
        return;
    }
    let missing: Vec<&&str> = kinds.iter().filter(|k| !seen.contains_key(**k)).collect();
    let mut taken: Vec<&String> = seen.keys().collect();
    taken.sort();
    assert!(
        missing.is_empty(),
        "decision kinds {missing:?} never taken by random play; taken: {taken:?}"
    );
}

/// A random table: `table` over `slice` (its vampires covering `extra`
/// Disciplines too), then `setup`; random play must take the first `plays`
/// slice cards' plays and every `covers` kind.
struct Fixture {
    slice: &'static [&'static str],
    extra: &'static [&'static str],
    plays: usize,
    covers: &'static [&'static str],
    setup: fn(&mut Engine, u64),
    /// At least one game must end before the time limit with an oust and
    /// a full VP awarded.
    ousts: bool,
    /// Seeds played (`SEEDS`).
    seeds: u64,
}

const BASE: Fixture = Fixture {
    slice: &[],
    extra: &[],
    plays: 0,
    covers: &[],
    setup: |_, _| {},
    ousts: false,
    seeds: 100,
};

fn run(name: &str, f: &Fixture) {
    let (seen, ousted) = fuzz(name, f.seeds, &|seed| {
        let mut e = table(seed, f.slice, f.extra);
        (f.setup)(&mut e, seed);
        e
    });
    let plays: Vec<String> = f.slice[..f.plays]
        .iter()
        .map(|n| format!("play:{n}"))
        .collect();
    let kinds: Vec<&str> = plays
        .iter()
        .map(String::as_str)
        .chain(f.covers.iter().copied())
        .collect();
    covers(name, &seen, &kinds);
    assert!(
        !f.ousts || ousted || quick(),
        "no oust in {} mid-game random games",
        f.seeds
    );
}

/// Whether a vampire is nowhere on the table yet (no contest to stage).
fn absent(e: &Engine, card: u16) -> bool {
    !e.state.minions.iter().any(|m| m.crypt_card() == Some(card))
        && !e
            .state
            .seats
            .iter()
            .any(|s| s.crypt.contains(&card) || s.uncontrolled.iter().any(|u| u.card == card))
}

/// One vampire per seat among the absent ones `of`, at up to `blood`.
fn per_seat(e: &mut Engine, of: impl Fn(&CryptCard) -> bool, blood: u8) {
    let cards: Vec<u16> = CRYPT
        .iter()
        .enumerate()
        .filter(|(i, c)| of(c) && absent(e, *i as u16))
        .map(|(i, _)| i as u16)
        .take(4)
        .collect();
    for (s, &card) in cards.iter().enumerate() {
        let blood = CRYPT[card as usize].capacity.min(blood);
        e.add_minion(SeatId(s as u8), card, blood, false);
    }
}

/// The named vampires, where absent, dealt around the table at 4 blood.
/// Appolonius, base (`false`) or advanced (`true`): his CRYPT index.
fn appolonius(adv: bool) -> u16 {
    (0..zvtes::crypt::CRYPT.len() as u16)
        .find(|&c| {
            let v = &zvtes::crypt::CRYPT[c as usize];
            v.name == "Appolonius" && v.adv == adv
        })
        .expect("Appolonius")
}

fn named(e: &mut Engine, names: &[&str]) {
    for (s, name) in names.iter().enumerate() {
        let card = find_card(name);
        if absent(e, card) {
            e.add_minion(SeatId((s % 4) as u8), card, 4, false);
        }
    }
}

/// Round 36's vampires (KRCG ids), A to K and L to Z: fixtures 36a, 36b.
const ROUND_36A_VAMPIRES: [u32; 32] = [
    200003, 200071, 200090, 200113, 200150, 200173, 200198, 200205, 200220, 200233, 200236, 200275,
    200281, 200290, 200323, 200352, 200357, 200386, 200394, 200416, 200446, 200483, 200509, 200544,
    200603, 200609, 200610, 200620, 200635, 200659, 200662, 200729,
];
const ROUND_36B_VAMPIRES: [u32; 32] = [
    200810, 200844, 200850, 200889, 200911, 200940, 200980, 201024, 201058, 201088, 201114, 201190,
    201219, 201225, 201228, 201237, 201259, 201276, 201319, 201337, 201357, 201380, 201425, 201427,
    201441, 201442, 201448, 201449, 201466, 201475, 201490, 201497,
];

/// The vampires of KRCG `ids`, where absent, dealt around the table at 4
/// blood (a name alone finds another group's: Amelia G2).
fn by_id(e: &mut Engine, ids: &[u32]) {
    for (s, &id) in ids.iter().enumerate() {
        let card = CRYPT.iter().position(|c| c.id == id).expect("in the crypt") as u16;
        if absent(e, card) {
            e.add_minion(SeatId((s % 4) as u8), card, 4, false);
        }
    }
}

/// One #[test] per fixture (run in parallel). The attribute shares its line
/// with the `fn`: scripts/rulings_v5.py reads a lone `#[test]` line as a
/// test function at column 0.
macro_rules! fuzz_tests {
    ($($(#[$doc:meta])* $name:ident: $fixture:expr;)*) => {$(
        $(#[$doc])*
        #[test] fn $name() {
            run(stringify!($name), &$fixture);
        }
    )*};
}

#[test]
fn random_games_from_the_opening_terminate_hold_invariants_and_replay() {
    let (seen, _) = fuzz(
        "random_games_from_the_opening_terminate_hold_invariants_and_replay",
        SEEDS,
        &opening,
    );
    covers(
        "random_games_from_the_opening_terminate_hold_invariants_and_replay",
        &seen,
        &[
            "pass",
            "burn_edge",
            "bleed",
            "hunt",
            "declare_block",
            "transfer",
            "withdraw",
            "draw_crypt",
            "influence_out",
            "discard",
        ],
    );
}

/// Two seats: VEKN's two-player variant (`Format::TwoPlayer`) from the
/// opening, the precons dealt.
#[test]
fn random_two_player_games_from_the_opening_terminate_hold_invariants_and_replay() {
    let (seen, _) = fuzz(
        "random_two_player_games_from_the_opening_terminate_hold_invariants_and_replay",
        SEEDS,
        &|seed| Engine::new(seed, 2),
    );
    covers(
        "random_two_player_games_from_the_opening_terminate_hold_invariants_and_replay",
        &seen,
        &[
            "pass",
            "bleed",
            "hunt",
            "transfer",
            "influence_out",
            "pay_contest",
        ],
    );
}

fuzz_tests! {
    /// The mid-game position (`table`): torpor, referendums, contests, card
    /// plays and ousts.
    random_games_from_midgame_reach_torpor_referendums_contests_plays_and_ousts: Fixture {
        slice: SLICE,
        covers: &[
            "leave_torpor",
            "rescue",
            "pay_rescue",
            "diablerie",
            "cast_votes",
            "cast_edge",
            "pay_contest",
            "yield_contest",
            "set_x",
            "play:Villein",
            "play:Sudden Reversal",
            "play:Bonding",
            "play:Earth Control",
            "play:Conditioning",
            "play:Consign to Oblivion",
            "play:Form of the Cobra",
            "hand_strike",
            "use_maneuver",
            "use_press",
            "continue_action",
            "play:Flash",
            "play:Torn Signpost",
            "play:Roundhouse",
            "play:Body Flare",
            "play:Theft of Vitae",
            "play:Majesty",
            "play:Side Strike",
            "play:Blur",
            "play:Immortal Grapple",
            "play:Hidden Strength",
            "play:Soak",
            "play:Indomitability",
            "play:Claws of the Dead",
            "play:Taste of Vitae",
            "play:Telepathic Tracking",
            "play:Cats' Guidance",
            "play:Form of Mist",
            "play:Eyes of Argus",
            "play:Deflection",
            // ("play:Archon Investigation" needs a bleed of 4 against a seat
            // with 3 pool: taken at 400 seeds only; scripted in
            // tests/mechanics/bleed.rs.)
            "play:Homunculus",
            "ability:Homunculus",
            "allocate_to",
            "choose_seat",
            "cast_card_vote",
            "burn_for_vote",
            "play:Kine Resources Contested",
            "play:Conservative Agitation",
            "play:Ancilla Empowerment",
            "play:Anarchist Uprising",
            "play:Domain Challenge",
            "play:Neonate Breach",
            "play:Bewitching Oration",
            "play:Scalpel Tongue",
            "choose_minion",
            "choose_clan",
            "play:Reckless Agitation",
            "play:Camarilla's Iron Fist",
            "play:Parity Shift",
            "play:Consanguineous Boon",
            "play:Anarch Salon",
            "play:Banishment",
            "play:Expulsion",
            "play:Ominous Chorus",
            "play:Perfect Paragon",
            "play:Old Friends",
            "play:Party Out Of Bounds",
            "play:Protected District",
            "play:Scorn of Adonis",
            "play:Telepathic Vote Counting",
            "play:Delaying Tactics",
            // (Closed Session needs a prince or justicar in the polling
            // step before anyone votes — random play votes early, and the
            // play comes and goes as the slice reshuffles hands: scripted in
            // tests/politics.rs.)
            "play:Voter Captivation",
            "play:Anarch Revolt",
            "ability:Anarch Revolt",
            "play:Guardian Angel",
            "ability:Guardian Angel",
            "ability:Saku Pihlajamäki",
            "ability:Aisha az-Zahra",
            // (Alexa Draper's and Yewon Ong's votes need a card requiring
            // Dominate / Oblivion in hand at a polling step: they come and go
            // with the fixture; scripted in tests/vampires.rs.)
            "ability:Larissa Moreira",
            "ability:Kalinda",
            "ability:Alicia Cortez",
            "ability:Aline Gädeke",
            // (Ilonka needs a successful bleed at her Methuselah while she
            // is ready: taken at 600 seeds only since slice 12b reshuffled
            // the fixture; scripted in tests/vampires.rs.)
            "play:Creeping Sabotage",
            "ability:Creeping Sabotage",
            "play:Blood Doll",
            "ability:Blood Doll",
            "play:Vessel",
            "ability:Vessel",
            "burn_in_play",
            "play:Papillon",
            "ability:Papillon",
            "play:Carfax Abbey",
            "ability:Carfax Abbey",
            "play:Fame",
            "play:Tension in the Ranks",
            "ability:Tension in the Ranks",
            "play:Smiling Jack, The Anarch",
            "ability:Smiling Jack, The Anarch",
            "play:Dreams of the Sphinx",
            "ability:Dreams of the Sphinx",
            "play:Barrens, The",
            "ability:Barrens, The",
            "play:Coven, The",
            "ability:Coven, The",
            "play:Constant Revolution",
            "ability:Constant Revolution",
            "play:Elder Library",
            "play:Visit from the Capuchin",
            "play:Wake with Evening's Freshness",
            "play:Mirror Walk",
            "play:Sport Bike",
            "play:Unlicensed Taxicab",
            // (Treasured Samadji needs a Ravnos to equip and its dodge a
            // Ravnos bearer in a combat — rare in random hands: scripted in
            // tests/mechanics/equipment.rs.)
            "play:Codex of the Edenic Groundskeepers",
            "ability:Codex of the Edenic Groundskeepers",
            "play:Stolen Police Cruiser",
            "ability:Stolen Police Cruiser",
            "play:Bowl of Convergence",
            "play:.44 Magnum",
            "ability:.44 Magnum",
            "play:AK-47",
            "ability:AK-47",
            "play:Assault Rifle",
            // (Assault Rifle's strike comes and goes as the slices reshuffle
            // hands and combats: no key.)
            "play:Flamethrower",
            // (Flamethrower strikes and the melee weapons' — Femur of
            // Toomler, Kali's Fang and Righteous Blade need their clan to
            // equip — are rare in random combats and come and go as the
            // slice reshuffles hands; Ivory Bow takes the aggravated ranged
            // kind, and melee strikes are scripted in
            // tests/mechanics/weapons.rs.)
            "play:Ivory Bow",
            // (ability:Ivory Bow: starved once political cards alike in hand
            // became one vote choice; scripted in tests/vampires.rs.)
            "play:Femur of Toomler",
            "play:Kali's Fang",
            "play:Sniper Rifle",
            // (ability:Sniper Rifle: starved once copies alike in hand
            // became one choice; scripted in tests/mechanics/weapons.rs.)
            "play:Kevlar Vest",
            "ability:Kevlar Vest",
            "play:Righteous Blade",
            "play:Magic of the Smith",
            "find_card",
            "play:Vast Wealth",
            "ability:Vast Wealth",
            // play:Black Market Cache: starved once 9c-ii vampires joined the
            // random stream; scripted in tests/mechanics/draws.rs.
            // (Shilmulo Tarot needs a Ravnos to equip, and its unlock move a
            // Ravnos bearer living until its unlock phase — rare at random
            // tables, the play coming and going as printed vampire text
            // shifts the games: scripted in tests/mechanics/draws.rs.)
            // draw_stored: past 300 seeds since the block changes of
            // rules-qa 48.5/48.6 (within 600); tests/mechanics/draws.rs covers
            // it.
            "play:Heart of Nizchetus",
            "ability:Heart of Nizchetus",
            "bottom",
            "equip_from",
            "take_equipment",
            // (Smiling Jack's pool unit elides when it is the only source and
            // is seldom picked against several vampires: no key.)
            "burn_blood_from",
            // Slice 9d: printed actions. (Sakhar and Dominica, one copy
            // each in the Salubri crypt, are seldom in play at random
            // tables; Elen Kamjian's mandatory bleed is her only option and
            // elides: scripted in tests/vampires.rs.)
            // (ability:Seraphina: starved once the rescue's split moved to
            // its announcement; scripted in tests/mechanics/allies.rs and
            // tests/vampires.rs.)
            // Lenelle's ability: no longer reached within 600 seeds since the
            // reshuffle of rules-qa 47.2; vampires.rs covers it.
            "ability:Theo Bell",
            // (Anarch Revolt's and Fame's riders are decisions only when
            // ordered against another unlock effect; alone they elide, so
            // no key.)
        ],
        ousts: true,
        seeds: 300,
        ..BASE
    };
    /// Slice 10: random tables whose libraries are the allies and retainers.
    random_games_with_allies_and_retainers_hold_invariants_and_replay: Fixture {
        slice: ALLY_SLICE,
        covers: &[
            // (Feral Hound needs a Ravnos to employ it, City Star Taxi's
            // ability a Ravnos acting beside it, Double Deuce's rider a
            // hurt Double Deuce, The Vozhd of Gravesend's cancel an
            // opposing strike card in its combat — rare at these tables:
            // scripted in tests/mechanics/allies.rs.)
            "play:47th Street Royals",
            "ability:47th Street Royals",
            "play:City Star Taxi",
            "play:Dog Pack",
            "play:Double Deuce",
            "play:Murder of Crows",
            "play:Political Ally",
            "play:Raptor",
            "play:Raven Spy",
            "play:Screamer",
            "ability:Screamer",
            "play:Szlachta Bodyguard",
            "ability:Szlachta Bodyguard",
            "play:Szlachta Assistant",
            "ability:Szlachta Assistant",
            "play:Vozhd of Sofia, The",
            "ability:Vozhd of Sofia, The",
            "play:Vozhd of Szczecin, The",
            "ability:Vozhd of Szczecin, The",
            "play:War Ghoul",
            "ability:War Ghoul",
            "burn_in_play",
            "play:Bone Shambler",
            "ability:Bone Shambler",
            "play:Crypt's Sons",
            "ability:Crypt's Sons",
            "play:Underbridge Stray",
            "ability:Underbridge Stray",
            "play:Vagabond Mystic",
            "ability:Vagabond Mystic",
            "play:Aggressive Corpse",
            "ability:Aggressive Corpse",
            "play:Entrancement",
            "play:Far Mastery",
            "play:Invigorate",
            "play:Libertas",
            "play:Slaughtering the Herd",
            "ability:Slaughtering the Herd",
            "play:Visions of Gehenna",
            "play:Rotting Behemoth",
            "play:Vozhd of Gravesend, The",
            "play:Vozhd of Juiz de Fora, The",
            "play:Spectral Servitor",
            "rider:Spectral Servitor",
            "play:Owl Companion",
        ],
        seeds: 300,
        ..BASE
    };
    /// Slice 11a: random tables whose libraries are the pre-built decks' cards
    /// built from the existing vocabulary.
    random_games_with_precon_cards_hold_invariants_and_replay: Fixture {
        slice: PRECON_SLICE,
        extra: &["OBF"],
        covers: &[
            "play:Govern the Unaligned",
            "play:Enchant Kindred",
            "play:Intimidation",
            "play:Heart of the City",
            "play:Lost in Crowds",
            "play:Swallowed by the Night",
            "play:Resist Earth's Grasp",
            "play:Aire of Elation",
            "play:Foreshadowing Destruction",
            "play:On the Qui Vive",
            "play:Shadow Sentinel",
            "play:Guard Dogs",
            "play:Spirit's Touch",
            "play:Instinctive Reaction",
            "play:Precognition",
            "use_prevent",
            "play:Second Tradition: Domain",
            "play:Deep Ecology",
            "play:One With the Land",
            "play:Form of the Bat",
            "play:Truth in Darkness",
            "unlock_for_blood",
            "play:Organized Resistance",
            "play:Eyes of the Wild",
            // (Eyes of the Wild's burn needs its Gangrel attempting against
            // more stealth with blood left — rare at these tables:
            // scripted in tests/precon.rs.)
            "play:Night Terrors",
            "play:Stygian Shroud",
            "play:Forced Confessional",
            "play:True Love's Face",
            "play:Where the Veil Thins",
            "play:Faceless Night",
            "pay_to_cancel",
            "pay_block_toll",
            "play:Direct Intervention",
            "play:Wash",
            "play:Telepathic Misdirection",
            "play:My Enemy's Enemy",
            "play:Enhanced Senses",
            "play:Earth Meld",
            "play:Pursuit",
            "play:Arms of Ahriman",
            "play:Quickness",
            "play:Rego Motum",
            "play:Life in the City",
            "play:Misdirection",
            "play:Information Highway",
            // (Thing needs a Gangrel acting and one in its uncontrolled
            // region — rare at these tables: scripted in tests/precon.rs.)
            "play:Monkey Wrench",
            "play:Bait and Switch",
            "play:Protection Racket",
            "play:Warrens, The",
            "play:Apportation",
            "play:Walk of Flame",
            "play:Labyrinth, The",
            "ability:Labyrinth, The",
            "play:Elysian Fields",
            "ability:Elysian Fields",
            // (Backways competes with the other masters for the master
            // phase action — starved at these tables since 11d; the same
            // macro as The Labyrinth, scripted in tests/precon.rs.)
            // (Backways' lock needs its controller's acting Gangrel under a
            // block attempt — rare at these tables; the same macro as The
            // Labyrinth, scripted in tests/precon.rs.)
            "play:Opium Den",
            "ability:Opium Den",
            "play:Market Square",
            "ability:Market Square",
            "set_x",
        ],
        seeds: 170,
        ..BASE
    };
    /// Slices 11e and 11ab: title cards, vote locations and archetypes, the
    /// pool's last political actions, with political actions to vote on and
    /// a few strikes to fight with; an Independent
    /// Salubri per seat for Saulot's Guiding Wisdom and Valerius to steal
    /// princes' titles.
    random_games_with_titles_and_political_actions_hold_invariants_and_replay: Fixture {
        slice: &[
            "Toreador Justicar",
            "Saulot's Guiding Wisdom",
            "Rebel",
            "Perfectionist",
            "Saulot's Avenging Fist",
            "Saulot's Healing Touch",
            "Amici Noctis",
            "Elysium: The Palace of Versailles",
            "Power Structure",
            "Ventrue Headquarters",
            "Anarchist Uprising",
            "Kine Resources Contested",
            "Consanguineous Boon",
            "Bewitching Oration",
            "Roundhouse",
            "Soak",
            "Archon",
            "Disputed Territory",
            "Malkavian Justicar",
            "Raising the Portcullis",
            "Revolutionary Council",
            "Mobile HQ, Operation Antigen",
            "Parthenon, The",
            "Living Manse",
            ".44 Magnum",
            "Villein",
        ],
        covers: &[
            "play:Toreador Justicar",
            "play:Saulot's Guiding Wisdom",
            "ability:Saulot's Guiding Wisdom",
            "play:Rebel",
            "play:Elysium: The Palace of Versailles",
            "ability:Elysium: The Palace of Versailles",
            "play:Power Structure",
            "ability:Power Structure",
            "play:Ventrue Headquarters",
            "ability:Ventrue Headquarters",
            "ability:Valerius",
            "play:Perfectionist",
            "ability:Perfectionist",
            "play:Saulot's Avenging Fist",
            "ability:Saulot's Avenging Fist",
            "play:Saulot's Healing Touch",
            "ability:Saulot's Healing Touch",
            "play:Amici Noctis",
            "choose_minion",
            "pay_contest",
            "yield_contest",
            "play:Archon",
            "play:Disputed Territory",
            "play:Malkavian Justicar",
            "play:Raising the Portcullis",
            "play:Revolutionary Council",
            "ability:Archon",
            "ability:Raising the Portcullis",
            "choose_card",
            "allocate_to_card",
        ],
        setup: |e, seed| {
            per_seat(
                e,
                |c| c.clan == "Salubri" && c.sect == Some(zvtes::crypt::Sect::Independent),
                3,
            );
            let valerius = find_card("Valerius");
            if absent(e, valerius) {
                e.add_minion(SeatId((seed % 4) as u8), valerius, 4, false);
            }
        },
        seeds: 240,
        ..BASE
    };
    /// Slice 11f: the combat staples, with weapons, dodges, additional strikes
    /// and Fortitude prevention to meet them; a Banu Haqim of Blood Sorcery per
    /// seat for Hunger of Marduk.
    random_games_with_combat_staples_hold_invariants_and_replay: Fixture {
        slice: &[
            "Blood Rage",
            "Soul Burn",
            "Carrion Crows",
            "Hunger of Marduk",
            "Bear's Skin",
            "Dust Up",
            "Form of the Wolf",
            "Rolling with the Punches",
            "Sculpt the Flesh",
            "Touch of Oblivion",
            "Pass Through Shadow",
            "Slam",
            "Aid from Bats",
            "Pack Alpha",
            "Raven Spy",
            "Voracious Vermin",
            "Weighted Walking Stick",
            ".44 Magnum",
            "Side Strike",
            "Quickness",
            "Majesty",
            "Soak",
            "Hidden Strength",
            "Roundhouse",
        ],
        covers: &[
            "play:Blood Rage",
            "play:Soul Burn",
            "play:Carrion Crows",
            "play:Hunger of Marduk",
            "round_strike",
            "play:Bear's Skin",
            "play:Dust Up",
            "play:Form of the Wolf",
            "play:Rolling with the Punches",
            "play:Sculpt the Flesh",
            "play:Touch of Oblivion",
            "play:Pass Through Shadow",
            "play:Slam",
            "play:Aid from Bats",
            "play:Pack Alpha",
            "play:Voracious Vermin",
            "play:Weighted Walking Stick",
            // (The committed strike is the lone option at its strike
            // choice, elided: scripted in tests/precon.rs.)
            "employ_from_hand",
        ],
        setup: |e, _| {
            per_seat(
                e,
                |c| {
                    c.clan == "Banu Haqim"
                        && c.disciplines.iter().any(|d| d.eq_ignore_ascii_case("tha"))
                },
                4,
            )
        },
        seeds: 30,
        ..BASE
    };
    /// Slices 11k, 11l and 11n: action modifiers and reactions, the cards
    /// remembering a Methuselah and Eagle's Sight, with blocks to modify and
    /// stealth past, bleeds to react to and redirect, actions directed at
    /// others and cards to cancel; a Salubri of Dominate per seat for
    /// Unleashing the Bestial Soul.
    random_games_with_action_modifiers_hold_invariants_and_replay: Fixture {
        slice: &[
            "Cloak the Gathering",
            "Veil the Legions",
            "Daring the Dawn",
            "Freak Drive",
            "Seduction",
            "Sleeping Mind, The",
            "Unleashing the Bestial Soul",
            "Visions of Zapathasura",
            "Change of Target",
            "Shadow Cloak",
            "Spying Mission",
            "Shadow Cast",
            "Eagle's Sight",
            "Form of Mist",
            "Deflection",
            "Enhanced Senses",
            "Direct Intervention",
            "Roundhouse",
        ],
        extra: &["OBF", "OBL"],
        plays: 14,
        covers: &[
            "ability:Shadow Cast",
        ],
        setup: |e, _| {
            per_seat(
                e,
                |c| {
                    c.clan == "Salubri"
                        && c.disciplines.iter().any(|d| d.eq_ignore_ascii_case("dom"))
                },
                4,
            )
        },
        seeds: 70,
        ..BASE
    };
    /// Slice 11o: action cards — bleeds with riders, combat-entering actions,
    /// cards put on the acting vampire.
    random_games_with_action_cards_hold_invariants_and_replay: Fixture {
        slice: &[
            "Feast of the Soul's Secrets",
            "Fleetness",
            "Hunter's Mark",
            "Line Brawl",
            "Show of Force",
            "Shroud of Decay",
            "Rewilding",
            "Preternatural Strength",
            "Heroic Might",
            "Rutor's Hand",
            "Monstrous Form",
            "Touch of Valeren",
            "Biothaumaturgic Experiment",
            "Revelations",
            "Raven Spy",
            "Elysian Fields",
        ],
        extra: &["OBL"],
        covers: &[
            "play:Fleetness",
            "play:Hunter's Mark",
            "play:Show of Force",
            "play:Shroud of Decay",
            "play:Preternatural Strength",
            "play:Heroic Might",
            "play:Rutor's Hand",
            "play:Monstrous Form",
            "play:Touch of Valeren",
            "play:Revelations",
        ],
        seeds: 30,
        ..BASE
    };
    /// Slice 11m: corruption counters and the multi-Discipline Anarch bleeds;
    /// an Anarch of Obfuscate, Presence and Protean per seat (the bleeds'
    /// requirement), Faruq Abd al-Qadir and Aniel.
    random_games_with_corruption_hold_invariants_and_replay: Fixture {
        slice: &[
            "Platinum Protocol, The",
            "Break the Bonds",
            "Enchanting Gaze",
            "Revelation of the Serpent",
            "Enhanced Senses",
            "Majesty",
        ],
        extra: &["OBF"],
        plays: 4,
        covers: &["ability:Aniel", "burn_corruption_to_fail"],
        setup: |e, _| {
            named(
                e,
                &[
                    "Jenny Silver",
                    "Crystal Lynn",
                    "Nonu Dis",
                    "Hesha Ruhadze",
                    "Faruq Abd al-Qadir",
                    "Aniel",
                ],
            )
        },
        seeds: 210,
        ..BASE
    };
    /// Slice 11p and the hunting grounds: the second wave of action cards,
    /// the clans' hunting grounds and the legacy equipment and retainers; a
    /// Hecata per seat (The Gate of Acheron, Pit of Contemplation).
    random_games_with_action_cards_wave2_and_hunting_grounds_hold_invariants_and_replay: Fixture {
        slice: &[
            "Obedient Flesh",
            "Gate of Acheron, The",
            "Pit of Contemplation",
            "Deep Song",
            "Puppet Master",
            "Academic Hunting Ground",
            "Asylum Hunting Ground",
            "Biotech Company Hunting Ground",
            "Library Hunting Ground",
            "Park Hunting Ground",
            "Political Hunting Ground",
            "Slum Hunting Ground",
            "Society Hunting Ground",
            "Temple Hunting Ground",
            "Underworld Hunting Ground",
            "Uptown Hunting Ground",
            "Warzone Hunting Ground",
            "Zoo Hunting Ground",
            "Camera Phone",
            "Laptop Computer",
            "Mr. Winthrop",
            "Revenant",
            "On the Qui Vive",
        ],
        plays: 22,
        covers: &[
            "ability:Puppet Master",
            "ability:Gate of Acheron, The",
            "ability:Pit of Contemplation",
            "ability:Academic Hunting Ground",
            // (ability:Asylum Hunting Ground: starved once the rescue's
            // split moved to its announcement; the same hunting_ground!
            // definition as Academic Hunting Ground's, scripted in
            // tests/mechanics/allies.rs.)
            "ability:Biotech Company Hunting Ground",
            "ability:Library Hunting Ground",
            // (Park Hunting Ground needs a Ravnos to put it in play and
            // seldom stays in play to an unlock phase; the same macro as
            // the others: no ability key.)
            "ability:Political Hunting Ground",
            "ability:Slum Hunting Ground",
            "ability:Society Hunting Ground",
            "ability:Temple Hunting Ground",
            "ability:Underworld Hunting Ground",
            "ability:Uptown Hunting Ground",
            "ability:Warzone Hunting Ground",
            "ability:Zoo Hunting Ground",
            "ability:Camera Phone",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Gebeyehu Abdu",
                    "Monica Giovanni",
                    "Hiromitsu Asano",
                    "Alek König",
                ],
            )
        },
        seeds: 310,
        ..BASE
    };
    /// Slice 11q: the precon masters (and Childe of the Revolution, which
    /// fetches Discipline masters).
    random_games_with_masters_hold_invariants_and_replay: Fixture {
        slice: &[
            "Celerity",
            "Dominate",
            "Obfuscate",
            "Oblivion",
            "Potence",
            "Protean",
            "Childe of the Revolution",
            "Arcane Library",
            "Art Museum",
            "Ecoterrorists",
            "Wasserschloss Anif, Austria",
            "Wider View",
            "Family Gathering",
            "Powerbase: Montreal",
            "Rack, The",
            "Anarch Troublemaker",
            "Powerbase: Los Angeles",
            "Garibaldi-Meucci Museum",
            "Anarch Free Press, The",
            "Channel 10",
            "Creepshow Casino",
            "Club Illusion",
            "Haqim's Law: Retribution",
            "Pentex(TM) Subversion",
            "Haven Uncovered",
            "Chantry",
            "Toreador Grand Ball",
            "Priority Contract",
            "Frontal Assault",
            "Piper",
            "Crypt's Sons",
            "Raven Spy",
            "47th Street Royals",
            "Warsaw Station",
            "Anarch Railroad",
            "Fortune Teller Shop",
            "KRCG News Radio",
            "Carver's Meat Packing and Storage",
            "Meditative Grove",
            "Week of Nightmares",
            "Living Manse",
            "Sword of the Archangel",
        ],
        covers: &[
            "play:Oblivion",
            "play:Potence",
            "play:Childe of the Revolution",
            "take_from",
            "play:Rack, The",
            "ability:Rack, The",
            "ability:Powerbase: Montreal",
            "ability:Anarch Troublemaker",
            "ability:Wider View",
            "ability:Wasserschloss Anif, Austria",
            "ability:Powerbase: Los Angeles",
            "play:Toreador Grand Ball",
            "play:Priority Contract",
            "play:Piper",
            "ability:Frontal Assault",
            "ability:Haven Uncovered",
            "ability:Pentex(TM) Subversion",
            "ability:Club Illusion",
            "ability:Warsaw Station",
            "ability:Anarch Railroad",
            "ability:KRCG News Radio",
            "play:Carver's Meat Packing and Storage",
        ],
        seeds: 40,
        ..BASE
    };
    /// Slice 11s: the second wave of combat cards.
    random_games_with_combat_cards_wave_2_hold_invariants_and_replay: Fixture {
        slice: &[
            "Blood Fury",
            "No Trace",
            "Shadow Shift",
            "Wolf Claws",
            "Rapid Change",
            "Diversion",
            "Lightning Reflexes",
            "Wind Dance",
            "Anticipation",
            "Terror Frenzy",
            "Tranquility Shield",
            "Flesh of Marble",
            "Weather Control",
            "Disarm",
            "Hide the Mind",
            "Angel's Gift",
            "Contraband",
            "Martyr's Resilience",
            "Righteous Blade",
            ".44 Magnum",
            "Owl Companion",
            "Pursuit",
            "Quickness",
            "Slam",
            "Telepathic Misdirection",
            "Meditative Grove",
        ],
        extra: &["OBF"],
        plays: 18,
        covers: &[
            "ability:Disarm",
        ],
        seeds: 60,
        ..BASE
    };
    /// Slice 11t: the second wave of reactions and action modifiers.
    random_games_with_reactions_wave_2_hold_invariants_and_replay: Fixture {
        slice: &[
            "Threats",
            "Forgotten Labyrinth",
            "Go-getter",
            "Elder Impersonation",
            "Beast Meld",
            "Paths in Two Worlds",
            "Dawn Operation",
            "Dogged Pursuit",
            "Elder Intervention",
            "Forced Awakening",
            "Forced Vigilance",
            "Melange",
            "Rat's Warning",
            "Redirection",
            "Sense the Savage Way",
            "Telepathic Counter",
            "Bone Shambler",
            ".44 Magnum",
            "Lost in Crowds",
            "Precognition",
            "Form of Mist",
        ],
        extra: &["OBF"],
        plays: 16,
        covers: &[
            "withdraw_from_game",
            "ability:Dogged Pursuit",
            "ability:Melange",
        ],
        seeds: 100,
        ..BASE
    };
    /// Slice 11u: the pool's actions, wave 1.
    random_games_with_pool_actions_wave_1_hold_invariants_and_replay: Fixture {
        slice: &[
            "Scouting Mission",
            "Social Charm",
            "Public Trust",
            "Restoration",
            "Fifth Tradition: Hospitality",
            "Fourth Tradition: The Accounting",
            "Umbrous Clutch",
            "Hunting the Beast",
            "Make the Misere",
            "Mind Numb",
            "Propaganda",
            "Conceal",
            "Dominate Kine",
            "Graverobbing",
            ".44 Magnum",
            "Elysian Fields",
            "Telepathic Counter",
            "Lost in Crowds",
        ],
        extra: &["OBF"],
        plays: 14,
        covers: &[
        ],
        seeds: 30,
        ..BASE
    };
    /// Slice 11v: the pool's actions, wave 2.
    random_games_with_pool_actions_wave_2_hold_invariants_and_replay: Fixture {
        slice: &[
            "Army of Rats",
            "Judgment: Camarilla Segregation",
            "Tier of Souls",
            "Phantasmagoria",
            "Aranthebes, The Immortal",
            "Fee Stake: Boston",
            "Fee Stake: New York",
            "Fee Stake: Seattle",
            "Waters of Duat",
            "Split the Veil",
            "Psychophagia",
            "Khabar: Glory",
            "Open War",
            "Screamer",
            "Bone Shambler",
            "Elysian Fields",
            "Graverobbing",
        ],
        extra: &["OBF"],
        plays: 13,
        covers: &[
            "ability:Army of Rats",
            "ability:Judgment: Camarilla Segregation",
            "ability:Tier of Souls",
            "ability:Phantasmagoria",
            "ability:Aranthebes, The Immortal",
            "ability:Fee Stake: Boston",
            "ability:Split the Veil",
            "ability:Open War",
            "rider:Army of Rats",
            "rider:Judgment: Camarilla Segregation",
            "rider:Khabar: Glory",
        ],
        seeds: 60,
        ..BASE
    };
    /// Slice 11w: the pool's masters, wave 1.
    random_games_with_pool_masters_wave_1_hold_invariants_and_replay: Fixture {
        slice: &[
            "Parthenon, The",
            "Dummy Corporation",
            "Ferraille",
            "Oxford University, England",
            "Black Throne, The",
            "Kumpania",
            "Sight Beyond Sight",
            "Charisma",
            "Giant's Blood",
            "Golconda: Inner Peace",
            "Grooming the Protégé",
            "Gangrel Revel",
            "Khabar: Community, The",
            "New Carthage",
            "Mob Connections",
            "Fragment of the Book of Nod",
            "Brujah Debate",
            "Priority Contract",
            "Anarchist Uprising",
            "Double Deuce",
            "Political Ally",
        ],
        extra: &["OBF"],
        plays: 17,
        covers: &[
            "ability:Black Throne, The",
            "ability:Brujah Debate",
            "ability:Dummy Corporation",
            "ability:Ferraille",
            "ability:Fragment of the Book of Nod",
            "ability:Gangrel Revel",
            "ability:Khabar: Community, The",
            "ability:Kumpania",
            "ability:Mob Connections",
            "ability:Oxford University, England",
            "ability:Parthenon, The",
            "rider:Black Throne, The",
        ],
        seeds: 240,
        ..BASE
    };
    /// Slice 11x: the pool's masters, wave 2.
    random_games_with_pool_masters_wave_2_hold_invariants_and_replay: Fixture {
        slice: &[
            "WMRH Talk Radio",
            "Rumor Mill, Tabloid Newspaper, The",
            "Monster",
            "Dabbler",
            "Dead Pool",
            "Alamut",
            "Cappadocian Crypt",
            "Powerbase: Munich",
            "Twilight Camp",
            "Mithraeum, London, The",
            "Mithraic Cultist",
            "Anarchist Uprising",
            "Make the Misere",
            "Umbrous Clutch",
            "Lost in Crowds",
        ],
        extra: &["OBF", "OBL"],
        plays: 11,
        covers: &[
            "ability:Alamut",
            "ability:Cappadocian Crypt",
            "ability:Dead Pool",
            "ability:Mithraeum, London, The",
            "ability:Monster",
            "ability:Powerbase: Munich",
            "ability:Rumor Mill, Tabloid Newspaper, The",
            "ability:Twilight Camp",
            "ability:WMRH Talk Radio",
        ],
        seeds: 200,
        ..BASE
    };
    /// Slice 11y: the pool's masters, wave 3.
    random_games_with_pool_masters_wave_3_hold_invariants_and_replay: Fixture {
        slice: &[
            "Secure Haven",
            "Yoruba Shrine",
            "Cave of Apples",
            "British Museum, London, The",
            "Banishment",
            "Anarchist Uprising",
            "Umbrous Clutch",
            "Open War",
            "Living Manse",
            "Kevlar Vest",
            "Giant's Blood",
            "Villein",
            "Fleshforge Chamber",
            "Szlachta Assistant",
            "War Ghoul",
        ],
        extra: &["OBF", "OBL"],
        plays: 4,
        covers: &[
            "play:Fleshforge Chamber",
            "ability:Fleshforge Chamber",
            "ability:British Museum, London, The",
            "ability:Cave of Apples",
            "ability:Yoruba Shrine",
        ],
        seeds: 60,
        ..BASE
    };
    /// Slice 11z: the cost-reduction masters.
    random_games_with_cost_reductions_hold_invariants_and_replay: Fixture {
        slice: &[
            "Line, The",
            "Shard, London, The",
            "Ravnos Cache",
            "Ravnos Carnival",
            "Propaganda",
            "Public Trust",
            ".44 Magnum",
            "Kevlar Vest",
            "Parthenon, The",
            "Direct Intervention",
            "Wash",
            "Political Ally",
        ],
        extra: &["OBF"],
        plays: 4,
        covers: &[
            "ability:Line, The",
            "ability:Shard, London, The",
            "ability:Ravnos Cache",
            "rider:Line, The",
            "rider:Shard, London, The",
            "rider:Ravnos Cache",
            "rider:Ravnos Carnival",
        ],
        seeds: 30,
        ..BASE
    };
    /// Slice 11aa: the pool's last allies and equipment, Mobile HQ and Minion
    /// Tap.
    random_games_with_allies_and_equipment_hold_invariants_and_replay: Fixture {
        slice: &[
            "ECTU Operative",
            "Michael Harris, the Incinerator",
            "Valerie Diaz, Antigen Commander",
            "Mobile HQ, Operation Antigen",
            "Enhanced Coagulant",
            "Flaming Candle",
            "Ritual Goblet",
            "Minion Tap",
            "Villein",
            "Line Brawl",
            ".44 Magnum",
            "Soak",
            "Side Strike",
            "Conditioning",
        ],
        extra: &["OBF"],
        plays: 8,
        covers: &[
            "ability:ECTU Operative",
            "ability:Michael Harris, the Incinerator",
            "ability:Valerie Diaz, Antigen Commander",
            "ability:Mobile HQ, Operation Antigen",
            "ability:Enhanced Coagulant",
            "ability:Flaming Candle",
            // Ritual Goblet's unlock starves since a blocker left for
            // another is not offered again (rules-qa 48.6);
            // tests/precon.rs ritual_goblet_discounts_a_rescue_and_unlocks_once_a_turn
            // scripts it.
        ],
        seeds: 60,
        ..BASE
    };
    /// Slices 11ac–11ae: the pool's events.
    random_games_with_events_hold_invariants_and_replay: Fixture {
        slice: &[
            "Narrow Minds",
            "Torpid Blood",
            "Blood Weakens",
            "Thirst",
            "Fueled by Heart's Blood",
            "Blood Trade",
            "Nightmares upon Nightmares",
            "Restricted Vitae",
            "FBI Special Affairs Division",
            "Uncoiling, The",
            "Slow Withering, The",
            "Wormwood",
            "New Inquisition, The",
            "Rise of the Nephtali",
            "Absimiliard's Army",
            "Conquest of Humanity",
            "Recalled to the Founder",
            "Fall of the Camarilla",
            "Fall of the Sabbat",
            "Fourth Cycle, The",
            "Parthenon, The",
            "Telepathic Misdirection",
            "Conditioning",
        ],
        extra: &["OBF"],
        plays: 20,
        covers: &[
            "ability:Blood Trade",
            "ability:Absimiliard's Army",
            "ability:New Inquisition, The",
            "ability:Restricted Vitae",
            "ability:Uncoiling, The",
            "ability:Rise of the Nephtali",
            "ability:Conquest of Humanity",
        ],
        seeds: 70,
        ..BASE
    };
    /// Slice 12a: the last vampires' printed text, all of them dealt at the
    /// table, with the cards their text reads (Gangrel and Hecata actions,
    /// animals, Tzimisce and Hecata allies, locations, Toreador cards,
    /// Oblivion cards, a referendum, corruption; a directed action card, a
    /// dodge, a Protean strike).
    random_games_with_the_last_vampires_hold_invariants_and_replay: Fixture {
        slice: &[
            "Rewilding",
            "Dog Pack",
            "Raven Spy",
            "Aggressive Corpse",
            "Screamer",
            "War Ghoul",
            ".44 Magnum",
            "Elder Library",
            "Living Manse",
            "Toreador Grand Ball",
            "Ancilla Empowerment",
            "Scorn of Adonis",
            "Shadow Sentinel",
            "Vagabond Mystic",
            "Platinum Protocol, The",
            "Piper",
            "Revelations",
            "Side Strike",
            "Body Flare",
        ],
        extra: &["OBF"],
        plays: 16,
        // (The passive texts — the cost reductions, Regina's blood, the
        // rescue discounts, Alexander's, Sergio's and Mithras's tolls,
        // Daria's and Djeneba's surcharges, Abraham's and Lady Scarlett's
        // clans — take no decision of their own: covered by the invariants,
        // scripted in tests/vampires.rs.)
        covers: &[
            "ability:\"Mother\" Anja Giovanni",
            "ability:Guardian, The",
            "ability:Hel-Blá",
            "ability:Keegan",
            "ability:Luciano Carvalho",
            "ability:Roger de Camden",
            "ability:Sri Sansa",
            "ability:Tommaso Sforza",
            "resolve_printed",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Abraham Mellon",
                    "Adelino Da Silva",
                    "Alexander Silverson",
                    "Anne-Marie Bourgeois, Inconnu Recruiter",
                    "Doc Martina",
                    "Gnaeus Aemilius Augustinus",
                    "Hel-Blá",
                    "Keegan",
                    "Kuyén",
                    "Lady Scarlett Churchill",
                    "Luciano Carvalho",
                    "Máddji, Mistress of Szlachtas",
                    "Regina Blake",
                    "Roger de Camden",
                    "Sergio Bueno",
                    "Sri Sansa",
                    "Tommaso Sforza",
                    "\"Mother\" Anja Giovanni",
                    "Guardian, The",
                    "Daria",
                    "Djeneba",
                    "Marchesa Liliana",
                    "Mithras",
                    "Ragnar Nordstrom",
                ],
            )
        },
        seeds: 100,
        ..BASE
    };
    /// Slices 16a and 16b: the legacy additions for tournament decks, Life
    /// Boon's decision point before an oust reached from bleeds, costs,
    /// referendums and combat (pool from 2 to 9 per seat).
    random_games_with_legacy_additions_hold_invariants_and_replay: Fixture {
        slice: &[
            "Life Boon",
            "Life Boon",
            "Rötschreck",
            "Donnybrook",
            "Hell-for-Leather",
            "Ashur Tablets",
            "Jake Washington",
            "Ennoia's Theater",
            "Powerbase: Savannah",
            "Murmur of the False Will",
            "Saatet-ta",
            "Carlton Van Wyk",
            "Kine Resources Contested",
            "Conditioning",
            "Ivory Bow",
        ],
        covers: &[
            "play:Life Boon",
            "play:Rötschreck",
            "play:Ashur Tablets",
            "play:Jake Washington",
        ],
        ousts: true,
        seeds: 30,
        ..BASE
    };
    /// Reign of Stanislava (25th Anniversary): the deck's new cards, its
    /// five vampires dealt around the table (Inner Circle, archbishop,
    /// justicar, princes), a werewolf and a retainer to meet them.
    random_games_with_reign_of_stanislava_hold_invariants_and_replay: Fixture {
        slice: &[
            "Ancient Influence",
            "Enkil Cog",
            "Enkil Cog",
            "Fear of Mekhet",
            "Forced March",
            "Instantaneous Transformation",
            "Monastery of Shadows",
            "Permanent Vacation",
            "Political Stranglehold",
            "Reins of Power",
            "Zillah's Valley",
            "Kine Resources Contested",
            "Double Deuce",
            "Raptor",
        ],
        covers: &[
            "play:Enkil Cog",
            "ability:Enkil Cog",
            "play:Ancient Influence",
            "play:Reins of Power",
            "play:Fear of Mekhet",
            "ability:Monastery of Shadows",
            "play:Forced March",
            "play:Instantaneous Transformation",
            "play:Permanent Vacation",
            "ability:Hartmut Stover",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Stanislava",
                    "Hartmut Stover",
                    "Ingrid Rossler",
                    "Mark Decker",
                    "Xaviar",
                ],
            )
        },
        seeds: 30,
        ..BASE
    };
    /// The Endless Dance (30th Anniversary): the deck's new cards, its
    /// Toreador dealt around the table (a justicar, princes of Paris, Bogota
    /// and Gary), an equipment to confiscate, a reaction and a grapple to
    /// cancel.
    random_games_with_the_endless_dance_hold_invariants_and_replay: Fixture {
        slice: &[
            "Awe",
            "Business Pressure",
            "Camarilla Conclave",
            "Charismatic Aura",
            "Confiscation",
            "Loup",
            "Reinforcements",
            "Louvre, Paris, The",
            "Political Stranglehold",
            "Kine Resources Contested",
            "Delaying Tactics",
            "Immortal Grapple",
            ".44 Magnum",
            "Majesty",
        ],
        covers: &[
            "play:Awe",
            "play:Business Pressure",
            "play:Camarilla Conclave",
            "play:Confiscation",
            "play:Loup",
            "play:Reinforcements",
            "ability:Louvre, Paris, The",
            "ability:Camarilla Conclave",
            "ability:François Villon",
            "ability:Modius",
            "ability:Silvian Popescu",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Diana Iadanza",
                    "François Villon",
                    "Marcos Belegrad",
                    "Modius",
                    "Silvian Popescu",
                ],
            )
        },
        seeds: 30,
        ..BASE
    };
    /// Sabbat V5, the Path of Power and the Inner Voice: the deck's new
    /// cards, its titled vampires dealt around the table (cardinal, priscus,
    /// archbishops, bishops) and Lika on the path, with a political action to
    /// call. Unholy Sacrament wants a titled Sabbat vampire uncontrolled: not
    /// dealt here, its own test covers it.
    random_games_with_the_path_of_power_hold_invariants_and_replay: Fixture {
        slice: &[
            "Absolute Tyranny",
            "Black Forest Base",
            "Cardinal Benediction",
            "Catatonic Fear",
            "Cold War",
            "Día de los Muertos",
            "Dominant Personality",
            "Empires Fall",
            "Iron Glare",
            "Magnetic Authority",
            "Powerbase: Madrid",
            "Private Audience",
            "Privileged Position",
            "Regent",
            "Relentlessness",
            "Under Siege",
            "Unholy Sacrament",
            "Unthinkable Humiliation",
            "War of Ages",
            "Political Stranglehold",
        ],
        covers: &[
            "follow_path",
            "play:Absolute Tyranny",
            "play:Black Forest Base",
            "play:Cardinal Benediction",
            "play:Catatonic Fear",
            "play:Cold War",
            "play:Día de los Muertos",
            "play:Dominant Personality",
            "play:Empires Fall",
            "play:Iron Glare",
            "play:Magnetic Authority",
            "play:Powerbase: Madrid",
            "play:Private Audience",
            "play:Privileged Position",
            "play:Regent",
            "play:Relentlessness",
            "play:Under Siege",
            "play:Unthinkable Humiliation",
            "play:War of Ages",
            "ability:Black Forest Base",
            "ability:Powerbase: Madrid",
            "ability:Privileged Position",
            "ability:Regent",
            "ability:Under Siege",
            "ability:War of Ages",
            "ability:Aaradhya, The Callous Tyrant",
            "ability:Věnceslava, The Implacable",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Aaradhya, The Callous Tyrant",
                    "Damian",
                    "Khin Aye",
                    "Rexton \"Savage\" Abernathy",
                    "Üresség",
                    "Věnceslava, The Implacable",
                    "Concordia",
                    "Lika, The Purger",
                ],
            )
        },
        seeds: 30,
        ..BASE
    };
    /// Sabbat V5, the Path of Cathari: the deck's new cards, its vampires
    /// dealt around the table (a cardinal, archbishops, a bishop), with an
    /// action-ending card and a strike that unlocks against Kiss of
    /// Cathari's stun.
    random_games_with_the_path_of_cathari_hold_invariants_and_replay: Fixture {
        slice: &[
            "Enthrall",
            "Fever Pitch",
            "Forward Momentum",
            "Hedonism",
            "Hungry Coyote, The",
            "Kiss of Cathari",
            "Seeds of Terror",
            "Subversion",
            "Swift Cover",
            "Terrifying Visage",
            "Change of Target",
            "Majesty",
        ],
        covers: &[
            "play:Enthrall",
            "play:Fever Pitch",
            "play:Forward Momentum",
            "play:Hedonism",
            "play:Hungry Coyote, The",
            "play:Kiss of Cathari",
            "play:Seeds of Terror",
            "play:Subversion",
            "play:Swift Cover",
            "play:Terrifying Visage",
            "ability:Fever Pitch",
            "ability:Forward Momentum",
            "ability:Agnieszka, Tempter of Legions",
            "ability:Gostoso",
            "draw_crypt",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Aelswith, The Irresistible",
                    "Agnieszka, Tempter of Legions",
                    "Devorah",
                    "Fotini Katsikaris",
                    "Gostoso",
                    "Jürgen, The Libertine",
                    "Osvaldo Kühnemann",
                    "Verrix, Naughty Boy",
                    "Glissando",
                    "Ximena",
                ],
            )
        },
        seeds: 80,
        ..BASE
    };
    /// Sabbat V5, the Path of Caine: the deck's new cards, its bishops and
    /// warriors dealt around the table, with political actions for Yawp
    /// Court to fight and a would-end card to race Hunting the Quarry.
    random_games_with_the_path_of_caine_hold_invariants_and_replay: Fixture {
        slice: &[
            "Abbot",
            "Abuse of Power",
            "Augury of Doom",
            "Dance with the Devil",
            "Depravity",
            "Dread Mastiff",
            "Ensnare a Beast",
            "Fiendish Tongue",
            "Hunting the Quarry",
            "Pillars Fall",
            "Rage of Apedemak",
            "Sentry Signal",
            "Soulgrinder",
            "Twisted Bloodhound",
            "Wall of Filth",
            "Yawp Court",
            "Political Stranglehold",
            "Kine Resources Contested",
        ],
        covers: &[
            "play:Abbot",
            "play:Abuse of Power",
            "play:Augury of Doom",
            "play:Dance with the Devil",
            "play:Depravity",
            "play:Dread Mastiff",
            "play:Ensnare a Beast",
            "play:Fiendish Tongue",
            "play:Hunting the Quarry",
            "play:Pillars Fall",
            "play:Rage of Apedemak",
            "play:Sentry Signal",
            "play:Soulgrinder",
            "play:Twisted Bloodhound",
            "play:Wall of Filth",
            "play:Yawp Court",
            "ability:Yawp Court",
            "ability:Hunting the Quarry",
            "ability:Twisted Bloodhound",
            "ability:Wall of Filth",
            "ability:Crossbreaker",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Algirdas, The Solar Prophet",
                    "Anousha, The Maniac",
                    "Crossbreaker",
                    "Kalyani, Agent of Doom",
                    "Serhat Gunde, Combat Junkie",
                    "Przemysław, War Beast",
                    "Hekla \"Bonecrusher\" Jónasdóttir",
                    "Lawbringer",
                    "Berenguela, The Vicious",
                    "Loyiso, The Ruthless",
                ],
            )
        },
        seeds: 40,
        ..BASE
    };
    /// Sabbat V5, the Path of Death and the Soul: the deck's new cards, its
    /// zombie-raising vampires dealt around the table, and allies for
    /// Heartrender to burn.
    random_games_with_the_path_of_death_hold_invariants_and_replay: Fixture {
        slice: &[
            "Burial Site Hunting Ground",
            "Cursed Abattoir",
            "Dance of the Dead",
            "Fiorella, Empty One",
            "Freakish Conglomeration",
            "Gifts From Hereafter",
            "Glancing Blow",
            "Gravebound Drone",
            "Heartrender",
            "Morbidity",
            "Obedience",
            "Putrescent Sustenance",
            "Target Vitals",
            "Wall Street Night, Financial Newspaper",
        ],
        covers: &[
            "play:Burial Site Hunting Ground",
            "play:Cursed Abattoir",
            "play:Dance of the Dead",
            "play:Fiorella, Empty One",
            "play:Freakish Conglomeration",
            "play:Gifts From Hereafter",
            "play:Glancing Blow",
            "play:Gravebound Drone",
            "play:Heartrender",
            "play:Morbidity",
            "play:Obedience",
            "play:Putrescent Sustenance",
            "play:Target Vitals",
            "play:Wall Street Night, Financial Newspaper",
            "ability:Burial Site Hunting Ground",
            "ability:Cursed Abattoir",
            "ability:Dance of the Dead",
            "ability:Fiorella, Empty One",
            "ability:Freakish Conglomeration",
            "ability:Gravebound Drone",
            "ability:Heartrender",
            "ability:Wall Street Night, Financial Newspaper",
            "ability:Abderrahim, Death's Hand",
            "ability:Eulogio Sánchez de los Reyes",
            "ability:Huldu, The Desecrator",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Abderrahim, Death's Hand",
                    "Aitana, The Unholy",
                    "Anxo Vilela",
                    "Ashur-uballit, Son of the Abyss",
                    "El Monseñor",
                    "Eulogio Sánchez de los Reyes",
                    "Frau Schädel",
                    "Huldu, The Desecrator",
                    "Nadezhda",
                    "Sakura, The Merciless",
                    "Yurena, The Boor",
                    "Zbigniew, Hunter of Mekhet",
                ],
            );
            // Allies for Heartrender to burn.
            for s in 1..4 {
                e.add_ally(SeatId(s), zvtes::state::find_library("Double Deuce"));
            }
        },
        seeds: 50,
        ..BASE
    };
    /// Legacy cards for TWDA decks, staples and steps 1-3 (slice 16j): the
    /// cards, their vampires dealt around the table, and an Anarch Convert
    /// ready to move out in every uncontrolled region.
    random_games_with_twda_staples_hold_invariants_and_replay: Fixture {
        slice: &[
            "Bum's Rush",
            "Dragonbound",
            "Heidelberg Castle, Germany",
            "J. S. Simmons, Esq.",
            "Lam Into",
            "Mylan Horseed",
            "Scourge of the Enochians",
            "Tasha Morgan",
            // A political action card for Maila to discard.
            "Kine Resources Contested",
        ],
        covers: &[
            "play:Bum's Rush",
            "play:Dragonbound",
            "play:Heidelberg Castle, Germany",
            "play:J. S. Simmons, Esq.",
            "play:Lam Into",
            "play:Mylan Horseed",
            "play:Scourge of the Enochians",
            "play:Tasha Morgan",
            "ability:Heidelberg Castle, Germany",
            "ability:Mylan Horseed",
            "ability:Scourge of the Enochians",
            "ability:Maila",
            "ability:Gabriel Tremblay",
        ],
        setup: |e, _| {
            named(e, &["Alonso Petrodon", "Maila", "Gabriel Tremblay"]);
            let convert = find_card("Anarch Convert");
            for seat in &mut e.state.seats[0..4] {
                seat.uncontrolled.push(zvtes::state::UncontrolledSlot {
                    card: convert,
                    copy: Default::default(),
                    counters: 1,
                    banished: None,
                });
            }
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, steps 4-9 (slice 16k): the cards and
    /// their vampires dealt around the table — the Become Anarch action,
    /// an infernal unlock, first strike, Mask of a Thousand Faces.
    random_games_with_twda_steps_4_to_9_hold_invariants_and_replay: Fixture {
        slice: &[
            "Disguised Weapon",
            "Hackerspace",
            "Mask of a Thousand Faces",
            "Patsy",
            "SchreckNET",
            "Unflinching Persistence",
            // A weapon to disguise, a referendum for the votes.
            ".44 Magnum",
            "Kine Resources Contested",
        ],
        covers: &[
            "play:Disguised Weapon",
            "play:Hackerspace",
            "play:Mask of a Thousand Faces",
            "play:Patsy",
            "play:SchreckNET",
            "play:Unflinching Persistence",
            "ability:Arishat",
            "ability:Danielle Diron",
            "ability:Scout Youngwood",
            "ability:Medic, The",
            "ability:Benjamin Rose",
            "ability:Dmitra Ilyanova",
            "become_anarch",
            "unlock_infernal",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Elimelech the Twice-Damned",
                    "Benjamin Rose",
                    "Arishat",
                    "Scout Youngwood",
                    "Dmitra Ilyanova",
                    "Karen Suadela",
                    "Reginald Moore",
                    "Brunhilde",
                    "Danielle Diron",
                    "Valkyrie",
                    "Medic, The",
                    "Jacques Rouge",
                ],
            );
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, steps 10-15 (slice 16l): the cards and
    /// their vampires — Vampiric Disease, Trap, Conquer the Beast, the
    /// Society of Leopold, Ephor, Justicar Retribution.
    random_games_with_twda_steps_10_to_15_hold_invariants_and_replay: Fixture {
        slice: &[
            "Auspex",
            "Conquer the Beast",
            "Ephor",
            "Justicar Retribution",
            "Quick Meld",
            "Signet of King Saul, The",
            "Society of Leopold",
            "Trap",
            "Vampiric Disease",
            // A referendum and a Gangrel ally.
            "Kine Resources Contested",
            "Double Deuce",
        ],
        covers: &[
            "follow_path",
            "play:Auspex",
            "play:Conquer the Beast",
            "play:Ephor",
            "play:Justicar Retribution",
            "play:Quick Meld",
            "play:Signet of King Saul, The",
            "play:Society of Leopold",
            "play:Trap",
            "play:Vampiric Disease",
            "ability:Giovanni del Georgio",
            "ability:Mary Anne Blaire",
            "ability:Aksinya Daclau",
            "ability:Randall",
            "ability:Lodin (Olaf Holte)",
            "ability:Fakir al Sidi",
            "ability:T.J.",
            "ability:Society of Leopold",
            "burn_blood_to_avoid",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Giovanni del Georgio",
                    "Mary Anne Blaire",
                    "Karl Schrekt",
                    "Aksinya Daclau",
                    "Randall",
                    "Lodin (Olaf Holte)",
                    "Fakir al Sidi",
                    "T.J.",
                    "Matasuntha",
                    "Gerald Windham",
                    "Kevin Jackson",
                    "Inyanga",
                ],
            );
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, steps 16-20 (slice 16m): the cards and
    /// their vampires — the Great Beast, Unleash Hell's Fury's blocker, the
    /// Erciyes Fragments, the Soul Gem, a second Jimmy Dunn to come out.
    random_games_with_twda_steps_16_to_20_hold_invariants_and_replay: Fixture {
        slice: &[
            "Call the Great Beast",
            // Twice: its counters' action needs it on a Baali.
            "Call the Great Beast",
            "Changeling",
            "Condemnation: Mute",
            "Crocodile's Tongue",
            "Erciyes Fragments, The",
            "Erebus Mask",
            "I am Legion",
            "My Kin Against the World",
            "Plasmic Form",
            "Sargon Fragment, The",
            "Soul Gem of Etrius",
            "Street Cred",
            "Under My Skin",
            "Unleash Hell's Fury",
        ],
        covers: &[
            "follow_path",
            "play:Call the Great Beast",
            "play:Condemnation: Mute",
            "play:Erciyes Fragments, The",
            "play:I am Legion",
            "play:Soul Gem of Etrius",
            "play:Street Cred",
            "play:Under My Skin",
            "play:Unleash Hell's Fury",
            "ability:Lord Tremere",
            "ability:Malgorzata",
            "ability:Mistress Fanchon",
            "ability:Beast, The Leatherface of Detroit",
            "ability:Erciyes Fragments, The",
            "ability:Call the Great Beast",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Nergal",
                    "Lord Tremere",
                    "Beast, The Leatherface of Detroit",
                    "Capuchin, The",
                    "Juliet Parr",
                    "Malgorzata",
                    "Mistress Fanchon",
                    "Jimmy Dunn",
                    "Arishat",
                ],
            );
            // Baali to put Call the Great Beast's counters on.
            per_seat(e, |c| c.clan == "Baali", 4);
            let theo = CRYPT
                .iter()
                .position(|c| c.name == "Theo Bell" && c.group == 2)
                .expect("Theo Bell G2") as u16;
            // Not beside a G6 Theo already there: one vampire.
            if !e.state.minions.iter().any(|m| m.in_play && m.name() == "Theo Bell") {
                e.add_minion(SeatId(1), theo, 4, false);
            }
            // A second Jimmy ready to come out.
            e.state.seats[2]
                .uncontrolled
                .push(zvtes::state::UncontrolledSlot {
                    card: find_card("Jimmy Dunn"),
                    copy: Default::default(),
                    counters: 4,
                    banished: None,
                });
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 2 (slice 16n): Nephandus and
    /// Tupdog, The unnamed, Lutz's Inner Circle, Goratrix, the Toreador
    /// wall, the Ventrue grinder — their cards and vampires.
    random_games_with_twda_round_2_hold_invariants_and_replay: Fixture {
        slice: &[
            "Canine Horde",
            "Contagion",
            "Corporate Hunting Ground",
            "CrimethInc.",
            "Liquidation",
            "Memory Rift",
            "Nephandus",
            "Powerbase: Barranquilla",
            "Psychic Assault",
            "Ruins of Ceoris",
            "Sense the Sin",
            "Unmasking, The",
            "Veneficti",
            "Herald of Topheth",
            // A referendum for Lutz and Marcellus.
            "Kine Resources Contested",
        ],
        covers: &[
            "play:Canine Horde",
            "play:Contagion",
            "play:CrimethInc.",
            "play:Memory Rift",
            "play:Nephandus",
            "play:Psychic Assault",
            "play:Unmasking, The",
            "ability:Goratrix",
            "ability:Alexandra",
            "ability:Owain Evans, The Wanderer",
            "ability:Tupdog",
            "ability:Victoria Ash",
            "ability:Nephandus",
            "ability:Omaya",
            "ability:Keith Moody",
            "ability:Antonio d'Erlette",
            "ability:unnamed, The",
            "ability:Contagion",
            "ability:CrimethInc.",
            "ability:Ruins of Ceoris",
            "ability:Powerbase: Barranquilla",
            "ability:Corporate Hunting Ground",
            "play:Liquidation",
            "play:Sense the Sin",
            "play:Veneficti",
            "play:Herald of Topheth",
            "rider:Contagion",
        ],
        setup: |e, seed| {
            named(
                e,
                &[
                    "Goratrix",
                    "Omaya",
                    "Alexandra",
                    "Rafael de Corazon",
                    "Lutz von Hohenzollern",
                    "Unmada",
                    "Anson",
                    "Anneke",
                    "Marcellus",
                    "Owain Evans, The Wanderer",
                    "Keith Moody",
                    // Tupdog beside Antonio (seat 3): a ready Tremere
                    // antitribu for his rush.
                    "Antonio d'Erlette",
                    "Blackhorse Tanner",
                    "Saiz",
                    "unnamed, The",
                    "Tupdog",
                    "Victoria Ash",
                    "Adana de Sforza",
                    "Neighbor John",
                    "Elisha Tucker",
                ],
            );
            // On even seeds, a [DAI] Contagion already on The unnamed: its
            // strike (one played from hand is rarely the superior one).
            if let Some(i) = (seed % 2 == 0).then_some(()).and_then(|_| {
                e
                .state
                .minions
                .iter()
                .position(|m| m.in_play && m.name() == "unnamed, The")
            }) {
                let owner = e.state.minions[i].owner;
                e.state.cards.push(zvtes::state::CardInPlay::new(
                    zvtes::state::find_library("Contagion"),
                    owner,
                    Some(MinionId(i as u32)),
                    1,
                ));
            }
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 3 (slice 16o): the owner's list —
    /// Abactor and the hunters, the Celerity and Obfuscate combat cards,
    /// Concealed Weapon, Learjet, Baltimore Purge, Renewed Vigor and the
    /// blood-cursed Banu Haqim.
    random_games_with_twda_round_3_hold_invariants_and_replay: Fixture {
        slice: &[
            "Aaron's Feeding Razor",
            "Abactor",
            "Abombwe",
            "Alpha Glint",
            "Baltimore Purge",
            "Behind You!",
            "Concealed Weapon",
            "Confusion of the Eye",
            "Desert Eagle",
            "Focus the Blood",
            "Gregory Winter",
            "Hospital Food",
            "Illusory Resources",
            "Infernal Pursuit",
            "Learjet",
            "Preternatural Evasion",
            "Renegade Garou",
            "Renewed Vigor",
            "Staredown",
            "Torrent",
        ],
        covers: &[
            "play:Aaron's Feeding Razor",
            "play:Abactor",
            "play:Abombwe",
            "play:Alpha Glint",
            "play:Baltimore Purge",
            "play:Behind You!",
            "play:Concealed Weapon",
            "play:Confusion of the Eye",
            "play:Desert Eagle",
            "play:Focus the Blood",
            "play:Gregory Winter",
            "play:Hospital Food",
            "play:Illusory Resources",
            "play:Infernal Pursuit",
            "play:Learjet",
            "play:Preternatural Evasion",
            "play:Renegade Garou",
            "play:Renewed Vigor",
            "play:Staredown",
            "play:Torrent",
            "ability:Gregory Winter",
            "ability:Renegade Garou",
            "ability:Illusory Resources",
            "ability:Hospital Food",
            "ability:Renewed Vigor",
            "rider:Baltimore Purge",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Lisette Vizquel",
                    "Wise Frog",
                    "Alu",
                    "Cameron",
                    "Hester Reed",
                    "Lord Tremere",
                    "Danielle Diron",
                    "Elisha Tucker",
                    "Casey Snyder",
                    "Doc Martina",
                    "Kalinda",
                    "Crow",
                    "Ariadne",
                    "Gunnar",
                    "Jacob Fermor",
                ],
            );
        },
        seeds: 150,
        ..BASE
    };
    /// Legacy cards for TWDA decks, rounds 4–5 (slices 16p–16q): the Gangrel
    /// decks' missing cards and vampires.
    random_games_with_twda_round_5_hold_invariants_and_replay: Fixture {
        slice: &[
            "Anachronism",
            "Bone Spur",
            "Kiss of Ra, The",
            "Mind of the Wilds",
            "Ossian",
            "Path of Lilith, The",
            "Predator's Transformation",
            "Read the Winds",
            "Zip Gun",
            // Ranged weapons for Anachronism, a frenzy for the reflex.
            ".44 Magnum",
            "Terror Frenzy",
            "Neighborhood Watch Commander",
            "Psyche!",
        ],
        covers: &[
            "play:Anachronism",
            "play:Bone Spur",
            "play:Kiss of Ra, The",
            "play:Mind of the Wilds",
            "play:Ossian",
            "play:Path of Lilith, The",
            "play:Predator's Transformation",
            "play:Read the Winds",
            "play:Zip Gun",
            "ability:Ossian",
            "ability:Zip Gun",
            "rider:Path of Lilith, The",
            "play:Neighborhood Watch Commander",
            "play:Psyche!",
            "ability:Neighborhood Watch Commander",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Ariadne",
                    "Gunnar",
                    "Jacob Fermor",
                    "Lillian",
                    "Robert Price",
                    "Xaviar",
                    "Fakir al Sidi",
                    "Vivian VI",
                    "Tabitha Fisk",
                    "Tatiana Romanov",
                    "Delilah Easton",
                    "Isabel de Leon",
                ],
            );
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 7 (slice 16s), steps 1–5: the
    /// Antti, Erlik, Catalana, Sabbat Arising and Esqueci decks' cards.
    random_games_with_twda_round_7a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Aura Reading",
            "Banshee Ironwail",
            "Poacher's Hunting Ground",
            "Smear Campaign",
            "Breath of Thanatos",
            "Disciple of Lazarus",
            "Emerald Legionnaire",
            "Trochomancy",
            "Coma",
            "Confusion",
            "Eyes of Chaos",
            "Kindred Spirits",
            "Mind Tricks",
            // Hunting grounds for Poacher's; a master card on minions for
            // Smear Campaign; a retainer for Marcus Vitel.
            "Academic Hunting Ground",
            "Rebel",
            "Owl Companion",
        ],
        covers: &[
            "play:Aura Reading",
            "play:Banshee Ironwail",
            "play:Poacher's Hunting Ground",
            "play:Smear Campaign",
            "play:Breath of Thanatos",
            "play:Disciple of Lazarus",
            "play:Emerald Legionnaire",
            "play:Trochomancy",
            "play:Coma",
            "play:Confusion",
            "play:Eyes of Chaos",
            "play:Kindred Spirits",
            "play:Mind Tricks",
            "ability:Poacher's Hunting Ground",
            "ability:Smear Campaign",
            "ability:Emerald Legionnaire",
            "ability:Adonai",
            "ability:Babalawo Alafin",
            "ability:Mina Grotius",
            "ability:Nicomedes",
            "ability:Solomon Batanea",
            "ability:Le Dinh Tho",
            "ability:Lucinde, Alastor",
            "ability:Marcus Vitel",
            "ability:Baron, The",
            "ability:Rurik Rakoczy",
            "ability:Osric Vladislav",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Adonai",
                    "Cornelius Ottavio",
                    "Ozmo",
                    "Quira, The Bitch Queen",
                    "Sheila Mezarin",
                    "Babalawo Alafin",
                    "Erebus",
                    "Erlik",
                    "Mina Grotius",
                    "Nicomedes",
                    "Solomon Batanea",
                    "Arika",
                    "Le Dinh Tho",
                    "Lucinde, Alastor",
                    "Marcus Vitel",
                    "Baron, The",
                    "Céleste Lamontagne",
                    "Ludmijla Rakoczy",
                    "Petra",
                    "Rurik Rakoczy",
                    "Osric Vladislav",
                    "Persephone Tar-Anis",
                ],
            );
        },
        seeds: 90,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 7 (slice 16s), steps 6–11: the
    /// Giovanni toolbox, Beauty and the Beast, Helena, True Osebo and Army
    /// of Rats decks' cards; the Red List.
    random_games_with_twda_round_7b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Acquired Ventrue Assets",
            "Call of the Hungry Dead",
            "Fake Out",
            "Powerbase: Cape Verde",
            "Spectral Divination",
            "Spiritual Guidance",
            "Sudario Refraction",
            "Thrown Sewer Lid",
            "Bleeding the Vine",
            "Jackie Therman",
            "Shadow Boxing",
            "Blood Puppy",
            "Millicent Smith, Puritan Vampire Hunter",
            "Quicken Sight",
            "Sideslip",
            "Base Hunting Ground",
            "Mbare Market, Harare",
            "Dementation",
            "Deny",
            "Effective Management",
            "Bitter and Sweet Story, The",
        ],
        covers: &[
            "play:Acquired Ventrue Assets",
            "play:Call of the Hungry Dead",
            "play:Fake Out",
            "play:Powerbase: Cape Verde",
            "play:Spectral Divination",
            "play:Spiritual Guidance",
            "play:Sudario Refraction",
            "play:Thrown Sewer Lid",
            "play:Bleeding the Vine",
            "play:Jackie Therman",
            "play:Shadow Boxing",
            "play:Blood Puppy",
            "play:Millicent Smith, Puritan Vampire Hunter",
            "play:Quicken Sight",
            "play:Sideslip",
            "play:Base Hunting Ground",
            "play:Mbare Market, Harare",
            "play:Dementation",
            "play:Deny",
            "play:Effective Management",
            "play:Bitter and Sweet Story, The",
            "ability:Acquired Ventrue Assets",
            "ability:Powerbase: Cape Verde",
            "ability:Blood Puppy",
            "ability:Jackie Therman",
            "ability:Diego Giovanni",
            "ability:Donatello Giovanni",
            "ability:Thomasso Ghiberti",
            "ability:Andre LeRoux",
            "ability:Black Annis",
            "ability:Enkidu, The Noah",
            "ability:Eugene",
            "ability:Helena",
            "ability:Joaquin Murietta",
            "ability:Khalu",
            "ability:Cesewayo",
            "ability:Massassi",
            "ability:Persia, The Beautiful Statue",
            "red_list_hunt",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Diego Giovanni",
                    "Don Michael Antonio Giovanni",
                    "Donatello Giovanni",
                    "Thomasso Ghiberti",
                    "Primo Giovanni",
                    "Andre LeRoux",
                    "Black Annis",
                    "Enkidu, The Noah",
                    "New Blood",
                    "Eugene",
                    "Helena",
                    "Ira Rivers",
                    "Joaquin Murietta",
                    "Khalu",
                    "Abiku",
                    "Cesewayo",
                    "Massassi",
                    "Tatu Sawosa",
                    "Eddie Gaines",
                    "Marta",
                    "Midget",
                    "Persia, The Beautiful Statue",
                    "Fish",
                ],
            );
        },
        seeds: 60,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 8 (slice 16t), steps 1–5: Blood
    /// Brother circles — the Mexico City, Torrance and Kiev circles' cards,
    /// New Blood's choice.
    random_games_with_twda_round_8a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Blood Buff",
            "Camaraderie",
            "Claiming the Body",
            "Hive Mind",
            "Shell Game",
            "Slake the Thirst",
            "Walk of Caine",
            "Zillah's Tears",
            "Octopod",
            "Oppugnant Night",
            "Three's a Crowd",
            "Coagulated Entity",
            "Coordinate Attacks",
            "Unwholesome Bond",
            "Ambush",
            "Gestalt",
            "London Evening Star, Tabloid Newspaper",
            "Sanguine Instruction",
            "Dark Influences",
            "Loki's Gift",
            "Procurer",
        ],
        covers: &[
            "play:Blood Buff",
            "play:Camaraderie",
            "play:Hive Mind",
            "play:Shell Game",
            "play:Walk of Caine",
            "play:Zillah's Tears",
            "play:Octopod",
            "play:Oppugnant Night",
            "play:Coagulated Entity",
            "play:Unwholesome Bond",
            "play:Gestalt",
            "play:London Evening Star, Tabloid Newspaper",
            "play:Sanguine Instruction",
            "play:Loki's Gift",
            "play:Procurer",
            "ability:Oppugnant Night",
            "ability:Danylo",
            "ability:Pavlo",
            "choose_circle",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Hermana Hambrienta Mayor",
                    "Hermana Hambrienta Menor",
                    "Ilse",
                    "Jack",
                    "Karl",
                    "Mark",
                    "Truman",
                    "Danylo",
                    "Gavrylo",
                    "Kyrylo",
                    "Pavlo",
                    "Volo",
                ],
            );
            // New Blood uncontrolled, to be influenced out.
            let nb = find_card("New Blood");
            for s in &mut e.state.seats {
                s.uncontrolled.push(zvtes::state::UncontrolledSlot {
                    card: nb,
                    copy: Default::default(),
                    counters: 0,
                    banished: None,
                });
            }
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 8 (slice 16t), steps 6–10: the
    /// Chicago and Budapest circles' cards, Major Boon, the Tzimisce
    /// toolbox.
    random_games_with_twda_round_8b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Major Boon",
            "Rampage",
            "Skin of Rock",
            "Monocle of Clarity",
            "Redistribution",
            "Robert Carter",
            "Breath of the Dragon",
            "Chiropteran Marauder",
            "Tribute to the Master",
            "Blood Tears of Kephran",
            "Concoction of Vitality",
            "NRA PAC",
            "Fortitude",
            "Horrid Form",
            "Inner Essence",
            "Skin of Steel",
            "Vicissitude",
            // A location for Rampage.
            "Channel 10",
        ],
        covers: &[
            "play:Major Boon",
            "play:Rampage",
            "play:Skin of Rock",
            "play:Redistribution",
            "play:Robert Carter",
            "play:Breath of the Dragon",
            "play:Chiropteran Marauder",
            "play:Tribute to the Master",
            "play:Blood Tears of Kephran",
            "play:Concoction of Vitality",
            "play:NRA PAC",
            "play:Fortitude",
            "play:Horrid Form",
            "play:Inner Essence",
            "play:Skin of Steel",
            "play:Vicissitude",
            "ability:Jerry",
            "ability:Terry",
            "ability:Dorka",
            "ability:Zizi",
        ],
        setup: |e, _| {
            // Zizi and Viri on one seat (`named` deals the names round
            // the table): "in your ready region" (rules-qa 73.7).
            named(
                e,
                &[
                    "Barry",
                    "Jerry",
                    "Larry",
                    "Zizi",
                    "Tom",
                    "Dorka",
                    "Gabi",
                    "Viri",
                    "Terry",
                    "Ági",
                ],
            );
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 9 (slice 16u): Shadow Play and
    /// the Lasombra decks, The Embrace and the Toreador antitribu and
    /// Ravnos decks.
    random_games_with_twda_round_9a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Shadow Play",
            "Shroud of Absence",
            "Shroud of Night",
            "Tenebrous Form",
            "Blanket of Night",
            "Oubliette",
            "Shadow Body",
            "Metro Underground",
            "Gurchon Hall",
            "Embrace, The",
            "Web of Knives Recruit",
            "Art Scam",
            "Fetish Club Hunting Ground",
            "Palla Grande",
            "Gird Minions",
            "Mozambique Allure",
            "Sunset Strip, Hollywood",
        ],
        covers: &[
            "play:Shadow Play",
            "play:Tenebrous Form",
            "play:Oubliette",
            "play:Metro Underground",
            "play:Embrace, The",
            "play:Web of Knives Recruit",
            "play:Palla Grande",
            "play:Gird Minions",
            "play:Mozambique Allure",
            "play:Sunset Strip, Hollywood",
            "ability:Francisco Domingo de Polonia",
            "ability:Montano",
            "ability:Anka, Priestess of Thorns",
            "play:Shroud of Absence",
            "play:Shroud of Night",
            "play:Blanket of Night",
            "play:Shadow Body",
            "play:Gurchon Hall",
            "play:Art Scam",
            "play:Fetish Club Hunting Ground",
            "ability:Gurchon Hall",
            "ability:Sunset Strip, Hollywood",
            "ability:Ayelea, The Manipulator",
            "ability:Lázár Dobrescu",
            "ability:Marciana Giovanni, Investigator",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Alvaro, The Scion of Angelica",
                    "Ambrosio Luis Monçada, Plenipotentiary",
                    "Antonio Delgado",
                    "Francisco Domingo de Polonia",
                    "Gratiano",
                    "Angelica, The Canonicus",
                    "Ayelea, The Manipulator",
                    // A Tremere antitribu on the next seat, for Ayelea.
                    "Ember Wright",
                    "Marciana Giovanni, Investigator",
                    "Montano",
                    "Royce",
                    "Lolita",
                    "Jost Werner",
                    "Zöe",
                    "Anka, Priestess of Thorns",
                    "Lázár Dobrescu",
                    "Spleen, Georgio Gutterpunk",
                    "Khalil Ravana",
                    "Ignacio, The Black Priest",
                ],
            );
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 9 (slice 16u): Popó's Appolonius
    /// merge, Bollix and Flames of Insurrection, the Ravnos referendums.
    random_games_with_twda_round_9b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Eldest Are Kholo, The",
            "Cryptic Rider",
            "Autarkis Persecution",
            "Poison Pill",
            "Bollix",
            "Flames of Insurrection",
            "Legacy",
        ],
        covers: &[
            "play:Autarkis Persecution",
            "play:Bollix",
            "play:Flames of Insurrection",
            "play:Legacy",
            "merge",
            "play:Cryptic Rider",
            "play:Poison Pill",
            "play:Eldest Are Kholo, The",
            "ability:Appolonius",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Ashlesha",
                    "Sasha Miklos",
                    "Andrei Puxon",
                    "Richter, The Templar of Du Mont",
                ],
            );
            // Appolonius: the base for seat 0, its advanced card
            // uncontrolled beside it (a merge); the advanced card for seat
            // 1, its base in the crypt (Legacy).
            let (base, adv) = (appolonius(false), appolonius(true));
            if absent(e, base) && absent(e, adv) {
                e.add_minion(SeatId(0), base, 4, false);
                e.state.seats[0].uncontrolled.push(zvtes::state::UncontrolledSlot {
                    card: adv,
                    copy: Default::default(),
                    counters: 2,
                    banished: None,
                });
                let m = e.add_minion(SeatId(1), adv, 4, false);
                e.state.minions[m.index()].sect_override = Some(zvtes::crypt::Sect::Anarch);
                e.state.seats[1].crypt.push(base);
            }
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 10 (slice 16v): the Anarch
    /// modifiers, combat cards, Chameleon, Progeny, the locations and the
    /// round's vampires.
    random_games_with_twda_round_10a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Power of One",
            "Adhocracy",
            "Ni Dieu ni Maître",
            "Marked Path",
            "Horrific Countenance",
            "Fast Hands",
            "Orgy of Blood",
            "Drawing Out the Beast",
            "Approximation of Loyalty",
            "Chameleon",
            "Third Tradition: Progeny",
            "Zaire River Ferry",
            "Ankara Citadel, Turkey, The",
            "Infernal Servitor",
            // A weapon for Fast Hands, an ally for Orgy of Blood.
            ".44 Magnum",
            "Political Ally",
        ],
        covers: &[
            "play:Power of One",
            "play:Adhocracy",
            "play:Ni Dieu ni Maître",
            "play:Marked Path",
            "play:Fast Hands",
            "play:Drawing Out the Beast",
            "play:Approximation of Loyalty",
            "play:Chameleon",
            "play:Third Tradition: Progeny",
            "play:Zaire River Ferry",
            "play:Ankara Citadel, Turkey, The",
            "play:Infernal Servitor",
            "ability:Zaire River Ferry",
            "ability:Marked Path",
            "ability:Ian Carfax",
            "ability:Malabranca",
            "ability:Victoria Ash",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Annabelle Triabell",
                    "Dark Selina",
                    "Drozodny",
                    "Hardestadt",
                    "Malabranca",
                    "Ian Carfax",
                    "Genevieve",
                    "Stavros",
                    "Arishat",
                ],
            );
            // Victoria Ash (G7) beside a Banu Haqim.
            let v = CRYPT
                .iter()
                .position(|c| c.name == "Victoria Ash" && c.group == 7)
                .expect("Victoria Ash G7") as u16;
            if absent(e, v) {
                e.add_minion(SeatId(1), v, 4, false);
            }
            per_seat(e, |c| c.clan == "Banu Haqim", 4);
        },
        seeds: 60,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 10 (slice 16v): the referendums
    /// and masters — Rumors of Gehenna, Eat the Rich, Anathema, The
    /// Meddling of Semsith, Kaymakli Nightmares.
    random_games_with_twda_round_10b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Rumors of Gehenna",
            "Eat the Rich",
            "Anathema",
            "Meddling of Semsith, The",
            "Camarilla Threat",
            "Protected Resources",
            "Antediluvian Awakening",
            "Kaymakli Nightmares",
            "Redeem the Lost Soul",
            "Vulnerability",
        ],
        covers: &[
            "play:Rumors of Gehenna",
            "play:Eat the Rich",
            "play:Anathema",
            "play:Meddling of Semsith, The",
            "play:Camarilla Threat",
            "play:Protected Resources",
            "play:Antediluvian Awakening",
            "play:Kaymakli Nightmares",
            "play:Redeem the Lost Soul",
            "play:Vulnerability",
            "ability:Drozodny",
        ],
        setup: |e, _| {
            named(
                e,
                &["Genevieve", "Dark Selina", "Hardestadt", "Annabelle Triabell", "Drozodny"],
            );
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 11 (slice 16w): the minion cards
    /// — Groundfighting, The Status Perfectus, Kaymakli Fragment, Taunt the
    /// Caged Beast, Perfect Clarity, Touch of Clarity — and the round's
    /// vampires.
    random_games_with_twda_round_11a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Mesu Bedshet",
            "Groundfighting",
            "Deer Rifle",
            "Raking Talons",
            "Brick by Brick",
            "Nose of the Hound",
            "Taunt the Caged Beast",
            "Big Game",
            "Mental Maze",
            "Perfect Clarity",
            "Legal Manipulations",
            "Touch of Clarity",
            "Anarch Manifesto, An",
            "Kaymakli Fragment",
            "Petra Resonance",
            "Status Perfectus, The",
            // Something for Groundfighting to cancel.
            "Immortal Grapple",
        ],
        covers: &[
            "play:Mesu Bedshet",
            "play:Groundfighting",
            "play:Deer Rifle",
            "play:Raking Talons",
            "play:Brick by Brick",
            "play:Nose of the Hound",
            "play:Taunt the Caged Beast",
            "play:Big Game",
            "play:Mental Maze",
            "play:Perfect Clarity",
            "play:Legal Manipulations",
            "play:Touch of Clarity",
            "play:Anarch Manifesto, An",
            "play:Kaymakli Fragment",
            "play:Petra Resonance",
            "play:Status Perfectus, The",
            "ability:Deer Rifle",
            "ability:Kaymakli Fragment",
            "ability:Status Perfectus, The",
            "ability:Gustaphe Brunnelle",
            "ability:Venere Carboni",
            "ability:Josef von Bauren",
            "ability:Gabrielle di Righetti",
            "ability:Giotto Verducci",
            "ability:Nergal",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Gustaphe Brunnelle",
                    "Josef von Bauren",
                    "Gabrielle di Righetti",
                    "Harold Tanner",
                    "Giotto Verducci",
                    "Leandro",
                    "Venere Carboni",
                    "Alabástrom",
                    "Midget",
                    "Enkidu, The Noah",
                    "Nichodemus",
                    "Lachlan, Noddist",
                ],
            );
            let adv = CRYPT
                .iter()
                .position(|c| c.name == "Nergal" && c.adv)
                .expect("Nergal (ADV)") as u16;
            if absent(e, adv) {
                e.add_minion(SeatId(2), adv, 4, false);
            }
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Anarch), 4);
            // Venere Carboni in torpor, to leave it in his unlock phase.
            let venere = find_card("Venere Carboni");
            for m in &mut e.state.minions {
                if m.crypt_card() == Some(venere) {
                    m.in_torpor = true;
                }
            }
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 11 (slice 16w): the masters, the
    /// referendums and the event — Kindred Segregation, Free States Rant,
    /// Legendary Vampire, Propaganda of the Deed, Waiting Game, Maabara.
    random_games_with_twda_round_11b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Kindred Segregation",
            "Free States Rant",
            "Legendary Vampire",
            "Propaganda of the Deed",
            "Waiting Game",
            "Maabara",
            "Fortschritt Library",
            "Art of Pain, The",
            // Allies for Kindred Segregation and Waiting Game, a Gehenna
            // event for Fortschritt Library.
            "Political Ally",
            "Gravebound Drone",
            "Blood Weakens",
        ],
        covers: &[
            "play:Kindred Segregation",
            "play:Free States Rant",
            "play:Legendary Vampire",
            "play:Propaganda of the Deed",
            "play:Waiting Game",
            "play:Maabara",
            "play:Fortschritt Library",
            "play:Art of Pain, The",
            "ability:Maabara",
            "ability:Propaganda of the Deed",
        ],
        setup: |e, _| {
            named(e, &["Leandro", "Venere Carboni", "Jessica", "Giotto Verducci"]);
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Anarch), 4);
            per_seat(e, |c| c.clan == "Toreador antitribu", 4);
            // Maabara is a Harbinger of Skulls card.
            per_seat(e, |c| c.clan == "Harbinger of Skulls", 4);
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 12 (slice 16x): the actions,
    /// equipment, master and combat cards — Clandestine Contract, Harass,
    /// Loss, Dive into Madness, Gear Up, Divine Sign, Arson, The Book of
    /// Going Forth by Night, Palatial Estate, Flak Jacket, Sawed-Off
    /// Shotgun, Island of Yiaros, Pulled Fangs, Lucky Blow, Anesthetic
    /// Touch.
    random_games_with_twda_round_12a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Clandestine Contract",
            "Harass",
            "Loss",
            "Dive into Madness",
            "Gear Up",
            "Divine Sign",
            "Arson",
            "Book of Going Forth by Night, The",
            "Palatial Estate",
            "Flak Jacket",
            "Sawed-Off Shotgun",
            "Island of Yiaros",
            "Pulled Fangs",
            "Lucky Blow",
            "Anesthetic Touch",
        ],
        covers: &[
            "play:Clandestine Contract",
            "play:Harass",
            "play:Loss",
            "play:Dive into Madness",
            "play:Gear Up",
            "play:Divine Sign",
            "play:Arson",
            "play:Book of Going Forth by Night, The",
            "play:Palatial Estate",
            "play:Flak Jacket",
            "play:Sawed-Off Shotgun",
            "play:Island of Yiaros",
            "play:Lucky Blow",
            "play:Anesthetic Touch",
            "play:Pulled Fangs",
            "ability:Sawed-Off Shotgun",
            "ability:Flak Jacket",
            "ability:Island of Yiaros",
            "ability:Clandestine Contract",
        ],
        setup: |e, _| {
            let has = |c: &CryptCard, d: &str| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d));
            per_seat(e, |c| c.clan == "Banu Haqim" && c.capacity >= 5, 4);
            per_seat(e, |c| has(c, "qui"), 4);
            per_seat(e, |c| has(c, "dem"), 4);
            per_seat(e, |c| has(c, "nec") && c.sect == Some(zvtes::crypt::Sect::Anarch), 4);
            per_seat(e, |c| has(c, "nec"), 4);
            per_seat(e, |c| has(c, "obe") || has(c, "aus"), 4);
            per_seat(e, |c| c.clan == "Ventrue", 4);
        },
        seeds: 100,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 12 (slice 16x): the modifiers and
    /// reactions — Deed the Heart's Desire, Guardian Vigil, Acheron Vortex,
    /// Eluding the Arms of Morpheus, Repulsion, Tainted Spring — and the
    /// round's vampires.
    random_games_with_twda_round_12b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Deed the Heart's Desire",
            "Guardian Vigil",
            "Acheron Vortex",
            "Eluding the Arms of Morpheus",
            "Repulsion",
            "Tainted Spring",
            // An animal for Tainted Spring.
            "Murder of Crows",
        ],
        covers: &[
            "play:Deed the Heart's Desire",
            "play:Guardian Vigil",
            "play:Acheron Vortex",
            "play:Eluding the Arms of Morpheus",
            "play:Repulsion",
            "play:Tainted Spring",
            "ability:Laika",
            "ability:Xipe Totec",
            "ability:Luc",
            "ability:Thucimia",
            "ability:Mateusz Kazimirski, Biker of Blood",
            "ability:Saulot, The Wanderer",
            "ability:Lucinde, Alastor",
            "ability:Leila Monroe",
            // Asguresh's cancel needs a combat card played against him: not
            // reached by random play in 60 seeds (tested in twda_round12).
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Asguresh",
                    "Omer",
                    "Mateusz Kazimirski, Biker of Blood",
                    "Luc",
                    "Thucimia",
                    "Alessandro Garcia",
                    "Paulo de Castille",
                    "Ermenegildo, The Rake",
                    "Leila Monroe",
                    "Saulot, The Wanderer",
                    "Tyler McGill",
                    "Laika",
                    "Xipe Totec",
                    "Adhiambo",
                ],
            );
            let lucinde = CRYPT
                .iter()
                .position(|c| c.name == "Lucinde, Alastor" && c.group == 7)
                .expect("Lucinde G7") as u16;
            if absent(e, lucinde) {
                e.add_minion(SeatId(3), lucinde, 4, false);
            }
            let has = |c: &CryptCard, d: &str| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d));
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Anarch) && has(c, "for"), 4);
            per_seat(e, |c| c.clan == "Harbinger of Skulls", 4);
            per_seat(e, |c| has(c, "ani"), 4);
            per_seat(e, |c| has(c, "obe") || has(c, "pre"), 4);
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Camarilla), 4);
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 13 (slice 16y): the library cards.
    /// Form of Corruption needs [ser], which no pool vampire has, and Two
    /// Wrongs a bleed at its player from beyond its predator (a redirect or
    /// "bleed anyone"): not played (both tested in twda_round13).
    random_games_with_twda_round_13a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Animalism",
            "University Hunting Ground",
            "Computer Hacking",
            "Aching Beauty",
            "Banu Haqim Justicar",
            "Lasombra Justicar",
            "Thadius Zho",
            "Black Metamorphosis",
            "Foundation Exhibit",
            "Entombment",
            "Hand of Conrad",
            "Khobar Towers, Al-Khubar",
            "Camarilla Vitae Slave",
            "Talbot's Chainsaw",
            "Molotov Cocktail",
            "Charnas the Imp",
            "Two Wrongs",
            "Game of Malkav",
            "Alastor",
            // Equipment for Alastor's search.
            "Flak Jacket",
        ],
        covers: &[
            "play:Animalism",
            "play:University Hunting Ground",
            "play:Computer Hacking",
            "play:Aching Beauty",
            "play:Banu Haqim Justicar",
            "play:Lasombra Justicar",
            "play:Thadius Zho",
            "play:Black Metamorphosis",
            "play:Foundation Exhibit",
            "play:Entombment",
            "play:Hand of Conrad",
            "play:Khobar Towers, Al-Khubar",
            "play:Camarilla Vitae Slave",
            "play:Talbot's Chainsaw",
            "play:Molotov Cocktail",
            "play:Charnas the Imp",
            "play:Game of Malkav",
            "play:Alastor",
            "ability:University Hunting Ground",
            "ability:Hand of Conrad",
            "ability:Talbot's Chainsaw",
            "ability:Molotov Cocktail",
            // Camarilla Vitae Slave's choice: not reached by random play
            // (tested in twda_round13).
            "ability:Khobar Towers, Al-Khubar",
            "ability:Alastor",
            "ability:Thadius Zho",
        ],
        setup: |e, _| {
            let has = |c: &CryptCard, d: &str| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d));
            let camarilla = |c: &CryptCard| c.sect == Some(zvtes::crypt::Sect::Camarilla);
            per_seat(e, |c| c.clan == "Toreador", 4);
            per_seat(e, |c| c.clan == "Tremere", 4);
            per_seat(e, |c| c.clan == "Tremere antitribu", 4);
            per_seat(e, |c| c.clan == "Toreador antitribu", 4);
            per_seat(e, |c| c.clan == "Ministry", 4);
            per_seat(e, |c| c.clan == "Malkavian", 4);
            per_seat(e, |c| c.clan == "Lasombra", 4);
            per_seat(e, |c| has(c, "obt"), 4);
            per_seat(e, |c| c.clan == "Banu Haqim" && camarilla(c), 4);
            per_seat(e, |c| c.clan == "Lasombra" && camarilla(c), 4);
            per_seat(
                e,
                |c| matches!(c.title, zvtes::crypt::Title::Justicar(_) | zvtes::crypt::Title::InnerCircle(_)),
                4,
            );
        },
        seeds: 50,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 13 (slice 16y): the vampires.
    random_games_with_twda_round_13b_hold_invariants_and_replay: Fixture {
        // Action cards for Epikasta to recycle.
        slice: &["Kine Resources Contested", "Aid from Bats", "Computer Hacking"],
        covers: &[
            "ability:Calebros, The Martyr",
            "ability:Dr. Morrow, The Skindoctor",
            "ability:Zane",
            "ability:Mustafa, The Heir",
            "ability:Kateline Nadasdy",
            "ability:Dónal O'Connor",
            "ability:Emily Carson",
            "ability:Lady Vadislava",
            "ability:Lord Leopold Valdemar",
            "ability:Luca Italicus",
            "ability:Epikasta Rigatos",
            "ability:Antón de Concepción",
            // Aidan's and Charles's presses are printed stats, not
            // abilities; Nikolaus needs an uncontrolled Nosferatu: tested in
            // twda_round13.
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Calebros, The Martyr",
                    "Dr. Morrow, The Skindoctor",
                    "Zane",
                    "Mustafa, The Heir",
                    "Kateline Nadasdy",
                    "Nikolaus Vermeulen",
                    "Dónal O'Connor",
                    "Emily Carson",
                    "Lady Vadislava",
                    "Lord Leopold Valdemar",
                    "Luca Italicus",
                    "Epikasta Rigatos",
                    "Antón de Concepción",
                    "Aidan Lyle",
                    "Charles Delmare",
                    "Bela",
                    "Troius",
                    "Molly MacDonald",
                    "Carolina Vález",
                    "Rutor",
                    "Vasily",
                    "João Bilé",
                    "Thomas De Lutrius",
                    "Selma the Repugnant",
                    "Una",
                    "Grimgroth",
                ],
            );
            per_seat(e, |c| c.clan == "Toreador" && c.capacity >= 7, 4);
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Camarilla) && c.capacity >= 6, 4);
            per_seat(e, |c| c.clan == "Nosferatu", 4);
            // Allies for Dr. Morrow's grafts.
            for s in 0..4 {
                e.add_ally(SeatId(s), zvtes::state::find_library("Aggressive Corpse"));
            }
        },
        seeds: 130,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 14 (slice 16z): the library cards.
    random_games_with_twda_round_14a_hold_invariants_and_replay: Fixture {
        slice: &[
            "419 Operation",
            "Changeling Skin Mask",
            "Dark Steel",
            "Demonstration",
            "Esprit de Corps",
            "Festivo dello Estinto",
            "Inside Dirt",
            "Marked Territory",
            // Twice: its burn needs it on a blocker of an action at you.
            "Marked Territory",
            "Osebo Kholo",
            "Powerbase: Luanda",
            "Public Vilification",
            "Recruitment Exercise",
            "Rewind Time",
            "Rise of the Fallen",
            "Sanguine Entrapment",
            "Shakar: the Hunt",
            "Spoils of War",
            "Summon History",
            "Superior Mettle",
            "Tabriz Assembly",
            "Tangle Atropos' Hand",
            "Taste of Death",
            // For Summon History's search.
            "Kevlar Vest",
        ],
        covers: &[
            "play:419 Operation",
            "play:Changeling Skin Mask",
            "play:Dark Steel",
            "play:Demonstration",
            "play:Esprit de Corps",
            "play:Festivo dello Estinto",
            "play:Inside Dirt",
            "play:Marked Territory",
            "play:Osebo Kholo",
            "play:Powerbase: Luanda",
            "play:Public Vilification",
            "play:Recruitment Exercise",
            "play:Rewind Time",
            "play:Rise of the Fallen",
            "play:Sanguine Entrapment",
            "play:Shakar: the Hunt",
            "play:Spoils of War",
            "play:Summon History",
            "play:Superior Mettle",
            "play:Tabriz Assembly",
            "play:Tangle Atropos' Hand",
            "play:Taste of Death",
            "ability:419 Operation",
            "ability:Changeling Skin Mask",
            "ability:Demonstration",
            "ability:Marked Territory",
            "ability:Powerbase: Luanda",
            "ability:Shakar: the Hunt",
            "ability:Tabriz Assembly",
        ],
        setup: |e, _| {
            let has = |c: &CryptCard, d: &str| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d));
            let sabbat = |c: &CryptCard| c.sect == Some(zvtes::crypt::Sect::Sabbat);
            per_seat(e, |c| c.clan == "Osebo", 4);
            per_seat(e, |c| c.clan == "Nosferatu antitribu", 4);
            per_seat(e, |c| c.clan == "Gangrel antitribu", 4);
            per_seat(e, |c| c.clan == "Brujah antitribu", 4);
            per_seat(e, |c| c.clan == "Ventrue antitribu", 4);
            per_seat(e, |c| c.clan == "True Brujah", 4);
            per_seat(e, |c| c.black_hand, 4);
            per_seat(e, |c| c.infernal, 4);
            per_seat(e, |c| sabbat(c) && c.title != zvtes::crypt::Title::None, 4);
            per_seat(e, |c| has(c, "cel") && has(c, "qui"), 4);
            per_seat(e, |c| has(c, "obt") && has(c, "pot"), 4);
            per_seat(e, |c| has(c, "pot") && has(c, "pre"), 4);
            per_seat(e, |c| has(c, "tem"), 4);
            per_seat(e, |c| has(c, "for"), 4);
        },
        seeds: 290,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 14 (slice 16z): the vampires.
    random_games_with_twda_round_14b_hold_invariants_and_replay: Fixture {
        // Political actions for Bruce de Guy, Quentin, Masika's discards;
        // allies and retainers for Baba Yaga and Carna.
        slice: &[
            "Kine Resources Contested",
            "ECTU Operative",
            "Raven Spy",
            "Laptop Computer",
            "Giant's Blood",
            // A [tha] card for Claudio Severino's discard.
            "Theft of Vitae",
        ],
        covers: &[
            "ability:Alex Camille",
            "ability:Carna, The Princess Witch",
            "ability:Claudio Severino",
            "ability:Dan Murdock",
            // Gold Pan Dan's unlock needs a combat leaving his opponent out
            // of the ready region: rare (tested in twda_round14).
            "ability:Kyle Strathcona, Cardinal of Canada",
            "ability:Masika",
            "ability:Quentin",
            "ability:Mélusine d'Anjou",
            "ability:Karif al Numair",
            "ability:Gerald FitzGerald",
            "ability:Paul Cordwood",
            "ability:Bruce de Guy",
            "ability:Nehemiah",
            "ability:Baba Yaga, the Iron Hag",
            "ability:Synner-G",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Alex Camille",
                    "Carna, The Princess Witch",
                    "Claudio Severino",
                    "Dan Murdock",
                    "Gold Pan Dan",
                    "Kyle Strathcona, Cardinal of Canada",
                    "Masika",
                    "Quentin",
                    "Mélusine d'Anjou",
                    "Karif al Numair",
                    "Gerald FitzGerald",
                    "Paul Cordwood",
                    "Bruce de Guy",
                    "Nehemiah",
                    "Baba Yaga, the Iron Hag",
                    "Synner-G",
                    "Vlad Tepes",
                    "Andrew Stuart",
                    "Orlando Oriundus",
                    "Mimir",
                    "Strohmann",
                    "De Sade",
                    "Dracon, The",
                    "Selena",
                    "Suhailah",
                    "Righteous Endeavor",
                    "Maldavis",
                    "Bulscu",
                    "Badr, Shadow of Granada",
                    "Aimery Methuin",
                    "Dr. Julius Sutphen",
                    "Martin Franckel",
                ],
            );
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Sabbat) && c.capacity >= 4, 4);
            per_seat(e, |c| c.clan == "Tremere", 4);
            // Younger untitled Sabbat vampires beside Gerald FitzGerald.
            per_seat(
                e,
                |c| {
                    c.sect == Some(zvtes::crypt::Sect::Sabbat)
                        && c.title == zvtes::crypt::Title::None
                        && c.capacity <= 5
                },
                4,
            );
            // A retainer on Carna, for her to burn.
            let carna = find_card("Carna, The Princess Witch");
            if let Some(m) = (0..e.state.minions.len())
                .map(|i| zvtes::ids::MinionId(i as u32))
                .find(|m| e.state.minions[m.index()].crypt_card() == Some(carna))
            {
                let owner = e.state.minions[m.index()].owner;
                e.state.cards.push(zvtes::state::CardInPlay::new(
                    zvtes::state::find_library("Raven Spy"),
                    owner,
                    Some(m),
                    0,
                ));
            }
        },
        seeds: 70,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 15 (slice 16aa): the library cards.
    random_games_with_twda_round_15a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Arcanum Chapterhouse, Alexandria",
            "Burnt Offerings",
            "Corporal Reservoir",
            "Curse of Nitocris",
            "Derange",
            "Descent into Darkness",
            "Diabolic Lure",
            "Domain of Evernight",
            "Dual Form",
            "Engling Fury",
            "Eye of Hazimel",
            "Flurry of Action",
            "Hag's Wrinkles",
            "Into Thin Air",
            "Madness Network",
            "Malkavian Dementia",
            "Mantle of the Bestial Majesty",
            "Mythic Form",
            "Outside the Hourglass",
            "Pocket Out of Time",
            "Stunt Cycle",
            "Taking the Skin: Minion",
            "Tattoo Signal",
            "Thrown Gate",
            "Tye Cooper",
            "Typhonic Beast",
            // For Hag's Wrinkles' equip actions and Arcanum Chapterhouse's
            // hunting grounds.
            "Kevlar Vest",
            ".44 Magnum",
            "Flak Jacket",
            "Base Hunting Ground",
        ],
        covers: &[
            "play:Arcanum Chapterhouse, Alexandria",
            "play:Burnt Offerings",
            "play:Corporal Reservoir",
            "play:Curse of Nitocris",
            "play:Derange",
            "play:Descent into Darkness",
            "play:Domain of Evernight",
            "play:Dual Form",
            "play:Engling Fury",
            "play:Eye of Hazimel",
            "play:Flurry of Action",
            "play:Hag's Wrinkles",
            "play:Into Thin Air",
            "play:Madness Network",
            "play:Malkavian Dementia",
            "play:Mantle of the Bestial Majesty",
            "play:Mythic Form",
            "play:Outside the Hourglass",
            "play:Pocket Out of Time",
            "play:Stunt Cycle",
            "play:Tattoo Signal",
            "play:Thrown Gate",
            "play:Tye Cooper",
            "play:Typhonic Beast",
            "ability:Corporal Reservoir",
            "ability:Descent into Darkness",
            "ability:Eye of Hazimel",
            "ability:Madness Network",
            "play:Diabolic Lure",
            "play:Taking the Skin: Minion",
            "ability:Dual Form",
            "ability:Derange",
            "ability:Into Thin Air",
            "ability:Pocket Out of Time",
            "ability:Tattoo Signal",
        ],
        setup: |e, _| {
            let has = |c: &CryptCard, d: &str| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d));
            per_seat(e, |c| c.clan.starts_with("Malkavian"), 4);
            per_seat(e, |c| c.clan == "Giovanni", 4);
            per_seat(e, |c| c.seraph || c.black_hand, 4);
            per_seat(e, |c| c.infernal && has(c, "dai"), 4);
            per_seat(e, |c| has(c, "obf") && has(c, "tem"), 4);
            per_seat(e, |c| has(c, "obt") && has(c, "tem"), 4);
            per_seat(e, |c| has(c, "pro"), 4);
            per_seat(e, |c| has(c, "pot") && has(c, "ser"), 4);
            per_seat(e, |c| has(c, "cel"), 4);
            per_seat(e, |c| has(c, "aus"), 4);
            per_seat(e, |c| has(c, "abo"), 4);
            per_seat(e, |c| has(c, "for") || has(c, "spi"), 4);
            per_seat(e, |c| has(c, "thn") || has(c, "obf"), 4);
            // A frail ally each: Taking the Skin: Minion needs a minion
            // burned in combat, too rare among vampires at 300 seeds.
            for s in 0..4 {
                e.add_ally(SeatId(s), zvtes::state::find_library("Underbridge Stray"));
            }
        },
        seeds: 50,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 15 (slice 16aa): the vampires.
    random_games_with_twda_round_15b_hold_invariants_and_replay: Fixture {
        // Dominate and Auspex cards for Edward Vignes and Katherine
        // Stoddard, a master for Walker Grimes, a political action for
        // Donald Cargill, Celerity for Shalmath's bar.
        slice: &[
            "Deflection",
            "Eyes of Argus",
            "Kine Resources Contested",
            "Villein",
            "Line Brawl",
            "Political Ally",
        ],
        covers: &[
            "ability:Abdelsobek",
            "ability:Ghede",
            "ability:Juniper",
            "ability:Saul Meira",
            "ability:Feo Ramos",
            "ability:Shalmath",
            "ability:Cybele",
            "ability:Edward Vignes",
            "ability:Iris Bennett",
            "ability:Katherine Stoddard",
            "ability:Bolesław Gutowski",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Abdelsobek",
                    "Ghede",
                    "Juniper",
                    "Saul Meira",
                    "Feo Ramos",
                    "Shalmath",
                    "Cybele",
                    "Edward Vignes",
                    "Iris Bennett",
                    "Katherine Stoddard",
                    "Bolesław Gutowski",
                    "César Holfield",
                    "Donald Cargill",
                    "Lubomira Hradok",
                    "Walker Grimes",
                    "Skidmark",
                    "Franciscus",
                    "Appius Claudius Corvus",
                    "Onaedo",
                    "Tegyrius, Vizier",
                ],
            );
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Sabbat) && c.capacity >= 4, 4);
            per_seat(e, |c| c.title != zvtes::crypt::Title::None, 4);
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 16 (slice 16ab): the library cards.
    random_games_with_twda_round_16a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Corpse Minion",
            "Dark Web Procurer",
            "Death Seeker",
            "Decapitate",
            "Fast Reaction",
            "Fee Stake: Perth",
            "Gran Madre di Dio, Italy",
            "Institution Hunting Ground",
            "IR Goggles",
            "Kindred Intelligence",
            "Light Intensifying Goggles",
            "Malkavian Rider Clause",
            "Night Moves",
            "Nosferatu Bestial",
            "Nosferatu Kingdom",
            "Patagia: Flaps Allowing Limited Flight",
            "Ponticulus",
            "Praxis Seizure: York",
            "Righteous Aura",
            "Rumble",
            "Seal of Veddartha",
            "Sense Death",
            "Smash and Grab",
            "Tremere Convocation",
            "Vaticination",
            "Vivienne Géroux",
            "Wrong and Crosswise",
            // An aim card for the Goggles' store, an Animalism retainer for
            // the Bestial, a political action for the Rider Clause and
            // Wrong and Crosswise.
            "Target Vitals",
            "Raven Spy",
            "Kine Resources Contested",
        ],
        covers: &[
            "play:Corpse Minion",
            "play:Dark Web Procurer",
            "play:Death Seeker",
            "play:Decapitate",
            "play:Fast Reaction",
            "play:Fee Stake: Perth",
            "play:Gran Madre di Dio, Italy",
            "play:Institution Hunting Ground",
            "play:IR Goggles",
            "play:Kindred Intelligence",
            "play:Light Intensifying Goggles",
            "play:Malkavian Rider Clause",
            "play:Night Moves",
            "play:Nosferatu Bestial",
            "play:Nosferatu Kingdom",
            "play:Patagia: Flaps Allowing Limited Flight",
            "play:Ponticulus",
            "play:Praxis Seizure: York",
            "play:Righteous Aura",
            "play:Rumble",
            "play:Seal of Veddartha",
            "play:Sense Death",
            "play:Smash and Grab",
            "play:Tremere Convocation",
            "play:Vaticination",
            "play:Vivienne Géroux",
            "play:Wrong and Crosswise",
            "ability:Corpse Minion",
            "ability:Fee Stake: Perth",
            "ability:Institution Hunting Ground",
            "ability:IR Goggles",
            "ability:Light Intensifying Goggles",
            "ability:Nosferatu Bestial",
            "ability:Nosferatu Kingdom",
            "ability:Patagia: Flaps Allowing Limited Flight",
            "ability:Ponticulus",
            "ability:Seal of Veddartha",
            "ability:Tremere Convocation",
            "ability:Vivienne Géroux",
        ],
        setup: |e, _| {
            let has = |c: &CryptCard, d: &str| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d));
            use zvtes::crypt::Sect;
            per_seat(e, |c| c.clan == "Tremere", 4);
            per_seat(e, |c| c.clan == "Salubri antitribu", 4);
            per_seat(e, |c| c.clan == "Nosferatu", 4);
            per_seat(e, |c| c.clan == "Nosferatu antitribu", 4);
            per_seat(e, |c| c.clan == "Malkavian antitribu", 4);
            per_seat(e, |c| c.clan == "Malkavian", 4);
            per_seat(e, |c| c.clan == "Banu Haqim", 4);
            per_seat(e, |c| c.clan == "True Brujah", 4);
            per_seat(e, |c| c.sect == Some(Sect::Anarch) && c.capacity >= 5, 4);
            per_seat(e, |c| c.sect == Some(Sect::Camarilla) && c.capacity >= 6, 4);
            per_seat(e, |c| c.sect == Some(Sect::Sabbat), 4);
            per_seat(e, |c| has(c, "aus") && has(c, "dem"), 4);
            per_seat(e, |c| has(c, "obf"), 4);
            per_seat(e, |c| has(c, "pot"), 4);
            per_seat(e, |c| has(c, "ani"), 4);
            // A Nosferatu antitribu to influence, for Nosferatu Kingdom.
            let antitribu: Vec<u16> = CRYPT
                .iter()
                .enumerate()
                .filter(|(i, c)| c.clan == "Nosferatu antitribu" && absent(e, *i as u16))
                .map(|(i, _)| i as u16)
                .take(4)
                .collect();
            for (s, card) in antitribu.into_iter().enumerate() {
                e.state.seats[s].uncontrolled.push(zvtes::state::UncontrolledSlot {
                    card,
                    copy: Default::default(),
                    counters: 0,
                    banished: None,
                });
            }
            // A Corpse Minion on each seat's first vampire: employed in play,
            // its intercept came too rarely from random play at 300 seeds.
            for s in 0..e.state.seats.len() {
                let owner = SeatId(s as u8);
                if let Some(m) = (0..e.state.minions.len())
                    .map(|i| zvtes::ids::MinionId(i as u32))
                    .find(|m| e.state.minions[m.index()].owner == owner)
                {
                    e.state.cards.push(zvtes::state::CardInPlay::new(
                        zvtes::state::find_library("Corpse Minion"),
                        owner,
                        Some(m),
                        0,
                    ));
                }
            }
        },
        seeds: 110,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 16 (slice 16ab): the vampires.
    random_games_with_twda_round_16b_hold_invariants_and_replay: Fixture {
        // Equipment for Marie Faucigny, a location for General Perfidio
        // Díos to guard, a political action for Fiorenza Savona.
        slice: &[
            "Laptop Computer",
            ".44 Magnum",
            "Conceal",
            "Kine Resources Contested",
            "Villein",
        ],
        covers: &[
            "ability:Qawiyya el-Ghaduba",
            "ability:Okulos",
            "ability:General Perfidio Díos",
            "ability:Nefertiti",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Aisling Sturbridge",
                    "Blythe Candeleria",
                    "Dr. Solomon Grey",
                    "General Perfidio Díos",
                    "Kite",
                    "Marie Faucigny",
                    "Qawiyya el-Ghaduba",
                    "Richard Tauber, Ayelea's Puppet",
                    "Rodolfo",
                    "Fiorenza Savona",
                    "Okulos",
                    "Len Konopka",
                ],
            );
            per_seat(
                e,
                |c| c.adv && ["Karsh", "Menele", "Yazid Tamari", "Nefertiti"].contains(&c.name),
                4,
            );
            per_seat(e, |c| c.clan == "Tremere", 4);
            per_seat(e, |c| c.disciplines.iter().any(|d| d.eq_ignore_ascii_case("obf")), 4);
            // General Perfidio Díos locked, with a location to guard.
            let g = find_card("General Perfidio Díos");
            if let Some(i) = e.state.minions.iter().position(|m| m.crypt_card() == Some(g)) {
                e.state.minions[i].locked = true;
                let owner = e.state.minions[i].owner;
                e.state.cards.push(zvtes::state::CardInPlay::new(
                    zvtes::state::find_library("Palatial Estate"),
                    owner,
                    None,
                    0,
                ));
            }
        },
        seeds: 30,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 17 (slice 16ac): the library cards.
    random_games_with_twda_round_17a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Alvusia",
            "Argent Baton",
            "As the Crow",
            "Black Sunrise",
            "Botched Move",
            "Call the Wild Hunt",
            "Centralized Background Check",
            "Cold Aura",
            "Command of the Beast",
            "Crematorium",
            "Dam the Heart's River",
            "Dis Pater",
            "Dive Bomb",
            "Earthshock",
            "Ensemble",
            "Filchware's Pawn Shop",
            "Gianna di Canneto",
            "Giulia Giovanni Abruzzina",
            "Guide and Mentor",
            "Hand Contract",
            "Increased Strength",
            "Infamous Insurgent",
            "Lapse",
            "Leadership Vacuum",
            "Legion",
            "Morgue Hunting Ground",
            "Path of Bone, The",
            "Path of the Scorched Heart, The",
            "Port Authority",
            "Promise of 1528",
            "Prophecies of Gehenna",
            "Provision of the Silsila",
            "Public Enemy",
            "Raw Recruit",
            "Retribution",
            "Rockheart",
            "Ruins of Villers Abbey, Belgium",
            "Shakar",
            "Spiritual Intervention",
            "Spontaneous Power",
            "Stonestrength",
            "Therbold Realty",
            "Thin Blood",
            "Thoughts Betrayed",
            "Waxen Poetica",
            // A Master: Discipline for Legion, an archetype for Guide and
            // Mentor, an animal for Call the Wild Hunt, equipment for
            // Gianna, Filchware's and the Background Check.
            "Abombwe",
            "Monster",
            "Dog Pack",
            ".44 Magnum",
            // A contract for Provision of the Silsila (its chain too rare
            // for a key: its tests cover it).
            "Priority Contract",
        ],
        covers: &[
            "play:Alvusia",
            "play:Argent Baton",
            "play:As the Crow",
            "play:Black Sunrise",
            "play:Botched Move",
            "play:Call the Wild Hunt",
            "play:Centralized Background Check",
            "play:Cold Aura",
            "play:Command of the Beast",
            "play:Crematorium",
            "play:Dam the Heart's River",
            "play:Dis Pater",
            "play:Dive Bomb",
            "play:Earthshock",
            "play:Ensemble",
            "play:Filchware's Pawn Shop",
            "play:Gianna di Canneto",
            "play:Giulia Giovanni Abruzzina",
            "play:Guide and Mentor",
            "play:Hand Contract",
            "play:Increased Strength",
            "play:Infamous Insurgent",
            "play:Lapse",
            "play:Leadership Vacuum",
            "play:Legion",
            "play:Morgue Hunting Ground",
            "play:Path of Bone, The",
            "play:Path of the Scorched Heart, The",
            "play:Port Authority",
            "play:Promise of 1528",
            "play:Prophecies of Gehenna",
            "play:Public Enemy",
            "play:Raw Recruit",
            "play:Retribution",
            "play:Rockheart",
            "play:Ruins of Villers Abbey, Belgium",
            "play:Shakar",
            "play:Spiritual Intervention",
            "play:Spontaneous Power",
            "play:Stonestrength",
            "play:Therbold Realty",
            "play:Thin Blood",
            "play:Thoughts Betrayed",
            "play:Waxen Poetica",
            "ability:Alvusia",
            "ability:Argent Baton",
            "ability:Crematorium",
            "ability:Dis Pater",
            "ability:Filchware's Pawn Shop",
            "ability:Gianna di Canneto",
            "ability:Giulia Giovanni Abruzzina",
            "ability:Guide and Mentor",
            "ability:Hand Contract",
            "ability:Infamous Insurgent",
            "ability:Legion",
            "ability:Morgue Hunting Ground",
            "ability:Path of Bone, The",
            "ability:Prophecies of Gehenna",
            "ability:Raw Recruit",
            "ability:Ruins of Villers Abbey, Belgium",
            "ability:Shakar",
            "ability:Waxen Poetica",
        ],
        setup: |e, _| {
            let has = |c: &CryptCard, d: &str| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d));
            use zvtes::crypt::Sect;
            per_seat(e, |c| c.clan == "Tremere", 4);
            per_seat(e, |c| c.clan == "Gargoyle", 4);
            per_seat(e, |c| c.clan == "Giovanni", 4);
            per_seat(e, |c| c.clan == "Banu Haqim", 4);
            per_seat(e, |c| c.clan == "Daughter of Cacophony", 4);
            per_seat(e, |c| c.clan == "Harbinger of Skulls", 4);
            per_seat(e, |c| c.clan == "True Brujah", 4);
            per_seat(e, |c| c.black_hand, 4);
            per_seat(e, |c| c.sect == Some(Sect::Camarilla) && c.capacity >= 6, 4);
            per_seat(e, |c| c.sect == Some(Sect::Anarch), 4);
            per_seat(e, |c| c.title != zvtes::crypt::Title::None, 4);
            per_seat(e, |c| c.capacity >= 8, 4);
            per_seat(e, |c| has(c, "ani") && has(c, "pro"), 4);
            // Giulia beside seat 0's Giovanni: her lock needs one in combat.
            e.add_ally(SeatId(0), zvtes::state::find_library("Giulia Giovanni Abruzzina"));
            // Dis Pater in play there, seven ash heap cards to remove.
            e.state.cards.push(zvtes::state::CardInPlay::new(
                zvtes::state::find_library("Dis Pater"),
                SeatId(0),
                None,
                0,
            ));
            for _ in 0..7 {
                e.state.seats[0].ash.push(zvtes::state::find_library("Conceal"));
            }
        },
        seeds: 70,
        ..BASE
    };
    /// Legacy cards for TWDA decks, round 17 (slice 16ac): the vampires.
    random_games_with_twda_round_17b_hold_invariants_and_replay: Fixture {
        // Equipment for Martino, Baldesar, Fatima and White Lily, the Eye
        // for Lambach, a location for Guillaume and Porphyry, a political
        // action for Jessica and Reverend Adams, a werewolf for Joe, a
        // Blood Sorcery card for Claudio's discard.
        slice: &[
            ".44 Magnum",
            "Laptop Computer",
            "Eye of Hazimel",
            "Palatial Estate",
            "Kine Resources Contested",
            "Conceal",
            "Renegade Garou",
            "Apportation",
        ],
        covers: &[
            "ability:Angelo",
            "ability:Anu Diptinatpa",
            "ability:Barbaro Lucchese",
            "ability:Claudio Severino",
            "ability:Fatima al-Faqadi",
            "ability:Hannibal",
            "ability:Joe \"Boot\" Hill",
            "ability:Lambach",
            "ability:Nu, The Pillar",
            "ability:Porphyry",
            "ability:Verbruch",
            "ability:White Lily",
            "ability:Xaviar",
            "ability:Yong-Sun, Harmonist",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Angelo",
                    "Anu Diptinatpa",
                    "Baldesar Rossellini",
                    "Barbaro Lucchese",
                    "Claudio Severino",
                    "Dr. Oliver Genet",
                    "Echo",
                    "Fatima al-Faqadi",
                    "Genina, The Red Poet",
                    "Guillaume Giovanni",
                    "Joe \"Boot\" Hill",
                    "Kestrelle Hayes",
                    "Kisha Bhimji",
                    "Lucita",
                    "Martino della Passaglia",
                    "Mitchell, The Headhunter",
                    "Nu, The Pillar",
                    "Porphyry",
                    "Reverend Adams",
                    "Sascha Vykos, The Angel of Caine",
                    "Tori Longwood",
                    "Verbruch",
                    "Victor Pelletier",
                    "White Lily",
                    "Yong-Sun, Harmonist",
                ],
            );
            per_seat(e, |c| c.name == "Xaviar" && !c.adv, 4);
            // A werewolf at every seat, for Joe "Boot" Hill's rush.
            for s in 0..4 {
                e.add_ally(SeatId(s), zvtes::state::find_library("Renegade Garou"));
            }
            per_seat(
                e,
                |c| c.adv && ["Alan Sovereign", "Hannibal", "Jessica", "Lambach"].contains(&c.name),
                4,
            );
            // Hesha's groups are one vampire: G2 only if no Hesha is dealt.
            if !e.state.minions.iter().any(|m| m.name() == "Hesha Ruhadze") {
                per_seat(e, |c| c.name == "Hesha Ruhadze" && c.group == 2, 4);
            }
            per_seat(e, |c| c.clan == "Tremere", 4);
            per_seat(e, |c| c.clan == "Werewolf" || c.clan == "Gargoyle", 4);
        },
        seeds: 120,
        ..BASE
    };
    /// Legacy cards, round 18 (slice 16ad): the library cards (Hatch the
    /// Viper's ability first at seed 39).
    random_games_with_twda_round_18a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Admonitions, The",
            "Communal Haven: Cathedral",
            "Conflagration",
            "Creation Rites",
            "Crusade: Chicago",
            "Crusade: Istanbul",
            "Crusade: London",
            "Dodge",
            "Eternal Vigilance",
            "Hatch the Viper",
            "Helicopter",
            "Hidden Lurker",
            "Improvised Flamethrower",
            "Leverage",
            "Nosferatu Justicar",
            "NSA Trio",
            "Sacrificial Lamb",
            "Secret Library of Alexandria, The",
            "Shanty Town Hunting Ground",
            "Storage Annex",
            // A gun striking at long range, a Master: Discipline card for
            // Creation Rites' search.
            ".44 Magnum",
            "Abombwe",
        ],
        covers: &[
            "play:Admonitions, The",
            "play:Communal Haven: Cathedral",
            "play:Conflagration",
            "play:Creation Rites",
            "play:Crusade: Chicago",
            "play:Crusade: Istanbul",
            "play:Crusade: London",
            "play:Dodge",
            "play:Eternal Vigilance",
            "play:Hatch the Viper",
            "play:Helicopter",
            "play:Hidden Lurker",
            "play:Improvised Flamethrower",
            "play:Leverage",
            "play:Nosferatu Justicar",
            "play:NSA Trio",
            "play:Sacrificial Lamb",
            "play:Secret Library of Alexandria, The",
            "play:Shanty Town Hunting Ground",
            "play:Storage Annex",
            "ability:Admonitions, The",
            "ability:Communal Haven: Cathedral",
            "ability:Eternal Vigilance",
            "ability:Hatch the Viper",
            "ability:Helicopter",
            "ability:Improvised Flamethrower",
            "ability:Secret Library of Alexandria, The",
            "ability:Shanty Town Hunting Ground",
            "ability:Storage Annex",
        ],
        setup: |e, _| {
            use zvtes::crypt::{Sect, Title};
            let has = |c: &CryptCard, d: &str| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d));
            per_seat(
                e,
                |c| c.sect == Some(Sect::Sabbat)
                    && matches!(c.title, Title::Archbishop(_) | Title::Priscus | Title::Cardinal | Title::Regent),
                4,
            );
            per_seat(e, |c| c.black_hand, 4);
            per_seat(e, |c| c.sect == Some(Sect::Sabbat), 4);
            per_seat(e, |c| c.clan == "Nosferatu" && c.sect == Some(Sect::Camarilla), 4);
            per_seat(e, |c| c.clan == "Nosferatu antitribu", 4);
            per_seat(e, |c| has(c, "obf"), 4);
            per_seat(e, |c| has(c, "pro") && has(c, "ser"), 4);
            per_seat(e, |c| has(c, "pot") || has(c, "dai"), 4);
        },
        seeds: 60,
        ..BASE
    };
    /// Legacy cards, round 18 (slice 16ad): the vampires.
    random_games_with_twda_round_18b_hold_invariants_and_replay: Fixture {
        // Cards with Celerity for Antoinette's surcharge, a weapon for the
        // combats.
        slice: &[".44 Magnum", "Side Strike", "Dodge"],
        covers: &[
            "ability:Eurayle Gelasia Mylonas",
            "ability:Fergus Alexander",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Antoinette DuChamp",
                    "Bobby Lemon",
                    "Chandler Hungerford",
                    "Christine Boscacci",
                    "Eurayle Gelasia Mylonas",
                    "Fergus Alexander",
                    "Greensleeves",
                    "Julius",
                    "Lukas",
                    "Mirembe Kabbada",
                    "Navar McClaren",
                    "Ohanna",
                    "Samson",
                    "Smudge the Ignored",
                ],
            );
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Sabbat), 4);
            per_seat(e, |c| c.clan == "Gangrel", 4);
        },
        seeds: 30,
        ..BASE
    };    /// Legacy cards, round 19 (slice 16ae): the powers and convictions, on
    /// imbued covering every virtue.
    random_games_with_twda_round_19a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Abjure",
            "Champion",
            "Discern",
            "Donate",
            "Foresee",
            "Hide",
            "Illuminate",
            "Inspire",
            "Project",
            "Rejuvenate",
            "Respire",
            "Shame",
            "Surge",
            "Vigilance",
            "React with Conviction",
            "Second Sight",
            "Strike with Conviction",
        ],
        covers: &[
            "play:Abjure",
            "play:Champion",
            "play:Discern",
            "play:Donate",
            "play:Foresee",
            "play:Hide",
            "play:Illuminate",
            "play:Inspire",
            "play:Project",
            "play:Rejuvenate",
            "play:Respire",
            "play:Shame",
            "play:Surge",
            "play:Vigilance",
            "play:React with Conviction",
            "play:Second Sight",
            "play:Strike with Conviction",
            "ability:Abjure",
            // (ability:Champion: starved within 300 seeds; scripted in
            // tests/rounds_16_25/twda_round19.rs.)
            "ability:Discern",
            "ability:Donate",
            "ability:Foresee",
            "ability:Hide",
            "ability:Illuminate",
            "ability:Inspire",
            "ability:Project",
            "ability:Rejuvenate",
            "ability:Respire",
            "ability:Surge",
            "ability:Vigilance",
            "ability:Second Sight",
            "ability:Strike with Conviction",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Anna \"Dictatrix11\" Suljic",
                    "Béatrice \"Oracle171\" Tremblay",
                    "Earl \"Shaka74\" Deams",
                    "Erick \"Shophet125\" Franco",
                    "François \"Warden\" Loehr",
                    "Inez \"Nurse216\" Villagrande",
                    "Jack \"Hannibal137\" Harmon",
                    "Jennie \"Cassie247\" Orne",
                    "Jennifer \"Flame61\" Vidisania",
                    "John \"Cop90\" O'Malley",
                    "Leaf \"Potter116\" Pankowski",
                    "Liz \"Ticket312\" Thornton",
                    "Lupe \"Cabbie22\" Droin",
                    "Maman Boumba",
                    "Marion \"Teacher193\" Perks",
                    "Paul \"Sixofswords29\" Moreton",
                    "Pedro Cortez",
                    "Peter \"Outback295\" Rophail",
                    "Travis \"Traveler72\" Miller",
                    "Xian \"DziDzat155\" Quan",
                ],
            );
        },
        seeds: 40,
        ..BASE
    };
    /// Legacy cards, round 19 (slice 16ae): the imbued, convictions to pay
    /// their costs.
    random_games_with_twda_round_19b_hold_invariants_and_replay: Fixture {
        slice: &["Second Sight", "Strike with Conviction", "Sport Bike"],
        covers: &[
            "play:Second Sight",
            "burn_imbued",
            "ability:Anna \"Dictatrix11\" Suljic",
            // (ability:Erick "Shophet125" Franco, ability:Travis
            // "Traveler72" Miller: starved within 300 seeds; scripted in
            // tests/rounds_16_25/twda_round19.rs.)
            "ability:Jack \"Hannibal137\" Harmon",
            "ability:Jennie \"Cassie247\" Orne",
            "ability:John \"Cop90\" O'Malley",
            "ability:Leaf \"Potter116\" Pankowski",
            "ability:Lupe \"Cabbie22\" Droin",
            "ability:Maman Boumba",
            "ability:Peter \"Outback295\" Rophail",
            "ability:Xian \"DziDzat155\" Quan",
            "ability:Marion \"Teacher193\" Perks",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Anna \"Dictatrix11\" Suljic",
                    "Béatrice \"Oracle171\" Tremblay",
                    "Earl \"Shaka74\" Deams",
                    "Erick \"Shophet125\" Franco",
                    "François \"Warden\" Loehr",
                    "Inez \"Nurse216\" Villagrande",
                    "Jack \"Hannibal137\" Harmon",
                    "Jennie \"Cassie247\" Orne",
                    "Jennifer \"Flame61\" Vidisania",
                    "John \"Cop90\" O'Malley",
                    "Leaf \"Potter116\" Pankowski",
                    "Liz \"Ticket312\" Thornton",
                    "Lupe \"Cabbie22\" Droin",
                    "Maman Boumba",
                    "Marion \"Teacher193\" Perks",
                    "Paul \"Sixofswords29\" Moreton",
                    "Pedro Cortez",
                    "Peter \"Outback295\" Rophail",
                    "Travis \"Traveler72\" Miller",
                    "Xian \"DziDzat155\" Quan",
                ],
            );
        },
        seeds: 150,
        ..BASE
    };
    /// Legacy cards, round 20 (slice 16af): the cards players asked for,
    /// the library cards (Kiasyd's Mytherceria, the Sabbat's).
    random_games_with_twda_round_20a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Aura Absorption",
            "Catacombs",
            "Chanjelin Ward",
            "Fae Contortion",
            "Fee Stake: Corte",
            "Fee Stake: Los Angeles",
            "Goblinism",
            "Great Symposium",
            "Gremlins",
            "Guarded Rubrics",
            "Harvest Rites",
            "Humanitas",
            "Nocturn",
            "Ravager",
            "Song of Pan",
            "Stone Travel",
            "Watchtower: Four Ride Forth",
            // Targets and partners: equipment for Gremlins, a grapple for
            // Fae Contortion, havens for Goblinism, a changeling for Song
            // of Pan and Black Forest Base, Khobar Towers for Nocturn.
            "Kevlar Vest",
            "Immortal Grapple",
            "Secure Haven",
            "Therbold Realty",
            "Mylan Horseed",
            "Black Forest Base",
            "Khobar Towers, Al-Khubar",
        ],
        covers: &[
            "play:Aura Absorption",
            "play:Catacombs",
            "play:Chanjelin Ward",
            "play:Fae Contortion",
            "play:Fee Stake: Corte",
            "play:Fee Stake: Los Angeles",
            "play:Goblinism",
            "play:Great Symposium",
            "play:Gremlins",
            "play:Guarded Rubrics",
            "play:Harvest Rites",
            "play:Humanitas",
            "play:Nocturn",
            "play:Ravager",
            "play:Song of Pan",
            "play:Stone Travel",
            "play:Watchtower: Four Ride Forth",
            "ability:Chanjelin Ward",
            "ability:Guarded Rubrics",
            "ability:Watchtower: Four Ride Forth",
        ],
        setup: |e, _| {
            let has = |c: &CryptCard, d: &str| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d));
            per_seat(e, |c| c.clan == "Kiasyd", 4);
            per_seat(e, |c| c.seraph || c.black_hand, 4);
            per_seat(e, |c| has(c, "obt"), 4);
            per_seat(e, |c| has(c, "pot"), 4);
            per_seat(e, |c| has(c, "aus"), 4);
            per_seat(
                e,
                |c| c.sect == Some(zvtes::crypt::Sect::Anarch) && c.capacity >= 5,
                4,
            );
        },
        seeds: 110,
        ..BASE
    };
    /// Legacy cards, round 20 (slice 16af): the vampires, Winterlich with
    /// a changeling to recruit.
    random_games_with_twda_round_20b_hold_invariants_and_replay: Fixture {
        slice: &["Mylan Horseed", "Kevlar Vest", "Flak Jacket", "Dodge"],
        covers: &[
            "ability:Isanwayen",
            "ability:Arcadian, The",
            "ability:Pherydima",
            "ability:Quincy, The Trapper",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Isanwayen",
                    "Arcadian, The",
                    "Pherydima",
                    "Quincy, The Trapper",
                    "Omme Enberbenight",
                    "Roderick Phillips March",
                    "Dame Hollerton",
                    "Andrew Emory",
                    "Banjoko",
                    "Randel, The Coward",
                    "Winterlich",
                ],
            );
        },
        seeds: 90,
        ..BASE
    };
    /// Legacy cards, round 20 (slice 16af): Stone Travel [MYT]'s cancel of
    /// the combat a block begins, the Kiasyd alone (rare at round 20a's
    /// table).
    random_games_with_twda_round_20c_hold_invariants_and_replay: Fixture {
        slice: &["Stone Travel"],
        covers: &["cancel_combat"],
        setup: |e, _| {
            per_seat(e, |c| c.clan == "Kiasyd", 4);
        },
        seeds: 210,
        ..BASE
    };
    /// Legacy cards, round 21 (slice 16ag): Nights of Reckoning's cards,
    /// the imbued against vampires, convictions to pay their costs, the
    /// Embrace for Blood Cult Awareness Network.
    random_games_with_twda_round_21a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Antithesis",
            "Augur",
            "Angel of Berlin",
            "Blood Cult Awareness Network",
            "Bond",
            "Break the Code",
            "Church of Vindicated Faith, The",
            "Cleave",
            "Crusader Sword, The",
            "Determine",
            "Expiate",
            "Imprison",
            "Inflict",
            "Living Wood Staff",
            "Lock",
            "Moise Kasavubu",
            "Muse of Flame",
            "Punish",
            "Rose Foundation, The",
            "Smite",
            "Unity",
            "Vigil: The Thin Line",
            // Partners: convictions to pay with, equipment for Moise and
            // Angel of Berlin, a vampire-making action for the Network.
            "React with Conviction",
            "Strike with Conviction",
            "Embrace, The",
        ],
        covers: &[
            "play:Antithesis",
            "play:Augur",
            "play:Angel of Berlin",
            "play:Blood Cult Awareness Network",
            "play:Bond",
            "play:Break the Code",
            "play:Church of Vindicated Faith, The",
            "play:Cleave",
            "play:Crusader Sword, The",
            "play:Determine",
            "play:Expiate",
            "play:Imprison",
            "play:Inflict",
            "play:Living Wood Staff",
            "play:Lock",
            "play:Moise Kasavubu",
            "play:Muse of Flame",
            "play:Punish",
            "play:Rose Foundation, The",
            "play:Smite",
            "play:Unity",
            "play:Vigil: The Thin Line",
            "ability:Crusader Sword, The",
            "ability:Living Wood Staff",
            "ability:Cleave",
            "ability:Lock",
            "ability:Moise Kasavubu",
            "ability:Unity",
            "ability:Vigil: The Thin Line",
            "ability:Rose Foundation, The",
            "ability:Church of Vindicated Faith, The",
            "ability:Break the Code",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Anna \"Dictatrix11\" Suljic",
                    "Earl \"Shaka74\" Deams",
                    "Jack \"Hannibal137\" Harmon",
                    "Jennifer \"Flame61\" Vidisania",
                    "John \"Cop90\" O'Malley",
                    "Lupe \"Cabbie22\" Droin",
                    "Paul \"Sixofswords29\" Moreton",
                    "Pedro Cortez",
                    "Inez \"Nurse216\" Villagrande",
                ],
            );
            per_seat(e, |c| !c.imbued && c.capacity >= 5, 4);
            // Convictions for Smite and Expiate; an imbued in each
            // uncontrolled region for The Church of Vindicated Faith.
            let conviction = zvtes::state::find_library("React with Conviction");
            for i in 0..e.state.minions.len() {
                let m = &e.state.minions[i];
                if m.in_play && m.is_imbued() {
                    let owner = m.owner;
                    for _ in 0..5 {
                        e.state.cards.push(zvtes::state::CardInPlay::new(
                            conviction,
                            owner,
                            Some(MinionId(i as u32)),
                            0,
                        ));
                    }
                }
            }
            // One incapacitated, for Bond.
            if let Some(i) = e.state.minions.iter().position(|m| m.in_play && m.is_imbued()) {
                e.state.minions[i].incapacitated = true;
                e.state.minions[i].blood = 0;
            }
            let spare = find_card("Peter \"Outback295\" Rophail");
            for seat in &mut e.state.seats[0..4] {
                seat.uncontrolled.push(zvtes::state::UncontrolledSlot {
                    card: spare,
                    copy: Default::default(),
                    counters: 1,
                    banished: None,
                });
            }
        },
        seeds: 100,
        ..BASE
    };
    /// Legacy cards, round 21 (slice 16ag): the Kiasyd and Faerie Wards.
    random_games_with_twda_round_21b_hold_invariants_and_replay: Fixture {
        slice: &["Faerie Wards", "Kevlar Vest", "Dodge"],
        covers: &[
            "play:Faerie Wards",
            "ability:Julia Prima",
            "ability:Kassiym Malikhair",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Bartholomew",
                    "Julia Prima",
                    "Kassiym Malikhair",
                    "Marconius",
                    "Winterlich",
                    "Isanwayen",
                ],
            );
            per_seat(e, |c| c.clan == "Pander", 4);
        },
        seeds: 30,
        ..BASE
    };
    /// Round 22 (slice 16ah): Anarch Unbound's library cards and its
    /// Anarchs' abilities, with vehicles and an Anarch's intercept.
    random_games_with_twda_round_22a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Field Training",
            "Illegalism",
            "Netwar",
            "Red Question, The",
            "Zephyr",
            // Partners: vehicles for Vulture, an Anarch's master card for
            // Salvador, an intercept the sect change reads.
            "Sport Bike",
            "Learjet",
            "Anarch Free Press, The",
            "Protection Racket",
        ],
        covers: &[
            "play:Field Training",
            "play:Illegalism",
            "play:Netwar",
            "play:Red Question, The",
            "play:Zephyr",
            "ability:Javier Montoya",
            "ability:Daliah",
            "ability:Vulture",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Daliah",
                    "Gengis",
                    "Javier Montoya",
                    "Jenna Cross",
                    "Salvador Garcia",
                    "Vulture",
                    "Marguerite Foccart",
                    "Boss Callihan",
                ],
            );
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Camarilla), 4);
        },
        seeds: 30,
        ..BASE
    };
    /// Round 22 (slice 16ah): Victor Gerard and Philip van Vermeer IV
    /// playing as a Camarilla vampire, a prince and a Ventrue.
    random_games_with_twda_round_22b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Justicar Retribution",
            "Second Tradition: Domain",
            "Ventrue Headquarters",
            "Political Ally",
        ],
        covers: &[
            "play:Justicar Retribution",
            "play:Ventrue Headquarters",
        ],
        setup: |e, _| {
            named(
                e,
                &["Victor Gerard", "Philip van Vermeer IV", "Boss Callihan"],
            );
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Sabbat), 4);
        },
        seeds: 30,
        ..BASE
    };
    /// Round 26 (slice 16al): Gehenna's events, masters and actions, with
    /// the set's vampires.
    random_games_with_twda_round_26a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Veil of Darkness",
            "Becoming of Ennoia",
            "Diamond Thunderbolt, The",
            "Chain of Command",
            "Black Hand Ritual",
            "Bravo",
            "Curmudgeon",
            "Loner",
            "Traditionalist",
            "Entrenching",
            "Emergency Preparations",
            "Friend of Mine",
            "Games of Instinct",
            "Jack of Both Sides",
            "Momentum's Edge",
            "Nod",
            "Personal Involvement",
            "Root of Vitality",
            "Tapestry of Blood",
            "Virolax Facility",
            "Siphon",
            "Sleep Unseen",
            "Flash Grenade",
            "Caseless Rounds",
            "Scattershot",
            "Esgrima",
        ],
        covers: &["play:Chain of Command", "play:Bravo", "play:Siphon"],
        setup: |e, _| {
            named(
                e,
                &[
                    "Afifa, The Herald",
                    "Alicia Barrows",
                    "Hazimel",
                    "Jacob, The Glitch",
                    "Shahid",
                    "Antara",
                    "Cyscek",
                    "Count Germaine",
                    "Theo Bell",
                    "Seren Sukardi",
                    "Muhandis",
                    "Spider",
                ],
            );
        },
        seeds: 30,
        ..BASE
    };
    /// Round 26 (slice 16al): Anarchs' cards and vampires, with strikes,
    /// referendums and steals to meet them.
    random_games_with_twda_round_26b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Redline",
            "Brinksmanship",
            "Mob Rule",
            "Rant!",
            "Emissary",
            "Peace Treaty",
            "Bribes",
            "Liberty Club Intrigue",
            "Ghouled",
            "Repo Man",
            "Magazine",
            "Improvised Tactics",
            "Undead Persistence",
            "Cry Wolf",
            "Delivery Truck",
            "Gather",
            "Go Anarch",
            "Seattle Committee",
            "Sowing Dissension",
            "Skullduggery",
            "Firebrand",
            "Pushing the Limit",
            "Sword of Nuln",
            "Meat Hook",
            "Car Bomb",
            "Year of Fortune",
            "Presence",
        ],
        covers: &["play:Mob Rule", "play:Redline", "play:Skullduggery"],
        setup: |e, _| {
            named(
                e,
                &[
                    "Smallpox Griet",
                    "Lord Ashton",
                    "Tusk, The Talebearer",
                    "Karsh",
                    "Jeremy MacNeil",
                    "Juggler",
                    "Lucita",
                    "Sundown",
                    "Torvus Bloodbeard",
                    "Ardan Lane",
                    "Nedal, The Careless",
                    "Kahina the Sorceress",
                ],
            );
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Anarch), 2);
        },
        seeds: 30,
        ..BASE
    };
    /// Round 27 (slice 16am): Noites Brasileiras' cards and vampires.
    random_games_with_twda_round_27a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Porto de Santos",
            "Academia de Campeões, São Paulo",
            "Bar Último Trago, Campina Grande",
            "Cãoera",
            "Chave de Braço",
            "Convento da Penha, Vila Velha",
            "Destilaria Estrela da Paraíba",
            "Hálito Negro",
            "Iara",
            "Lambreta",
            "Meia Lua",
            "Mulher de Branco",
            "Palavra Sagrada, Rio de Janeiro",
            "Kine Resources Contested",
        ],
        covers: &["play:Meia Lua", "play:Chave de Braço"],
        setup: |e, _| {
            named(
                e,
                &[
                    "Aríete",
                    "Bruxa Branca",
                    "Caique",
                    "Dorinha, a Confusa",
                    "Durok",
                    "Eduardo, o Oráculo Mascarado",
                    "Luana do Lago",
                    "Maria Quitéria",
                    "Mel, a Guerreira Vibrante",
                    "O Encourado",
                    "Rey, o Mentor",
                    "Tubarão",
                ],
            );
        },
        seeds: 30,
        ..BASE
    };
    /// Round 27 (slice 16am): Secrets of New York's cards and vampires.
    random_games_with_twda_round_27b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Aaron Fletcher, Silent Investor",
            "Art Hole, New York, The",
            "Backroom Deal",
            "Circulatory System Outlet",
            "Deadly Secrets",
            "Double Spiral Corporation",
            "Emboldened Councilor",
            "Father Anthony",
            "Information Exchange",
            "Respected Representative",
            "Ron Zertnert, S.A.D. Agent",
            "St. Patrick's Cathedral, New York",
            "Vial of Zapathasura's Vitae",
            ".44 Magnum",
        ],
        covers: &["play:Deadly Secrets", "play:Respected Representative"],
        setup: |e, _| {
            named(
                e,
                &[
                    "Addison Payne",
                    "Carter Vanderweyden",
                    "Elie Sansaricq",
                    "Gianni D'Angelo",
                    "Hellene Panhard",
                    "Hope",
                    "Julia Sowinski",
                    "Kaiser",
                    "Kali",
                    "Katherine Wiese",
                    "Thomas Arturo",
                    "Vritra",
                ],
            );
        },
        seeds: 30,
        ..BASE
    };
    /// Round 28 (slice 16an): Heirs to the Blood's library — Darkness
    /// Within's drain, Blissful Agony's redirect, Pressing Flesh's zombies
    /// (allies in play to burn; a Reanimated Corpse raised gone at once),
    /// Research and Development, The Rising, Shatter the Gate on Annazir,
    /// Hay Ride between Kiev's Blood Brothers, Momentary Delay (Code of
    /// Samiel's ability first at seed 23).
    random_games_with_twda_round_28a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Darkness Within",
            "Blissful Agony",
            "Pressing Flesh",
            "Research",
            "Development",
            "Rising, The",
            "Shatter the Gate",
            "Hay Ride",
            "Momentary Delay",
            "Reanimated Corpse",
            "Groaning Corpse",
            "Hide the Heart",
            "Sword of the Righteous",
            "Code of Samiel",
            "Tend the Flock",
            "Striga",
            "Hunger Moon",
            "Shattering Crescendo",
            "Fanfare for Elysium",
            "Flames of the Netherworld",
            "Houngan",
            "Gift of Sleep",
            "Loving Agony",
            "Vengeance of Samiel",
            "Dagger",
            "Horseshoes",
            "Shattering Crescendo",
        ],
        covers: &[
            "play:Darkness Within",
            "play:Blissful Agony",
            "play:Pressing Flesh",
            "play:Research",
            "play:Development",
            "play:Rising, The",
            "play:Shatter the Gate",
            "play:Hay Ride",
            "play:Momentary Delay",
            "play:Sword of the Righteous",
            "ability:Shatter the Gate",
            "ability:Houngan",
            "ability:Code of Samiel",
        ],
        setup: |e, seed| {
            named(
                e,
                &[
                    "Lord Vauxhall",
                    "Azrael",
                    "Josette",
                    "Annazir",
                    "Danylo",
                    "Ariel",
                    "Baroque",
                    "Hillanvale",
                    "Volo",
                    "Virginie, Prodigy",
                    "Brigitte Mandisa",
                    "Xeper, Sultan of Lepers",
                ],
            );
            for s in 0..4 {
                e.add_ally(SeatId(s), zvtes::state::find_library("Underbridge Stray"));
            }
            // Half the seeds open with two Gehenna events in play, The
            // Rising's requirement.
            if seed % 2 == 0 {
                use zvtes::cards::{Layer, Modifier, Scope};
                for (s, (name, modifier)) in [
                    ("Torpid Blood", Modifier::TorpidBlood),
                    ("Thirst", Modifier::Thirst),
                ]
                .into_iter()
                .enumerate()
                {
                    let card = zvtes::state::find_library(name);
                    let id = CardId(e.state.cards.len() as u32);
                    let c = zvtes::state::CardInPlay::new(card, SeatId(s as u8), None, 0);
                    e.state.cards.push(c);
                    e.state.layers.push(Layer {
                        scope: Scope::InPlay,
                        modifier,
                        source: id,
                    });
                }
            }
        },
        seeds: 40,
        ..BASE
    };
    /// Round 28 (slice 16an): Heirs to the Blood's vampires — Byzar's burn
    /// replacement, Azrael's hunt, Grotesque bound to a location (one in
    /// play, influenced out), Lord Ephraim's mill (two Potio Martyrium),
    /// Mikael's library aim, Slag's referendums, Troglodytia's masters
    /// (Hillanvale's ability first at seed 28).
    random_games_with_twda_round_28b_hold_invariants_and_replay: Fixture {
        slice: &[
            ".44 Magnum",
            "Target Vitals",
            "Foldable Machine Gun",
            "Potio Martyrium",
            "Potio Martyrium",
            "Benefit Performance",
            "Fanfare for Elysium",
            "Lily Prelude",
            "Agent of Power",
            "Thaumaturgy",
            "Capitalist",
            "Cavalier",
            "Din of the Damned",
            "Threading the Path of Orpheus",
            "Off Kilter",
            "Little Mountain Cemetery",
            "Brother in Arms",
            "Blessing of the Name",
            "Ensconced",
            "Patrol",
            "Pounce",
        ],
        covers: &[
            "play:.44 Magnum",
            "play:Target Vitals",
            "play:Potio Martyrium",
            "play:Threading the Path of Orpheus",
            "play:Ensconced",
            "play:Benefit Performance",
            "ability:Mikael Birkholm",
            "ability:La Viuda Blanca",
            "ability:Evil Jensen",
            "ability:Hillanvale",
            "ability:Alcoan",
            "ability:Nahum Enosh",
            "ability:Serenna the White",
            "ability:Titus Camille",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Byzar",
                    "Azrael",
                    "Lord Ephraim Wainwright",
                    "Mikael Birkholm",
                    "Slag",
                    "Troglodytia",
                    "Hillanvale",
                    "La Viuda Blanca",
                    "Evil Jensen",
                    "Mordechai Ben-Nun",
                    "Alcoan",
                    "Baroque",
                    "Nahum Enosh",
                    "Matthew",
                    "Titus Camille",
                    "Serenna the White",
                ],
            );
            // Mikael armed: a gun strike for his library aim.
            let mikael = find_card("Mikael Birkholm");
            let armed = e.state.minions.iter().position(|m| m.crypt_card() == Some(mikael));
            if let Some(m) = armed {
                let owner = e.state.minions[m].owner;
                e.state.cards.push(zvtes::state::CardInPlay::new(
                    zvtes::state::find_library(".44 Magnum"),
                    owner,
                    Some(zvtes::ids::MinionId(m as u32)),
                    0,
                ));
            }
            // Grotesque to influence out, a location in play to bind.
            let grotesque = find_card("Grotesque");
            for s in 0..4u8 {
                e.state.seats[s as usize].uncontrolled.push(zvtes::state::UncontrolledSlot {
                    card: grotesque,
                    copy: Default::default(),
                    counters: 3,
                    banished: None,
                });
                e.state.cards.push(zvtes::state::CardInPlay::new(
                    zvtes::state::find_library("Barrens, The"),
                    SeatId(s),
                    None,
                    0,
                ));
            }
        },
        seeds: 50,
        ..BASE
    };
    /// Round 31 (slice 16aq): Third Edition's combat cards, equipment,
    /// allies, modifiers and first actions — Monomancy's end of combat,
    /// Reality Mirror, the equipment used (Leather Jacket, Starshell Grenade
    /// Launcher, Vial of Garou Blood, Local 1111), Hukros's stash, Left for
    /// Dead's ally, The Art of Love's and Restructure's taken allies
    /// (Hexaped's ability first at seed 102). Abandoning the Flesh, Vendetta
    /// and The Call are dealt but not played in 1,200 seeds (a Dementation
    /// vampire about to burn, a bleed of 3 or more on a Brujah antitribu's
    /// Methuselah, a younger Dementation vampire uncontrolled).
    random_games_with_twda_round_31a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Abandoning the Flesh",
            "Acrobatics",
            "Backstab",
            "Body Arsenal",
            "Bonecraft",
            "Burning Wrath",
            "Disengage",
            "Dissolution",
            "Drain Essence",
            "Kraken's Kiss",
            "Meld with the Land",
            "Mighty Grapple",
            "Nimble Feet",
            "Reality Mirror",
            "Resilience",
            "Shadow Step",
            "Shadow Strike",
            "Skin Trap",
            "Song of Serenity",
            "Black Gloves",
            "Brass Knuckles",
            "Codex of the Damned",
            "Combat Shotgun",
            "Enchanted Marionette",
            "Leather Jacket",
            "Local 1111",
            "San Nicolás de los Servitas",
            "Saturday-Night Special",
            "Sire's Index Finger",
            "Starshell Grenade Launcher",
            "Sword of Judgment",
            "Vial of Garou Blood",
            "White Phosphorus Grenade",
            "Black Spiral Buddy",
            "Corrupt Construction",
            "Courier",
            "Dauntain Black Magician",
            "Escaped Mental Patient",
            "Hexaped",
            "Infernal Familiar",
            "Marijava Ghoul",
            "Political Antagonist",
            "Rafastio Ghoul",
            "Shadow Court Satyr",
            "Succubus",
            "Survivalist",
            "Talaq, The Immortal",
            "Wolf Companion",
            "Young Bloods",
            "Purity of the Beast",
            "Restructure",
            "Art of Love, The",
            "Left for Dead",
            "Cardinal Sin: Insubordination",
            "Cheval de Bataille",
            "Command",
            "Darksight",
            "Gang Tactics",
            "Inconnu Tutelage",
            "Kindred Manipulation",
            "Legwork",
            "Lobotomy",
            "Patterns in the Chaos",
            "Stealth Ritus",
            "Vendetta",
            "Ablative Skin",
            "Bauble",
            "Blessing of Chaos",
            "Blood Feast",
            "Blood of the Sabbat",
            "Bloodbath",
            "Call, The",
            "Cull the Herd",
            "Esbat",
            "Hidden Pathways",
            "Lunatic Eruption",
            "Martial Ritus",
            "Media Influence",
            "Monomancy",
        ],
        covers: &[
            "play:Ablative Skin",
            "play:Acrobatics",
            "play:Art of Love, The",
            "play:Backstab",
            "play:Bauble",
            "play:Black Gloves",
            "play:Black Spiral Buddy",
            "play:Blessing of Chaos",
            "play:Blood Feast",
            "play:Blood of the Sabbat",
            "play:Bloodbath",
            "play:Body Arsenal",
            "play:Bonecraft",
            "play:Brass Knuckles",
            "play:Burning Wrath",
            "play:Cardinal Sin: Insubordination",
            "play:Cheval de Bataille",
            "play:Codex of the Damned",
            "play:Combat Shotgun",
            "play:Command",
            "play:Corrupt Construction",
            "play:Courier",
            "play:Cull the Herd",
            "play:Darksight",
            "play:Dauntain Black Magician",
            "play:Disengage",
            "play:Dissolution",
            "play:Drain Essence",
            "play:Enchanted Marionette",
            "play:Esbat",
            "play:Escaped Mental Patient",
            "play:Gang Tactics",
            "play:Hexaped",
            "play:Hidden Pathways",
            "play:Inconnu Tutelage",
            "play:Infernal Familiar",
            "play:Kindred Manipulation",
            "play:Kraken's Kiss",
            "play:Leather Jacket",
            "play:Left for Dead",
            "play:Legwork",
            "play:Lobotomy",
            "play:Local 1111",
            "play:Lunatic Eruption",
            "play:Marijava Ghoul",
            "play:Martial Ritus",
            "play:Media Influence",
            "play:Meld with the Land",
            "play:Mighty Grapple",
            "play:Monomancy",
            "play:Nimble Feet",
            "play:Patterns in the Chaos",
            "play:Political Antagonist",
            "play:Purity of the Beast",
            "play:Rafastio Ghoul",
            "play:Reality Mirror",
            "play:Resilience",
            "play:Restructure",
            "play:San Nicolás de los Servitas",
            "play:Saturday-Night Special",
            "play:Shadow Court Satyr",
            "play:Shadow Step",
            "play:Shadow Strike",
            "play:Sire's Index Finger",
            "play:Skin Trap",
            "play:Song of Serenity",
            "play:Starshell Grenade Launcher",
            "play:Stealth Ritus",
            "play:Succubus",
            "play:Survivalist",
            "play:Sword of Judgment",
            "play:Talaq, The Immortal",
            "play:Vial of Garou Blood",
            "play:White Phosphorus Grenade",
            "play:Wolf Companion",
            "play:Young Bloods",
            "ability:Ablative Skin",
            "ability:Armin Brenner",
            "ability:Bauble",
            "ability:Bela Kardoza",
            "ability:Bonecraft",
            // (ability:Brass Knuckles: starved within 130 seeds since Reality
            // Mirror's timing moved, first at seed 282 (rules-qa 122.215);
            // scripted in tests/rounds_31_33/twda_round31.rs.)
            "ability:Combat Shotgun",
            "ability:Courier",
            "ability:Darksight",
            "ability:Darvag, The Butcher of Rus",
            "ability:Drusilla Euphemia",
            "ability:Escaped Mental Patient",
            "ability:Father Juan Carlos",
            "ability:Gravitnir",
            "ability:Hexaped",
            "ability:Hidden Pathways",
            "ability:Hukros",
            "ability:Inconnu Tutelage",
            "ability:Isouda de Blaise",
            "ability:Jacques Molay",
            "ability:Kai Simmons",
            "ability:Laszlo Mirac",
            "ability:Leather Jacket",
            "ability:Local 1111",
            "ability:Lunatic Eruption",
            "ability:Restructure",
            "ability:Saturday-Night Special",
            "ability:Starshell Grenade Launcher",
            "ability:Succubus",
            "ability:Survivalist",
            "ability:Sword of Judgment",
            "ability:Talaq, The Immortal",
            "ability:Vial of Garou Blood",
            "ability:White Phosphorus Grenade",
            "ability:Young Bloods",
            "rider:Command",
            "rider:Corrupt Construction",
            "rider:Courier",
            "rider:Left for Dead",
            "rider:Martial Ritus",
            "end_combat",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Armin Brenner",
                    "Axel Von Anders",
                    "Bela Kardoza",
                    "Bill Butler",
                    "Caroline Bishops",
                    "Charlie Tyne",
                    "Conrad Adoula",
                    "Count Vladimir Rustovitch",
                    "Darvag, The Butcher of Rus",
                    "DeSalle",
                    "Dominique Santo Paulo",
                    "Dr. Julius Sutphen",
                    "Droescher One-Eye",
                    "Drusilla Euphemia",
                    "Eric Kressida",
                    "Esoara",
                    "Father Juan Carlos",
                    "Frère Marc",
                    "Gabriel de Cambrai",
                    "Gravitnir",
                    "Guedado",
                    "Hektor",
                    "Hukros",
                    "Humo",
                    "Icarus, The Manchurian",
                    "Isouda de Blaise",
                    "Jacques Molay",
                    "Jaggedy Andy",
                    "Jane Sims",
                    "Joseph Cambridge",
                    "Kai Simmons",
                    "Konrad Fleischer",
                    "Lady Zara Slatikov",
                    "Laszlo Mirac",
                ],
            );
            // Sword of Judgment's ability is only usable by a Brujah antitribu;
            // Hexaped's ability requires a Hexaped ally in play.
            if let Some(i) = e.state.minions.iter().position(|m| {
                m.in_play && m.clan() == Some("Brujah antitribu")
            }) {
                let s = e.state.minions[i].owner.index() as u8;
                common::in_play(e, s, "Sword of Judgment", Some(MinionId(i as u32)));
            }
            e.add_ally(SeatId(0), zvtes::state::find_library("Hexaped"));
        },
        seeds: 300,
        ..BASE
    };
    /// Round 31 (slice 16aq): Third Edition's masters, political actions
    /// and clan actions — the Crusades and Sabbat titles, Political
    /// Struggle's votes, rock-paper-scissors (Malkavian Game, Cracking the
    /// Wall), Sibyl's Tongue's and Recruitment's searches (Club Zombie's
    /// rider first at seed 86).
    random_games_with_twda_round_31b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Amusement Park Hunting Ground",
            "Club Zombie",
            "Cracking the Wall",
            "Damned, The",
            "Danse Macabre",
            "Gang Territory",
            "Gangrel Conspiracy",
            "Haven Affinity",
            "Infernal Pact",
            "Information Network",
            "Legacy of Caine",
            "Lupine Assault",
            "Malkavian Game",
            "Path of Metamorphosis, The",
            "Path of Night, The",
            "Path of the Feral Heart, The",
            "Pentex(TM) Loves You!",
            "Powerbase: Mexico City",
            "Purchase Pact",
            "Recruitment",
            "Sermon of Caine",
            "Slave Auction",
            "Spirit Summoning Chamber",
            "Strained Vitae Supply",
            "Talons of the Dead",
            "Toy Chest Test",
            "Using the Advantage",
            "Ventrue Investment",
            "Vox Senis",
            "Waste Management Operation",
            "Auto-da-fé",
            "Crusade: Detroit",
            "Crusade: New York",
            "Crusade: Philadelphia",
            "Crusade: Pittsburgh",
            "Crusade: Rome",
            "Crusade: Toronto",
            "Deploy the Hand",
            "Dogs of War",
            "Excommunication",
            "Hand Intervention",
            "Perpetual Care",
            "Rabble Razing",
            "Sabbat Inquisitor",
            "Sabbat Priest",
            "Templar",
            "Tithings",
            "Transfer of Power",
            "Patronage",
            "Political Struggle",
            "Pulse of the Canaille",
            "Rave",
            "Recruiting Party",
            "Recure of the Homeland",
            "Shadow of the Beast",
            "Sibyl's Tongue",
            "Sunrise Service",
            "Total Insanity",
            "War Party",
        ],
        covers: &[
            "play:Amusement Park Hunting Ground",
            "play:Auto-da-fé",
            "play:Club Zombie",
            "play:Cracking the Wall",
            "play:Crusade: Detroit",
            "play:Crusade: New York",
            "play:Crusade: Philadelphia",
            "play:Crusade: Pittsburgh",
            "play:Crusade: Rome",
            "play:Crusade: Toronto",
            "play:Damned, The",
            "play:Danse Macabre",
            "play:Deploy the Hand",
            "play:Dogs of War",
            "play:Excommunication",
            "play:Gang Territory",
            "play:Gangrel Conspiracy",
            "play:Hand Intervention",
            "play:Haven Affinity",
            "play:Infernal Pact",
            "play:Information Network",
            "play:Legacy of Caine",
            "play:Lupine Assault",
            "play:Malkavian Game",
            "play:Path of Metamorphosis, The",
            "play:Path of Night, The",
            "play:Path of the Feral Heart, The",
            "play:Patronage",
            "play:Pentex(TM) Loves You!",
            "play:Perpetual Care",
            "play:Political Struggle",
            "play:Powerbase: Mexico City",
            "play:Pulse of the Canaille",
            "play:Purchase Pact",
            "play:Rabble Razing",
            "play:Rave",
            "play:Recruiting Party",
            "play:Recruitment",
            "play:Sabbat Inquisitor",
            "play:Sabbat Priest",
            "play:Sermon of Caine",
            "play:Shadow of the Beast",
            "play:Sibyl's Tongue",
            "play:Slave Auction",
            "play:Spirit Summoning Chamber",
            "play:Strained Vitae Supply",
            "play:Sunrise Service",
            "play:Talons of the Dead",
            "play:Templar",
            "play:Tithings",
            "play:Total Insanity",
            "play:Toy Chest Test",
            "play:Transfer of Power",
            "play:Using the Advantage",
            "play:Ventrue Investment",
            "play:Vox Senis",
            "play:War Party",
            "play:Waste Management Operation",
            "ability:Amusement Park Hunting Ground",
            "ability:Club Zombie",
            "ability:Deploy the Hand",
            "ability:Dogs of War",
            "ability:Hand Intervention",
            "ability:Information Network",
            "ability:Legacy of Caine",
            "ability:Lernean",
            "ability:Margarite",
            "ability:Mary Johnson",
            "ability:Morrow the Sage",
            "ability:Nickolai, The Survivor",
            "ability:Nostoket",
            "ability:Path of Metamorphosis, The",
            "ability:Path of Night, The",
            "ability:Path of the Feral Heart, The",
            "ability:Pentex(TM) Loves You!",
            "ability:Political Struggle",
            "ability:Powerbase: Mexico City",
            "ability:Purchase Pact",
            "ability:Radu Bistri",
            "ability:Raphael Catarari",
            "ability:Redbone McCray",
            "ability:Sabbat Inquisitor",
            "ability:Shadow of the Beast",
            "ability:Slave Auction",
            "ability:Spirit Summoning Chamber",
            "ability:Strained Vitae Supply",
            "ability:Sunrise Service",
            "ability:Templar",
            "ability:Using the Advantage",
            "ability:Uta Kovacs",
            "ability:Ventrue Investment",
            "ability:Vox Senis",
            "ability:War Party",
            "ability:Waste Management Operation",
            "rider:Club Zombie",
            "rider:Deploy the Hand",
            "rider:Powerbase: Mexico City",
            "rider:Total Insanity",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Leo Washington",
                    "Lernean",
                    "Little Willie",
                    "Lord Aaron Wesley Wilkshire",
                    "Louis de Maisonneuve",
                    "Lucubratio",
                    "Lucy Markowitz",
                    "Luke Fellows",
                    "Lula Burch",
                    "Margarite",
                    "Mary Johnson",
                    "Melinda Galbraith",
                    "Beauregard Krueller",
                    "Fabrizia Contreraz",
                    "Harold Zettler, Pentex Director",
                    "Morrow the Sage",
                    "Mowgli",
                    "Mugur Sabau",
                    "Nickolai, The Survivor",
                    "Nostoket",
                    "Patrick",
                    "Radu Bistri",
                    "Rain",
                    "Raphael Catarari",
                    "Redbone McCray",
                    "Rico Loco",
                    "Rodrigo",
                    "Ryszard",
                    "Schuyler",
                    "Servius Marius Pustula",
                    "Sha-Ennu",
                    "Smash",
                    "Tears, The Dark Pierrot",
                    "Terrifisto",
                    "Ulrike Rothbart",
                    "Urraca",
                    "Uta Kovacs",
                    "Xendil Charmer",
                    "Ysador the Foul",
                ],
            );
        },
        seeds: 310,
        ..BASE
    };
    /// Round 32 (slice 16ar): Legacies of Blood's combat cards, equipment,
    /// allies, retainers, modifiers and reactions — Ohoyo's stand-in (her
    /// rider first at seed 25), Winged Second, Free Fight and Brother's
    /// Blood in Kiev's circle, Rigor Mortis, Vitae Block, Summon Spirit
    /// Beast, Ashes to Ashes, Death of the Drum, Manstopper Rounds on the
    /// dealt .44 Magnums, Massassi's Honor among seat 1's Osebo (seed 26)
    /// (Consume the Dead first at seed 160). Bind the Night-Walker, Glare of
    /// Lies, High Aye, High Orun and Terra Incognita are dealt but not
    /// played in 1,200 seeds (a locked Kerrie bearer under a directed action
    /// by a vampire without Auspex, a vampire with Auspex and Obeah, a
    /// Laibon with three Aye or Orun, a seat with no ready non-Laibon
    /// vampire: every seat holds its titled ones); Unseen Hibernation first
    /// at seed 901.
    random_games_with_twda_round_32a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Armor of Caine's Fury",
            "Ashes to Ashes",
            "Basilisk's Touch",
            "Brother's Blood",
            "Burning Touch",
            "Chameleon's Colors",
            "Circle",
            "Collapse the Arches",
            "Crawling Chamber",
            "Creeping Infection",
            "Darkling Trickery",
            "Death of My Conscience, The",
            "Death of the Drum",
            "Devil-Channel: Back",
            "Devil-Channel: Hands",
            "Dust to Dust",
            "Flow Within the Mountain",
            "Fractured Armament",
            "Free Fight",
            "Heaven's Gate",
            "Infection",
            "Invoking the Beast",
            "Manstopper Rounds",
            "Projectile",
            "Rigor Mortis",
            "Riposte",
            "Roll",
            "Strength of the Bear",
            "Summon Spirit Beast",
            "Swiftness of the Stag",
            "Swoop",
            "Toreador's Bane",
            "Tracker's Mark",
            "Vitae Block",
            "Whistling Up the Beast",
            "Withering",
            "Ananasi Vampirephile",
            "Asanbonsam Ghoul",
            "Bima",
            "Duma Rafiki",
            "Elephant Guardian",
            "Ghoul Messenger",
            "High Top",
            "Informant",
            "Kduva's Mask",
            "Kerrie",
            "Ohoyo Hopoksia (Bastet)",
            "Poker",
            "Redcap Wilder",
            "Reliquary: Akunanse Remains",
            "Reliquary: Biague",
            "Shaman",
            "Spike-Thrower",
            "Stone Dog",
            "Swarm",
            "Bind the Night-Walker",
            "Conscripted Statue",
            "Consume the Dead",
            "Devil-Channel: Throat",
            "Excellent Thirst",
            "Gift of Bellona",
            "Glare of Lies",
            "Grandest Trick, The",
            "Guruhi Are the Land, The",
            "High Aye",
            "High Orun",
            "Internal Recursion",
            "Massassi's Honor",
            "Missing Voice, The",
            "Neutral Guard",
            "Peacemaker",
            "Phantom Speaker",
            "Predator's Mastery",
            "Recurring Contemplation",
            "Siren's Lure",
            "Skin of the Chameleon",
            "Squirrel Balance",
            "Strange Day",
            "Terra Incognita",
            "Transfusion",
            "Uncontrolled Impulse",
            "Unseen Hibernation",
            "Winged Second",
        ],
        covers: &[
            "play:Ananasi Vampirephile",
            "play:Armor of Caine's Fury",
            "play:Asanbonsam Ghoul",
            "play:Ashes to Ashes",
            "play:Basilisk's Touch",
            "play:Bima",
            "play:Brother's Blood",
            "play:Burning Touch",
            "play:Chameleon's Colors",
            "play:Circle",
            "play:Collapse the Arches",
            "play:Conscripted Statue",
            "play:Consume the Dead",
            "play:Crawling Chamber",
            "play:Creeping Infection",
            "play:Darkling Trickery",
            "play:Death of My Conscience, The",
            "play:Death of the Drum",
            "play:Devil-Channel: Back",
            "play:Devil-Channel: Hands",
            "play:Devil-Channel: Throat",
            "play:Duma Rafiki",
            "play:Dust to Dust",
            "play:Elephant Guardian",
            "play:Excellent Thirst",
            "play:Flow Within the Mountain",
            "play:Fractured Armament",
            "play:Free Fight",
            "play:Ghoul Messenger",
            "play:Gift of Bellona",
            "play:Grandest Trick, The",
            "play:Guruhi Are the Land, The",
            "play:Heaven's Gate",
            "play:High Top",
            "play:Infection",
            "play:Informant",
            "play:Internal Recursion",
            "play:Invoking the Beast",
            "play:Kduva's Mask",
            "play:Kerrie",
            "play:Manstopper Rounds",
            "play:Massassi's Honor",
            "play:Missing Voice, The",
            "play:Neutral Guard",
            "play:Ohoyo Hopoksia (Bastet)",
            "play:Peacemaker",
            "play:Phantom Speaker",
            "play:Poker",
            "play:Predator's Mastery",
            "play:Projectile",
            "play:Recurring Contemplation",
            "play:Redcap Wilder",
            "play:Reliquary: Akunanse Remains",
            "play:Reliquary: Biague",
            "play:Rigor Mortis",
            "play:Riposte",
            "play:Roll",
            "play:Shaman",
            "play:Siren's Lure",
            "play:Skin of the Chameleon",
            "play:Spike-Thrower",
            "play:Squirrel Balance",
            "play:Stone Dog",
            "play:Strange Day",
            "play:Strength of the Bear",
            "play:Summon Spirit Beast",
            "play:Swarm",
            "play:Swiftness of the Stag",
            "play:Swoop",
            "play:Toreador's Bane",
            "play:Tracker's Mark",
            "play:Transfusion",
            "play:Uncontrolled Impulse",
            "play:Vitae Block",
            "play:Whistling Up the Beast",
            "play:Winged Second",
            "play:Withering",
            "ability:Aimee Laroux",
            "ability:Ananasi Vampirephile",
            "ability:Brother's Blood",
            "ability:Creeping Infection",
            "ability:Falhu Shibaba",
            "ability:Ganhuru",
            "ability:Ghoul Messenger",
            "ability:High Top",
            "ability:Kerrie",
            "ability:Kikiyaon, The",
            "ability:Ohoyo Hopoksia (Bastet)",
            "ability:Poker",
            "ability:Prejudice",
            "ability:Reliquary: Biague",
            "ability:Shaman",
            "ability:Stone Dog",
            "ability:Tracker's Mark",
            "ability:Yavu Matebo",
            "rider:High Top",
            "rider:Informant",
            "rider:Ohoyo Hopoksia (Bastet)",
            "rider:Reliquary: Akunanse Remains",
            "rider:Swarm",
            "rider:Withering",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Agru Kabera",
                    "Aimee Laroux",
                    "Aiyana, The Wolfcatcher",
                    "Amavi",
                    "Antoinette Dubois",
                    "Aren, Priest of Eshu",
                    "Ayo Igoli",
                    "Bupe Kuila",
                    "Dela Eden",
                    "Demdemeh",
                    "Dolie",
                    "Eze, The Demon Prince",
                    "Falhu Shibaba",
                    "Ganhuru",
                    "Gentha Shale",
                    "Gualtiero Ghiberti",
                    "Hasani",
                    "Honorine Ateba",
                    "Iniko, The Black Lion",
                    "Jack Dawson",
                    "Jubal",
                    "Kamau Jafari",
                    "Kenyatta",
                    "Kikiyaon, The",
                    "Lumumba",
                    "Prejudice",
                    "Yavu Matebo",
                ],
            );
            // Two Kiev Blood Brothers on seats 0 and 2 (Free Fight's circle),
            // three Osebo on seat 1 (Massassi's Honor's second Osebo).
            for (s, name) in [
                (0, "Danylo"),
                (0, "Gavrylo"),
                (2, "Kyrylo"),
                (2, "Pavlo"),
                (1, "Ismitta"),
                (1, "Kamaria"),
                (1, "Misrak"),
            ] {
                let card = find_card(name);
                if absent(e, card) {
                    e.add_minion(SeatId(s), card, 4, false);
                }
            }
            // The base cards: an advanced one comes first in CRYPT.
            let base = ["Batsheva", "Jibade el-Bahrawi", "Kamiri wa Itherero"];
            per_seat(e, |c| !c.adv && base.contains(&c.name), 4);
            per_seat(e, |c| c.clan == "Gargoyle", 4);
            per_seat(e, |c| c.clan == "Kiasyd", 4);
            per_seat(e, |c| c.clan == "Samedi", 4);
            // A gun per seat: Manstopper Rounds' ammo.
            let magnum = zvtes::state::find_library(".44 Magnum");
            for s in 0..4u8 {
                let first = e.state.minions.iter().position(|m| m.in_play && m.owner == SeatId(s));
                if let Some(m) = first {
                    e.state.cards.push(zvtes::state::CardInPlay::new(
                        magnum,
                        SeatId(s),
                        Some(zvtes::ids::MinionId(m as u32)),
                        0,
                    ));
                }
            }
        },
        seeds: 350,
        ..BASE
    };
    /// Round 32 (slice 16ar): Legacies of Blood's masters, political
    /// actions, actions and Laibon clan cards — the Kholos, King's Favor,
    /// Echo of Harmonies, Political Flux, The Secret Must Be Kept, Static
    /// Virtue, Choir and Hanging Fermata, Spirit Marionette, Persistent
    /// Echo, Founders of the Ebony Kingdom and The Path of Tears on the
    /// uncontrolled Laibon and Salubri, Resurrection (seed 137) on the
    /// round's allies and retainers (Igoli's Loyalty first at seed 154).
    random_games_with_twda_round_32b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Ancestor Spirit",
            "Bastille Opera House",
            "Battle Frenzy",
            "Conductor",
            "Dirty Contract",
            "Feral Spirit",
            "Glutton",
            "Hanging Fermata",
            "Jungle Hunting Ground",
            "Lazarene Inquisitor",
            "New in Town",
            "Palace Hunting Ground",
            "Paris Opera House",
            "Path of Tears, The",
            "Port Hunting Ground",
            "Powerbase: Tshwane",
            "Regenerative Blood",
            "Secret Passage",
            "Slaughterhouse, The",
            "Static Virtue",
            "Vox Domini",
            "Eldest Command Undeath, The",
            "Overseer",
            "Political Flux",
            "Secret Must Be Kept, The",
            "Asanbonsam Ghoul",
            "Informant",
            "Ghoul Messenger",
            "Swarm",
            "Ahrimane Protectorate",
            "Armor of Terra",
            "Art's Traumatic Essence",
            "Belonging Grants Protection",
            "Blessed Audience",
            "Choir",
            "Cleansing Ritual",
            "Clio's Kiss",
            "Clotho's Gift",
            "Concert Tour",
            "Earth-Feeder",
            "Emergency Rations",
            "Enforcer",
            "Fire on the Mountain",
            "Founders of the Ebony Kingdom",
            "Frozen Object",
            "Ghost-Eater",
            "Healing Touch",
            "Hourglass of the Mind",
            "Kiss of Lachesis",
            "Legend of the Leopard",
            "Masai Blood Milk",
            "Muricia's Call",
            "No Secrets From the Magaji",
            "Panacea",
            "Pandora's Whisper",
            "Persistent Echo",
            "Psychic Projection",
            "Putrescent Servitude",
            "Rayzeel's Song",
            "Reindoctrination",
            "Resurrection",
            "Riddle Phantastique",
            "Sense Vitality",
            "Shadow of Taint",
            "Sires Command, Childer Inherit",
            "Spirit Marionette",
            "Steal the Mind",
            "Travelers Obey the Tenets",
            "Unburdening the Bestial Soul",
            "Vulture's Buffet",
            "Wildebeest, The",
            "Wise Spider",
            "Akunanse Kholo",
            "Guruhi Kholo",
            "Ishtarri Kholo",
            "Echo of Harmonies",
            "Hall of Hades' Court",
            "Igoli's Loyalty",
            "King's Favor",
            "Madrigal",
            "Wanderer's Counsel",
            "Those Who Endure Judge",
        ],
        covers: &[
            "play:Ahrimane Protectorate",
            "play:Akunanse Kholo",
            "play:Ancestor Spirit",
            "play:Armor of Terra",
            "play:Art's Traumatic Essence",
            "play:Asanbonsam Ghoul",
            "play:Bastille Opera House",
            "play:Battle Frenzy",
            "play:Belonging Grants Protection",
            "play:Blessed Audience",
            "play:Choir",
            "play:Cleansing Ritual",
            "play:Clio's Kiss",
            "play:Clotho's Gift",
            "play:Concert Tour",
            "play:Conductor",
            "play:Dirty Contract",
            "play:Earth-Feeder",
            "play:Echo of Harmonies",
            "play:Eldest Command Undeath, The",
            "play:Emergency Rations",
            "play:Enforcer",
            "play:Feral Spirit",
            "play:Fire on the Mountain",
            "play:Founders of the Ebony Kingdom",
            "play:Frozen Object",
            "play:Ghost-Eater",
            "play:Ghoul Messenger",
            "play:Glutton",
            "play:Guruhi Kholo",
            "play:Hall of Hades' Court",
            "play:Hanging Fermata",
            "play:Healing Touch",
            "play:Hourglass of the Mind",
            "play:Igoli's Loyalty",
            "play:Informant",
            "play:Ishtarri Kholo",
            "play:Jungle Hunting Ground",
            "play:King's Favor",
            "play:Kiss of Lachesis",
            "play:Lazarene Inquisitor",
            "play:Legend of the Leopard",
            "play:Madrigal",
            "play:Masai Blood Milk",
            "play:Muricia's Call",
            "play:New in Town",
            "play:No Secrets From the Magaji",
            "play:Overseer",
            "play:Palace Hunting Ground",
            "play:Panacea",
            "play:Pandora's Whisper",
            "play:Paris Opera House",
            "play:Path of Tears, The",
            "play:Persistent Echo",
            "play:Political Flux",
            "play:Port Hunting Ground",
            "play:Powerbase: Tshwane",
            "play:Psychic Projection",
            "play:Putrescent Servitude",
            "play:Rayzeel's Song",
            "play:Regenerative Blood",
            "play:Reindoctrination",
            "play:Resurrection",
            "play:Riddle Phantastique",
            "play:Secret Must Be Kept, The",
            "play:Secret Passage",
            "play:Sense Vitality",
            "play:Shadow of Taint",
            "play:Sires Command, Childer Inherit",
            "play:Slaughterhouse, The",
            "play:Spirit Marionette",
            "play:Static Virtue",
            "play:Steal the Mind",
            "play:Swarm",
            "play:Those Who Endure Judge",
            "play:Travelers Obey the Tenets",
            "play:Unburdening the Bestial Soul",
            "play:Vox Domini",
            "play:Vulture's Buffet",
            "play:Wanderer's Counsel",
            "play:Wildebeest, The",
            "play:Wise Spider",
            "ability:Art's Traumatic Essence",
            "ability:Bastille Opera House",
            "ability:Clotho's Gift",
            "ability:Dirty Contract",
            "ability:Frozen Object",
            "ability:Ghoul Messenger",
            "ability:Glutton",
            "ability:Hourglass of the Mind",
            "ability:Ibn Khaldun, Scholar",
            "ability:Jungle Hunting Ground",
            "ability:Lazarene Inquisitor",
            "ability:Masai Blood Milk",
            "ability:Nangila Were",
            "ability:New in Town",
            "ability:Palace Hunting Ground",
            "ability:Paris Opera House",
            "ability:Path of Tears, The",
            "ability:Port Hunting Ground",
            "ability:Powerbase: Tshwane",
            "ability:Prejudice",
            "ability:Sayshila",
            "ability:Secret Passage",
            "ability:Slaughterhouse, The",
            "ability:Steal the Mind",
            "ability:Travelers Obey the Tenets",
            "ability:Uchenna",
            "ability:Ugadja",
            "ability:Wildebeest, The",
            "ability:Yavu Matebo",
            "ability:Zhenga",
            "ability:Zygodat",
            // (ability:King's Favor first at seed 171, ability:Emergency
            // Rations offered at seed 38 but not taken in 600 seeds:
            // scripted in the round's tests.)
            "rider:Choir",
            "rider:Concert Tour",
            "rider:Informant",
            "rider:Masai Blood Milk",
            "rider:Powerbase: Tshwane",
            "rider:Psychic Projection",
            "rider:Swarm",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Maria Stone",
                    "Maskini",
                    "Matata",
                    "Meno Ngari",
                    "Misrak",
                    "Mr. Noir",
                    "Muricia",
                    "Nangila Were",
                    "Nkule Galadima",
                    "Olugbenga",
                    "Otieno",
                    "Panya, The Wicked",
                    "Phagian",
                    "Prejudice",
                    "Rosemarie",
                    "Sanjo",
                    "Sayshila",
                    "Sennadurek",
                    "Shasa Abu Badr",
                    "Sobayifa",
                    "Tsunda",
                    "Ubende",
                    "Uchenna",
                    "Ugadja",
                    "Urenna Bunu",
                    "Wamukota",
                    "Yavu Matebo",
                    "Yseult",
                    "Zhara",
                    "Zhenga",
                    "Zygodat",
                    "Al-Muntaquim, The Avenger",
                    "Ibn Khaldun, Scholar",
                    "Dela Eden",
                ],
            );
            per_seat(e, |c| c.clan == "Gargoyle", 4);
            per_seat(e, |c| c.clan == "Kiasyd", 4);
            per_seat(e, |c| c.clan == "Samedi", 4);
            per_seat(e, |c| c.clan == "Gangrel", 4);
            // Uncontrolled: a younger Laibon (Founders of the Ebony
            // Kingdom, Belonging Grants Protection) and a Salubri one
            // transfer from play (The Path of Tears).
            let salubri: Vec<u16> = CRYPT
                .iter()
                .enumerate()
                .filter(|(i, c)| c.clan == "Salubri" && !c.adv && absent(e, *i as u16))
                .map(|(i, _)| i as u16)
                .take(4)
                .collect();
            let laibon = ["Dolie", "Hasani", "Kenyatta", "Lumumba"];
            for (s, (name, card)) in laibon.iter().zip(salubri).enumerate() {
                for (card, counters) in [
                    (find_card(name), 0),
                    (card, CRYPT[card as usize].capacity - 1),
                ] {
                    e.state.seats[s].uncontrolled.push(zvtes::state::UncontrolledSlot {
                        card,
                        copy: Default::default(),
                        counters,
                        banished: None,
                    });
                }
            }
            // Resurrection needs an Obeah vampire after a minion burned.
            for seat in e.state.seats.iter_mut().take(2) {
                seat.hand.take(0);
                seat.hand.push(zvtes::state::find_library("Resurrection"));
            }
        },
        seeds: 340,
        ..BASE
    };
    /// Round 33 (Kindred Most Wanted, Tenth Anniversary): the combat cards,
    /// the allies, retainers and equipment, the modifiers and reactions, on
    /// the round's defined vampires A to L and a Baali, Gangrel antitribu,
    /// Ministry, Nosferatu antitribu, Banu Haqim and Giovanni per seat
    /// (Purification first at seed 64). Immense Size, Tranquility,
    /// Harzomatuili and Permanency are dealt but not played in 100 seeds (a
    /// grapple-carrying opponent, a frenzy card, a cardinal or regent, a
    /// Chimerstry modifier first): the round's tests script them.
    random_games_with_twda_round_33a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Backflip",
            "Dead Hand",
            "Fear of the Void Below",
            "Gleam of Red Eyes",
            "Grasp of the Python",
            "Ignore the Searing Flames",
            "Immense Size",
            "Leathery Hide",
            "Mercy for Seth",
            "Rapid Thought",
            "Shared Strength",
            "Silence of Death",
            "Skin of the Adder",
            "Tranquility",
            "Vanish from the Mind's Eye",
            "Bloodstone",
            "Caiaphas Smith",
            "D'habi Revenant",
            "Deviki Prasanta",
            "Ghoul Escort",
            "Harzomatuili",
            "Hellhound",
            "Incriminating Videotape",
            "Orb of Ulain",
            "Polaris Coach",
            "Powder of Rigidity",
            "Samuel Haight",
            "Spiritual Protector",
            "Submachine Gun",
            "Textbook Damnation, The",
            "Writ of Acceptance",
            "Bloodstorm of Chorazin",
            "Dirty Little Secrets",
            "Dr. Marisa Fletcher, CDC",
            "Esteem",
            "Follow the Alpha",
            "Legacy of Power",
            "Nightshades",
            "Permanency",
            "Psychomachia",
            "Purification",
            "Rebirth",
            "Sins of the Cauchemar",
            "Tainted Vitae",
            "Undying Thirst",
            "Veiled Sight",
            "Weigh the Heart",
        ],
        covers: &[
            "play:Backflip",
            "play:Bloodstone",
            "play:Bloodstorm of Chorazin",
            "play:Caiaphas Smith",
            "play:D'habi Revenant",
            "play:Dead Hand",
            "play:Deviki Prasanta",
            "play:Dirty Little Secrets",
            "play:Dr. Marisa Fletcher, CDC",
            "play:Esteem",
            "play:Fear of the Void Below",
            "play:Follow the Alpha",
            "play:Ghoul Escort",
            "play:Gleam of Red Eyes",
            "play:Grasp of the Python",
            "play:Hellhound",
            "play:Ignore the Searing Flames",
            "play:Incriminating Videotape",
            "play:Leathery Hide",
            "play:Legacy of Power",
            "play:Mercy for Seth",
            "play:Nightshades",
            "play:Orb of Ulain",
            "play:Polaris Coach",
            "play:Powder of Rigidity",
            "play:Psychomachia",
            "play:Purification",
            "play:Rapid Thought",
            "play:Rebirth",
            "play:Samuel Haight",
            "play:Shared Strength",
            "play:Silence of Death",
            "play:Sins of the Cauchemar",
            "play:Skin of the Adder",
            "play:Spiritual Protector",
            "play:Submachine Gun",
            "play:Tainted Vitae",
            "play:Textbook Damnation, The",
            "play:Undying Thirst",
            "play:Vanish from the Mind's Eye",
            "play:Veiled Sight",
            "play:Weigh the Heart",
            "play:Writ of Acceptance",
            "ability:Alexis Sorokin",
            "ability:Amaravati",
            "ability:Ambrogino Giovanni",
            "ability:Andreas, The Bard of Crete",
            "ability:Benedict Giovanni, Agent",
            "ability:Cagliostro, The Grand Copht",
            "ability:Caiaphas Smith",
            "ability:Callirus",
            "ability:Carmine Giovanni",
            "ability:Count Germaine",
            "ability:Crusher",
            "ability:Deviki Prasanta",
            "ability:Don Cruez, The Idealist",
            "ability:Dr. Jest",
            "ability:Ebanezer Roush",
            "ability:Gilbert Duane",
            "ability:Gunther, Beast Lord",
            "ability:Janey Pickman",
            "ability:Janni",
            "ability:Jazz Wentworth",
            "ability:Lazarus",
            "ability:Mercy for Seth",
            "ability:Powder of Rigidity",
            "ability:Samuel Haight",
            "ability:Sins of the Cauchemar",
            "ability:Submachine Gun",
            "rider:Caiaphas Smith",
            "rider:Dr. Marisa Fletcher, CDC",
            "rider:Hellhound",
            "rider:Mercy for Seth",
            "rider:Polaris Coach",
            "rider:Samuel Haight",
            "rider:Textbook Damnation, The",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Adrianne",
                    "Alexis Sorokin",
                    "Allonzo Montoya",
                    "Amaravati",
                    "Ambrogino Giovanni",
                    "Andreas, The Bard of Crete",
                    "Angus the Unruled",
                    "Ankh-sen-Sutekh",
                    "Astrid Thomas",
                    "Azaneal",
                    "Basilia",
                    "Basir",
                    "Benedict Giovanni, Agent",
                    "Bianca",
                    "Black Cat",
                    "Cagliostro, The Grand Copht",
                    "Callirus",
                    "Carmine Giovanni",
                    "Cassandra, Magus Prime",
                    "Count Germaine",
                    "Crusher",
                    "Dancin' Dana",
                    "Democritus",
                    "Don Cruez, The Idealist",
                    "Doyle Fincher",
                    "Dr. Jest",
                    "Dylan",
                    "Ebanezer Roush",
                    "Elihu",
                    "Eliott Sinclair, Virtuoso Thespian",
                    "Ethan Locke",
                    "Gilbert Duane",
                    "Gillian Krader",
                    "Grendel the Worm-Eaten",
                    "Gunther, Beast Lord",
                    "Hasina Kesi",
                    "Heather Florent, The Opportunist",
                    "Helena Casimir",
                    "Igo the Hungry",
                    "Janey Pickman",
                    "Janni",
                    "Jayne Jonestown",
                    "Jazz Wentworth",
                    "Justine, Elder of Dallas",
                    "Kemintiri",
                    "Lazarus",
                    "Lena Rowe",
                ],
            );
            per_seat(e, |c| c.clan == "Baali", 4);
            per_seat(e, |c| c.clan == "Gangrel antitribu", 4);
            per_seat(e, |c| c.clan == "Ministry", 4);
            per_seat(e, |c| c.clan == "Nosferatu antitribu", 4);
            per_seat(e, |c| c.clan == "Banu Haqim", 4);
            per_seat(e, |c| c.clan == "Giovanni", 4);
            // Carmine Giovanni's +1 stealth ability requires an acting ally.
            for s in 0..e.state.seats.len() {
                e.add_ally(SeatId(s as u8), zvtes::state::find_library("Ghoul Escort"));
            }
        },
        seeds: 120,
        ..BASE
    };
    /// Round 33 (Kindred Most Wanted, Tenth Anniversary): the actions, the
    /// masters and Trophies, the political actions, on the round's defined
    /// vampires L to Z and a Ravnos, Gangrel, Gangrel antitribu, Giovanni
    /// and Baali per seat (Trophy: Clan Respect's rider first at seed 69;
    /// Trophy: Retainers' ability and rider at 80 and 94, left out).
    /// Consecration Rites, Inquisition, Soul Decoration, Bay and Howl, Not to
    /// Be and Might of the Camarilla are dealt but not played in 100 seeds
    /// (a prelate, a bishop to choose, superior Obfuscate and Vicissitude, an
    /// uncontrolled Gangrel antitribu, an event, a justicar): the round's
    /// tests script them.
    random_games_with_twda_round_33b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Anarch Secession",
            "Blood Bond",
            "Bujo",
            "Concordance",
            "Consecration Rites",
            "Consignment to Duat",
            "Covenant of Blood",
            "Distant Friend",
            "Fire Dance",
            "Heart of Darkness",
            "Inquisition",
            "Lifeless Tongues",
            "Mind of a Killer",
            "Name Forgotten, The",
            "Priority Shift",
            "Rastacourere",
            "Red List",
            "Revelation of the Sire",
            "Ritual Challenge",
            "Shared Nightmare",
            "Shepherd's Innocence",
            "Soul Decoration",
            "Tumnimos",
            "Undue Influence",
            "Bay and Howl",
            "Betrayer",
            "Campground Hunting Ground",
            "City Gangrel Connections",
            "Deal with the Devil",
            "Glass Walker Pact",
            "Insurance Scam",
            "Kingston Penitentiary, Ontario",
            "Not to Be",
            "Ruins of Charizel",
            "Threestar Cab Company",
            "Treatment, The",
            "Trophy: Clan Respect",
            "Trophy: Diablerie",
            "Trophy: Discipline",
            "Trophy: Domain",
            "Trophy: Hunting Ground",
            "Trophy: Progeny",
            "Trophy: Retainers",
            "Trophy: Safe Passage",
            "Trophy: Wealth",
            "Warning Sirens",
            "Final Nights, The",
            "Gangrel Justicar",
            "Giovanni Acceptance",
            "Invitation Accepted",
            "Might of the Camarilla",
            "Peace of Khetamon, The",
            "Praxis Seizure: Barcelona",
            "Praxis Seizure: Rome",
            "Ravnos Acceptance",
            "Revocation of Tyre",
            "Sabbat Threat",
            "Sacrifice",
            "Trumped-Up Charges",
        ],
        covers: &[
            "play:Anarch Secession",
            "play:Betrayer",
            "play:Blood Bond",
            "play:Bujo",
            "play:Campground Hunting Ground",
            "play:City Gangrel Connections",
            "play:Concordance",
            "play:Consignment to Duat",
            "play:Covenant of Blood",
            "play:Deal with the Devil",
            "play:Distant Friend",
            "play:Final Nights, The",
            "play:Fire Dance",
            "play:Gangrel Justicar",
            "play:Giovanni Acceptance",
            "play:Glass Walker Pact",
            "play:Heart of Darkness",
            "play:Insurance Scam",
            "play:Invitation Accepted",
            "play:Kingston Penitentiary, Ontario",
            "play:Lifeless Tongues",
            "play:Mind of a Killer",
            "play:Name Forgotten, The",
            "play:Peace of Khetamon, The",
            "play:Praxis Seizure: Barcelona",
            "play:Praxis Seizure: Rome",
            "play:Priority Shift",
            "play:Rastacourere",
            "play:Ravnos Acceptance",
            "play:Red List",
            "play:Revelation of the Sire",
            "play:Revocation of Tyre",
            "play:Ritual Challenge",
            "play:Ruins of Charizel",
            "play:Sabbat Threat",
            "play:Sacrifice",
            "play:Shared Nightmare",
            "play:Shepherd's Innocence",
            "play:Threestar Cab Company",
            "play:Treatment, The",
            "play:Trophy: Clan Respect",
            "play:Trophy: Diablerie",
            "play:Trophy: Discipline",
            "play:Trophy: Domain",
            "play:Trophy: Hunting Ground",
            "play:Trophy: Progeny",
            "play:Trophy: Retainers",
            "play:Trophy: Safe Passage",
            "play:Trophy: Wealth",
            "play:Trumped-Up Charges",
            "play:Tumnimos",
            "play:Undue Influence",
            "play:Warning Sirens",
            "ability:Campground Hunting Ground",
            "ability:City Gangrel Connections",
            "ability:Concordance",
            "ability:Covenant of Blood",
            "ability:Distant Friend",
            "ability:Glass Walker Pact",
            "ability:Heart of Darkness",
            "ability:Insurance Scam",
            "ability:Kingston Penitentiary, Ontario",
            "ability:Lifeless Tongues",
            "ability:Louhi",
            "ability:Mariel, Lady Thunder",
            "ability:Marty Lechtansi",
            "ability:Masika",
            "ability:Michael diCarlo",
            "ability:Pariah",
            "ability:Paul Forrest, False Prophet",
            "ability:Petru Sipos",
            "ability:Rabbat, The Sewer Goddess",
            "ability:Rafaele Giovanni",
            "ability:Roxanne, Rectrix of the 13th Floor",
            "ability:Ruins of Charizel",
            "ability:Sabbat Threat",
            "ability:Sabine Lafitte",
            "ability:Sonja Blue",
            "ability:Tariq, The Silent",
            "ability:Tereza Rostas",
            "ability:Threestar Cab Company",
            "ability:Tiberius, The Scandalmonger",
            "ability:Trophy: Domain",
            "ability:Trumped-Up Charges",
            "ability:Tusk, The Talebearer",
            "ability:Wynn",
            "rider:Betrayer",
            "rider:Consignment to Duat",
            "rider:Mind of a Killer",
            "rider:Sabbat Threat",
            "rider:Trophy: Clan Respect",
            "rider:Trophy: Diablerie",
            "rider:Trophy: Domain",
            "rider:Trophy: Hunting Ground",
            "rider:Trophy: Progeny",
            "rider:Trophy: Safe Passage",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Leon",
                    "Lorrie Dunsirn",
                    "Louhi",
                    "Luccia Paciola",
                    "Lucian",
                    "Lucretia, Cess Queen",
                    "Lydia Van Cuelen",
                    "Magdelena Schaefer",
                    "Maria Stone",
                    "Mariel, Lady Thunder",
                    "Marty Lechtansi",
                    "Masika",
                    "Mata Hari",
                    "Maureen, Dark Priestess",
                    "Melissa Barton",
                    "Merrill Molitor",
                    "Michael diCarlo",
                    "Miranda Sanova",
                    "Mitru the Hunter",
                    "Natasha Volfchek",
                    "Neferu",
                    "Nik",
                    "Pariah",
                    "Patrizia Giovanni, Collector of Secrets",
                    "Paul Forrest, False Prophet",
                    "Petaniqua",
                    "Petru Sipos",
                    "Phillipe Rigaud",
                    "Quinton McDonnell",
                    "Rabbat, The Sewer Goddess",
                    "Rafaele Giovanni",
                    "Rake",
                    "Ransam, The Old Man",
                    "Rex, The Necronomist",
                    "Roxanne, Rectrix of the 13th Floor",
                    "Sabine Lafitte",
                    "Sebastian Marley",
                    "Sonja Blue",
                    "Sylvester Simms",
                    "Tariq, The Silent",
                    "Tatiana Stepanova, Alastor",
                    "Tereza Rostas",
                    "Tiberius, The Scandalmonger",
                    "Tura Vaughn",
                    "Tusk, The Talebearer",
                    "Ulugh Beg, The Watcher",
                    "Uriah Winter",
                    "Valerius Maior, Hell's Fool",
                    "Vardar Vardarian",
                    "Wynn",
                    "Zack North",
                ],
            );
            per_seat(e, |c| c.clan == "Ravnos", 4);
            per_seat(e, |c| c.clan == "Gangrel", 4);
            per_seat(e, |c| c.clan == "Gangrel antitribu", 4);
            per_seat(e, |c| c.clan == "Giovanni", 4);
            per_seat(e, |c| c.clan == "Baali", 4);
        },
        seeds: 300,
        ..BASE
    };
    /// Round 34 (Black Hand, Camarilla Edition): the combat cards, the
    /// allies, retainers and equipment, the modifiers and reactions outside
    /// referendums, on the round's vampires A to K and a Black Hand and a
    /// Seraph per seat.
    random_games_with_twda_round_34a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Blood to Water",
            "Cauldron of Blood",
            "Eldritch Glimmer",
            "Fists of Death",
            "Glaser Rounds",
            "Lessons in the Steel",
            "Mask Empathy",
            "Masque of Judas",
            "Personal Scourge",
            "Ritual of the Bitter Rose",
            "Shattering Blow",
            "Shotgun Ritual",
            "Song in the Dark",
            "Abyssal Hunter",
            "Chalice of Kinship",
            "Corpse Balloon",
            "Gas-Powered Chainsaw",
            "Grenade",
            "Hawg",
            "Inscription",
            "Knights, The",
            "Marijava Thuggee",
            "Meat Cleaver",
            "Resplendent Protector",
            "Slashers, The",
            "Vial of Elder Vitae",
            "Art of Memory, The",
            "Babble",
            "Circumspect Revelation",
            "Council of Seraphim",
            "Ministry",
            "Random Patterns",
            "Scrying of Secrets",
            "Watch Commander",
            "Illegal Search and Seizure",
            "Mesmerize",
            // Partners: a gun for Glaser Rounds, a weapon Illegal Search and
            // Seizure burns.
            ".44 Magnum",
            "Flamethrower",
        ],
        covers: &[
            "play:Abyssal Hunter",
            "play:Art of Memory, The",
            "play:Babble",
            "play:Blood to Water",
            "play:Cauldron of Blood",
            "play:Chalice of Kinship",
            "play:Circumspect Revelation",
            "play:Corpse Balloon",
            "play:Council of Seraphim",
            "play:Eldritch Glimmer",
            "play:Fists of Death",
            "play:Gas-Powered Chainsaw",
            "play:Glaser Rounds",
            "play:Grenade",
            "play:Hawg",
            "play:Illegal Search and Seizure",
            "play:Inscription",
            "play:Knights, The",
            "play:Lessons in the Steel",
            "play:Marijava Thuggee",
            "play:Mask Empathy",
            "play:Masque of Judas",
            "play:Meat Cleaver",
            "play:Mesmerize",
            "play:Ministry",
            "play:Personal Scourge",
            "play:Random Patterns",
            "play:Resplendent Protector",
            "play:Ritual of the Bitter Rose",
            "play:Scrying of Secrets",
            "play:Shattering Blow",
            "play:Shotgun Ritual",
            "play:Slashers, The",
            "play:Song in the Dark",
            "play:Vial of Elder Vitae",
            "play:Watch Commander",
            "ability:Abyssal Hunter",
            "ability:Akram",
            "ability:Anatole, Prophet of Gehenna",
            "ability:Bindusara, Historian of the Kindred",
            "ability:Cailean",
            "ability:Donatien",
            "ability:Dónal O'Connor",
            "ability:Etrius",
            "ability:Gas-Powered Chainsaw",
            "ability:Goratrix",
            "ability:Grenade",
            "ability:Greta Kircher",
            "ability:Hannibal",
            "ability:Harrod",
            "ability:Henry Taylor",
            "ability:Ignazio Giovanni",
            "ability:Imogen",
            "ability:Jalan-Aajav",
            "ability:Kazimir Savostin",
            "ability:Kendrick",
            "ability:Marijava Thuggee",
            "ability:Meat Cleaver",
            "ability:Resplendent Protector",
            "ability:Slashers, The",
            "ability:Vial of Elder Vitae",
            "rider:Abyssal Hunter",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Akram",
                    "Amadeo",
                    "Ana Rita Montaña",
                    "Anatole, Prophet of Gehenna",
                    "Aristotle de Laurent",
                    "Artemis",
                    "Bindusara, Historian of the Kindred",
                    "Boy Toy",
                    "Brachah",
                    "Brooke",
                    "Bryan Van Duesen",
                    "Cailean",
                    "Calebos",
                    "Charice Fontaigne",
                    "Christanius Lionel, The Mad Chronicler",
                    "Colonel, The",
                    "Constanza Vinti",
                    "Daliyah",
                    "Damaskenos, Herald of Leandro",
                    "Dani",
                    "Doctor Streck",
                    "Dominique",
                    "Donatien",
                    "Dónal O'Connor",
                    "Elisabetta Romano",
                    "Etrius",
                    "Ezekiel, Lord of Montreal",
                    "Greger Anderssen",
                    "Greta Kircher",
                    "Gwendolyn",
                    "Harrod",
                    "Heinrick Schlempt",
                    "Henri Lavenant",
                    "Henry Taylor",
                    "Ian Forestal",
                    "Ian Wallingford",
                    "Ignazio Giovanni",
                    "Imogen",
                    "Ingram Frizer",
                    "Itzahk Levine",
                    "Jalan-Aajav",
                    "Josef",
                    "Judah",
                    "Kazimir Savostin",
                    "Kendrick",
                    "Kij Dansky",
                    "Klaus van der Veken",
                    "Kurt Strauss",
                ],
            );
            per_seat(
                e,
                |c| c.adv && ["Goratrix"].contains(&c.name),
                4,
            );
            per_seat(
                e,
                |c| !c.adv && ["Hannibal", "Jan Pieterzoon", "Javier Montoya"].contains(&c.name),
                4,
            );
            per_seat(e, |c| c.black_hand, 4);
            per_seat(e, |c| c.seraph, 4);
        },
        seeds: 300,
        ..BASE
    };
    /// Round 34 (Black Hand, Camarilla Edition): the actions, the masters, the
    /// political actions and the referendum modifiers and reactions, on the
    /// round's vampires L to Z and a Black Hand and a Seraph per seat.
    random_games_with_twda_round_34b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Blooding",
            "Bloodwork",
            "Cat Burglary",
            "Celestial Harmony",
            "Chronicle of the Lost Tribe",
            "Clan Impersonation",
            "Cryptic Mission",
            "Deep Cover Agent",
            "Distraction",
            "Kaymakli Barrier",
            "Memory's Fading Glimpse",
            "Mind of a Child",
            "Nosferatu Performance Art",
            "Of Noble Blood",
            "Portrait, The",
            "Precognizant Mobility",
            "Resilient Mind",
            "Reunion Kamut",
            "Speed of Thought",
            "Thin-Blooded Seer",
            "Trainer",
            "Absolution of the Diabolist",
            "Ascendance",
            "Brainwash",
            "Brothers Grimm",
            "Bureaucratic Overload",
            "Cairo Int'l Airport",
            "Carthage Remembered",
            "Communal Haven: Temple",
            "Creep Show",
            "Dominion",
            "Ebony Fox Hunt",
            "Extremis Boon",
            "Forest of Shadows",
            "Guru",
            "Kindred Society Games",
            "Last Stand",
            "Masquerade Endangered",
            "Mistrust",
            "Path of Death and the Soul",
            "Path of Evil Revelations",
            "Powerbase: Berlin",
            "Powerbase: Washington, D.C.",
            "Protracted Investment",
            "Remover",
            "Short-Term Investment",
            "Sociopath",
            "Spawning Pool, The",
            "Steam Tunnels",
            "Unnatural Disaster",
            "Ventrue Directorate Assembly",
            "Watchtower: Chosen are Called",
            "Weeping Stone",
            "Camarilla Exemplary",
            "Command of the Harpies",
            "Crusade: Barcelona",
            "Crusade: Brussels",
            "Crusade: Miami",
            "Lextalionis",
            "Masquerade Enforcement",
            "Praxis Seizure: Boston",
            "Praxis Seizure: Cleveland",
            "Praxis Seizure: Dallas",
            "Praxis Seizure: Seattle",
            "Reversal of Fortunes",
            "Seraph",
            "Watchtower: Greatest Fall",
            "Animal Magnetism",
            "Disarming Presence",
            "Kindred Coercion",
            "Loyalist",
            "Political Backlash",
            "Pulling Strings",
            "Surprise Influence",
            "Treachery",
            "Under the Skin",
        ],
        covers: &[
            "play:Absolution of the Diabolist",
            "play:Animal Magnetism",
            "play:Ascendance",
            "play:Blooding",
            "play:Bloodwork",
            "play:Brainwash",
            "play:Brothers Grimm",
            "play:Bureaucratic Overload",
            "play:Cairo Int'l Airport",
            "play:Camarilla Exemplary",
            "play:Carthage Remembered",
            "play:Cat Burglary",
            "play:Celestial Harmony",
            "play:Chronicle of the Lost Tribe",
            "play:Clan Impersonation",
            "play:Command of the Harpies",
            "play:Communal Haven: Temple",
            "play:Creep Show",
            "play:Crusade: Barcelona",
            "play:Crusade: Brussels",
            "play:Crusade: Miami",
            "play:Cryptic Mission",
            "play:Deep Cover Agent",
            "play:Disarming Presence",
            "play:Distraction",
            "play:Dominion",
            "play:Ebony Fox Hunt",
            "play:Extremis Boon",
            "play:Forest of Shadows",
            "play:Guru",
            "play:Kaymakli Barrier",
            "play:Kindred Coercion",
            "play:Kindred Society Games",
            "play:Last Stand",
            "play:Lextalionis",
            "play:Loyalist",
            "play:Masquerade Endangered",
            "play:Masquerade Enforcement",
            "play:Memory's Fading Glimpse",
            "play:Mind of a Child",
            "play:Mistrust",
            "play:Nosferatu Performance Art",
            "play:Of Noble Blood",
            "play:Path of Death and the Soul",
            "play:Path of Evil Revelations",
            "play:Political Backlash",
            "play:Portrait, The",
            "play:Powerbase: Berlin",
            "play:Powerbase: Washington, D.C.",
            "play:Praxis Seizure: Boston",
            "play:Praxis Seizure: Cleveland",
            "play:Praxis Seizure: Dallas",
            "play:Praxis Seizure: Seattle",
            "play:Precognizant Mobility",
            "play:Protracted Investment",
            "play:Pulling Strings",
            "play:Remover",
            "play:Resilient Mind",
            "play:Reunion Kamut",
            "play:Reversal of Fortunes",
            "play:Seraph",
            "play:Short-Term Investment",
            "play:Sociopath",
            "play:Spawning Pool, The",
            "play:Speed of Thought",
            "play:Steam Tunnels",
            "play:Surprise Influence",
            "play:Thin-Blooded Seer",
            "play:Trainer",
            "play:Treachery",
            "play:Under the Skin",
            "play:Unnatural Disaster",
            "play:Ventrue Directorate Assembly",
            "play:Watchtower: Chosen are Called",
            "play:Watchtower: Greatest Fall",
            "play:Weeping Stone",
            "ability:Brainwash",
            "ability:Brothers Grimm",
            "ability:Bureaucratic Overload",
            "ability:Cairo Int'l Airport",
            "ability:Carthage Remembered",
            "ability:Chronicle of the Lost Tribe",
            "ability:Clan Impersonation",
            "ability:Deep Cover Agent",
            "ability:Extremis Boon",
            "ability:Forest of Shadows",
            "ability:Kindred Society Games",
            "ability:Makarios, The Seducer",
            "ability:Masquerade Enforcement",
            "ability:Miguel Santo Domingo",
            "ability:Mind of a Child",
            "ability:Nahir",
            "ability:Olga Triminov",
            "ability:Path of Evil Revelations",
            "ability:Powerbase: Berlin",
            "ability:Powerbase: Washington, D.C.",
            "ability:Protracted Investment",
            "ability:Radeyah",
            "ability:Remover",
            "ability:Resilient Mind",
            "ability:Short-Term Investment",
            "ability:Soldat",
            "ability:Spawning Pool, The",
            "ability:Spiridonas",
            "ability:Steam Tunnels",
            "ability:Terrell Harding",
            "ability:Thin-Blooded Seer",
            "ability:Ventrue Directorate Assembly",
            "ability:Victoria",
            "ability:Watchtower: Chosen are Called",
            "ability:Watchtower: Greatest Fall",
            "ability:Weeping Stone",
            "ability:Yitzak",
            "rider:Brothers Grimm",
            "rider:Masquerade Endangered",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Laurent de Valois",
                    "Makarios, The Seducer",
                    "Mariano Pomposo",
                    "Marino Reymundo Vásquez",
                    "Mateusz Gryzbowsky",
                    "Matteus, Flesh Sculptor",
                    "Miguel Santo Domingo",
                    "Miller Delmardigan, Teacher of Bahari",
                    "Muaziz, Archon of Ulugh Beg",
                    "Nahir",
                    "Nakova, Advocate of Golconda",
                    "Olga Triminov",
                    "Olivia",
                    "Piotr Andreikov",
                    "Radeyah",
                    "Ranjan Rishi, Camarilla Scholar",
                    "Raziya Samater",
                    "Rebekka, Chantry Elder of Munich",
                    "Regilio, The Seeker of Akhenaten",
                    "Reverend Blackwood",
                    "Roger Farnsworth",
                    "Rosa Martínez",
                    "Sabrina",
                    "Sela",
                    "Sigrid Bekker",
                    "Sister Evelyn",
                    "Soldat",
                    "Spiridonas",
                    "Szechenyi Jolán, Mother of Horrors",
                    "Teresita, The Godmother",
                    "Terrell Harding",
                    "Thelonius",
                    "Tock",
                    "Vasilis, The Traitor of Don Cruez",
                    "Victoria",
                    "Virgil",
                    "Volker, The Puppet Prince",
                    "Wah Chun-Yuen",
                    "Watenda",
                    "Wilhelm Waldburg",
                    "Yasmin the Black",
                    "Yitzak",
                ],
            );
            per_seat(
                e,
                |c| c.adv && ["Sébastien Goulet", "Yong-Sun, Harmonist"].contains(&c.name),
                4,
            );
            per_seat(
                e,
                |c| !c.adv && ["Yazid Tamari"].contains(&c.name),
                4,
            );
            per_seat(e, |c| c.black_hand, 4);
            per_seat(e, |c| c.seraph, 4);
            // Partners: a scarce vampire (Mistrust), a justicar or Inner
            // Circle member (Absolution of the Diabolist), a Black Hand
            // vampire uncontrolled (Reunion Kamut).
            per_seat(e, |c| c.scarce, 4);
            per_seat(
                e,
                |c| {
                    matches!(
                        c.title,
                        zvtes::crypt::Title::Justicar(_) | zvtes::crypt::Title::InnerCircle(_)
                    )
                },
                4,
            );
            let uncontrolled: Vec<u16> = CRYPT
                .iter()
                .enumerate()
                .filter(|(i, c)| c.black_hand && absent(e, *i as u16))
                .map(|(i, _)| i as u16)
                .take(4)
                .collect();
            for (s, card) in uncontrolled.into_iter().enumerate() {
                e.state.seats[s].uncontrolled.push(zvtes::state::UncontrolledSlot {
                    card,
                    copy: Default::default(),
                    counters: 0,
                    banished: None,
                });
            }
        },
        seeds: 300,
        ..BASE
    };
    /// Round 35 (Bloodlines, Final Nights): the combat cards, the allies,
    /// retainers and equipment, the modifiers and reactions, on the round's
    /// vampires A to K.
    random_games_with_twda_round_35a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Blessing of Durga Syn",
            "Blood Agony",
            "Blood Sweat",
            "Blood of the Cobra",
            "Bond with the Mountain",
            "Coagulate Blood",
            "Crimson Fury",
            "Dagon's Call",
            "Denial of Aphrodite's Favor",
            "Disease",
            "Eruption of Vitae",
            "Exuding Blood",
            "Far Fatuus",
            "Horrid Reality",
            "Illusions of the Kindred",
            "Imposing Phantasm",
            "King of the Mountain",
            "Putrefaction",
            "Save Face",
            "Shadow Parasite",
            "Tongue of the Serpent",
            "Torment the Soul",
            "Tortured Confession",
            "Vascular Explosion",
            "Wave of Lethargy",
            "Akhenaten, The Sun Pharaoh",
            "Amam the Devourer",
            "Ambrosius, The Ferryman",
            "Brigitte Gebauer",
            "Ghouls of Plaza Morería, The",
            "Leonardo, Mortician",
            "Puppeteer",
            "Qetu the Evil Doer",
            "Giuseppe, Gravedigger",
            "Masquer",
            "Priestess of Sekhmet",
            "Zombie",
            "Ancestor's Talisman, The",
            "Baleful Doll",
            "Canopic Jar",
            "Mummy's Tongue",
            "Smoke Grenade",
            "Clan Loyalty",
            "Draught of the Soul",
            "Form of the Serpent",
            "Malleable Visage",
            "Red Herring",
            "Shroud Mastery",
            "Soul Stealing",
            "Succulent Vitae",
            "Venenation",
            "Banner of Neutrality",
            "Extortion",
            "Iron Heart",
            "Set's Call",
            "Shilmulo Deception",
            "Veil of Silence",
            "Venetian Conference",
            "Entrancement",
            "Aire of Elation",
            "Majesty",
            ".44 Magnum",
            "Flash",
        ],
        covers: &[
            "play:Akhenaten, The Sun Pharaoh",
            "play:Amam the Devourer",
            "play:Ambrosius, The Ferryman",
            "play:Ancestor's Talisman, The",
            "play:Baleful Doll",
            "play:Banner of Neutrality",
            "play:Blessing of Durga Syn",
            "play:Blood Agony",
            "play:Blood Sweat",
            "play:Blood of the Cobra",
            "play:Bond with the Mountain",
            "play:Brigitte Gebauer",
            "play:Canopic Jar",
            "play:Clan Loyalty",
            "play:Coagulate Blood",
            "play:Crimson Fury",
            "play:Dagon's Call",
            "play:Denial of Aphrodite's Favor",
            "play:Disease",
            "play:Draught of the Soul",
            "play:Eruption of Vitae",
            "play:Extortion",
            "play:Exuding Blood",
            "play:Far Fatuus",
            "play:Form of the Serpent",
            "play:Ghouls of Plaza Morería, The",
            "play:Giuseppe, Gravedigger",
            "play:Horrid Reality",
            "play:Illusions of the Kindred",
            "play:Imposing Phantasm",
            "play:Iron Heart",
            "play:King of the Mountain",
            "play:Leonardo, Mortician",
            "play:Malleable Visage",
            "play:Masquer",
            "play:Mummy's Tongue",
            "play:Priestess of Sekhmet",
            "play:Puppeteer",
            "play:Putrefaction",
            "play:Qetu the Evil Doer",
            "play:Red Herring",
            "play:Save Face",
            "play:Set's Call",
            "play:Shadow Parasite",
            "play:Shilmulo Deception",
            "play:Shroud Mastery",
            "play:Smoke Grenade",
            "play:Soul Stealing",
            "play:Succulent Vitae",
            "play:Tongue of the Serpent",
            "play:Torment the Soul",
            "play:Tortured Confession",
            "play:Vascular Explosion",
            "play:Veil of Silence",
            "play:Venenation",
            "play:Venetian Conference",
            "play:Wave of Lethargy",
            "play:Zombie",
            "ability:Aabbt Kindred",
            "ability:Aisha",
            "ability:Akhenaten, The Sun Pharaoh",
            "ability:Amam the Devourer",
            "ability:Ambrosius, The Ferryman",
            "ability:Amisa",
            "ability:Angela Preston",
            "ability:Anisa Marianna Lopez",
            "ability:Augustus Giovanni",
            "ability:Bajazet al-Nasir",
            "ability:Baleful Doll",
            "ability:Brigitte Gebauer",
            "ability:Canopic Jar",
            "ability:Carlotta Giovanni",
            "ability:Darius Styx",
            // (Enzo's blocks and intercept are printed: no decision.)
            "ability:Extortion",
            "ability:Ezmerelda",
            "ability:Ferox, The Rock Lord",
            "ability:Fida'i",
            "ability:Gabrin",
            "ability:Gaspare Giovanni",
            "ability:Ghouls of Plaza Morería, The",
            "ability:Gisela Harden, The Winnower",
            "ability:Gustav Mallenhous",
            "ability:Haakon Mortensen",
            "ability:High Priest Angra Mainyu",
            "ability:Howler",
            "ability:Huitzilopochtli",
            // ("ability:Husamettin" needs him to burn a contracted vampire,
            // not by diablerie, and a Discipline master in his library.)
            "ability:Intisar",
            "ability:Ivan Krenyenko",
            "ability:Jalal Sayad",
            "ability:Kalinda",
            "ability:Kanimana Belghazi",
            "ability:Kemintiri",
            "ability:Kostantin, Baro of the Caravan",
            "ability:Krassimir",
            "ability:Leonardo, Mortician",
            "ability:Masquer",
            "ability:Mummy's Tongue",
            "ability:Puppeteer",
            "ability:Qetu the Evil Doer",
            "ability:Smoke Grenade",
            "ability:Zombie",
            // Jack Dawson's entry equip from the uncontrolled region.
            "employ_from_hand",
            // (The mummies' shuffles and Putrefaction's damage are
            // mandatory, no decision; Amam's gain is `resolve_printed`.)
            "rider:Extortion",
        ],
        setup: |e, seed| {
            named(
                e,
                &[
                    "Aabbt Kindred",
                    "Abd al-Rashid",
                    "Agaitas, The Scholar of Antiquities",
                    "Aisha",
                    "Amisa",
                    "Andrea Giovanni",
                    "Angela Preston",
                    "Anisa Marianna Lopez",
                    "Ankla Hotep",
                    "Anwar",
                    "Augustus Giovanni",
                    "Aziz, Dammar of Istanbul",
                    "Badr al-Budur",
                    "Bajazet al-Nasir",
                    "Béatrice L'Angou",
                    "Blanche Hill",
                    "Carlotta Giovanni",
                    "Céleste, The Voice of a Secret",
                    "Celine Chevalier",
                    "Count Ormonde",
                    "Cynthia Ingold",
                    "Danny Larkshill",
                    "Darius Styx",
                    "Dedefra",
                    "Delilah Monroe",
                    "Doris McMillon",
                    "Egothha",
                    "Erinyi",
                    "Ezmerelda",
                    "Fida'i",
                    "Francesca Giovanni",
                    "Gabrin",
                    "Gaspare Giovanni",
                    "Gaël Pilet",
                    "George Frederick",
                    "Gillespi Giovanni",
                    "Gisela Harden, The Winnower",
                    "Gloria Giovanni",
                    "Gustav Mallenhous",
                    "Haakon Mortensen",
                    "Hadrian Garrick",
                    "Harika Guljan",
                    "High Priest Angra Mainyu",
                    "Howler",
                    "Huitzilopochtli",
                    "Husamettin",
                    "Intisar",
                    "Isabel Giovanni",
                    "Jalal Sayad",
                    "Joaquina Amaya",
                    "Jorge De La Muerte, The Agent",
                    "Juanita Santiago",
                    "Julian Sanders",
                    "Kanimana Belghazi",
                    "Kanya Akhtar",
                    "Kephamos, High Priest of Marrakech",
                    "Kervos, The Lieutenant",
                    "Khalil Anvari",
                    "Khay'tall, Snake of Eden",
                    "Kostantin, Baro of the Caravan",
                    "Krassimir",
                ],
            );
            per_seat(
                e,
                |c| {
                    !c.adv
                        && c.group == 2
                        && [
                        "Ambrogino Giovanni",
                        "Enzo Giovanni, Pentex Board of Directors",
                        "Ferox, The Rock Lord",
                        ]
                        .contains(&c.name)
                },
                4,
            );
            per_seat(
                e,
                |c| {
                    !c.adv
                        && c.group == 2
                        && [
                        "Ivan Krenyenko",
                        "Kalinda",
                        "Kemintiri",
                        ]
                        .contains(&c.name)
                },
                4,
            );
            // Partners: a Nosferatu for Ferox and a Ventrue for Kemintiri to
            // enter combat with, a bishop or archbishop whose title Gustav
            // removes, a Gangrel uncontrolled for Haakon's blood.
            per_seat(e, |c| c.clan == "Nosferatu", 4);
            per_seat(e, |c| c.clan == "Ventrue", 4);
            // Shadow Parasite's Obtenebration, Malleable Visage's Vicissitude:
            // the named hold one vampire each, a seat now holds one of each.
            per_seat(e, |c| c.disciplines.contains(&"OBT"), 4);
            per_seat(e, |c| c.disciplines.contains(&"VIC"), 4);
            per_seat(
                e,
                |c| {
                    matches!(
                        c.title,
                        zvtes::crypt::Title::Bishop | zvtes::crypt::Title::Archbishop(_)
                    )
                },
                4,
            );
            let uncontrolled: Vec<u16> = CRYPT
                .iter()
                .enumerate()
                .filter(|(i, c)| {
                    matches!(c.clan, "Gangrel" | "Gangrel antitribu") && absent(e, *i as u16)
                })
                .map(|(i, _)| i as u16)
                .take(4)
                .collect();
            for (s, card) in uncontrolled.into_iter().enumerate() {
                e.state.seats[s].uncontrolled.push(zvtes::state::UncontrolledSlot {
                    card,
                    copy: Default::default(),
                    counters: 0,
                    banished: None,
                });
            }
            // Sixteen vampires a seat: a card needing one of a few of them
            // in a combat or a block is seldom in hand then. In every hand
            // a Set's Call, an Eruption of Vitae and a Flash (the press to
            // its second round), and two of the others, rotating with the
            // seed; Qetu in play, to end a combat pressed on.
            const RARE: [&str; 5] = [
                "Blessing of Durga Syn",
                "Exuding Blood",
                "Shadow Parasite",
                "Crimson Fury",
                "Canopic Jar",
            ];
            for (s, seat) in e.state.seats.iter_mut().enumerate() {
                let rotating = (0..2).map(|k| RARE[(seed as usize + 2 * s + k) % RARE.len()]);
                let fixed = ["Set's Call", "Eruption of Vitae", "Flash"];
                for name in fixed.into_iter().chain(rotating) {
                    seat.hand.take(1);
                    seat.hand.push(zvtes::state::find_library(name));
                }
            }
            e.add_ally(
                SeatId((seed % 4) as u8),
                zvtes::state::find_library("Qetu the Evil Doer"),
            );
            // Long range: a .44 Magnum's maneuver on every Quietus and
            // Obtenebration vampire, a Smoke Grenade on the latter.
            for i in 0..e.state.minions.len() {
                let m = &e.state.minions[i];
                let Some(v) = m.vampire().filter(|_| m.in_play && !m.in_torpor) else {
                    continue;
                };
                let has = |d: &str| v.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d));
                let (seat, host) = (m.owner.index() as u8, Some(MinionId(i as u32)));
                if has("qui") || has("obt") {
                    common::in_play(e, seat, ".44 Magnum", host);
                }
                if has("obt") {
                    common::in_play(e, seat, "Smoke Grenade", host);
                }
            }
            // Jack Dawson fully funded in seat 0's uncontrolled region, a
            // .44 Magnum in its hand to equip him with as he comes out.
            let jack = (0..CRYPT.len() as u16)
                .find(|&c| {
                    let v = &CRYPT[c as usize];
                    v.name == "Jack Dawson" && !v.adv && v.group == 2
                })
                .expect("Jack Dawson");
            e.state.seats[0].uncontrolled.push(zvtes::state::UncontrolledSlot {
                card: jack,
                copy: Default::default(),
                counters: CRYPT[jack as usize].capacity,
                banished: None,
            });
            let hand = &mut e.state.seats[0].hand;
            hand.take(0);
            hand.push(zvtes::state::find_library(".44 Magnum"));
        },
        seeds: 300,
        ..BASE
    };
    /// Round 35 (Bloodlines, Final Nights): the actions and the masters, on
    /// the round's vampires L to Z.
    random_games_with_twda_round_35b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Atonement",
            "Blackmail",
            "Blood Clots",
            "Condemnation: Betrayed",
            "Condemnation: Doomed",
            "Condemnation: Languid",
            "Corruption",
            "Daemonic Possession",
            "Dismemberment of Osiris",
            "Draba",
            "Edge Vitiation",
            "Elemental Stoicism",
            "Erosion",
            "Feline Saboteur",
            "Fleecing the Gaje",
            "Grasp the Ghostly",
            "Guard Duty",
            "Haunt",
            "Jar the Soul",
            "Khabar: Loyalty",
            "Lure of the Serpent",
            "Madman's Quill",
            "Mark of Damnation",
            "Mass Reality",
            "Patshiv",
            "Phobia",
            "Reality",
            "Sensory Deprivation",
            "Sensory Overload",
            "Sleight of Hand",
            "Soul Painting",
            "Summon Soul",
            "Summon the Serpent",
            "Thrones Crumble",
            "Trick of the Danya, The",
            "Violation of Trust",
            "Contract",
            "Grand Temple of Set",
            "Heartblood of the Clan",
            "Inbase Discotek, Frankfurt",
            "Mausoleum, Venice, The",
            "Path of Typhon, The",
            "Powerbase: Rome",
            "Realm of the Black Sun, The",
            "Stranger Among Us, The",
            "Tomb of Rameses III",
            "Tower of London",
            "True Faith",
            ".44 Magnum",
            "Meat Cleaver",
            "Mr. Winthrop",
            "Carlton Van Wyk",
            "Tajdid",
            "Kine Resources Contested",
            "Felix \"Fix\" Hessian",
            "Ascendance",
            "Kali's Fang",
            "Ancestor's Talisman, The",
        ],
        covers: &[
            "play:Atonement",
            "play:Blackmail",
            "play:Blood Clots",
            "play:Condemnation: Betrayed",
            "play:Condemnation: Doomed",
            "play:Condemnation: Languid",
            "play:Contract",
            "play:Corruption",
            "play:Daemonic Possession",
            "play:Dismemberment of Osiris",
            "play:Draba",
            "play:Edge Vitiation",
            "play:Elemental Stoicism",
            "play:Erosion",
            "play:Felix \"Fix\" Hessian",
            "play:Feline Saboteur",
            "play:Fleecing the Gaje",
            "play:Grand Temple of Set",
            "play:Grasp the Ghostly",
            "play:Guard Duty",
            "play:Haunt",
            "play:Heartblood of the Clan",
            "play:Inbase Discotek, Frankfurt",
            "play:Jar the Soul",
            "play:Khabar: Loyalty",
            "play:Lure of the Serpent",
            "play:Madman's Quill",
            "play:Mark of Damnation",
            "play:Mass Reality",
            "play:Mausoleum, Venice, The",
            "play:Path of Typhon, The",
            "play:Patshiv",
            "play:Phobia",
            "play:Powerbase: Rome",
            "play:Reality",
            "play:Realm of the Black Sun, The",
            "play:Sensory Deprivation",
            "play:Sensory Overload",
            "play:Sleight of Hand",
            "play:Soul Painting",
            "play:Stranger Among Us, The",
            "play:Summon Soul",
            "play:Summon the Serpent",
            "play:Thrones Crumble",
            "play:Tomb of Rameses III",
            "play:Tower of London",
            "play:Trick of the Danya, The",
            "play:True Faith",
            "play:Violation of Trust",
            "ability:Al-Ashrad, Amr of Alamut",
            "ability:Atonement",
            "ability:Blackmail",
            "ability:Blood Clots",
            "ability:Chas Giovanni Tello",
            "ability:Contract",
            "ability:Draba",
            "ability:Edge Vitiation",
            "ability:Erosion",
            "ability:Felix \"Fix\" Hessian",
            "ability:Fidus, The Shrunken Beast",
            "ability:Grand Temple of Set",
            "ability:Guard Duty",
            "ability:Haunt",
            "ability:Heartblood of the Clan",
            "ability:Inbase Discotek, Frankfurt",
            "ability:Luma, Stone Beauty",
            "ability:Madman's Quill",
            "ability:Mark of Damnation",
            "ability:Mary the Black",
            "ability:Mass Reality",
            "ability:Mausoleum, Venice, The",
            "ability:Melek",
            "ability:Melisande",
            "ability:Miriam Benyona",
            "ability:Nefertiti",
            "ability:Nehsi",
            "ability:Path of Typhon, The",
            "ability:Phobia",
            "ability:Pochtli",
            "ability:Powerbase: Rome",
            "ability:Pugfar",
            "ability:Qadir ul-Ghani",
            "ability:Raful al-Zarqa",
            "ability:Reality",
            "ability:Realm of the Black Sun, The",
            "ability:Reg Driscoll",
            "ability:Saqqaf, Keeper of the Grand Temple of Set",
            "ability:Sargon",
            "ability:Sarrasine",
            "ability:Saxum, Master of Slaves",
            "ability:Soul Painting",
            "ability:Stefano Giovanni",
            "ability:Sutekh, The Dark God",
            "ability:Tariq, The Silent",
            "ability:Tegyrius, Vizier",
            "ability:Theron",
            "ability:Thomas Steed, The Angry",
            "ability:Tower of London",
            "ability:Ublo-Satha",
            "ability:Ur-Shulgi, The Shepherd",
            "ability:Wolf Valentine",
            "ability:Yusuf, Scribe of Alamut",
            "ability:Zahir, Hand of the Silsila",
            // (Condemnation: Doomed's pool, Elemental Stoicism's and Sensory
            // Deprivation's burns are mandatory: no decision.)
            "rider:Condemnation: Betrayed",
            "rider:Realm of the Black Sun, The",
            "rider:Sensory Overload",
        ],
        setup: |e, seed| {
            named(
                e,
                &[
                    "Lalitha",
                    "Lithrac",
                    "Luma, Stone Beauty",
                    "Marianna",
                    "Mario Giovanni",
                    "Mary the Black",
                    "Matthias",
                    "Max Lowell",
                    "Melek",
                    "Melisande",
                    "Miriam Benyona",
                    "Muse",
                    "Natalia",
                    "Nehsi",
                    "Nepata",
                    "Nettie Hale",
                    "Obsidian",
                    "Parmenides",
                    "Parnassus",
                    "Paul DiCarlo, The Alpha",
                    "Pochtli",
                    "Pugfar",
                    "Qadir ul-Ghani",
                    "Qufur am-Heru",
                    "Raful al-Zarqa",
                    "Reg Driscoll",
                    "Regina Giovanni, The Right Hand of Augustus",
                    "Rudolfo Giovanni",
                    "Samat Ramal-Ra, Archon",
                    "Saqqaf, Keeper of the Grand Temple of Set",
                    "Sargon",
                    "Sarisha Veliku",
                    "Saxum, Master of Slaves",
                    "Siamese, The",
                    "Silvia Giovanni",
                    "Sir Marriot D'Urban",
                    "Spider-Killer",
                    "Stefano Giovanni",
                    "Sutekh, The Dark God",
                    "Synesios",
                    "Tansu Bekir",
                    "Theron",
                    "Thetmes, Caliph of Alamut",
                    "Thomas Steed, The Angry",
                    "Ublo-Satha",
                    "Unre, Keeper of Golgotha",
                    "Ur-Shulgi, The Shepherd",
                    "Vaclav Petalengro",
                    "Vittorio Giovanni",
                    "Wolf Valentine",
                    "Yusuf, Scribe of Alamut",
                    "Zahir, Hand of the Silsila",
                    "Chas Giovanni Tello",
                    "Fidus, The Shrunken Beast",
                ],
            );
            per_seat(
                e,
                |c| {
                    !c.adv
                        && c.group == 2
                        && [
                        "Nefertiti",
                        "Sarrasine",
                        "Tariq, The Silent",
                        "Tegyrius, Vizier",
                        ]
                        .contains(&c.name)
                },
                4,
            );
            per_seat(
                e,
                |c| !c.adv && c.group == 2 && c.name == "Al-Ashrad, Amr of Alamut",
                4,
            );
            // Partners: a Tremere antitribu for Pugfar's press, a Tremere for
            // Wolf Valentine's and Fidus', a younger Banu Haqim uncontrolled
            // (Khabar: Loyalty, Heartblood of the Clan).
            per_seat(e, |c| c.clan == "Tremere antitribu", 4);
            per_seat(e, |c| c.clan == "Tremere", 4);
            let uncontrolled: Vec<u16> = CRYPT
                .iter()
                .enumerate()
                .filter(|(i, c)| c.clan == "Banu Haqim" && c.capacity <= 4 && absent(e, *i as u16))
                .map(|(i, _)| i as u16)
                .take(4)
                .collect();
            for (s, card) in uncontrolled.into_iter().enumerate() {
                e.state.seats[s].uncontrolled.push(zvtes::state::UncontrolledSlot {
                    card,
                    copy: Default::default(),
                    counters: 0,
                    banished: None,
                });
            }
            // Felix in play from the start: recruited late, he rarely meets
            // a location. The Realm with seat 3, an Ascendance in its prey's
            // hand for the first master phase (burned soon after by anyone).
            e.add_ally(
                SeatId((seed % 4) as u8),
                zvtes::state::find_library("Felix \"Fix\" Hessian"),
            );
            common::in_play(e, 3, "Realm of the Black Sun, The", None);
            let hand = &mut e.state.seats[0].hand;
            hand.take(0);
            hand.push(zvtes::state::find_library("Ascendance"));
            // Yusuf's Methuselah holds both equipment requiring a Banu Haqim.
            let yusuf = e
                .state
                .minions
                .iter()
                .find(|m| m.name() == "Yusuf, Scribe of Alamut")
                .expect("Yusuf")
                .owner;
            let hand = &mut e.state.seats[yusuf.index()].hand;
            for name in ["Kali's Fang", "Ancestor's Talisman, The"] {
                hand.take(1);
                hand.push(zvtes::state::find_library(name));
            }
        },
        seeds: 280,
        ..BASE
    };
    /// Round 30 (slice 16ap): Lords of the Night's Ravnos and Giovanni —
    /// Chimerstry and Necromancy among the round's combat cards, retainers
    /// and masters, Khazar's Diary's nameless wraiths (Ex Nihilo's rider
    /// first at seed 95).
    random_games_with_twda_round_30a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Fantasy World",
            "Edged Illusion",
            "Fatuus Mastery",
            "Nightmare Curse",
            "Whispers from the Dead",
            "Possession",
            "Chill of Oblivion",
            "Ex Nihilo",
            "Chair of Hades",
            "Compel the Spirit",
            "Soul Feasting",
            "Shell Break",
            "Khazar's Diary (Endless Night)",
            "Sheepdog",
            "Gramle",
            "False Resonance",
            "Fata Morgana",
            "Heart's Desire",
            "Mirror's Visage",
            "Will-o'-the-Wisp",
            "Shroudsight",
            "Mantle of the Moon",
            "Zapaderin",
            "Mirror Image",
            "Amria",
            "Apparition",
            "Fata Amria",
            "Mayaparisatya",
            "Sympathetic Agony",
            "Flesh Bond",
            "Forearm Block",
            "Target Hand",
            "Target Head",
            "Target Leg",
            "Army of Apparitions",
            "Ignis Fatuus",
            "Pseudo-Blindness",
            "Hard Case",
            "Talith",
            "Karavalanisha Vrana",
            "Charigger, The Axe",
            "Shambling Hordes",
            "Garrote",
            "Chimerstry",
            "Necromancy",
            "Path of Paradox, The",
            "Svadharma",
            "Proxy Kissed",
            "Swiss Cut",
            "Burden the Mind",
            "Trophy: Library",
            "Urban Jungle",
        ],
        covers: &[
            "play:Amria",
            "play:Apparition",
            "play:Burden the Mind",
            "play:Chill of Oblivion",
            "play:Chimerstry",
            "play:Edged Illusion",
            "play:Ex Nihilo",
            "play:False Resonance",
            "play:Fantasy World",
            "play:Fata Amria",
            "play:Fatuus Mastery",
            "play:Flesh Bond",
            "play:Garrote",
            "play:Gramle",
            "play:Khazar's Diary (Endless Night)",
            "play:Mantle of the Moon",
            "play:Mayaparisatya",
            "play:Necromancy",
            "play:Nightmare Curse",
            "play:Path of Paradox, The",
            "play:Possession",
            "play:Shambling Hordes",
            "play:Sheepdog",
            "play:Shell Break",
            "play:Shroudsight",
            "play:Soul Feasting",
            "play:Svadharma",
            "play:Swiss Cut",
            "play:Sympathetic Agony",
            "play:Talith",
            "play:Target Hand",
            "play:Target Head",
            "play:Target Leg",
            "play:Trophy: Library",
            "play:Will-o'-the-Wisp",
            "play:Zapaderin",
            "play:Army of Apparitions",
            "play:Forearm Block",
            "play:Karavalanisha Vrana",
            "play:Mirror Image",
            "play:Whispers from the Dead",
            "play:Fata Morgana",
            "play:Hard Case",
            "play:Ignis Fatuus",
            "play:Urban Jungle",
            "play:Charigger, The Axe",
            "play:Mirror's Visage",
            "play:Heart's Desire",
            "play:Pseudo-Blindness",
            "play:Compel the Spirit",
            "play:Chair of Hades",
            "ability:Chill of Oblivion",
            "ability:Ex Nihilo",
            "ability:Fantasy World",
            "ability:Kiradin",
            "ability:Lizette",
            "ability:Path of Paradox, The",
            "ability:Swiss Cut",
            "ability:Burden the Mind",
            "ability:Marcia Felicia Licinia",
            "ability:Papa Legba",
            "ability:Chavi Oraczko",
            "ability:Lady Constancia",
            "ability:Vasiliy Vasilevich",
            "ability:Durga Syn",
            "ability:Jayakumar",
            "ability:Nightmare Curse",
            "ability:Talith",
            "ability:Shambling Hordes",
            "ability:Garrote",
            "rider:Fatuus Mastery",
            "rider:Sheepdog",
            "rider:Trophy: Library",
            "rider:Ex Nihilo",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Chavi Oraczko",
                    "Francis Milliner",
                    "Durga Syn",
                    "Lady Constancia",
                    "Ganesh",
                    "Lorenzo Detuono",
                    "Kiradin",
                    "Luna Giovanni",
                    "Lizette",
                    "Margaret Milliner",
                    "Marcia Felicia Licinia",
                    "Paolo Sardenzo",
                    "Phaedyme",
                    "Jayakumar",
                    "Vasiliy Vasilevich",
                    "Johann Matheson",
                    "Papa Legba",
                    "Vassily Taltos",
                ],
            );
            // Durga Syn's steal-equipment strike needs an equipped opponent.
            for s in 0..e.state.seats.len() {
                let m = e.state.minions_of(SeatId(s as u8)).next();
                if let Some(m) = m {
                    common::in_play(e, s as u8, "Garrote", Some(m));
                }
            }
        },
        seeds: 210,
        ..BASE
    };
    /// Round 30 (slice 16ap): Lords of the Night's Banu Haqim and Ministry —
    /// Quietus and Serpentis among the round's allies, equipment and
    /// political actions, The Eternal Mask's vampire from another's ash heap
    /// (Trophy: Revered's rider first at seed 89).
    random_games_with_twda_round_30b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Revelation of Ecstasy",
            "Temptation",
            "Set's Curse",
            "Enticement",
            "Eternal Mask, The",
            "Poison the Well of Life",
            "Truth of Blood",
            "Retain the Quick Blood",
            "Condemn the Sins of the Father",
            "Haqim's Law: Leadership",
            "Spell of Life",
            "Precision",
            "Blithe Acceptance",
            "Community Justice",
            "Bestow Vigor",
            "Bloodlust",
            "Dream World",
            "Command the Legion",
            "Resume the Coil",
            "Blood Awakening",
            "Divine Image",
            "Truth of a Thousand Lies",
            "Forger's Hammer",
            "Inspire Greatness",
            "Baal's Bloody Talons",
            "Cobra Fangs",
            "Jones, The",
            "Revelation of Wrath",
            "Scorpion's Touch",
            "Selective Silence",
            "Strike at the True Flesh",
            "Khabar: Honor, The",
            "Eyes of Blades",
            "Mercury's Arrow",
            "Shadow Feint",
            "Gemini's Mirror",
            "Quick Jab",
            "Unholy Penance",
            "Ecstasy",
            "Foul Blood",
            "Nest of Eagles",
            "Revelation of Despair",
            "Rooftop Shadow",
            "Fillip",
            "Lost in Translation",
            "Open Dossier",
            "Omael Kuman",
            "Nephren-Ka",
            "Tutu the Doubly Evil One",
            "Malajit Chandramouli",
            "Kpist m/45",
            "Ambulance",
            "Nightstick",
            "Mokolé Blood",
            "Quietus",
            "Serpentis",
            "Path of Blood, The",
            "Crocodile Temple, The",
            "Eternals of Sirius, The",
            "Hierophant",
            "Warrant",
            "Haqim's Law: Judgment",
            "Lesser Boon",
            "Powerbase: Zürich",
            "Tajdid",
            "Trophy: No Questions",
            "Trophy: Revered",
        ],
        covers: &[
            "play:Bestow Vigor",
            "play:Blithe Acceptance",
            "play:Bloodlust",
            "play:Divine Image",
            "play:Eternal Mask, The",
            "play:Fillip",
            "play:Foul Blood",
            "play:Gemini's Mirror",
            "play:Haqim's Law: Leadership",
            "play:Hierophant",
            "play:Kpist m/45",
            "play:Malajit Chandramouli",
            "play:Mercury's Arrow",
            "play:Powerbase: Zürich",
            "play:Precision",
            "play:Quietus",
            "play:Retain the Quick Blood",
            "play:Revelation of Ecstasy",
            "play:Rooftop Shadow",
            "play:Scorpion's Touch",
            "play:Serpentis",
            "play:Spell of Life",
            "play:Trophy: No Questions",
            "play:Truth of a Thousand Lies",
            "play:Tutu the Doubly Evil One",
            "play:Unholy Penance",
            "play:Ambulance",
            "play:Blood Awakening",
            "play:Command the Legion",
            "play:Dream World",
            "play:Ecstasy",
            "play:Eternals of Sirius, The",
            "play:Haqim's Law: Judgment",
            "play:Inspire Greatness",
            "play:Nest of Eagles",
            "play:Nightstick",
            "play:Path of Blood, The",
            "play:Revelation of Despair",
            "play:Shadow Feint",
            "play:Temptation",
            "play:Crocodile Temple, The",
            "play:Jones, The",
            "play:Lesser Boon",
            "play:Quick Jab",
            "play:Selective Silence",
            "play:Truth of Blood",
            "play:Cobra Fangs",
            "play:Condemn the Sins of the Father",
            "play:Enticement",
            "play:Nephren-Ka",
            "play:Poison the Well of Life",
            "play:Trophy: Revered",
            "play:Resume the Coil",
            "play:Set's Curse",
            "play:Open Dossier",
            "play:Tajdid",
            "play:Warrant",
            "play:Eyes of Blades",
            "play:Omael Kuman",
            "play:Community Justice",
            "play:Mokolé Blood",
            "play:Forger's Hammer",
            "play:Lost in Translation",
            "play:Revelation of Wrath",
            "play:Strike at the True Flesh",
            "ability:Dmitri Borodin",
            "ability:Kpist m/45",
            "ability:Nakhthorheb",
            "ability:Powerbase: Zürich",
            "ability:Scorpion's Touch",
            "ability:Tutu the Doubly Evil One",
            "ability:Unholy Penance",
            "ability:Ambulance",
            "ability:Bakr",
            "ability:Path of Blood, The",
            "ability:Sundervere, The Devil Brahmin",
            "ability:Crocodile Temple, The",
            "ability:Temptation",
            "ability:Nephren-Ka",
            "ability:Haqim's Law: Judgment",
            "ability:Warrant",
            "ability:Bloodlust",
            "ability:Omael Kuman",
            "ability:Eternal Mask, The",
            "ability:Malajit Chandramouli",
            "ability:Trophy: No Questions",
            "ability:Retain the Quick Blood",
            "ability:Nightstick",
            "ability:Pentweret",
            "ability:Monty Coven",
            "rider:Cobra Fangs",
            "rider:Trophy: No Questions",
            "rider:Trophy: Revered",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Arnulf Jormungandrsson",
                    "Bakr",
                    "Halim Bey",
                    "Dmitri Borodin",
                    "Nakhthorheb",
                    "Hafsa, The Watcher",
                    "Ogwon",
                    "Izhim abd Azrael",
                    "Pentweret",
                    "Jamal",
                    "Porphyrion",
                    "Kabede Maru",
                    "Seterpenre",
                    "Monty Coven",
                    "Shemti",
                    "Sajid al Misbah",
                    "Sundervere, The Devil Brahmin",
                ],
            );
            // Pentweret's strike steals an opponent of capacity/cost <= 3;
            // Strike at the True Flesh is a rare strike in a large slice.
            per_seat(e, |c| c.capacity <= 3, 4);
            e.state.seats[0].hand.take(0);
            e.state.seats[0]
                .hand
                .push(zvtes::state::find_library("Strike at the True Flesh"));
        },
        seeds: 300,
        ..BASE
    };
    /// Round 29 (slice 16ao): Keepers of Tradition's library — Veles' Hunt
    /// and the other referendums at their pool cost, Charming Lobby's named
    /// referendum, First Tradition's skip, National Guard Support's burn,
    /// Will of the Council's votes, Haymaker, Day Operation's torpor after
    /// resolution, High Museum's control toll, Agate Talisman's vote,
    /// Wooden Stake, Ghoul Retainer (Veles' Hunt first at seed 65).
    random_games_with_twda_round_29a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Veles' Hunt",
            "First Tradition: The Masquerade",
            "Charming Lobby",
            "National Guard Support",
            "Scourge",
            "Persona Non Grata",
            "Victim of Habit",
            "Leech",
            "Will of the Council",
            "Blood Hunt",
            "Becoming, The",
            "Hostile Takeover",
            "Malkavian Prank",
            "Minor Boon",
            "Bounty",
            "High Museum of Art, Atlanta",
            "Storm Sewers",
            "Haymaker",
            "Backstep",
            "Undying Tenacity",
            "Target Retainer",
            "Coterie Tactics",
            "Day Operation",
            "Ghoul Retainer",
            "Wooden Stake",
            "Bundi",
            "Martinelli's Ring",
            "Arcane Appraiser",
            "Winchester Mansion",
            "Agate Talisman",
        ],
        plays: 30,
        covers: &[
            "skip_turn",
            "torpor_after_resolution",
            "rider:First Tradition: The Masquerade",
            "rider:National Guard Support",
            "rider:Will of the Council",
            "ability:Blood Hunt",
            "ability:Victim of Habit",
            "ability:Scourge",
            "ability:National Guard Support",
            "ability:Will of the Council",
            "ability:High Museum of Art, Atlanta",
            "ability:Storm Sewers",
            "ability:Agate Talisman",
            "ability:Wooden Stake",
            "ability:Bundi",
            "ability:Ghoul Retainer",
        ],
        seeds: 210,
        ..BASE
    };
    /// Round 29 (slice 16ao): Keepers of Tradition's vampires — the Ankou's
    /// burn, Bernard's blood hunt and Count Zaroff's escape, Vidal meeting
    /// requirements, Talbot's master-card rush, Themistocles' location burn,
    /// Miguel taken by his predator, Gotsdam, Don Caravelli, Gustav, Sergei,
    /// Montecalme, Baron Dieudonne, William Thorbecke, Alex Wilkins stolen,
    /// among the round's locations (Alex Wilkins first at seed 22, Count
    /// Zaroff's cancel at the hunt's burn at seed 108).
    random_games_with_twda_round_29b_hold_invariants_and_replay: Fixture {
        slice: &[
            "High Museum of Art, Atlanta",
            "Storm Sewers",
            "Elysium: The Arboretum",
            "Powerbase: Chicago",
            "Nocturn Theater",
            "Al's Army Apparatus",
            "Hostile Takeover",
            "Malkavian Prank",
            "Bounty",
            "Minor Boon",
            "Arms Dealer",
            "Veles' Hunt",
            "Scourge",
            "Charming Lobby",
            "Haymaker",
            "Backstep",
            "Wooden Stake",
            "Bang Nakh — Tiger's Claws",
            "Deflection",
            "Conditioning",
        ],
        covers: &[
            "play:Veles' Hunt",
            "play:Al's Army Apparatus",
            "play:Nocturn Theater",
            "meet_as",
            "ability:Elysium: The Arboretum",
            "ability:Powerbase: Chicago",
            "ability:Nocturn Theater",
            "ability:Al's Army Apparatus",
            "ability:Ankou, The",
            "ability:Bernard, the Scourge",
            "ability:Count Zaroff",
            "ability:Don Caravelli",
            "ability:Gotsdam, The Tired Warrior",
            "ability:Gustav Breidenstein",
            "ability:Miguel Cordovera",
            "ability:Montecalme",
            "ability:Sergei Voshkov, The Eye",
            "ability:Talbot",
            "ability:Themistocles",
            "ability:William Thorbecke",
            "ability:Baron Dieudonne",
            "ability:Alex Wilkins",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Ankou, The",
                    "Bernard, the Scourge",
                    "Count Zaroff",
                    "Vidal Jarbeaux",
                    "Johannes Castelein",
                    "Carlak",
                    "Gotsdam, The Tired Warrior",
                    "Talbot",
                    "Zelios",
                    "Themistocles",
                    "Tryphosa",
                    "Miguel Cordovera",
                    "Mictlantecuhtli",
                    "Hiram \"Hide\" DeVries",
                    "Kalila",
                    "Keller Thiel",
                    "Don Caravelli",
                    "Gustav Breidenstein",
                    "Montecalme",
                    "Sergei Voshkov, The Eye",
                    "William Thorbecke",
                    "Baron Dieudonne",
                    "Alex Wilkins",
                ],
            );
        },
        seeds: 310,
        ..BASE
    };
    /// Round 25 (slice 16ak): Ebony Kingdom's Orun and Aye and the cards
    /// built on them, played by Laibon.
    random_games_with_twda_round_25a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Orun",
            "Aye",
            "Brutal Influence",
            "Bestial Vengeance",
            "Blood Shield",
            "Familial Bond",
            "Kuta",
            "Jua Vema",
            "Invoke Poison Glands",
            "Savannah Runner",
            "Neebi",
            "Taming the Beast",
            "Make an Example",
            "Exile",
            "Well-Marked",
            "Supernatural Resistance",
            "Devil-Channel: Feet",
            "Taking the Skin: Vulture",
            // Partners: a retainer for Bestial Vengeance, strikes to meet.
            "Raven Spy",
            "Body Flare",
        ],
        covers: &[
            "play:Orun",
            "play:Aye",
            "play:Brutal Influence",
            "play:Bestial Vengeance",
            "play:Savannah Runner",
            "play:Exile",
            "play:Invoke Poison Glands",
            "play:Familial Bond",
        ],
        setup: |e, _| {
            named(
                e,
                &["Fish", "Luanda Magere", "Ngozi Ekwensu", "Umdava"],
            );
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Laibon), 4);
        },
        seeds: 30,
        ..BASE
    };
    /// Round 25 (slice 16ak): the sets' vampires and their abilities, with
    /// the masters and allies of the sets.
    random_games_with_twda_round_25b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Mundane",
            "Pallid",
            "Transcendent Laibon",
            "Unholy Radiance",
            "Hiding in the Open",
            "Edge of the World",
            "Dusk Work",
            "Nkishi",
            "Bamba",
            "Mapatano Utando",
            "Despiral",
            "Reliquary: Trinket",
            "Ilomba",
            "Impundulu",
            "Tunnel Runner",
            "Ishtarri Warlord",
            "Guinea-Bissau Carnival",
            "Sense Vibrations",
            "Remnant of the Endless Storm",
        ],
        covers: &[
            "ability:Kyoko Shinsegawa",
            "ability:Mamadou Keita",
            "ability:Tyler",
            "ability:Kurt Densch",
            "ability:Undele",
            "ability:Maxwell",
            "play:Bamba",
            "play:Mundane",
            "play:Nkishi",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Kyoko Shinsegawa",
                    "Lucian, the Perfect",
                    "Rachel Brandywine",
                    "Tyler",
                    "Undele",
                    "Mamadou Keita",
                    "Kurt Densch",
                    "Victorine Lafourcade",
                    "Marlena",
                    "Lucas Halton",
                    "Maxwell",
                    "Virstania, The Great Mother",
                ],
            );
        },
        seeds: 30,
        ..BASE
    };
    /// Round 24 (slice 16aj): the sets' combat, bleed and equip cards, with
    /// strikes, hunts and diablerie to meet them.
    random_games_with_twda_round_24a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Necrosis",
            "Shoulder Drop",
            "Baseball Bat",
            "Anonymous Freight",
            "Inevitability of the Void",
            "Unleash the Hounds",
            "Keystone Kine",
            "Enrage",
            "Liquefy the Mortal Coil",
            "Touch of Pain",
            "Sanguinary Wind",
            // A diablerie in combat, its blood hunt with the combat
            // suspended (rules-qa 113.10).
            "Amaranth",
            // Partners: strikes and equipment to play.
            "Body Flare",
            "Kevlar Vest",
            "Deflection",
        ],
        covers: &[
            "play:Necrosis",
            "play:Baseball Bat",
            "play:Anonymous Freight",
            "play:Enrage",
            "play:Amaranth",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Hagar Stone",
                    "Topaz",
                    "Jack Drake",
                    "Calvin Cleaver",
                    "Marie-Pierre",
                ],
            );
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Anarch), 4);
        },
        seeds: 30,
        ..BASE
    };
    /// Round 24 (slice 16aj): the sets' politics, masters and combat-entry
    /// cards.
    random_games_with_twda_round_24b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Exclusion Principle",
            "Tribunal Judgment",
            "Framing an Ancient Grudge",
            "Blind Spot",
            "Blood Turnip",
            "Haven Hunting",
            "Framing, The",
            "Follow the Blood",
            "Power of All",
            "No Confidence",
            "Prison of the Mind",
            "Eccentric Billionaire",
        ],
        covers: &[
            "play:Exclusion Principle",
            "play:Blood Turnip",
            "play:Haven Hunting",
        ],
        setup: |e, _| {
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Anarch), 4);
        },
        seeds: 30,
        ..BASE
    };
    /// Round 23 (slice 16ai): The Unaligned's combat and bleed cards, Gift
    /// of Proteus and Nar-Sheptha, with strikes and stealth to meet them.
    random_games_with_twda_round_23a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Hall of Mirrors",
            "Blight",
            "Serpent's Numbing Kiss",
            "Steely Tenacity",
            "Suspension of Disbelief",
            "Ophidian Gaze",
            "Gift of Proteus",
            "Nar-Sheptha",
            // Partners: strikes Hall of Mirrors cancels, Protean cards for
            // the Gift, a redirect Suspension taxes.
            "Body Flare",
            "Wolf Claws",
            "Form of Mist",
            "Deflection",
        ],
        covers: &[
            "play:Hall of Mirrors",
            "play:Blight",
            "play:Serpent's Numbing Kiss",
            "play:Steely Tenacity",
            "play:Suspension of Disbelief",
            "play:Ophidian Gaze",
            "play:Gift of Proteus",
            "play:Nar-Sheptha",
            "ability:Glycon",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Delizbieta of the Dark Eyes",
                    "Count Jocalo",
                    "Rosa Hernández",
                    "Abid bin Haji, Scholar of Mirrors",
                    "Iago Castille",
                    "Legba",
                    "Art Morgan",
                    "Madeleine Giovanni",
                    "Glycon",
                    "Karmenita Yoryari",
                ],
            );
            per_seat(e, |c| c.sect == Some(zvtes::crypt::Sect::Anarch), 4);
        },
        seeds: 30,
        ..BASE
    };
    /// Round 23 (slice 16ai): The Unaligned's politics and masters, its
    /// Giovanni and Followers of Set, Vestgeir.
    random_games_with_twda_round_23b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Velvet Tongue",
            "Skaald",
            "From a Sinking Ship",
            "Conniver",
            "Weirding Stone",
            "In Memory of the Two Lands",
            "Funeral Wake",
            // Partners: a referendum to vote in, a mummy and a wraith, Auspex
            // cards for Rebekah.
            "Ancilla Empowerment",
            "Saatet-ta",
            "Screamer",
            "Eyes of Argus",
        ],
        covers: &[
            "play:Velvet Tongue",
            "play:Skaald",
            "play:From a Sinking Ship",
            "play:Conniver",
            "play:Weirding Stone",
            "play:In Memory of the Two Lands",
            "play:Funeral Wake",
            "ability:Enzo Giovanni, Pentex Board of Directors",
            "ability:Rebekah",
            "ability:Lupo Giovanni",
            "ability:Weirding Stone",
        ],
        setup: |e, _| {
            named(
                e,
                &[
                    "Legba",
                    "Elizabeth Dimitros",
                    "Enzo Giovanni, Pentex Board of Directors",
                    "Rebekah",
                    "Imanna",
                    "Vestgeir",
                    "Lupo Giovanni",
                    "Lisandro Giovanni",
                    "Rosa Hernández",
                    "Dr. Sutton Gassaway",
                    "Bez Dunsirn",
                ],
            );
        },
        seeds: 110,
        ..BASE
    };
    /// Round 36 (the 1994–2000 sets, Print on Demand): the combat cards,
    /// modifiers, reactions, allies, retainers and equipment, on the round's
    /// vampires A to K.
    random_games_with_twda_round_36a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Adaptability",
            "Arcanum Investigator",
            "Arms of the Abyss",
            "Bastard Sword",
            "Blood Brother Ambush",
            "Blood of Acid",
            "Bloodform",
            "Body of Sun",
            "Bruisers, The",
            "Call the Lamprey",
            "Cardinal Sin: Failure of Mission",
            "Chainsaw",
            "Channeling the Beast",
            "Conflict of Interests",
            "Crimson Sentinel, The",
            "Dartmoor, England",
            "Deadliest Sin, The",
            "Eyes of the Dead",
            "Eyes of the Night",
            "Eyes of the Serpent",
            "Fade from View",
            "Faithful Servant",
            "Fire in the Blood",
            "Fleshcraft",
            "Fortune Teller",
            "Gargoyle Slave",
            "Ghouled Street Thug",
            "Goth Band",
            "Growing Fury",
            "Guardian Ghoul",
            "Immaculate Vitae",
            "Innocent Bystander",
            "Inveraray, Scotland",
            "Jackal",
            "Kherebutu",
            "Lyndhurst Estate, New York",
            "Machine Blitz",
            "Mehemet of the Ahl-i-Batin",
            "Mercy for the Weak",
            "Mistaken Identity",
            "Movement of the Mind",
            "Mummify",
            "Nosferatu Putrescence",
            "Open Grate",
            "Order of Hermes Cabal",
            "Outcast Mage",
            "Primal Instincts",
            "Quick Exit",
            "Reform Body",
            "Reliquary: Shango Remains",
            "RPG Launcher",
            "Sacré-Cœur Cathedral, France",
            "Scapelli, The Family \"Mechanic\"",
            "Shackles of Enkidu",
            "Shade",
            "Shadow of the Wolf",
            "Tara, The Hollow One",
            "Twisting the Knife",
            "Up Yours!",
            "Walk through Arcadia",
            "Walks-With-Might",
            "Weakness",
            "Well-Aimed Car",
            "Werewolf Pack",
        ],
        extra: &["OBF"],
        covers: &[
            "play:Adaptability",
            "play:Arcanum Investigator",
            "play:Arms of the Abyss",
            "play:Bastard Sword",
            "play:Blood Brother Ambush",
            "play:Blood of Acid",
            "play:Bloodform",
            "play:Body of Sun",
            "play:Bruisers, The",
            "play:Call the Lamprey",
            "play:Chainsaw",
            "play:Channeling the Beast",
            "play:Crimson Sentinel, The",
            "play:Dartmoor, England",
            "play:Deadliest Sin, The",
            "play:Eyes of the Night",
            "play:Eyes of the Serpent",
            "play:Fade from View",
            "play:Faithful Servant",
            "play:Fire in the Blood",
            "play:Fleshcraft",
            "play:Fortune Teller",
            "play:Gargoyle Slave",
            "play:Ghouled Street Thug",
            "play:Goth Band",
            "play:Growing Fury",
            "play:Guardian Ghoul",
            "play:Immaculate Vitae",
            "play:Innocent Bystander",
            "play:Inveraray, Scotland",
            "play:Jackal",
            "play:Kherebutu",
            "play:Lyndhurst Estate, New York",
            "play:Machine Blitz",
            "play:Mehemet of the Ahl-i-Batin",
            "play:Mercy for the Weak",
            "play:Mistaken Identity",
            "play:Movement of the Mind",
            "play:Mummify",
            "play:Nosferatu Putrescence",
            "play:Open Grate",
            "play:Order of Hermes Cabal",
            "play:Outcast Mage",
            "play:Primal Instincts",
            "play:Quick Exit",
            "play:Reform Body",
            "play:Reliquary: Shango Remains",
            "play:RPG Launcher",
            "play:Sacré-Cœur Cathedral, France",
            "play:Scapelli, The Family \"Mechanic\"",
            "play:Shackles of Enkidu",
            "play:Shade",
            "play:Shadow of the Wolf",
            "play:Tara, The Hollow One",
            "play:Twisting the Knife",
            "play:Up Yours!",
            "play:Walk through Arcadia",
            "play:Walks-With-Might",
            "play:Werewolf Pack",
            "ability:Amelia",
            "ability:Aurora Van Brande, Paladin",
            "ability:Bronwen",
            "ability:Dominique",
            "ability:Ellen Fence, the Tracker",
            "ability:Huang, Blood Cultist",
            "ability:Idalia, Prophet of Guadalajara",
            "ability:Jacko",
            // (Not reached within 230 seeds, each a rare pairing: Cardinal
            // Sin, a titled Sabbat blocking an untitled one; Conflict of
            // Interests, two vampires of a clan in one referendum; Eyes of the
            // Dead, a diablerie blocked; Weakness, a Discipline master on the
            // opposing vampire; Well-Aimed Car, long range after round one.)
        ],
        setup: |e, _| {
            by_id(e, &ROUND_36A_VAMPIRES);
            // The clans and Disciplines the slice's cards need, a seat each.
            for d in ["ser", "nec", "qui"] {
                per_seat(e, |c| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d)), 4);
            }
            for clan in ["Tremere antitribu", "Giovanni", "Toreador antitribu"] {
                per_seat(e, |c| c.clan == clan, 4);
            }
            // Machine Blitz needs an opposing weapon with regular damage.
            for s in 0..e.state.seats.len() {
                let m = e.state.minions_of(SeatId(s as u8)).next();
                if let Some(m) = m {
                    common::in_play(e, s as u8, ".44 Magnum", Some(m));
                }
            }
        },
        seeds: 240,
        ..BASE
    };
    /// Round 36: the actions, masters and political actions, on the round's
    /// vampires L to Z.
    random_games_with_twda_round_36b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Aggressive Tactics",
            "Artistically Inept",
            "Bestial Visage",
            "Beyond Reproach",
            "Blood Siege",
            "Brujah Frenzy",
            "Carrion Coffin",
            "Children of Osiris",
            "Code of Milan Suspended",
            "Consanguineous Condemnation",
            "Convergence",
            "Corruption's Purge",
            "Crusade: Atlanta",
            "Crusade: Houston",
            "Crusade: Mexico City",
            "Cultivated Blood Shortage",
            "Death Pact",
            "Destructive Secrets",
            "Detection",
            "Gangrel Atavism",
            "Giovanni Discrimination",
            "Goodnight, Sweet Prince",
            "Hunt Club, The",
            "Imperial Decree",
            "Infamous Warlock",
            "Investiture",
            "Judgment: Death to the Brujah!",
            "Legacy of Pander",
            "Letter from Vienna",
            "Malkavian Derangement: Alternate Personality",
            "Malkavian Derangement: Paranoia",
            "Malkavian Seven Miseries, The",
            "Malkavian Time Auction",
            "Mark of the Damned",
            "Masochism",
            "Nosferatu Hosting",
            "Oath of Loyalty",
            "Obsession",
            "Out of Control",
            "Passion",
            "Père Lachaise, France",
            "Police Department",
            "Political Seizure",
            "Powerbase: New York",
            "Praxis Seizure: Amsterdam",
            "Praxis Seizure: Athens",
            "Praxis Seizure: Berlin",
            "Praxis Seizure: Brussels",
            "Praxis Seizure: Cairo",
            "Praxis Seizure: Dublin",
            "Praxis Seizure: Frankfurt",
            "Praxis Seizure: Geneva",
            "Praxis Seizure: Glasgow",
            "Praxis Seizure: Istanbul",
            "Praxis Seizure: London",
            "Praxis Seizure: Monaco",
            "Praxis Seizure: Paris",
            "Praxis Seizure: Stockholm",
            "Praxis Seizure: Venice",
            "Praxis Solomon",
            "Regaining the Upper Hand",
            "Regeneration",
            "Release of the Shackled Soul",
            "Screw the Masquerade!",
            "Shadow Twin",
            "Shock Troops",
            "Summon the Abyss",
            "Thanks for the Donation",
            "Tradition Upheld",
            "Tragic Love Affair",
            "Treaty of Laibach",
            "Treaty of Tyre Enforced",
            "Triole's Revenge",
            "Twisted Forest",
            "Unacceptable Appearance",
            "Vaulderie",
            "Vicissitude Poisoning",
            "Wave of Insanity",
            "Whispers of the Nictuku",
            "Wrath of the Inner Circle",
        ],
        extra: &["OBF"],
        covers: &[
            "play:Aggressive Tactics",
            "play:Artistically Inept",
            "play:Bestial Visage",
            "play:Beyond Reproach",
            "play:Blood Siege",
            "play:Brujah Frenzy",
            "play:Carrion Coffin",
            "play:Children of Osiris",
            "play:Code of Milan Suspended",
            "play:Consanguineous Condemnation",
            "play:Corruption's Purge",
            "play:Crusade: Atlanta",
            "play:Crusade: Houston",
            "play:Crusade: Mexico City",
            "play:Cultivated Blood Shortage",
            "play:Death Pact",
            "play:Destructive Secrets",
            "play:Detection",
            "play:Gangrel Atavism",
            "play:Giovanni Discrimination",
            "play:Goodnight, Sweet Prince",
            "play:Hunt Club, The",
            "play:Imperial Decree",
            "play:Infamous Warlock",
            "play:Investiture",
            "play:Judgment: Death to the Brujah!",
            "play:Legacy of Pander",
            "play:Letter from Vienna",
            "play:Malkavian Derangement: Alternate Personality",
            "play:Malkavian Derangement: Paranoia",
            "play:Malkavian Seven Miseries, The",
            "play:Malkavian Time Auction",
            "play:Mark of the Damned",
            "play:Masochism",
            "play:Nosferatu Hosting",
            "play:Oath of Loyalty",
            "play:Obsession",
            "play:Out of Control",
            "play:Passion",
            "play:Père Lachaise, France",
            "play:Police Department",
            "play:Political Seizure",
            "play:Powerbase: New York",
            "play:Praxis Seizure: Amsterdam",
            "play:Praxis Seizure: Athens",
            "play:Praxis Seizure: Berlin",
            "play:Praxis Seizure: Brussels",
            "play:Praxis Seizure: Cairo",
            "play:Praxis Seizure: Dublin",
            "play:Praxis Seizure: Frankfurt",
            "play:Praxis Seizure: Geneva",
            "play:Praxis Seizure: Glasgow",
            "play:Praxis Seizure: Istanbul",
            "play:Praxis Seizure: London",
            "play:Praxis Seizure: Monaco",
            "play:Praxis Seizure: Paris",
            "play:Praxis Seizure: Stockholm",
            "play:Praxis Seizure: Venice",
            "play:Praxis Solomon",
            "play:Regaining the Upper Hand",
            "play:Regeneration",
            "play:Screw the Masquerade!",
            "play:Shadow Twin",
            "play:Shock Troops",
            "play:Summon the Abyss",
            "play:Thanks for the Donation",
            "play:Tradition Upheld",
            "play:Tragic Love Affair",
            "play:Treaty of Laibach",
            "play:Treaty of Tyre Enforced",
            "play:Triole's Revenge",
            "play:Twisted Forest",
            "play:Unacceptable Appearance",
            "play:Vaulderie",
            "play:Vicissitude Poisoning",
            "play:Wave of Insanity",
            "play:Whispers of the Nictuku",
            "ability:Lambach",
            "ability:Salinger",
            // (Not reached within 300 seeds, each a rare pairing: Convergence,
            // a Pander uncontrolled beside a ready one; Release of the
            // Shackled Soul, Necromancy against a prey's ally or retainer;
            // Wrath of the Inner Circle, an Inner Circle caller and a ready
            // justicar.)
        ],
        setup: |e, _| {
            by_id(e, &ROUND_36B_VAMPIRES);
            // The clans and Disciplines the slice's cards need, a seat each.
            per_seat(e, |c| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case("nec")), 4);
            for clan in ["Pander", "Caitiff", "Tremere antitribu"] {
                per_seat(e, |c| c.clan == clan, 4);
            }
        },
        seeds: 330,
        ..BASE
    };
    /// Round 37 (the promo-only cards): the equipment, masters, titles and
    /// Lay Low, with the anarchs, Sabbat, Camarilla elders and capacity-1
    /// vampires they need.
    random_games_with_twda_round_37a_hold_invariants_and_replay: Fixture {
        slice: &[
            "Cloak of the Abalone",
            "Crusade: Aragon",
            "House of Sorrow",
            "Imperator",
            "Inceptor",
            "Lay Low",
            "Marrakesh Codex, The",
            "Vessel",
            "Dreams of the Sphinx",
            "Information Highway",
            "Blood Doll",
            "Torn Signpost",
            "Immortal Grapple",
            "Social Charm",
            "Majesty",
            "Freak Drive",
            "Kine Resources Contested",
        ],
        extra: &["OBF"],
        covers: &[
            "play:Cloak of the Abalone",
            "play:Crusade: Aragon",
            "play:House of Sorrow",
            "play:Imperator",
            "play:Inceptor",
            "play:Lay Low",
            "play:Marrakesh Codex, The",
            "ability:House of Sorrow",
            "ability:Marrakesh Codex, The",
        ],
        setup: |e, _| {
            use zvtes::crypt::Sect;
            by_id(e, &[200875]);
            per_seat(e, |c| c.sect == Some(Sect::Sabbat), 4);
            per_seat(e, |c| c.sect == Some(Sect::Anarch), 4);
            per_seat(e, |c| c.sect == Some(Sect::Camarilla) && c.capacity >= 8, 4);
            per_seat(e, |c| c.capacity == 1 && !c.imbued, 1);
        },
        seeds: 30,
        ..BASE
    };
    /// Round 37: the paths, Rogue, Rubicon, Salt of Thoth, Sound of a
    /// Breaking Oath and Subdued by the Blood, with the diableries they
    /// follow: young vampires beside torpid elders.
    random_games_with_twda_round_37b_hold_invariants_and_replay: Fixture {
        slice: &[
            "Path of the Void",
            "Rogue",
            "Rubicon",
            "Salt of Thoth",
            "Sound of a Breaking Oath",
            "Subdued by the Blood",
            "Powerbase: Montreal",
            "Far Mastery",
            "Torn Signpost",
            "Immortal Grapple",
            "Social Charm",
            "Freak Drive",
            "Majesty",
            "Blood Doll",
        ],
        extra: &["OBF"],
        covers: &[
            "play:Path of the Void",
            "play:Rogue",
            "play:Rubicon",
            "play:Salt of Thoth",
            "play:Sound of a Breaking Oath",
            "play:Subdued by the Blood",
            "ability:Path of the Void",
            "ability:Rogue",
            "ability:Salt of Thoth",
        ],
        setup: |e, _| {
            per_seat(e, |c| c.clan == "Tremere", 4);
            per_seat(e, |c| c.capacity <= 2 && !c.imbued, 2);
            // Elders in torpor, more than twice a young diablerist's
            // capacity.
            let elders: Vec<u16> = (0..CRYPT.len() as u16)
                .filter(|&c| CRYPT[c as usize].capacity >= 9 && absent(e, c))
                .take(4)
                .collect();
            for (s, &card) in elders.iter().enumerate() {
                e.add_minion(SeatId(s as u8), card, 2, true);
            }
        },
        seeds: 30,
        ..BASE
    };
}
