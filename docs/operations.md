# Operations: where things run, how they ship

## Environments

- **This machine**: trunk-based work in the main checkout on `main`; isolated
  worktrees under `.worktrees/<name>` for pinned training runs (`pN`),
  clean `main` sweeps/harvests, or explicit parallel transitions. Shared-tree
  and shared-machine hazards: [`hazards.md`](hazards.md).
- **`frankfurt`**: an OVH VPS, 6 vCPU / 12 GB, shared with Archon beta and the
  forum (Discourse); pyinfra-deployed systemd units behind nginx and certbot,
  sops secrets, Alloy to Loki and Prometheus, Postgres 17 with nightly restic
  backups to Scaleway, UFW 22/80/443 only. Keeps served weights and run
  checkpoints by hash in `/opt/zvtes/weights`, backed up daily by
  `zvtes-weights-backup.timer` (restic repo `zvtes_weights`). Serves:
  - `https://engine.krcg.org`: `crates/server` (port 8040, `MemoryMax` 3G,
    `CPUQuota` 400%, 30 s WS ping), every game logged to Postgres and kept two
    years;
  - `https://sc-bot.krcg.org`: the Succubus Club fork, built on the box and
    served as a static SPA (`deploy/sc_bot.py`,
    [`human-play.md`](human-play.md));
  - `https://zero.krcg.org`: the first-party `zvtes-web` SPA, built locally and
    served from `/var/www/zero` (`deploy/web.py`, [`web-ui.md`](web-ui.md)).

  Restoring weights on `frankfurt` as root:

  ```sh
  set -a; . /etc/postgres-backup/remote.env; set +a
  restic -r "$RESTIC_REPOSITORY_BASE/zvtes_weights" restore latest --target /
  ```

## Checks (`mise.toml`)

Before spawning `reviewer` (`/ship` step 4), run fast targeted checks for the
touched surfaces plus `mise run lint-check` and `mise run stale`. Once review
approves (`/ship` step 5), run the full `mise run test` and `mise run stale`
once before committing (or the underlying commands directly):

- **Rust & server**: `cargo fmt --check`, `cargo clippy --all-targets --profile
  ci -- -D warnings`, `cargo clippy -p zero-vtes-engine --features export
  --all-targets --profile ci -- -D warnings`, `cargo clippy -p zvtes-server
  --all-targets --profile ci -- -D warnings`, `cargo test --profile ci -q --
  --skip random_games`, and `cargo test -p zvtes-server --profile ci -q` (`ci`
  profile gives release speed with debug assertions and overflow checks). Full
  fuzz + perft runs via `mise run fuzz` (`mise run fuzz-quick` for fast seed
  checks).
- **Wire contract (`mise run schema-check`)**: `cargo test -p zvtes-api
  --features schema --profile ci -q` (`schema.json` and `openapi.json`, which
  embeds `docs/protocol.md`), `python3 scripts/gen_ts.py --check
  crates/api/protocol.ts`, and `python3 scripts/schema_compat.py --check`
  (major bump required for breaking removals/renames; every bump updates
  `CHANGELOG.md`).
- **Card AST export (`mise run defs-check`)**: `cargo run -p zero-vtes-engine
  --features export --profile ci --example export_defs -- --check` and
  `cargo test -p zero-vtes-engine --features export --profile ci --test export
  -q` (verifies `data/defs.json` and `data/defs.schema.json` match the engine
  definitions and validates every `LIBRARY`/`CRYPT` card against the JSON
  Schema; regenerate with `--write`).
- **TypeScript client (`mise run ts-check` / `mise run ts-test`)**:
  `npm ci --prefix sdk/ts` installs `sdk/ts` dev dependencies once;
  `npm run check --prefix sdk/ts` builds `@krcg/zvtes-client` and
  type-checks `src/` and `tests/` with `tsc --strict` (re-exporting
  `crates/api/protocol.ts`); `mise run ts-test` builds `zvtes-server`
  (`ci` profile) and runs `npm test --prefix sdk/ts` against an ephemeral
  local server.
- **First-party web client (`mise run web-check` / `web-test` / `web-build` /
  `web-assets-check` / `deploy-web`)**: `npm install --prefix web` installs
  `web/` dependencies; `mise run web-check` runs `svelte-check` and `tsc
  --noEmit`; `mise run web-test` runs the Vitest unit suite; `mise run
  web-build` bundles the static SPA into `web/dist`; `mise run
  web-assets-check` checks all 64 WebP card frames and V5 cost icons in
  `web/public/` (regenerated via `scripts/gen_web_assets.py --frames`); `mise
  run deploy-web` runs `web-build` and deploys `deploy/web.py` (`--diff`) to
  `zero.krcg.org` on `frankfurt`. Local dev against a local server:
  `VITE_ENGINE_SERVER=http://127.0.0.1:8040 npm run dev --prefix web` (or open
  `/?fixture=5p-chaos` / `/?fixture=card-gallery` for the offline stress
  harness).
- **Domain ledgers & docs (`mise run gates` / `mise run stale`)**:
  `python3 scripts/rulings_v5.py --check data/rulings-v5.csv`,
  `python3 scripts/window_matrix.py --check data/window-matrix-reviewed.csv`,
  `python3 scripts/digest_index.py --check`, `python3 scripts/harness.py
  orphans`, and `python3 scripts/harness.py stale main` (plus `DESIGN.md` §11's
  definition count when cards change).
- **Python & PyO3**: `uv sync` rebuilds `zvtes-py` when Rust sources move;
  `uv run pytest -q` runs `train/tests` and `scripts/tests`;
  `PYO3_PYTHON=$PWD/.venv/bin/python cargo clippy -p zvtes-py --profile ci --
  -D warnings`.

Tests under `crates/engine/tests/` compile into 19 binaries sharing
`tests/common`: 11 standalone invariant/check binaries (`elision`, `export`,
`fuzz`, `lint`, `perft`, `plays`, `politics`, `precon`, `rulings`, `shuffle`,
`vampires`) and 8 multi-module binaries (`mechanics`, `sets`,
`rounds_02_15`–`rounds_36_37`) balancing link overhead against incremental
rebuild speed.

## Releases and deploys

Pushes, tags, and deploys happen on the owner's word:

- Push `main` fast-forward only, never forced.
- Tag `vX.Y.Z` on `main`'s tip once checks are green on a clean `main`
  checkout. GitHub Actions builds the release binary on `v*` tags
  (`.github/workflows/release.yml`), never compiling on `frankfurt`:

  ```sh
  mise run deploy-server v<x.y.z>
  ```

- `deploy-server` runs `mise run live-games` first (checking
  `GET /admin/games?since=<24h_ms>` for zero live games and aborting if any
  game lacks `ended`), deploys `ZVTES_REPO=lionel-panhaleux/zero-vtes` at
  `RELEASE_TAG=v<x.y.z>` via `deploy/deploy.py -y`, and finishes with
  `mise run smoke-test` (`node crates/server/tests/client.mjs
  https://engine.krcg.org`).
- Served weights (`ZVTES_WEIGHTS`) ship alongside `<name>.decks.json`
  (`ZVTES_DECKS`, served at `GET /catalog/taught`) and archive
  `<sha>.safetensors` in `/opt/zvtes/weights/` (`training` skill).
- First-party web SPA (`zero.krcg.org`, static site on `frankfurt` via
  `deploy/web.py`): builds `web/dist/` locally, uploads a deterministic tarball
  when the digest changes, syncs `/var/www/zero`, and configures nginx +
  HTTP-01 TLS (`server_setup.nginx_site(..., type="spa")`):

  ```sh
  mise run deploy-web
  ```

## Watch list

[`../WATCH.md`](../WATCH.md) holds recurring checks (harvest, `p18` monitoring,
player feedback, weekly sweeps) and externally gated items, checked by
`/watch-check` and `/upkeep`.

## Library and domain documentation

Before using a library, framework, or agent harness feature, look up its
current documentation — never answer from memory:

- **VTES rules and cards**: the `primogen` MCP server
  (`https://mcp.krcg.org/mcp`), `vtes.json` (`scripts/krcg.py`),
  `../vtes-advanced-rules`, [`rules-qa.md`](rules-qa.md), and
  [`rules-digest.md`](rules-digest.md).
- **Libraries** (Rust crates, MLX, Vue, Svelte, pyinfra): `Context7` MCP
  (`resolve-library-id` -> `query-docs`), falling back to `docs.rs` or official
  project docs.
- **Agent harnesses**: `agy-customizations` / `antigravity-guide` skills or
  `https://antigravity.google/docs`. Auto-memory outside the repo stays off.
