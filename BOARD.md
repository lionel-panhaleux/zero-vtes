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

- **Cut `views: steps` event streams with a `TableView` at scene ends (gh #9)**: add an opt-in scene-end yield in `crates/engine` (off in training/fuzz/perft) and flush a `Message::Events` with its exact `TableView` in `crates/host` under `views: steps` immediately after `action_ends`, `combat_ends`, and `referendum_ends` whenever further events follow before the next decision or `over` (leaving `views: decisions` unchanged and preserving cuts in `join { after: 0 }` replays), and verify `web/` pacing and log handling against split scene-end frames. Done when host unit and sweep tests (`crates/host/tests/events.rs`) assert every `views: steps` scene-end cut carries a matching `TableView` both live and on `after: 0` replay, `mise run test`, `mise run lint-check`, `mise run web-check`, and `mise run web-test` pass. Docs: `docs/protocol.md`.
