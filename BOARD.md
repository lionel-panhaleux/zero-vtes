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

- **Auto-refresh and manual refresh button for saved deckbuilder links in `zvtes-web`**: pass `cache: 'no-store'` in `fetchDeckFromLink`, silently auto-refresh the selected saved deckbuilder link on lobby mount, link selection, and window focus (deduping in-flight fetches and preserving the cached list on transient error) so `DeckListPreview`, deck name, and card counts reflect VDB/Amaranth/VTES Decks edits before clicking Start Table, and add a compact per-link Refresh button beside `×` (with localized labels across all five `web/src/lib/i18n/locales/*.ts` catalogs) that pulls and re-validates the latest list on demand. Done when `web/tests/` covers `cache: 'no-store'`, lobby auto-refresh deduplication/error fallback, and manual refresh state updates, and `mise run test` + `mise run lint-check` pass. Docs: `docs/web-ui.md`.
