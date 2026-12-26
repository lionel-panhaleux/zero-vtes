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
  `mise run harvest` on a clean `main` checkout (training skill "Learning from
  human games").
- **Fired**: Read the day's report; send recurring bot weaknesses or replay
  surprises through `/intake`.

## Daily — Served bot (`p23`) against humans

- **When**: Daily after the harvest report updates, until a newer run replaces
  `p23` (`8f34b9930352`).
- **Check**: Human win rate, VP per seat, game length / timeout rate against
  `p23` beside `p22` (`51de4a97ba34`) in `data/server-records/reports/total.md`,
  and player feedback for passivity ([bot-v2](docs/bot-v2.md) §7.7).
- **Fired**: If `p23` degrades beyond the report's small-sample mark, escalate
  to the owner to consider rolling back to a pre-cleanup `v3.x` server release
  paired with `runs/served-prev-2026-12-24-p22.zvp` (`obs=6`, dropped after
  `p23`). If player feedback or harvest confirms excessive passivity, send the
  `p24` timeout-`0.5`-VP / `gw_weight` reward ablation ([bot-v2](docs/bot-v2.md)
  §7.7) through `/intake`. Delete this item when a new checkpoint replaces
  `p23`.

## Daily — Player feedback and GitHub activity

- **When**: Daily.
- **Check**: `mise run feedback` (queries `GET /admin/feedback` using
  `~/.config/zvtes/admin_token` without printing it), plus `gh issue list` and
  `gh pr list` on this repo.
- **Fired**: Send each new report, issue, or external PR through `/intake`.

## Weekly — Deep property sweeps

- **When**: Weekly, when no report from the past 7 days sits under the main
  checkout's `data/sweeps/`.
- **Check**: Run `mise run sweeps` on a clean detached `main` checkout (refuses
  if a local training run is active; retry next day).
- **Fired**: Send any invariant, golden, or event-sweep failure through
  `/intake`.

## On served-bot promotion — Agent playtest pass

- **When**: Whenever a new served bot checkpoint replaces the latest
  playtested checkpoint (`p23` / `8f34b9930352`, playtested 2026-12-25).
- **Check**: Compare the newest non-`prev` `runs/served-*.zvp` SHA-256 (or
  `DESIGN.md` §11.2 served entry) against the last playtested checkpoint hash
  recorded here.
- **Fired**: Through `/intake` — run a 2–3 game blind agent playtest pass
  across varied archetypes using the `playtest` skill (`mise run play`), run
  the post-game X-ray on each record, route net-new engine/host/text bugs or
  policy blind spots through `/intake`, and update the last-playtested
  checkpoint hash here.
- **Not yet**: Stays while the served checkpoint matches the last playtested
  hash.

## Rules Director answers open rules questions

- **When**: The Rules Director answers the owner's open questions recorded in
  `../vtes-advanced-rules` `docs/_work/review.md`, `docs/rules-digest.md` §23,
  and `docs/rules-qa.md`: *Saulot's Guiding Wisdom* contesting as a unique
  title (blood) vs. unique card (pool) (`19.1`), *Houngan* controller after
  move (`113.99`), *Haymaker* plain `"inflicts"` (`116.44`), *Carmine Giovanni*
  + *Shell Break* (`125.50`), dodged *Grasp of the Python [SER]* (`125.91`),
  the non-*Lorenzo Detuono* cards on Ankha's 2022-05-29 / 2022-06-01 "after
  combat ends" list (`128.1`), *Praxis Solomon* on a contest whose rivals are
  gone (`128.99`), and *Obsession* on an already-unlocked bearer during its
  controller's unlock phase (`131.6`).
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
