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

- **Action-announcement lock ordering and `action_blocked` event (`3.14.0`)**: Emit `action_starts` before the acting minion's `locked` (and other announcement-time mutations in `declare_action`), and add an additive `EventKind::ActionBlocked { seat, acting, action, blocker, joint_blocker? }` emitted when a block succeeds (after `younger_blocker_toll_fails`, including `Fury` and `Coterie Tactics` joint blocks) before the blocker's `locked` and `combat_begins`; render its English `text` in `crates/text`, regenerate `crates/api` (`3.14.0`, `schema.json`, `openapi.json`, `protocol.ts`) and `sdk/ts`, and handle `action_blocked` in `web/` (`log.ts`, `interaction.ts`, all five `i18n/locales/*.ts`, `web/tests/`). Done when `crates/host/tests/events.rs` asserts `action_starts` precedes actor `locked` and `action_blocked` precedes blocker `locked` and `combat_begins` across normal, joint, Fury, and failed-toll blocks, `python3 scripts/schema_compat.py --check`, `mise run test`, and `mise run lint-check` pass. Docs: `docs/protocol.md`, `CHANGELOG.md`, `docs/web-ui.md`.
