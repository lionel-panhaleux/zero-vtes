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

- **Fix the 13 engine/ledger contradictions ruled by the owner in the `rules-qa` audit**: (1) `Propaganda [PRE]` target Methuselah chooses and locks a ready unlocked minion at resolution; (2) `Lenelle`, `Hel-Blá`, `Nickolai, The Survivor`, and `Patrizia Giovanni` fizzle unpaid (`ANK 20210124`) + optional retainer discounts on `Patrizia` (`spec §1.7.3`); (3) `Fee Stake` title-worth `-1 vote` floors at 0 (`spec §3.7.6.2`); (4) `Island of Yiaros` `+X strength` scopes to that strike only; (5) `Depravity` bars card-driven recruits/employs (`Piper`, `Pack Alpha`, `The Summoning`, `Muricia's Call`); (6) `Karen Suadela` checks effective prince title excluding Gehenna effects; (7) `EndOfRound` requires combatant still `in_play` (`spec §5.4.4`); (8) single minion with two different mandatory actions is stuck (`spec §3.9`, keeping `Elen Kamjian` `"unless she must hunt"`); (9) `Saulot's Guiding Wisdom` contests as a title paid in blood (`rules-qa 19.1`); (10) remove `locked`-only engine mask on `Emily Carson`, `Qawiyya el-Ghaduba`, and `Watchtower: Four Ride Forth`, and tag unlocked-minion unlock abilities in `Engine::gains_nothing` for smart-pass; (11) drop spurious `ActorReady` on `The Rumor Mill` and allow `Ayse Dhanial` at capacity; (12) fix mid-attempt blocker-switching and timing so switching/declining in one move is allowed only while the current attempt is not succeeding (stealth, block bar, resignable toll) and blocked while succeeding (`Rulebook B.3`, `LSJ 20081202`, `rules-qa 48.3`); (13) move `Lorenzo Detuono` only to "after combat ends" (`ANK 20220601`, `rules-qa 128.1`); plus back `Spiritual Protector` `RTR 19960112` with a `Ghoul Retainer` test and fix the 7 mis-attributed `n/a:62.21` fetching-card rows in `data/rulings-v5.csv`. Done when boundary tests cover every fix, `data/rulings-v5.csv` is green, fuzz/perft goldens are attributed and updated, and `mise run test` passes. Docs: `docs/rules-qa.md` or none.
- **Unify option-relevance / smart-pass classification in `crates/engine` and replace wire `opportunities` with `prompt_mode`**: move all noise/out-of-moment classification out of `crates/host/src/session.rs` (`Opportunity`, `gains_nothing`, `block_can_reach`, wake/any-time/denial/unmatched/aggravation/0-torpor checks) into a single engine classifier with explicit reason variants (keeping `crates/policy/src/chores.rs` separate so humans can still forget optional chores); audit both directions — check whether a single smart-pass tier is enough or if cycling/niche plays are wrongly silenced, and identify still-repetitive windows that need classification (escalating judgment calls to the owner); relax `scripts/schema_compat.py` (and `docs/protocol.md` §14) for alpha `3.x` breaking changes without bumping to `4.0.0`, replace `Settings.opportunities` with `Settings.prompt_mode` (`all` | `smart`, or richer if the audit warrants it) across `crates/api`, `crates/host`, `crates/policy`, `crates/py`, `sdk/ts`, and `web/` while preserving historical record replay (`crates/host/tests/records.rs`), and note lockstep `../succubus-club` update before deploy. Done when `crates/host` delegates all noise classification to `crates/engine`, `schema.json`/`openapi.json`/`protocol.ts` expose `prompt_mode`, `sdk/ts` and `web/` use it, historical records replay cleanly, and `mise run test` and `scripts/harness.py stale main` pass. Docs: `docs/engine.md`, `docs/human-play.md`, `docs/protocol.md`, `docs/rules-qa.md`, `docs/rules-digest.md`, `docs/principles.md`, `DESIGN.md`, `docs/platforms/sc.md`, `CHANGELOG.md`.
- **Stop the network bot from self-ousting on `Business Pressure`**: in `2fc8723f5db336c4` (`dec=147–181`), bot seats spammed `CastCardVote { favor: true }` during `PoolForVotesRound` on an already-passing vote until self-ousting; add margin/pool-burn awareness (in Bot v2 training or `crates/bot` inference). Done when replay evaluation on `2fc8723f5db336c4` confirms bots pass instead of burning pool on an already-decided vote or self-ousting, and `mise run test` passes. Docs: `docs/bot-v2.md` or none.
- **Migrate `train/` from PyTorch to Apple MLX (`bf16` + bucketed `mx.compile`)**: replace PyTorch across `train/` (`model.py`, `ppo.py`, `league.py`, `export.py`, `value.py`, `position.py`, `assess.py`, `train/tests/`), `pyproject.toml` (Metal on macOS, `mlx[cuda12]` optional extra on Linux NVIDIA), and `scripts/stage1_p21.sh`; pad `(T, O, K)` into fixed buckets so `mx.compile` keeps the measured ~3× M6 `bf16` speedup without ragged recompiles; provide a one-time `.pt` checkpoint converter for `runs/served-p18.pt` and `runs/bench-v2-precons/best.pt` into MLX/safetensors format with exact `.zvp` parity. Done when `torch` is removed from runtime dependencies, converted checkpoints match `.zvp` logits within tolerance, `uv run pytest -q` (including `test_export.py` Rust/Python parity) and a local M6 PPO/BC/distill smoke run pass, and `mise run test` and `scripts/harness.py stale main` pass. Docs: `AGENTS.md`, `DESIGN.md`, `docs/bot-v2.md`, `docs/operations.md`, `.agents/skills/training/SKILL.md`.
