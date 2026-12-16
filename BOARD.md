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

- **Enforce `Limit::PerPhaseEach` on non-`is_phase()` windows (`Firebrand` / `ee0f42fdde2650fa`)**: `plays/abilities.rs` checks and records `phase_uses` only when `window.is_phase()`, leaving `Limit::PerPhaseEach` on `Window::AnyImpulse` (`Firebrand`, `Torvus Bloodbeard`) completely unguarded; audit all `Limit::PerPhaseEach` / `Limit::PerPhaseEachTarget` and phase-gated `Window::AnyImpulse` (`OwnMinionPhase` / `OthersMinionPhase` / `InMasterPhase`) abilities in `crates/engine/src/cards/`, verify `phase_uses` clears across every phase transition, add a lint guard in `tests/lint.rs`, and add regression tests. Done when `Firebrand` and every audited sibling are limited once per phase, the lint check enforces non-silent per-phase limits, and `mise run test` + `mise run lint-check` pass. Docs: none.
