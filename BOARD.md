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

- **Fix `zvtes-web` `discard_down` mandatory prompt and crowded opponent out-strip layout cliff-drop (`a28e6648ad6aeadc`)**: surface `DISCARD` badge and clear `"Discard down to hand size"` cue for `decision.window === 'discard_down'` and audit all remaining `Window` variants so no mandatory decision falls through to `REQUIRED` / `"Choose an option"`; compact/overlap crowded opponent out-strips (uncontrolled, torpor, incapacitated, and torpor attachments on both 2-seat and 3-seat lanes) and tighten ousted-seat strip reservation so an opponent's out-of-play strip never overflows the lane width, cliff-drops `computeBoardLayout` to `MIN_CARD_W = 46px`, or collapses a wrapped 2-row minion lane back to 1 tiny row. Done when Vitest covers `discard_down`, audited mandatory windows, and the `a28e6648ad6aeadc` #712/#723 board at `1366x768`–`1512x982` keeping readable 2-row cards, and `mise run test` and `mise run stale` pass. Docs: `docs/web-ui.md`.
- **Add `zvtes-web` i18n architecture and extract all UI and game strings**: create a typed `web/src/lib/i18n/` locale store defaulting to `navigator.languages` with `localStorage` override, compact selector UI (Front Door + table footer), interpolation/plural helpers, and `document.documentElement.lang` sync; extract every user-visible string across all `web/` Svelte components, `interaction.ts`, `log.ts`, and `decks.ts` into the canonical typed `en` catalog; forward `lang` through `Card.svelte` to `@krcg/vtes-card` `CardFace` and `cardDisplayName` (plus localized side-column card-type labels in `sdk/card` when a card has a localized text); and add Vitest completeness, `{param}` placeholder-parity, and `@krcg/zvtes-client` enum-coverage checks. Done when zero user-visible English strings remain hardcoded outside `web/src/lib/i18n/`, browser-default + `localStorage` persistence and completeness tests pass, and `mise run test` and `mise run stale` pass. Docs: `docs/web-ui.md`.
- **Add VTES-authentic `fr`, `es`, `pt-BR`, and `it` locale catalogs to `zvtes-web`**: translate 100% of the typed `web/src/lib/i18n/` catalog (UI chrome, Front Door, game terms, selections, options, prompts, and log lines) for French, Spanish, Brazilian Portuguese, and Italian, grounded in `primogen` `vtes_guide(topic="terms")` and cross-checked against KRCG `vtes.json` official `fr`/`es` card texts with no made-up terminology or English leakage, and enable the compact locale selector for `en`/`fr`/`es`/`pt-BR`/`it` (cards without KRCG translations falling back cleanly to English). Done when `tsc --noEmit` and Vitest confirm 100% key coverage, placeholder parity, and non-empty translations across all five locales, and `mise run test` and `mise run stale` pass. Docs: `docs/web-ui.md`.
