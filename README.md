# zero-vtes

A rules-enforcing [VTES](https://www.vekn.net) (Vampire: The Eternal Struggle)
game engine in Rust, a web table, an HTTP/WebSocket game server, and a
self-play AI player covering 100% of non-banned VTES cards (4,194 cards across
all 51 sets).

## Play against the bot

Play solo against the AI right in your browser at
**[zero.krcg.org](https://zero.krcg.org)** using any deck from the full VTES
card pool (preconstructed decks, external deckbuilder links, or custom lists).
A fork of Succubus Club connected to the same engine is also live at
[sc-bot.krcg.org](https://sc-bot.krcg.org).

## How it works

Read **[Zero VTES: Game Engine & AI Player](docs/bot-architecture.pdf)** (7-page
PDF) for a concise walkthrough of the Rust state machine, all 41 game windows,
card mechanics slots, Smart Pass, and the neural bot.

Every official KRCG ruling is tracked in
[`data/rulings-v5.csv`](data/rulings-v5.csv) (6,299 entries, most backed by
automated tests), with unsettled judge rulings in
[`docs/rules-qa.md`](docs/rules-qa.md). The full card definitions are also
exported as JSON in [`data/defs.json`](data/defs.json).

## Using the engine

### 1. Over HTTP and WebSocket (`engine.krcg.org`)

[`engine.krcg.org`](https://engine.krcg.org) runs the rules engine and its bots
as an open server that any client or tool can connect to.

- **Wire contract**: [`docs/protocol.md`](docs/protocol.md) (JSON over HTTP and
  WebSocket, semver), backed by
  [`crates/api/schema.json`](crates/api/schema.json),
  [`crates/api/openapi.json`](crates/api/openapi.json), and
  [`crates/api/protocol.ts`](crates/api/protocol.ts).
- **TypeScript client & card renderer**: [`sdk/ts/`](sdk/ts)
  (`@krcg/zvtes-client`) and [`sdk/card/`](sdk/card) (`@krcg/vtes-card`,
  reusable 4-layer VTES card compositor and `<vtes-card>` Web Component).
- **Minimal Python client**: one page of Python in
  [`scripts/minimal_client.py`](scripts/minimal_client.py) (point it at a local
  server when testing):

```sh
uv run --script scripts/minimal_client.py http://127.0.0.1:8040
```

### 2. Running locally

Install toolchains with [mise](https://mise.jdx.dev) (`mise install`, pinned in
`mise.toml`), or use Rust stable, Node 24, and `uv` directly.

Run the test suite and checks:

```sh
mise run test                             # Rust, server, Python, sdk/card, web, and lint checks
cargo test --profile ci -q                # Rust workspace only (engine, api, env, host, text, policy)
```

Start a local server (stores game records as JSON lines in `records/`, or in
Postgres when `ZVTES_DATABASE_URL` is set; see `crates/server/src/main.rs` for
all environment variables):

```sh
ZVTES_LISTEN=127.0.0.1:8040 cargo run --release -p zvtes-server
node crates/server/tests/client.mjs http://127.0.0.1:8040   # smoke-test a full game (Node 22+)
```

To serve the neural bot locally, download the served `.zvp` weights from
`engine.krcg.org` (or fetch any archived weights hash from `GET /version` or a
game record at `https://engine.krcg.org/weights/<sha256>.zvp`) and pass it in
`ZVTES_POLICY`; without weights, the server offers scripted bots only:

```sh
curl -fLO https://engine.krcg.org/weights/latest.zvp
ZVTES_POLICY=latest.zvp ZVTES_LISTEN=127.0.0.1:8040 cargo run --release -p zvtes-server
```

To run the web table against your local server:

```sh
mise run web-serve                        # http://127.0.0.1:5173 -> http://127.0.0.1:8040
```

Replay a recorded game from the command line:

```sh
cargo run --profile ci --example replay -p zvtes-host -- data/records/<file>.json
```

### 3. Embedding the engine in Rust or training bots

- **Rust library**: `crates/engine` is a zero-dependency decision-request state
  machine (`Engine::run` pauses and returns a `DecisionRequest` with the legal
  `Choice` list; `Engine::choose(idx)` advances the game). See
  [`docs/engine.md`](docs/engine.md) for the crate internals.
- **Training**: `uv sync`, then `uv run python -m train.ppo --out runs/<name>`
  (see `.agents/skills/training/SKILL.md` and
  [`docs/bot-v2.md`](docs/bot-v2.md)).

## Layout

| Path | What |
|---|---|
| `crates/engine` | zero-dependency Rust rules engine: 41 windows, 4,194 card definitions as data |
| `crates/env` | bridge between engine and agents: observations, mechanical features, politics, scripted bots |
| `crates/api` | protocol types and schemas (serde only, no engine) |
| `crates/host` | engine behind the protocol: per-seat redaction, Smart Pass, events, replay |
| `crates/text` | optional English renderer built strictly over the protocol |
| `crates/server` | HTTP and WebSocket game server (Postgres or JSON-line files) |
| `crates/policy`, `crates/py`, `train/` | AI player: pure-Rust `.zvp` inference, PyO3 `GamePool`, MLX training |
| `web/` | first-party Svelte 5 web table (`zero.krcg.org`) |
| `sdk/ts`, `sdk/card` | TypeScript API client (`@krcg/zvtes-client`) and VTES card renderer (`@krcg/vtes-card`) |
| `data/` | exported card AST (`defs.json`), KRCG rulings ledger, reviewed window matrix, sample records |
| `deploy/` | server deployment (pyinfra) |

[`docs/index.md`](docs/index.md) maps the rest of the documentation;
[`DESIGN.md`](DESIGN.md) holds the full design record and decisions.

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md).

## License

Licensed under the [MIT License](LICENSE).

Portions of the materials are the copyrights and trademarks of Paradox Interactive AB,
and are used with permission. All rights reserved.
For more information please visit [white-wolf.com](http://www.white-wolf.com).

![Dark Pack](dark-pack.png)
