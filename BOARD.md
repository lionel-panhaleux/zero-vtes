# Board

A list designed to shrink. **The goal is zero.** Completion is deletion — there
is no closed state, no archive; git history is the record and `git blame` knows
a line's age.

**Order is priority.** Ranking rules, applied top to bottom when two unrelated
lines compete:

1. player-reported defects and wrong card or rule behavior
2. engine, replay, and protocol correctness
3. blocking work, Stage 1 architecture, and useful refactorings
4. bot strength and evaluation
5. polish and new platform or developer capability

**Hard limit: 15 lines.** Adding a sixteenth forces a drop or a promotion to
the docs. **No waiting state**: work that waits on a date, recurs, or waits on
an outside trigger sits in [WATCH.md](WATCH.md), and returns through `/intake`
when its trigger fires.

**Every line must be completable** — if "done" cannot be stated, it is a
subject: promote it to a [docs](docs/index.md) page and delete the line.
Context lives in the docs; asks live here. Bulky context for an in-flight line
goes in `board/<slug>.md`, deleted with the line.

Board changes ride the commit that earns them.

- **Shard `crates/engine` monoliths (`cards/defs/`, `cards/vampires/`, `plays/`)**: split `cards/defs.rs` by primary `CardType` (`library.rs` `types[0]`, A–M/N–Z sub-shards above 250 cards), `cards/vampires.rs` into ~5 alphabetical shards, and `plays.rs` into ~5–6 responsibility submodules while preserving `DEFS`/`VAMPIRES` exports, updating `scripts/rulings_v5.py` and `crates/engine/tests/lint.rs` to walk the shard directories and lint shard placement. Done when `mise run test`, `mise run fuzz-quick`, and `mise run stale` pass with zero behavior change. Docs: `docs/engine.md`, `docs/principles.md`, `DESIGN.md`.
- **Engine KISS and rulings consistency audit**: mechanically inventory every `Effect`, `Requirement`, `Window`, `Interrupt`, and `Seat`/`Minion` field with `<= 2` card tenants alongside unconfirmed readings in `docs/rules-digest.md` §24.1; compress redundant primitives and stray booleans into `Seat::timed`/`Minion::timed` where clean, and bring suspect special cases violating `D1`–`D34` to the owner for judge review (with blast-radius audits before changing any settled reading). Done when the `<= 2`-tenant inventory is reconciled, agreed compressions and rulings land, and `mise run test`, `mise run fuzz`, and `mise run stale` pass. Docs: `docs/engine.md`, `docs/rules-qa.md`, `docs/rules-digest.md`, `docs/hazards.md`.
- **Replay, training, and RNG resilience**: replace single-stream `SplitMix64` in `crates/engine/src/rng.rs` with zero-dep pure-Rust keyed `ChaCha8` sub-streams (`library[seat]`, `crypt[seat]`, `effect`) and Lemire exact `below()` (retaining legacy `u64` `SplitMix64` replay for `1.x`/`2.x` records), add a 100k-deal `tests/shuffle.rs` uniformity/autocorrelation suite, add generic `Pass`-imputation (`imputed: true`) on newly added optional windows in `crates/host/src/replay.rs`, and emit per-turn Unlock-boundary `Entry::Checkpoint` snapshots (gzip/zstd+base64 JSON via an optional `snapshot` `serde` feature on `crates/engine` with `#[serde(default)]`) with Turn `T+1` resync in `replay_decisions`. Done when `tests/shuffle.rs`, cross-version `Pass`-imputation and Turn `T+1` checkpoint-resync tests, `mise run test`, and `uv run pytest -q` pass with default `crates/engine` remaining zero-dep. Docs: `docs/engine.md`, `docs/principles.md`, `docs/online-plan.md`, `docs/protocol.md`, `DESIGN.md`.
- **Protocol `3.0.0` multi-human Engine-as-a-Service, redaction audit, and Window Stops**: ship the clean `3.0.0` breaking wire contract across `crates/api`, `crates/host`, `crates/server`, and `crates/text` (128-bit hex `GameSpec.seed`; 2–5 seat `POST /games` supporting `human`, named bot tiers *Neophyte / Ancilla / Elder*, and `external_agent` with one-time per-seat `claim` codes, spectator tokens, and play-until-all-humans-ousted; redaction audit closing `PlayCtx::named`, `limbo`, `ActionView.card`, and "waiting on seat X" tells; formalized *Guidance vs. Advantage* and per-seat Window Stops / Auto-Pass preferences in `Settings`), plus lockstep update of `../succubus-club` (`sc-bot.krcg.org`) while keeping `1.x`/`2.x` record replay intact. Done when `PROTOCOL_VERSION` is `3.0.0`, `mise run test` and `scripts/check_ts.sh` pass, redaction and multi-human claim/spectator/stop contract tests pass, historical `1.x`/`2.x` records still replay, and the SC fork builds cleanly against `3.0.0`. Docs: `docs/protocol.md`, `docs/online-plan.md`, `docs/human-play.md`, `docs/platforms/sc.md`, `CHANGELOG.md`.
- **Live table sync primitives and async-play hooks (`3.x` additive)**: add seat presence events, optional per-seat action timers, multiplayer consent undo (`propose_undo`), host/timeout recovery (`replace_seat_with_bot`), and optional stateless REST/webhook hooks for async play across `crates/api`, `crates/host`, and `crates/server`. Done when additive `schema_compat.py --check` stays clean on `3.x`, boundary tests cover timers, consent undo, bot replacement, presence, and webhook delivery, and `mise run test` passes. Docs: `docs/protocol.md`, `docs/online-plan.md`, `CHANGELOG.md`.
- **Exported card AST (`defs.json` + JSON Schema)**: generate a canonical, schema-validated `defs.json` export (plus its JSON Schema) from `crates/engine`'s card and vampire definitions, checked in CI/gates so Bot v2 (`B1` compositional encoder) and external tools consume one source of truth. Done when generator `--check` passes in `mise run gates`, every library and vampire card in `LIBRARY`/`CRYPT` validates against the schema, and `mise run test` passes. Docs: `docs/engine.md`, `docs/operations.md`, `docs/bot-v2.md`.
- **Single-game Python and Rust SDK (`Game` wrapper + scenario builder)**: expose an ergonomic single-game `Game` wrapper with `.clone()`, `.step()`, and a YAML/dict scenario builder in Rust and `zvtes-py` alongside `GamePool` for testing, scripting, and search prototyping. Done when Rust and Python boundary tests cover stepping, cloning determinism, and scenario construction, and `mise run test` and `uv run pytest -q` pass. Docs: `docs/engine.md`, `docs/index.md`.
- **Reference TypeScript client (`sdk/ts/` `@krcg/zvtes-client`)**: create the monorepo `sdk/ts/` package re-exporting `crates/api/protocol.ts` with typed HTTP/WS session, claim, reconnect, and command helpers, wired into `mise.toml` and CI as the shared foundation for Stage 2A `web/` and external platforms. Done when `tsc --strict` and integration tests against a local `zvtes-server` pass in `mise run test` / CI. Docs: `docs/protocol.md`, `docs/operations.md`, `docs/index.md`.
- **`zvtes` MCP server**: implement an MCP server over the Engine-as-a-Service / SDK surface so LLM agents can create/join tables, inspect redacted `TableView` state and legal options, submit decisions, and query card/rules metadata. Done when end-to-end MCP tool tests play a full game against a local server/engine without leaking hidden zones and `mise run test` passes. Docs: `docs/protocol.md`, `docs/index.md`.
