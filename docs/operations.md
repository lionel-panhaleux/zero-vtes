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
  - `https://engine.krcg.org`: `crates/server` in blue-green draining slots
    (`zvtes-a` `:8040`, `zvtes-b` `:8041`, `MemoryMax` 3G, `CPUQuota` 400%,
    30 s WS ping), every game logged to shared Postgres and kept two years;
    nginx also serves `.zvp` policy weights statically at `/weights/latest.zvp`
    and `/weights/<sha256>.zvp` (`.zvp` only, never `.safetensors` checkpoints
    or directory listings);
  - `https://zero.krcg.org`: the first-party `zvtes-web` SPA, built locally and
    served from `/var/www/zero` (`deploy/web.py`, [`web-ui.md`](web-ui.md)).

  Restoring weights on `frankfurt` as root:

  ```sh
  set -a; . /etc/postgres-backup/remote.env; set +a
  restic -r "$RESTIC_REPOSITORY_BASE/zvtes_weights" restore latest --target /
  ```

## Checks and tasks (`mise.toml`)

Prefer `mise run <target>` over raw shell chains:

| Target | Purpose |
|---|---|
| `test` | Full fast suite (`ZVTEST_QUICK=1` Rust + server + `ts-test`, parallel `py-test`, `card-test`, `web-test`, `lint-check`) |
| `test-full` | Full unreduced suite (all stochastic sweep seeds, no `ZVTEST_QUICK`, plus `lint-check`) |
| `rust-test` | Fast Rust workspace (`ZVTEST_QUICK=1`, skipping `random_games`), server, and `ts-test` |
| `py-test` | Parallel Python test suite (`train/tests`, `scripts/tests` via `pytest-xdist`) |
| `fmt-check` | Parallel `rustfmt --check` across workspace targets |
| `lint-check` | `fmt-check`, clippy (workspace + export), and `gates` (parallelized) |
| `lint` | Auto-format Rust (`cargo fmt`), clippy, and `gates` |
| `gates` | `schema-check`, `defs-check`, `ts`/`card`/`web` checks, ledgers, orphans |
| `stale` | Check diff vs `main` for stale citations, line width, stubs |
| `schema-check` | Wire JSON Schema, OpenAPI, `protocol.ts`, semver compat |
| `defs-check` | Verify `data/defs.json` and `defs.schema.json` against engine |
| `ts-check` | Build and strict type-check `sdk/ts` (`@krcg/zvtes-client`) |
| `ts-test` | Build `zvtes-server` (`ci`) and run `sdk/ts` integration tests |
| `card-check` | Build and type-check `sdk/card` (`@krcg/vtes-card`) |
| `card-test` | Run `sdk/card` unit and `<vtes-card>` custom-element tests |
| `card-build` | Bundle `sdk/card` (`core.js`, `vtes-card.{js,css}`, `.d.ts`) |
| `web-check` | Type-check `web/` (`svelte-check` + `tsc --noEmit`) |
| `web-test` | Run `web/` Vitest unit suite |
| `web-build` | Build `zvtes-web` static SPA into `web/dist` |
| `web-serve` | Run `zvtes-web` dev server (`127.0.0.1:5173` → `:8040`) |
| `fuzz-quick` | Fast fuzz invariant and replay check (`FUZZ_QUICK=1`) |
| `fuzz` | Full fuzz golden sweep and `perft` counts |
| `train` | Run PPO self-play training (`uv run python -m train.ppo`) |
| `play` | Interactive playtest and post-game X-ray CLI against served bots (`crates/policy/examples/play.rs`) |
| `fetch-games` | Fetch finished online game records from `engine.krcg.org` into `data/server-records` |
| `harvest` | Run daily online game harvest (fetch + reports) on clean `main` |
| `feedback [days]` | Fetch recent non-smoke player feedback with IDs and reply state from `engine.krcg.org` (default 7d) |
| `feedback-reply <id> <reply>` | Post an anonymous operator reply to feedback `<id>` on `engine.krcg.org` |
| `sweeps` | Run weekly deep fuzz and host sweeps on clean `main` |
| `live-games` | Check `engine.krcg.org` for active 24h games (fails if any) |
| `smoke-test` | Production smoke test against `https://engine.krcg.org` |
| `deploy-server <tag> [weights]` | Blue-green draining deploy of release tag to `frankfurt` (keeps active weights if omitted) → `smoke-test` |
| `release <tag> [weights]` | Tag clean `main`, push, wait for release binary, and run `deploy-server` |
| `server-status` | Show `frankfurt` active slot, unit states, served weights, and live `/version` |
| `server-logs [slot] [lines]` | Tail recent journal logs for a `zvtes` slot on `frankfurt` (defaults to active) |
| `deploy` | Interactive `zvtes-server` deploy (`pyinfra ... --diff`) |
| `deploy-web` | `web-build` → deploy `zvtes-web` (`-y`) to `zero.krcg.org` |

Before spawning `reviewer` (`/ship` step 4), run fast targeted checks for the
touched surfaces plus `mise run lint-check` and `mise run stale`. Once review
approves (`/ship` step 5), run the full `mise run test` and `mise run stale`
once before committing (or the underlying commands directly):

- **Rust & server**: `python3 scripts/harness.py fmt-check` (parallel
  `rustfmt --check`), `cargo clippy --workspace --exclude zvtes-py
  --all-targets --profile ci -- -D warnings`, `cargo clippy -p zero-vtes-engine
  --features export --all-targets --profile ci -- -D warnings`, and `python3
  scripts/harness.py rust-test --skip random_games` (builds `--workspace
  --exclude zvtes-py` under `--profile ci` and runs all test binaries in
  parallel; `ci` profile gives release speed with debug assertions and
  overflow checks). `mise run test` sets `ZVTEST_QUICK=1` to scale down
  multi-seed stochastic sweeps (`elision`, `events`, `game`, `keys`,
  `contract`, `obs`, `bots`, and host unit sweeps) while keeping all
  deterministic tests and all `data/records` human replays intact; `mise run
  test-full` (and GitHub Actions CI) runs every sweep at full seed counts. Full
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
- **Card compositor package (`mise run card-check` / `card-test` /
  `card-build`)**: `npm install --prefix sdk/card` installs `sdk/card` dev
  dependencies once; `mise run card-build` emits `sdk/card/dist/` (`core.js`,
  `vtes-card.{js,css}`, and `.d.ts` declarations); `mise run card-check` builds
  and checks `sdk/card` with `svelte-check` and `tsc --noEmit`; `mise run
  card-test` runs the Vitest headless-core and `<vtes-card>` custom-element
  suites.
- **First-party web client (`mise run web-check` / `web-test` / `web-build` /
  `web-serve` / `deploy-web`)**: `npm install --prefix web` installs `web/`
  dependencies; `mise run web-check` runs `svelte-check` and `tsc --noEmit`;
  `mise run web-test` runs the Vitest unit suite; `mise run web-build` bundles
  the static SPA into `web/dist`; `mise run deploy-web` runs `web-build` and
  deploys `deploy/web.py -y` to `zero.krcg.org` on `frankfurt`. Local dev
  against a local server: `mise run web-serve` (or open `/?fixture=5p-chaos` /
  `/?fixture=card-gallery` for the offline stress harness).
- **Domain ledgers & docs (`mise run gates` / `mise run stale`)**:
  `python3 scripts/rulings_v5.py --check data/rulings-v5.csv`,
  `python3 scripts/window_matrix.py --check data/window-matrix-reviewed.csv`
  (`scripts/krcg.py` caches `vtes.json` and `expansions.json` in
  `target/krcg-cache/` for 24 h; set `KRCG_REFRESH=1` to bypass),
  `python3 scripts/digest_index.py --check`, `python3 scripts/harness.py
  orphans`, and `python3 scripts/harness.py stale main` (plus `DESIGN.md` §11's
  definition count when cards change).
- **Python & PyO3**: `uv sync` rebuilds `zvtes-py` when Rust sources move;
  `uv run pytest -n auto --dist worksteal -q` runs `train/tests` and
  `scripts/tests` in parallel;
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
  (`.github/workflows/release.yml`), never compiling on `frankfurt`. Run the
  full tag → push → build-watch → deploy → smoke-test pipeline in one `mise`
  target (`deploy/ops.py`), or deploy an already-built tag directly:

  ```sh
  mise run release v<x.y.z> [runs/served-p<N>.zvp]
  mise run deploy-server v<x.y.z> [runs/served-p<N>.zvp]
  ```

- `deploy-server` deploys `ZVTES_REPO=lionel-panhaleux/zero-vtes` at
  `RELEASE_TAG=v<x.y.z>` via `deploy/deploy.py -y`, then runs `mise run
  smoke-test` (`node crates/server/tests/client.mjs https://engine.krcg.org`).
  When the optional weights path is omitted, `deploy/deploy.py` preserves the
  weights already active at `/opt/zvtes/weights/latest.zvp` (and their
  `<digest>.decks.json` when present) instead of reading any local default; a
  fresh host with no served weights yet requires passing a `.zvp` path
  explicitly.
- **Blue-green (`a`/`b`) zero-downtime draining (`deploy/deploy.py`,
  `deploy/blue_green.py`)**: two systemd units (`zvtes-a` on `127.0.0.1:8040`
  with `ZVTES_ID_PREFIX=a-`, `zvtes-b` on `127.0.0.1:8041` with
  `ZVTES_ID_PREFIX=b-`, `Restart=on-failure`) share Postgres and
  `/opt/zvtes/weights/`. Each deploy targets the inactive slot (refusing only
  if that slot is still draining from a prior deploy), verifies `/health`
  (printing `systemctl status` plus the last 40 journal lines and stopping +
  disabling the failed slot automatically if startup fails, leaving the active
  slot untouched), reloads nginx so new games and `/record` hit the new slot
  while `(/v[0-9]+)?/games/{a,b}-.../(ws|claim)` stay pinned to their owning
  slot (failing over to `@zvtes_active` on `502`/`503` for lazy Postgres
  resumes, and to `@zvtes_other` on `503` when a paused game was resumed on
  the sibling slot), updates `/etc/zvtes/active-slot`, disables the old unit,
  and sends `SIGUSR1` (also triggerable remotely via authenticated
  `POST /admin/drain`) so the old slot refuses new games and exits cleanly with
  code `0` once its last live game finishes. Inspect live slots or logs
  without raw SSH via `mise run server-status` and
  `mise run server-logs [slot] [lines]`. `games::restore()` scopes startup
  recovery to each slot's persisted `slot` column (falling back to
  `ZVTES_ID_PREFIX` for legacy rows), and `SIGTERM`/`SIGINT` trigger graceful
  shutdown + store flush. On first cutover off legacy single-unit
  `zvtes.service` (`:8040`), `deploy.py` deploys onto slot `b` (`:8041`) while
  keeping legacy unprefixed hex games routed to `:8040` until retired.
- **Multi-major protocol routing (`/v3/`, `/v4/`, …)**: `zvtes-server` mounts
  every route (HTTP, WebSocket, `/docs`, `/openapi.json`, `/schema.json`,
  `/protocol.ts`) identically under `/v<major>/...` (derived from
  `PROTOCOL_VERSION`) and unprefixed `/...`, and `docs.html` loads
  `openapi.json` relatively so each mount stays self-contained. When a future
  breaking major (`4.0.0`) ships, the previous major's frozen binary can keep
  serving `/v3/` behind nginx on its own port (e.g. `location ^~ /v3/` →
  `127.0.0.1:8042`) during its deprecation window while `/v4/` and unprefixed
  `/` route to the latest-major blue-green slots (`:8040` / `:8041`) — no
  in-process wire shims required.
- Served weights (`ZVTES_WEIGHTS`, passed as `deploy-server`'s optional second
  arg) ship automatically alongside `<name>.decks.json` (`ZVTES_DECKS`, served
  at `GET /catalog/taught`), flip `/opt/zvtes/weights/latest.zvp -> <sha>.zvp`
  on cutover (served statically at `https://engine.krcg.org/weights/latest.zvp`
  and `/weights/<sha>.zvp`), and archive `<sha>.safetensors` in
  `/opt/zvtes/weights/` (`training` skill).
- First-party web SPA (`zero.krcg.org`, static site on `frankfurt` via
  `deploy/web.py`): builds `web/dist/` locally, uploads a deterministic tarball
  when the digest changes, syncs `/var/www/zero`, and configures nginx +
  HTTP-01 TLS (`server_setup.nginx_site(..., type="spa")`):

  ```sh
  mise run deploy-web
  ```
- **Post-deploy player feedback replies**: after `deploy-server` or
  `deploy-web` succeeds, check `mise run feedback` for open feedback IDs whose
  fixes just went live and reply via `mise run feedback-reply <id> <reply>`.
  Never reply to a fix-tracked report before its deploy is live; refused or
  non-code reports are replied to immediately at `/intake` instead.

## Watch list

[`../WATCH.md`](../WATCH.md) holds recurring checks (harvest, `p24` monitoring,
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
