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

- **`zvtes-web` combat embedded abilities, `ashur_picks` hand/library prompt, and mandatory rider prompt (`d0d2dff5867f22ef`)**: include combatant `use_ability` options (embedded strikes and damage prevention, e.g. War Ghoul / Vozhd of Gravesend) in `getCombatDirectChoices` and `StagePanel.svelte`, add an `ashur_picks` case to `formatPurposePrompt` distinguishing the first pick going to hand (`about.detail !== "to_library"`) from remaining picks shuffled into library, and surface pending mandatory `resolve_rider`/`resolve_printed` card name(s) (e.g. Fame during `unlock_abilities`) in `formatDecisionPrompt`/`getMandatoryPromptCue` instead of falling back to `"Choose an option"`; **Done when** Vitest unit tests in `web/tests/` cover all three prompts/panels and `mise run web-check` and `mise run web-test` pass. Docs: `docs/web-ui.md`.
- **Smart-pass combat moment for `AnyImpulse` combatant healing (`330b704469bcf77b` `d=565`)**: keep `Vagabond Mystic` barred during damage resolution (`combat_prevention`, `LSJ 20001111`), and add a combat arm in `Engine::any_time_moment` (`crates/engine/src/relevance.rs`) so `AnyImpulse` healing (`BloodToTarget`/`BloodToTargetToStart`) targeting a hurt combatant pauses smart-pass in non-damage-resolution combat windows (`combat_before_strikes`, `combat_press`, `combat_end_of_round`) instead of auto-passing as `OutOfMomentAnyTime`; **Done when** a unit test verifies `smart_filter` pauses for `Vagabond Mystic` healing a hurt combatant ally outside damage resolution (and stays barred in `combat_prevention`) and `mise run test` and `mise run lint-check` pass. Docs: `docs/engine.md`.
- **Bot v2 Stage 2 (`d22` → `p22`) `obs=6` frugal representation, distributional Critic & `T_SEAT` supervision, nudge-free `NashPG` training, `B4.1` politics, and depletion-aware `B5` search**: keep `vocab_mech_v5()` (`96d`) intact for `obs <= 5` and add `obs=6` `MECH_DIM = 108` + compile-time `mode_mech()` (`5,699 × 108`, indexed by `opt_ids[5]`, reusing `mech_proj` with `0` extra params), add `obs=6` `TableView` parity within existing `TOK_F = 64` (live action/block/symmetric combat scoreboard, `T_ACTION_CARD = 76`, live `T_MINION`/`T_SLOT`/`T_HAND` stats, Critic-only `turns_left` at `34..36`), pool `T_ASH` out of attention via packed `ash_ids: [B, A, 3]` (no `ash_f`) and inject frugal per-seat `SEAT_CTX` (`73d`, non-ash `Profile` fields separate from `PROFILE[21]`) + `observed_mech` (`108d`) + viewer `deck_mech` onto `T_SEAT[0..N]` (`glob = [ctx, mean(T_SEAT)]`, `ctx -> opt_q`, net `+0.5%` served Policy params), add `20–32`/game episode sidecar + training-only `T_SEAT` aux heads (`16.3K`: `40d` `opp_deck_mech`, `P(next_oust)`, distributional `(GW, VP)`, `8d` `opp_hand_belief`) and deck-aware distributional `Critic` (stripped on `.zvp` export), add per-agent `net_nudges` + `d22` precomputed-logit cross-obs distillation (`p21 + nudges -> obs=6` raw logits, `.zvp` nudge-free flag) + turn-clocked GAE, normalized entropy (`~0.30–0.40`), `AdamW`, masked label-smoothed / tapered winner-only BC, and hybrid snapshot + `NashPG` precomputed-EMA-KL league (`p21,p18` anchors), update boundary surfaces (`human.rs`, `policy_forward`, `assess.py`, `position.py`, `critic_obs`), fix `polices_table` & add vote-aware ally bribes in `crates/env/src/politics.rs`, and fix `crates/policy/src/search.rs` without-replacement sampling; **Done when** `mise run test`, `mise run lint-check`, Rust/Python `.zvp` parity (`train/tests/test_export.py`), mixed `obs=5`+`net_nudges` vs. `obs=6` nudge-free backward-compatibility tests, cross-obs `d22` distillation smoke test, and `train.value` offline probe tests all pass. Docs: `docs/bot-v2.md`, `DESIGN.md`.
