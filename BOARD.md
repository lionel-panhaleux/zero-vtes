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

- **`p23` training pipeline upgrades and M6 `€0` ablations (logit bounds, HL-Gauss Critic, `p22` starts/BC, Option interaction, `piKL`, and depth)**: update `train/model.py`, `train/ppo.py`, and `train/league.py` to add soft logit capping (`C * tanh(z/C)`) + `logsumexp^2` z-loss (and soft-capped `p22` teacher logits during `d23` distillation so dead `-100` zones stay explorable), fix `norm_entropy` to divide by unmasked option count, switch the 11-bin VP distributional loss (Critic + Policy sidecar) to HL-Gauss and align main Critic updates with the distributional head, add `start_defender` alongside `start_winner` on `p22` human wins (locking a stratified 24-game held-out `p22` eval slice) plus rare-action BC upweighting (`diablerie`, opponent-card `burn`, `ActionState::Declined` bleed-mods), mix `vs_2v2` into `best.safetensors` selection, add archetype-stratified weak-deck dealing + `partner_rate` + periodic NashPG magnet option, and run controlled 200-iter M6 bench ablations (including wall & combo decks) on (a) Option interaction (none vs. DeepSets vs. 1-layer Option Self-Attention, coupled with BC `shown` masks), (b) `λ_turn 0.94` vs. `0.97` + HL-Gauss, (c) weighted BC + `--starts` vs. `+ piKL (π_human)`, and (d) `d=256, L=4` vs. zero-residual warm-started `L=6`. Done when new unit tests in `train/tests/` pass `mise run test`, `mise run lint-check` passes, and the M6 ablation verdict selecting the exact `p23` config is recorded in `docs/bot-v2.md`. Docs: `docs/bot-v2.md`.
- **Stage single-option inferior hand plays when the actor has the card's superior discipline (`Telepathic Misdirection` `[aus]` misfire + sibling multi-mode cards)**: in `web/src/lib/game/interaction.ts` (`finalizeNarrow`, `clickHandCard`, `computeInteraction`, `getHoverActionHint`) and `web/src/lib/game/session.svelte.ts`, when a hand click narrows to a single `play` option using an inferior discipline on a card that has a printed superior mode of that discipline and the actor holds it at superior, stage the anchored inferior mode pill (like `hand_strike`) instead of 1-click auto-submitting so players see only the inferior mode is legal in the current window (e.g. *Telepathic Misdirection* / *My Enemy's Enemy* / *Eagle's Sight* in `action_block`, *Swallowed by the Night*, *Govern the Unaligned*), while keeping inferior-only actors, superior plays, and single-mode cards 1-click. Done when `web/tests/` cover staging vs. 1-click auto-submit across *Telepathic Misdirection* and sibling multi-mode discipline cards, and `mise run web-check` and `mise run web-test` pass. Docs: `docs/web-ui.md`.
- **Cut `views: steps` event streams with a `TableView` at scene ends (gh #9)**: add an opt-in scene-end yield in `crates/engine` (off in training/fuzz/perft) and flush a `Message::Events` with its exact `TableView` in `crates/host` under `views: steps` immediately after `action_ends`, `combat_ends`, and `referendum_ends` whenever further events follow before the next decision or `over` (leaving `views: decisions` unchanged and preserving cuts in `join { after: 0 }` replays), and verify `web/` pacing and log handling against split scene-end frames. Done when host unit and sweep tests (`crates/host/tests/events.rs`) assert every `views: steps` scene-end cut carries a matching `TableView` both live and on `after: 0` replay, `mise run test`, `mise run lint-check`, `mise run web-check`, and `mise run web-test` pass. Docs: `docs/protocol.md`.
