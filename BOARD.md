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

- **`zvtes-web` brand icon, SEO, social card, and AI discovery**: replace the inline diamond favicon in `web/index.html` with a Zero VTES icon set (`favicon.svg`, `favicon.ico`, `apple-touch-icon.png`, `icon-192.png`, `icon-512.png`, `site.webmanifest`), add a `1200x630` `og-image.png`, canonical URL, meta description, theme-color, Open Graph / Twitter Card tags, JSON-LD `WebApplication` metadata, `robots.txt`, `sitemap.xml`, and `llms.txt` in `web/public/` aligned with the V5 Print Charcoal aesthetic and Dark Pack attribution; **Done when** automated checks verify every referenced asset and metadata file in `web/dist/` (including image dimensions and valid JSON/manifest) and `mise run web-test`, `mise run web-check`, and `mise run web-build` pass. Docs: `docs/web-ui.md`.
