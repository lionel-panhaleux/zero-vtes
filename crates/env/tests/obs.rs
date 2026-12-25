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
    let moved4 = |ids: [i32; 4]| -> [i32; 4] {
        [ids[0], ids[1], map[ids[2] as usize], map[ids[3] as usize]]
    };
    let moved6 = |ids: [i32; 6]| -> [i32; 6] {
        [
            ids[0],
            ids[1],
            map[ids[2] as usize],
            map[ids[3] as usize],
            map[ids[4] as usize],
            ids[5],
        ]
    };
    let kept = (0..v2.tok_ids.len()).filter(|&i| !gone(&v2.tok_ids[i]));
    for (i, j) in kept.zip(0..) {
        let (a, b) = (v2.tok_ids[i], v3.tok_ids[j]);
        // An event's pointer may have named a face-down slot: now 0.
        assert!(moved4(a) == b, "{what}: token {a:?} → {b:?}");
        if a[0] != T_SEAT && a[0] != T_CONTEXT {
            assert!(v2.tok_f[i] == v3.tok_f[j], "{what}: features of {a:?}");
        }
    }
    for (&a, &b) in v2.opt_ids.iter().zip(&v3.opt_ids) {
        assert!(moved6(a) == b, "{what}: option {a:?} → {b:?}");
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
            seeing_v6
                .tok_f
                .iter()
                .all(|f| f[64..].iter().all(|&x| x == 0.0))
                && seeing_v6
                    .opt_f
                    .iter()
                    .all(|f| f[20..].iter().all(|&x| x == 0.0)),
            "{what}: V6 leaves V7 slots zero"
        );
        let seeing_v7 = encode(&e, &req, Version::V7);
        check(&seeing_v7, &req, &what);
        let critic_v7 = encode_critic(&e, &req, Version::V7);
        check(&critic_v7, &req, &what);
        let seeing_v8 = encode(&e, &req, Version::V8);
        check(&seeing_v8, &req, &what);
        assert!(
            seeing_v8
                .opt_f
                .iter()
                .all(|f| f[28..].iter().all(|&x| x == 0.0)),
            "{what}: V8 leaves V9 opt slots zero"
        );
        let critic_v8 = encode_critic(&e, &req, Version::V8);
        check(&critic_v8, &req, &what);
        let seeing_v9 = encode(&e, &req, Version::V9);
        check(&seeing_v9, &req, &what);
        assert!(
            seeing_v9.seat_ctx.iter().all(|sc| sc[73] == 0.0),
            "{what}: V9 leaves V10 seat_ctx[73] zero"
        );
        let critic_v9 = encode_critic(&e, &req, Version::V9);
        check(&critic_v9, &req, &what);
        let seeing_v10 = encode(&e, &req, Version::V10);
        check(&seeing_v10, &req, &what);
        let critic_v10 = encode_critic(&e, &req, Version::V10);
        check(&critic_v10, &req, &what);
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
        let view_stride = if std::env::var_os("ZVTEST_QUICK").is_some() {
            4
        } else {
            2
        };
        if e.decisions.is_multiple_of(view_stride) {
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
            assert!(encode(&view, &req, Version::V7) == seeing_v7, "{what}: V7");
            assert!(encode(&view, &req, Version::V8) == seeing_v8, "{what}: V8");
            assert!(encode(&view, &req, Version::V9) == seeing_v9, "{what}: V9");
            assert!(
                encode(&view, &req, Version::V10) == seeing_v10,
                "{what}: V10"
            );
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
    let quick = std::env::var_os("ZVTEST_QUICK").is_some();
    let precon_seeds = if quick { 4u64 } else { 12u64 };
    let table_seeds = if quick { 2u64 } else { 6u64 };
    type Job = (String, Engine, Vec<Box<dyn Agent>>);
    let mut jobs: Vec<Job> = Vec::new();
    for seed in 0..precon_seeds {
        // Precon games: two bots, two random seats.
        let e = Engine::new(seed, 4);
        let mut agents = random(seed, 4);
        agents[0] = Box::new(Scripted::new(Style::AggroBleed, seed));
        agents[2] = Box::new(Scripted::new(Style::Wall, seed));
        jobs.push((format!("precon {seed}"), e, agents));
    }
    for seed in 0..table_seeds {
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

#[test]
fn v7_exposes_roles_bleed_lethality_bounce_unlocked_and_open_block_reach() {
    use common::{hand, pick, play, until};
    use zvtes::cards::Target;
    use zvtes::decision::WindowLabel;
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library};
    use zvtes_env::obs::T_CARD;

    let mut e = Engine::bare(4);
    e.state.turn = 4;
    let stan = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    let m1a = e.add_minion(SeatId(1), find_card("Madison"), 6, false);
    let m1b = e.add_minion(SeatId(1), find_card("Anneke"), 10, false);
    let m2 = e.add_minion(SeatId(2), find_card("Theo Bell"), 6, false);
    let m3 = e.add_minion(SeatId(3), find_card("Malachi"), 4, false);
    // Put cards in play for seat 1 (prey) and seat 3 (predator).
    common::in_play_mode(&mut e, 1, "Haven Uncovered", Some(m1a), 0);
    common::in_play_mode(&mut e, 3, "Haven Uncovered", Some(m3), 0);
    // Stanislava (+2 bleed) + Govern [dom] (+2) = 5 bleed (lethal at 5 pool).
    e.state.seats[1].pool = 5;
    e.state.seats[2].pool = 10;
    hand(&mut e, 0, &["Govern the Unaligned", "Bum's Rush"]);
    hand(&mut e, 1, &["Deflection"]);

    let req0 = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let v7 = encode(&e, &req0, Version::V7);
    // T_MINION F_PREY (15) on seat 1 (prey), F_PREDATOR (16) on seat 3
    // (predator), neither on seat 2 (cross).
    let minion_f = |name: &str| {
        let vid = V_CRYPT + find_card(name) as i32;
        let idx = v7
            .tok_ids
            .iter()
            .position(|t| t[0] == T_MINION && t[1] == vid)
            .expect(name);
        v7.tok_f[idx]
    };
    assert_eq!(
        (minion_f("Madison")[15], minion_f("Madison")[16]),
        (1.0, 0.0)
    );
    assert_eq!(
        (minion_f("Theo Bell")[15], minion_f("Theo Bell")[16]),
        (0.0, 0.0)
    );
    assert_eq!(
        (minion_f("Malachi")[15], minion_f("Malachi")[16]),
        (0.0, 1.0)
    );
    // T_CARD F_PREY / F_PREDATOR follow controller.
    let card_roles: Vec<(f32, f32)> = v7
        .tok_ids
        .iter()
        .zip(&v7.tok_f)
        .filter(|(t, _)| t[0] == T_CARD)
        .map(|(_, f)| (f[15], f[16]))
        .collect();
    assert!(card_roles.contains(&(1.0, 0.0)), "prey card role");
    assert!(card_roles.contains(&(0.0, 1.0)), "predator card role");
    // Context viewer_unlocked = 1 / 4 = 0.25 for seat 0.
    assert_eq!(v7.tok_f.last().unwrap()[69], 0.25);
    // Option features: Govern [dom] targets prey (20=1) and locks Stanislava
    // (23=0.0), Pass keeps Stanislava unlocked (23=0.25), Bum's Rush on seat 2
    // targets cross (22=1), Bum's Rush on seat 3 targets predator (21=1).
    let opt_f = |pred: &dyn Fn(&Choice) -> bool| {
        let i = req0.options.iter().position(pred).expect("option");
        v7.opt_f[i]
    };
    let gov = find_library("Govern the Unaligned");
    let rush = find_library("Bum's Rush");
    let pass_f = opt_f(&|c| *c == Choice::Pass);
    assert_eq!(pass_f[23], 0.25, "Pass keeps 1 unlocked");
    let gov_f = opt_f(&|c| {
        matches!(c, Choice::Play { card, mode: 0, actor: Some(m), .. }
            if *m == stan && e.playable_card(SeatId(0), *card) == gov)
    });
    assert_eq!(
        (gov_f[20], gov_f[21], gov_f[22], gov_f[23]),
        (1.0, 0.0, 0.0, 0.0)
    );
    let rush_cross = opt_f(&|c| {
        matches!(c, Choice::Play { card, target: Target::Minion(t), .. }
            if *t == m2 && e.playable_card(SeatId(0), *card) == rush)
    });
    assert_eq!(
        (rush_cross[20], rush_cross[21], rush_cross[22]),
        (0.0, 0.0, 1.0)
    );
    let rush_pred = opt_f(&|c| {
        matches!(c, Choice::Play { card, target: Target::Minion(t), .. }
            if *t == m3 && e.playable_card(SeatId(0), *card) == rush)
    });
    assert_eq!(
        (rush_pred[20], rush_pred[21], rush_pred[22]),
        (0.0, 1.0, 0.0)
    );

    // Play Govern [dom] (5 bleed at 0 stealth; seat 1 has 5 pool -> lethal!).
    pick(&mut e, play(0, 0, stan));
    let req_blk = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
    let v7_blk = encode(&e, &req_blk, Version::V7);
    let cf = v7_blk.tok_f.last().unwrap();
    // Seat 0 is seat 1's predator (65=0, 66=1); unbounced (64=0); lethal
    // (67=1, 68=1.0); seat 1 has 2 unlocked minions (69=0.5).
    assert_eq!(cf[64], 0.0, "not bounced");
    assert_eq!((cf[65], cf[66]), (0.0, 1.0), "actor is predator");
    assert_eq!(cf[67], 1.0, "bleed is lethal");
    assert!((cf[68] - 1.0).abs() < 1e-6, "bleed / pool = 5 / 5");
    assert_eq!(cf[69], 0.5, "seat 1 has 2 unlocked");
    // During ActionState::Open, DeclareBlock exposes O7_BLOCK_REACHES (24) &
    // margin (25), remaining unlocked = 0.25 (23), and actor=predator (21=1).
    let blk_i = req_blk
        .options
        .iter()
        .position(|c| *c == Choice::DeclareBlock { minion: m1a })
        .expect("Madison block");
    let bf = v7_blk.opt_f[blk_i];
    assert_eq!((bf[20], bf[21], bf[22]), (0.0, 1.0, 0.0));
    assert_eq!(bf[23], 0.25, "1 unlocked left after blocking");
    assert_eq!(bf[24], 1.0, "reaches at 0 stealth during Open");
    assert_eq!(bf[25], 0.0, "stealth - intercept = 0");

    // Seat 1 declines block, bounces with Deflection to seat 2 -> bounced=1.
    pick(&mut e, Choice::Pass);
    let req_decl = until(&mut e, SeatId(1), WindowLabel::ActionBlocksDeclined);
    let defl_i = req_decl
        .options
        .iter()
        .position(|c| {
            matches!(c, Choice::Play { actor: Some(m), target: Target::Seat(s), .. }
                if *m == m1b && *s == SeatId(2))
        })
        .expect("Deflection to seat 2");
    e.choose(defl_i);
    let req_bounced = until(&mut e, SeatId(2), WindowLabel::ActionBlock);
    let v7_bounced = encode(&e, &req_bounced, Version::V7);
    let bcf = v7_bounced.tok_f.last().unwrap();
    assert_eq!(bcf[64], 1.0, "bleed_bounced = 1 after Deflection");
    assert_eq!(
        (bcf[65], bcf[66]),
        (0.0, 0.0),
        "seat 0 is cross-table to seat 2"
    );
    assert_eq!(bcf[67], 0.0, "5 bleed vs 10 pool not lethal");
    assert!((bcf[68] - 0.5).abs() < 1e-6, "5 bleed / 10 pool = 0.5");
}

#[test]
fn encode_critic_as_rotates_viewer_without_panicking() {
    use common::{hand, until};
    use zvtes::decision::WindowLabel;
    use zvtes::ids::SeatId;
    use zvtes::state::find_card;
    use zvtes_env::obs::encode_critic_as;

    let mut e = Engine::bare(4);
    e.state.turn = 4;
    e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    e.add_minion(SeatId(2), find_card("Theo Bell"), 6, false);
    hand(&mut e, 0, &["Govern the Unaligned", "Bum's Rush"]);
    hand(&mut e, 2, &["Deflection"]);
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);

    assert_eq!(
        encode_critic_as(&e, &req, req.seat, Version::V7),
        encode_critic(&e, &req, Version::V7)
    );
    for s in 0..4u8 {
        let viewer = SeatId(s);
        let obs = encode_critic_as(&e, &req, viewer, Version::V7);
        if viewer != req.seat {
            assert!(obs.opt_ids.is_empty(), "non-deciding viewer skips options");
        }
        assert_eq!(obs.tok_ids[0][0], T_SEAT);
        assert_eq!(obs.tok_f[0][0], 1.0, "T_SEAT[0] has rel=0");
        assert_eq!(
            obs.tok_f[0][14],
            if e.state.active == viewer { 1.0 } else { 0.0 },
            "F_ACTIVE matches rotated viewer"
        );
        let rel0_hand = obs
            .tok_ids
            .iter()
            .zip(&obs.tok_f)
            .filter(|(t, f)| t[0] == T_HAND && f[0] == 1.0)
            .count();
        assert_eq!(rel0_hand, e.virtual_hand(viewer).len());
    }
}

#[test]
fn v8_combat_sides_attachments_use_ability_and_playability() {
    use common::{hand, pick, until};
    use zvtes::cards::AbilitySource;
    use zvtes::decision::{Choice, WindowLabel};
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library};
    use zvtes_env::obs::{T_CARD, T_EVENT, T_HAND, V_CRYPT, V_LIBRARY};

    let mut e = Engine::bare(4);
    e.state.turn = 4;
    let theo = e.add_minion(SeatId(0), find_card("Theo Bell"), 6, false);
    let mad = e.add_minion(SeatId(1), find_card("Madison"), 6, false);
    let bystander = e.add_minion(SeatId(2), find_card("Malachi"), 4, false);
    common::in_play_mode(&mut e, 0, ".44 Magnum", Some(theo), 0);
    common::in_play_mode(&mut e, 0, "Haven Uncovered", Some(theo), 0);
    let haven_mad = common::in_play_mode(&mut e, 1, "Haven Uncovered", Some(mad), 0);
    // Pool=1: Dreams (0 pool, playable), .44 Magnum (2 pool -> unaffordable),
    // Second Tradition (needs Prince/Justicar -> unplayable with untitled Theo
    // Bell), Minion Tap (0 pool, needs own ready vampire -> playable).
    e.state.seats[0].pool = 1;
    hand(
        &mut e,
        0,
        &[
            "Dreams of the Sphinx",
            ".44 Magnum",
            "Second Tradition: Domain",
            "Minion Tap",
            "Bum's Rush",
        ],
    );
    let req0 = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let v8 = encode(&e, &req0, Version::V8);
    let minion_f = |obs: &zvtes_env::obs::Obs, name: &str| {
        let vid = V_CRYPT + find_card(name) as i32;
        let idx = obs
            .tok_ids
            .iter()
            .position(|t| t[0] == T_MINION && t[1] == vid)
            .expect(name);
        obs.tok_f[idx]
    };
    assert_eq!(minion_f(&v8, "Theo Bell")[10], 0.0, "not in combat");
    assert_eq!(minion_f(&v8, "Theo Bell")[11], 0.0, "not in combat");
    assert_eq!(minion_f(&v8, "Theo Bell")[12], 0.5, "2 attachments / 4");
    assert_eq!(minion_f(&v8, "Madison")[12], 0.25, "1 attachment / 4");
    assert_eq!(minion_f(&v8, "Malachi")[12], 0.0, "0 attachments");

    let playable_ready = |obs: &zvtes_env::obs::Obs, name: &str| {
        let vid = V_LIBRARY + find_library(name) as i32;
        let idx = obs
            .tok_ids
            .iter()
            .position(|t| t[0] == T_HAND && t[1] == vid)
            .expect(name);
        obs.tok_f[idx][6]
    };
    assert_eq!(playable_ready(&v8, "Dreams of the Sphinx"), 1.0);
    assert_eq!(playable_ready(&v8, ".44 Magnum"), 0.0, "pool 1 < 2");
    assert_eq!(
        playable_ready(&v8, "Second Tradition: Domain"),
        0.0,
        "Theo Bell has no Prince/Justicar title"
    );
    assert_eq!(playable_ready(&v8, "Minion Tap"), 1.0);

    // Without any controlled vampire, Minion Tap is not playable under V8;
    // with a torpid vampire it is (no `ActorReady` filter on Minion Tap).
    let mut e_empty = Engine::bare(4);
    e_empty.state.turn = 4;
    e_empty.state.seats[0].pool = 10;
    hand(&mut e_empty, 0, &["Minion Tap", "Dreams of the Sphinx"]);
    let req_e = until(&mut e_empty, SeatId(0), WindowLabel::MasterPhase);
    let v8_e = encode(&e_empty, &req_e, Version::V8);
    assert_eq!(playable_ready(&v8_e, "Minion Tap"), 0.0);
    assert_eq!(playable_ready(&v8_e, "Dreams of the Sphinx"), 1.0);
    e_empty.add_minion(SeatId(0), find_card("Malachi"), 4, true);
    let v8_torpor = encode(&e_empty, &req_e, Version::V8);
    assert_eq!(playable_ready(&v8_torpor, "Minion Tap"), 1.0);

    // With a Prince and enough pool, Second Tradition and .44 Magnum become
    // playable.
    let mut e_prince = Engine::bare(4);
    e_prince.state.turn = 4;
    e_prince.state.seats[0].pool = 5;
    e_prince.add_minion(SeatId(0), find_card("Anneke"), 10, false);
    hand(
        &mut e_prince,
        0,
        &[".44 Magnum", "Second Tradition: Domain"],
    );
    let req_p = until(&mut e_prince, SeatId(0), WindowLabel::MinionPhase);
    let v8_p = encode(&e_prince, &req_p, Version::V8);
    assert_eq!(playable_ready(&v8_p, ".44 Magnum"), 1.0);
    assert_eq!(playable_ready(&v8_p, "Second Tradition: Domain"), 1.0);

    // Use Haven Uncovered's granted rush (Card source + Theo actor) to verify
    // T_EVENT UseAbility card-source preservation and M8_IS_SIDE0/1.
    let rush = req0
        .options
        .iter()
        .find(|c| {
            matches!(
                c,
                Choice::UseAbility {
                    source: AbilitySource::Card(c),
                    actor: Some(m),
                    ..
                } if *c == haven_mad && *m == theo
            )
        })
        .cloned()
        .expect("Haven Uncovered rush");
    pick(&mut e, rush);
    let req_strike = loop {
        match e.run() {
            zvtes::game::Step::Decision(r)
                if r.window == WindowLabel::CombatStrike && r.seat == SeatId(0) =>
            {
                break r;
            }
            zvtes::game::Step::Decision(r) => {
                let pass = r
                    .options
                    .iter()
                    .position(|c| *c == Choice::Pass)
                    .unwrap_or(0);
                e.choose(pass);
            }
            zvtes::game::Step::Over(_) => panic!("ended before strike"),
        }
    };
    let v7_c = encode(&e, &req_strike, Version::V7);
    let v8_c = encode(&e, &req_strike, Version::V8);
    assert_eq!(
        (
            minion_f(&v8_c, "Theo Bell")[10],
            minion_f(&v8_c, "Theo Bell")[11]
        ),
        (1.0, 0.0),
        "acting side 0"
    );
    assert_eq!(
        (
            minion_f(&v8_c, "Madison")[10],
            minion_f(&v8_c, "Madison")[11]
        ),
        (0.0, 1.0),
        "defending side 1"
    );
    assert_eq!(
        (
            minion_f(&v8_c, "Malachi")[10],
            minion_f(&v8_c, "Malachi")[11]
        ),
        (0.0, 0.0),
        "bystander outside combat"
    );
    let _ = bystander;
    let haven_vid = V_LIBRARY + find_library("Haven Uncovered") as i32;
    let theo_tok_v8 = v8_c
        .tok_ids
        .iter()
        .position(|t| t[0] == T_MINION && t[1] == V_CRYPT + find_card("Theo Bell") as i32)
        .expect("theo token") as i32
        + 1;
    let mad_tok_v8 = v8_c
        .tok_ids
        .iter()
        .position(|t| t[0] == T_MINION && t[1] == V_CRYPT + find_card("Madison") as i32)
        .expect("madison token") as i32
        + 1;
    let haven_mad_tok_v8 = v8_c
        .tok_ids
        .iter()
        .position(|t| t[0] == T_CARD && t[1] == haven_vid && t[2] == mad_tok_v8)
        .expect("haven_mad card token") as i32
        + 1;
    let ev_v7 = v7_c
        .tok_ids
        .iter()
        .find(|t| t[0] == T_EVENT + 6 && t[1] == haven_vid)
        .expect("V7 UseAbility event");
    let ev_v8 = v8_c
        .tok_ids
        .iter()
        .find(|t| t[0] == T_EVENT + 6 && t[1] == haven_vid)
        .expect("V8 UseAbility event");
    assert_eq!(
        (ev_v7[2], ev_v7[3]),
        (theo_tok_v8, mad_tok_v8),
        "V7 overwrote the source card pointer with actor"
    );
    assert_eq!(
        (ev_v8[2], ev_v8[3]),
        (haven_mad_tok_v8, mad_tok_v8),
        "V8 preserves both card source and target on targeted UseAbility"
    );
}

#[test]
fn v9_encodes_target_ownership_and_polarity_alignment() {
    use common::{hand, pick, until};
    use zvtes::cards::Target;
    use zvtes::decision::{Choice, WindowLabel};
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library};

    let mut e = Engine::bare(4);
    e.state.turn = 4;
    let own = e.add_minion(SeatId(0), find_card("Anneke"), 10, false);
    let opp = e.add_minion(SeatId(1), find_card("Stanislava"), 11, false);
    hand(
        &mut e,
        0,
        &["Fame", "Potence", "Vessel", "Golconda: Inner Peace"],
    );
    let req = until(&mut e, SeatId(0), WindowLabel::MasterPhase);
    let v8 = encode(&e, &req, Version::V8);
    let v9 = encode(&e, &req, Version::V9);
    assert!(v8.opt_f.iter().all(|f| f[28..32] == [0.0; 4]));

    let find_opt = |e: &Engine,
                    req: &zvtes::decision::DecisionRequest,
                    obs: &zvtes_env::obs::Obs,
                    card_name: &str,
                    tgt: Target|
     -> [f32; 4] {
        let cid = find_library(card_name);
        let idx = req
            .options
            .iter()
            .position(|c| {
                matches!(
                    *c,
                    Choice::Play { card, target, .. }
                        if e.playable_card(SeatId(0), card) == cid && target == tgt
                )
            })
            .unwrap_or_else(|| panic!("option {card_name} -> {tgt:?}"));
        [
            obs.opt_f[idx][28],
            obs.opt_f[idx][29],
            obs.opt_f[idx][30],
            obs.opt_f[idx][31],
        ]
    };

    // [target_self, target_opp, polarity_match, polarity_mismatch]
    assert_eq!(
        find_opt(&e, &req, &v9, "Fame", Target::Minion(own)),
        [1.0, 0.0, 0.0, 1.0]
    );
    assert_eq!(
        find_opt(&e, &req, &v9, "Fame", Target::Minion(opp)),
        [0.0, 1.0, 1.0, 0.0]
    );
    assert_eq!(
        find_opt(&e, &req, &v9, "Potence", Target::Minion(own)),
        [1.0, 0.0, 1.0, 0.0]
    );
    assert_eq!(
        find_opt(&e, &req, &v9, "Potence", Target::Minion(opp)),
        [0.0, 1.0, 0.0, 1.0]
    );
    assert_eq!(
        find_opt(&e, &req, &v9, "Vessel", Target::Minion(own)),
        [1.0, 0.0, 1.0, 0.0]
    );
    assert_eq!(
        find_opt(&e, &req, &v9, "Vessel", Target::Minion(opp)),
        [0.0, 1.0, 0.0, 1.0]
    );
    // Dual-polarity Golconda keeps match/mismatch neutral while exposing
    // target ownership.
    assert_eq!(
        find_opt(&e, &req, &v9, "Golconda: Inner Peace", Target::Minion(own)),
        [1.0, 0.0, 0.0, 0.0]
    );
    assert_eq!(
        find_opt(&e, &req, &v9, "Golconda: Inner Peace", Target::Minion(opp)),
        [0.0, 1.0, 0.0, 0.0]
    );
    let pass_idx = req
        .options
        .iter()
        .position(|c| *c == Choice::Pass)
        .expect("pass");
    assert_eq!(v9.opt_f[pass_idx][28..32], [0.0, 0.0, 0.0, 0.0]);

    // Targeted combat prevention (Martyr's Resilience): beneficial to own
    // combatant, mismatched on opposing combatant.
    let mut ec = Engine::bare(4);
    ec.state.turn = 4;
    let fighter = ec.add_minion(SeatId(0), find_card("Theo Bell"), 6, false);
    let helper = ec.add_minion(SeatId(0), find_card("Anneke"), 10, false);
    ec.state.minions[helper.index()].gained_levels.push("for");
    let enemy = ec.add_minion(SeatId(1), find_card("Madison"), 6, false);
    hand(&mut ec, 0, &["Bum's Rush", "Martyr's Resilience"]);
    let req_m = until(&mut ec, SeatId(0), WindowLabel::MinionPhase);
    let rush = req_m
        .options
        .iter()
        .find(|c| {
            matches!(
                *c,
                Choice::Play {
                    actor: Some(a),
                    target: Target::Minion(t),
                    ..
                } if *a == fighter && *t == enemy
            )
        })
        .cloned()
        .expect("Bum's Rush");
    pick(&mut ec, rush);
    let req_prev = loop {
        match ec.run() {
            zvtes::game::Step::Decision(r)
                if r.window == WindowLabel::CombatPrevention && r.seat == SeatId(0) =>
            {
                break r;
            }
            zvtes::game::Step::Decision(r) => {
                let c = r
                    .options
                    .iter()
                    .position(|o| *o == Choice::HandStrike)
                    .or_else(|| r.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                ec.choose(c);
            }
            zvtes::game::Step::Over(_) => panic!("ended before damage prevention"),
        }
    };
    let v9_c = encode(&ec, &req_prev, Version::V9);
    assert_eq!(
        find_opt(
            &ec,
            &req_prev,
            &v9_c,
            "Martyr's Resilience",
            Target::Minion(fighter)
        ),
        [1.0, 0.0, 1.0, 0.0]
    );
    assert_eq!(
        find_opt(
            &ec,
            &req_prev,
            &v9_c,
            "Martyr's Resilience",
            Target::Minion(enemy)
        ),
        [0.0, 1.0, 0.0, 1.0]
    );
}

#[test]
fn v10_tactical_free_slots_unlock_drain_draw_crypt_and_wake_reach() {
    use common::{hand, pick, until};
    use zvtes::cards::{Layer, Modifier, Scope};
    use zvtes::copies::CopyId;
    use zvtes::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library, CardId, CardInPlay};

    // 1. T_CONTEXT (alive_seats, C_OWN_TURN), SEAT_CTX[73] unlock drain
    // (Smiling Jack + Anarch Revolt + Dragonbound), T_MINION M_HUNTS_TO_TORPOR,
    // and DrawCrypt pointer + empty_unc/stranded_crypt flags.
    let mut e = Engine::bare(4);
    e.state.seats[3].ousted = true;
    e.state.seats[0].uncontrolled.clear();
    e.state.active = SeatId(0);
    let torpor_v = e.add_minion(SeatId(0), find_card("Anson"), 0, false);
    e.state.minions[torpor_v.index()].in_torpor = true;
    let pf_id = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::entering(
        find_library("Pulled Fangs"),
        CopyId::NONE,
        SeatId(1),
        Some(torpor_v),
        0,
    ));
    e.state.layers.push(Layer {
        scope: Scope::InPlay,
        modifier: Modifier::HostHuntsToTorpor { lock: false },
        source: pf_id,
    });
    // Smiling Jack on seat 0 (2 counters): seat 0 pays 1, others pay 2.
    let mut jack = CardInPlay::entering(
        find_library("Smiling Jack, The Anarch"),
        CopyId::NONE,
        SeatId(0),
        None,
        0,
    );
    jack.counters = 2;
    e.state.cards.push(jack);
    // Dragonbound active: seat 0 has 1 vampire in torpor -> +1 drain (total 2).
    let db_id = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::entering(
        find_library("Dragonbound"),
        CopyId::NONE,
        SeatId(1),
        None,
        0,
    ));
    e.state.layers.push(Layer {
        scope: Scope::InPlay,
        modifier: Modifier::TorporPoolBurn,
        source: db_id,
    });

    let req_dc = DecisionRequest::new(
        SeatId(0),
        WindowLabel::InfluenceTransfers,
        vec![Choice::DrawCrypt, Choice::Pass],
    );
    let v9 = encode(&e, &req_dc, Version::V9);
    let v10 = encode(&e, &req_dc, Version::V10);

    // T_CONTEXT slots 70 (alive_seats = 3/5) and 71 (own_turn = 1.0).
    let ctx9 = v9.tok_f.last().unwrap();
    let ctx10 = v10.tok_f.last().unwrap();
    assert_eq!(ctx9[70], 0.0);
    assert_eq!(ctx9[71], 0.0);
    assert!((ctx10[70] - 0.6).abs() < 1e-6);
    assert_eq!(ctx10[71], 1.0);

    // T_MINION slot 14 (M10_HUNTS_TO_TORPOR = 1.0 on V10, 0.0 on V9).
    let mi = v10.tok_ids.iter().position(|t| t[0] == T_MINION).unwrap();
    assert_eq!(v9.tok_f[mi][14], 0.0);
    assert_eq!(v10.tok_f[mi][14], 1.0);

    // SEAT_CTX[73] unlock drain: seat 0 = 2/6, seat 1 = 2/6, ousted seat 3 = 0.
    assert_eq!(v9.seat_ctx[0][73], 0.0);
    assert!((v10.seat_ctx[0][73] - 2.0 / 6.0).abs() < 1e-6);
    assert!((v10.seat_ctx[1][73] - 2.0 / 6.0).abs() < 1e-6);
    assert_eq!(v10.seat_ctx[3][73], 0.0);

    // Rider requirements honored: Fame on a ready vampire adds 0 (only torpor),
    // and Judgment: Camarilla Segregation drains only non-Camarilla seats.
    let mut erq = Engine::bare(2);
    let cam = erq.add_minion(SeatId(0), find_card("Anson"), 8, false);
    let sab = erq.add_minion(
        SeatId(1),
        find_card("Sascha Vykos, The Angel of Caine"),
        8,
        false,
    );
    erq.state.cards.push(CardInPlay::entering(
        find_library("Fame"),
        CopyId::NONE,
        SeatId(1),
        Some(cam),
        0,
    ));
    erq.state.cards.push(CardInPlay::entering(
        find_library("Judgment: Camarilla Segregation"),
        CopyId::NONE,
        SeatId(0),
        None,
        0,
    ));
    let req_rq = DecisionRequest::new(SeatId(0), WindowLabel::MasterPhase, vec![Choice::Pass]);
    let v10_rq = encode(&erq, &req_rq, Version::V10);
    assert_eq!(
        v10_rq.seat_ctx[0][73], 0.0,
        "Camarilla + ready Fame = 0 drain"
    );
    assert!(
        (v10_rq.seat_ctx[1][73] - 1.0 / 6.0).abs() < 1e-6,
        "non-Camarilla seat drains 1 from Judgment: Camarilla Segregation"
    );
    erq.state.minions[cam.index()].in_torpor = true;
    let _ = sab;
    let v10_rq2 = encode(&erq, &req_rq, Version::V10);
    assert!(
        (v10_rq2.seat_ctx[0][73] - 1.0 / 6.0).abs() < 1e-6,
        "Fame drains 1 once host enters torpor"
    );

    // OneCopyPerTurn dedup is per-controller (Army of Rats on seats 0 and 1).
    let mut ear = Engine::bare(4);
    for ctrl in [SeatId(2), SeatId(0), SeatId(0)] {
        ear.state.cards.push(CardInPlay::entering(
            find_library("Army of Rats"),
            CopyId::NONE,
            ctrl,
            None,
            0,
        ));
    }
    let req_ar = DecisionRequest::new(SeatId(0), WindowLabel::MasterPhase, vec![Choice::Pass]);
    let v10_ar = encode(&ear, &req_ar, Version::V10);
    assert!((v10_ar.seat_ctx[1][73] - 1.0 / 6.0).abs() < 1e-6);
    assert!((v10_ar.seat_ctx[3][73] - 1.0 / 6.0).abs() < 1e-6);

    // DrawCrypt ptr_a -> T_SEAT[0] (1) and OPT_F[26..28] = [1.0, 1.0].
    assert_eq!(v9.opt_ids[0][2], 0);
    assert_eq!(v10.opt_ids[0][2], 1);
    assert_eq!(v9.opt_f[0][26..28], [0.0, 0.0]);
    assert_eq!(v10.opt_f[0][26..28], [1.0, 1.0]);

    // 2. T_MINION M10_WOKEN and Wake O7_BLOCK_REACHES / O7_BLOCK_MARGIN.
    let mut ew = Engine::bare(2);
    let act_m = ew.add_minion(SeatId(0), find_card("Anson"), 6, false);
    let def_m = ew.add_minion(SeatId(1), find_card("Madison"), 6, false);
    ew.state.minions[def_m.index()].locked = true;
    hand(&mut ew, 1, &["On the Qui Vive"]);
    let req_m = until(&mut ew, SeatId(0), WindowLabel::MinionPhase);
    let bleed = req_m
        .options
        .iter()
        .find(|c| {
            matches!(
                *c,
                Choice::TakeAction {
                    minion,
                    action: ActionKind::Bleed,
                    ..
                } if *minion == act_m
            )
        })
        .cloned()
        .expect("bleed");
    pick(&mut ew, bleed);
    let req_blk = until(&mut ew, SeatId(1), WindowLabel::ActionBlock);
    let wake_idx = req_blk
        .options
        .iter()
        .position(|c| matches!(*c, Choice::Play { actor: Some(m), .. } if m == def_m))
        .expect("On the Qui Vive wake option");
    let v9_w = encode(&ew, &req_blk, Version::V9);
    let v10_w = encode(&ew, &req_blk, Version::V10);
    assert_eq!(v9_w.opt_f[wake_idx][24], 0.0);
    assert_eq!(v10_w.opt_f[wake_idx][24], 1.0, "0-stealth bleed reachable");
    assert_eq!(v10_w.opt_f[wake_idx][25], 0.0, "margin 0.0");

    // Play the wake, then verify M10_WOKEN = 1.0 on the woken blocker.
    ew.choose(wake_idx);
    let req_after = until(&mut ew, SeatId(1), WindowLabel::ActionBlock);
    let v10_after = encode(&ew, &req_after, Version::V10);
    let woken_flags: Vec<f32> = v10_after
        .tok_ids
        .iter()
        .zip(&v10_after.tok_f)
        .filter(|(id, _)| id[0] == T_MINION)
        .map(|(_, f)| f[13])
        .collect();
    assert_eq!(woken_flags.iter().filter(|&&x| x == 1.0).count(), 1);
    assert_eq!(
        v10_after.tok_f.last().unwrap()[71],
        0.0,
        "viewer seat 1 is not active"
    );

    // 3. T_REFERENDUM R10_VIEWER_VOTED_FOR / R10_VIEWER_VOTED_AGAINST.
    let mut er = Engine::bare(2);
    let caller = er.add_minion(SeatId(0), find_card("Anson"), 8, false);
    er.add_minion(SeatId(1), find_card("Anneke"), 10, false);
    hand(&mut er, 0, &["Kine Resources Contested"]);
    let req_rm = until(&mut er, SeatId(0), WindowLabel::MinionPhase);
    let krc = req_rm
        .options
        .iter()
        .find(|c| matches!(*c, Choice::Play { actor: Some(a), .. } if *a == caller))
        .cloned()
        .expect("KRC");
    pick(&mut er, krc);
    let req_poll = loop {
        match er.run() {
            zvtes::game::Step::Decision(r)
                if r.window == WindowLabel::ReferendumPolling && r.seat == SeatId(0) =>
            {
                break r;
            }
            zvtes::game::Step::Decision(r) => {
                let c = r
                    .options
                    .iter()
                    .position(|o| matches!(o, Choice::AllocateTo { .. }))
                    .or_else(|| r.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                er.choose(c);
            }
            zvtes::game::Step::Over(_) => panic!("ended before referendum polling"),
        }
    };
    let v10_pre = encode(&er, &req_poll, Version::V10);
    let ri_pre = v10_pre
        .tok_ids
        .iter()
        .position(|t| t[0] == T_REFERENDUM)
        .expect("referendum token");
    assert_eq!(v10_pre.tok_f[ri_pre][40..42], [0.0, 0.0]);
    let vote_for = req_poll
        .options
        .iter()
        .position(|o| matches!(o, Choice::CastVotes { favor: true, .. }))
        .expect("cast votes for");
    er.choose(vote_for);
    let req_poll2 = until(&mut er, SeatId(0), WindowLabel::ReferendumPolling);
    let v9_post = encode(&er, &req_poll2, Version::V9);
    let v10_post = encode(&er, &req_poll2, Version::V10);
    let ri_post = v10_post
        .tok_ids
        .iter()
        .position(|t| t[0] == T_REFERENDUM)
        .expect("referendum token");
    assert_eq!(v9_post.tok_f[ri_post][40..42], [0.0, 0.0]);
    assert_eq!(v10_post.tok_f[ri_post][40..42], [1.0, 0.0]);
}
