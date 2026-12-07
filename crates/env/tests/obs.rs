//! Observations (`zvtes_env::obs`, DESIGN §5): the encoding of a request reads
//! only what the deciding seat may know — it equals the encoding of the
//! same request from the seat's legal view — and every pointer names a
//! token or carries an identity. Games from the opening (bots and random seats) and the fuzz
//! tables (`common::tables`, random play). `OBS_STATS=1` prints the largest
//! token and option counts met. `V2` is `V1` plus its ash heap and event
//! tokens, and the history it reads holds only public choices. `V3` is
//! `V2` with its deck tokens apart and the others' face-down uncontrolled
//! vampires gone, pointers following. `V4` is `V3` plus a token per card
//! revealed to all (`Engine::reveals`), of a type `V3` never uses.

#[path = "../../engine/tests/common/mod.rs"]
mod common;

use common::tables::{table, ALLY_SLICE, PRECON_SLICE, SLICE};
use zvtes::agent::{Agent, RandomLegal};
use zvtes::decision::{ActionKind, Choice};
use zvtes::game::{Engine, Step};
use zvtes::library::{CardType, LIBRARY};
use zvtes::profile;
use zvtes_env::bots::{Scripted, Style};
use zvtes_env::context;
use zvtes_env::mech;
use zvtes_env::obs::{
    encode, encode_critic, Obs, Version, T_ACTION_CARD, T_ASH, T_CONTEXT, T_DECK, T_EVENT, T_HAND,
    T_MINION, T_REFERENDUM, T_REVEAL, T_SEAT, T_SLOT, V_CRYPT, V_HIDDEN, V_LIBRARY,
};

const DECISION_BUDGET: u64 = 100_000;

/// Options whose first pointer must name a token.
fn names_a_token(c: &Choice) -> bool {
    !matches!(
        c,
        Choice::Pass
            | Choice::BurnEdge
            | Choice::BurnPool
            | Choice::SetX(_)
            | Choice::FindCard(_)
            | Choice::TakeFrom { .. }
            | Choice::AshVampire(_)
            | Choice::DrawLibrary
            | Choice::PayRescue { .. }
            | Choice::CastEdge { .. }
            | Choice::CastCardVote { .. }
            | Choice::CastGrantedVotes { .. }
            | Choice::ChooseClan(_)
            | Choice::DrawCrypt
            | Choice::HandStrike
            | Choice::UseManeuver
            | Choice::UsePress
            | Choice::UsePrevent
            | Choice::PayBlockToll
            | Choice::PayToCancel
            | Choice::StrikeCombatEnds
            | Choice::RoundStrike { at: None }
            | Choice::TakeDamageAfterResolution
            | Choice::TorporAfterResolution
            | Choice::CommittedStrike
            | Choice::EmployFromHand { .. }
            | Choice::ContinueAction
            | Choice::GainStrength
            | Choice::BurnBloodToAvoid
            | Choice::Diablerise
            | Choice::CancelCombat
    )
}

fn check(o: &Obs, req: &zvtes::decision::DecisionRequest, what: &str) {
    let n = o.tok_ids.len() as i32;
    for t in &o.tok_ids {
        assert!(
            t[2..].iter().all(|&p| (0..=n).contains(&p)),
            "{what}: token {t:?}"
        );
    }
    let mode_len = mech::mode_mech().len() as i32;
    assert_eq!(o.opt_ids.len(), req.options.len());
    for (ids, c) in o.opt_ids.iter().zip(&req.options) {
        assert!(
            ids[2..5].iter().all(|&p| (0..=n).contains(&p)),
            "{what}: {c:?}"
        );
        assert!(
            (0..mode_len).contains(&ids[5]),
            "{what}: mode_id {} out of range for {c:?}",
            ids[5]
        );
        // A card or minion out of play names no token but keeps its
        // identity.
        assert!(
            !names_a_token(c) || ids[2] > 0 || ids[1] > 0,
            "{what}: {c:?} names nothing"
        );
        if let Choice::Play { actor: Some(_), .. } = c {
            assert!(ids[3] > 0, "{what}: {c:?} actor");
        }
    }
}

#[derive(Default)]
struct Stats {
    tokens: usize,
    tokens_v2: usize,
    tokens_v3: usize,
    options: usize,
    samples: usize,
    strikes: usize,
    rushes: usize,
}

/// `V2` without its ash heap and event tokens is `V1`: they come after
/// every token a pointer names, before the context token.
fn extends_v1(v1: &Obs, v2: &Obs, what: &str) {
    let added = |t: &[i32; 4]| t[0] == T_ASH || t[0] >= T_EVENT;
    let keep: Vec<usize> = (0..v2.tok_ids.len())
        .filter(|&i| !added(&v2.tok_ids[i]))
        .collect();
    let first = v2
        .tok_ids
        .iter()
        .position(added)
        .unwrap_or(v2.tok_ids.len());
    assert!(
        keep.iter().all(|&i| i < first || i == v2.tok_ids.len() - 1),
        "{what}: added tokens before the context"
    );
    let ids: Vec<_> = keep.iter().map(|&i| v2.tok_ids[i]).collect();
    let f: Vec<_> = keep.iter().map(|&i| v2.tok_f[i]).collect();
    let n = v1.tok_ids.len();
    assert!(ids[..n - 1] == v1.tok_ids[..n - 1], "{what}: tokens");
    assert!(ids[n - 1] == v1.tok_ids[n - 1], "{what}: context");
    assert!(f == v1.tok_f, "{what}: features");
    assert!(
        v2.opt_ids == v1.opt_ids && v2.opt_f == v1.opt_f,
        "{what}: options"
    );
}

/// `V3` is `V2` with its deck tokens in `deck_ids` and its face-down
/// slots gone (none with `omniscient`), pointers to them 0 and the others
/// following; the same features but the seat and context tokens' (the
/// face-down counters, the transfers left).
fn lightens_v2(v2: &Obs, v3: &Obs, omniscient: bool, what: &str) {
    let deck: Vec<usize> = (0..v2.tok_ids.len())
        .filter(|&i| v2.tok_ids[i][0] == T_DECK)
        .collect();
    assert!(
        deck.iter()
            .map(|&i| v2.tok_ids[i])
            .eq(v3.deck_ids.iter().copied())
            && deck
                .iter()
                .map(|&i| v2.tok_f[i])
                .eq(v3.deck_f.iter().copied()),
        "{what}: deck"
    );
    let gone = |t: &[i32; 4]| t[0] == T_DECK || (t[0] == T_SLOT && t[1] == V_HIDDEN);
    assert!(
        !omniscient
            || v2
                .tok_ids
                .iter()
                .all(|t| !(t[0] == T_SLOT && t[1] == V_HIDDEN))
    );
    let mut map = vec![0i32; v2.tok_ids.len() + 1];
    let mut k = 0;
    for (i, t) in v2.tok_ids.iter().enumerate() {
        if !gone(t) {
            k += 1;
            map[i + 1] = k;
        }
    }
    assert_eq!(k as usize, v3.tok_ids.len(), "{what}: token count");
    let moved = |ids: &[i32]| -> Vec<i32> {
        ids.iter()
            .enumerate()
            .map(|(j, &p)| {
                if (2..5).contains(&j) {
                    map[p as usize]
                } else {
                    p
                }
            })
            .collect()
    };
    let kept = (0..v2.tok_ids.len()).filter(|&i| !gone(&v2.tok_ids[i]));
    for (i, j) in kept.zip(0..) {
        let (a, b) = (v2.tok_ids[i], v3.tok_ids[j]);
        // An event's pointer may have named a face-down slot: now 0.
        assert!(moved(&a) == b, "{what}: token {a:?} → {b:?}");
        if a[0] != T_SEAT && a[0] != T_CONTEXT {
            assert!(v2.tok_f[i] == v3.tok_f[j], "{what}: features of {a:?}");
        }
    }
    for (a, b) in v2.opt_ids.iter().zip(&v3.opt_ids) {
        assert!(moved(a) == b.to_vec(), "{what}: option {a:?} → {b:?}");
    }
    assert!(v2.opt_f == v3.opt_f, "{what}: option features");
}

/// `V4` is `V3` with a token per reveal the engine keeps, oldest first,
/// just before the context token; `V3` has none of their type.
fn reveals_on_v3(v3: &Obs, v4: &Obs, e: &Engine, what: &str) {
    assert!(
        v3.tok_ids.iter().all(|t| t[0] != T_REVEAL),
        "{what}: the reveal type in V3"
    );
    let n = v3.tok_ids.len() - 1;
    let k = e.reveals.len();
    assert_eq!(v4.tok_ids.len(), n + k + 1, "{what}: token count");
    assert!(
        v4.tok_ids[..n] == v3.tok_ids[..n] && v4.tok_f[..n] == v3.tok_f[..n],
        "{what}: V3's tokens"
    );
    for (t, (_, r)) in v4.tok_ids[n..n + k].iter().zip(&e.reveals) {
        let id = if r.crypt { V_CRYPT } else { V_LIBRARY } + r.card as i32;
        assert!(*t == [T_REVEAL, id, 0, 0], "{what}: {t:?} for {r:?}");
    }
    assert!(
        v4.tok_ids[n + k] == v3.tok_ids[n] && v4.tok_f[n + k] == v3.tok_f[n],
        "{what}: context"
    );
    assert!(
        (&v4.opt_ids, &v4.opt_f, &v4.deck_ids, &v4.deck_f, &v4.ctx)
            == (&v3.opt_ids, &v3.opt_f, &v3.deck_ids, &v3.deck_f, &v3.ctx),
        "{what}: options, deck and context"
    );
}

fn game(what: &str, mut e: Engine, agents: &mut [Box<dyn Agent>], stats: &mut Stats) {
    while let Step::Decision(req) = e.run() {
        assert!(e.decisions < DECISION_BUDGET, "{what}: decision budget");
        let seeing = encode(&e, &req, Version::V1);
        let seeing_v2 = encode(&e, &req, Version::V2);
        let what = format!("{what}, decision {}", e.decisions);
        check(&seeing, &req, &what);
        check(&seeing_v2, &req, &what);
        extends_v1(&seeing, &seeing_v2, &what);
        let seeing_v3 = encode(&e, &req, Version::V3);
        check(&seeing_v3, &req, &what);
        // The seats' context: every version alike, one slot a seat.
        assert!(
            seeing.ctx == seeing_v3.ctx && seeing.ctx.len() == context::LEN,
            "{what}"
        );
        for (k, &present) in seeing.ctx.iter().enumerate().take(context::SLOTS) {
            assert!(
                present == (k < e.state.seats.len()) as u8 as f32,
                "{what}: slot {k}"
            );
        }
        lightens_v2(&seeing_v2, &seeing_v3, false, &what);
        let seeing_v4 = encode(&e, &req, Version::V4);
        check(&seeing_v4, &req, &what);
        reveals_on_v3(&seeing_v3, &seeing_v4, &e, &what);
        let seeing_v5 = encode(&e, &req, Version::V5);
        check(&seeing_v5, &req, &what);
        let seeing_v6 = encode(&e, &req, Version::V6);
        check(&seeing_v6, &req, &what);
        assert!(
            seeing_v6.tok_ids.iter().all(|t| t[0] != T_ASH),
            "{what}: V6 pools T_ASH out of attention"
        );
        assert_eq!(
            seeing_v6.seat_ctx.len(),
            e.state.seats.len(),
            "{what}: V6 seat_ctx"
        );
        assert_eq!(
            seeing_v6.obs_mech.len(),
            e.state.seats.len(),
            "{what}: V6 obs_mech"
        );
        let ctx_tok = seeing_v6.tok_f.last().expect("context token");
        assert_eq!(ctx_tok[34], 0.0, "{what}: V6 policy never sees turns_left");
        assert_eq!(
            ctx_tok[35], 0.0,
            "{what}: V6 policy never sees near_timeout"
        );
        let critic_v6 = encode_critic(&e, &req, Version::V6);
        check(&critic_v6, &req, &what);
        assert!(
            critic_v6.tok_ids.iter().all(|t| t[0] != T_ASH),
            "{what}: V6 critic pools T_ASH out of attention"
        );
        assert_eq!(
            critic_v6.seat_ctx, seeing_v6.seat_ctx,
            "{what}: V6 seat_ctx public"
        );
        assert_eq!(
            critic_v6.obs_mech, seeing_v6.obs_mech,
            "{what}: V6 obs_mech public"
        );
        assert_eq!(
            critic_v6.ash_ids, seeing_v6.ash_ids,
            "{what}: V6 ash_ids public"
        );
        lightens_v2(
            &encode_critic(&e, &req, Version::V2),
            &encode_critic(&e, &req, Version::V3),
            true,
            &what,
        );
        stats.tokens_v3 = stats.tokens_v3.max(seeing_v3.tok_ids.len());
        if e.decisions.is_multiple_of(2) {
            let mut view = e.clone();
            view.state = e.state.legal_view(req.seat);
            assert!(
                encode(&view, &req, Version::V1) == seeing,
                "{what}: {:?}",
                req.window
            );
            assert!(encode(&view, &req, Version::V3) == seeing_v3, "{what}: V3");
            assert!(encode(&view, &req, Version::V4) == seeing_v4, "{what}: V4");
            assert!(encode(&view, &req, Version::V5) == seeing_v5, "{what}: V5");
            assert!(encode(&view, &req, Version::V6) == seeing_v6, "{what}: V6");
            assert!(
                encode(&view, &req, Version::V2) == seeing_v2,
                "{what}: {:?}",
                req.window
            );
            stats.samples += 1;
        }
        stats.tokens = stats.tokens.max(seeing.tok_ids.len());
        stats.tokens_v2 = stats.tokens_v2.max(seeing_v2.tok_ids.len());
        stats.options = stats.options.max(seeing.opt_ids.len());
        let i = agents[req.seat.index()].decide(&e, &req);
        // The history keeps the public choices only, a played card by
        // its identity.
        let before = e.history.clone();
        let profiles = e.profiles.clone();
        let serial = e.state.action_serial;
        let choice = req.options[i];
        // What the profile should count, read apart from it.
        let rush = zvtes::profile::rush(&e, req.seat, &choice).is_some();
        let combat_card = matches!(choice, Choice::Play { card, .. }
            if LIBRARY[e.playable_card(req.seat, card) as usize].types.first() == Some(&CardType::Combat));
        let played = match choice {
            Choice::Play { card, .. }
            | Choice::Discard(card)
            | Choice::BurnForVote { card, .. } => Some(e.playable_card(req.seat, card)),
            _ => None,
        };
        e.choose(i);
        if zvtes::game::public_choice(&choice) {
            let ev = e.history.back().expect("an event");
            assert!(
                ev.seat == req.seat && ev.choice == choice && ev.card == played,
                "{what}: {ev:?}"
            );
        } else {
            assert!(e.history == before, "{what}: {choice:?} recorded");
            // The Pass settling an action's terms declares it: its
            // Actions count, public then, follows that Pass.
            let declared = e.state.action_serial != serial;
            let unseen = |p: &[profile::Profile]| -> Vec<_> {
                p.iter()
                    .map(|p| {
                        let mut c = p.counts;
                        if declared {
                            c[profile::Count::Actions as usize] = 0;
                        }
                        c
                    })
                    .collect()
            };
            assert!(
                unseen(&e.profiles) == unseen(&profiles),
                "{what}: {choice:?} counted"
            );
        }
        // A seat's profile counts its blocks, bleeds, strikes, rushes and
        // combat cards played, one each.
        let mut counted = vec![];
        match choice {
            Choice::DeclareBlock { .. } => counted.push(profile::Count::Blocks),
            Choice::TakeAction {
                action: ActionKind::Bleed,
                ..
            } => counted.push(profile::Count::Bleeds),
            Choice::HandStrike | Choice::RoundStrike { .. } | Choice::CommittedStrike => {
                counted.push(profile::Count::Strikes);
                stats.strikes += 1;
            }
            _ => {}
        }
        if rush {
            counted.push(profile::Count::Rushes);
            stats.rushes += 1;
        }
        if combat_card {
            counted.push(profile::Count::PlaysCombat);
        }
        for k in counted {
            let (was, now) = (
                profiles[req.seat.index()].get(k),
                e.profiles[req.seat.index()].get(k),
            );
            assert!(now == was + 1, "{what}: {k:?}");
        }
    }
}

fn random(seed: u64, n: usize) -> Vec<Box<dyn Agent>> {
    (0..n)
        .map(|s| -> Box<dyn Agent> { Box::new(RandomLegal::new(seed * 10 + s as u64)) })
        .collect()
}

#[test]
fn observations_read_only_the_legal_view() {
    type Job = (String, Engine, Vec<Box<dyn Agent>>);
    let mut jobs: Vec<Job> = Vec::new();
    for seed in 0..12u64 {
        // Precon games: two bots, two random seats.
        let e = Engine::new(seed, 4);
        let mut agents = random(seed, 4);
        agents[0] = Box::new(Scripted::new(Style::AggroBleed, seed));
        agents[2] = Box::new(Scripted::new(Style::Wall, seed));
        jobs.push((format!("precon {seed}"), e, agents));
    }
    for seed in 0..6u64 {
        for (name, e) in [
            ("midgame", table(seed, SLICE, &[])),
            ("precon table", table(seed, PRECON_SLICE, &["OBF"])),
            ("ally table", table(seed, ALLY_SLICE, &[])),
        ] {
            let n = e.state.seats.len();
            jobs.push((format!("{name} {seed}"), e, random(seed, n)));
        }
    }
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(jobs.len().max(1));
    let queue = std::sync::Mutex::new(jobs);
    let parts: Vec<Stats> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut local = Stats::default();
                    loop {
                        let job = queue.lock().unwrap().pop();
                        let Some((what, e, mut agents)) = job else {
                            break;
                        };
                        game(&what, e, &mut agents, &mut local);
                    }
                    local
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut stats = Stats::default();
    for p in parts {
        stats.samples += p.samples;
        stats.tokens = stats.tokens.max(p.tokens);
        stats.tokens_v2 = stats.tokens_v2.max(p.tokens_v2);
        stats.tokens_v3 = stats.tokens_v3.max(p.tokens_v3);
        stats.options = stats.options.max(p.options);
        stats.strikes += p.strikes;
        stats.rushes += p.rushes;
    }
    // The games reach what the profile counts.
    assert!(
        stats.strikes > 0 && stats.rushes > 0,
        "strikes {}, rushes {}",
        stats.strikes,
        stats.rushes
    );
    if std::env::var("OBS_STATS").is_ok() {
        eprintln!(
            "{} samples; at most {} tokens ({} in V2, {} in V3), {} options",
            stats.samples, stats.tokens, stats.tokens_v2, stats.tokens_v3, stats.options
        );
    }
}

/// A banished created vampire (Childe of the Revolution) sits in its
/// uncontrolled slot with no crypt card (`CREATED`): its token is its card's
/// identity, the same to every seat.
#[test]
fn a_banished_created_vampire_is_its_card() {
    use zvtes::crypt::Sect;
    use zvtes::ids::{MinionId, SeatId};
    use zvtes::state::{
        find_card, find_library, Banished, CardId, Minion, MinionKind, UncontrolledSlot, CREATED,
    };
    use zvtes_env::obs::{T_SLOT, V_LIBRARY};
    let mut e = Engine::bare(2);
    e.add_minion(SeatId(0), find_card("Nayarana"), 3, false);
    e.add_minion(SeatId(0), find_card("Mithras"), 3, false);
    let childe = find_library("Childe of the Revolution");
    let kind = MinionKind::Created {
        card: childe,
        id: CardId(0),
        clan: Some("Brujah"),
        sect: Sect::Anarch,
        born: &zvtes::state::NEWBORN,
    };
    e.state.minions.push(Minion {
        in_play: false,
        ..Minion::new(SeatId(1), kind, 1)
    });
    e.state.seats[1].uncontrolled.push(UncontrolledSlot {
        card: CREATED,
        copy: Default::default(),
        counters: 1,
        banished: Some(Banished {
            minion: MinionId(e.state.minions.len() as u32 - 1),
            cards: Vec::new(),
        }),
    });
    let Step::Decision(req) = e.run() else {
        panic!("a decision")
    };
    let o = encode(&e, &req, Version::V1);
    let slot = o.tok_ids.iter().find(|t| t[0] == T_SLOT).expect("the slot");
    assert_eq!(slot[1], V_LIBRARY + childe as i32);
}

/// The critic's encoding adds every other hand and turns the others'
/// face-down uncontrolled vampires face up; the policy's is its prefix
/// otherwise unchanged in count of visible tokens.
#[test]
fn the_critic_sees_every_hand_and_uncontrolled_vampire() {
    let mut e = Engine::new(3, 4);
    let Step::Decision(req) = e.run() else {
        panic!("a decision")
    };
    let (seen, all) = (
        encode(&e, &req, Version::V1),
        encode_critic(&e, &req, Version::V1),
    );
    let hands = |o: &Obs| o.tok_ids.iter().filter(|t| t[0] == T_HAND).count();
    let others: usize = e
        .state
        .seats
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != req.seat.index())
        .map(|(_, s)| s.hand.len())
        .sum();
    assert_eq!(hands(&all), hands(&seen) + others);
    let hidden_slots = |o: &Obs| {
        o.tok_ids
            .iter()
            .filter(|t| t[0] == T_SLOT && t[1] == V_HIDDEN)
            .count()
    };
    assert!(hidden_slots(&seen) > 0);
    assert_eq!(hidden_slots(&all), 0);
}

/// The viewer's own library and crypt are encoded by contents — a token
/// per card with its copies — and never by order; no other seat's are.
#[test]
fn the_viewer_sees_what_remains_of_their_library_and_crypt() {
    let mut e = Engine::new(3, 4);
    let Step::Decision(req) = e.run() else {
        panic!("a decision")
    };
    let seen = encode(&e, &req, Version::V1);
    let seat = &e.state.seats[req.seat.index()];
    let mut expected = std::collections::BTreeMap::new();
    for &c in &seat.library {
        *expected.entry(V_LIBRARY + c as i32).or_insert(0u32) += 1;
    }
    for &c in &seat.crypt {
        *expected.entry(V_CRYPT + c as i32).or_insert(0u32) += 1;
    }
    let deck: std::collections::BTreeMap<i32, u32> = seen
        .tok_ids
        .iter()
        .zip(&seen.tok_f)
        .filter(|(t, _)| t[0] == T_DECK)
        .map(|(t, f)| (t[1], (f[17] * 10.0).round() as u32))
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(deck, expected);
    // Another order of the same cards: the same observation.
    let seat = &mut e.state.seats[req.seat.index()];
    seat.library.reverse();
    seat.crypt.reverse();
    assert!(encode(&e, &req, Version::V1) == seen);
}

/// A political referendum names its card, its terms (points on the seat
/// tokens) and the votes cast so far: a voter can weigh what passes.
#[test]
fn a_referendum_shows_its_card_terms_and_votes() {
    use common::{alloc, expect, hand, pick, play, votes};
    use zvtes::decision::WindowLabel;
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library};
    let mut e = Engine::bare(3);
    let alexa = e.add_minion(SeatId(0), find_card("Alexa Draper"), 5, false);
    e.add_minion(SeatId(0), find_card("Mateo García"), 2, false);
    let kevin = e.add_minion(SeatId(1), find_card("Kevin Jackson"), 5, false);
    e.add_minion(SeatId(2), find_card("Lenny Burkhead"), 4, false);
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    e.state.turn = 4;
    hand(&mut e, 0, &["Kine Resources Contested"]);
    pick(&mut e, play(0, 0, alexa));
    expect(&mut e, SeatId(0), WindowLabel::ReferendumTerms);
    pick(&mut e, alloc(0, 0));
    expect(&mut e, SeatId(0), WindowLabel::ReferendumTerms);
    pick(&mut e, alloc(1, 3));
    expect(&mut e, SeatId(0), WindowLabel::ReferendumPolling);
    pick(&mut e, votes(alexa, true));
    // Seat 1 polls next: 3 points on it, 1 on seat 2, 2 votes for so far.
    let req = loop {
        let Step::Decision(r) = e.run() else {
            panic!("a decision")
        };
        if r.seat == SeatId(1) && r.options.contains(&votes(kevin, false)) {
            break r;
        }
        e.choose(0);
    };
    let o = encode(&e, &req, Version::V1);
    let refs: Vec<_> = (0..o.tok_ids.len())
        .filter(|&i| o.tok_ids[i][0] == T_REFERENDUM)
        .collect();
    assert_eq!(refs.len(), 1);
    let kine = find_library("Kine Resources Contested") as i32;
    assert_eq!(o.tok_ids[refs[0]][1], V_LIBRARY + kine);
    let f = &o.tok_f[refs[0]];
    assert!(
        f.iter().any(|&x| (x - 2.0 / 5.0).abs() < 1e-6),
        "2 votes for"
    );
    // Seat tokens in relative order from seat 1: itself 3 points, seat 2
    // 1 point, seat 0 none.
    let seats: Vec<_> = (0..o.tok_ids.len())
        .filter(|&i| o.tok_ids[i][0] == T_SEAT)
        .collect();
    let (me, next, caller) = (&o.tok_f[seats[0]], &o.tok_f[seats[1]], &o.tok_f[seats[2]]);
    let diff: Vec<usize> = (0..me.len())
        .filter(|&j| me[j] == 3.0 / 5.0 && next[j] == 1.0 / 5.0 && caller[j] == 0.0)
        .collect();
    assert!(!diff.is_empty(), "the allocation is on the seat tokens");
}

/// A card revealed to all reaches every seat's `V4` encoding: Gathii's
/// top card, seen by the Methuselah he bleeds, as the host tells it.
#[test]
fn every_seat_sees_a_card_revealed() {
    use common::{action, pick, plain, until};
    use zvtes::cards::{AbilitySource, Target};
    use zvtes::decision::WindowLabel;
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library};
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    let gathii = e.add_minion(SeatId(0), find_card("Gathii"), 4, false);
    e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let top = find_library("Conditioning");
    e.state.seats[0].library.push(top);
    common::fill_hand(&mut e, 0);
    pick(&mut e, action(gathii, ActionKind::Bleed));
    pick(
        &mut e,
        Choice::UseAbility {
            source: AbilitySource::Vampire(gathii),
            ability: 0,
            actor: None,
            target: Target::None,
        },
    );
    let req = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
    let o = encode(&e, &req, Version::V4);
    let seen: Vec<_> = (o.tok_ids.iter().zip(&o.tok_f))
        .filter(|(t, _)| t[0] == T_REVEAL)
        .collect();
    assert_eq!(seen.len(), 1);
    let (t, f) = seen[0];
    assert_eq!(t[1], V_LIBRARY + top as i32);
    // Gathii's Methuselah, one seat on from the viewer.
    assert_eq!(f[1], 1.0);
}

#[test]
fn v6_exposes_action_card_live_stats_ash_pooling_and_critic_clock() {
    use common::{hand, pick, play, until};
    use zvtes::decision::WindowLabel;
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library, UncontrolledSlot};
    let mut e = Engine::bare(3);
    e.time_limit = 60;
    e.state.turn = 52;
    let stan = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    let mad = e.add_minion(SeatId(1), find_card("Madison"), 6, false);
    let _ = mad;
    let gov = find_library("Govern the Unaligned");
    let cond = find_library("Conditioning");
    e.state.seats[0].ash.extend([cond, cond]);
    e.state.seats[1].library.extend([gov; 12]);
    e.state.seats[2].library.extend([cond; 12]);
    e.state.seats[0].uncontrolled.push(UncontrolledSlot {
        card: find_card("Stanislava"),
        copy: Default::default(),
        counters: 11,
        banished: None,
    });
    hand(&mut e, 0, &["Govern the Unaligned"]);
    let req0 = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let v6_pre = encode(&e, &req0, Version::V6);
    assert!(v6_pre.tok_ids.iter().all(|t| t[0] != T_ASH));
    assert!(
        v6_pre.ash_ids.contains(&[0, V_LIBRARY + cond as i32, 2]),
        "ash_ids packs [rel_seat, vocab_id, copies]"
    );
    // Own duplicate unique Stanislava in uncontrolled slot: self_dup=1.
    let slot_i = v6_pre
        .tok_ids
        .iter()
        .position(|t| t[0] == T_SLOT)
        .expect("slot token");
    assert_eq!(v6_pre.tok_f[slot_i][8], 1.0, "self_unique_dup");
    assert_eq!(
        v6_pre.tok_f[slot_i][7], 0.0,
        "cannot influence duplicate unique"
    );
    // Stanislava T_MINION exposes live votes (4/4 = 1.0) and strength (2/6).
    let stan_i = v6_pre
        .tok_ids
        .iter()
        .position(|t| t[0] == T_MINION && t[1] == V_CRYPT + find_card("Stanislava") as i32)
        .expect("stanislava minion");
    assert_eq!(v6_pre.tok_f[stan_i][9], 1.0, "live_votes = 4 / 4");
    // Govern in hand is playable by ready Stanislava ([DOM]).
    let hand_i = v6_pre
        .tok_ids
        .iter()
        .position(|t| t[0] == T_HAND && t[1] == V_LIBRARY + gov as i32)
        .expect("govern in hand");
    assert_eq!(v6_pre.tok_f[hand_i][6], 1.0, "playable_by_ready");
    // Play Govern [dom] -> T_ACTION_CARD appears for seat 1's block window.
    pick(&mut e, play(0, 0, stan));
    let req_blk = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
    let v6_blk = encode(&e, &req_blk, Version::V6);
    let ac = v6_blk
        .tok_ids
        .iter()
        .find(|t| t[0] == T_ACTION_CARD)
        .expect("T_ACTION_CARD emitted while action card in flight");
    assert_eq!(ac[1], V_LIBRARY + gov as i32);
    // Critic sees turns_left = (60-52)/90, near_timeout = 1, seat 1 deck.
    let crit = encode_critic(&e, &req_blk, Version::V6);
    let cf = crit.tok_f.last().expect("context");
    assert!((cf[34] - 8.0 / 90.0).abs() < 1e-6, "critic turns_left");
    assert_eq!(cf[35], 1.0, "critic near_timeout (rem=8 <= 10)");
    assert!(
        crit.deck_ids
            .iter()
            .any(|d| d[2] == 0 && d[1] == V_LIBRARY + gov as i32),
        "critic deck_ids tagged with rel_seat 0"
    );
    assert!(
        crit.deck_ids
            .iter()
            .any(|d| d[2] == 1 && d[1] == V_LIBRARY + cond as i32),
        "critic deck_ids includes opponent seat tagged with rel_seat 1"
    );
}
