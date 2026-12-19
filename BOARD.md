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

- **Stage single-option inferior hand plays when the actor has the card's superior discipline (`Telepathic Misdirection` `[aus]` misfire + sibling multi-mode cards)**: in `web/src/lib/game/interaction.ts` (`finalizeNarrow`, `clickHandCard`, `computeInteraction`, `getHoverActionHint`) and `web/src/lib/game/session.svelte.ts`, when a hand click narrows to a single `play` option using an inferior discipline on a card that has a printed superior mode of that discipline and the actor holds it at superior, stage the anchored inferior mode pill (like `hand_strike`) instead of 1-click auto-submitting so players see only the inferior mode is legal in the current window (e.g. *Telepathic Misdirection* / *My Enemy's Enemy* / *Eagle's Sight* in `action_block`, *Swallowed by the Night*, *Govern the Unaligned*), while keeping inferior-only actors, superior plays, and single-mode cards 1-click. Done when `web/tests/` cover staging vs. 1-click auto-submit across *Telepathic Misdirection* and sibling multi-mode discipline cards, and `mise run web-check` and `mise run web-test` pass. Docs: `docs/web-ui.md`.
