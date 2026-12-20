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

- **Training rollout & batching throughput (`train/ppo.py`)**: cut `rollout_s` and per-iter Python overhead ahead of `p24` by filtering `rows(obs)` to learner indices before slicing/casting, replacing `[B, O]` `float64` copy + Python `rng.choice` in `act()` with on-device categorical sampling and log-prob gather, capping distinct opponent models per rollout, and benchmarking dual-half CPU/GPU overlap + `pad_rows()` / `attention_budget` (`17.5M` for 24 GB VRAM) — keeping only changes that show a clear measured speedup. **Done when**: a controlled before/after bench records the `rollout_s` / `update_s` delta in `docs/bot-v2.md`, `uv run pytest train/tests/` passes (including unit tests for filtered `rows()` and GPU-sampled `act()` log-prob exactness), and `mise run lint-check` + `python3 scripts/harness.py stale main` are green. Docs: `docs/bot-v2.md`.
