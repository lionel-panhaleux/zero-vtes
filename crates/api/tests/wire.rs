//! The JSON a client sees and sends, pinned.

use serde_json::{json, Value};
use zvtes_api::event::{ActionOutcome, ActionRef};
use zvtes_api::ids::{ActionKind, MinionKind, OptionKind, Phase, Window};
use zvtes_api::option::{CardRef, ChoiceKey, DisciplineLevel, Effect, EffectKind, Mode};
use zvtes_api::view::{Card, Target};
use zvtes_api::*;

fn key(kind: OptionKind) -> ChoiceKey {
    ChoiceKey {
        kind,
        card: None,
        actor: None,
        minion: None,
        target: None,
        action: None,
        mode: None,
        amount: None,
        favor: None,
        blood: None,
        zone: None,
        value: None,
        ability: None,
        slot: None,
    }
}

fn option(index: u32, key: ChoiceKey) -> OptionView {
    OptionView {
        index,
        key,
        effects: vec![],
        abilities: None,
        apart: vec![],
        user: None,
        low_impact: false,
        count: None,
        text: None,
    }
}

fn effect(kind: EffectKind) -> Effect {
    Effect::new(kind)
}

fn view() -> TableView {
    TableView {
        viewer: Some(0),
        decision: 12,
        turn: 2,
        active: 0,
        phase: Phase::Minion,
        seats: vec![],
        action: None,
        combat: None,
        referendum: None,
        transfers: None,
        turns_reversed: false,
        active_effects: vec![],
    }
}

#[test]
fn commands_read_from_json() {
    let cases: Vec<(Value, Command)> = vec![
        (
            json!({"type": "join", "token": "t0k"}),
            Command::Join {
                token: Some("t0k".into()),
                after: None,
            },
        ),
        (
            json!({"type": "join", "after": 41}),
            Command::Join {
                token: None,
                after: Some(41),
            },
        ),
        (
            json!({"type": "answer", "decision": 12, "option": 3}),
            Command::Answer {
                decision: 12,
                option: 3,
                card: None,
            },
        ),
        (
            json!({"type": "answer", "decision": 12, "option": 0, "card": 101474}),
            Command::Answer {
                decision: 12,
                option: 0,
                card: Some(101474),
            },
        ),
        (
            json!({"type": "allocate", "decision": 12, "amounts": [2, 1]}),
            Command::Allocate {
                decision: 12,
                amounts: vec![2, 1],
            },
        ),
        (
            json!({"type": "vote_all", "decision": 12, "favor": true}),
            Command::VoteAll {
                decision: 12,
                favor: true,
            },
        ),
        (
            json!({"type": "undo", "decision": 12}),
            Command::Undo { decision: 12 },
        ),
        (
            json!({"type": "settings", "prompt_mode": "smart"}),
            Command::Settings(SettingsPatch {
                prompt_mode: Some(PromptMode::Smart),
                views: None,
                text: None,
                stops: None,
            }),
        ),
        (json!({"type": "leave"}), Command::Leave),
    ];
    for (j, c) in cases {
        assert_eq!(
            serde_json::from_value::<Command>(j.clone()).unwrap(),
            c,
            "{j}"
        );
        assert_eq!(serde_json::to_value(&c).unwrap(), j);
    }
    let sent: In = serde_json::from_value(json!({"id": 7, "type": "undo", "decision": 3})).unwrap();
    assert_eq!(sent.id, Some(7));
    assert_eq!(sent.command, Command::Undo { decision: 3 });
}

#[test]
fn a_decision_reads_flat() {
    let mut play = key(OptionKind::Play);
    play.card = Some(CardRef {
        id: Some(100_845),
        copy: None,
        from: None,
    });
    play.actor = Some(41);
    play.target = Some(Target::Seat { seat: 1 });
    play.mode = Some(Mode {
        index: 0,
        line: 0,
        disciplines: vec![DisciplineLevel {
            discipline: "dom".into(),
            superior: false,
        }],
        card_type: None,
        apart: vec![],
    });
    let mut keep = option(4, key(OptionKind::ResolveRider));
    keep.effects = vec![
        Effect {
            seat: Some(0),
            n: Some(-2),
            ..effect(EffectKind::Pool)
        },
        Effect {
            copy: Some(9),
            ..effect(EffectKind::Keep)
        },
    ];
    let mut shown = option(3, play);
    shown.text = Some("Play Govern the Unaligned at [dom] with Yael → Seat 2".into());
    let m = Out {
        seq: 5,
        reply_to: None,
        message: Message::Decision(Decision {
            decision: 12,
            seat: 0,
            window: Window::MinionPhase,
            source: None,
            purpose: None,
            about: None,
            play: None,
            due: vec![],
            options: vec![option(0, key(OptionKind::Pass)), shown, keep],
            undo: false,
            allocation: None,
            votes: None,
            prompt: None,
            unplayable: vec![],
            unplayable_by_actor: vec![],
            unplayable_in_play: vec![],
            view: view(),
        }),
    };
    let j = serde_json::to_value(&m).unwrap();
    assert_eq!(
        j,
        json!({
            "seq": 5, "type": "decision", "decision": 12, "seat": 0, "window": "minion_phase",
            "options": [
                {"index": 0, "kind": "pass"},
                {"index": 3, "kind": "play", "card": {"id": 100845}, "actor": 41,
                 "target": {"kind": "seat", "seat": 1},
                 "mode": {"index": 0, "line": 0,
                          "disciplines": [{"discipline": "dom", "superior": false}]},
                 "text": "Play Govern the Unaligned at [dom] with Yael → Seat 2"},
                {"index": 4, "kind": "resolve_rider",
                 "effects": [{"kind": "pool", "seat": 0, "n": -2},
                             {"kind": "keep", "copy": 9}]},
            ],
            "undo": false,
            "view": {"viewer": 0, "decision": 12, "turn": 2, "active": 0,
                     "phase": "minion", "seats": []},
        })
    );
    assert_eq!(serde_json::from_value::<Out>(j).unwrap(), m);
}

#[test]
fn events_are_tagged_by_kind() {
    let e = Event {
        kind: EventKind::EntersPlay {
            card: Card {
                copy: Some(7),
                id: Some(200_001),
                crypt: true,
                nth: Some(1),
                numbered: None,
            },
            seat: 2,
            on: None,
            minion: Some(MinionKind::Vampire),
            effect: false,
            owner: None,
            mode: None,
        },
        text: None,
    };
    let j = serde_json::to_value(&e).unwrap();
    assert_eq!(
        j,
        json!({"kind": "enters_play",
               "card": {"copy": 7, "id": 200001, "crypt": true, "nth": 1}, "seat": 2,
               "minion": "vampire"})
    );
    assert_eq!(serde_json::from_value::<Event>(j).unwrap(), e);
    let e = Event {
        kind: EventKind::ActionBlocked {
            seat: 1,
            acting: 7,
            action: ActionRef {
                kind: ActionKind::Bleed,
                card: None,
                source: None,
                target: Some(Target::Seat { seat: 2 }),
                directed_seats: vec![2],
            },
            blocker: 12,
            joint_blocker: None,
        },
        text: Some("Belinde's bleed is blocked by Jimmy".into()),
    };
    let j = serde_json::to_value(&e).unwrap();
    assert_eq!(
        j,
        json!({"kind": "action_blocked", "seat": 1, "acting": 7,
               "action": {"kind": "bleed", "target": {"kind": "seat", "seat": 2}, "directed_seats": [2]},
               "blocker": 12, "text": "Belinde's bleed is blocked by Jimmy"})
    );
    assert_eq!(serde_json::from_value::<Event>(j).unwrap(), e);
    let e = Event {
        kind: EventKind::ActionBlocked {
            seat: 1,
            acting: 7,
            action: ActionRef {
                kind: ActionKind::Bleed,
                card: None,
                source: None,
                target: Some(Target::Seat { seat: 2 }),
                directed_seats: vec![2],
            },
            blocker: 12,
            joint_blocker: Some(13),
        },
        text: None,
    };
    let j = serde_json::to_value(&e).unwrap();
    assert_eq!(
        j,
        json!({"kind": "action_blocked", "seat": 1, "acting": 7,
               "action": {"kind": "bleed", "target": {"kind": "seat", "seat": 2}, "directed_seats": [2]},
               "blocker": 12, "joint_blocker": 13})
    );
    assert_eq!(serde_json::from_value::<Event>(j).unwrap(), e);
    let e = Event {
        kind: EventKind::ActionEnds {
            seat: 1,
            acting: 7,
            action: ActionRef {
                kind: ActionKind::Bleed,
                card: None,
                source: None,
                target: Some(Target::Seat { seat: 2 }),
                directed_seats: vec![2],
            },
            outcome: ActionOutcome::Blocked,
            blocker: Some(12),
        },
        text: None,
    };
    let j = serde_json::to_value(&e).unwrap();
    assert_eq!(
        j,
        json!({"kind": "action_ends", "seat": 1, "acting": 7, "action": {"kind": "bleed", "target": {"kind": "seat", "seat": 2}, "directed_seats": [2]},
               "outcome": "blocked", "blocker": 12})
    );
    assert_eq!(serde_json::from_value::<Event>(j).unwrap(), e);
    // Undirected actions always serialize `"directed_seats": []`, and
    // pre-3.22.0 JSON without `directed_seats` deserializes to `[]` (§9).
    let undirected = Event {
        kind: EventKind::ActionStarts {
            seat: 1,
            acting: Card {
                copy: Some(7),
                id: Some(200_001),
                crypt: true,
                nth: Some(1),
                numbered: None,
            },
            minion: MinionKind::Vampire,
            action: ActionRef {
                kind: ActionKind::Hunt,
                card: None,
                source: None,
                target: None,
                directed_seats: Vec::new(),
            },
        },
        text: None,
    };
    let uj = serde_json::to_value(&undirected).unwrap();
    assert_eq!(
        uj,
        json!({"kind": "action_starts", "seat": 1,
               "acting": {"copy": 7, "id": 200001, "crypt": true, "nth": 1},
               "minion": "vampire",
               "action": {"kind": "hunt", "directed_seats": []}})
    );
    assert_eq!(serde_json::from_value::<Event>(uj).unwrap(), undirected);
    let legacy = json!({"kind": "action_starts", "seat": 1,
                        "acting": {"copy": 7, "id": 200001, "crypt": true, "nth": 1},
                        "minion": "vampire", "action": {"kind": "hunt"}});
    assert_eq!(serde_json::from_value::<Event>(legacy).unwrap(), undirected);
    let e = Event {
        kind: EventKind::CombatEnds,
        text: Some("The combat ends".into()),
    };
    let j = serde_json::to_value(&e).unwrap();
    assert_eq!(j, json!({"kind": "combat_ends", "text": "The combat ends"}));
    assert_eq!(serde_json::from_value::<Event>(j).unwrap(), e);
}

#[test]
fn a_card_back_is_empty() {
    let back = Card {
        copy: None,
        id: None,
        crypt: false,
        nth: None,
        numbered: None,
    };
    assert_eq!(serde_json::to_value(back).unwrap(), json!({}));
}

#[test]
fn ids_a_later_host_adds_read_as_unknown() {
    let w: Window = serde_json::from_value(json!("a_window_from_the_future")).unwrap();
    assert_eq!(w, Window::Unknown);
    let k: ChoiceKey = serde_json::from_value(json!({"kind": "new_kind"})).unwrap();
    assert_eq!(k.kind, OptionKind::Unknown);
}

#[test]
fn transfer_back_roundtrips_and_accepts_legacy_withdraw_alias() {
    let k = key(OptionKind::TransferBack);
    let j = serde_json::to_value(&k).unwrap();
    assert_eq!(j, json!({"kind": "transfer_back"}));
    assert_eq!(serde_json::from_value::<ChoiceKey>(j).unwrap(), k);
    let legacy: ChoiceKey = serde_json::from_value(json!({"kind": "withdraw"})).unwrap();
    assert_eq!(legacy, k);
}

#[test]
fn a_spec_defaults_a_human_seat_settings() {
    let s: GameSpec = serde_json::from_value(json!({
        "seats": [
            {"name": "Me", "deck": {"200001": 12}, "player": {"type": "human"}},
            {"name": "Bot", "deck": {}, "player": {"type": "bot", "profile": "p9"}},
        ]
    }))
    .unwrap();
    assert_eq!(s.seed, None);
    assert_eq!(
        s.seats[0].player,
        Player::Human {
            settings: Settings::default()
        }
    );
    let partial: Settings = serde_json::from_value(json!({"text": true})).unwrap();
    assert!(partial.text && partial.prompt_mode == PromptMode::All);
    // Legacy 1.x–3.3 records with `opportunities` still deserialize cleanly.
    let legacy: Settings = serde_json::from_value(json!({"opportunities": false})).unwrap();
    assert_eq!(legacy.prompt_mode, PromptMode::All);
    let mut s = Settings::default();
    s.apply(SettingsPatch {
        prompt_mode: Some(PromptMode::Smart),
        views: None,
        text: None,
        stops: Some([(Window::CardAsPlayed, Some(StopMode::AutoPass))].into()),
    });
    assert!(s.prompt_mode == PromptMode::Smart && !s.text);
    assert_eq!(
        s.stops.get(&Window::CardAsPlayed),
        Some(&StopMode::AutoPass)
    );
    s.apply(SettingsPatch {
        stops: Some([(Window::CardAsPlayed, None)].into()),
        ..SettingsPatch::default()
    });
    assert!(s.stops.is_empty());

    // 128-bit hex seed and legacy 1.x/2.x integer seed both deserialize.
    let hex: GameSpec = serde_json::from_value(json!({
        "seed": "00000000000000000000000000000007",
        "seats": [
            {"name": "A", "deck": {}, "player": {"type": "human"}},
            {"name": "B", "deck": {}, "player": {"type": "external_agent"}},
        ]
    }))
    .unwrap();
    assert_eq!(
        hex.seed.as_deref(),
        Some("00000000000000000000000000000007")
    );
    let legacy: GameSpec = serde_json::from_value(json!({
        "seed": 7,
        "seats": [
            {"name": "A", "deck": {}, "player": {"type": "human"}},
            {"name": "B", "deck": {}, "player": {"type": "bot", "profile": "wall"}},
        ]
    }))
    .unwrap();
    assert_eq!(legacy.seed, hex.seed);
}

#[test]
fn presence_message_and_seat_info_roundtrip() {
    for connected in [false, true] {
        let m = Out {
            seq: 9,
            reply_to: None,
            message: Message::Presence { seat: 1, connected },
        };
        let j = serde_json::to_value(&m).unwrap();
        assert_eq!(
            j,
            json!({"seq": 9, "type": "presence", "seat": 1, "connected": connected})
        );
        assert_eq!(serde_json::from_value::<Out>(j).unwrap(), m);
    }

    let human = SeatInfo {
        name: "Alice".into(),
        kind: SeatKind::Human,
        bot: None,
        connected: Some(true),
    };
    let hj = serde_json::to_value(&human).unwrap();
    assert_eq!(
        hj,
        json!({"name": "Alice", "kind": "human", "connected": true})
    );
    assert_eq!(serde_json::from_value::<SeatInfo>(hj).unwrap(), human);

    let bot = SeatInfo {
        name: "Bot 1".into(),
        kind: SeatKind::Bot,
        bot: Some("network".into()),
        connected: None,
    };
    let bj = serde_json::to_value(&bot).unwrap();
    assert_eq!(
        bj,
        json!({"name": "Bot 1", "kind": "bot", "bot": "network"})
    );
    assert_eq!(serde_json::from_value::<SeatInfo>(bj).unwrap(), bot);

    // 3.0.0 SeatInfo without `connected` still deserializes cleanly.
    let v30: SeatInfo = serde_json::from_value(json!({"name": "Old", "kind": "human"})).unwrap();
    assert_eq!(v30.connected, None);
}

#[test]
fn card_as_played_play_view_round_trips() {
    use zvtes_api::option::SlotRef;
    use zvtes_api::PlayView;

    let m = Out {
        seq: 11,
        reply_to: None,
        message: Message::Decision(Decision {
            decision: 25,
            seat: 1,
            window: Window::CardAsPlayed,
            source: Some(CardRef {
                id: Some(100880),
                copy: Some(77),
                from: None,
            }),
            purpose: None,
            about: None,
            play: Some(Box::new(PlayView {
                seat: 0,
                actor: None,
                mode: Some(Mode {
                    index: 0,
                    line: 0,
                    disciplines: vec![],
                    card_type: None,
                    apart: vec![],
                }),
                target: Some(Target::Card { copy: 12 }),
                slot: None,
                x: None,
                detail: Some("black_hand_vampire".into()),
                minions: vec![34],
                points: vec![],
                slots: vec![],
                cards: vec![],
                term_seat: None,
                discipline: None,
                clan: None,
            })),
            due: vec![],
            options: vec![option(0, key(OptionKind::Pass))],
            undo: false,
            allocation: None,
            votes: None,
            prompt: None,
            unplayable: vec![],
            unplayable_by_actor: vec![],
            unplayable_in_play: vec![],
            view: view(),
        }),
    };
    let j = serde_json::to_value(&m).unwrap();
    assert_eq!(
        j["play"],
        json!({
            "seat": 0,
            "mode": {"index": 0, "line": 0},
            "target": {"kind": "card", "copy": 12},
            "detail": "black_hand_vampire",
            "minions": [34],
        })
    );
    assert_eq!(serde_json::from_value::<Out>(j).unwrap(), m);

    let slot_play = PlayView {
        seat: 0,
        actor: Some(5),
        mode: Some(Mode {
            index: 1,
            line: 1,
            disciplines: vec![DisciplineLevel {
                discipline: "dom".into(),
                superior: true,
            }],
            card_type: None,
            apart: vec![],
        }),
        slot: Some(SlotRef { seat: 0, slot: 2 }),
        ..Default::default()
    };
    let sj = serde_json::to_value(&slot_play).unwrap();
    assert_eq!(
        sj,
        json!({
            "seat": 0,
            "actor": 5,
            "mode": {
                "index": 1,
                "line": 1,
                "disciplines": [{"discipline": "dom", "superior": true}]
            },
            "slot": {"seat": 0, "slot": 2},
        })
    );
    assert_eq!(serde_json::from_value::<PlayView>(sj).unwrap(), slot_play);
}

#[test]
fn seat_view_turns_taken_round_trips_and_defaults_to_zero() {
    use zvtes_api::view::SeatView;

    let legacy = json!({
        "seat": 2,
        "name": "C",
        "pool": 30,
        "vp_halves": 0,
        "ousted": false,
        "edge": false,
        "prey": 3,
        "predator": 1,
        "crypt": [],
        "library": [],
        "hand": [],
        "ash_heap": [],
        "removed": [],
        "uncontrolled": [],
        "ready": [],
        "torpor": [],
        "in_play": [],
        "limbo": [],
    });
    let mut seat: SeatView = serde_json::from_value(legacy).unwrap();
    assert_eq!(seat.turns_taken, 0);
    assert_eq!(
        serde_json::to_value(&seat).unwrap()["turns_taken"],
        json!(0)
    );

    seat.turns_taken = 6;
    let encoded = serde_json::to_value(&seat).unwrap();
    assert_eq!(encoded["turns_taken"], json!(6));
    assert_eq!(serde_json::from_value::<SeatView>(encoded).unwrap(), seat);
}
