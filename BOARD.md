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

- **Single-source `explain.rs` diagnostics against engine legality, windows, and stat math**: replace the shadowed play-legality, window-dispatch, and stat-breakdown logic in `crates/engine/src/explain.rs` with shared engine evaluators — a structured `Result<(), GateReject>` mode/actor gate shared by `play_options_in`, `reaction_mode_playable`, and `diagnose_mode`, one `Engine::play_windows_for` shared by request builders and `explain_unplayable_card`, and source-yielding stat collectors in `ActionCtx`/`CombatCtx` — fixing live drifts (`intercept_breakdown` passing `Some(blocker)` instead of `Some(a.acting)` and dropping negative gear mods under `no_gear_intercept`, missing `once_per_action`/conditional limited bleed/Boon/gate/`CardAsPlayed` checks in `diagnose_mode`, 5 window-dispatch drifts in `open_play_windows`, and `strike_breakdown` second-swap/missing-term gaps). Done when regression tests cover every fixed drift, `explain.rs` shrinks cleanly without duplicated legality/stat math, and `mise run test` passes. Docs: docs/engine.md
- **Extract `StrikeState` and `PendingDamage` combat sub-structs and unify `CommittedStrike` matching**: group `Side`'s strike-scoped fields into `StrikeState` so `held_strike` stores `Option<(usize, StrikeState)>` instead of cloning `Side` and restoring an 18-field whitelist (fixing 15+ dropped held-strike fields including `strike_play`, `strike_copy`, `as_ranged`, and riders, plus duplicated drop cleanup), replace unnamed `DamageShelf` + `aim_staged` with typed `ShelvedDamage { reason, sides, retainers }` over a `PendingDamage` sub-struct (closing the unshelved `keep_normal` leak in `stage_aim_damage`), and add `Effect::strike_kind()` so all strike checks handle `CommittedStrike` uniformly (fixing `no_equipment` `StealEquipment` in `plays/options.rs`). Done when held-strike, nested-prevention, and `CommittedStrike` regression tests pass alongside `mise run test` (with any moved fuzz/perft goldens attributed). Docs: docs/hazards.md
- **Centralize secrecy accessors, exhaustive equipment-bar/terms classification, block-reachability gates, and host visibility/strike helpers**: add `ActionCtx::public_card()`, `PlayCtx::visible_named()`, `GameState::printed_stats()`, exhaustive `Modifier::is_bearer_benefit()` (replacing the inverted allow-list in `equipment_layer_suppressed` and converting remaining `combat/strikes.rs` direct `layers.iter()` readers to `in_play_layers()`), and exhaustive `Terms::uses_x()`/`ash_is_crypt()`; route `intercept_reachable` abilities through shared gates without cloning `ActionCtx`; share `view::in_play_mode` / `view::minion_mode` between `crates/host/src/view.rs` and `events.rs`; and retire `Session::struck` by exposing clean resolved-strike state from `CombatCtx`. Done when unit/host tests and `mise run test` (including `events` and `contract` sweeps) pass with zero duplicated guards. Docs: docs/engine.md, docs/hazards.md
- **Drop pre-`p23` obs/policy legacy, delete retired `B3` GRU, and collapse unserved `V8`/`V9`/`V10` into one `p24` obs version**: drop `obs::Version::V1..V6` (retaining `V7` for `served-p23` and collapsing unserved `V8`/`V9`/`V10` into `V8` while consistently zeroing `obs_mech[108..]` for `v < V8`), delete `crates/env/src/mech_v5.rs`, legacy `o.ctx` / `context::features()`, `T_ASH`, `with_deck`/`with_ctx`, scalar `Critic.value`, `is_v6` branching, retired `Nudges` / `GamePool::legacy`, the rejected Stage 0 `B3` GRU path (`update_gru`, `GRUCell`, `NetAgent::h`, `policy_forward_gru`, `play.rs` `gru_h`, `assess.py`), and obsolete `train/convert_pt.py`. Done when `served-p23` (`V7`) step-0 warm-start equivalence (`0.00e+00`) to `V8`, Rust/Python `.zvp` parity (`<= 2e-4`), and `mise run test` pass. Docs: docs/bot-v2.md, DESIGN.md, WATCH.md
- **Unify bot AST walkers, policy decision filtering, and Rust-to-Python schema constants**: route `politics.rs` hostility checks (`is_hostile_attachment`/`is_hostile_put_in_play`) through `mech::mode_target_polarity`, share one unlock-drain helper across `context.rs::seat_unlock_drain` and `mech.rs::encode_ctrl_upkeep` (closing `BurnPoolPerGehennaOrSelf`), route `play.rs::inferior_disc_anomaly` through `chores::is_dominated_play`, `play.rs::futile_block_anomaly` through `block_can_reach_known`, and `obs.rs`/`bots.rs`/`waste.rs` through one `card_playable_by_seat` helper; expose one `zvtes_policy::filter_decision` used identically by `NetAgent`, `Game::advance`, `human::replay_decisions`, `play.rs`, and `strength.rs` (fixing `strength.rs`'s missing `untrained`/empty-mask guard); and export choice-kind/combat-gate/feature-dim constants from `obs::schema_json()` to eliminate hardcoded Rust/Python index mirrors. Done when unit/parity tests cover each unified path and `mise run test` passes. Docs: none
- **Reuse a scratch workspace in Rust `Net::forward` and shard the `crates/policy`, `crates/py`, `train/ppo.py`, and `train/model.py` monoliths**: eliminate per-decision heap allocations in `Net::encode_tokens`/`forward_with_state`/`Packed::apply_batch` via a reusable `Workspace` buffer; split `crates/policy/src/lib.rs` (`gemm`, `zvp`, `net`, `lib`), `train/ppo.py` (`batch`, `data`, `ppo` with unified checkpoint loading and chunked eval), and `crates/py/src/lib.rs` (shared `pack_obs_batch` and `PyNet`); and factor `Policy`/`Critic` shared token encoding plus shape-driven `remap_vocab` in `train/model.py` while keeping `.safetensors`/`.zvp` keys bit-identical. Done when CPU inference parity (`<= 2e-4`) and latency improvement are verified and `mise run test` passes. Docs: none

