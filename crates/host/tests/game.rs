//! Games played through `Game::handle` as a client would: one human seat
//! answering at random by option index, scripted bots, every message
//! checked against the contract's lifecycle.

use zvtes_api::event::EventKind;
use zvtes_api::ids::{ActionKind, DueKind, OptionKind};
use zvtes_api::message::{EndReason, Error};
use zvtes_api::option::{Effect, EffectKind, User};
use zvtes_api::record::Entry;
use zvtes_api::{Command, GameSpec, In, Message, Out, Player, SeatSpec, Settings, SettingsPatch};
use zvtes_host::{Bots, Clock, Game};

struct NoBots;

impl Bots for NoBots {
    fn profiles(&self) -> Vec<String> {
        vec![]
    }
    fn make(
        &self,
        _: &str,
        _: u64,
    ) -> Option<(Box<dyn zvtes::agent::Agent>, zvtes_api::record::BotRecord)> {
        None
    }
}

/// A clock ticking one millisecond per reading.
struct Ticks(std::cell::Cell<u64>);

impl Clock for Ticks {
    fn now(&self) -> u64 {
        self.0.set(self.0.get() + 1);
        self.0.get()
    }
}

fn catalog() -> &'static [(String, zvtes_api::DeckList)] {
    static CATALOG: std::sync::OnceLock<Vec<(String, zvtes_api::DeckList)>> =
        std::sync::OnceLock::new();
    CATALOG.get_or_init(zvtes_host::catalog)
}

fn spec(seed: u64, human: usize, settings: Settings) -> GameSpec {
    let decks = catalog();
    let styles = ["aggro_bleed", "wall", "random"];
    GameSpec {
        seed: Some(zvtes_api::format_seed(u128::from(seed))),
        time_limit: Some(40),
        spectator_delay: None,
        client: Some("tests".into()),
        bot_pool: None,
        seats: (0..4)
            .map(|i| {
                let (name, list) = &decks[(seed as usize + i * 3) % decks.len()];
                SeatSpec {
                    name: name.to_string(),
                    deck: list.clone(),
                    player: if i == human {
                        Player::Human {
                            settings: settings.clone(),
                        }
                    } else {
                        Player::Bot {
                            profile: styles[(seed as usize + i) % 3].into(),
                        }
                    },
                }
            })
            .collect(),
    }
}

fn game(seed: u32, settings: Settings) -> Game {
    let human = seed as usize % 4;
    Game::new(
        format!("g{seed}"),
        spec(seed.into(), human, settings),
        &NoBots,
        Box::new(Ticks(Default::default())),
    )
    .unwrap()
}

/// The card a sweep names at a `name_card` decision (Precision, Sibyl's
/// Tongue): the library's first.
fn named(d: &zvtes_api::Decision) -> Option<u32> {
    (d.options.first()?.key.kind == OptionKind::NameCard).then(|| zvtes::library::LIBRARY[0].id)
}

fn cmd(c: Command) -> In {
    In {
        id: None,
        command: c,
    }
}

fn join() -> In {
    cmd(Command::Join {
        token: None,
        after: None,
    })
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

/// Every message survives JSON, and `seq` counts up from `last`.
fn check(outs: &[Out], last: &mut u64) {
    for o in outs {
        assert_eq!(o.seq, *last + 1, "seq");
        *last = o.seq;
        let j = serde_json::to_string(o).unwrap();
        let back: Out = serde_json::from_str(&j).unwrap();
        assert_eq!(&back, o, "round trip");
    }
}

/// The decision numbers the messages tell taken.
fn told_decisions(outs: &[Out]) -> Vec<u64> {
    outs.iter()
        .filter_map(|o| match &o.message {
            Message::Events { events, .. } => Some(events),
            _ => None,
        })
        .flatten()
        .filter_map(|e| match e.kind {
            EventKind::Decided { decision, .. } | EventKind::AutoPassed { decision, .. } => {
                Some(decision)
            }
            _ => None,
        })
        .collect()
}

fn pending(outs: &[Out]) -> Option<&zvtes_api::Decision> {
    outs.iter().rev().find_map(|o| match &o.message {
        Message::Decision(d) => Some(d),
        _ => None,
    })
}

fn quick() -> bool {
    std::env::var_os("ZVTEST_QUICK").is_some()
}

#[test]
fn games_play_to_their_end_through_handle() {
    let default = if quick() { 4 } else { 12 };
    let seeds: u32 = std::env::var("HOST_SEEDS").map_or(default, |s| s.parse().unwrap());
    let next = std::sync::atomic::AtomicU32::new(1);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(seeds.max(1) as usize);
    std::thread::scope(|sc| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed > seeds {
                        break;
                    }
                    let mut g = game(seed, Settings::default());
                    let human = g.human();
                    let mut rng = Rng(seed as u64);
                    let mut last = 0;
                    let mut outs = g.handle(human, join());
                    check(&outs, &mut last);
                    assert!(matches!(outs[0].message, Message::Joined(_)));
                    let mut decided = std::collections::HashSet::new();
                    for d in told_decisions(&outs) {
                        assert!(decided.insert(d), "seed {seed}: decision {d} told twice");
                    }
                    let mut steps = 0;
                    while !g.is_over() {
                        steps += 1;
                        assert!(steps < 20_000, "seed {seed}: no end");
                        let d = pending(&outs).expect("a decision until the end").clone();
                        assert_eq!(d.seat, human);
                        let pick = &d.options[rng.below(d.options.len())];
                        outs = g.handle(
                            human,
                            cmd(Command::Answer {
                                decision: d.decision,
                                option: pick.index,
                                card: named(&d),
                            }),
                        );
                        check(&outs, &mut last);
                        if !g.is_over() {
                            // The same answer again is stale now.
                            let again = g.handle(
                                human,
                                cmd(Command::Answer {
                                    decision: d.decision,
                                    option: pick.index,
                                    card: named(&d),
                                }),
                            );
                            check(&again, &mut last);
                            assert!(matches!(
                                again[0].message,
                                Message::Error(Error::Stale { .. })
                                    | Message::Error(Error::NotYourTurn)
                            ));
                        }
                        for d in told_decisions(&outs) {
                            assert!(decided.insert(d), "seed {seed}: decision {d} told twice");
                        }
                    }
                    let over = outs
                        .iter()
                        .find_map(|o| match &o.message {
                            Message::Over(over) => Some(over.clone()),
                            _ => None,
                        })
                        .expect("over");
                    let r = g.record();
                    assert_eq!(
                        r.result.as_ref().unwrap().reason,
                        over.reason,
                        "seed {seed}"
                    );
                    assert!(r.spec.seats[human as usize].name == "human");
                    // Turn ended on, recorded (report reads no replay).
                    let turns = r.result.as_ref().unwrap().turns;
                    assert!(turns.is_some_and(|t| t >= 1), "seed {seed}: {turns:?}");
                    // Every decision told once except other seats' silent
                    // hidden-hand passes.
                    for e in &r.entries {
                        if let Entry::Decision {
                            decision,
                            seat,
                            choice,
                            ..
                        } = e
                        {
                            if !decided.contains(decision) {
                                assert_ne!(
                                    *seat, human,
                                    "seed {seed}: own decision {decision} omitted"
                                );
                                assert_eq!(
                                    choice.kind,
                                    OptionKind::Pass,
                                    "seed {seed}: non-pass decision {decision} omitted: {choice:?}"
                                );
                            }
                        }
                    }
                    assert_ne!(over.reason, EndReason::EngineError, "seed {seed}");
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
    });
}

#[test]
fn a_rejoin_resends_what_followed() {
    let mut g = game(3, Settings::default());
    let human = g.human();
    let first = g.handle(human, join());
    let d = pending(&first).unwrap().clone();
    let more = g.handle(
        human,
        cmd(Command::Answer {
            decision: d.decision,
            option: d.options[0].index,
            card: named(&d),
        }),
    );
    let after = first.last().unwrap().seq;
    let resent = g.handle(
        human,
        cmd(Command::Join {
            token: None,
            after: Some(after),
        }),
    );
    assert_eq!(resent, more);
    // Nothing missed: nothing resent.
    let none = g.handle(
        human,
        cmd(Command::Join {
            token: None,
            after: Some(more.last().unwrap().seq),
        }),
    );
    assert!(none.is_empty());
}

#[test]
fn an_undo_sent_twice_undoes_once() {
    for seed in 1..=20 {
        let mut g = game(seed, Settings::default());
        let human = g.human();
        let mut outs = g.handle(human, join());
        let mut rng = Rng(seed as u64);
        for _ in 0..200 {
            let Some(d) = pending(&outs).cloned() else {
                break;
            };
            if d.undo {
                let undo = cmd(Command::Undo {
                    decision: d.decision,
                });
                let first = g.handle(human, undo.clone());
                assert!(
                    matches!(&first[0].message, Message::Events { events, .. }
                        if matches!(events[0].kind, zvtes_api::EventKind::Undone { .. })),
                    "seed {seed}: {first:?}"
                );
                let second = g.handle(human, undo);
                assert!(matches!(
                    second[0].message,
                    Message::Error(Error::Stale { .. })
                ));
                assert!(g
                    .record()
                    .entries
                    .iter()
                    .any(|e| matches!(e, Entry::Undo { .. })));
                return;
            }
            let pick = d.options[rng.below(d.options.len())].index;
            outs = g.handle(
                human,
                cmd(Command::Answer {
                    decision: d.decision,
                    option: pick,
                    card: named(&d),
                }),
            );
        }
    }
    panic!("no undo offered in 20 games");
}

#[test]
fn settings_resend_the_pending_decision() {
    let mut g = game(5, Settings::default());
    let human = g.human();
    let outs = g.handle(human, join());
    assert!(pending(&outs).unwrap().options[0].text.is_none());
    let outs = g.handle(
        human,
        cmd(Command::Settings(SettingsPatch {
            text: Some(true),
            ..Default::default()
        })),
    );
    let d = pending(&outs).expect("the decision again");
    assert!(d.options.iter().all(|o| o.text.is_some()));
}

#[test]
fn other_seats_and_strangers_are_refused() {
    let mut g = game(7, Settings::default());
    let human = g.human();
    let other = (human + 1) % 4;
    let outs = g.handle(other, join());
    assert!(matches!(
        outs[0].message,
        Message::Error(Error::NotYourTurn)
    ));
    let outs = g.handle(
        human,
        In {
            id: Some(9),
            command: Command::Undo { decision: 0 },
        },
    );
    assert!(matches!(outs[0].message, Message::Error(Error::NotJoined)));
    assert_eq!(outs[0].reply_to, Some(9));
    let outs = g.handle(human, cmd(Command::Leave));
    let _ = outs;
}

/// Feedback (docs/protocol.md §4): kept in the record at the pending
/// decision, refused before the seat joins or when empty, still taken once
/// the game is over (at the last decision).
#[test]
fn feedback_is_recorded_at_its_decision() {
    let mut g = game(7, Settings::default());
    let human = g.human();
    let feedback = |text: &str| cmd(Command::Feedback { text: text.into() });
    let outs = g.handle(human, feedback("before"));
    assert!(matches!(outs[0].message, Message::Error(Error::NotJoined)));
    let outs = g.handle(human, join());
    let d = pending(&outs).expect("a decision").decision;
    let outs = g.handle(
        human,
        In {
            id: Some(9),
            command: Command::Feedback {
                text: "  the Edge vanished  ".into(),
            },
        },
    );
    assert_eq!(
        outs[0].message,
        Message::Noted {
            decision: d,
            receipt: None,
        }
    );
    assert_eq!(outs[0].reply_to, Some(9), "noted answers its command");
    assert!(matches!(
        g.record().entries.last(),
        Some(Entry::Feedback { decision, text, .. }) if *decision == d && text == "the Edge vanished"
    ));
    let outs = g.handle(human, feedback(" "));
    assert!(matches!(
        outs[0].message,
        Message::Error(Error::Malformed { .. })
    ));
    // Still the pending decision: feedback answers nothing.
    let outs = g.handle(human, join());
    assert_eq!(pending(&outs).unwrap().decision, d);
    g.handle(human, cmd(Command::Leave));
    let outs = g.handle(human, feedback("it ended"));
    assert!(matches!(outs[0].message, Message::Noted { .. }));
}

/// A decision's `use_ability` options.
fn abilities(d: &zvtes_api::Decision) -> impl Iterator<Item = &zvtes_api::option::OptionView> {
    d.options
        .iter()
        .filter(|o| o.key.kind == OptionKind::UseAbility)
}

/// An ability's source: its card's copy, or the vampire it is on.
type Source = (Option<u32>, Option<u32>);

/// Consolidated view-data sweep (docs/protocol.md §3, §5, §7): runs one
/// parallel pass over `1..=40` plus kept seeds (`47` first minion ability,
/// `109` two abilities of one source, `383` first forced hunt) checking:
/// ability `apart` disambiguation, ability `user`, minion-phase `due` reasons,
/// and duplicate-minion numbering + typed markers.
#[test]
fn decision_views_name_abilities_due_minions_and_markers() {
    use std::collections::HashMap;
    use zvtes_api::ids::{MarkerKind, MinionKind};
    let default = if quick() { 32 } else { 40 };
    let seeds: u32 = std::env::var("HOST_SEEDS").map_or(default, |s| s.parse().unwrap());
    let all: Vec<u32> = (1..=seeds)
        .chain([47, 109, 383].into_iter().filter(|&k| k > seeds))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(all.len().max(1));
    let parts: Vec<(usize, usize, usize, usize, usize, usize)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let (
                        mut apart_offered,
                        mut minion,
                        mut methuselah,
                        mut hunts,
                        mut seconds,
                        mut markers,
                    ) = (0, 0, 0, 0, 0, 0);
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= all.len() {
                            break;
                        }
                        let seed = all[i];
                        let mut kept: HashMap<u32, Option<u8>> = HashMap::new();
                        let settings = Settings {
                            text: false,
                            ..Settings::default()
                        };
                        let mut g = game(seed, settings);
                        let human = g.human();
                        let mut rng = Rng(seed as u64 * 7 + 1);
                        let mut outs = g.handle(human, join());
                        while !g.is_over() {
                            let Some(d) = pending(&outs).cloned() else {
                                break;
                            };
                            let mut seen: Vec<(Source, u8, &[Effect])> = Vec::new();
                            for o in abilities(&d) {
                                let source =
                                    (o.key.card.as_ref().and_then(|c| c.copy), o.key.minion);
                                let ability = o.key.ability.unwrap_or(0);
                                assert!(
                                    o.apart.is_empty() || o.abilities.unwrap_or(1) > 1,
                                    "seed {seed}: a lone ability set apart: {o:?}"
                                );
                                match seen.iter().find(|(s, a, _)| *s == source && *a == ability) {
                                    Some((_, _, apart)) => assert_eq!(
                                        *apart,
                                        &o.apart[..],
                                        "seed {seed}: one ability, two aparts"
                                    ),
                                    None => seen.push((source, ability, &o.apart)),
                                }
                                match (o.user, o.key.actor) {
                                    (Some(User::Minion { copy }), Some(a)) => {
                                        assert_eq!(copy, a, "seed {seed}: the actor uses it: {o:?}")
                                    }
                                    (Some(User::Minion { copy }), None) => {
                                        if let Some(k) = o.key.minion {
                                            assert_eq!(
                                                copy, k,
                                                "seed {seed}: the minion it is on: {o:?}"
                                            );
                                        }
                                        minion += 1;
                                    }
                                    (Some(User::Methuselah { seat }), None) => {
                                        assert_eq!(
                                            seat, d.seat,
                                            "seed {seed}: the deciding seat's: {o:?}"
                                        );
                                        methuselah += 1;
                                    }
                                    _ => panic!(
                                        "seed {seed}: who uses it, unsaid or not the actor: {o:?}"
                                    ),
                                }
                            }
                            for (idx, (s, _, x)) in seen.iter().enumerate() {
                                for (t, _, y) in &seen[idx + 1..] {
                                    if s == t && !x.is_empty() && !y.is_empty() {
                                        assert_ne!(x, y, "seed {seed}: two abilities alike");
                                        apart_offered += 1;
                                    }
                                }
                            }
                            if d.window != zvtes_api::ids::Window::MinionPhase {
                                assert!(
                                    d.due.is_empty(),
                                    "seed {seed}: due outside a minion phase"
                                );
                            } else {
                                let pass = d.options.iter().any(|o| o.key.kind == OptionKind::Pass);
                                assert_eq!(
                                    pass,
                                    d.due.is_empty(),
                                    "seed {seed}: {:?} {:?}",
                                    d.due,
                                    d.options
                                );
                                for due in &d.due {
                                    let acts = |o: &&zvtes_api::option::OptionView| {
                                        [
                                            o.key.actor,
                                            o.key.minion,
                                            o.key.card.as_ref().and_then(|c| c.copy),
                                        ]
                                        .contains(&Some(due.copy))
                                    };
                                    assert!(
                                        d.options.iter().any(|o| acts(&o)),
                                        "seed {seed}: {due:?} acts on nothing"
                                    );
                                    if due.kind == DueKind::Hunt {
                                        assert!(
                                            d.options.iter().any(|o| o.key.actor == Some(due.copy)
                                                && (o.key.action == Some(ActionKind::Hunt)
                                                    || o.effects
                                                        .iter()
                                                        .any(|e| e.kind == EffectKind::Hunt))),
                                            "seed {seed}: {due:?} has no hunt"
                                        );
                                        hunts += 1;
                                    }
                                }
                            }
                            let mut names: Vec<(&str, Option<u8>)> = Vec::new();
                            for s in &d.view.seats {
                                for m in s.minions() {
                                    let copy = m.card.copy.expect("a minion in sight is numbered");
                                    let was = kept.entry(copy).or_insert(m.card.numbered);
                                    assert_eq!(
                                        *was, m.card.numbered,
                                        "seed {seed}: {copy}'s number changed"
                                    );
                                    if m.kind == MinionKind::Token {
                                        assert_eq!(
                                            m.card.numbered, None,
                                            "seed {seed}: a token numbered"
                                        );
                                        continue;
                                    }
                                    assert!(
                                        !names.contains(&(m.name.as_str(), m.card.numbered)),
                                        "seed {seed}: two {} alike ({:?})",
                                        m.name,
                                        m.card.numbered
                                    );
                                    names.push((&m.name, m.card.numbered));
                                    seconds += usize::from(m.card.numbered == Some(2));
                                    for k in &m.markers {
                                        assert_ne!(
                                            k.kind,
                                            MarkerKind::Unknown,
                                            "seed {seed}: {k:?}"
                                        );
                                        if k.kind == MarkerKind::Effect {
                                            assert!(
                                                k.card.is_some(),
                                                "seed {seed}: an effect unnamed: {k:?}"
                                            );
                                        }
                                        markers += 1;
                                    }
                                }
                            }
                            let o = &d.options[rng.below(d.options.len())];
                            outs = g.handle(
                                human,
                                cmd(Command::Answer {
                                    decision: d.decision,
                                    option: o.index,
                                    card: named(&d),
                                }),
                            );
                        }
                    }
                    (apart_offered, minion, methuselah, hunts, seconds, markers)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let apart_offered: usize = parts.iter().map(|p| p.0).sum();
    let minion: usize = parts.iter().map(|p| p.1).sum();
    let methuselah: usize = parts.iter().map(|p| p.2).sum();
    let hunts: usize = parts.iter().map(|p| p.3).sum();
    let seconds: usize = parts.iter().map(|p| p.4).sum();
    let markers: usize = parts.iter().map(|p| p.5).sum();
    assert!(
        apart_offered > 0,
        "no two abilities of a source offered together"
    );
    assert!(
        minion > 0 && methuselah > 0,
        "{minion} by a minion, {methuselah} by a Methuselah"
    );
    assert!(hunts > 0, "no forced hunt met");
    assert!(
        seconds > 0,
        "no second minion of a name met ({markers} markers)"
    );
}

/// An allocation's amounts, each within its recipient's cap, the least
/// recipients given some first (as the events sweep gives them).
fn amounts(a: &zvtes_api::option::Allocation, rng: &mut Rng) -> Option<Vec<u8>> {
    let n = a.recipients.len();
    let cap = |i: usize| a.recipients[i].cap.unwrap_or(a.points);
    let mut out = vec![0u8; n];
    let mut left = a.points;
    for (i, o) in out.iter_mut().enumerate().take(a.min_nonzero as usize) {
        if left > 0 && cap(i) > 0 {
            *o = 1;
            left -= 1;
        }
    }
    while left > 0 {
        let open: Vec<usize> = (0..n).filter(|&i| out[i] < cap(i)).collect();
        if open.is_empty() {
            return None;
        }
        out[open[rng.below(open.len())]] += 1;
        left -= 1;
    }
    Some(out)
}

/// A game left going is rebuilt from its record (a server restarted):
/// at the same decision, the same options, and from there it plays on as
/// the original does, answer for answer (its bots' moves taken as
/// recorded, their agents then as they were); undos, settings changes,
/// allocations answered whole and vote orders on the way replayed too,
/// the undo depth as they left it.
#[test]
fn a_game_resumed_from_its_record_plays_on_as_it_was() {
    let default = if quick() { 4 } else { 8 };
    let seeds: u32 = std::env::var("HOST_SEEDS").map_or(default, |s| s.parse().unwrap());
    let next = std::sync::atomic::AtomicU32::new(1);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(seeds.max(1) as usize);
    let parts: Vec<(usize, usize, usize, usize)> = std::thread::scope(|sc| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| {
                    let (mut undone, mut resumed, mut allocated, mut voted) = (0, 0, 0, 0);
                    loop {
                        let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if seed > seeds {
                            break;
                        }
                        let settings = Settings {
                            prompt_mode: if seed.is_multiple_of(2) {
                                zvtes_api::PromptMode::All
                            } else {
                                zvtes_api::PromptMode::Smart
                            },
                            ..Settings::default()
                        };
                        let mut g = game(seed, settings);
                        let human = g.human();
                        let mut rng = Rng(seed as u64 * 13 + 5);
                        let mut outs = g.handle(human, join());
                        let cut = 20 + rng.below(60);
                        let mut answered = 0;
                        // Play to cut, with occasional undos/settings.
                        while !g.is_over() && answered < cut {
                            let d = pending(&outs).cloned().expect("a decision");
                            let whole = d.allocation.as_ref().and_then(|a| amounts(a, &mut rng));
                            let c = if let Some(amounts) = whole.filter(|_| rng.below(2) == 0) {
                                allocated += 1;
                                Command::Allocate {
                                    decision: d.decision,
                                    amounts,
                                }
                            } else if let Some(v) = d
                                .votes
                                .filter(|v| v.favor + v.against > 0 && rng.below(2) == 0)
                            {
                                voted += 1;
                                Command::VoteAll {
                                    decision: d.decision,
                                    favor: v.favor > 0,
                                }
                            } else if d.undo && rng.below(8) == 0 {
                                undone += 1;
                                Command::Undo {
                                    decision: d.decision,
                                }
                            } else if rng.below(15) == 0 {
                                Command::Settings(SettingsPatch {
                                    prompt_mode: Some(if rng.below(2) == 0 {
                                        zvtes_api::PromptMode::All
                                    } else {
                                        zvtes_api::PromptMode::Smart
                                    }),
                                    ..SettingsPatch::default()
                                })
                            } else {
                                answered += 1;
                                Command::Answer {
                                    decision: d.decision,
                                    option: d.options[rng.below(d.options.len())].index,
                                    card: named(&d),
                                }
                            };
                            outs = g.handle(human, cmd(c));
                            if pending(&outs).is_none() && !g.is_over() {
                                outs = g.handle(human, join());
                            }
                        }
                        if g.is_over() {
                            continue;
                        }
                        let record = g.record().clone();
                        let mut r = Game::resume(
                            format!("g{seed}"),
                            &record,
                            &NoBots,
                            Box::new(Ticks(Default::default())),
                        )
                        .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
                        resumed += 1;
                        assert_eq!(
                            r.record().entries,
                            record.entries,
                            "seed {seed}: the record kept"
                        );
                        let mut routs = r.handle(human, join());
                        // Answer for answer, both games alike.
                        for step in 0..40 {
                            let (Some(a), Some(b)) =
                                (pending(&outs).cloned(), pending(&routs).cloned())
                            else {
                                assert_eq!(g.is_over(), r.is_over(), "seed {seed} step {step}");
                                break;
                            };
                            assert_eq!(a.decision, b.decision, "seed {seed} step {step}");
                            let keys = |d: &zvtes_api::Decision| -> Vec<_> {
                                d.options.iter().map(|o| (o.index, o.key.clone())).collect()
                            };
                            assert_eq!(keys(&a), keys(&b), "seed {seed} step {step}: the options");
                            let option = a.options[rng.below(a.options.len())].index;
                            let answer = |decision| {
                                cmd(Command::Answer {
                                    decision,
                                    option,
                                    card: named(&a),
                                })
                            };
                            outs = g.handle(human, answer(a.decision));
                            routs = r.handle(human, answer(b.decision));
                        }
                        let decisions = |g: &Game| -> Vec<_> {
                            g.record()
                                .entries
                                .iter()
                                .filter_map(|e| match e {
                                    Entry::Decision {
                                        decision, choice, ..
                                    } => Some((*decision, choice.clone())),
                                    _ => None,
                                })
                                .collect()
                        };
                        assert_eq!(
                            decisions(&g),
                            decisions(&r),
                            "seed {seed}: the records alike"
                        );
                    }
                    (undone, resumed, allocated, voted)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let undone: usize = parts.iter().map(|p| p.0).sum();
    let resumed: usize = parts.iter().map(|p| p.1).sum();
    let allocated: usize = parts.iter().map(|p| p.2).sum();
    let voted: usize = parts.iter().map(|p| p.3).sum();
    assert!(
        resumed > 0 && undone > 0,
        "{resumed} resumed, {undone} undos, {allocated} allocations, {voted} vote orders"
    );
}

/// An undo to a decision a setting now passes (`PromptMode::Smart` turned on
/// since it was answered): the record's undo first, its `to` the decision
/// undone to, the decisions the game took on from it after (docs/protocol.md
/// §11: the numbers repeat from `to`), so the record replays and resumes as
/// the game went.
#[test]
fn an_undo_to_a_decision_now_passed_resumes_as_it_was() {
    let prompt_mode = |mode| {
        cmd(Command::Settings(SettingsPatch {
            prompt_mode: Some(mode),
            ..SettingsPatch::default()
        }))
    };
    let found = std::sync::Mutex::new(None);
    let done = std::sync::atomic::AtomicBool::new(false);
    let next = std::sync::atomic::AtomicU32::new(1);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| loop {
                    if done.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed > 200 {
                        break;
                    }
                    let mut g = game(seed, Settings::default());
                    let human = g.human();
                    let mut rng = Rng(seed as u64 * 7 + 1);
                    let send = |g: &mut Game, c: In| {
                        let outs = g.handle(human, c);
                        pending(&outs)
                            .cloned()
                            .or_else(|| pending(&g.handle(human, join())).cloned())
                    };
                    let Some(mut d) = send(&mut g, join()) else {
                        continue;
                    };
                    for step in 0..200usize {
                        if step.is_multiple_of(8) && done.load(std::sync::atomic::Ordering::Relaxed)
                        {
                            return;
                        }
                        let option = d.options[rng.below(d.options.len())].index;
                        let answer = Command::Answer {
                            decision: d.decision,
                            option,
                            card: named(&d),
                        };
                        if send(&mut g, cmd(answer)).is_none() {
                            break;
                        }
                        let Some(b) = send(&mut g, prompt_mode(zvtes_api::PromptMode::Smart))
                        else {
                            break;
                        };
                        if b.undo && b.decision != d.decision && rng.below(3) == 0 {
                            let decision = b.decision;
                            let outs = g.handle(human, cmd(Command::Undo { decision }));
                            let told = outs.iter().find_map(|o| match &o.message {
                                Message::Events { events, .. } => {
                                    events.iter().find_map(|e| match e.kind {
                                        zvtes_api::EventKind::Undone { to, .. } => Some(to),
                                        _ => None,
                                    })
                                }
                                _ => None,
                            });
                            let Some(after) = pending(&outs)
                                .cloned()
                                .or_else(|| pending(&g.handle(human, join())).cloned())
                            else {
                                break;
                            };
                            if after.decision > d.decision {
                                assert_eq!(told, Some(d.decision), "seed {seed}: the undone event");
                                let mut slot = found.lock().unwrap();
                                if slot.is_none() {
                                    *slot = Some((g.record().clone(), d.decision));
                                    done.store(true, std::sync::atomic::Ordering::Relaxed);
                                }
                                return;
                            }
                        }
                        let Some(next_d) = send(&mut g, prompt_mode(zvtes_api::PromptMode::All))
                        else {
                            break;
                        };
                        d = next_d;
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
    });
    let (record, n) = found
        .into_inner()
        .unwrap()
        .expect("an undo to a decision now passed");
    let undone = record.entries.iter().rev().find_map(|e| match e {
        Entry::Undo { to, .. } => Some(*to),
        _ => None,
    });
    assert_eq!(undone, Some(n), "the undo's decision");
    let (_, stopped, resumed) = reads(&record);
    assert_eq!((stopped, resumed), (None, None), "replayed and resumed");
}

fn political_deck() -> &'static zvtes_api::DeckList {
    static DECK: std::sync::OnceLock<zvtes_api::DeckList> = std::sync::OnceLock::new();
    DECK.get_or_init(|| {
        use zvtes::library::{CardType, LIBRARY};
        let pol_ids: std::collections::HashSet<String> = LIBRARY
            .iter()
            .filter(|c| c.types.contains(&CardType::PoliticalAction))
            .map(|c| c.id.to_string())
            .collect();
        let decks = zvtes_host::catalog();
        decks
            .iter()
            .max_by_key(|(_, list)| {
                list.iter()
                    .filter(|(id, _)| pol_ids.contains(id.as_str()))
                    .map(|(_, &n)| n)
                    .sum::<u32>()
            })
            .unwrap()
            .1
            .clone()
    })
}

/// A vote order (`vote_all`) and an allocation answered whole
/// (`allocate`) resume as they were taken: the resumed game at the same
/// decision, its undo where the original's is, and on as the original
/// plays (each game found where it first offers one).
#[test]
fn a_resumed_game_keeps_its_vote_orders_and_allocations() {
    let political = political_deck();
    let voted = std::sync::atomic::AtomicBool::new(false);
    let allocated = std::sync::atomic::AtomicBool::new(false);
    let next = std::sync::atomic::AtomicU64::new(1);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|sc| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| loop {
                    if voted.load(std::sync::atomic::Ordering::Relaxed)
                        && allocated.load(std::sync::atomic::Ordering::Relaxed)
                    {
                        break;
                    }
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed > 200 {
                        break;
                    }
                    let seat = seed as usize % 4;
                    let mut s = spec(seed, seat, Settings::default());
                    s.seats[seat].deck = political.clone();
                    let mut g = Game::new(
                        format!("va{seed}"),
                        s,
                        &NoBots,
                        Box::new(Ticks(Default::default())),
                    )
                    .unwrap();
                    let human = g.human();
                    let mut rng = Rng(seed * 17 + 3);
                    let mut outs = g.handle(human, join());
                    let mut taken = None;
                    let mut steps = 0usize;
                    while !g.is_over() && taken.is_none() {
                        steps += 1;
                        if steps.is_multiple_of(8)
                            && voted.load(std::sync::atomic::Ordering::Relaxed)
                            && allocated.load(std::sync::atomic::Ordering::Relaxed)
                        {
                            break;
                        }
                        let Some(d) = pending(&outs).cloned() else {
                            break;
                        };
                        let c = match (d.votes, d.allocation.as_ref()) {
                            (Some(v), _)
                                if !voted.load(std::sync::atomic::Ordering::Relaxed)
                                    && v.favor + v.against > 0 =>
                            {
                                taken = Some("vote");
                                Command::VoteAll {
                                    decision: d.decision,
                                    favor: v.favor > 0,
                                }
                            }
                            (_, Some(a))
                                if !allocated.load(std::sync::atomic::Ordering::Relaxed)
                                    && amounts(a, &mut Rng(1)).is_some() =>
                            {
                                taken = Some("allocation");
                                Command::Allocate {
                                    decision: d.decision,
                                    amounts: amounts(a, &mut rng).expect("amounts"),
                                }
                            }
                            _ => {
                                let plays: Vec<_> = d
                                    .options
                                    .iter()
                                    .filter(|o| o.key.kind == OptionKind::Play)
                                    .collect();
                                let o = if !plays.is_empty() && rng.below(2) == 0 {
                                    plays[rng.below(plays.len())]
                                } else {
                                    &d.options[rng.below(d.options.len())]
                                };
                                Command::Answer {
                                    decision: d.decision,
                                    option: o.index,
                                    card: named(&d),
                                }
                            }
                        };
                        outs = g.handle(human, cmd(c));
                    }
                    let (Some(kind), false) = (taken, g.is_over()) else {
                        continue;
                    };
                    let before = pending(&outs).cloned().expect("a decision");
                    let mut r = Game::resume(
                        format!("g{seed}"),
                        g.record(),
                        &NoBots,
                        Box::new(Ticks(Default::default())),
                    )
                    .unwrap_or_else(|e| panic!("seed {seed} ({kind}): {e}"));
                    let mut routs = r.handle(human, join());
                    let now = pending(&routs).cloned().expect("a decision");
                    assert_eq!(
                        (now.decision, now.undo),
                        (before.decision, before.undo),
                        "seed {seed} ({kind})"
                    );
                    if before.undo {
                        outs = g.handle(
                            human,
                            cmd(Command::Undo {
                                decision: before.decision,
                            }),
                        );
                        routs = r.handle(
                            human,
                            cmd(Command::Undo {
                                decision: now.decision,
                            }),
                        );
                        assert_eq!(
                            pending(&outs).map(|d| d.decision),
                            pending(&routs).map(|d| d.decision),
                            "seed {seed} ({kind}): the undo"
                        );
                    }
                    for step in 0..15 {
                        let (Some(a), Some(b)) =
                            (pending(&outs).cloned(), pending(&routs).cloned())
                        else {
                            break;
                        };
                        assert_eq!(a.decision, b.decision, "seed {seed} ({kind}) step {step}");
                        let option = a.options[rng.below(a.options.len())].index;
                        let answer = |decision| {
                            cmd(Command::Answer {
                                decision,
                                option,
                                card: named(&a),
                            })
                        };
                        outs = g.handle(human, answer(a.decision));
                        routs = r.handle(human, answer(b.decision));
                    }
                    match kind {
                        "vote" => voted.store(true, std::sync::atomic::Ordering::Relaxed),
                        _ => allocated.store(true, std::sync::atomic::Ordering::Relaxed),
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
    });
    assert!(
        voted.load(std::sync::atomic::Ordering::Relaxed)
            && allocated.load(std::sync::atomic::Ordering::Relaxed),
        "vote order and allocation both resumed"
    );
}

/// A bot that plays otherwise each time it is made (as a changed engine
/// or new weights would), recorded alike: a resumed game reaches its
/// decision only by taking the bots' moves as recorded.
struct Fickle(std::cell::Cell<u64>);

impl Bots for Fickle {
    fn profiles(&self) -> Vec<String> {
        vec!["fickle".into()]
    }
    fn make(
        &self,
        profile: &str,
        seed: u64,
    ) -> Option<(Box<dyn zvtes::agent::Agent>, zvtes_api::record::BotRecord)> {
        (profile == "fickle").then(|| {
            self.0.set(self.0.get() + 1);
            let agent = zvtes::agent::RandomLegal::new(seed.wrapping_mul(1000) + self.0.get());
            let r = zvtes_api::record::BotRecord {
                seat: 0,
                profile: "fickle".into(),
                kind: "random".into(),
                weights: None,
                temperature: None,
                seed,
                nudges: Default::default(),
            };
            (Box::new(agent) as Box<dyn zvtes::agent::Agent>, r)
        })
    }
}

#[test]
fn a_resumed_games_bots_take_their_recorded_moves() {
    let bots = Fickle(Default::default());
    let mut checked = 0;
    for seed in 1..=6 {
        let mut s = spec(seed, 0, Settings::default());
        for seat in &mut s.seats[1..] {
            seat.player = Player::Bot {
                profile: "fickle".into(),
            };
        }
        let mut g = Game::new(
            format!("f{seed}"),
            s,
            &bots,
            Box::new(Ticks(Default::default())),
        )
        .unwrap();
        let mut rng = Rng(seed * 3 + 1);
        let mut outs = g.handle(0, join());
        for _ in 0..40 {
            let Some(d) = pending(&outs).cloned() else {
                break;
            };
            let option = d.options[rng.below(d.options.len())].index;
            outs = g.handle(
                0,
                cmd(Command::Answer {
                    decision: d.decision,
                    option,
                    card: named(&d),
                }),
            );
        }
        let Some(before) = pending(&outs).cloned() else {
            continue;
        };
        let mut r = Game::resume(
            format!("f{seed}"),
            g.record(),
            &bots,
            Box::new(Ticks(Default::default())),
        )
        .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        let after = pending(&r.handle(0, join())).cloned().expect("a decision");
        assert_eq!(before.decision, after.decision, "seed {seed}");
        assert_eq!(
            before.options.iter().map(|o| &o.key).collect::<Vec<_>>(),
            after.options.iter().map(|o| &o.key).collect::<Vec<_>>(),
            "seed {seed}"
        );
        checked += 1;
    }
    assert!(checked > 0);
}

/// The record of the first game from `seed` on still going after
/// `answers` of the human's answers.
fn midgame(seed: u32, answers: usize) -> zvtes_api::record::GameRecord {
    played(seed, answers, |seed| game(seed, Settings::default()))
}

/// As `midgame`, the seats playing four precons named, so its deal reads
/// no catalog index (the catalog grows with each cards round).
fn precon_midgame(seed: u32, answers: usize) -> zvtes_api::record::GameRecord {
    const DECKS: [&str; 4] = [
        "Hecata (Fifth Edition)",
        "Lasombra (Fifth Edition)",
        "Malkavian (Fifth Edition)",
        "Nosferatu (Fifth Edition)",
    ];
    let catalog = catalog();
    played(seed, answers, |seed| {
        let mut s = spec(seed.into(), seed as usize % 4, Settings::default());
        for (seat, name) in s.seats.iter_mut().zip(DECKS) {
            seat.deck = catalog
                .iter()
                .find(|(n, _)| n == name)
                .expect(name)
                .1
                .clone();
        }
        Game::new(
            format!("p{seed}"),
            s,
            &NoBots,
            Box::new(Ticks(Default::default())),
        )
        .unwrap()
    })
}

fn played(
    seed: u32,
    answers: usize,
    mut make: impl FnMut(u32) -> Game,
) -> zvtes_api::record::GameRecord {
    for seed in seed.. {
        let mut g = make(seed);
        let human = g.human();
        let mut rng = Rng(seed as u64 * 7 + 3);
        let mut outs = g.handle(human, join());
        for _ in 0..answers {
            let Some(d) = pending(&outs).cloned() else {
                break;
            };
            let option = d.options[rng.below(d.options.len())].index;
            outs = g.handle(
                human,
                cmd(Command::Answer {
                    decision: d.decision,
                    option,
                    card: named(&d),
                }),
            );
        }
        if !g.is_over() {
            return g.record().clone();
        }
    }
    unreachable!()
}

/// The decision entries' positions in `entries`.
fn decision_entries(record: &zvtes_api::record::GameRecord) -> Vec<usize> {
    (0..record.entries.len())
        .filter(|&i| matches!(record.entries[i], Entry::Decision { .. }))
        .collect()
}

/// How far a record reads: its replay's decisions, the reason it stops,
/// and its resumed game's error.
fn reads(record: &zvtes_api::record::GameRecord) -> (usize, Option<String>, Option<String>) {
    let replay = zvtes_host::replay::Replay::new(record).unwrap();
    let read = replay.read(usize::MAX).1;
    let mut r = zvtes_host::replay::Replayer::new(record).unwrap();
    let why = loop {
        match r.step() {
            zvtes_host::replay::Step::Decision(d) if d.chosen.is_some() => r.take(),
            zvtes_host::replay::Step::Stopped { why, .. } => break Some(why),
            _ => break None,
        }
    };
    let resumed = Game::resume(
        "r".into(),
        record,
        &NoBots,
        Box::new(Ticks(Default::default())),
    )
    .err();
    (read, why, resumed)
}

/// A rules change moving hidden state with no decision (docs/protocol.md
/// §11): a record from 2.4.0 stops at the first decision whose position
/// differs from the one recorded, replayed and resumed alike, though its
/// choice is still offered.
#[test]
fn a_record_stops_where_its_position_differs() {
    let record = midgame(1, 30);
    let at = decision_entries(&record);
    assert_eq!(
        reads(&record),
        (at.len(), None, None),
        "the record reads whole"
    );
    let k = at.len() / 2;
    let mut moved = record.clone();
    let Entry::Decision {
        digest, decision, ..
    } = &mut moved.entries[at[k]]
    else {
        unreachable!()
    };
    *digest = Some("0123456789abcdef".into());
    let why = format!("decision {decision}: the position differs from the record's");
    assert_eq!(reads(&moved), (k, Some(why.clone()), Some(why)));
}

/// The Passes recorded in a window a later engine no longer asks are read
/// past when the next decision is the one asked, in its window and
/// position (a replay; a resumed game ends there); a window newly asked
/// stops the record.
#[test]
fn a_pass_in_a_window_gone_is_read_past_and_a_window_newly_asked_stops() {
    let record = midgame(2, 30);
    let at = decision_entries(&record);
    let pass = at
        .iter()
        .find_map(|&i| match &record.entries[i] {
            Entry::Decision { choice, .. } if choice.kind == OptionKind::Pass => {
                Some(choice.clone())
            }
            _ => None,
        })
        .expect("a pass");
    let k = at.len() / 2;
    let Entry::Decision {
        decision,
        seat,
        window: Some(window),
        digest,
        ..
    } = record.entries[at[k]].clone()
    else {
        unreachable!()
    };
    let gone = if window == zvtes_api::ids::Window::ActionAfterResolution {
        zvtes_api::ids::Window::MinionPhase
    } else {
        zvtes_api::ids::Window::ActionAfterResolution
    };
    // The window gone, as an older engine recorded it: two seats' Passes
    // there before the decision asked, every number after them two up.
    let mut older = record.clone();
    for e in &mut older.entries[at[k]..] {
        match e {
            Entry::Decision { decision: n, .. } => *n += 2,
            Entry::Undo { to, .. } => *to += 2,
            _ => {}
        }
    }
    for (i, s) in [seat, (seat + 1) % 4].into_iter().enumerate() {
        older.entries.insert(
            at[k] + i,
            Entry::Decision {
                decision: decision + i as u64,
                seat: s,
                at: 0,
                option: 0,
                choice: pass.clone(),
                by: zvtes_api::record::By::Bot,
                forced: false,
                shown: None,
                window: Some(gone),
                digest: digest.clone(),
            },
        );
    }
    // Replayed, read past; resumed, the game ends there (its numbers would
    // no longer be the session's).
    let why =
        format!("decision {decision}: seat {seat} asked in {window:?}, the record's in {gone:?}");
    assert_eq!(
        reads(&older),
        (at.len(), None, Some(why.clone())),
        "read past the window gone"
    );
    // Each decision read names the entry it took, the Passes skipped.
    let mut taken = vec![];
    let mut r = zvtes_host::replay::Replayer::new(&older).unwrap();
    while let zvtes_host::replay::Step::Decision(d) = r.step() {
        let Some(entry) = d.entry else { break };
        taken.push(entry);
        r.take();
    }
    let kept: Vec<usize> = decision_entries(&older)
        .into_iter()
        .filter(|&i| i != at[k] && i != at[k] + 1)
        .collect();
    assert_eq!(taken, kept, "the entries taken");
    // The window newly asked: the record's decision taken in another one.
    let mut newer = record.clone();
    let Entry::Decision { window: w, .. } = &mut newer.entries[at[k]] else {
        unreachable!()
    };
    *w = Some(gone);
    assert_eq!(reads(&newer), (k, Some(why.clone()), Some(why)));
}

/// A Pass recorded by a seat a later engine elides there, its other
/// options since refused (a second Wall of Filth before spec §1.1.3), is
/// read past; the same Pass by a seat it did not elide stops the record.
#[test]
fn a_pass_by_a_seat_now_elided_is_read_past() {
    // A decision with a seat's lone Pass elided before it, not its own.
    let (record, k, elided) = (2..)
        .find_map(|seed| {
            let record = midgame(seed, 30);
            let replay = zvtes_host::replay::Replay::new(&record).unwrap();
            let mut e = replay.deal();
            let mut reader = replay.reader();
            let mut seen = 0;
            for k in 0.. {
                let zvtes::game::Step::Decision(req) = e.run() else {
                    return None;
                };
                let notes = e.elided_passes.as_deref().unwrap();
                if let Some(&(seat, window)) = notes[seen..]
                    .iter()
                    .find(|(s, w)| *s != req.seat && *w == req.window)
                {
                    return Some((record, k, (seat.0, window)));
                }
                seen = notes.len();
                let Some(Ok(i)) = reader.next(&e, &req) else {
                    return None;
                };
                e.choose(i);
            }
            None
        })
        .unwrap();
    let at = decision_entries(&record);
    let pass = at
        .iter()
        .find_map(|&i| match &record.entries[i] {
            Entry::Decision { choice, .. } if choice.kind == OptionKind::Pass => {
                Some(choice.clone())
            }
            _ => None,
        })
        .expect("a pass");
    let Entry::Decision {
        decision,
        seat,
        window,
        digest,
        ..
    } = record.entries[at[k]].clone()
    else {
        unreachable!()
    };
    assert_eq!(window, Some(zvtes_host::ids::window(elided.1)));
    // A Pass there before the decision asked, as an older engine recorded
    // it, every number after it one up.
    let older = |by: u8| {
        let mut older = record.clone();
        for e in &mut older.entries[at[k]..] {
            match e {
                Entry::Decision { decision: n, .. } => *n += 1,
                Entry::Undo { to, .. } => *to += 1,
                _ => {}
            }
        }
        older.entries.insert(
            at[k],
            Entry::Decision {
                decision,
                seat: by,
                at: 0,
                option: 0,
                choice: pass.clone(),
                by: zvtes_api::record::By::Bot,
                forced: false,
                shown: None,
                window,
                digest: digest.clone(),
            },
        );
        older
    };
    let (read, stopped, _) = reads(&older(elided.0));
    assert_eq!((read, stopped), (at.len(), None), "read past the Pass");
    let other = (0..4).find(|&s| s != elided.0 && s != seat).unwrap();
    let why = format!("decision {decision}: seat {seat} asked, the record's is seat {other}'s");
    let (read, stopped, _) = reads(&older(other));
    assert_eq!((read, stopped), (k, Some(why)), "a seat not elided");
}

/// The digest is stable (docs/protocol.md §11): a fixed deal's first
/// decisions, pinned. It moves only when the position does (the four
/// precons' lists, the dealing, the first turns' rules); its definition is
/// frozen (a new one read by the record's `protocol`).
#[test]
fn the_position_digests_of_a_fixed_deal_are_pinned() {
    let record = precon_midgame(3, 4);
    let digests: Vec<String> = record
        .entries
        .iter()
        .filter_map(|e| match e {
            Entry::Decision { digest, .. } => digest.clone(),
            _ => None,
        })
        .take(4)
        .collect();
    assert_eq!(
        digests,
        [
            "c46aac0b80f0bc21",
            "4235f3dba17d4aff",
            "3eb21c80cade145d",
            "8122b40624215637"
        ]
    );
}

/// The digest's whole definition pinned on a position built by hand: a
/// ready minion with a card on it, a locked one, one in torpor, a card on
/// the table, an uncontrolled vampire with counters, a burned vampire.
#[test]
fn the_digest_of_a_built_position_is_pinned() {
    use zvtes::copies::{CopyId, Untracked};
    use zvtes::ids::{MinionId, SeatId};
    use zvtes::state::{CardInPlay, Minion, MinionKind, UncontrolledSlot};
    let crypt = |n: &str| {
        zvtes::crypt::CRYPT
            .iter()
            .position(|c| c.name == n)
            .unwrap() as u16
    };
    let library = |n: &str| {
        zvtes::library::LIBRARY
            .iter()
            .position(|c| c.name == n)
            .unwrap() as u16
    };
    let record = precon_midgame(3, 4);
    let mut e = zvtes_host::replay::Replay::new(&record).unwrap().deal();
    let st = &mut e.state;
    let first = st.minions.len() as u32;
    st.minions.push(Minion::new(
        SeatId(0),
        MinionKind::Vampire(crypt("Martina Srnankova")),
        3,
    ));
    st.minions.push(Minion {
        locked: true,
        ..Minion::new(SeatId(0), MinionKind::Vampire(crypt("Joaquín de Cádiz")), 1)
    });
    st.minions.push(Minion {
        in_torpor: true,
        ..Minion::new(SeatId(1), MinionKind::Vampire(crypt("Jean-François")), 0)
    });
    st.cards.push(CardInPlay::entering(
        library("Laptop Computer"),
        CopyId::NONE,
        SeatId(0),
        Some(MinionId(first)),
        0,
    ));
    st.cards.push(CardInPlay::entering(
        library("Baltimore Purge"),
        CopyId::NONE,
        SeatId(1),
        None,
        0,
    ));
    st.seats[2].uncontrolled.push(UncontrolledSlot {
        card: crypt("Tabitha Fisk"),
        copy: Untracked(CopyId::NONE),
        counters: 2,
        banished: None,
    });
    st.seats[3]
        .ash_crypt
        .put(crypt("Elisha Tucker"), CopyId::NONE);
    assert_eq!(zvtes_host::digest::digest(&e), "037bba017cbf8ed3");
    // Legacy pre-2.42 SplitMix64 deal keeps the original pinned digest.
    let mut legacy = record;
    legacy.protocol = "2.41.0".into();
    let mut e_legacy = zvtes_host::replay::Replay::new(&legacy).unwrap().deal();
    let st = &mut e_legacy.state;
    let first = st.minions.len() as u32;
    st.minions.push(Minion::new(
        SeatId(0),
        MinionKind::Vampire(crypt("Martina Srnankova")),
        3,
    ));
    st.minions.push(Minion {
        locked: true,
        ..Minion::new(SeatId(0), MinionKind::Vampire(crypt("Joaquín de Cádiz")), 1)
    });
    st.minions.push(Minion {
        in_torpor: true,
        ..Minion::new(SeatId(1), MinionKind::Vampire(crypt("Jean-François")), 0)
    });
    st.cards.push(CardInPlay::entering(
        library("Laptop Computer"),
        CopyId::NONE,
        SeatId(0),
        Some(MinionId(first)),
        0,
    ));
    st.cards.push(CardInPlay::entering(
        library("Baltimore Purge"),
        CopyId::NONE,
        SeatId(1),
        None,
        0,
    ));
    st.seats[2].uncontrolled.push(UncontrolledSlot {
        card: crypt("Tabitha Fisk"),
        copy: Untracked(CopyId::NONE),
        counters: 2,
        banished: None,
    });
    st.seats[3]
        .ash_crypt
        .put(crypt("Elisha Tucker"), CopyId::NONE);
    assert_eq!(zvtes_host::digest::digest(&e_legacy), "10d41669a03aeac7");
}

/// A created vampire banished to an uncontrolled region (its slot has no
/// crypt card: Childe of the Revolution, banished) digests and is viewed
/// by its library card.
#[test]
fn a_banished_created_vampire_digests_by_its_card() {
    use zvtes::copies::{CopyId, Untracked};
    use zvtes::ids::{MinionId, SeatId};
    use zvtes::state::{Banished, CardId, Minion, MinionKind, UncontrolledSlot, CREATED, NEWBORN};
    let embrace = zvtes::state::find_library("Childe of the Revolution");
    let record = precon_midgame(3, 4);
    let mut e = zvtes_host::replay::Replay::new(&record).unwrap().deal();
    let m = MinionId(e.state.minions.len() as u32);
    let created = MinionKind::Created {
        card: embrace,
        id: CardId(0),
        clan: Some("Brujah"),
        sect: zvtes::crypt::Sect::Camarilla,
        born: &NEWBORN,
    };
    e.state.minions.push(Minion {
        in_play: false,
        ..Minion::new(SeatId(1), created, 0)
    });
    let before = zvtes_host::digest::digest(&e);
    e.state.seats[2].uncontrolled.push(UncontrolledSlot {
        card: CREATED,
        copy: Untracked(CopyId::NONE),
        counters: 2,
        banished: Some(Banished {
            minion: m,
            cards: Vec::new(),
        }),
    });
    assert_ne!(zvtes_host::digest::digest(&e), before);
    // Viewed by its library card, by every seat.
    let decks = zvtes_host::numbering::Decks::dealt(&e);
    let names = vec![String::new(); e.state.seats.len()];
    for s in 0..e.state.seats.len() {
        let mut v = zvtes_host::view::Viewer::new(Some(SeatId(s as u8)));
        let view = v.view(&e, &decks, &names);
        let slot = view.seats[2].uncontrolled.last().expect("the slot");
        assert!(slot.banished && !slot.card.crypt, "seat {s}: {slot:?}");
    }
}

/// Against bots, undo takes back the human's previous decision whatever
/// the bots decided or was revealed since, one human decision at each
/// undo, and the bots answer again as they did (owner, 2026-10-18:
/// "cancel anything anytime"); the record still reads whole.
#[test]
fn undo_against_bots_walks_back_across_their_decisions_and_reveals() {
    let keys = |d: &zvtes_api::Decision| -> Vec<_> {
        d.options.iter().map(|o| (o.index, o.key.clone())).collect()
    };
    let limit = if quick() { 6 } else { 24 };
    let next = std::sync::atomic::AtomicU32::new(1);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(limit as usize);
    let parts: Vec<(usize, usize, usize)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let (mut crossed, mut revealed, mut checked) = (0, 0, 0);
                    loop {
                        let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if seed > limit {
                            break;
                        }
                        let mut g = game(seed, Settings::default());
                        let human = g.human();
                        let mut rng = Rng(seed as u64 * 11 + 1);
                        let mut outs = g.handle(human, join());
                        // Human decisions asked, option answered, and whether
                        // a card was revealed since the previous one.
                        let mut asked: Vec<(zvtes_api::Decision, u32, bool)> = Vec::new();
                        let mut shown = false;
                        for _ in 0..40 {
                            let Some(d) = pending(&outs).cloned() else {
                                break;
                            };
                            assert_eq!(d.undo, !asked.is_empty(), "seed {seed}: undo once decided");
                            let option = d.options[rng.below(d.options.len())].index;
                            asked.push((d.clone(), option, shown));
                            outs = g.handle(
                                human,
                                cmd(Command::Answer {
                                    decision: d.decision,
                                    option,
                                    card: named(&d),
                                }),
                            );
                            if pending(&outs).is_none() && !g.is_over() {
                                outs.extend(g.handle(human, join()));
                            }
                            shown = outs.iter().any(|o| match &o.message {
                                Message::Events { events, .. } => events
                                    .iter()
                                    .any(|e| matches!(e.kind, EventKind::Revealed { .. })),
                                _ => false,
                            });
                            // Undone right after a reveal, when one comes.
                            if shown && asked.len() >= 2 && pending(&outs).is_some() {
                                break;
                            }
                        }
                        if g.is_over() || asked.len() < 2 {
                            continue;
                        }
                        let now = pending(&outs).cloned().expect("a decision");
                        let (last, _, r) = asked[asked.len() - 1].clone();
                        let (before, option, _) = asked[asked.len() - 2].clone();
                        crossed += usize::from(now.decision > last.decision + 1);
                        revealed += usize::from(r || shown);
                        // Twice back: each undo one human decision.
                        outs = g.handle(
                            human,
                            cmd(Command::Undo {
                                decision: now.decision,
                            }),
                        );
                        let d = pending(&outs).cloned().expect("undone");
                        assert_eq!(
                            (d.decision, keys(&d)),
                            (last.decision, keys(&last)),
                            "seed {seed}"
                        );
                        outs = g.handle(
                            human,
                            cmd(Command::Undo {
                                decision: d.decision,
                            }),
                        );
                        let d = pending(&outs).cloned().expect("undone twice");
                        assert_eq!(
                            (d.decision, keys(&d)),
                            (before.decision, keys(&before)),
                            "seed {seed}"
                        );
                        // Answered again as before: bots answer as they did.
                        outs = g.handle(
                            human,
                            cmd(Command::Answer {
                                decision: d.decision,
                                option,
                                card: named(&d),
                            }),
                        );
                        let d = pending(&outs).cloned().expect("asked again");
                        assert_eq!(
                            (d.decision, keys(&d)),
                            (last.decision, keys(&last)),
                            "seed {seed}: the bots alike"
                        );
                        let (_, stop, resumed) = reads(g.record());
                        assert_eq!(
                            (stop, resumed),
                            (None, None),
                            "seed {seed}: the record reads whole and resumes"
                        );
                        checked += 1;
                    }
                    (crossed, revealed, checked)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let crossed: usize = parts.iter().map(|p| p.0).sum();
    let revealed: usize = parts.iter().map(|p| p.1).sum();
    let checked: usize = parts.iter().map(|p| p.2).sum();
    assert!(
        checked > 0 && crossed > 0 && revealed > 0,
        "{checked} checked, {crossed} across bots, {revealed} past a reveal"
    );
}

/// Against bots, a vote order (`vote_all`) is undone too: a decision
/// asked later in its polling can be taken back to the order's decision,
/// the order gone, and given again it goes as it went.
#[test]
fn undo_against_bots_takes_back_a_vote_order() {
    let keys = |d: &zvtes_api::Decision| -> Vec<_> {
        d.options.iter().map(|o| (o.index, o.key.clone())).collect()
    };
    let polling = |d: &zvtes_api::Decision| {
        d.view
            .referendum
            .as_ref()
            .is_some_and(|r| r.step == zvtes_api::ids::ReferendumStep::Polling)
    };
    let want = if quick() { 1 } else { 3 };
    let political = political_deck();
    let checked = std::sync::atomic::AtomicUsize::new(0);
    let next = std::sync::atomic::AtomicU64::new(1);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|sc| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| loop {
                    if checked.load(std::sync::atomic::Ordering::Relaxed) >= want {
                        break;
                    }
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed > 500 {
                        break;
                    }
                    let seat = seed as usize % 4;
                    let mut s = spec(seed, seat, Settings::default());
                    s.seats[seat].deck = political.clone();
                    let mut g = Game::new(
                        format!("v{seed}"),
                        s,
                        &NoBots,
                        Box::new(Ticks(Default::default())),
                    )
                    .unwrap();
                    let human = g.human();
                    let mut rng = Rng(seed * 7 + 3);
                    let mut outs = g.handle(human, join());
                    let mut ordered: Option<(zvtes_api::Decision, bool)> = None;
                    for step in 0..3000usize {
                        if step.is_multiple_of(8)
                            && checked.load(std::sync::atomic::Ordering::Relaxed) >= want
                        {
                            break;
                        }
                        let Some(d) = pending(&outs).cloned() else {
                            break;
                        };
                        if let Some((at, favor)) = ordered.clone().filter(|_| polling(&d)) {
                            assert!(d.undo, "seed {seed}: undo under a vote order");
                            outs = g.handle(
                                human,
                                cmd(Command::Undo {
                                    decision: d.decision,
                                }),
                            );
                            let back = pending(&outs).cloned().expect("undone");
                            assert_eq!(
                                (back.decision, keys(&back)),
                                (at.decision, keys(&at)),
                                "seed {seed}: back to the order's decision"
                            );
                            outs = g.handle(
                                human,
                                cmd(Command::VoteAll {
                                    decision: back.decision,
                                    favor,
                                }),
                            );
                            let again = pending(&outs).cloned().expect("asked again");
                            assert_eq!(
                                (again.decision, keys(&again)),
                                (d.decision, keys(&d)),
                                "seed {seed}: the order goes as it went"
                            );
                            let (_, stop, resumed) = reads(g.record());
                            assert_eq!(
                                (stop, resumed),
                                (None, None),
                                "seed {seed}: the record reads whole and resumes"
                            );
                            checked.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            break;
                        }
                        if !polling(&d) {
                            ordered = None;
                        }
                        let c = match d.votes.filter(|v| v.favor + v.against > 0) {
                            Some(v) if ordered.is_none() => {
                                ordered = Some((d.clone(), v.favor > 0));
                                Command::VoteAll {
                                    decision: d.decision,
                                    favor: v.favor > 0,
                                }
                            }
                            _ => {
                                let plays: Vec<_> = d
                                    .options
                                    .iter()
                                    .filter(|o| o.key.kind == OptionKind::Play)
                                    .collect();
                                let o = match plays.is_empty() || rng.below(2) == 0 {
                                    true => &d.options[rng.below(d.options.len())],
                                    false => plays[rng.below(plays.len())],
                                };
                                Command::Answer {
                                    decision: d.decision,
                                    option: o.index,
                                    card: named(&d),
                                }
                            }
                        };
                        outs = g.handle(human, cmd(c));
                        if pending(&outs).is_none() && !g.is_over() {
                            outs.extend(g.handle(human, join()));
                        }
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
    });
    assert!(
        checked.load(std::sync::atomic::Ordering::Relaxed) >= want,
        "decisions asked under a vote order"
    );
}

/// A two-player game takes VEKN's two-player decks only (rules-digest
/// §18.5): a precon refused at 2 seats, naming exactly its cards off the
/// variant's list; the same precon plays at 4; two suggested lists play.
#[test]
fn two_seats_take_the_variant_s_decks_only() {
    use zvtes_api::message::SpecError;
    let data: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/two-player.json")).unwrap();
    let allowed: Vec<String> = data["allowed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].to_string())
        .collect();
    let precon = zvtes_host::catalog()[0].1.clone();
    let lists = zvtes_host::two_player_catalog();
    let new = |s: GameSpec| Game::new("g".into(), s, &NoBots, Box::new(Ticks(Default::default())));
    let two = |a: &zvtes_api::DeckList, b: &zvtes_api::DeckList| {
        let mut s = spec(1, 0, Settings::default());
        s.seats.truncate(2);
        s.seats[0].deck = a.clone();
        s.seats[1].deck = b.clone();
        s
    };
    let Err(SpecError::TwoPlayerDeck {
        seat,
        mut cards,
        library,
    }) = new(two(&lists[0].1, &precon))
    else {
        panic!("a precon accepted at two seats");
    };
    let mut off: Vec<String> = precon
        .keys()
        .filter(|id| !allowed.contains(id))
        .cloned()
        .collect();
    cards.sort();
    off.sort();
    assert_eq!((seat, cards), (1, off));
    assert!(library > 60, "{library}");
    let mut four = spec(1, 0, Settings::default());
    four.seats[1].deck = precon.clone();
    assert!(new(four).is_ok(), "a precon at four seats");
    assert!(new(two(&lists[0].1, &lists[1].1)).is_ok());
}

/// Coterie Tactics: the action view names both vampires of a joint block
/// attempt, the second as `joint_blocker` (docs/protocol.md §8's
/// `action`): X attempts, then plays it with Y; the block made, Y picked,
/// X is the joint blocker.
#[test]
fn a_joint_block_attempt_shows_both_vampires() {
    use zvtes::cards::Target;
    use zvtes::crypt::{Sect, Title, CRYPT};
    use zvtes::decision::{ActionKind, Choice};
    use zvtes::game::{Engine, Step};
    use zvtes::ids::SeatId;
    use zvtes::state::find_library;
    let camarilla = |nth: usize| {
        CRYPT
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                c.sect == Some(Sect::Camarilla)
                    && (4..=8).contains(&c.capacity)
                    && c.title == Title::None
                    && !c.imbued
                    && zvtes::cards::vampire(*i as u16).is_none()
            })
            .nth(nth)
            .map(|(i, _)| i as u16)
            .expect("a textless Camarilla vampire")
    };
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    let a = e.add_minion(SeatId(0), camarilla(0), 4, false);
    e.add_minion(SeatId(0), camarilla(1), 4, false);
    let x = e.add_minion(SeatId(1), camarilla(2), 4, false);
    let y = e.add_minion(SeatId(1), camarilla(3), 4, false);
    e.state.minions[a.index()].next_action_stealth = 1;
    // Copies of their own, for the view to number them.
    for (k, m) in e.state.minions.iter_mut().enumerate() {
        m.copy = zvtes::copies::Untracked(zvtes::copies::CopyId(k as u16 + 1));
    }
    e.state.seats[1].hand.push(find_library("Coterie Tactics"));
    let wants = [
        Choice::TakeAction {
            minion: a,
            action: ActionKind::Bleed,
            target: None,
        },
        Choice::DeclareBlock { minion: x },
        Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(x),
            target: Target::Minion(y),
        },
    ];
    for want in wants {
        for _ in 0..50 {
            let Step::Decision(req) = e.run() else {
                panic!("a decision")
            };
            if let Some(i) = req.options.iter().position(|o| *o == want) {
                e.choose(i);
                break;
            }
            let pass = req.options.iter().position(|o| *o == Choice::Pass);
            e.choose(pass.unwrap_or(0));
        }
    }
    let Step::Decision(_) = e.run() else {
        panic!("a decision")
    };
    assert_eq!(e.action().expect("the bleed").joint, Some(y));
    let decks = zvtes_host::numbering::Decks::dealt(&e);
    let names = vec![String::new(); e.state.seats.len()];
    let mut v = zvtes_host::view::Viewer::new(None);
    let view = v.view(&e, &decks, &names);
    let action = view.action.expect("the action");
    let (xr, yr) = (v.minion(&e, x), v.minion(&e, y));
    assert!(xr.is_some() && yr.is_some() && xr != yr);
    assert_eq!((action.blocker, action.joint_blocker), (xr, yr));
    // X's [aus] Eagle's Sight (+1 intercept) meets the stealth: the block
    // succeeds, Y picked as the blocking vampire: in the combat, X is the
    // joint blocker.
    e.state.minions[x.index()].gained_levels = vec!["aus"];
    e.state.seats[1].hand.push(find_library("Eagle's Sight"));
    // A's [cel] Side Strike: the combat's strike step is asked, the block
    // still in view.
    e.state.minions[a.index()].gained_levels = vec!["cel"];
    e.state.seats[0].hand.push(find_library("Side Strike"));
    let sight = Choice::Play {
        card: 0,
        mode: 0,
        actor: Some(x),
        target: Target::None,
    };
    let Step::Decision(req) = e.run() else {
        panic!("a decision")
    };
    let i = req
        .options
        .iter()
        .position(|o| *o == sight)
        .expect("Eagle's Sight");
    e.choose(i);
    let pick_y = Choice::ChooseMinion(y);
    let picked = (0..50).any(|_| {
        let Step::Decision(req) = e.run() else {
            panic!("a decision")
        };
        let at = req.options.iter().position(|o| *o == pick_y);
        let pass = req.options.iter().position(|o| *o == Choice::Pass);
        e.choose(at.or(pass).unwrap_or(0));
        at.is_some()
    });
    assert!(picked, "Y offered as the blocking vampire");
    let Step::Decision(_) = e.run() else {
        panic!("a decision")
    };
    let view = v.view(&e, &decks, &names);
    let action = view.action.expect("the action");
    assert_eq!((action.blocker, action.joint_blocker), (yr, xr));
}

/// Will of the Council's title claim names the torpid prince's title as
/// every other title on the wire, a snake_case id (`view::title_detail`):
/// a primogen bearing it is blocked by a prince of Chicago, who goes to
/// torpor; its `may_take_title` decision's `about.detail` is
/// `prince_of_chicago`.
#[test]
fn a_title_claim_names_the_title_by_its_id() {
    use zvtes::cards::{lookup, Effect, Layer, Scope};
    use zvtes::crypt::{Sect, Title, CRYPT};
    use zvtes::decision::{ActionKind, Choice};
    use zvtes::game::{Engine, Step};
    use zvtes::ids::SeatId;
    use zvtes::state::{find_library, CardId, CardInPlay};
    let camarilla = |nth: usize| {
        CRYPT
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                c.sect == Some(Sect::Camarilla)
                    && (4..=8).contains(&c.capacity)
                    && c.title == Title::None
                    && !c.imbued
                    && zvtes::cards::vampire(*i as u16).is_none()
            })
            .nth(nth)
            .map(|(i, _)| i as u16)
            .expect("a textless Camarilla vampire")
    };
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    let p = e.add_minion(SeatId(0), camarilla(0), 4, false);
    e.add_minion(SeatId(0), camarilla(1), 4, false);
    let z = e.add_minion(SeatId(1), camarilla(2), 0, false);
    e.add_minion(SeatId(1), camarilla(3), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Primogen);
    e.state.minions[z.index()].granted_title = Some(Title::Prince("Chicago"));
    let card = find_library("Will of the Council");
    e.state
        .cards
        .push(CardInPlay::new(card, SeatId(0), Some(p), 0));
    let will = CardId(e.state.cards.len() as u32 - 1);
    for effect in lookup(card).expect("definition").modes[0].effects {
        if let Effect::Layer(modifier) = effect {
            e.state.layers.push(Layer {
                scope: Scope::InPlay,
                modifier: *modifier,
                source: will,
            });
        }
    }
    let wants = [
        Choice::TakeAction {
            minion: p,
            action: ActionKind::Bleed,
            target: None,
        },
        Choice::DeclareBlock { minion: z },
        Choice::ResolveRider { card: will.0 },
    ];
    for want in wants {
        let mut found = None;
        for _ in 0..50 {
            let Step::Decision(req) = e.run() else {
                panic!("a decision")
            };
            if req.options.contains(&want) {
                found = Some(req);
                break;
            }
            let pass = req.options.iter().position(|o| *o == Choice::Pass);
            e.choose(pass.unwrap_or(0));
        }
        let req = found.unwrap_or_else(|| panic!("{want:?} never offered"));
        if want == (Choice::ResolveRider { card: will.0 }) {
            let about = zvtes_host::describe::about(&e, &req, &zvtes_host::describe::EngineNames)
                .expect("told");
            assert_eq!(about.detail.as_deref(), Some("prince_of_chicago"));
        } else {
            let i = req
                .options
                .iter()
                .position(|o| *o == want)
                .expect("offered");
            e.choose(i);
        }
    }
}

/// Cross-version generic `Pass`-imputation (docs/protocol.md §11): deleting
/// one or two recorded optional `Pass` windows (simulating an older engine
/// that never opened them) auto-imputes `Choice::Pass` marked `imputed: true`
/// (`entry: None`) when passing reaches the next recorded
/// `(seat, window, ChoiceKey, digest)`, preserving downstream decisions.
#[test]
fn generic_pass_imputation_bridges_an_unrecorded_optional_window() {
    let record = midgame(2, 40);
    let at = decision_entries(&record);
    // Find a recorded Pass with a following decision (single-window test) and
    // two consecutive Passes (multi-seat optional window test).
    let single = (1..at.len() - 1)
        .find(|&k| {
            matches!(
                &record.entries[at[k]],
                Entry::Decision { choice, .. } if choice.kind == OptionKind::Pass
            )
        })
        .expect("a recorded Pass");

    let mut older = record.clone();
    older.entries.remove(at[single]);
    let mut r = zvtes_host::replay::Replayer::new(&older).unwrap();
    let (mut imputed, mut real) = (0usize, 0usize);
    loop {
        match r.step() {
            zvtes_host::replay::Step::Decision(d) => {
                if d.chosen.is_none() {
                    break;
                }
                if d.imputed {
                    assert!(d.entry.is_none(), "imputed step has no record entry");
                    imputed += 1;
                } else {
                    assert!(d.entry.is_some());
                    real += 1;
                }
                r.take();
            }
            zvtes_host::replay::Step::Over { .. } => break,
            zvtes_host::replay::Step::Stopped { why, .. } => {
                panic!("imputation failed to bridge deleted Pass: {why}")
            }
        }
    }
    assert_eq!(imputed, 1, "one optional Pass imputed");
    assert_eq!(real, at.len() - 1, "all remaining recorded decisions read");

    // Multi-seat consecutive optional window: remove two consecutive Passes.
    if let Some(pair) = (1..at.len() - 2).find(|&k| {
        matches!(
            (&record.entries[at[k]], &record.entries[at[k + 1]]),
            (
                Entry::Decision { choice: c1, .. },
                Entry::Decision { choice: c2, .. }
            ) if c1.kind == OptionKind::Pass && c2.kind == OptionKind::Pass
        )
    }) {
        let mut older2 = record.clone();
        older2.entries.remove(at[pair + 1]);
        older2.entries.remove(at[pair]);
        let mut r2 = zvtes_host::replay::Replayer::new(&older2).unwrap();
        let (mut imp2, mut real2) = (0usize, 0usize);
        loop {
            match r2.step() {
                zvtes_host::replay::Step::Decision(d) => {
                    if d.chosen.is_none() {
                        break;
                    }
                    if d.imputed {
                        assert!(d.entry.is_none());
                        imp2 += 1;
                    } else {
                        real2 += 1;
                    }
                    r2.take();
                }
                zvtes_host::replay::Step::Over { .. } => break,
                zvtes_host::replay::Step::Stopped { why, .. } => {
                    panic!("multi-pass imputation stopped: {why}")
                }
            }
        }
        assert_eq!(imp2, 2, "two consecutive optional Passes imputed");
        assert_eq!(real2, at.len() - 2);
    }
}

/// Unlock-boundary `Entry::Checkpoint` snapshots and Turn `T+1` resync
/// (docs/protocol.md §11): a game emits compressed JSON checkpoints at turn
/// boundaries; when Turn `T` diverges, `Replayer::resync()` restores Turn `T+1`
/// (tolerating additive/missing fields via `#[serde(default)]`) and replays
/// the remainder of the game verbatim.
#[test]
fn unlock_boundary_checkpoints_resync_at_turn_t_plus_1() {
    let record = midgame(1, 20);
    let checkpoints: Vec<(usize, u32, u64)> = record
        .entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            Entry::Checkpoint { turn, decision, .. } => Some((i, *turn, *decision)),
            _ => None,
        })
        .collect();
    assert!(
        checkpoints.len() >= 2,
        "expected >= 2 Unlock-boundary checkpoints, got {}",
        checkpoints.len()
    );
    // Pick a checkpoint (turn T+1) that has decisions both before and after it.
    let &(cp_idx, cp_turn, cp_dec) = checkpoints
        .iter()
        .find(|&&(_, _, d)| {
            record
                .entries
                .iter()
                .any(|e| matches!(e, Entry::Decision { decision, .. } if *decision < d))
                && record
                    .entries
                    .iter()
                    .any(|e| matches!(e, Entry::Decision { decision, .. } if *decision >= d))
        })
        .expect("a midgame checkpoint");

    // Reference decisions from Turn T+1 onward on the unmodified record.
    let mut ref_after = Vec::new();
    let mut r_ref = zvtes_host::replay::Replayer::new(&record).unwrap();
    while let zvtes_host::replay::Step::Decision(d) = r_ref.step() {
        let Some(chosen) = d.chosen else { break };
        if d.decision >= cp_dec {
            ref_after.push((d.decision, d.seat, d.turn, d.window, chosen));
        }
        r_ref.take();
    }
    assert!(!ref_after.is_empty());

    // Diverge Turn T by corrupting a decision digest right before `cp_dec`,
    // and strip a defaultable field + add a future field in the checkpoint
    // JSON to prove `#[serde(default)]` forward/backward tolerance.
    let mut diverged = record.clone();
    let bad_idx = diverged
        .entries
        .iter()
        .position(|e| matches!(e, Entry::Decision { decision, .. } if *decision + 1 == cp_dec))
        .expect("decision before checkpoint");
    if let Entry::Decision { digest, .. } = &mut diverged.entries[bad_idx] {
        *digest = Some("deadbeefcafebabe".into());
    }
    if let Entry::Checkpoint { state, .. } = &mut diverged.entries[cp_idx] {
        let snap = zvtes_host::checkpoint::decode(state).expect("checkpoint decodes");
        let mut val = serde_json::to_value(&snap).unwrap();
        assert!(
            val["state"].get("printable").is_none(),
            "printable bitmask is skipped in wire snapshots and recomputed on load"
        );
        val.as_object_mut()
            .unwrap()
            .insert("future_field".into(), serde_json::json!(42));
        val["state"]
            .as_object_mut()
            .unwrap()
            .remove("end_bonus_paid");
        let roundtrip: zvtes::snapshot::TurnSnapshot =
            serde_json::from_value(val).expect("#[serde(default)] tolerates schema drift");
        *state = zvtes_host::checkpoint::encode(&roundtrip);
    }
    // A truncated checkpoint (0 seats / 0 RNG streams) before the valid one is
    // skipped without panicking.
    diverged.entries.insert(
        cp_idx,
        Entry::Checkpoint {
            turn: cp_turn,
            decision: cp_dec,
            state: zvtes_host::checkpoint::encode(&zvtes::snapshot::TurnSnapshot::default()),
        },
    );

    let mut r = zvtes_host::replay::Replayer::new(&diverged).unwrap();
    let mut resynced = Vec::new();
    let mut after = Vec::new();
    loop {
        match r.step() {
            zvtes_host::replay::Step::Decision(d) => {
                let Some(chosen) = d.chosen else { break };
                if !resynced.is_empty() {
                    after.push((d.decision, d.seat, d.turn, d.window, chosen));
                }
                r.take();
            }
            zvtes_host::replay::Step::Stopped { .. } => {
                let rs = r.resync().expect("Turn T+1 checkpoint resyncs");
                resynced.push(rs);
            }
            zvtes_host::replay::Step::Over { .. } => break,
        }
    }
    assert_eq!(
        resynced,
        vec![zvtes_host::replay::Resync {
            turn: cp_turn,
            decision: cp_dec,
        }]
    );
    assert_eq!(
        after, ref_after,
        "Turn T+1 resync reproduces every downstream decision identically"
    );
}

#[test]
fn discard_phase_emits_discard_card_moves_before_replacement_draw_for_active_and_opponent() {
    use zvtes_api::event::EventKind;
    use zvtes_api::ids::{OptionKind, Window, Zone};
    use zvtes_api::spec::Views;
    use zvtes_host::Recipient;

    let decks = zvtes_host::two_player_catalog();
    let settings = Settings {
        prompt_mode: zvtes_api::PromptMode::All,
        views: Views::Steps,
        text: true,
        stops: Default::default(),
    };
    let spec = GameSpec {
        seed: Some(zvtes_api::format_seed(7)),
        time_limit: None,
        spectator_delay: None,
        client: Some("tests".into()),
        bot_pool: None,
        seats: vec![
            SeatSpec {
                name: "Alice".into(),
                deck: decks[0].1.clone(),
                player: Player::Human {
                    settings: settings.clone(),
                },
            },
            SeatSpec {
                name: "Bob".into(),
                deck: decks[1].1.clone(),
                player: Player::Human { settings },
            },
        ],
    };
    let mut g = Game::new(
        "discard-order".into(),
        spec,
        &NoBots,
        Box::new(Ticks(Default::default())),
    )
    .unwrap();
    let d0 = g.handle_all(
        0,
        cmd(Command::Join {
            token: None,
            after: None,
        }),
    );
    let _ = g.handle_all(
        1,
        cmd(Command::Join {
            token: None,
            after: None,
        }),
    );
    let _ = g.spectator_join(None);

    let mut pending = d0[&Recipient::Seat(0)]
        .iter()
        .find_map(|o| match &o.message {
            Message::Decision(d) => Some(d.clone()),
            _ => None,
        })
        .expect("initial decision");

    let discard_decision = loop {
        if pending.seat == 0
            && pending.window == Window::DiscardPhase
            && pending
                .options
                .iter()
                .any(|o| o.key.kind == OptionKind::Discard)
        {
            break pending;
        }
        let pass = pending
            .options
            .iter()
            .find(|o| o.key.kind == OptionKind::Pass)
            .map(|o| o.index)
            .unwrap_or(pending.options[0].index);
        let delivery = g.handle_all(
            pending.seat,
            cmd(Command::Answer {
                decision: pending.decision,
                option: pass,
                card: None,
            }),
        );
        pending = delivery
            .values()
            .flatten()
            .find_map(|o| match &o.message {
                Message::Decision(d) => Some(d.clone()),
                _ => None,
            })
            .expect("next decision before discard phase");
    };

    let discard_opt = discard_decision
        .options
        .iter()
        .find(|o| o.key.kind == OptionKind::Discard)
        .expect("discard option");
    let discarded_card = discard_opt.key.card.expect("discarded card ref");
    let discarded_id = discarded_card.id.expect("discarded card id");
    let before_hand_copies: Vec<u32> = discard_decision.view.seats[0]
        .hand
        .iter()
        .filter_map(|c| c.copy)
        .collect();
    let matching_hand_copies: Vec<u32> = discard_decision.view.seats[0]
        .hand
        .iter()
        .filter(|c| c.id == Some(discarded_id))
        .filter_map(|c| c.copy)
        .collect();
    assert!(!matching_hand_copies.is_empty());

    let delivery = g.handle_all(
        0,
        cmd(Command::Answer {
            decision: discard_decision.decision,
            option: discard_opt.index,
            card: None,
        }),
    );

    for (recipient, is_active) in [
        (Recipient::Seat(0), true),
        (Recipient::Seat(1), false),
        (Recipient::Spectator, false),
    ] {
        let step_events: Vec<_> = delivery
            .get(&recipient)
            .expect("recipient received discard step")
            .iter()
            .find_map(|o| match &o.message {
                Message::Events { events, .. } => Some(events.iter().map(|e| &e.kind).collect()),
                _ => None,
            })
            .expect("Events message for discard step");

        let discard_idx = step_events
            .iter()
            .position(|k| {
                matches!(
                    k,
                    EventKind::CardMoves { card, from, to, .. }
                        if from.seat == 0
                            && from.zone == Zone::Hand
                            && to.seat == 0
                            && to.zone == Zone::AshHeap
                            && card.id == Some(discarded_id)
                            && card.copy.is_some()
                )
            })
            .expect("hand -> ash_heap card_moves");
        let draw_idx = step_events
            .iter()
            .position(|k| {
                matches!(
                    k,
                    EventKind::Draw {
                        seat: 0,
                        n: 1,
                        crypt: false,
                        ..
                    }
                )
            })
            .expect("replacement draw");
        let replace_idx = step_events
            .iter()
            .position(|k| {
                matches!(
                    k,
                    EventKind::CardMoves { from, to, .. }
                        if from.seat == 0
                            && from.zone == Zone::Library
                            && to.seat == 0
                            && to.zone == Zone::Hand
                )
            })
            .expect("library -> hand card_moves");
        assert!(
            discard_idx < draw_idx && draw_idx < replace_idx,
            "recipient={recipient:?}: {step_events:?}"
        );

        let EventKind::CardMoves {
            card: moved_out, ..
        } = step_events[discard_idx]
        else {
            unreachable!();
        };
        let EventKind::CardMoves { card: drawn, .. } = step_events[replace_idx] else {
            unreachable!();
        };
        if is_active {
            let moved_copy = moved_out.copy.expect("discarded copy numbered");
            assert!(matching_hand_copies.contains(&moved_copy));
            let drawn_copy = drawn.copy.expect("drawn copy numbered");
            assert!(drawn.id.is_some());
            assert!(!before_hand_copies.contains(&drawn_copy));
        } else {
            assert_eq!(drawn.id, None);
            assert_eq!(drawn.copy, None);
        }
    }
}

/// Protocol 3.18.0: `Decision.unplayable` only names cards in the deciding
/// seat's own hand that are not offered in `options`, and every `ActionView` /
/// `Strike` stat breakdown sums to its live value.
#[test]
fn clarity_unplayable_and_stat_breakdowns_match_wire_invariants() {
    let mut g = game(
        7,
        Settings {
            prompt_mode: zvtes_api::PromptMode::Smart,
            views: zvtes_api::spec::Views::Steps,
            ..Default::default()
        },
    );
    let human = g.human();
    let mut out = g.handle(
        human,
        cmd(Command::Join {
            token: None,
            after: None,
        }),
    );

    let mut seen_unplayable = false;
    let mut seen_bleed_breakdown = false;
    let mut seen_stealth_breakdown = false;

    for _ in 0..400 {
        let mut next_decision: Option<zvtes_api::Decision> = None;
        for frame in &out {
            let view = match &frame.message {
                Message::Joined(j) => Some(&j.view),
                Message::Events { view, .. } => view.as_ref(),
                Message::Decision(d) => {
                    next_decision = Some(d.clone());
                    Some(&d.view)
                }
                Message::Over(o) => Some(&o.view),
                _ => None,
            };
            if let Some(v) = view {
                if let Some(a) = &v.action {
                    if !a.stealth_breakdown.is_empty() {
                        seen_stealth_breakdown = true;
                        let sum: i32 = a.stealth_breakdown.iter().map(|p| p.n).sum();
                        assert_eq!(sum, a.stealth, "stealth breakdown mismatch: {a:?}");
                    }
                    if let Some(bleed) = a.bleed {
                        if !a.bleed_breakdown.is_empty() {
                            seen_bleed_breakdown = true;
                            let sum: i32 = a.bleed_breakdown.iter().map(|p| p.n).sum();
                            assert_eq!(sum, i32::from(bleed), "bleed breakdown mismatch: {a:?}");
                        }
                    }
                    if let Some(intercept) = a.intercept {
                        if !a.intercept_breakdown.is_empty() {
                            let sum: i32 = a.intercept_breakdown.iter().map(|p| p.n).sum();
                            assert_eq!(sum, intercept, "intercept breakdown mismatch: {a:?}");
                        }
                    }
                }
                if let Some(c) = &v.combat {
                    for s in &c.sides {
                        if let Some(st) = &s.strike {
                            if let (Some(n), false) = (st.n, st.breakdown.is_empty()) {
                                let sum: i32 = st.breakdown.iter().map(|p| p.n).sum();
                                assert_eq!(sum, i32::from(n), "strike breakdown mismatch: {st:?}");
                            }
                        }
                    }
                }
            }
        }
        let Some(d) = next_decision else {
            break;
        };
        let hand_ids: std::collections::HashSet<u32> = d.view.seats[d.seat as usize]
            .hand
            .iter()
            .filter_map(|c| c.id)
            .collect();
        let offered_hand_ids: std::collections::HashSet<u32> = d
            .options
            .iter()
            .filter(|o| {
                matches!(
                    o.key.kind,
                    OptionKind::Play | OptionKind::Discard | OptionKind::Bottom
                ) && o.key.zone.is_none()
            })
            .filter_map(|o| o.key.card.and_then(|c| c.id))
            .collect();
        for u in &d.unplayable {
            seen_unplayable = true;
            assert!(
                hand_ids.contains(&u.id),
                "unplayable card {} not in deciding seat's hand",
                u.id
            );
            assert!(
                !offered_hand_ids.contains(&u.id),
                "unplayable card {} already offered in options",
                u.id
            );
        }
        let pick = d
            .options
            .iter()
            .find(|o| o.key.kind != OptionKind::Pass)
            .unwrap_or(&d.options[0]);
        out = g.handle(
            human,
            cmd(Command::Answer {
                decision: d.decision,
                option: pick.index,
                card: named(&d),
            }),
        );
    }

    assert!(seen_unplayable, "expected unplayable hand cards in game");
    assert!(seen_stealth_breakdown, "expected stealth breakdown in game");
    assert!(seen_bleed_breakdown, "expected bleed breakdown in game");
}

/// `SeatView::turns_taken` reflects each seat's own turns started and stays
/// preserved on the view after a seat is ousted.
#[test]
fn seat_view_exposes_turns_taken_including_after_oust() {
    let mut e = zvtes::game::Engine::bare(3);
    e.state.seats[0].turns_taken = 4;
    e.state.seats[1].turns_taken = 3;
    e.state.seats[1].ousted = true;
    e.state.seats[2].turns_taken = 0;

    let mut v = zvtes_host::view::Viewer::new(Some(zvtes::ids::SeatId(0)));
    let decks = zvtes_host::numbering::Decks::dealt(&e);
    let names = vec!["A".into(), "B".into(), "C".into()];
    let view = v.view(&e, &decks, &names);
    assert_eq!(view.seats[0].turns_taken, 4);
    assert_eq!(view.seats[1].turns_taken, 3);
    assert!(view.seats[1].ousted);
    assert_eq!(view.seats[2].turns_taken, 0);
}

/// Protocol 3.21.0: `Decision.unplayable` carries structured
/// `condition`/`n`/`detail`, `unplayable_by_actor` explains staged-minion
/// mismatches without duplicating legal actor options, and
/// `unplayable_in_play` explains own blocked active abilities timed in the
/// current window.
#[test]
fn clarity_structured_unplayable_actor_and_in_play_wire_projection() {
    use zvtes::ids::SeatId;
    use zvtes::library::LIBRARY;
    use zvtes::state::CardInPlay;
    use zvtes_api::ids::{UnplayableCondition as Uc, UnplayableReason as Ur};

    let find_lib = |name: &str| LIBRARY.iter().position(|c| c.name == name).expect(name) as u16;
    let find_crypt = |name: &str| {
        zvtes::crypt::CRYPT
            .iter()
            .position(|c| c.name == name)
            .expect(name) as u16
    };

    let mut e = zvtes::game::Engine::bare(2);
    let prince = e.add_minion(SeatId(0), find_crypt("Marcus Vitel"), 10, false);
    let plain_m = e.add_minion(
        SeatId(0),
        zvtes::crypt::CRYPT
            .iter()
            .position(|c| c.title == zvtes::crypt::Title::None && c.capacity == 5)
            .unwrap() as u16,
        5,
        false,
    );
    let opp = e.add_minion(
        SeatId(1),
        zvtes::crypt::CRYPT
            .iter()
            .position(|c| c.title == zvtes::crypt::Title::None && c.capacity == 5)
            .unwrap() as u16,
        5,
        false,
    );
    e.state.minions[prince.index()].copy = zvtes::copies::Untracked(zvtes::copies::CopyId(1));
    e.state.minions[plain_m.index()].copy = zvtes::copies::Untracked(zvtes::copies::CopyId(2));
    e.state.minions[opp.index()].copy = zvtes::copies::Untracked(zvtes::copies::CopyId(3));
    e.state.seats[0].pool = 20;
    e.state.seats[1].pool = 30;
    let iron_fist = find_lib("Camarilla's Iron Fist");
    let parity = find_lib("Parity Shift");
    e.state.seats[0].hand = vec![iron_fist, parity].into();

    // Add a locked card in play with an active ability (`Barrens, The`).
    let barrens = find_lib("Barrens, The");
    let mut c = CardInPlay::new(barrens, SeatId(0), None, 0);
    c.copy = zvtes::copies::Untracked(zvtes::copies::CopyId(4));
    c.locked = true;
    e.state.cards.push(c);

    let req = match e.run() {
        zvtes::game::Step::Decision(r) => r,
        zvtes::game::Step::Over(_) => panic!("expected MinionPhase decision"),
    };
    let shown: Vec<usize> = (0..req.options.len()).collect();
    let mut viewer = zvtes_host::view::Viewer::new(Some(SeatId(0)));
    let decks = zvtes_host::numbering::Decks::dealt(&e);
    let seat_names = vec!["A".into(), "B".into()];
    let view = viewer.view(&e, &decks, &seat_names);

    let unplayable = zvtes_host::describe::unplayable(&e, &req, &shown);
    let fist_entry = unplayable
        .iter()
        .find(|u| u.id == LIBRARY[iron_fist as usize].id)
        .expect("Camarilla's Iron Fist in unplayable");
    assert_eq!(fist_entry.reason, Ur::ConditionNotMet);
    assert_eq!(fist_entry.condition, Some(Uc::NotEnoughOtherMethuselahs));
    assert_eq!(fist_entry.n, Some(2));
    assert!(
        !unplayable
            .iter()
            .any(|u| u.id == LIBRARY[parity as usize].id),
        "Parity Shift is legal for Marcus Vitel so must not be globally unplayable"
    );

    let by_actor = zvtes_host::describe::unplayable_by_actor(&e, &req, &shown, &viewer.numbering);
    let plain_copy = view.seats[0].ready[1].card.copy.expect("plain minion copy");
    let actor_entry = by_actor
        .iter()
        .find(|u| u.minion == plain_copy && u.id == LIBRARY[parity as usize].id)
        .expect("staged-minion mismatch for Parity Shift on untitled vampire");
    assert_eq!(actor_entry.reason, Ur::MissingRequirement);
    assert_eq!(actor_entry.condition, Some(Uc::RequiresTitle));
    assert_eq!(actor_entry.detail.as_deref(), Some("prince/justicar"));

    // Locked Barrens has an untimed AnyImpulse ability, so it appears in
    // `unplayable_in_play` with `CardLocked`.
    let in_play = zvtes_host::describe::unplayable_in_play(&e, &req, &shown, &viewer.numbering);
    let barrens_copy = view.seats[0]
        .in_play
        .iter()
        .find(|ip| ip.card.id == Some(LIBRARY[barrens as usize].id))
        .and_then(|ip| ip.card.copy)
        .expect("Barrens copy");
    let barrens_entry = in_play
        .iter()
        .find(|u| u.copy == barrens_copy)
        .expect("locked Barrens in unplayable_in_play");
    assert_eq!(barrens_entry.reason, Ur::Barred);
    assert_eq!(barrens_entry.condition, Some(Uc::CardLocked));
}
