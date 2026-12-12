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

- **Fix `Camarilla's Iron Fist` recipient pool and audit allocation political actions (`a7ba8e4f85fbee8a` dec 304)**: Switch `IRON_FIST_REFERENDUM` in `crates/engine/src/cards/defs/political_action.rs` from `Among::OthersNotChosen` to `Among::AnyNotChosen` (removing the dead `OthersNotChosen` variant and regenerating `data/defs.json`) so the caller can choose any Methuselah to gain 1 pool and allocate burn points to themselves when not chosen (ANK 20241106), update the misread tests in `crates/engine/tests/{politics,rulings}.rs`, and audit all sibling `Term::Allocate` / `Term::ChooseSeat` political actions against card text and KRCG rulings; Done when 3-player and 4-player tests verify `Camarilla's Iron Fist` and audited siblings and `mise run test`, `mise run defs-check`, and `mise run fuzz-quick` are clean. Docs: none.
- **Fix `zvtes-web` torpor attachments, center-board wording pass, and `torpor_block` clarity (`ab672470f2f8758f` dec 593, `e628d51ee75936ee` dec 502)**: Render attached cards (`m.cards`) on torpor and incapacitated minions in `SeatArea.svelte` (both opponent and self, plus Loupe/attachment inspection) so cards like `Fame` on a torpid vampire are visible on the board; audit and tighten center-board and Stage prompt wording across `formatDecisionPrompt`, `formatPendingMandatoryResolvers`, `getMandatoryPromptCue`, `formatTermsPrompt`, `formatPurposePrompt`, and `nonCardAction` in `web/src/lib/game/interaction.ts` and `Tabletop.svelte` so mandatory resolvers and effects accurately name card, host, and effect (e.g. `Fame on Inyanga (-1 pool)`); and present `torpor_block` (plus any audited binary optional windows falling back to generic `Pass`) with an explicit prompt and paired `Diablerize <victim>` / `Leave in torpor` choices; Done when Vitest tests cover torpor attachments, audited prompt wordings, and `torpor_block`, and `mise run test` is clean. Docs: none.
- **Publish open-source VTES card compositor assets and `llms.txt` on `../krcg-static`**: commit the 65 transparent-window WebP frames, 4 blank V5 cost/special icons, SIL OFL card fonts (`Philosopher`/`Poppins`/`Cabin`), and `frame/manifest.json` under `static/frame/` and `static/web/fonts/`; generate `build/art/<slug>.webp` (matching `/card/` slugs and symlinks) at `krcg-static build` time from `static/card/*.jpg` via Pillow with an optional `art_fixups.json`; add `static/llms.txt` for bots/LLMs and link the asset collection from `static/index.html` (spec in `board/vtes-card.md`). Done when `just test` and `uv run krcg-static build` produce verified `build/{frame,art,web/fonts,llms.txt}` outputs and deploy cleanly to `static.krcg.org`. Docs: `../krcg-static/{README.md,AGENTS.md,static/index.html,static/llms.txt}`, `docs/web-ui.md`.
- **Extract reusable `@krcg/vtes-card` package (`sdk/card/`), migrate `zvtes-web`, and publish human guide on `../krcg-static`**: split pure printed-card rendering (`assets`, `cardText`, `svgCache`, `catalog`, `SvgIcon`, `CardFace` with configurable asset URLs defaulting to `https://static.krcg.org`, optional live `capacity`/`disciplines` overrides, configurable footer, and overlay slot) out of `web/` into monorepo `sdk/card/` exporting `@krcg/vtes-card/core` (headless TS), `@krcg/vtes-card/svelte` (native Svelte 5 for `zvtes-web`), and `@krcg/vtes-card` (`<vtes-card>` Web Component + `vtes-card.css` font loader); refactor `web/src/components/cards/Card.svelte` into a thin game-state wrapper over it, remove committed `web/public/{frames,icons,cards}/` and `scripts/gen_web_assets.py` (keeping `VITE_*` overrides), and publish `static/web/vtes-card.{js,css}` plus a human-oriented usage and live demo page (`static/cards.html`, linked from `index.html`) on `../krcg-static` (spec in `board/vtes-card.md`). Done when `mise run test`, `mise run lint-check`, and `sdk/card` unit + custom-element tests pass, `?fixture=card-gallery` renders cleanly against `static.krcg.org`, and `https://static.krcg.org/cards.html` demos live `<vtes-card>` embeds. Docs: `docs/web-ui.md`, `docs/roadmap.md`, `docs/operations.md`, `../krcg-static/static/{index.html,cards.html,llms.txt}`.
