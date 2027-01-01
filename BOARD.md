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

- **Expose `directed_seats` on `ActionView` and `ActionRef` (Elysium feedback)**: Add `directed_seats` (always serialized as a list of seats in deterministic order, `[]` for undirected actions, defaulting to empty on deserialize) to both `ActionView` and `ActionRef`, backed by the engine's live directed-seat calculation (snapshotted on engine action notes so event refs stay accurate even if targets later leave play, updated via `ActionState` whenever an action is redirected, and audited against hidden-card leaks such as deferred cards or face-down uncontrolled targets); bump the protocol minor version to `3.22.0` and keep client/text fixtures in sync. Done when schemas and TypeScript bindings are regenerated, `schema_compat.py --check`, `mise run test`, `mise run lint-check`, and web typechecks/tests pass, and host boundary tests verify undirected, single-directed, multi-seat directed, and redirected actions (including event-to-view reducer sync). Docs: `docs/protocol.md`, `CHANGELOG.md`.

