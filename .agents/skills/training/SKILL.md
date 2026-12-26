---
name: training
description: >-
  Run the bot-training and evaluation loop of zero-vtes: local M6 bench
  ablations, full-pool runs from pinned worktrees, human-game harvest,
  humanset/decks/waste evaluation, and serving checkpoints. Use for any
  training run, bot evaluation, record harvest, or Bot v2 experiment.
---

# Training the bots

Read first: `docs/bot-v2.md` (Bot v2 root-cause diagnosis, `B1`–`B5`
architecture, `< €100` staged budget, and the Human-Level Proof Gate),
`DESIGN.md` §5 and §11.2 (existing surface, settled measurements, and run
records), and `BOARD.md`.

## Validation discipline

1. **Ablate locally first (`€0` on Apple M6).** Test architectural levers one
   at a time on a 5-archetype `bench` (*Rush, Star Vampire, Vote, Wall,
   Stealth-Bleed*) from a clean pinned worktree before spending cloud GPU
   hours (`docs/bot-v2.md` §3).
2. **Prepare a full-pool run.** Start from the previous run's command
   (`DESIGN.md` §11.2), changing only validated levers with measured baselines.
   Keep the held-out human win set untouched by `--bc` and `--starts` (the five
   `p10` anchor games plus human wins harvested after the served checkpoint's
   launch). New training code carries a pytest in `train/tests/` and passes
   `mise run test`.
3. **Launch from a pinned worktree** (`.worktrees/pN` at the launch sha,
   with its own `uv sync` `.venv` so `uv run` never rebuilds against edits in
   the main checkout) or on a rented RTX 5090 / L40S instance for `p24+`,
   writing outputs to `runs/<name>`.
4. **Monitor** log metrics (`panics` and `truncated` ~0, `kl`, `clipfrac`,
   `entropy`, `bc_val_acc`, `bc_stopped`, `starts_left_out`).
5. **Evaluate** on the run's engine after exporting `best.zvp`
   (`uv run python -m train.export`):
   - `humanset` on held-out human wins (the five `p10` games scored apart):
     per-window/choice agreement, `< 1%` collapse rate, and position win rate;
   - `decks.rs`: VP per seat and GW against three served checkpoints (`±2 SE`)
     plus unseen TWDA transfer;
   - `waste`: combat takedowns, minion loss when rushed, discard sculpting, and
     A&B / R ledger lines at 4p, 5p, and TWDA;
   - `train.position`: critic $R^2$ by game stage.
   Record concise settled findings in `DESIGN.md` §11.2 (no sprawling journals).

## Serving checkpoints

A candidate serves only when non-degrading across `decks.rs`, `humanset`, and
`waste` (`2 SE`) and advancing beyond `2 SE` on human-facing or archetype
targets (`docs/bot-v2.md`):

1. Measure `<served>.decks.json` (`--example decks -- --file <served.zvp> 100`)
   on a clean `main` worktree.
2. Export from an immutable copy (`runs/served-pN.safetensors` ->
   `runs/served-pN.zvp`), preserving `runs/served-prev-<date>-<run>.zvp`
   alongside its `.decks.json`.
3. Deploy with the owner's word (`docs/operations.md`), archiving
   `<sha>.safetensors` in `/opt/zvtes/weights/` on `frankfurt`. Update
   `DESIGN.md` ("Where the bots stand" and §11.2), `WATCH.md`,
   `docs/operations.md`, and `docs/index.md` to name the newly served run. A
   new served checkpoint fires the post-promotion `playtest` trigger in
   `WATCH.md`.

## Taking a new engine

- Appended cards remap via `remap_vocab` (and under Bot v2 `B1`, receive
  zero-shot mechanical encodings immediately).
- Check `bc_stopped` on `data/records` and `data/server-records` (`waste -- - 0
  <records>`) before launching.
- Diff `crates/env/src/obs.rs`, `crates/env/src/context.rs`,
  `crates/engine/src/profile.rs`, and `crates/engine/src/decision.rs` whenever
  `Choice`, `WindowLabel`, `ActionKind`, or token types move: appended choice
  kinds zero-init cleanly; renumbered or inserted slots require an
  `obs::Version` bump.

## Learning from human games

- **Harvest** (`WATCH.md` daily item): run `mise run harvest` on a clean
  detached `main` checkout, writing into the main checkout's
  `data/server-records/` (never print `~/.config/zvtes/admin_token`). Route
  discovered weaknesses through `/intake`.
- **Promotion**: curate clean human games into committed `data/records/` via
  `python3 scripts/promote.py` (`--allow-text` only after the owner reviews any
  feedback text). Weights are never committed to git.
