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

- **Disallow `Enkil Cog` (and sibling bleed-success plays) on a 0-bleed**: switch `ENKIL_COG` in `crates/engine/src/cards/defs/action_modifier_am.rs` from `Requirement::ActionSuccessful` to `Requirement::BleedSuccessful` and audit all other card and vampire definitions pairing `ActionSuccessful` (or similar requirements/hooks) with bleed checks so a bleed reduced to 0 is never treated as a successful bleed; **Done when** an engine test covers `Enkil Cog` (and any audited siblings) on a 0-bleed vs. >=1 bleed and `mise run test`, `mise run lint-check`, and `mise run stale` pass. Docs: none (existing rule and primitive).
- **Smart-pass wake for cross-table block reactions (`Eagle's Sight`)**: update `wake_action_eligible` in `crates/engine/src/relevance.rs` so waking a locked vampire remains `Relevant` in `PromptMode::Smart` on actions directed at another seat when that vampire (once woken) can play a cross-table block reaction or ability (such as `Eagle's Sight`); **Done when** engine/host smart-pass tests cover waking with `Eyes of Argus` with and without `Eagle's Sight` in hand and `mise run test`, `mise run lint-check`, and `mise run stale` pass. Docs: `docs/engine.md`.
- **`zvtes-web` opponent hold on own impulse & locked attachment visibility (`f42f1709`)**: in `web/src/lib/game/session.svelte.ts`, skip the opponent-play hold/delay bar when the next impulse already belongs to the player (only hold when the game would otherwise fast-forward past the play without pausing on the player); in `web/src/components/cards/MinionStack.svelte`, make `.att-card-layer.att-locked` unmistakably locked (instead of a subtle `7px` horizontal nudge) so locked retainers/equipment like `Feral Hound` read as locked at a glance; **Done when** Vitest tests cover both behaviors and `mise run web-test`, `mise run web-check`, `mise run web-build`, and `mise run stale` pass. Docs: `docs/web-ui.md`.
