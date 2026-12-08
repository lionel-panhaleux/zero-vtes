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

- **Use one effective-card-cost helper for cost-checking and cost-reading effects (`Summon History`, `Dark Web Procurer`, `CostAtMost`, `Up Yours!`, `Peace Treaty`, `Jericho Founding`, `Zoning Board`, `Tara, The Hollow One`)**: add a single `GameState` effective-cost helper applying `cards::pool_cost`/`cards::blood_cost`, unconditional minion cost modifiers not limited to cards "played" or actions (`LSJ 20040701`, `ANK 20181215`, `RTR 19941109` — e.g. *Black Cat*, *Izhim abd Azrael*, *Centralized Background Check*, excluding *The Ankara Citadel, Turkey*, *Charisma*, and lock-to-reduce payment discounts), and `location_discount` (`LSJ 20091124`), and route `put_in_play_finds`, `Dark Web Procurer`'s `PoolCostAtMost`, `TargetCard(CostAtMost)`, `ChosenWeaponPoolCost` (*Up Yours!*), `kept_cost` (*Peace Treaty* / *Jericho Founding*), `TargetCardToOwnersLibraryForCost` (*Zoning Board*), and `TargetCardHostGainsCostAsBlood` (*Tara, The Hollow One*) through it; **Done when** regression tests cover *Summon History* (*Black Cat*, *Izhim*, *Centralized Background Check*, excluded *Ankara Citadel*/*Charisma*), *Dark Web Procurer* + *Centralized Background Check*, *Illegal Search and Seizure* + *Centralized Background Check*, *Up Yours!* + *Black Cat*, and *Peace Treaty*/*Zoning Board* alongside `mise run test` and `mise run lint-check`. Docs: none.
- **`zvtes-web` playtest fixes (combat press state, torpor lock, `Choice::Slot` & granted disciplines, dynamic `Pass` / *Anarch Convert* labels, `continue_action` center/Stage prompt & concise contest labels)**: (1) exclude press-granting abilities like *Mob Connections* (`ContinuePressForOwnCombatant`) from `isCombatPressChoice` in `web/src/lib/game/interaction.ts` and `log.ts` so `use_press` shows "Press to Continue" instead of "Press to End" (`58001d57` d80); (2) pass `locked={m.locked}` to torpor `<Card>` instances in `SeatArea.svelte` for both self and opponents (`fe7654d5` d236); (3) format `Choice::Slot` options with discipline icons/names in `interaction.ts` and `log.ts` and render effective `MinionView.disciplines` on `Card.svelte` and `LoupePanel.svelte` (`379c413e` d286); (4) label the `RightColumn.svelte` Pass button dynamically via `formatPassOption` when `Pass` carries a concrete effect (e.g. "Gain 1 pool", "Keep him in play") and surface `Decision.prompt` clearly on *Anarch Convert* entry (`58001d57` d174–d175); (5) surface `continue_action` (*Form of Mist*) in the Stage / center prompt instead of requiring a click on the acting vampire (`379c413e` d152), and shorten on-card contest option labels to concise "Contest: Pay" / "Contest: Yield" (`fe7654d5` d387); **Done when** Vitest tests cover all five fixes and `mise run web-check`, `mise run web-test`, and `mise run web-build` pass. Docs: `docs/web-ui.md`.
- **Bot v2 Stage 2 (`d22` → `p22`) `obs=6` frugal representation, distributional Critic & `T_SEAT` supervision, nudge-free `NashPG` training, `B4.1` politics, and depletion-aware `B5` search**: keep `vocab_mech_v5()` (`96d`) intact for `obs <= 5` and add `obs=6` `MECH_DIM = 108` + compile-time `mode_mech()` (`5,699 × 108`, indexed by `opt_ids[5]`, reusing `mech_proj` with `0` extra params), add `obs=6` `TableView` parity within existing `TOK_F = 64` (live action/block/symmetric combat scoreboard, `T_ACTION_CARD = 76`, live `T_MINION`/`T_SLOT`/`T_HAND` stats, Critic-only `turns_left` at `34..36`), pool `T_ASH` out of attention via packed `ash_ids: [B, A, 3]` (no `ash_f`) and inject frugal per-seat `SEAT_CTX` (`73d`, non-ash `Profile` fields separate from `PROFILE[21]`) + `observed_mech` (`108d`) + viewer `deck_mech` onto `T_SEAT[0..N]` (`glob = [ctx, mean(T_SEAT)]`, `ctx -> opt_q`, net `+0.5%` served Policy params), add `20–32`/game episode sidecar + training-only `T_SEAT` aux heads (`16.3K`: `40d` `opp_deck_mech`, `P(next_oust)`, distributional `(GW, VP)`, `8d` `opp_hand_belief`) and deck-aware distributional `Critic` (stripped on `.zvp` export), add per-agent `net_nudges` + `d22` precomputed-logit cross-obs distillation (`p21 + nudges -> obs=6` raw logits, `.zvp` nudge-free flag) + turn-clocked GAE, normalized entropy (`~0.30–0.40`), `AdamW`, masked label-smoothed / tapered winner-only BC, and hybrid snapshot + `NashPG` precomputed-EMA-KL league (`p21,p18` anchors), update boundary surfaces (`human.rs`, `policy_forward`, `assess.py`, `position.py`, `critic_obs`), fix `polices_table` & add vote-aware ally bribes in `crates/env/src/politics.rs`, and fix `crates/policy/src/search.rs` without-replacement sampling; **Done when** `mise run test`, `mise run lint-check`, Rust/Python `.zvp` parity (`train/tests/test_export.py`), mixed `obs=5`+`net_nudges` vs. `obs=6` nudge-free backward-compatibility tests, cross-obs `d22` distillation smoke test, and `train.value` offline probe tests all pass. Docs: `docs/bot-v2.md`, `DESIGN.md`.
