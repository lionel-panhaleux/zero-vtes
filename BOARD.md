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

- **Show newest attachments in the visible minion shingle**: Flip minion attachment overflow in `zvtes-web` (both ready stacks and out-of-play torpor strips) so the most recently attached cards occupy the visible shingle slots and the oldest cards collapse into the `+N` overflow badge, preventing newly equipped weapons or retainers on a crowded minion from immediately disappearing behind older passive attachments like *Villein*. Done when attaching a 4th+ card to a minion keeps the newly attached card visible on the stack with older ones in `+N`, covered by web unit tests and `mise run test` / `mise run lint-check`. Docs: docs/web-ui.md. Feedback: b-0701280e674406e5:898.

