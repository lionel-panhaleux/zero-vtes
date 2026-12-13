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

- **Gate `Confusion [DEM]` on `StealthNeeded` and enforce stealth/intercept need across all card definitions** (feedback `4ca3d88b1987b846` decision 357): add `Requirement::StealthNeeded` to `CONFUSION` mode 1 (`TOM 19951109`, `advanced rules §1.6.5, §3.2.1`), complete the sibling audit over all library and crypt stealth/intercept additions and lock it down with a `slots.rs` invariant (converse of `no_reduction_waits_for_a_need`, with explicit allowlist for printed `"even if … not yet needed"`, standing effects, random stealth, and forced block attempts), update `Confusion` tests in `twda_round7.rs`, and regenerate `data/defs.json`. **Done when** `Confusion [DEM]` is not offered without a block attempt needing stealth, the new `slots.rs` invariant passes over all 4,192 definitions, and `mise run test`, `mise run lint-check`, and `mise run stale` pass. Docs: `docs/engine.md`.
