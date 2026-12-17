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

- **Zero VTES interface tour and contextual VTES rules guide (`web/`)**: add two independent, cleanly toggleable/resettable client-side tutorials under a compact `?` menu on the Front Door and right-rail footer (persisted in `localStorage`, zero chrome when off, with a quiet dismissible first-visit prompt offering Interface tour on and VTES rules guide opt-in): (1) a once-only spotlight **Interface tour** pausing pacing while active and explaining Front Door setup plus tabletop seating, pool/zone badges/Edge, lanes, Hand dock & rim colors, Loupe/hover hint/`Z` zoom, Log/Stage, and `Pass`/`Undo`/`Smart pass`, and (2) an opt-in once-per-concept **VTES rules guide** driven purely by live `TableView`/`Decision`/`Event` state (general VTES phases, Predator/Prey/VP, transfers, bleed, stealth/intercept/block, combat, torpor, politics — strictly honoring Quiet Optionality and Guidance vs. Advantage with zero move advice or trigger nudges) plus a `?` Quick Reference drawer and optional 1-click V5 Precon beginner table preset, localized across all five `web/` locales. Done when unit tests cover trigger-once/toggle/reset/all-5-locale i18n parity, `mise run web-check` and `mise run web-test` pass, and desktop `1366x768` layout stays unclipped. Docs: `docs/web-ui.md`.
- **Adjustable bot playback speed in `zvtes-web`**: add a compact, persisted (`localStorage`) playback speed control (e.g. Fast / Normal / Slow multiplier) scaling opponent pacing delays and ensuring a brief readable beat on 0-decision blocks/combats involving the human seat, localized across all five locales. Done when unit tests cover speed scaling, persistence, and 5-locale parity, and `mise run web-check` and `mise run web-test` pass. Docs: `docs/web-ui.md`.
