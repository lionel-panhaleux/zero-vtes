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

- **Render tabletop counter badges on minion cards for Nightmare and other counted `MinionView.markers`**: in `web/src/components/cards/Card.svelte`, surface counted minion markers (`nightmare`, `corruption`, `hostage`, `torture`, `pact`, `taint`, `burn_counters`, `seduction_counters`, etc. — currently Loupe-only) as compact tabletop badge(s) visually distinct from `.live-blood` with localized hover tooltips, keeping the layout uncluttered across tabletop sizes. **Done when**: Vitest tests cover tabletop rendering and tooltips for Nightmare and sibling counted minion markers without overlapping `.live-blood`, and `mise run web-check` + `mise run web-test` + `mise run lint-check` + `mise run stale` are green. Docs: `docs/web-ui.md`.
