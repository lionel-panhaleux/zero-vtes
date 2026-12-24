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

- **Debias the omniscient Critic via perspective randomization, quarter-stratified in-loop sidecar, and `time_limits=(65,100)`**: randomize `encode_critic`'s `viewer` across live seats `0..N-1` on sidecar snapshots to eliminate `p23`'s `+7.6pp` `rel=0` GW bias, quarter-stratify the sidecar reservoir, fold sidecar Critic updates into the main epoch loop (removing post-epoch `update_sidecar` MC jerk), widen `GamePool` `time_limits` to `(65, 100)` so 100-turn human games are in-distribution, and test mixing non-holdout human-record outcomes on M6 (keep only if it improves held-out human + self-play $R^2$). **Done when**: `train.position` on M6 confirms `rel=0` vs `r>0` GW bias is eliminated and human Q1/Q2 $R^2$ improves over `p23` (`-0.066 / -0.087`), `uv run pytest train/tests/` passes, and `mise run lint-check` + `mise run stale` are green. Docs: `docs/bot-v2.md`.
- **Add `obs=8` asymmetric entity pointers (`tok_ptr_a`/`tok_ptr_b`, `host_agg`), `T_MINION` combatant-side flags, and `obs.rs` event/playability fixes**: split symmetric `tok_ptr(ids[2] + ids[3])` into separate `tok_ptr_a`/`tok_ptr_b` projections and add zero-init pre-trunk `host_agg` (`T_CARD -> host T_MINION`) in `train/model.py` and `crates/policy/src/lib.rs` (breaking 1-WL equipment/curse isomorphism and actor/target collapse while warm-starting identically from `p23`); under `obs::Version::V8`, populate `M8_IS_SIDE0`, `M8_IS_SIDE1`, and `M8_ATTACHMENT_COUNT` in free `T_MINION` `tok_f[10..13]` slots (`TOK_F = 72` unchanged), fix `T_EVENT` `UseAbility` card-source overwrite (`obs.rs:856`), and tighten `hand_playability` checks for pool/ready-minion/mode requirements. **Done when**: `test_export.py` confirms `<= 2e-4` Rust/Python parity and exact `p23` step-0 warm-start, a 200-iter M6 bench records the `obs=8` vs `obs=7` delta in `docs/bot-v2.md` within `< 0.5 ms` CPU cost, and `mise run test` + `uv run pytest train/tests/` + `mise run lint-check` + `mise run stale` are green. Docs: `docs/bot-v2.md`.
- **Persist FrontDoor table size (`4`/`5` players) in `localStorage`**: store `seatCount` in `web/src/components/frontdoor/FrontDoor.svelte` alongside `botPool` and `autoFullscreen` (`zvtes.web.seatCount`) so starting a new game keeps the player's last table size. **Done when**: `FrontDoor.svelte` restores `4` or `5` from `localStorage` (falling back to `4` on missing/invalid values), a Vitest unit test covers persistence, and `mise run web-check` + `mise run web-test` + `mise run lint-check` + `mise run stale` are green. Docs: none.
- **Unified live-override styling on `CardFace` (`capacity`, `disciplines`, recruited ally/retainer version & stats) + fix spurious `no strike` log**: add optional additive fields on `MinionView` (live base `strength`/`bleed` when differing from printed, plus recruited `mode` on `MinionView`/`InPlayView` for multi-level allies and retainers; protocol `3.15.0`), give all dynamic `CardFace` overrides one consistent warm-amber (`#f2b950`) cue — tinted numeral + printed-vs-live tooltip for modified capacity, existing amber halo + tooltip for gained/upgraded disciplines, and Loupe-only active-mode hairline/inactive-line muting plus inline dark-amber overridden `strength`/`bleed` (zero extra tabletop badges) — and fix the spurious `strikes: no strike` event emitted after a resolved hand strike (`b-c8b69d65f0983a5a` `d=537`). **Done when**: `mise run schema-check` passes on the additive bump, unit tests in `crates/host`, `sdk/card`, and `web/tests/` cover the narration fix and live-override cues (including `[ANI]` *Underbridge Stray* and modified capacity), and `mise run test` + `mise run lint-check` + `mise run stale` are green. Docs: `docs/protocol.md`, `CHANGELOG.md`, `docs/web-ui.md`.
- **Render tabletop counter badges on minion cards for Nightmare and other counted `MinionView.markers`**: in `web/src/components/cards/Card.svelte`, surface counted minion markers (`nightmare`, `corruption`, `hostage`, `torture`, `pact`, `taint`, `burn_counters`, `seduction_counters`, etc. — currently Loupe-only) as compact tabletop badge(s) visually distinct from `.live-blood` with localized hover tooltips, keeping the layout uncluttered across tabletop sizes. **Done when**: Vitest tests cover tabletop rendering and tooltips for Nightmare and sibling counted minion markers without overlapping `.live-blood`, and `mise run web-check` + `mise run web-test` + `mise run lint-check` + `mise run stale` are green. Docs: `docs/web-ui.md`.
