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

- **Immediately close pre-resolution windows when an action fails (`1773cf32e44dfc93` #553)**: when `a.failed` is set without `a.fail_combat` (e.g. `Scobax` `[STR]` via `ActingBurnsOrFails`, `ActionFails`, `BurnOrFail`, `CoinFlipActionFails`), short-circuit pre-resolution windows (`AsAnnounced` / `Open` / `Attempt` / `Declined` / `WouldSucceed`) in `crates/engine/src/actions/blocking.rs` and resolve immediately as `Outcome::Failed` instead of lingering in `action_block` / `action_blocks_declined` with `DeclareBlock` suppressed (preserving `fail_combat` cards like `Champion` / `Ensconced` and `LSJ 20070219`); **Done when** regression tests confirm `Scobax` `[STR]` (0 blood and declined payment) and `ActionFails` end pre-resolution windows immediately without offering further `action_block` / `action_blocks_declined` prompts, and `mise run test` + `mise run lint-check` pass. Docs: none.
- **End combat round immediately when a combatant leaves play before `AdditionalStrikes` (`17f202cccdb23a3c` #435)**: when `settle_anathema()` (or any mid-round removal setting `c.round_over = true` / `!c.both_ready(&self.state)`) fires after `after_prevention_or_next()` has already opened `Step::AdditionalStrikes` (or another mid-round step), move combat immediately to `Step::EndOfRound` and guard `Step::AdditionalStrikes` in `crates/engine/src/combat/flow.rs` against `c.round_over` / `!c.both_ready(&self.state)` so additional strikes (e.g. `Pursuit [CEL]` + `Assault Rifle`) are never offered against a burned/absent vampire; **Done when** a regression test confirms `Anathema` burning a vampire at 0 blood while the attacker holds `Pursuit` skips `combat_additional_strikes` and ends combat cleanly, and `mise run test` + `mise run lint-check` pass. Docs: none.
- **Surface `equip_from` on staged minions in `zvtes-web` (`17f202cccdb23a3c` #211)**: add an `equip_from` label in `formatActionKind`, keep `equip_from` in the staged minion's `modePills` in `web/src/lib/game/interaction.ts` (direct-submitting with one giver minion or narrowing to `step = 'target'` with multiple givers, while preserving direct click on the giver minion and resolving clicks on a candidate giver's attached equipment); **Done when** Vitest tests in `web/` cover single-giver and multi-giver `equip_from` selection and label formatting, and `mise run test` + `mise run lint-check` pass. Docs: none.
- **Bot v2 Stage 2 (`d22` → `p22`) `obs=6` frugal representation, distributional Critic & `T_SEAT` supervision, nudge-free `NashPG` training, `B4.1` politics, and depletion-aware `B5` search**: keep `vocab_mech_v5()` (`96d`) intact for `obs <= 5` and add `obs=6` `MECH_DIM = 108` + compile-time `mode_mech()` (`5,699 × 108`, indexed by `opt_ids[5]`, reusing `mech_proj` with `0` extra params), add `obs=6` `TableView` parity within existing `TOK_F = 64` (live action/block/symmetric combat scoreboard, `T_ACTION_CARD = 76`, live `T_MINION`/`T_SLOT`/`T_HAND` stats, Critic-only `turns_left` at `34..36`), pool `T_ASH` out of attention via packed `ash_ids: [B, A, 3]` (no `ash_f`) and inject frugal per-seat `SEAT_CTX` (`73d`, non-ash `Profile` fields separate from `PROFILE[21]`) + `observed_mech` (`108d`) + viewer `deck_mech` onto `T_SEAT[0..N]` (`glob = [ctx, mean(T_SEAT)]`, `ctx -> opt_q`, net `+0.5%` served Policy params), add `20–32`/game episode sidecar + training-only `T_SEAT` aux heads (`16.3K`: `40d` `opp_deck_mech`, `P(next_oust)`, distributional `(GW, VP)`, `8d` `opp_hand_belief`) and deck-aware distributional `Critic` (stripped on `.zvp` export), add per-agent `net_nudges` + `d22` precomputed-logit cross-obs distillation (`p21 + nudges -> obs=6` raw logits, `.zvp` nudge-free flag) + turn-clocked GAE, normalized entropy (`~0.30–0.40`), `AdamW`, masked label-smoothed / tapered winner-only BC, and hybrid snapshot + `NashPG` precomputed-EMA-KL league (`p21,p18` anchors), update boundary surfaces (`human.rs`, `policy_forward`, `assess.py`, `position.py`, `critic_obs`), fix `polices_table` & add vote-aware ally bribes in `crates/env/src/politics.rs`, and fix `crates/policy/src/search.rs` without-replacement sampling; **Done when** `mise run test`, `mise run lint-check`, Rust/Python `.zvp` parity (`train/tests/test_export.py`), mixed `obs=5`+`net_nudges` vs. `obs=6` nudge-free backward-compatibility tests, cross-obs `d22` distillation smoke test, and `train.value` offline probe tests all pass. Docs: `docs/bot-v2.md`, `DESIGN.md`.
