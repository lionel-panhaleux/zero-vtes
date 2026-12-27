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

- **Fix web UI affordance for rescuing own vampire in torpor**: reproduce the reported state (ready vampires offered rescue of an own 0-blood vampire in torpor) in the web interaction layer, fix any targeting, staging, or affordance block that prevents or hides own-torpor rescue while honoring quiet optionality, and cover both ready-first and torpor-first interaction paths in web tests. Done when tabletop interaction tests pass for own-torpor rescue and web checks are green. Docs: docs/web-ui.md.
- **Rebalance `zvtes-web` bot playback speed and add manual Pause/Skip controls**: shift today's ~250ms Normal bot-vs-bot pace to Fast, give Normal (~750ms card / ~250ms minor ticks) and Slow (~1500ms card / ~500ms minor ticks) genuinely readable time on every opponent tick (disabling queue-backlog compression on Normal/Slow and scaling viewer-relevant holds accordingly), fix Loupe-hover and `Z`-zoom pause to hold all paced ticks rather than only viewer-relevant beats, and add a manual Pause/Resume toggle (`P` shortcut + right-rail footer button in the inactive Undo slot during pacing) alongside Skip (`Space` / button, stepping one beat when paused and fast-forwarding when playing), updating Quick Reference shortcuts and all five locale catalogs. Done when `mise run web-test` and `mise run web-check` pass with tests covering all three speed presets, manual pause/resume/step/skip, Loupe/zoom pause on bot-vs-bot ticks, and 5-locale parity. Docs: `docs/web-ui.md`.
- **Default web front-door table size to 5 players**: change the initial seat-count default from 4 to 5 when no saved preference exists in local storage while preserving explicit 4-player selection and persistence. Done when web unit tests cover default-5 and persisted-4/5 selection and web checks pass. Docs: docs/web-ui.md.
