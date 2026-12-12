# Reusable VTES Card Compositor (`krcg-static` + `@krcg/vtes-card`)

Ephemeral implementation spec for the two `BOARD.md` lines extracting the
4-layer VTES card compositor into an open-source asset collection on
`static.krcg.org` (`../krcg-static`) and a monorepo package `sdk/card/`
(`@krcg/vtes-card`) in `zero-vtes` (Option 2.B). Delete this file when Line 2
lands.

## Settled architecture (owner, 2026-12-12)

- **Assets live in `../krcg-static`** (`static.krcg.org`): 65 transparent-window
  frames, 4 blank V5 cost/special icons, SIL OFL card fonts, `manifest.json`,
  and build-generated cropped card art matching `/card/` slugs.
- **Renderer code lives in `zero-vtes` (`sdk/card/`, `@krcg/vtes-card`)**,
  mirroring `sdk/ts/` (`@krcg/zvtes-client`): single-repo iteration and Vitest /
  `?fixture=card-gallery` testing for `zero-vtes`, zero 2-repo edit tax.
- **Three export surfaces** from `sdk/card/` so all VTES platforms (game tables
  like SC/JOL/Elysium, deckbuilders like VDB/VTESDecks, blogs, and the Codex)
  can adopt it:
  1. `@krcg/vtes-card/core` — headless TypeScript (framework- and DOM-free,
     usable by Canvas/WebGL platforms and Node tools).
  2. `@krcg/vtes-card/svelte` — native Svelte 5 `CardFace` + `SvgIcon` for
     `zvtes-web` (zero Shadow DOM overhead on 50-card tables).
  3. `@krcg/vtes-card` + standalone `vtes-card.{js,css}` mirrored onto
     `static.krcg.org/web/` — standard `<vtes-card>` Web Component for React,
     Angular, Vue, PHP, and plain HTML embeds.
- **Docs split on `static.krcg.org`**: human-oriented usage and live demo page
  (`static/cards.html`, linked from `index.html`) vs. bot/LLM reference in
  `static/llms.txt`.

## Line 1: `../krcg-static` asset collection, cropped art, and `llms.txt`

### Committed static assets

- `static/frame/*.webp` — 65 edge-to-edge `692x990` transparent-window frames
  currently in `zero-vtes/web/public/frames/` (15 V5 `pyvtesmaker` crypt, 26
  trimmed `Linnefer/VTES-MSE` legacy crypt, 21 `pyvtesmaker` library, 3
  KRCG-extracted Imbued/Conviction/Power).
- `static/frame/icon/{blood,pool,event,conviction}.webp` — 4 blank V5
  cost/special badges (kept under `/frame/icon/` so existing `/svg/icon/` stays
  untouched).
- `static/web/fonts/` — SIL OFL `.woff2` subsets for `Philosopher` (700),
  `Poppins` (700/800/900), and `Cabin` (400/500/600/700 + italic), plus
  `static/web/vtes-card-fonts.css` declaring `@font-face` rules.
- `static/frame/manifest.json` — machine-readable spec for any renderer (DOM,
  Canvas, WebGL, Python/Pillow):
  - `frame_size`: `[692, 990]`
  - `art_boxes_px`: `crypt: [73, 57, 331, 381]`, `library: [74, 57, 332, 281]`
    (on `358x500` scans)
  - `art_window_pct` and `textbox_pct` for crypt and library
  - `crypt_frames` (clan -> frame key), `library_frames` (sorted types -> key),
    `v5_overlay_clans`, `baked_crest_frames`, `imbued_creeds`, `imbued_virtues`
  - `svg_viewbox_overrides`: default `-10 0 1010 1000` -> `84 84 832 832`,
    `icon/power.svg` -> `54 54 892 892`
  - `attribution`: Paradox Dark Pack + upstream template credits
- Move the frame/icon regeneration helper from `scripts/gen_web_assets.py`
  (`--frames`) into `krcg-static` as an optional maintenance script, and verify
  upstream licenses/attribution on `vandal1/pyvtesmaker` and
  `Linnefer/VTES-MSE` before committing.

### Build-generated cropped art (`build/art/<slug>.webp`)

- Generated in `krcg_static/__init__.py` during full `krcg-static build` (not
  `--data`, not `--minimal`) so git gains zero binary bloat and new expansions
  added via `just cards` update `/art/` automatically.
- Uses `load_cards()` to classify `Crypt` vs. `Library` per card image path in
  `static/card/`, crops `static/card/<slug>.jpg` with Pillow (`quality=82`,
  scaling crop coordinates proportionally if scan != `358x500`), supports an
  optional committed `static/frame/art_fixups.json` for non-standard scans, and
  replicates relative symlinks from `static/card/` into `build/art/` so
  group-less and legacy v4 slugs resolve identically.
- Consumer derivation: take `card.url` from `vtes.json` and replace `/card/`
  with `/art/` and `.jpg` with `.webp` (no client-side slugifier needed).

### `static/llms.txt` and `static/index.html`

- Add `static/llms.txt` indexing `static.krcg.org` for bots/LLMs (v5 data JSON,
  card scans, SVG/PNG/WebP symbols, card compositor frames/art/manifest/fonts,
  and Dark Pack terms).
- Add a concise "Card compositor assets" section to `static/index.html` linking
  `/frame/`, `/frame/manifest.json`, `/art/`, and `/web/fonts/`.
- Add tests in `tests/test_static.py` verifying `manifest.json` matches every
  committed frame/icon, `art/` generation crops crypt and library samples with
  symlinks preserved, and `llms.txt` ships in `build/`.

## Line 2: `zero-vtes` `sdk/card/` (`@krcg/vtes-card`), `zvtes-web`, and human guide

### Monorepo package `sdk/card/` (`@krcg/vtes-card`)

- Mirror `sdk/ts/` layout (`package.json`, `tsconfig.json`, Vite library build,
  Vitest unit + custom-element tests).
- **`@krcg/vtes-card/core`** (pure TS, no DOM/Svelte dependency):
  - `assets.ts`, `cardText.ts`, `svgCache.ts`, `catalog.ts` moved from
    `web/src/lib/cards/`.
  - `CardAssetConfig` (defaulting to `https://static.krcg.org` with `/frame`,
    `/frame/icon`, `/art`, `/card/cardback{crypt,library}.webp`, `/svg`,
    `/data/v5/vtes.json`); empty `artBaseUrl` falls back to geometric clipping
    over `card.url`.
  - Support localized card text/name lookup via `lang` (reading `vtes.json`
    `_i18n` when requested).
- **`@krcg/vtes-card/svelte`**:
  - `CardFace.svelte` + `SvgIcon.svelte`: pure printed card face with zero
    `@krcg/zvtes-client` imports.
  - Props: `card` / `cardId`, `width`, `faceDown`, `cryptBack`,
    `detail` (`'auto' | 'miniature' | 'full'`), `lang`, `assets`,
    `capacityOverride`, `disciplinesOverride` (generic `{ code, superior,
    gained? }[]`), `footer` (`boolean | string`, no hardcoded year), plus a
    Svelte overlay snippet for tabletop chrome.
- **`@krcg/vtes-card` + standalone `dist/vtes-card.{js,css}`**:
  - Svelte 5 Custom Element `<vtes-card>` compiled from `CardFace.svelte` with
    attributes (`card-id`, `name`, `width`, `face-down`, `crypt-back`,
    `detail`, `lang`, `no-footer`, `static-base`), JS properties (`card`,
    `disciplines`, `capacity`, `assets`), and a default `<slot>` for overlays.
  - `vtes-card.css` loads the light-DOM `@font-face` rules (Shadow DOM cannot
    register `@font-face` internally; `font-family` inherits across the shadow
    boundary via `--vtes-font-{title,number,body}` custom properties).

### `zvtes-web` migration (`web/`)

- Depend on `"@krcg/vtes-card": "file:../sdk/card"` in `web/package.json`.
- Refactor `web/src/components/cards/Card.svelte` into a thin game-state wrapper
  around `CardFace` (keeping only `zvtes-client` rims, blood/counters/vandal,
  contested, created vampire chip, gained sect/title/traits/markers, drag, and
  keyboard handlers).
- Remove duplicated `web/src/lib/cards/`,
  `web/src/components/cards/SvgIcon.svelte`, committed
  `web/public/{frames,icons,cards}/`, and `scripts/gen_web_assets.py`. Keep
  `VITE_FRAME_BASE_URL`, `VITE_ICON_BASE_URL`, `VITE_ART_BASE_URL` env
  overrides for local/offline dev.
- Add `card-check`, `card-test`, `card-build` to `mise.toml` (wired into
  `lint-check` and `test`; replace `web-assets-check`).

### Human guide & live demo on `../krcg-static`

- Ship built `vtes-card.js` and `vtes-card.css` under `static/web/`.
- Add `static/cards.html` (linked from `index.html`, matching `example.html`'s
  clean human-facing style — aimed at VTES platform developers, deckbuilder
  authors, bloggers, and Codex maintainers, not bots):
  - Live interactive `<vtes-card>` gallery (crypt, library, miniature vs. full,
    live overlays via `<slot>`, errata/translation preview).
  - Copy-paste HTML `<script>` + `<link>` embed snippet.
  - npm usage (`@krcg/vtes-card`, `/core`, `/svelte`).
  - Direct asset + `manifest.json` reference for Canvas/WebGL/non-DOM platforms.
- Update `static/llms.txt` to list `web/vtes-card.{js,css}` and `cards.html`.

## Hazards and constraints

- **Never modify existing `static.krcg.org/svg/` files**: third parties rely on
  their existing viewBox padding; keep tightening in `manifest.json` +
  `svgCache.ts`.
- **Shadow DOM font loading**: `@font-face` must live in the document light DOM
  (`vtes-card.css` / `@fontsource/*`), never only inside the shadow root.
- **No hardcoded copyright year**: derive or expose `footer` / `copyright` as a
  prop with a clean default.
- **Preserve `static/card/` symlinks in `build/art/`**: crypt group-less aliases
  and legacy v4 back-form names must keep resolving.
