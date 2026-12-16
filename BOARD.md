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

- **Expose versioned `/v3/` URL prefix alongside unprefixed latest-major routes on `engine.krcg.org`**: mount all `zvtes-server` HTTP, WebSocket, `/docs`, `/schema.json`, and `/protocol.ts` routes under `/v3/...` while keeping unprefixed routes (`/...`) always aliased to the latest major version, update `openapi.json`, `sdk/ts` (`@krcg/zvtes-client`), and `web/` to support and target `/v3`, and document nginx multi-major binary routing in `deploy/` and `docs/operations.md`. Done when `crates/server` tests and `sdk/ts` integration tests verify both `/v3/...` and unprefixed `/...` routes (HTTP + WS + docs/schema/protocol), `web/` targets `/v3`, and `mise run test` + `mise run lint-check` pass. Docs: `docs/protocol.md`, `docs/operations.md`.
- **Zero-downtime blue-green (`a`/`b`) draining deploys for `zvtes-server` on `frankfurt`**: add `ZVTES_ID_PREFIX` (`a`/`b`), slot-scoped `games::restore()`, `SIGTERM` graceful shutdown, and authenticated `POST /admin/drain` (refuses new games and self-exits when active games reach zero) in `crates/server`, plus two systemd units (`zvtes-a` `:8040`, `zvtes-b` `:8041`), nginx prefix routing (`(/v[0-9]+)?/games/{a,b}.../(ws|claim)` + active-slot include for all other routes including `/record`), and a zero-downtime `deploy/deploy.py` + `mise run deploy-server` flow that deploys onto the inactive slot, flips nginx, and drains the old slot without dropping live games or breaking in-flight replays. Done when `crates/server` tests cover `ZVTES_ID_PREFIX`, slot-scoped restore, and `/admin/drain` self-exit on last game end, `deploy/deploy.py` targets the inactive slot with `nginx -s reload` + drain, and `mise run test` + `mise run lint-check` pass. Docs: `docs/operations.md`, `AGENTS.md`.
