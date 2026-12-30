//! The server's HTTP surface as OpenAPI 3.1 (`crates/api/openapi.json`,
//! served at `/openapi.json` and read by the reference at `/docs`): the
//! routes of `docs/protocol.md` §10 but the operator's, the WebSocket as
//! a route whose frames are the `In` and `Out` models, and
//! `docs/protocol.md` as the intro. The models are the JSON Schema's
//! `$defs` (OpenAPI 3.1 schemas are JSON Schema 2020-12).

use serde_json::{json, Value};

fn model(name: &str) -> Value {
    json!({"$ref": format!("#/components/schemas/{name}")})
}

fn ok(description: &str, schema: Value) -> Value {
    json!({"description": description, "content": {"application/json": {"schema": schema}}})
}

fn plain(description: &str) -> Value {
    json!({"description": description, "content": {"text/plain": {"schema": {"type": "string"}}}})
}

fn game_id() -> Value {
    json!({
        "name": "game", "in": "path", "required": true,
        "description": "The game's id, from `POST /games`.",
        "schema": {"type": "string"},
    })
}

fn deck_list() -> Value {
    json!({
        "type": "object",
        "description": "Card → copies: a KRCG card id (a string), or a card's name as \
            `GET /cards` gives it.",
        "additionalProperties": {"type": "integer", "minimum": 0},
    })
}

fn version() -> Value {
    json!({
        "tags": ["Server"],
        "summary": "Versions, bots and limits",
        "description": "The protocol version, the engine commit, the bot profiles a seat \
            may name (`network` for the trained policy; `aggro_bleed`, `wall` and `random` \
            scripted) and the server's limits.",
        "operationId": "version",
        "responses": {"200": ok("The server's versions and limits.", json!({
            "type": "object",
            "required": ["protocol", "engine", "profiles", "limits"],
            "properties": {
                "protocol": {"type": "string", "description": "The protocol version (semver)."},
                "engine": {"type": "string", "description": "The engine's commit."},
                "profiles": {"type": "array", "items": {"type": "string"},
                    "description": "The bot profiles offered."},
                "weights": {"type": ["string", "null"],
                    "description": "The SHA-256 of the served policy weights."},
                "limits": {
                    "type": "object",
                    "properties": {
                        "seats": {"type": "array", "items": {"type": "integer"},
                            "description": "The fewest and the most seats."},
                        "humans": {"type": "array", "items": {"type": "integer"},
                            "description": "The fewest and the most human or external agent seats."},
                        "time_limit": {"type": "integer",
                            "description": "The longest time limit, in player turns."},
                        "idle_timeout": {"type": "integer",
                            "description": "Seconds without a command before a game ends."},
                        "games_per_hour": {"type": "integer",
                            "description": "Games an address may create per hour."},
                    },
                },
            },
            "example": {
                "protocol": "3.1.0", "engine": "331ce66d7d55",
                "profiles": ["aggro_bleed", "wall", "random", "network"],
                "weights": "b9035931a5276ec68d7c8c03b516861df8502d475a670579b9615cdc6c870d65",
                "limits": {"seats": [2, 5], "humans": [1, 5], "time_limit": 200,
                    "idle_timeout": 1800, "games_per_hour": 30},
            },
        }))},
    })
}

fn catalog() -> Value {
    json!({
        "tags": ["Server"],
        "summary": "The decks",
        "description": "The decklists the engine ships (the V5 preconstructed decks and \
            the last 18 months' tournament-winning decks within its card pool), as \
            `[name, deck]` pairs: a deck goes as is in a seat of `POST /games`. With \
            `seats=2`, VEKN's suggested two-player decklists, the decks a 2-seat game \
            takes.",
        "operationId": "catalog",
        "parameters": [{
            "name": "seats", "in": "query", "required": false,
            "description": "2: the two-player variant's decklists.",
            "schema": {"type": "integer", "minimum": 2, "maximum": 5},
        }],
        "responses": {"200": ok("The decks, by name.", json!({
            "type": "array",
            "items": {
                "type": "array",
                "prefixItems": [{"type": "string", "description": "The deck's name."}, deck_list()],
                "minItems": 2, "maxItems": 2,
            },
            "example": [["Toreador (Fifth Edition)", {"201538": 2, "201540": 1, "100031": 2}]],
        }))},
    })
}

fn catalog_decks() -> Value {
    json!({
        "tags": ["Server"],
        "summary": "What each deck is",
        "description": "The decks of `GET /catalog`, in its order, each with what it is: \
            its `kind` (a precon, a New Blood starter or a tournament winner), its own `title`, and a \
            tournament winner's TWDA id, event and date. The two-player variant's \
            decklists stay at `GET /catalog?seats=2`.",
        "operationId": "catalogDecks",
        "responses": {"200": ok("The decks, described.", json!({
            "type": "array", "items": model("CatalogDeck"),
        }))},
    })
}

fn taught() -> Value {
    json!({
        "tags": ["Server"],
        "summary": "The decks the bot plays worst",
        "description": "The tournament-winning decks of `GET /catalog`, measured with the \
            served `network` weights (`weights`: `GET /version`'s), the weakest first by \
            their share of the victory points, each with its decklist, event and date: \
            the decks to play against it to teach it. 404 when the served weights have \
            no measure.",
        "operationId": "taught",
        "responses": {
            "200": ok("The served weights' measure.", model("TaughtDecks")),
            "404": {"description": "No measure for the served weights."},
        },
    })
}

fn cards() -> Value {
    json!({
        "tags": ["Server"],
        "summary": "The cards",
        "description": "The cards the engine plays, as `[id, name]` pairs: the KRCG id, \
            and the name a decklist may give for it (a vampire whose name several carry \
            with KRCG's suffix, its group and `ADV`).",
        "operationId": "cards",
        "responses": {"200": ok("The cards, the crypt then the library.", json!({
            "type": "array",
            "items": {
                "type": "array",
                "prefixItems": [
                    {"type": "integer", "description": "The KRCG id."},
                    {"type": "string", "description": "The name."},
                ],
                "minItems": 2, "maxItems": 2,
            },
            "example": [[200107, "Anson"], [201362, "Theo Bell (G2)"], [100029, "Aid from Bats"]],
        }))},
    })
}

fn check_deck() -> Value {
    json!({
        "tags": ["Server"],
        "summary": "Check a deck",
        "description": "Whether a game would take this deck: playable, or the `SpecError` \
            `POST /games` would refuse it with (its `seat` 0): `unsupported` names each \
            card outside the engine's pool, `deck_size` a deck too small to deal, \
            `two_player_deck` (with `seats=2`) a deck outside VEKN's two-player variant.",
        "operationId": "checkDeck",
        "parameters": [{
            "name": "seats", "in": "query", "required": false,
            "description": "The game's seats (default 4); 2: the two-player variant's rules.",
            "schema": {"type": "integer", "minimum": 2, "maximum": 5},
        }],
        "requestBody": {
            "required": true,
            "content": {"application/json": {
                "schema": deck_list(),
                "example": {"Anson": 4, "201362": 2, "Theo Bell (G6)": 2, "Aid from Bats": 7},
            }},
        },
        "responses": {
            "200": ok("The deck is playable.", json!({
                "type": "object",
                "required": ["playable"],
                "properties": {"playable": {"const": true}},
            })),
            "400": ok("The deck is refused.", model("SpecError")),
        },
    })
}

fn feedback_replies() -> Value {
    json!({
        "tags": ["Server"],
        "summary": "Check operator replies to feedback reports",
        "description": "Batch-fetches operator replies for per-report `receipt` tokens \
            returned in `noted` messages. Tokens are sent in the JSON body (never the URL \
            or query string) so they stay out of access logs. Unknown or unreplied receipts \
            are silently omitted; at most 64 receipts per request.",
        "operationId": "feedbackReplies",
        "requestBody": {
            "required": true,
            "content": {"application/json": {
                "schema": model("FeedbackRepliesRequest"),
                "example": {"receipts": ["0123456789abcdef0123456789abcdef"]},
            }},
        },
        "responses": {
            "200": ok("Operator replies for any replied receipts.", model("FeedbackRepliesResponse")),
            "400": plain("Too many receipts in one batch (maximum 64)."),
        },
    })
}

fn create() -> Value {
    json!({
        "tags": ["Games"],
        "summary": "Create a game",
        "description": "Deals a game: 2 to 5 seats in seating order, 1 to 5 interactive seats \
            (`human` or `external_agent`), the rest bots (a profile from `GET /version`), each \
            with a deck (from `GET /catalog`, or any deck within the engine's pool, at least 4 \
            crypt and 7 library cards to deal; at 2 seats, VEKN's two-player variant: a library \
            of 40 to 60 cards, each on its list, else `two_player_deck`). Returns one-time \
            per-seat claim codes (exchanged at `POST /games/{game}/claim` for private seat \
            tokens so creators never see another human's seat token) and a public spectator \
            token. Not tried from this page: each call creates a recorded game.",
        "operationId": "createGame",
        "requestBody": {
            "required": true,
            "content": {"application/json": {
                "schema": model("GameSpec"),
                "example": {
                    "seats": [
                        {"name": "Me", "deck": {"201538": 2, "100031": 2},
                         "player": {"type": "human", "settings": {"text": true}}},
                        {"name": "Bot 1", "deck": {"201538": 2, "100031": 2},
                         "player": {"type": "bot", "profile": "elder"}},
                        {"name": "Bot 2",
                         "player": {"type": "bot", "profile": "wall"}},
                    ],
                    "client": "my-client 0.1",
                },
            }},
        },
        "responses": {
            "200": ok("The game is dealt.", model("CreatedGame")),
            "400": ok("The spec is refused: a deck, a profile, the seats, the time limit, or the seed.",
                model("SpecError")),
            "429": plain("Too many games from this address this hour."),
            "503": plain("The server is full: try again later."),
        },
    })
}

fn claim() -> Value {
    json!({
        "tags": ["Games"],
        "summary": "Claim a seat",
        "description": "Exchanges a one-time per-seat claim code from `POST /games` for a \
            private seat token to use in `join` on the game's WebSocket. Each claim code may be \
            used once (a second attempt returns 409 Conflict).",
        "operationId": "claimSeat",
        "parameters": [game_id()],
        "requestBody": {
            "required": true,
            "content": {"application/json": {
                "schema": model("ClaimRequest"),
            }},
        },
        "responses": {
            "200": ok("The seat is claimed.", model("ClaimResponse")),
            "401": {"description": "Unknown claim code."},
            "404": {"description": "No live game with this id."},
            "409": {"description": "This seat was already claimed."},
        },
    })
}

fn socket() -> Value {
    json!({
        "tags": ["Games"],
        "summary": "Play or spectate (WebSocket)",
        "description": "Upgrade to a WebSocket (`wss://`). One JSON object per text frame: \
            the client sends commands (the `In` model), the host sends messages (the `Out` \
            model). The first command is `join` with a claimed seat token or the game's \
            `spectator_token`; after a disconnection, `join` again with `after`, the last \
            `seq` received, and the host sends what followed. A browser page must come from \
            an origin the server serves (403 otherwise); other clients send no `Origin`.",
        "operationId": "play",
        "parameters": [game_id()],
        "responses": {
            "101": {"description": "Switching protocols: the game's socket. Frames: `In` \
                (client → host), `Out` (host → client)."},
            "403": {"description": "A browser page from an origin the server does not serve."},
            "404": {"description": "No live game with this id."},
        },
    })
}

fn record() -> Value {
    json!({
        "tags": ["Games"],
        "summary": "A game's record",
        "description": "The game as recorded: the spec with its seed, the bot profiles, \
            every decision answered, the result. Once the game is over only: replaying the \
            record would show the hidden cards. Authorized by any claimed seat token or the \
            game's spectator token.",
        "operationId": "gameRecord",
        "parameters": [game_id()],
        "security": [{"seat": []}],
        "responses": {
            "200": ok("The record.", model("GameRecord")),
            "401": {"description": "No token, or not this game's."},
            "404": {"description": "No such game."},
            "409": {"description": "The game is not over yet."},
        },
    })
}

/// `docs/protocol.md` as the reference's intro: without its title (the
/// reference's own) and its maintainers' note.
fn intro() -> &'static str {
    let doc = include_str!("../../../docs/protocol.md");
    let doc = doc
        .split_once('\n')
        .map_or(doc, |(_, rest)| rest)
        .trim_start();
    match doc.strip_prefix("<!--").and_then(|d| d.split_once("-->")) {
        Some((_, rest)) => rest.trim_start(),
        None => doc,
    }
}

/// Normalize `schemars` output for OpenAPI 3.1 / Scalar presentation:
/// - Collapse string-enum `oneOf` fragments (`enum` + per-doc `const` branches)
///   into a single `type: "string"` + `enum` + `x-enum-descriptions` map.
/// - Label tagged-object `oneOf` branches with `title` from their tag `const`
///   and attach `discriminator.propertyName` on the parent schema.
fn normalize_schemas(schemas: &mut serde_json::Map<String, Value>) {
    for schema in schemas.values_mut() {
        let Some(obj) = schema.as_object_mut() else {
            continue;
        };
        if collapse_string_enum(obj) {
            continue;
        }
        label_tagged_union(obj);
    }
}

fn collapse_string_enum(obj: &mut serde_json::Map<String, Value>) -> bool {
    let Some(branches) = obj.get("oneOf").and_then(Value::as_array) else {
        return false;
    };
    if branches.is_empty()
        || !branches.iter().all(|b| {
            b.as_object().is_some_and(|m| {
                m.get("type").and_then(Value::as_str) == Some("string")
                    && !m.contains_key("properties")
                    && (m.get("enum").and_then(Value::as_array).is_some()
                        || m.get("const").and_then(Value::as_str).is_some())
            })
        })
    {
        return false;
    }

    let mut values = Vec::new();
    let mut descriptions = serde_json::Map::new();
    for branch in branches {
        let m = branch.as_object().unwrap();
        if let Some(arr) = m.get("enum").and_then(Value::as_array) {
            for v in arr {
                values.push(v.clone());
            }
        } else if let Some(s) = m.get("const").and_then(Value::as_str) {
            values.push(Value::String(s.to_string()));
            if let Some(desc) = m.get("description").and_then(Value::as_str) {
                descriptions.insert(s.to_string(), Value::String(desc.to_string()));
            }
        }
    }

    obj.remove("oneOf");
    obj.insert("type".into(), Value::String("string".into()));
    obj.insert("enum".into(), Value::Array(values));
    if !descriptions.is_empty() {
        obj.insert("x-enum-descriptions".into(), Value::Object(descriptions));
    }
    true
}

fn branch_tag(branch: &Value) -> Option<(String, String)> {
    let props = branch.get("properties")?.as_object()?;
    let mut found = None;
    for (k, v) in props {
        if let Some(c) = v.get("const").and_then(Value::as_str) {
            if found.is_some() {
                return None;
            }
            found = Some((k.clone(), c.to_string()));
        }
    }
    found
}

fn label_tagged_union(obj: &mut serde_json::Map<String, Value>) {
    let Some(branches) = obj.get("oneOf").and_then(Value::as_array) else {
        return;
    };
    if branches.is_empty() {
        return;
    }
    let tags: Option<Vec<(String, String)>> = branches.iter().map(branch_tag).collect();
    let Some(tags) = tags else {
        return;
    };
    let prop = tags[0].0.clone();
    if !tags.iter().all(|(p, _)| p == &prop) {
        return;
    }

    if let Some(branches) = obj.get_mut("oneOf").and_then(Value::as_array_mut) {
        for (branch, (_, tag_val)) in branches.iter_mut().zip(tags.iter()) {
            if let Some(m) = branch.as_object_mut() {
                m.entry("title".to_string())
                    .or_insert_with(|| Value::String(tag_val.clone()));
            }
        }
    }
    obj.entry("discriminator".to_string())
        .or_insert_with(|| json!({ "propertyName": prop }));
}

/// The OpenAPI document, pretty JSON, stable across runs.
pub fn json() -> String {
    let schemas = Value::Object(crate::schema::defs());
    // The models refer to each other as OpenAPI components.
    let mut schemas: Value = serde_json::from_str(
        &serde_json::to_string(&schemas)
            .unwrap()
            .replace("\"#/$defs/", "\"#/components/schemas/"),
    )
    .unwrap();
    if let Some(map) = schemas.as_object_mut() {
        normalize_schemas(map);
    }
    let prefix = crate::protocol_prefix();
    let doc = json!({
        "openapi": "3.1.0",
        "info": {
            "title": "zero-vtes engine",
            "version": crate::PROTOCOL_VERSION,
            "description": intro(),
        },
        "servers": [
            {
                "url": format!("https://engine.krcg.org{prefix}"),
                "description": format!("Pinned protocol major ({prefix}, recommended)"),
            },
            {
                "url": "https://engine.krcg.org",
                "description": "Latest major alias",
            },
        ],
        "tags": [
            {"name": "Games", "description": "Create a game, play it, read its record."},
            {"name": "Server", "description": "What the server offers."},
        ],
        "paths": {
            "/games": {"post": create()},
            "/games/{game}/claim": {"post": claim()},
            "/games/{game}/ws": {"get": socket()},
            "/games/{game}/record": {"get": record()},
            "/version": {"get": version()},
            "/catalog": {"get": catalog()},
            "/catalog/decks": {"get": catalog_decks()},
            "/catalog/taught": {"get": taught()},
            "/cards": {"get": cards()},
            "/decks/check": {"post": check_deck()},
            "/feedback/replies": {"post": feedback_replies()},
            "/health": {"get": {
                "tags": ["Server"],
                "summary": "Health",
                "operationId": "health",
                "responses": {"200": plain("`ok`.")},
            }},
        },
        "components": {
            "schemas": schemas,
            "securitySchemes": {"seat": {
                "type": "http", "scheme": "bearer",
                "description": "The seat's token, from `POST /games`.",
            }},
        },
    });
    serde_json::to_string_pretty(&doc).unwrap()
}
