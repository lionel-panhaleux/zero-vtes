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

- **Deduplicate identical hand copies in `MayDiscardToKeep` and `MayDiscardForBlock` (deep sweep `keys.rs` seeds 108/274)**: filter `self.state.hand_picks` through `first_copy` in `Interrupt::MayDiscardToKeep` and `Interrupt::MayDiscardForBlock` (`crates/engine/src/draws/request.rs`), audit every `Choice::Discard` and `hand_picks` option builder across `crates/engine/src` for duplicate-copy hand offers, and pin regression seeds in `crates/host/tests/keys.rs` plus engine boundary tests. **Done when**: `HOST_SEEDS=400 cargo test --profile ci -p zvtes-host --test keys` passes cleanly (0 collisions on seeds 108/274), unit tests verify duplicate-copy hands offer one `Choice::Discard` on both interrupts, and `mise run test` + `mise run lint-check` + `mise run stale` are green. Docs: none.
- **Ablate convex VP reward, scaled `time_limits`, and logit regularization on M6 for `p24` (passivity watch fired)**: run a controlled M6 bench ablation over `obs::Version::V8` comparing linear `vps + 5*gw` against the convex VP schedule (`0 -> 0`, `0.5 -> 0.1`, `1 -> 1`, `2 -> 4`, `3 -> 9`, `4 -> 10`, `5 -> 11` over the 11-bin distributional Critic), table-size-scaled `time_limits`, and stronger `z_loss_coef` / `logit_cap` (`d24` warm-start with `combat_gate=True`) to cut `p23`'s online passivity (4p timeouts `0.7% -> 5.4%`, 5p `last_standing` `47.3 -> 56.0` turns) without regressing VP/GW or `humanset`. **Done when**: paired M6 `1v3`/`2v2`, timeout/pass-rate, game-length, and `p22-holdout` `humanset` results are measured, the kept config is wired cleanly with `train/tests/` coverage, `docs/bot-v2.md` §7.7 records the settled `p24` verdict, and `mise run test` + `mise run lint-check` + `mise run stale` are green. Docs: `docs/bot-v2.md`.
