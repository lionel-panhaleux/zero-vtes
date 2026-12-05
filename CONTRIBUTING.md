# Contributing

`zero-vtes` is built with AI coding agents working to the rules in
[`AGENTS.md`](AGENTS.md), [`docs/principles.md`](docs/principles.md), and the
skills under `.agents/skills/`. Those pages are the contributor's guide for
people and agents alike; this page is the quick way in.

## Where the work is

- **The board**, [`BOARD.md`](BOARD.md): one line per ask, with its
  done-condition and doc-impact pages, in priority order.
  [`docs/roadmap.md`](docs/roadmap.md) holds the staged roadmap and settled
  decisions; [`WATCH.md`](WATCH.md) holds dated, recurring, and externally
  gated items.
- **Found something?** A bug, a wrong ruling, a stale page: open an issue
  saying what you saw (a game record helps: `GET /games/{id}/record` with your
  seat's token once the game ends). It enters [`BOARD.md`](BOARD.md) via
  `/intake` or is fixed in the change at hand.

## Before you change anything

- [`docs/principles.md`](docs/principles.md) and [`DESIGN.md`](DESIGN.md):
  human-chosen paradigms and settled architecture.
- Engine work: [`docs/engine.md`](docs/engine.md) §2–5 (dispatch, what is
  enforced, adding a card, the comment policy) and
  [`docs/hazards.md`](docs/hazards.md).
- Cards and rules: [`docs/rules-digest.md`](docs/rules-digest.md) (default
  readings D1–D34 and mechanism reference) and
  [`docs/rules-qa.md`](docs/rules-qa.md) (unsettled owner rulings and engine
  modeling calls; cite as `rules-qa N.M`, never renumber); the `add-cards`
  skill is the procedure for newly released sets.
- Clients and the server: [`docs/protocol.md`](docs/protocol.md); §14 defines
  minor and major versions.

## A change

One change completes one board line whole: the code and its tests, every page
the line names updated, and the board line deleted (`/ship`):

- Card-printed data lives in `crates/engine/src/cards/defs/` and
  `cards/vampires/`, never in engine code; conditions are read live; legal
  no-ops stay offered.
- Generated files are generated, never edited by hand: `crypt.rs`,
  `library.rs`, `twda.rs` (`scripts/gen_*.py`); `crates/api/schema.json` and
  `openapi.json` (`cargo run -p zvtes-api --features schema --example schema
  [openapi] > <file>`; `openapi.json` embeds `docs/protocol.md`); `protocol.ts`
  (`scripts/gen_ts.py`).
- Tests go through the engine's, host's, and server's interfaces, each tracing
  to a ruling, `rules-qa` item, protocol clause, or docs claim; no mocks.
- Comments follow `docs/engine.md` §5, and parked-work markers are forbidden
  (`crates/engine/tests/lint.rs` and `.agents/hooks/todo-lint.py`).

## Checks

Run via [`mise.toml`](mise.toml) (`mise run test`, `mise run lint-check`,
`mise run stale`) or directly (`docs/operations.md`):

```sh
mise run test
python3 scripts/harness.py stale main
```

Fuzz goldens (`crates/engine/tests/golden/`) replay random games: a change that
moves them states why, seed by seed, and re-blesses with
`GOLDEN_BLESS=1 cargo test --profile ci --test fuzz --test perft`.

## Pull requests

Against `main`, one board line (or one issue) each, checks green. A
fresh-context `reviewer` checks the diff against the line and `docs/`; every
finding is addressed and recorded in `Friction:` commit trailers. The owner
merges.

Contributions are under the [MIT License](LICENSE).
