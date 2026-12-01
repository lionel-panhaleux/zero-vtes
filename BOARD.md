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

- **Seat presence events (`3.1.0` additive)**: emit disconnect/reconnect seat presence notifications across `crates/api`, `crates/host`, and `crates/server` (timers, consent undo, bot replacement, and async webhooks deferred to `docs/roadmap.md`). Done when additive `schema_compat.py --check` stays clean on `3.1.0`, boundary tests cover seat connect/disconnect/reconnect delivery without leaking hidden state, and `mise run test` passes. Docs: `docs/protocol.md`, `docs/online-plan.md`, `CHANGELOG.md`.
- **Exported card AST (`defs.json` + JSON Schema)**: generate a canonical, schema-validated `defs.json` export (plus its JSON Schema) from `crates/engine`'s card and vampire definitions, checked in CI/gates so Bot v2 (`B1` compositional encoder) and external tools consume one source of truth. Done when generator `--check` passes in `mise run gates`, every library and vampire card in `LIBRARY`/`CRYPT` validates against the schema, and `mise run test` passes. Docs: `docs/engine.md`, `docs/operations.md`, `docs/bot-v2.md`.
- **Reference TypeScript client (`sdk/ts/` `@krcg/zvtes-client`)**: create the monorepo `sdk/ts/` package re-exporting `crates/api/protocol.ts` with typed HTTP/WS session, claim, reconnect, and command helpers, wired into `mise.toml` and CI as the shared foundation for Stage 2A `web/` and external platforms. Done when `tsc --strict` and integration tests against a local `zvtes-server` pass in `mise run test` / CI. Docs: `docs/protocol.md`, `docs/operations.md`, `docs/index.md`.
- **Bounded Succubus Club upstream re-cut & PR**: re-cut cleanly onto SC `origin/dev` (`docs/platforms/sc.md`), extract `CardGO.vue` chips into `<EngineCardChips/>`, replace inline `GameType.Engine` checks with `useEngineMode()` / `useUIFeatures`, and prepare the upstream PR to Thomas (owner approves before opening the PR). Done when `../succubus-club` checks (`vue-tsc`, `eslint`, `prettier`) pass on the clean re-cut and the PR draft is ready for owner sign-off. Docs: `docs/platforms/sc.md`.
