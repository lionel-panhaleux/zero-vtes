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

- **`zvtes-web` Loupe readability, single Pass/Skip CTA, and discard clarity**: scale the right-rail Loupe responsively above the `244px` `1366x768` floor on larger desktops (up to `~300–320px`) plus click-Loupe on-demand inspect zoom (`~400px`, no hover popups over the board), remove the redundant `HandDock` crimson `.hud-pace` and pacing-card `.pace-icon-btn` micro-buttons so all passing/skipping flows through the single strengthened right-rail `Pass / End Turn / Skip ▶▶ [Space]` CTA (keeping hover-to-pause on the held card and Loupe), and surface an optional `discard_phase` Stage prompt with `End Turn` Pass label while keeping 1-click discard. Done when `mise run web-check`, `mise run web-test`, `mise run web-build`, and unit tests covering responsive rail width, Loupe zoom toggle, single Pass/Skip CTA behavior, and optional-discard prompt/`End Turn` labeling pass, and `?fixture=` checks clean at `1366x768` and `1920x1080`. Docs: `docs/web-ui.md`.
