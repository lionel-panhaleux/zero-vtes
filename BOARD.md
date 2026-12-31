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

- **Restrict "resulting combat" effects to the initial combat, not follow-up combats (`Psyche!` etc.)**: Mark follow-up combats (queued by Psyche!, Blissful Agony, Illusions of the Kindred, Coordinate Attacks, and other replacement/queued combats) as distinct from the initial combat caused by action success or a block so Michael diCarlo cannot set range again in a Psyche! combat (LSJ 20050129), and audit all sibling cards reading action-success or block-origin combat requirements (including Erick "Shophet125" Franco, Backstab, and equipment/vampire/power abilities) without breaking legitimate after-resolution block checks. Done when Michael diCarlo, Erick Franco, Backstab, and all audited siblings have regression tests covering follow-up combats and `mise run test` plus `mise run lint-check` are clean. Docs: docs/engine.md.
- **Show the player's own turns taken on the end-of-game screen**: Expose each seat's already-tracked turns taken additively on the protocol view (3.x semver) and display the player's own turns taken on the game-over dialog across all five locales instead of only total table turns. Done when the additive schema/compat checks pass, the game-over overlay renders the player's turns taken in all five locales with tests, and `mise run test` plus `mise run lint-check` are clean. Docs: docs/protocol.md.
