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

- **Mechanical invariant hardening and full-pool property sweep**: promote remaining convention traps in `docs/engine.md` §3 into compile/test checks — exhaustive `(Hook, Effect)` verification for riders, static `ability_gate` terms-feasibility coverage, `Effect::FirstStrike`-after-`Strike` ordering check, `place_now` vs `place_held` lint for `"Put this card on/in play"` text, and exhaustive `found_in` matching in `crates/host/src/describe.rs` — and add a full-pool property sweep covering all 2,372 `LIBRARY` and 1,820 `CRYPT` cards for copy conservation, no panics/empty requests, `legal_view` non-leakage, and host event-reducer consistency. Done when every new static/lint check and the full-pool sweep pass in `mise run test`, retired traps are removed from `docs/hazards.md` and `docs/engine.md` §3, and `python3 scripts/harness.py stale main` is clean. Docs: `docs/engine.md`, `docs/hazards.md`, `DESIGN.md`.
- **Shard remaining engine monoliths before snapshots and `defs.json`**: split `crates/engine/src/draws.rs` (separating `Interrupt` definitions/dispatch from library/crypt draw and search mechanics) and cleanly shard `actions.rs`, `combat.rs`, and `cards/mod.rs` by responsibility so `GameState` snapshot `serde` derives and `defs.json` export land on clean modules. Done when all existing fuzz goldens and perft counts pass unchanged without `GOLDEN_BLESS=1`, `mise run test` passes, and `docs/engine.md` paths match. Docs: `docs/engine.md`, `docs/roadmap.md`.
- **Replay, training, and RNG resilience**: replace single-stream `SplitMix64` in `crates/engine/src/rng.rs` with zero-dep pure-Rust keyed `ChaCha8` sub-streams (`library[seat]`, `crypt[seat]`, `effect`) and Lemire exact `below()` (retaining legacy `u64` `SplitMix64` replay for `1.x`/`2.x` records), add a 100k-deal `tests/shuffle.rs` uniformity/autocorrelation suite, add generic `Pass`-imputation (`imputed: true`) on newly added optional windows in `crates/host/src/replay.rs`, and emit per-turn Unlock-boundary `Entry::Checkpoint` snapshots (gzip/zstd+base64 JSON via an optional `snapshot` `serde` feature on `crates/engine` with `#[serde(default)]`) with Turn `T+1` resync in `replay_decisions`. Done when `tests/shuffle.rs`, cross-version `Pass`-imputation and Turn `T+1` checkpoint-resync tests, `mise run test`, and `uv run pytest -q` pass with default `crates/engine` remaining zero-dep. Docs: `docs/engine.md`, `docs/principles.md`, `docs/online-plan.md`, `docs/protocol.md`, `DESIGN.md`.
- **Protocol `3.0.0` multi-human Engine-as-a-Service, redaction audit, and Window Stops**: ship the clean `3.0.0` breaking wire contract across `crates/api`, `crates/host`, `crates/server`, and `crates/text` (128-bit hex `GameSpec.seed`; 2–5 seat `POST /games` supporting `human`, named bot tiers *Neophyte / Ancilla / Elder*, and `external_agent` with one-time per-seat `claim` codes, spectator tokens, and play-until-all-humans-ousted; redaction audit closing `PlayCtx::named`, `limbo`, `ActionView.card`, and "waiting on seat X" tells; formalized *Guidance vs. Advantage* and per-seat Window Stops / Auto-Pass preferences in `Settings`), plus lockstep update of `../succubus-club` (`sc-bot.krcg.org`) while keeping `1.x`/`2.x` record replay intact. Done when `PROTOCOL_VERSION` is `3.0.0`, `mise run test` and `scripts/check_ts.sh` pass, redaction and multi-human claim/spectator/stop contract tests pass, historical `1.x`/`2.x` records still replay, and the SC fork builds cleanly against `3.0.0`. Docs: `docs/protocol.md`, `docs/online-plan.md`, `docs/human-play.md`, `docs/platforms/sc.md`, `CHANGELOG.md`.
- **Live table sync primitives and async-play hooks (`3.x` additive)**: add seat presence events, optional per-seat action timers, multiplayer consent undo (`propose_undo`), host/timeout recovery (`replace_seat_with_bot`), and optional stateless REST/webhook hooks for async play across `crates/api`, `crates/host`, and `crates/server`. Done when additive `schema_compat.py --check` stays clean on `3.x`, boundary tests cover timers, consent undo, bot replacement, presence, and webhook delivery, and `mise run test` passes. Docs: `docs/protocol.md`, `docs/online-plan.md`, `CHANGELOG.md`.
- **Exported card AST (`defs.json` + JSON Schema)**: generate a canonical, schema-validated `defs.json` export (plus its JSON Schema) from `crates/engine`'s card and vampire definitions, checked in CI/gates so Bot v2 (`B1` compositional encoder) and external tools consume one source of truth. Done when generator `--check` passes in `mise run gates`, every library and vampire card in `LIBRARY`/`CRYPT` validates against the schema, and `mise run test` passes. Docs: `docs/engine.md`, `docs/operations.md`, `docs/bot-v2.md`.
- **Single-game Python and Rust SDK (`Game` wrapper + scenario builder)**: expose an ergonomic single-game `Game` wrapper with `.clone()`, `.step()`, and a YAML/dict scenario builder in Rust and `zvtes-py` alongside `GamePool` for testing, scripting, and search prototyping. Done when Rust and Python boundary tests cover stepping, cloning determinism, and scenario construction, and `mise run test` and `uv run pytest -q` pass. Docs: `docs/engine.md`, `docs/index.md`.
- **Reference TypeScript client (`sdk/ts/` `@krcg/zvtes-client`)**: create the monorepo `sdk/ts/` package re-exporting `crates/api/protocol.ts` with typed HTTP/WS session, claim, reconnect, and command helpers, wired into `mise.toml` and CI as the shared foundation for Stage 2A `web/` and external platforms. Done when `tsc --strict` and integration tests against a local `zvtes-server` pass in `mise run test` / CI. Docs: `docs/protocol.md`, `docs/operations.md`, `docs/index.md`.
- **`zvtes` MCP server**: implement an MCP server over the Engine-as-a-Service / SDK surface so LLM agents can create/join tables, inspect redacted `TableView` state and legal options, submit decisions, and query card/rules metadata. Done when end-to-end MCP tool tests play a full game against a local server/engine without leaking hidden zones and `mise run test` passes. Docs: `docs/protocol.md`, `docs/index.md`.
