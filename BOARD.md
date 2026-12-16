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

- **Make `Doyle Fincher`'s discard-phase rider orderable in `DiscardPhase`**: `discard_phase_vampire_riders` fires `Doyle Fincher` on `Choice::Pass` (with phase-end riders `Roy` and `Afifa, The Herald`) instead of offering it as an orderable mandatory choice in `discard_request`. Done when `Doyle Fincher` can be resolved before discarding/other discard-phase effects while `Roy`/`Afifa` stay at phase end, tested, and `mise run test` + `mise run lint-check` pass. Docs: none.
- **Show a compact action hint under the Loupe when hovering a glowing card in `zvtes-web`**: hovering a usable/candidate board card (minion, attachment, permanent, incapacitated imbued) or hand card focuses the Loupe without telling the player what clicking it will do right now — especially risky when 1-click `finalizeNarrow` auto-submits immediately — while keeping optional triggers quiet in Stage so players can still miss effects they don't inspect. Done when a pure helper in `web/src/lib/game/interaction.ts` computes the concise hover action hint for hovered usable/candidate board copies and hand cards (never log/ash hovers), `RightColumn.svelte` renders it as a compact 1-line strip below the Loupe across all five `web/src/lib/i18n/locales/*.ts` catalogs, `web/tests/` covers single-submit and multi-mode hover hints (board abilities, hand plays/discards, targets), and `mise run test` + `mise run lint-check` pass. Docs: `docs/web-ui.md`.
