//! The contract held over random games (docs/online-plan.md "Contract
//! tests"): every message validates against `schema.json` (records too);
//! a game is deterministic (the same spec and commands, the same
//! messages, byte for byte); no message names a card the seat was never
//! shown.

use serde_json::{json, Value};
use zvtes_api::ids::OptionKind;
use zvtes_api::spec::Views;
use zvtes_api::{Command, GameSpec, In, Message, Out, Player, PromptMode, SeatSpec, Settings};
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

struct Ticks(std::cell::Cell<u64>);

impl Clock for Ticks {
    fn now(&self) -> u64 {
        self.0.set(self.0.get() + 1);
        self.0.get()
    }
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n.max(1)
    }
}

/// The card a sweep names at a `name_card` decision (Precision, Sibyl's
/// Tongue): the library's first.
fn named(d: &zvtes_api::Decision) -> Option<u32> {
    (d.options.first()?.key.kind == OptionKind::NameCard).then(|| zvtes::library::LIBRARY[0].id)
}

fn catalog() -> &'static [(String, zvtes_api::DeckList)] {
    static CATALOG: std::sync::OnceLock<Vec<(String, zvtes_api::DeckList)>> =
        std::sync::OnceLock::new();
    CATALOG.get_or_init(zvtes_host::catalog)
}

fn game(seed: u32) -> Game {
    let decks = catalog();
    let styles = ["aggro_bleed", "wall", "random"];
    let human = seed as usize % 4;
    let settings = Settings {
        prompt_mode: if seed.is_multiple_of(3) {
            PromptMode::Smart
        } else {
            PromptMode::All
        },
        views: if seed.is_multiple_of(2) {
            Views::Steps
        } else {
            Views::Decisions
        },
        text: seed % 4 < 2,
        stops: Default::default(),
    };
    let spec = GameSpec {
        seed: Some(zvtes_api::format_seed(u128::from(seed))),
        time_limit: Some(40),
        spectator_delay: None,
        client: Some("tests".into()),
        bot_pool: None,
        seats: (0..4)
            .map(|i| SeatSpec {
                name: format!("Seat {i}"),
                deck: decks[(seed as usize + i * 7) % decks.len()].1.clone(),
                player: if i == human {
                    Player::Human {
                        settings: settings.clone(),
                    }
                } else {
                    Player::Bot {
                        profile: styles[(seed as usize + i) % 3].into(),
                    }
                },
            })
            .collect(),
    };
    Game::new(
        format!("g{seed}"),
        spec,
        &NoBots,
        Box::new(Ticks(Default::default())),
    )
    .unwrap()
}

fn cmd(command: Command) -> In {
    In { id: None, command }
}

/// A game played from its seed: every message sent, in order.
fn play(seed: u32) -> (Vec<Out>, Game) {
    play_game(game(seed), seed)
}

/// `g` played by random answers (its seed's) to the end or the budget.
fn play_game(mut g: Game, seed: u32) -> (Vec<Out>, Game) {
    let human = g.human();
    let mut rng = Rng(seed as u64 * 13 + 5);
    let mut all = Vec::new();
    let mut outs = g.handle(
        human,
        cmd(Command::Join {
            token: None,
            after: None,
        }),
    );
    for _ in 0..20_000 {
        all.extend(outs.iter().cloned());
        if g.is_over() {
            break;
        }
        let Some(d) = outs.iter().rev().find_map(|o| match &o.message {
            Message::Decision(d) => Some(d.clone()),
            _ => None,
        }) else {
            break;
        };
        let c = if d.undo && rng.below(8) == 0 {
            Command::Undo {
                decision: d.decision,
            }
        } else if let Some(v) = d.votes.filter(|v| v.favor > 0 && rng.below(3) == 0) {
            let _ = v;
            Command::VoteAll {
                decision: d.decision,
                favor: true,
            }
        } else {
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
        };
        outs = g.handle(human, cmd(c));
    }
    (all, g)
}

fn schema(def: &str) -> jsonschema::Validator {
    let file: Value = serde_json::from_str(include_str!("../../api/schema.json")).unwrap();
    let root = json!({
        "$schema": file["$schema"],
        "$defs": file["$defs"],
        "$ref": format!("#/$defs/{def}"),
    });
    jsonschema::validator_for(&root).expect("the schema compiles")
}

fn quick() -> bool {
    std::env::var_os("ZVTEST_QUICK").is_some()
}

#[test]
fn every_message_and_record_validates_against_the_schema() {
    let default = if quick() { 4 } else { 12 };
    let seeds: u32 = std::env::var("HOST_SEEDS").map_or(default, |s| s.parse().unwrap());
    let (out, record) = (schema("Out"), schema("GameRecord"));
    let next = std::sync::atomic::AtomicU32::new(1);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(seeds as usize);
    let n: usize = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut local = 0usize;
                    loop {
                        let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if seed > seeds {
                            break;
                        }
                        let (all, g) = play(seed);
                        for o in &all {
                            let v = serde_json::to_value(o).unwrap();
                            let bad = out
                                .iter_errors(&v)
                                .next()
                                .map(|e| format!("{} at {}", e, e.instance_path));
                            if let Some(e) = bad {
                                panic!("seed {seed}: message {} invalid: {e}", o.seq);
                            }
                            local += 1;
                        }
                        let v = serde_json::to_value(g.record()).unwrap();
                        let bad = record
                            .iter_errors(&v)
                            .next()
                            .map(|e| format!("{} at {}", e, e.instance_path));
                        if let Some(e) = bad {
                            panic!("seed {seed}: record invalid: {e}");
                        }
                    }
                    local
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).sum()
    });
    eprintln!("{seeds} games: {n} messages valid");
    // The same, typed against `protocol.ts` (`scripts/check_ts.sh`).
    if let Ok(dir) = std::env::var("CONTRACT_TS") {
        let (all, g) = play(4);
        let protocol = concat!(env!("CARGO_MANIFEST_DIR"), "/../api/protocol");
        let ts = format!(
            "import type {{ Out, GameRecord }} from '{protocol}'\n\
             export const out: Out[] = {}\n\
             export const record: GameRecord = {}\n",
            serde_json::to_string_pretty(&all).unwrap(),
            serde_json::to_string_pretty(g.record()).unwrap()
        );
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(format!("{dir}/fixtures.ts"), ts).unwrap();
    }
}

#[test]
fn a_game_is_deterministic() {
    let seeds: &[u32] = if quick() { &[3, 8] } else { &[3, 8, 21] };
    for &seed in seeds {
        let a = serde_json::to_string(&play(seed).0).unwrap();
        let b = serde_json::to_string(&play(seed).0).unwrap();
        assert!(a == b, "seed {seed}: the same game told otherwise");
    }
}

/// Another seat's decision told without what the table cannot know: the
/// card a library search took, one put under the library, drawn from a
/// store, taken from a hidden zone (views keep the copy rules:
/// `game.rs`'s tests).
#[test]
fn another_seats_hidden_choices_name_no_card() {
    use zvtes_api::event::EventKind;
    use zvtes_api::ids::{Window, Zone};
    let default = if quick() { 6 } else { 24 };
    let seeds: u32 = std::env::var("HOST_SEEDS").map_or(default, |s| s.parse().unwrap());
    let next = std::sync::atomic::AtomicU32::new(1);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(seeds as usize);
    let checked: usize = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut local = 0usize;
                    loop {
                        let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if seed > seeds {
                            break;
                        }
                        let (all, g) = play(seed);
                        let human = g.human();
                        for o in &all {
                            let Message::Events { events, .. } = &o.message else {
                                continue;
                            };
                            for e in events {
                                let EventKind::Decided {
                                    seat,
                                    window,
                                    choice,
                                    ..
                                } = &e.kind
                                else {
                                    continue;
                                };
                                if *seat == human {
                                    continue;
                                }
                                let k = &choice.key;
                                let hidden = match k.kind {
                                    OptionKind::FindCard => *window == Window::LibrarySearch,
                                    OptionKind::Bottom | OptionKind::DrawStored => true,
                                    OptionKind::TakeFrom => {
                                        k.zone.is_some_and(|z| z.zone != Zone::AshHeap)
                                    }
                                    _ => false,
                                };
                                if hidden {
                                    local += 1;
                                    assert!(
                                        k.card.as_ref().is_none_or(|c| c.id.is_none()),
                                        "seed {seed}: another seat's hidden card named: {e:?}"
                                    );
                                }
                            }
                        }
                    }
                    local
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).sum()
    });
    eprintln!("{seeds} games: {checked} hidden choices told without their card");
}

/// Game of Malkav: another seat's secret number is told chosen, not which
/// (`Purpose::SecretNumber`); the human's own pick is its own. Every deck a
/// Malkavian precon with Game of Malkav added, the bots random.
#[test]
fn another_seats_secret_number_is_not_told() {
    use zvtes_api::event::EventKind;
    use zvtes_api::ids::Window;
    let precon = catalog()
        .iter()
        .find(|(name, _)| name.contains("Malkavian"))
        .expect("a Malkavian precon")
        .1
        .clone();
    let mut deck = precon;
    *deck.entry("100800".into()).or_default() += 8;
    let is_quick = quick();
    let got_hidden = std::sync::atomic::AtomicBool::new(false);
    let got_own = std::sync::atomic::AtomicBool::new(false);
    let next = std::sync::atomic::AtomicU32::new(1);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(if is_quick { 4 } else { 30 });
    let parts: Vec<(usize, usize)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let (mut hidden, mut own) = (0usize, 0usize);
                    loop {
                        if is_quick
                            && got_hidden.load(std::sync::atomic::Ordering::Relaxed)
                            && got_own.load(std::sync::atomic::Ordering::Relaxed)
                        {
                            break;
                        }
                        let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if seed > 30 {
                            break;
                        }
                        let spec = GameSpec {
                            seed: Some(zvtes_api::format_seed(u128::from(seed))),
                            time_limit: Some(12),
                            spectator_delay: None,
                            client: Some("tests".into()),
                            bot_pool: None,
                            seats: (0..3)
                                .map(|i| SeatSpec {
                                    name: format!("Seat {i}"),
                                    deck: deck.clone(),
                                    player: if i == 0 {
                                        Player::Human {
                                            settings: Settings {
                                                prompt_mode: PromptMode::All,
                                                views: Views::Decisions,
                                                text: false,
                                                stops: Default::default(),
                                            },
                                        }
                                    } else {
                                        Player::Bot {
                                            profile: "random".into(),
                                        }
                                    },
                                })
                                .collect(),
                        };
                        let g = Game::new(
                            format!("m{seed}"),
                            spec,
                            &NoBots,
                            Box::new(Ticks(Default::default())),
                        )
                        .unwrap();
                        let (all, g) = play_game(g, seed);
                        for o in &all {
                            let Message::Events { events, .. } = &o.message else {
                                continue;
                            };
                            for e in events {
                                let EventKind::Decided {
                                    seat,
                                    window: Window::ResolutionChoice,
                                    choice,
                                    ..
                                } = &e.kind
                                else {
                                    continue;
                                };
                                if choice.key.kind != OptionKind::SetX {
                                    continue;
                                }
                                if *seat == g.human() {
                                    own += 1;
                                    got_own.store(true, std::sync::atomic::Ordering::Relaxed);
                                    assert!(choice.key.amount.is_some(), "the human's own pick");
                                } else {
                                    hidden += 1;
                                    got_hidden.store(true, std::sync::atomic::Ordering::Relaxed);
                                    // No number: no amount, index 0,
                                    // no effects.
                                    assert!(
                                        choice.key.amount.is_none()
                                            && choice.index == 0
                                            && choice.effects.is_empty(),
                                        "seed {seed}: told {e:?}"
                                    );
                                }
                            }
                        }
                    }
                    (hidden, own)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let hidden: usize = parts.iter().map(|p| p.0).sum();
    let own: usize = parts.iter().map(|p| p.1).sum();
    eprintln!("{hidden} secret numbers of other seats, {own} of the human's");
    assert!(hidden > 0, "no Game of Malkav played");
}

/// Multi-human + `external_agent` + bot game with a live public spectator:
/// - Independent per-seat `seq`, private hands, and `SeatKind` reporting.
/// - `By::ExternalAgent` recorded for `external_agent` seats.
/// - `Settings` patch accepted out-of-turn (`stops` override + clear).
/// - `StopMode::AutoPass` emits `AutoPassed` ONLY to that seat, never to
///   other seats or spectators.
/// - Public spectator (`spectator_join` + `Recipient::Spectator`) never sees
///   any `Decision`, `Looked`, `AutoPassed`, private hand/library/crypt/
///   research/non-banished uncontrolled card, or hidden-hand silent pass.
/// - Every message (seat and spectator) validates against `schema.json`.
/// - Multi-human `Game::resume` restores both interactive seats cleanly.
#[test]
fn multi_human_external_agent_spectator_and_stops_contract() {
    use std::collections::BTreeMap;
    use zvtes_api::event::EventKind;
    use zvtes_api::ids::{SeatKind, Window};
    use zvtes_api::record::{By, Entry};
    use zvtes_api::spec::StopMode;
    use zvtes_api::{SettingsPatch, TableView};
    use zvtes_host::Recipient;

    let out_schema = schema("Out");
    let rec_schema = schema("GameRecord");
    let decks = zvtes_host::catalog();
    let mut stops0 = BTreeMap::new();
    stops0.insert(Window::MasterPhase, StopMode::AutoPass);
    let spec = GameSpec {
        seed: Some(zvtes_api::format_seed(0xDEAD_BEEF_CAFE_0001_0002_0003_u128)),
        time_limit: Some(25),
        spectator_delay: None,
        client: Some("multi-test".into()),
        bot_pool: None,
        seats: vec![
            SeatSpec {
                name: "Alice".into(),
                deck: decks[0].1.clone(),
                player: Player::Human {
                    settings: Settings {
                        prompt_mode: PromptMode::All,
                        views: Views::Steps,
                        text: true,
                        stops: stops0,
                    },
                },
            },
            SeatSpec {
                name: "Agent".into(),
                deck: decks[1].1.clone(),
                player: Player::ExternalAgent {
                    settings: Settings {
                        prompt_mode: PromptMode::Smart,
                        views: Views::Decisions,
                        text: false,
                        stops: BTreeMap::new(),
                    },
                },
            },
            SeatSpec {
                name: "Bot 2".into(),
                deck: decks[2].1.clone(),
                player: Player::Bot {
                    profile: "aggro_bleed".into(),
                },
            },
            SeatSpec {
                name: "Bot 3".into(),
                deck: decks[3].1.clone(),
                player: Player::Bot {
                    profile: "wall".into(),
                },
            },
        ],
    };

    let check_public_view = |v: &TableView| {
        assert_eq!(v.viewer, None, "spectator view must have viewer: None");
        for s in &v.seats {
            assert!(
                s.library.iter().all(|c| c.id.is_none() && c.copy.is_none()),
                "spectator leaked library"
            );
            assert!(
                s.crypt.iter().all(|c| c.id.is_none() && c.copy.is_none()),
                "spectator leaked crypt"
            );
            assert!(
                s.research
                    .iter()
                    .all(|c| c.id.is_none() && c.copy.is_none()),
                "spectator leaked research"
            );
            for u in &s.uncontrolled {
                if !u.banished {
                    assert!(
                        u.card.id.is_none() && u.card.copy.is_none(),
                        "spectator leaked non-banished uncontrolled slot"
                    );
                }
            }
        }
    };

    let mut g = Game::new(
        "multi1".into(),
        spec,
        &NoBots,
        Box::new(Ticks(Default::default())),
    )
    .unwrap();
    assert_eq!(g.interactive(), &[0, 1]);

    let mut seqs: BTreeMap<Recipient, u64> = BTreeMap::new();
    let mut pending: BTreeMap<u8, zvtes_api::Decision> = BTreeMap::new();
    let mut seat0_autopassed = 0usize;
    let mut spectator_events = 0usize;

    let mut ingest = |pending: &mut BTreeMap<u8, zvtes_api::Decision>,
                      delivery: zvtes_host::Delivery| {
        for (r, outs) in delivery {
            let last = seqs.entry(r).or_insert(0);
            for o in outs {
                if r == Recipient::Spectator && matches!(o.message, Message::Joined(_)) {
                    *last = o.seq;
                } else {
                    assert_eq!(o.seq, *last + 1, "{r:?} seq jump");
                    *last = o.seq;
                }
                let val = serde_json::to_value(&o).unwrap();
                if let Some(err) = out_schema.iter_errors(&val).next() {
                    panic!("{r:?} invalid Out: {err} at {}", err.instance_path);
                }
                match &o.message {
                    Message::Joined(j) => {
                        assert_eq!(
                            j.seats.iter().map(|s| s.kind).collect::<Vec<_>>(),
                            vec![
                                SeatKind::Human,
                                SeatKind::ExternalAgent,
                                SeatKind::Bot,
                                SeatKind::Bot
                            ]
                        );
                        match r {
                            Recipient::Seat(s) => {
                                assert_eq!(j.seat, Some(s));
                                assert!(!j.spectator);
                                assert_eq!(j.view.viewer, Some(s));
                            }
                            Recipient::Spectator => {
                                assert_eq!(j.seat, None);
                                assert!(j.spectator);
                                check_public_view(&j.view);
                            }
                        }
                    }
                    Message::Decision(d) => match r {
                        Recipient::Seat(s) => {
                            assert_eq!(d.seat, s);
                            pending.insert(s, d.clone());
                        }
                        Recipient::Spectator => panic!("spectator must never receive Decision"),
                    },
                    Message::Events { events, view } => {
                        if r == Recipient::Spectator {
                            spectator_events += events.len();
                            if let Some(v) = view {
                                check_public_view(v);
                            }
                        }
                        for ev in events {
                            match &ev.kind {
                                EventKind::AutoPassed { seat, .. } => {
                                    assert_eq!(
                                        r,
                                        Recipient::Seat(*seat),
                                        "AutoPassed leaked to {r:?} for seat {seat}"
                                    );
                                    if *seat == 0 {
                                        seat0_autopassed += 1;
                                    }
                                }
                                EventKind::Looked { .. } => {
                                    assert_ne!(
                                        r,
                                        Recipient::Spectator,
                                        "Looked leaked to spectator"
                                    );
                                }
                                _ => {}
                            }
                        }
                    }
                    Message::Over(over) => {
                        if r == Recipient::Spectator {
                            check_public_view(&over.view);
                        }
                    }
                    Message::Error(e) => panic!("{r:?} unexpected error: {e:?}"),
                    _ => {}
                }
            }
        }
    };

    // Spectator joins, then seat 0 and seat 1 join.
    let spec_outs = g.spectator_join(None);
    ingest(
        &mut pending,
        BTreeMap::from([(Recipient::Spectator, spec_outs)]),
    );
    ingest(
        &mut pending,
        g.handle_all(
            0,
            cmd(Command::Join {
                token: None,
                after: None,
            }),
        ),
    );
    ingest(
        &mut pending,
        g.handle_all(
            1,
            cmd(Command::Join {
                token: None,
                after: None,
            }),
        ),
    );

    // Out-of-turn Settings patch: seat 1 sets Stop on MinionPhase while seat 0
    // holds the pending decision, then clears it later.
    let waiting = *pending.keys().next().expect("a pending decision");
    let other = if waiting == 0 { 1 } else { 0 };
    let mut patch_stops = BTreeMap::new();
    patch_stops.insert(Window::MinionPhase, Some(StopMode::Stop));
    ingest(
        &mut pending,
        g.handle_all(
            other,
            cmd(Command::Settings(SettingsPatch {
                stops: Some(patch_stops),
                ..Default::default()
            })),
        ),
    );

    // Play interactive decisions across both seats, then check mid-game resume.
    let mut rng = Rng(42);
    let mut resumed_checked = false;
    for step in 0..400 {
        if g.is_over() {
            break;
        }
        if step == 40 && !resumed_checked {
            resumed_checked = true;
            let mut r = Game::resume(
                "multi1".into(),
                g.record(),
                &NoBots,
                Box::new(Ticks(Default::default())),
            )
            .expect("multi-human resume");
            assert_eq!(r.interactive(), &[0, 1]);
            let r0 = r.handle_all(
                0,
                cmd(Command::Join {
                    token: None,
                    after: None,
                }),
            );
            let r1 = r.handle_all(
                1,
                cmd(Command::Join {
                    token: None,
                    after: None,
                }),
            );
            assert!(r0[&Recipient::Seat(0)]
                .iter()
                .any(|o| matches!(o.message, Message::Joined(_))));
            assert!(r1[&Recipient::Seat(1)]
                .iter()
                .any(|o| matches!(o.message, Message::Joined(_))));
            // Clear seat 0's MasterPhase AutoPass override via SettingsPatch,
            // then verify a subsequent Game::resume keeps it cleared.
            let mut clear = BTreeMap::new();
            clear.insert(Window::MasterPhase, None);
            ingest(
                &mut pending,
                g.handle_all(
                    0,
                    cmd(Command::Settings(SettingsPatch {
                        stops: Some(clear),
                        ..Default::default()
                    })),
                ),
            );
            let mut r_cleared = Game::resume(
                "multi1".into(),
                g.record(),
                &NoBots,
                Box::new(Ticks(Default::default())),
            )
            .expect("resume after clearing stop");
            let rc0 = r_cleared.handle_all(
                0,
                cmd(Command::Join {
                    token: None,
                    after: None,
                }),
            );
            let joined0 = rc0[&Recipient::Seat(0)]
                .iter()
                .find_map(|o| match &o.message {
                    Message::Joined(j) => Some(j),
                    _ => None,
                })
                .expect("Joined on resumed seat 0");
            assert!(
                !joined0.settings.stops.contains_key(&Window::MasterPhase),
                "cleared stop must stay absent after Game::resume: {:?}",
                joined0.settings.stops
            );
        }
        let (&seat, d) = pending.iter().next().expect("a pending decision");
        let d = d.clone();
        pending.remove(&seat);
        let pick = &d.options[rng.below(d.options.len())];
        ingest(
            &mut pending,
            g.handle_all(
                seat,
                cmd(Command::Answer {
                    decision: d.decision,
                    option: pick.index,
                    card: named(&d),
                }),
            ),
        );
    }

    assert!(
        seat0_autopassed > 0,
        "StopMode::AutoPass did not fire for seat 0"
    );
    assert!(spectator_events > 0, "spectator received no live events");
    let rec = g.record();
    let rec_val = serde_json::to_value(rec).unwrap();
    if let Some(err) = rec_schema.iter_errors(&rec_val).next() {
        panic!(
            "invalid multi-human GameRecord: {err} at {}",
            err.instance_path
        );
    }
    assert!(
        rec.entries.iter().any(|e| matches!(
            e,
            Entry::Decision {
                seat: 0,
                by: By::Human,
                ..
            }
        )),
        "human decision recorded"
    );
    assert!(
        rec.entries.iter().any(|e| matches!(
            e,
            Entry::Decision {
                seat: 1,
                by: By::ExternalAgent,
                ..
            }
        )),
        "external_agent decision recorded as By::ExternalAgent"
    );
    // Anonymization strips names of all interactive seats.
    assert_eq!(rec.spec.seats[0].name, "human");
    assert_eq!(rec.spec.seats[1].name, "external_agent");
}

/// 3.1.0 seat presence notifications: connect, disconnect, `after` and fresh
/// reconnects, idempotency, post-resume accuracy, and post-over suppression,
/// all schema-valid and without leaking hidden state or self-presence.
#[test]
fn seat_presence_connect_disconnect_reconnect_without_hidden_leaks() {
    use std::collections::BTreeMap;
    use zvtes_api::ids::SeatKind;
    use zvtes_host::Recipient;

    let decks = zvtes_host::catalog();
    let spec = GameSpec {
        seed: Some(zvtes_api::format_seed(0x0003_0001_0000_0042)),
        time_limit: Some(20),
        spectator_delay: None,
        client: Some("presence-test".into()),
        bot_pool: None,
        seats: vec![
            SeatSpec {
                name: "Alice".into(),
                deck: decks[0].1.clone(),
                player: Player::Human {
                    settings: Settings::default(),
                },
            },
            SeatSpec {
                name: "BotClient".into(),
                deck: decks[1].1.clone(),
                player: Player::ExternalAgent {
                    settings: Settings::default(),
                },
            },
            SeatSpec {
                name: "Wall".into(),
                deck: decks[2].1.clone(),
                player: Player::Bot {
                    profile: "wall".into(),
                },
            },
            SeatSpec {
                name: "Aggro".into(),
                deck: decks[3].1.clone(),
                player: Player::Bot {
                    profile: "aggro_bleed".into(),
                },
            },
        ],
    };

    let out_schema = schema("Out");
    let mut g = Game::new(
        "pres1".into(),
        spec,
        &NoBots,
        Box::new(Ticks(Default::default())),
    )
    .unwrap();
    let mut seqs: BTreeMap<Recipient, u64> = BTreeMap::new();

    let check_view = |r: Recipient, v: &zvtes_api::TableView| {
        let viewer = match r {
            Recipient::Seat(s) => Some(s),
            Recipient::Spectator => None,
        };
        assert_eq!(v.viewer, viewer, "{r:?} view viewer mismatch");
        for s in &v.seats {
            if viewer == Some(s.seat) {
                continue;
            }
            assert!(
                s.hand.iter().all(|c| c.id.is_none() && c.copy.is_none()),
                "{r:?} leaked seat {} hand",
                s.seat
            );
            assert!(
                s.library.iter().all(|c| c.id.is_none() && c.copy.is_none()),
                "{r:?} leaked seat {} library",
                s.seat
            );
            assert!(
                s.crypt.iter().all(|c| c.id.is_none() && c.copy.is_none()),
                "{r:?} leaked seat {} crypt",
                s.seat
            );
            assert!(
                s.research
                    .iter()
                    .all(|c| c.id.is_none() && c.copy.is_none()),
                "{r:?} leaked seat {} research",
                s.seat
            );
            for u in &s.uncontrolled {
                if !u.banished {
                    assert!(
                        u.card.id.is_none() && u.card.copy.is_none(),
                        "{r:?} leaked seat {} uncontrolled slot",
                        s.seat
                    );
                }
            }
            for m in s.minions() {
                assert!(
                    m.stored.iter().all(|c| c.id.is_none() && c.copy.is_none()),
                    "{r:?} leaked seat {} stored cards",
                    s.seat
                );
            }
        }
    };

    let validate = |seqs: &mut BTreeMap<Recipient, u64>,
                    strict_zero: bool,
                    delivery: &BTreeMap<Recipient, Vec<Out>>| {
        use zvtes_api::event::EventKind;
        for (&r, outs) in delivery {
            for o in outs {
                let val = serde_json::to_value(o).unwrap();
                if let Some(err) = out_schema.iter_errors(&val).next() {
                    panic!("{r:?} invalid Out: {err} at {}", err.instance_path);
                }
                if !(r == Recipient::Spectator && matches!(o.message, Message::Joined(_))) {
                    match seqs.get_mut(&r) {
                        Some(prev) => {
                            assert_eq!(o.seq, *prev + 1, "{r:?} non-monotonic seq");
                            *prev = o.seq;
                        }
                        None => {
                            if strict_zero {
                                assert_eq!(o.seq, 1, "{r:?} first seq must be 1");
                            } else {
                                assert!(o.seq > 0, "{r:?} resumed seq must be > 0");
                            }
                            seqs.insert(r, o.seq);
                        }
                    }
                }
                match &o.message {
                    Message::Joined(j) => check_view(r, &j.view),
                    Message::Decision(d) => {
                        assert_eq!(r, Recipient::Seat(d.seat), "Decision leaked to {r:?}");
                        check_view(r, &d.view);
                    }
                    Message::Events { events, view } => {
                        if let Some(v) = view {
                            check_view(r, v);
                        }
                        for ev in events {
                            match &ev.kind {
                                EventKind::AutoPassed { seat, .. } => {
                                    assert_eq!(r, Recipient::Seat(*seat), "AutoPassed leaked");
                                }
                                EventKind::Looked { .. } => {
                                    assert_ne!(r, Recipient::Spectator, "Looked leaked");
                                }
                                _ => {}
                            }
                        }
                    }
                    Message::Over(over) => check_view(r, &over.view),
                    Message::Presence { seat, .. } => {
                        assert_ne!(
                            r,
                            Recipient::Seat(*seat),
                            "seat {seat} must not receive its own presence"
                        );
                    }
                    Message::Error(e) => panic!("{r:?} unexpected error: {e:?}"),
                    Message::Noted { .. } | Message::Replay { .. } => {}
                }
            }
        }
    };

    // Unjoined `after: Some(0)` must fall through to a full `Joined`.
    let spec_join = g.spectator_join(Some(0));
    validate(
        &mut seqs,
        true,
        &BTreeMap::from([(Recipient::Spectator, spec_join.clone())]),
    );
    let Message::Joined(sj) = &spec_join[0].message else {
        panic!("expected spectator Joined");
    };
    assert_eq!(
        sj.seats
            .iter()
            .map(|s| (s.kind, s.connected))
            .collect::<Vec<_>>(),
        vec![
            (SeatKind::Human, Some(false)),
            (SeatKind::ExternalAgent, Some(false)),
            (SeatKind::Bot, None),
            (SeatKind::Bot, None),
        ]
    );

    let d0 = g.handle_all(
        0,
        cmd(Command::Join {
            token: None,
            after: Some(0),
        }),
    );
    validate(&mut seqs, true, &d0);
    assert!(!d0.contains_key(&Recipient::Seat(1)));
    let Message::Joined(j0) = &d0[&Recipient::Seat(0)][0].message else {
        panic!("expected seat 0 Joined");
    };
    assert_eq!(j0.seats[0].connected, Some(true));
    assert_eq!(j0.seats[1].connected, Some(false));
    assert_eq!(j0.seats[2].connected, None);
    assert_eq!(
        d0[&Recipient::Spectator][0].message,
        Message::Presence {
            seat: 0,
            connected: true
        }
    );

    let d1 = g.handle_all(
        1,
        cmd(Command::Join {
            token: None,
            after: Some(0),
        }),
    );
    validate(&mut seqs, true, &d1);
    let Message::Joined(j1) = &d1[&Recipient::Seat(1)][0].message else {
        panic!("expected seat 1 Joined");
    };
    assert_eq!(j1.seats[0].connected, Some(true));
    assert_eq!(j1.seats[1].connected, Some(true));
    for r in [Recipient::Seat(0), Recipient::Spectator] {
        assert_eq!(d1[&r].len(), 1, "{r:?} should get only Presence");
        assert_eq!(
            d1[&r][0].message,
            Message::Presence {
                seat: 1,
                connected: true
            }
        );
    }

    let disc1 = g.disconnect(1);
    validate(&mut seqs, true, &disc1);
    assert!(!disc1.contains_key(&Recipient::Seat(1)));
    for r in [Recipient::Seat(0), Recipient::Spectator] {
        assert_eq!(disc1[&r].len(), 1);
        assert_eq!(
            disc1[&r][0].message,
            Message::Presence {
                seat: 1,
                connected: false
            }
        );
    }
    assert!(g.disconnect(1).is_empty(), "disconnect is idempotent");
    assert!(g.disconnect(2).is_empty(), "bot disconnect is a no-op");

    let seq0_before = seqs[&Recipient::Seat(0)];
    let seq1_before = seqs[&Recipient::Seat(1)];
    let disc0 = g.disconnect(0);
    validate(&mut seqs, true, &disc0);
    assert!(!disc0.contains_key(&Recipient::Seat(0)));
    assert_eq!(
        disc0[&Recipient::Seat(1)][0].message,
        Message::Presence {
            seat: 0,
            connected: false
        }
    );
    let reconn0 = g.handle_all(
        0,
        cmd(Command::Join {
            token: None,
            after: Some(seq0_before),
        }),
    );
    validate(&mut seqs, true, &reconn0);
    assert!(
        reconn0[&Recipient::Seat(0)].is_empty(),
        "seat 0 missed nothing and must not receive its own presence"
    );
    assert_eq!(
        reconn0[&Recipient::Seat(1)][0].message,
        Message::Presence {
            seat: 0,
            connected: true
        }
    );
    assert_eq!(
        reconn0[&Recipient::Spectator][0].message,
        Message::Presence {
            seat: 0,
            connected: true
        }
    );

    let reconn1 = g.handle_all(
        1,
        cmd(Command::Join {
            token: None,
            after: Some(seq1_before),
        }),
    );
    let r1_catchup = &reconn1[&Recipient::Seat(1)];
    assert_eq!(r1_catchup.len(), 2);
    let mut catchup_seqs = BTreeMap::from([(Recipient::Seat(1), seq1_before)]);
    validate(
        &mut catchup_seqs,
        false,
        &BTreeMap::from([(Recipient::Seat(1), r1_catchup.clone())]),
    );
    assert_eq!(
        r1_catchup[0].message,
        Message::Presence {
            seat: 0,
            connected: false
        }
    );
    assert_eq!(
        r1_catchup[1].message,
        Message::Presence {
            seat: 0,
            connected: true
        }
    );
    let reconn1_others: BTreeMap<_, _> = reconn1
        .iter()
        .filter(|(&r, _)| r != Recipient::Seat(1))
        .map(|(&r, v)| (r, v.clone()))
        .collect();
    validate(&mut seqs, true, &reconn1_others);
    for r in [Recipient::Seat(0), Recipient::Spectator] {
        assert_eq!(reconn1_others[&r].len(), 1);
        assert_eq!(
            reconn1_others[&r][0].message,
            Message::Presence {
                seat: 1,
                connected: true
            }
        );
    }

    let dup = g.handle_all(
        1,
        cmd(Command::Join {
            token: None,
            after: None,
        }),
    );
    validate(&mut seqs, true, &dup);
    assert!(!dup.contains_key(&Recipient::Seat(0)));
    assert!(!dup.contains_key(&Recipient::Spectator));

    let disc0_again = g.disconnect(0);
    validate(&mut seqs, true, &disc0_again);
    let fresh0 = g.handle_all(
        0,
        cmd(Command::Join {
            token: None,
            after: None,
        }),
    );
    validate(&mut seqs, true, &fresh0);
    assert!(matches!(
        fresh0[&Recipient::Seat(0)][0].message,
        Message::Joined(_)
    ));
    for r in [Recipient::Seat(1), Recipient::Spectator] {
        assert_eq!(fresh0[&r].len(), 1);
        assert_eq!(
            fresh0[&r][0].message,
            Message::Presence {
                seat: 0,
                connected: true
            }
        );
    }

    let mut resumed = Game::resume(
        "pres1".into(),
        g.record(),
        &NoBots,
        Box::new(Ticks(Default::default())),
    )
    .unwrap();
    let mut resumed_seqs = BTreeMap::new();
    let rj0 = resumed.handle_all(
        0,
        cmd(Command::Join {
            token: None,
            after: None,
        }),
    );
    validate(&mut resumed_seqs, false, &rj0);
    let Message::Joined(resumed_j0) = &rj0[&Recipient::Seat(0)][0].message else {
        panic!("expected resumed Joined for seat 0");
    };
    assert_eq!(resumed_j0.seats[0].connected, Some(true));
    assert_eq!(resumed_j0.seats[1].connected, Some(false));
    assert!(!rj0.contains_key(&Recipient::Seat(1)));
    let rj1 = resumed.handle_all(
        1,
        cmd(Command::Join {
            token: None,
            after: None,
        }),
    );
    validate(&mut resumed_seqs, false, &rj1);
    assert_eq!(
        rj1[&Recipient::Seat(0)][0].message,
        Message::Presence {
            seat: 1,
            connected: true
        }
    );

    let over = g.handle_all(0, cmd(Command::Leave));
    validate(&mut seqs, true, &over);
    assert!(g.is_over());
    assert!(g.disconnect(0).is_empty());
    assert!(g.disconnect(1).is_empty());
}

#[test]
fn streaming_delivers_human_and_bot_steps_incrementally_matching_handle_all() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use zvtes::agent::{Agent, RandomLegal};
    use zvtes_api::event::EventKind;
    use zvtes_api::record::BotRecord;
    use zvtes_host::{Bots, Recipient};

    #[derive(Clone)]
    struct CountingAgent {
        inner: RandomLegal,
        picks: Arc<AtomicUsize>,
    }

    impl Agent for CountingAgent {
        fn decide(
            &mut self,
            engine: &zvtes::game::Engine,
            req: &zvtes::decision::DecisionRequest,
        ) -> usize {
            self.picks.fetch_add(1, Ordering::SeqCst);
            self.inner.decide(engine, req)
        }

        fn fork(&self) -> Box<dyn Agent> {
            Box::new(self.clone())
        }
    }

    struct CountingBots(Arc<AtomicUsize>);

    impl Bots for CountingBots {
        fn profiles(&self) -> Vec<String> {
            vec!["counting".into()]
        }

        fn make(&self, profile: &str, seed: u64) -> Option<(Box<dyn Agent>, BotRecord)> {
            (profile == "counting").then(|| {
                (
                    Box::new(CountingAgent {
                        inner: RandomLegal::new(seed),
                        picks: self.0.clone(),
                    }) as Box<dyn Agent>,
                    BotRecord {
                        seat: 0,
                        profile: "counting".into(),
                        kind: "counting".into(),
                        weights: None,
                        temperature: None,
                        seed,
                        nudges: Default::default(),
                    },
                )
            })
        }
    }

    let (_, deck) = zvtes_host::catalog().remove(0);
    let spec = GameSpec {
        seed: Some(zvtes_api::format_seed(7)),
        time_limit: None,
        spectator_delay: None,
        client: None,
        bot_pool: None,
        seats: (0..4)
            .map(|i| SeatSpec {
                name: format!("p{i}"),
                deck: deck.clone(),
                player: if i == 0 {
                    Player::Human {
                        settings: Settings::default(),
                    }
                } else {
                    Player::Bot {
                        profile: "counting".into(),
                    }
                },
            })
            .collect(),
    };

    let stream_picks = Arc::new(AtomicUsize::new(0));
    let batch_picks = Arc::new(AtomicUsize::new(0));
    let mut g_stream = Game::new(
        "stream".into(),
        spec.clone(),
        &CountingBots(stream_picks.clone()),
        Box::new(Ticks(Default::default())),
    )
    .unwrap();
    let mut g_batch = Game::new(
        "stream".into(),
        spec,
        &CountingBots(batch_picks),
        Box::new(Ticks(Default::default())),
    )
    .unwrap();

    let merge = |chunks: &[(usize, zvtes_host::Delivery)]| -> zvtes_host::Delivery {
        let mut all = zvtes_host::Delivery::new();
        for (_, d) in chunks {
            for (&r, outs) in d {
                all.entry(r).or_default().extend(outs.iter().cloned());
            }
        }
        all
    };

    let join = cmd(Command::Join {
        token: None,
        after: None,
    });
    let mut join_chunks = Vec::new();
    g_stream.handle_streaming(0, join.clone(), |d| {
        join_chunks.push((stream_picks.load(Ordering::SeqCst), d));
    });
    let batch_join = g_batch.handle_all(0, join);
    assert_eq!(merge(&join_chunks), batch_join);
    assert!(
        matches!(
            join_chunks[0].1[&Recipient::Seat(0)][0].message,
            Message::Joined(_)
        ),
        "first streamed chunk must be Joined"
    );
    assert_eq!(join_chunks[0].0, 0, "Joined must flush before any bot runs");

    let mut pending = batch_join[&Recipient::Seat(0)]
        .iter()
        .rev()
        .find_map(|o| match &o.message {
            Message::Decision(d) => Some(d.clone()),
            _ => None,
        });
    let mut saw_burst = false;
    for _ in 0..40 {
        let Some(d) = pending.take() else { break };
        let opt = d
            .options
            .iter()
            .find(|o| o.key.kind == OptionKind::Pass)
            .unwrap_or(&d.options[0]);
        let ans = cmd(Command::Answer {
            decision: d.decision,
            option: opt.index,
            card: None,
        });
        let before = stream_picks.load(Ordering::SeqCst);
        let mut chunks = Vec::new();
        g_stream.handle_streaming(0, ans.clone(), |del| {
            chunks.push((stream_picks.load(Ordering::SeqCst), del));
        });
        let after = stream_picks.load(Ordering::SeqCst);
        let batch_del = g_batch.handle_all(0, ans);
        let merged = merge(&chunks);
        assert_eq!(merged, batch_del, "streamed output must match handle_all");

        if after - before >= 2 {
            // First chunk is the human's own step, flushed before any bot pick.
            assert_eq!(
                chunks[0].0, before,
                "human Events must flush before bots run"
            );
            let human_outs = &chunks[0].1[&Recipient::Seat(0)];
            assert!(human_outs.iter().any(|o| matches!(
                &o.message,
                Message::Events { events, .. }
                    if events.iter().any(|e| matches!(e.kind, EventKind::Decided { seat: 0, .. }))
            )));
            // Subsequent bot chunks flush incrementally before the burst ends.
            let bot_pick_counts: Vec<usize> = chunks[1..]
                .iter()
                .filter(|(_, del)| {
                    del.get(&Recipient::Seat(0)).is_some_and(|outs| {
                        outs.iter()
                            .any(|o| matches!(o.message, Message::Events { .. }))
                    })
                })
                .map(|(n, _)| *n)
                .collect();
            assert!(
                bot_pick_counts.iter().any(|&n| n > before && n < after),
                "bot steps must flush incrementally before burst finishes: before={before}, after={after}, counts={bot_pick_counts:?}"
            );
            saw_burst = true;
            break;
        }
        pending = batch_del.get(&Recipient::Seat(0)).and_then(|outs| {
            outs.iter().rev().find_map(|o| match &o.message {
                Message::Decision(d) => Some(d.clone()),
                _ => None,
            })
        });
    }
    assert!(saw_burst, "expected a multi-bot burst during seat 0's turn");
}
