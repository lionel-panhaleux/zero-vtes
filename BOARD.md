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

- **Fix `François Villon` ability targeting/glow and `The Louvre, Paris` pre-predator timing window (demo game `1d8eeb0570ea9bf4`)**: investigate and fix (1) `dec=449`, where `Aline` was not glowing as a legal target for `François Villon`'s ability while the controller's two vampires were (engine legality, host `OptionView` target mapping, or `web/` target-glow highlight), and (2) `dec=635`, where the controller was not offered the opportunity to use `The Louvre, Paris` before their predator got to act (engine window/timing or smart-pass classification). Done when boundary tests in `crates/engine` / `crates/host` (and `web/` if UI-side) cover both behaviors, `mise run test` passes, and `scripts/harness.py stale main` is clean. Docs: `docs/rules-qa.md` or none.
- **Add global structured decision slot/effect hints in `api`/`host`, fix `text`/`web` option & term labeling, and add a central mandatory-prompt tabletop cue**: keep `crates/engine` prose-free and avoid per-card tables in `web/` by fixing the three systematic wire gaps in `crates/api` + `crates/host/src/describe.rs` derived from card ASTs — (1) semantic slot/role codes (`Purpose`/`About`) for multi-step/multi-target choices (e.g. `Toreador Grand Ball` lock vs. unblockable, `Camarilla's Iron Fist` target selection), (2) effect polarity/kind on allocated referendum terms (`Camarilla's Iron Fist` showing `gain` instead of `lose`), and (3) complete `OptionView.effects` / cost prefixes on `UseAbility` across the card pool (fixing mis-labeled `The Louvre, Paris` abilities); replace regex scraping of English `opt.text` in `web/src/lib/game/interaction.ts` with direct rendering from structured `OptionView`/`Decision` fields (i18n-ready); and add a clear central tabletop prompt cue in `web/` whenever a decision cannot be passed (`!hasPass`, e.g. mandatory `Discard`, target/slot selection, term allocation). Done when pool-wide Rust tests verify multi-ability cards emit distinct non-empty `OptionView.effects` and multi-slot/term choices emit explicit slot/polarity codes, `web/` renders short labels without scraping `opt.text` and displays the central mandatory-prompt cue (covered by Vitest), `mise run test` passes, and `scripts/harness.py stale main` is clean. Docs: `docs/protocol.md`, `docs/web-ui.md`, `docs/human-play.md`, `CHANGELOG.md`.
- **Stop the network bot from self-ousting on `Business Pressure`**: in `2fc8723f5db336c4` (`dec=147–181`), bot seats spammed `CastCardVote { favor: true }` during `PoolForVotesRound` on an already-passing vote until self-ousting; add margin/pool-burn awareness (in Bot v2 training or `crates/bot` inference). Done when replay evaluation on `2fc8723f5db336c4` confirms bots pass instead of burning pool on an already-decided vote or self-ousting, and `mise run test` passes. Docs: `docs/bot-v2.md` or none.
- **Migrate `train/` from PyTorch to Apple MLX (`bf16` + bucketed `mx.compile`)**: replace PyTorch across `train/` (`model.py`, `ppo.py`, `league.py`, `export.py`, `value.py`, `position.py`, `assess.py`, `train/tests/`), `pyproject.toml` (Metal on macOS, `mlx[cuda12]` optional extra on Linux NVIDIA), and `scripts/stage1_p21.sh`; pad `(T, O, K)` into fixed buckets so `mx.compile` keeps the measured ~3× M6 `bf16` speedup without ragged recompiles; provide a one-time `.pt` checkpoint converter for `runs/served-p18.pt` and `runs/bench-v2-precons/best.pt` into MLX/safetensors format with exact `.zvp` parity. Done when `torch` is removed from runtime dependencies, converted checkpoints match `.zvp` logits within tolerance, `uv run pytest -q` (including `test_export.py` Rust/Python parity) and a local M6 PPO/BC/distill smoke run pass, and `mise run test` and `scripts/harness.py stale main` pass. Docs: `AGENTS.md`, `DESIGN.md`, `docs/bot-v2.md`, `docs/operations.md`, `.agents/skills/training/SKILL.md`.
