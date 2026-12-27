//! Every option of every decision has its own key (docs/protocol.md §7),
//! and no choice is offered twice (one card reachable from two windows):
//! what lets a record read by choice on a later engine. Random games on
//! the shipped decks, every seat answered at random, keys by the engine's
//! copies (as records name them).

use std::collections::HashMap;

use zvtes::agent::RandomLegal;
use zvtes::game::{Engine, Step};
use zvtes_host::describe::{key, EngineNames};

fn catalog() -> &'static [(String, zvtes_api::DeckList)] {
    static CATALOG: std::sync::OnceLock<Vec<(String, zvtes_api::DeckList)>> =
        std::sync::OnceLock::new();
    CATALOG.get_or_init(zvtes_host::catalog)
}

fn engine(seed: u64) -> Engine {
    let decks = catalog();
    let resolved: Vec<_> = (0..4)
        .map(|i| {
            zvtes_host::deck::resolve(0, &decks[(seed as usize + i * 3) % decks.len()].1)
                .expect("a shipped deck")
        })
        .collect();
    let lists: Vec<_> = resolved
        .iter()
        .map(|d| (d.crypt.as_slice(), d.library.as_slice()))
        .collect();
    Engine::with_lists(seed, &lists)
}

fn quick() -> bool {
    std::env::var_os("ZVTEST_QUICK").is_some()
}

#[test]
fn two_options_of_a_decision_never_share_a_key_and_name_what_they_are_about() {
    use zvtes::decision::{ActionKind, Choice as C};
    let default = if quick() { 24 } else { 60 };
    let seeds: u64 = std::env::var("HOST_SEEDS").map_or(default, |s| s.parse().unwrap());
    let kept = [108, 274].into_iter().filter(|&s| s > seeds);
    let jobs: Vec<u64> = (1..=seeds).chain(kept).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(jobs.len().max(1));
    let parts: Vec<(usize, usize, HashMap<String, usize>)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let (mut decisions, mut checked) = (0usize, 0usize);
                    let mut by_kind: HashMap<String, usize> = HashMap::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&seed) = jobs.get(i) else {
                            break;
                        };
                        let mut e = engine(seed);
                        let mut agent = RandomLegal::new(seed);
                        for _ in 0..20_000 {
                            match e.run() {
                                Step::Over(_) => break,
                                Step::Decision(req) => {
                                    decisions += 1;
                                    let keys: Vec<_> = req
                                        .options
                                        .iter()
                                        .map(|c| key(&e, &req, c, &EngineNames))
                                        .collect();
                                    for (i, a) in keys.iter().enumerate() {
                                        *by_kind.entry(format!("{:?}", a.kind)).or_default() += 1;
                                        for (j, b) in keys.iter().enumerate().skip(i + 1) {
                                            assert!(
                                                req.options[i] != req.options[j],
                                                "seed {seed}, {:?}: {:?} offered twice",
                                                req.window,
                                                req.options[i]
                                            );
                                            assert!(
                                                a != b,
                                                "seed {seed}, {:?}: options {i} {:?} and {j} {:?} share {a:?}",
                                                req.window,
                                                req.options[i],
                                                req.options[j]
                                            );
                                        }
                                        let c = &req.options[i];
                                        let k = a;
                                        let complete = match *c {
                                            C::Play { .. } => k.card.is_some() && k.mode.is_some(),
                                            C::UseAbility { .. } => {
                                                (k.card.is_some() || k.minion.is_some())
                                                    && k.ability.is_some()
                                            }
                                            C::TakeAction { action, .. } => {
                                                k.actor.is_some()
                                                    && k.action.is_some()
                                                    && (action != ActionKind::Bleed
                                                        || k.target.is_some())
                                            }
                                            C::ResolvePrinted { .. }
                                            | C::BurnBloodFrom { .. }
                                            | C::DeclareBlock { .. }
                                            | C::ChooseMinion(_)
                                            | C::BurnBloodForIntercept { .. }
                                            | C::UnlockForBlood { .. }
                                            | C::UnlockInfernal { .. }
                                            | C::BurnCorruptionToFail { .. }
                                            | C::BurnCorruptionToUnlock { .. }
                                            | C::CastVotes { .. } => k.minion.is_some(),
                                            C::Transfer { .. }
                                            | C::Withdraw { .. }
                                            | C::InfluenceOut { .. }
                                            | C::Merge { .. } => k.slot.is_some(),
                                            C::Slot(_) => k.slot.is_some() || k.value.is_some(),
                                            C::HandStrike
                                            | C::UseManeuver
                                            | C::UsePress
                                            | C::UsePrevent
                                            | C::StrikeCombatEnds
                                            | C::CommittedStrike
                                            | C::GainStrength
                                            | C::EndCombat
                                            | C::CancelCombat
                                            | C::RoundStrike { .. }
                                            | C::ContinueAction
                                            | C::TakeDamageAfterResolution
                                            | C::TorporAfterResolution => k.actor.is_some(),
                                            C::Diablerise => {
                                                k.actor.is_some() && k.minion.is_some()
                                            }
                                            C::Discard(_)
                                            | C::Bottom(_)
                                            | C::BurnForVote { .. }
                                            | C::FindCard(_)
                                            | C::TakeFrom { .. }
                                            | C::ResolveRider { .. }
                                            | C::BurnInPlay { .. }
                                            | C::TakeEquipment { .. }
                                            | C::ChooseCard(_)
                                            | C::BurnWeaponStrike { .. }
                                            | C::DrawStored { .. }
                                            | C::AshVampire(_)
                                            | C::EmployFromHand { .. } => k.card.is_some(),
                                            C::Version { .. } => {
                                                k.card.is_some() && k.mode.is_some()
                                            }
                                            C::SetX(_) | C::PayRescue { .. } => k.amount.is_some(),
                                            C::AllocateTo { .. } | C::AllocateToCard { .. } => {
                                                k.target.is_some() && k.amount.is_some()
                                            }
                                            C::ChooseSeat(_) => k.target.is_some(),
                                            C::FollowPath { .. } | C::MeetAs { .. } => {
                                                k.minion.is_some() && k.value.is_some()
                                            }
                                            C::ChooseClan(_)
                                            | C::ChooseCircle(_)
                                            | C::ChooseDiscipline(_) => k.value.is_some(),
                                            C::CastEdge { .. }
                                            | C::CastCardVote { .. }
                                            | C::CastGrantedVotes { .. } => k.favor.is_some(),
                                            C::PayContest(_) | C::YieldContest(_) => {
                                                k.minion.is_some() || k.card.is_some()
                                            }
                                            C::Pass
                                            | C::BurnEdge
                                            | C::WithdrawFromGame
                                            | C::SkipTurn
                                            | C::BurnPool
                                            | C::DrawLibrary
                                            | C::DrawCrypt
                                            | C::PayBlockToll
                                            | C::PayToCancel
                                            | C::BurnBloodToAvoid => true,
                                        };
                                        assert!(
                                            complete,
                                            "seed {seed}, {:?}: {c:?} keyed as {k:?}",
                                            req.window
                                        );
                                        checked += 1;
                                    }
                                    let pick = agent.choose(&req);
                                    e.choose(pick);
                                }
                            }
                        }
                    }
                    (decisions, checked, by_kind)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let decisions: usize = parts.iter().map(|p| p.0).sum();
    let checked: usize = parts.iter().map(|p| p.1).sum();
    let mut by_kind: HashMap<String, usize> = HashMap::new();
    for (_, _, m) in parts {
        for (k, v) in m {
            *by_kind.entry(k).or_default() += v;
        }
    }
    assert!(decisions > 10_000, "{decisions} decisions");
    assert!(checked > 10_000, "{checked} options");
    eprintln!("{decisions} decisions, {} option kinds", by_kind.len());
}

/// A card found by name says where it is (docs/protocol.md §7 `zone`):
/// the library, hand or ash heap of the seat it is taken from, the card
/// in it; none only for a card named without taking it (Master:
/// Discipline) or one stored on a card. A library search, the seat's own
/// ash heap and another seat's (Trochomancy) are each met; a deeper
/// sweep's seed kept: Undele's referendum naming its caller's ash heap
/// cards (129); and a card looked at on top of the library taken to hand,
/// Scrounging's, added to the Trochomancy deck (the catalog deals none).
#[test]
fn a_found_card_names_the_zone_it_is_in() {
    use zvtes::decision::Choice;
    use zvtes::draws::Interrupt;
    use zvtes_api::ids::Zone;
    let default = if quick() { 12 } else { 60 };
    let extra = if quick() { 8 } else { 12 };
    let seeds: u64 = std::env::var("HOST_SEEDS").map_or(default, |s| s.parse().unwrap());
    // Another seat's ash heap: Trochomancy's, added to a deck with
    // Necromancy.
    let nec = |id: &String| {
        zvtes::crypt::CRYPT.iter().any(|c| {
            c.id.to_string() == *id && c.disciplines.iter().any(|d| d.eq_ignore_ascii_case("nec"))
        })
    };
    let mut troch = catalog()
        .iter()
        .find(|(_, d)| d.keys().any(nec))
        .expect("a deck with Necromancy")
        .1
        .clone();
    *troch.entry("102026".into()).or_default() += 8;
    let mut scrounge = troch.clone();
    *scrounge.entry("101700".into()).or_default() += 8;
    let troch = zvtes_host::deck::resolve(0, &troch).expect("Trochomancy's deck");
    let scrounge = zvtes_host::deck::resolve(0, &scrounge).expect("Scrounging's deck");
    let lists = vec![(troch.crypt.as_slice(), troch.library.as_slice()); 4];
    let scrounging = vec![(scrounge.crypt.as_slice(), scrounge.library.as_slice()); 4];
    let kept = [129].into_iter().filter(|&s| s > seeds);
    let deck = (seeds + 1..=seeds + extra).map(|s| (s, 1u8));
    let scrounged = (seeds + extra + 1..=seeds + 2 * extra).map(|s| (s, 2u8));
    let jobs: Vec<(u64, u8)> = (1..=seeds)
        .chain(kept)
        .map(|s| (s, 0u8))
        .chain(deck)
        .chain(scrounged)
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(jobs.len().max(1));
    let parts: Vec<_> = std::thread::scope(|sc| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| {
                    let mut met: HashMap<(Zone, bool), usize> = HashMap::new();
                    let mut looked = 0usize;
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&(seed, kind)) = jobs.get(i) else {
                            break;
                        };
                        let mut e = match kind {
                            1 => Engine::with_lists(seed, &lists),
                            2 => Engine::with_lists(seed, &scrounging),
                            _ => engine(seed),
                        };
                        let mut agent = RandomLegal::new(seed);
                        for _ in 0..20_000 {
                            match e.run() {
                                Step::Over(_) => break,
                                Step::Decision(req) => {
                                    for c in &req.options {
                                        let Choice::FindCard(card) = *c else {
                                            continue;
                                        };
                                        let k = key(&e, &req, c, &EngineNames);
                                        let named = matches!(
                                            e.interrupt(),
                                            Some(
                                                Interrupt::NameMasterDiscipline { .. }
                                                    | Interrupt::StoredToLibraryTop { .. }
                                            )
                                        ) || e.play_terms().is_some_and(names_a_card);
                                        let Some(z) = k.zone else {
                                            assert!(
                                                named,
                                                "seed {seed}, {:?}: {c:?} without its zone",
                                                req.window
                                            );
                                            continue;
                                        };
                                        let s = &e.state.seats[z.seat as usize];
                                        let cards = match z.zone {
                                            Zone::Library => &s.library,
                                            Zone::Hand => &s.hand,
                                            Zone::AshHeap => &s.ash,
                                            Zone::Research => &s.research,
                                            other => {
                                                panic!("seed {seed}: {c:?} found in {other:?}")
                                            }
                                        };
                                        assert!(
                                            cards.contains(&card),
                                            "seed {seed}, {:?}: {c:?} not in {z:?}",
                                            req.window
                                        );
                                        *met.entry((z.zone, z.seat == req.seat.0)).or_default() +=
                                            1;
                                        looked += usize::from(matches!(
                                            e.interrupt(),
                                            Some(Interrupt::LookedToHand { .. })
                                        ));
                                    }
                                    let pick = agent.choose(&req);
                                    e.choose(pick);
                                }
                            }
                        }
                    }
                    (met, looked)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut met: HashMap<(Zone, bool), usize> = HashMap::new();
    let mut looked = 0usize;
    for (m, l) in parts {
        for (k, v) in m {
            *met.entry(k).or_default() += v;
        }
        looked += l;
    }
    eprintln!("found cards by zone and own seat: {met:?}");
    for want in [
        (Zone::Library, true),
        (Zone::AshHeap, true),
        (Zone::AshHeap, false),
    ] {
        assert!(met.contains_key(&want), "{want:?} never met: {met:?}");
    }
    assert!(looked > 0, "no card looked at taken to hand");
}

/// A play's terms naming a card, taking none (Precision, Gramle).
fn names_a_card(p: &zvtes::cards::PlayCtx) -> bool {
    use zvtes::cards::Terms;
    matches!(
        zvtes::cards::lookup(p.card).and_then(|d| d.modes[p.mode as usize].terms),
        Some(Terms::AnyCardName | Terms::NameInPlayOrAsh)
    )
}

/// A pass on the seat's own block attempt says so (docs/protocol.md §7):
/// `block` with its minion's copy, the decline (`declines`) while short
/// of the stealth (rules-qa 82.1); every seat's, at random.
#[test]
fn a_pass_on_its_own_attempt_tells_it() {
    use zvtes::actions::ActionState;
    use zvtes::decision::{Choice, WindowLabel};
    use zvtes_api::option::EffectKind;
    use zvtes_host::describe::effects;
    let default = if quick() { 12 } else { 60 };
    let seeds: u64 = std::env::var("HOST_SEEDS").map_or(default, |s| s.parse().unwrap());
    let next = std::sync::atomic::AtomicU64::new(1);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(seeds.max(1) as usize);
    let parts: Vec<(usize, usize)> = std::thread::scope(|sc| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| {
                    let (mut short, mut meets) = (0usize, 0usize);
                    loop {
                        let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if seed > seeds {
                            break;
                        }
                        let mut e = engine(seed);
                        let mut agent = RandomLegal::new(seed);
                        for _ in 0..20_000 {
                            match e.run() {
                                Step::Over(_) => break,
                                Step::Decision(req) => {
                                    let a = e
                                        .action()
                                        .filter(|_| req.window == WindowLabel::ActionBlock);
                                    if let Some((a, ActionState::Attempt(m))) =
                                        a.map(|a| (a, a.state))
                                    {
                                        if e.state.minions[m.index()].owner == req.seat
                                            && req.options.contains(&Choice::Pass)
                                        {
                                            let declines =
                                                a.intercept_of(&e.state, m) < a.stealth(&e.state);
                                            let told =
                                                effects(&e, &req, &Choice::Pass, &EngineNames);
                                            let block =
                                                told.iter().find(|f| f.kind == EffectKind::Block);
                                            assert!(
                                                block.is_some_and(|f| f.copy.is_some()
                                                    && (f.detail.as_deref() == Some("declines"))
                                                        == declines),
                                                "seed {seed}: the pass on its own attempt told {told:?}"
                                            );
                                            *if declines { &mut short } else { &mut meets } += 1;
                                        }
                                    }
                                    let pick = agent.choose(&req);
                                    e.choose(pick);
                                }
                            }
                        }
                    }
                    (short, meets)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let short: usize = parts.iter().map(|p| p.0).sum();
    let meets: usize = parts.iter().map(|p| p.1).sum();
    eprintln!("passes on an own attempt: {short} short, {meets} meeting");
    assert!(short > 0 && meets > 0, "{short} short, {meets} meeting");
}

/// An ash heap's vampire names the ash heap it is in (docs/protocol.md §7):
/// superior Shroud of Decay removing cards from the prey's ash heap, its
/// vampires there offered as `ash_vampire` of the prey's seat (the owner's
/// playtest, 2026-10-25).
#[test]
fn an_ash_vampire_names_the_ash_heap_it_is_in() {
    use zvtes::cards::Target;
    use zvtes::crypt::CRYPT;
    use zvtes::decision::Choice;
    use zvtes::ids::SeatId;
    use zvtes::state::find_library;
    use zvtes_api::ids::Zone;
    let obl = CRYPT
        .iter()
        .position(|c| c.disciplines.contains(&"OBL") && !c.imbued)
        .expect("a superior Oblivion vampire") as u16;
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), obl, 5, false);
    e.add_minion(SeatId(0), 0, 4, false);
    e.add_minion(SeatId(1), 1, 5, false);
    e.state.seats[0].hand.push(find_library("Shroud of Decay"));
    for _ in 0..7 {
        e.state.seats[1].ash.push(find_library("Soak"));
    }
    e.state.seats[1].ash_crypt.push(2);
    let shroud = Choice::Play {
        card: 0,
        mode: 1,
        actor: Some(a),
        target: Target::Seat(SeatId(1)),
    };
    let mut met = 0;
    for _ in 0..40 {
        let Step::Decision(req) = e.run() else { break };
        for c in &req.options {
            if let Choice::AshVampire(_) = c {
                let z = key(&e, &req, c, &EngineNames).zone.expect("its zone");
                assert_eq!((z.seat, z.zone), (1, Zone::AshHeap), "{c:?}");
                met += 1;
            }
        }
        let i = req.options.iter().position(|o| *o == shroud).unwrap_or(0);
        e.choose(i);
        if met > 0 {
            break;
        }
    }
    assert!(met > 0, "the prey's ash heap vampire offered");
}

/// Victim of Habit names a card in the prey's ash heap: its key names the
/// prey's heap, not its player's (docs/protocol.md §7 `zone`; egress review,
/// 2026-11-14).
#[test]
fn victim_of_habit_names_the_preys_ash_heap() {
    use zvtes::cards::Target;
    use zvtes::decision::Choice;
    use zvtes::ids::SeatId;
    use zvtes::state::find_library;
    use zvtes_api::ids::Zone;
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), 0, 5, false);
    e.add_minion(SeatId(0), 1, 4, false);
    e.state.seats[0].hand.push(find_library("Victim of Habit"));
    // Two cards: a lone one is chosen unasked (elided).
    e.state.seats[1].ash.push(find_library("Soak"));
    e.state.seats[1].ash.push(find_library("Blood Doll"));
    let victim = Choice::Play {
        card: 0,
        mode: 0,
        actor: Some(a),
        target: Target::None,
    };
    let mut met = 0;
    for _ in 0..40 {
        let Step::Decision(req) = e.run() else { break };
        for c in &req.options {
            if let Choice::FindCard(_) = c {
                let z = key(&e, &req, c, &EngineNames).zone.expect("its zone");
                assert_eq!((z.seat, z.zone), (1, Zone::AshHeap), "{c:?}");
                met += 1;
            }
        }
        if met > 0 {
            break;
        }
        let i = req.options.iter().position(|o| *o == victim).unwrap_or(0);
        e.choose(i);
    }
    assert!(met > 0, "the prey's ash heap card offered");
}

/// Vestgeir's play from another Methuselah's ash heap names that heap,
/// not his player's (docs/protocol.md §8's `zone`).
#[test]
fn a_play_from_another_ash_heap_names_whose() {
    use zvtes::decision::Choice;
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library};
    use zvtes_api::ids::Zone;
    let mut e = Engine::bare(2);
    e.add_minion(SeatId(0), find_card("Vestgeir"), 10, false);
    e.add_minion(SeatId(0), 0, 4, false);
    e.add_minion(SeatId(1), 1, 4, false);
    e.state.seats[1]
        .ash
        .push(find_library("Ancilla Empowerment"));
    let Step::Decision(req) = e.run() else {
        panic!("a decision")
    };
    let from_ash = req
        .options
        .iter()
        .find(|c| matches!(c, Choice::Play { .. }))
        .expect("the play from seat 1's ash heap");
    let z = key(&e, &req, from_ash, &EngineNames)
        .zone
        .expect("its zone");
    assert_eq!((z.seat, z.zone), (1, Zone::AshHeap));
}

/// Answer `e` with the first of `wants` offered, else a pass or a hand
/// strike, until an option `found` takes is offered: that request and
/// option.
fn drive(
    e: &mut Engine,
    wants: &[zvtes::decision::Choice],
    found: impl Fn(&Engine, &zvtes::decision::Choice) -> bool,
) -> (zvtes::decision::DecisionRequest, zvtes::decision::Choice) {
    use zvtes::decision::Choice;
    for _ in 0..200 {
        let Step::Decision(req) = e.run() else {
            panic!("a decision")
        };
        if let Some(&c) = req.options.iter().find(|o| found(e, o)) {
            return (req, c);
        }
        let i = wants
            .iter()
            .find_map(|w| req.options.iter().position(|o| o == w))
            .or_else(|| {
                req.options
                    .iter()
                    .position(|o| matches!(o, Choice::Pass | Choice::HandStrike))
            })
            .unwrap_or(0);
        e.choose(i);
    }
    panic!("never offered")
}

/// Development's replacement taken from the research area is a
/// `find_card` key whose `zone` is the seat's `research` (docs/protocol.md
/// §8).
#[test]
fn a_replacement_from_research_names_the_research_area() {
    use zvtes::decision::Choice;
    use zvtes::ids::SeatId;
    use zvtes::state::find_library;
    use zvtes_api::ids::Zone;
    let mut e = Engine::bare(2);
    e.add_minion(SeatId(0), 0, 4, false);
    e.add_minion(SeatId(1), 1, 4, false);
    e.state.seats[0].hand.push(find_library("Development"));
    let deflection = find_library("Deflection");
    e.state.seats[0].research.push(deflection);
    e.state.seats[0].library.push(find_library("Soak"));
    e.at_master_phase();
    let play = Choice::Play {
        card: 0,
        mode: 0,
        actor: None,
        target: zvtes::cards::Target::None,
    };
    let (req, find) = drive(&mut e, &[play], |_, o| *o == Choice::FindCard(deflection));
    let z = key(&e, &req, &find, &EngineNames).zone.expect("its zone");
    assert_eq!((z.seat, z.zone), (0, Zone::Research));
}

/// The textless untitled vampire of `clan` with `disc`, capacity 4 or more.
fn textless_of(clan: &str, disc: &str) -> u16 {
    use zvtes::crypt::CRYPT;
    (0..CRYPT.len())
        .find(|&i| {
            let c = &CRYPT[i];
            c.clan == clan
                && c.capacity >= 4
                && !c.imbued
                && c.disciplines.iter().any(|d| d.eq_ignore_ascii_case(disc))
                && zvtes::cards::vampire(i as u16).is_none()
        })
        .expect("a textless vampire") as u16
}

/// Khazar's Diary raising another Methuselah's ash heap vampire: its
/// `ash_vampire` key names that heap (seat 2's), not its player's
/// (docs/protocol.md §7 `zone`; Z-engine's rule, docs/hazards.md "Cards").
#[test]
fn khazars_diary_names_the_ash_heap_it_raises_from() {
    use zvtes::cards::{AbilitySource, Target};
    use zvtes::decision::Choice;
    use zvtes::ids::SeatId;
    use zvtes::state::{find_library, CardId, CardInPlay};
    use zvtes_api::ids::Zone;
    let mut e = Engine::bare(3);
    let g = e.add_minion(SeatId(0), textless_of("Giovanni", "nec"), 4, false);
    e.add_minion(SeatId(0), 0, 4, false);
    e.add_minion(SeatId(1), 1, 4, false);
    e.add_minion(SeatId(2), 2, 4, false);
    // Two vampires: a lone one is named unasked (elided).
    e.state.seats[2].ash_crypt = vec![3, 4].into();
    let diary = find_library("Khazar's Diary (Endless Night)");
    e.state
        .cards
        .push(CardInPlay::new(diary, SeatId(0), None, 0));
    let d = CardId(e.state.cards.len() as u32 - 1);
    e.state.cards[d.index()].counters = 7;
    let raise = Choice::UseAbility {
        source: AbilitySource::Card(d),
        ability: 0,
        actor: Some(g),
        target: Target::None,
    };
    let (req, c) = drive(&mut e, &[raise], |_, o| matches!(o, Choice::AshVampire(_)));
    let z = key(&e, &req, &c, &EngineNames).zone.expect("its zone");
    assert_eq!((z.seat, z.zone), (2, Zone::AshHeap));
}

/// Luna Giovanni removing a political action card from another
/// Methuselah's ash heap, that heap picked first: the `find_card` key names
/// it (seat 1's), not her player's.
#[test]
fn luna_giovanni_names_the_ash_heap_she_removes_from() {
    use zvtes::cards::{AbilitySource, Target};
    use zvtes::crypt::{Sect, CRYPT};
    use zvtes::decision::Choice;
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library};
    use zvtes_api::ids::Zone;
    let camarilla = (0..CRYPT.len())
        .find(|&i| {
            CRYPT[i].sect == Some(Sect::Camarilla)
                && !CRYPT[i].imbued
                && zvtes::cards::vampire(i as u16).is_none()
        })
        .expect("a textless Camarilla vampire") as u16;
    let mut e = Engine::bare(2);
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    let caller = e.add_minion(SeatId(0), camarilla, 4, false);
    let luna = e.add_minion(SeatId(0), find_card("Luna Giovanni"), 4, false);
    e.state.minions[luna.index()].locked = true;
    e.add_minion(SeatId(1), 1, 4, false);
    e.state.seats[0]
        .ash
        .push(find_library("Autarkis Persecution"));
    // Two names in seat 1's heap: a lone one is found unasked (elided).
    e.state.seats[1]
        .ash
        .push(find_library("Autarkis Persecution"));
    e.state.seats[1]
        .ash
        .push(find_library("Kine Resources Contested"));
    e.state.seats[0]
        .hand
        .push(find_library("Kine Resources Contested"));
    let call = Choice::Play {
        card: 0,
        mode: 0,
        actor: Some(caller),
        target: Target::None,
    };
    let remove = Choice::UseAbility {
        source: AbilitySource::Vampire(luna),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    let (req, c) = drive(
        &mut e,
        &[call, remove, Choice::ChooseSeat(SeatId(1))],
        |e, o| matches!(o, Choice::FindCard(_)) && e.ability_terms().is_some(),
    );
    let z = key(&e, &req, &c, &EngineNames).zone.expect("its zone");
    assert_eq!((z.seat, z.zone), (1, Zone::AshHeap));
}

/// Precision names a card, taking none: its `find_card` keys carry no
/// `zone` (docs/protocol.md §7), not its player's ash heap.
#[test]
fn precision_names_a_card_in_no_zone() {
    use zvtes::cards::Target;
    use zvtes::crypt::CRYPT;
    use zvtes::decision::Choice;
    use zvtes::ids::SeatId;
    use zvtes::state::find_library;
    let cel = CRYPT
        .iter()
        .position(|c| c.disciplines.contains(&"cel") && !c.imbued)
        .expect("a Celerity vampire") as u16;
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), cel, 4, false);
    e.add_minion(SeatId(0), 0, 4, false);
    e.add_minion(SeatId(1), 1, 4, false);
    e.state.seats[0].hand.push(find_library("Precision"));
    let play = Choice::Play {
        card: 0,
        mode: 0,
        actor: Some(a),
        target: Target::Seat(SeatId(1)),
    };
    let (req, c) = drive(&mut e, &[play], |_, o| matches!(o, Choice::FindCard(_)));
    assert_eq!(key(&e, &req, &c, &EngineNames).zone, None);
}

/// Brainwash names a slot of its player's prey's uncontrolled region: each
/// slot option's key points into the prey's region, not the player's
/// (docs/protocol.md §7 `slot`; `Terms::PreySlot`).
#[test]
fn brainwash_names_the_preys_uncontrolled_slots() {
    use zvtes::cards::Target;
    use zvtes::copies::{CopyId, Untracked};
    use zvtes::decision::Choice;
    use zvtes::ids::SeatId;
    use zvtes::state::{find_library, UncontrolledSlot};
    let mut e = Engine::bare(2);
    e.add_minion(SeatId(0), 0, 4, false);
    e.add_minion(SeatId(1), 1, 4, false);
    for seat in &mut e.state.seats {
        for card in [2, 3] {
            seat.uncontrolled.push(UncontrolledSlot {
                card,
                copy: Untracked(CopyId::NONE),
                counters: 2,
                banished: None,
            });
        }
    }
    e.state.seats[0].hand.push(find_library("Brainwash"));
    e.at_master_phase();
    let brainwash = Choice::Play {
        card: 0,
        mode: 0,
        actor: None,
        target: Target::None,
    };
    let (req, _) = drive(&mut e, &[brainwash], |_, c| matches!(c, Choice::Slot(_)));
    let slots: Vec<_> = req
        .options
        .iter()
        .filter(|c| matches!(c, Choice::Slot(_)))
        .map(|c| key(&e, &req, c, &EngineNames).slot.expect("its slot"))
        .collect();
    assert_eq!(slots.len(), 2);
    assert!(slots.iter().all(|s| s.seat == 1), "{slots:?}");
}

/// Mikael Birkholm playing the first aim card found in his library
/// (`LIBRARY_PLAY`): its `play` key names his `library` (`Zone::Library`).
#[test]
fn a_play_from_library_names_the_library_zone() {
    use zvtes::cards::{AbilitySource, Target};
    use zvtes::decision::{ActionKind, Choice};
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library, CardId, CardInPlay};
    use zvtes_api::ids::Zone;
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), find_card("Mikael Birkholm"), 6, false);
    e.add_minion(SeatId(0), 0, 4, false);
    let z = e.add_minion(SeatId(1), 1, 6, false);
    e.add_minion(SeatId(1), 2, 4, false);
    let magnum = find_library(".44 Magnum");
    e.state
        .cards
        .push(CardInPlay::new(magnum, SeatId(0), Some(a), 0));
    let magnum_id = CardId(e.state.cards.len() as u32 - 1);
    // Two retainers so Target Retainer offers multiple targets (no elision).
    for name in ["Raven Spy", "J. S. Simmons, Esq."] {
        e.state
            .cards
            .push(CardInPlay::new(find_library(name), SeatId(1), Some(z), 0));
    }
    // Fill seat 0's hand (+1 hand size) so Target Retainer stays in library.
    let soak = find_library("Soak");
    for _ in 0..8 {
        e.state.seats[0].hand.push(soak);
    }
    e.state.seats[0]
        .library
        .push(find_library("Target Retainer"));
    let bleed = Choice::TakeAction {
        minion: a,
        action: ActionKind::Bleed,
        target: None,
    };
    let block = Choice::DeclareBlock { minion: z };
    let shoot = Choice::UseAbility {
        source: AbilitySource::Card(magnum_id),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    let mikael = Choice::UseAbility {
        source: AbilitySource::Vampire(a),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    let (req, _) = drive(&mut e, &[bleed, block, shoot, mikael], |e, o| {
        matches!(o, Choice::Play { card, .. }
            if e.virtual_hand(SeatId(0))
                .get(*card as usize)
                .and_then(|&(_, f)| f)
                == Some(zvtes::state::LIBRARY_PLAY))
    });
    let plays: Vec<_> = req
        .options
        .iter()
        .filter(|c| matches!(c, Choice::Play { .. }))
        .collect();
    assert_eq!(plays.len(), 3);
    for c in plays {
        let z = key(&e, &req, c, &EngineNames).zone.expect("library zone");
        assert_eq!((z.seat, z.zone), (0, Zone::Library));
    }
}
