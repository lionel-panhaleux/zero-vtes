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

- **Stream/flush `Events` frames incrementally before and during bot bursts (`crates/host`, `crates/server`)**: stop buffering the entire human-command + consecutive-bot-turn burst inside synchronous `Game::handle_all` in `crates/server/src/games.rs` before sending to WebSockets; deliver each step's `Events` frame incrementally (at minimum flushing the human's own action/discard/replacement-draw frame immediately before running bots, and streaming bot steps as they complete) while preserving protocol ordering, spectator delay, and record persistence. Done when `crates/server` and `crates/host` tests verify incremental delivery before bot completion, `mise run test`, `mise run lint-check`, and `scripts/harness.py stale main` pass. Docs: docs/protocol.md (or none if wire contract unchanged).
- **Remove obsolete /admin/unsupported demand tracking**: remove GET /admin/unsupported, store::count_unsupported/unsupported (and unsupported table/file handling) from crates/server, the --demand path from scripts/coverage.py, and the /admin/unsupported check from crates/server/tests/client.mjs, while keeping SpecError::Unsupported in crates/api and crates/host for banned, invalid, or newly released cards. Done when rg "admin/unsupported|count_unsupported" is empty, mise run test and mise run lint-check pass, and scripts/harness.py stale main is clean. Docs: docs/protocol.md, docs/human-play.md.
- **Bot v2 Stage 2 (`d22` → `p22`) `obs=6` frugal representation, distributional Critic & `T_SEAT` supervision, nudge-free `NashPG` training, `B4.1` politics, and depletion-aware `B5` search**: keep `vocab_mech_v5()` (`96d`) intact for `obs <= 5` and add `obs=6` `MECH_DIM = 108` + compile-time `mode_mech()` (`5,699 × 108`, indexed by `opt_ids[5]`, reusing `mech_proj` with `0` extra params), add `obs=6` `TableView` parity within existing `TOK_F = 64` (live action/block/symmetric combat scoreboard, `T_ACTION_CARD = 76`, live `T_MINION`/`T_SLOT`/`T_HAND` stats, Critic-only `turns_left` at `34..36`), pool `T_ASH` out of attention via packed `ash_ids: [B, A, 3]` (no `ash_f`) and inject frugal per-seat `SEAT_CTX` (`73d`, non-ash `Profile` fields separate from `PROFILE[21]`) + `observed_mech` (`108d`) + viewer `deck_mech` onto `T_SEAT[0..N]` (`glob = [ctx, mean(T_SEAT)]`, `ctx -> opt_q`, net `+0.5%` served Policy params), add `20–32`/game episode sidecar + training-only `T_SEAT` aux heads (`16.3K`: `40d` `opp_deck_mech`, `P(next_oust)`, distributional `(GW, VP)`, `8d` `opp_hand_belief`) and deck-aware distributional `Critic` (stripped on `.zvp` export), add per-agent `net_nudges` + `d22` precomputed-logit cross-obs distillation (`p21 + nudges -> obs=6` raw logits, `.zvp` nudge-free flag) + turn-clocked GAE, normalized entropy (`~0.30–0.40`), `AdamW`, masked label-smoothed / tapered winner-only BC, and hybrid snapshot + `NashPG` precomputed-EMA-KL league (`p21,p18` anchors), update boundary surfaces (`human.rs`, `policy_forward`, `assess.py`, `position.py`, `critic_obs`), fix `polices_table` & add vote-aware ally bribes in `crates/env/src/politics.rs`, and fix `crates/policy/src/search.rs` without-replacement sampling; **Done when** `mise run test`, `mise run lint-check`, Rust/Python `.zvp` parity (`train/tests/test_export.py`), mixed `obs=5`+`net_nudges` vs. `obs=6` nudge-free backward-compatibility tests, cross-obs `d22` distillation smoke test, and `train.value` offline probe tests all pass. Docs: `docs/bot-v2.md`, `DESIGN.md`.
- **Smart-pass: generalize `AutoResolveReason::ZeroEffectTrigger` via a clone-probe for mandatory phase triggers**: replace the per-effect `Modifier::TorporPoolBurn` (*Dragonbound*) and `Effect::LockUnlessDiscard` (*Nightmares upon Nightmares*) special cases in `Engine::classify_option` (`crates/engine/src/relevance.rs`) with a generic clone-probe (with libraries/crypts emptied so hidden zones never leak) on mandatory phase `Choice::ResolveRider` / `Choice::ResolvePrinted` options (`UnlockAbilities`, `DiscardPhase`, `MasterPhase`, `MinionPhase`, `InfluencePhase`), classifying a trigger as `AutoResolve(ZeroEffectTrigger)` when resolving it produces no interrupt, no note, and no `GameState` change (aside from clearing that pending trigger). Done when smart-pass tests in `crates/engine` and `crates/host` verify zero-effect vs. active resolution across *Dragonbound*, *Nightmares upon Nightmares*, *Recalled to the Founder*, and a non-zero state-mutating trigger, and `mise run test`, `mise run lint-check`, and `scripts/harness.py stale main` pass. Docs: docs/engine.md, docs/human-play.md, docs/protocol.md.
