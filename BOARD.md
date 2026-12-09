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

- **Smart-pass marking a torpid Red List minion**: classify `Choice::ChooseMinion` for a Red List minion in torpor during `WindowLabel::MasterPhase` as `OptionRelevance::Noise` in `crates/engine/src/relevance.rs` so `PromptMode::Smart` passes it automatically (a torpid minion cannot be rushed) while `PromptMode::All` and ready Red List minions still prompt; **Done when** engine/host smart-pass tests cover ready vs. torpid Red List marking under `Smart` and `All`, and `mise run test`, `mise run lint-check`, and `mise run stale` pass. Docs: `docs/engine.md`.
- **`zvtes-web` + host playtest UX fixes (`a18a026a`, `4167394b`)**: attach the source card and strength bonus to `Choice::GainStrength` in `crates/host/src/describe.rs` and surface it on the action card / Stage panel with an explicit hint (not an unhinted vampire click); remove the `PREY`/`PRED` pills from `web/src/components/tabletop/SeatArea.svelte` and keep `.pool-pill` always visible on narrow seat strips; surface copy counts on deduplicated `find_card` options (e.g. `Reorder` with duplicate copies in top-3) so `SearchOverlay` expands duplicates into individual cards when fewer than 6 cards are revealed (and shows a count badge otherwise) and hides its filter input when fewer than 6 cards are revealed; **Done when** host and Vitest tests cover all three fixes and `mise run test`, `mise run lint-check`, and `mise run stale` pass. Docs: `docs/protocol.md`, `docs/web-ui.md`.
- **`zvtes-web` brand icon, SEO, social card, and AI discovery**: replace the inline diamond favicon in `web/index.html` with a Zero VTES icon set (`favicon.svg`, `favicon.ico`, `apple-touch-icon.png`, `icon-192.png`, `icon-512.png`, `site.webmanifest`), add a `1200x630` `og-image.png`, canonical URL, meta description, theme-color, Open Graph / Twitter Card tags, JSON-LD `WebApplication` metadata, `robots.txt`, `sitemap.xml`, and `llms.txt` in `web/public/` aligned with the V5 Print Charcoal aesthetic and Dark Pack attribution; **Done when** automated checks verify every referenced asset and metadata file in `web/dist/` (including image dimensions and valid JSON/manifest) and `mise run web-test`, `mise run web-check`, and `mise run web-build` pass. Docs: `docs/web-ui.md`.
