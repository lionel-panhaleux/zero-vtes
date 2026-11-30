//! The contract held over random games (docs/online-plan.md "Contract
//! tests"): every message validates against `schema.json` (records too);
//! a game is deterministic (the same spec and commands, the same
//! messages, byte for byte); no message names a card the seat was never
//! shown.

use serde_json::{json, Value};
use zvtes_api::ids::OptionKind;
use zvtes_api::spec::Views;
use zvtes_api::{Command, GameSpec, In, Message, Out, Player, SeatSpec, Settings};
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

fn game(seed: u32) -> Game {
    let decks = zvtes_host::catalog();
    let styles = ["aggro_bleed", "wall", "random"];
    let human = seed as usize % 4;
    let settings = Settings {
        opportunities: !seed.is_multiple_of(3),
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

#[test]
fn every_message_and_record_validates_against_the_schema() {
    let seeds: u32 = std::env::var("HOST_SEEDS").map_or(12, |s| s.parse().unwrap());
    let (out, record) = (schema("Out"), schema("GameRecord"));
    let mut n = 0;
    for seed in 1..=seeds {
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
            n += 1;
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
    for seed in [3, 8, 21] {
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
    let seeds: u32 = std::env::var("HOST_SEEDS").map_or(24, |s| s.parse().unwrap());
    let mut checked = 0;
    for seed in 1..=seeds {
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
                    OptionKind::TakeFrom => k.zone.is_some_and(|z| z.zone != Zone::AshHeap),
                    _ => false,
                };
                if hidden {
                    checked += 1;
                    assert!(
                        k.card.as_ref().is_none_or(|c| c.id.is_none()),
                        "seed {seed}: another seat's hidden card named: {e:?}"
                    );
                }
            }
        }
    }
    eprintln!("{seeds} games: {checked} hidden choices told without their card");
}

/// Game of Malkav: another seat's secret number is told chosen, not which
/// (`Purpose::SecretNumber`); the human's own pick is its own. Every deck a
/// Malkavian precon with Game of Malkav added, the bots random.
#[test]
fn another_seats_secret_number_is_not_told() {
    use zvtes_api::event::EventKind;
    use zvtes_api::ids::Window;
    let precon = zvtes_host::catalog()
        .into_iter()
        .find(|(name, _)| name.contains("Malkavian"))
        .expect("a Malkavian precon")
        .1;
    let mut deck = precon.clone();
    *deck.entry("100800".into()).or_default() += 8;
    let (mut hidden, mut own) = (0, 0);
    for seed in 1..=30u32 {
        let spec = GameSpec {
            seed: Some(zvtes_api::format_seed(u128::from(seed))),
            time_limit: Some(12),
            spectator_delay: None,
            client: Some("tests".into()),
            seats: (0..3)
                .map(|i| SeatSpec {
                    name: format!("Seat {i}"),
                    deck: deck.clone(),
                    player: if i == 0 {
                        Player::Human {
                            settings: Settings {
                                opportunities: true,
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
                    assert!(choice.key.amount.is_some(), "the human's own pick");
                } else {
                    hidden += 1;
                    // Nothing says the number: no amount, index 0, no effects.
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
        seats: vec![
            SeatSpec {
                name: "Alice".into(),
                deck: decks[0].1.clone(),
                player: Player::Human {
                    settings: Settings {
                        opportunities: true,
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
                        opportunities: false,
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
