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

- **Migrate `train/` from PyTorch to Apple MLX (`bf16` + bucketed `mx.compile`)**: replace PyTorch across `train/` (`model.py`, `ppo.py`, `league.py`, `export.py`, `value.py`, `position.py`, `assess.py`, `train/tests/`), `pyproject.toml` (Metal on macOS, `mlx[cuda12]` optional extra on Linux NVIDIA), and `scripts/stage1_p21.sh`; pad `(T, O, K)` into fixed buckets so `mx.compile` keeps the measured ~3× M6 `bf16` speedup without ragged recompiles; provide a one-time `.pt` checkpoint converter for `runs/served-p18.pt` and `runs/bench-v2-precons/best.pt` into MLX/safetensors format with exact `.zvp` parity. Done when `torch` is removed from runtime dependencies, converted checkpoints match `.zvp` logits within tolerance, `uv run pytest -q` (including `test_export.py` Rust/Python parity) and a local M6 PPO/BC/distill smoke run pass, and `mise run test` and `scripts/harness.py stale main` pass. Docs: `AGENTS.md`, `DESIGN.md`, `docs/bot-v2.md`, `docs/operations.md`, `.agents/skills/training/SKILL.md`.
- **Show the target vampire on `Rescue` (and other torpor-targeted) actions in the Stage panel and tabletop (demo game `cbbc815ef88d08cd`, `dec=296`)**: verify `ActionView.target` is populated for `Rescue` (and all minion-targeted actions whose target is in torpor) and ensure `web/` clearly names and highlights the torporized target during `action_block` and action resolution so the player always sees *who* is being rescued. Done when `crates/host` and `web/` Vitest tests cover torpor-targeted `Rescue` display, `mise run test` passes, and `scripts/harness.py stale main` is clean. Docs: `docs/web-ui.md` or none.
- **Stop `smart` mode from spamming wake prompts across irrelevant or repeated windows on an action (demo game `cbbc815ef88d08cd`, `dec=366`)**: audit `crates/engine/src/relevance.rs` (`wake_moment`, `wake_plays_after`, `wake_cancels`) and `crates/host/src/session.rs` so `prompt_mode: smart` does not repeatedly prompt wakes across `Open`/`Attempt`/stealth-bump windows on the same action (or on undirected predator/prey actions where waking cannot meaningfully block/react or the player already declined waking on that action). Done when boundary tests in `crates/engine/tests/mechanics/relevance.rs` and a replay check on `cbbc815ef88d08cd` confirm wake prompts only fire when relevant and without per-action spam, `mise run test` passes, and `scripts/harness.py stale main` is clean. Docs: `docs/engine.md`, `docs/human-play.md` or none.
