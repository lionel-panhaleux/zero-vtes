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

- **Quantify and fix target-polarity blindness on targeted masters and combat prevention**: audit wrong-polarity targeting across served-p23 self-play and the human-winner corpus (hostile curses/burns placed on own minions, beneficial skill cards/buffs/prevention played on opponents, e.g. Fame, Discipline skill cards, Martyr's Resilience), add target-polarity features to the observation/mechanic encoding for p24 without per-card masks, and verify on an M6 bench ablation. Done when the diagnostic counts, feature implementation with backward-compatible loading, and M6 ablation verdict land with all tests green. Docs: docs/bot-v2.md
- **Diagnose strictly-dominated and self-contradictory served-p23 plays**: measure rates across served-p23 self-play and the human-winner corpus for same-cost inferior vs. superior discipline plays, voting both for and against the same referendum, bleed reduction before blocking the same action, out-of-turn Andre LeRoux on Enkil Cog, and same-turn double-rescue of zero-blood Pulled Fangs vampires, and record concrete p24 verdicts (obs/BC/strictly-dominated chores) in docs/bot-v2.md. Done when measured rates and p24 verdicts are documented in docs/bot-v2.md and any actionable follow-up enters intake. Docs: docs/bot-v2.md

