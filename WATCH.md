# Watch

Work that cannot start yet: it waits on a date, recurs, or waits on something
outside our hands. The board holds no waiting state, so it waits here. The
evidence each item needs stays on the docs page that owns the subject; this
file holds only the ask, its trigger, and what to do when it fires.

`/watch-check` reads it, and runs as the first step of `/upkeep`. Each item
names:

- **When** — a date, a recurrence, or a condition someone could observe firing.
  Never "later".
- **Check** — how to tell whether it fired.
- **Fired** — what happens then: usually the ask goes through `/intake` as an
  ordinary board line and the item is deleted; a recurring item stays and its
  evidence records when it last ran.
- **Not yet** — what a check that finds nothing does, when it is more than
  "stays".

Completion is deletion, as on the board. An item that is no longer wanted is
dropped, and waiting is not exemption from that verdict.

## Daily — Online game harvest

- **When**: Daily, when `data/server-records/reports/total.md` in the main
  checkout has not been rewritten today (a day with no new finished game writes
  no daily report).
- **Check**: Modification date of `data/server-records/reports/total.md` and
  `python3 scripts/harvest.py` run on a clean `main` checkout (training skill
  "Learning from human games").
- **Fired**: Read the day's report; send recurring bot weaknesses or replay
  surprises through `/intake`.

## Daily — Served bot (`p18`) against humans

- **When**: Daily after the harvest report updates, until a newer run replaces
  `p18` (`0535d0a0be63`).
- **Check**: Human win rate and VP per seat against `p18` beside `p17`
  (`f426338f6c80`) in `data/server-records/reports/total.md`.
- **Fired**: If `p18` degrades beyond the report's small-sample mark, escalate
  to the owner to consider rolling back to
  `runs/served-prev-2026-11-12-p17.zvp`. Delete this item when a new checkpoint
  replaces `p18`.

## Daily — Player feedback and GitHub activity

- **When**: Daily.
- **Check**: `GET /admin/feedback?since=` on `https://engine.krcg.org` (using
  `~/.config/zvtes/admin_token` without printing it), plus `gh issue list` and
  `gh pr list` on this repo and `lionel-panhaleux/succubus-club`.
- **Fired**: Send each new report, issue, or external PR through `/intake`.

## Weekly — Deep property sweeps

- **When**: Weekly, when no report from the past 7 days sits under the main
  checkout's `data/sweeps/`.
- **Check**: Run `python3 scripts/sweeps.py` on a clean detached `main`
  checkout (refuses if a local training run is active; retry next day).
- **Fired**: Send any invariant, golden, or event-sweep failure through
  `/intake`.

## Rules Director answers open rules questions

- **When**: The Rules Director answers the owner's open questions recorded in
  `../vtes-advanced-rules` `docs/_work/review.md` and `docs/rules-qa.md`:
  *Praxis Solomon* on a contest whose rivals are gone (`128.99`), the non-
  *Lorenzo Detuono* cards on Ankha's 2022-05-29 / 2022-06-01 "after combat
  ends" list (`128.1`), *Obsession* on an already-unlocked bearer during its
  controller's unlock phase (`131.6`), and *Saulot's Guiding Wisdom* contesting
  as a unique title (blood) vs. unique card (pool) (`19.1`).
- **Check**: Ask the owner whether any of these rulings has been answered.
- **Fired**: Through `/intake` — confirm or update the engine reading (following
  the blast-radius audit in `docs/principles.md`), update `docs/rules-qa.md`
  and `review.md`, and delete this item once all are answered.

## `vtescsv` merges Sargon's text

- **When**: https://github.com/GiottoVerducci/vtescsv/pull/24 merges and
  reaches KRCG's `vtes.json`.
- **Check**: `gh pr view 24 -R GiottoVerducci/vtescsv` and KRCG's published
  `vtes.json`.
- **Fired**: Through `/intake` — regenerate `crates/engine/src/crypt.rs` via
  `scripts/gen_crypt.py` and re-verify Sargon's definition; escalate to the
  owner if the PR is closed unmerged.

## Open beta launch and online bot A/B

- **When**: The owner opens the platform to players beyond the initial testers
  ([roadmap](docs/roadmap.md)) and a Bot v2 candidate (`p21+`,
  [bot-v2](docs/bot-v2.md)) passes offline gates.
- **Check**: Owner's decision to open the beta and availability of a measured
  candidate `.zvp`.
- **Fired**: Through `/intake` — add random per-game weight assignment on
  `zvtes-server` and per-arm human win-rate / VP comparison in
  `scripts/games_report.py`, then delete this item.

## Bot v2 Stage 1 (`p21`) cloud GPU run

- **When**: The open engine and bot fixes on [`BOARD.md`](BOARD.md) ahead of
  training are landed on `main` and the owner is ready to activate the OVHcloud
  €200 Public Cloud free credit (30-day window; fallback Vast.ai).
- **Check**: `cat BOARD.md` (no remaining engine or politics defects blocking
  training) and ask the owner whether to launch Stage 1 (`p21`).
- **Fired**: Follow [`docs/bot-v2.md`](docs/bot-v2.md) §6 (pre-launch
  checkpoint/`bc_stopped` check, `rsync`, `scripts/stage1_p21.sh` on OVH
  `l40s-1-gpu`, pull back `runs/p21/best.{pt,zvp}` and evaluate against Stage 1
  exit gates), then delete this item.

## Protocol published for external platforms — restore `schema_compat.py` gate

- **When**: The owner officially publishes the protocol for external platforms
  or third-party clients to integrate against `engine.krcg.org` (exiting alpha
  `3.x`).
- **Check**: Ask the owner whether external platforms are now consuming the
  protocol.
- **Fired**: Through `/intake` — restore strict major-bump enforcement in
  `scripts/schema_compat.py --check` and [`docs/protocol.md`](docs/protocol.md)
  §14 so removed/renamed schema fields require a major `PROTOCOL_VERSION` bump,
  then delete this item.

## Deploy `zero.krcg.org` (`zvtes-web`) to `frankfurt`

- **When**: `zero.krcg.org` DNS points to `57.129.110.107` (`frankfurt`) and
  `deploy/web.py` is landed on `main`.
- **Check**: `dig +short zero.krcg.org` returns `57.129.110.107` and
  `deploy/web.py` exists on `main`.
- **Fired**: Run `mise run deploy-web` (`-y` on the owner's word), verify
  `https://zero.krcg.org` serves the SPA and `/frames/`/`/icons/`/`/cards/`
  with HTTP 200 over TLS against `https://engine.krcg.org`, mark
  `zero.krcg.org` live in [`docs/operations.md`](docs/operations.md) and
  [`docs/web-ui.md`](docs/web-ui.md), and delete this item.
