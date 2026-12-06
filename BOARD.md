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

- **Bot v2 Stage 2 (`p22`) dense representation, seating/table-balance supervision, vote-aware `B4.1` politics, and depletion-aware `B5` search**: uncollapse `crates/env/src/mech.rs` (bounce vs. bleed-reduce, bleed magnitude, orthogonal combat axes, pool-gain vs. pool-burn, vote-push/burn), append dense per-seat capability & peak/split-defense/draw-churn features in `profile.rs` and `context.rs` (`max_disc_level`, live `ready_bleed`, `ready_vampires`/`ready_allies`, `live_perm_intercept`, live title classes, no new lock/unlock splits) and inject per-seat `seat_ctx` + `observed_mech` onto `T_SEAT[0..N]`, add training-only `T_SEAT` auxiliary heads (opponent `deck_mech`, `P(next_oust)`, all-seat returns, opponent-hand belief) and deck-aware `Critic` (stripped on `.zvp` export), add vote-aware ally bribes and kingmaking override to `crates/env/src/politics.rs`, and fix `crates/policy/src/search.rs` opponent-hand sampling to subtract seen copies without replacement; **Done when** `mise run test`, `mise run lint-check`, Rust/Python `.zvp` parity (`train/tests/test_export.py`), `remap_vocab` warm-start from a `p21`-shape checkpoint, and `train.value` offline probe tests all pass. Docs: `docs/bot-v2.md`, `DESIGN.md`.
