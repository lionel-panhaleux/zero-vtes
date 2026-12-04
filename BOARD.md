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

- **Collapse `ActionState::AfterCombat` into `ActionState::AfterResolution`**: remove the separate sequential post-combat window so that once all queued combats (`Psyche!`, `Coordinate Attacks`, `Follow the Alpha`, `Illusions of the Kindred`, `Blissful Agony`, `Hedonism`, `Siren's Lure`) finish, a single `ActionAfterResolution` window opens for all post-combat / post-block-resolution plays (`Cats' Guidance [ani]`, `Forced Vigilance [for]`, `Truth in Darkness [OBL]`, `Extortion`, `Cedric`, `Xian Quan`, `Monster`, `Gold Pan Dan`, `Ian Carfax`, `Valerie Diaz`, `Bravo`, `Provision of the Silsila`, `Cardinal Sin: Insubordination`, `Cagliostro`, `Transfusion`, `Marthe Dizier` keeping `ActionQueuedCombat`), all 6 continuations (`Form of Mist [PRO]`, `Torrent [CEL]`, `Shadow Boxing [OBF][POT]`, `Ambulance`, `Go-getter [OBF]`, `Momentary Delay`), and non-combat combat-starters (`Hidden Lurker`, `Fast Reaction`, `The Status Perfectus`, `Pocket Out of Time [TEM]`, plus `Marie-Pierre` per `ANK 20221202` / `vekn-80176`), starting their new combat immediately on play (dropping unused continuations per `LSJ 19980109` and reopening `ActionAfterResolution` afterward, like `The Guardian`) while keeping `ActionState::QueuedCombat` between chained combats (`Obedience`, `Marthe Dizier`; `ANK 20250613`, `ANK 20250716`, `ANK 20251201`). Done when `ActionState::AfterCombat` and `Window::ActionAfterCombat` are removed, regression tests cover free ordering across formerly split pairs (`Extortion`/`Cats' Guidance`/`Monster`/`Provision of the Silsila`/`Bravo` with `Freak Drive`/`Perfectionist`/`Daring the Dawn`/`Go-getter`/`Momentary Delay`) and immediate combat entry for `Hidden Lurker`/`Fast Reaction` blocking subsequent `Cats' Guidance` until after that combat (`ANK 20221202`), and `scripts/window_matrix.py --check`, `scripts/rulings_v5.py --check`, `scripts/digest_index.py --check`, `mise run defs-check`, `mise run lint-check`, and `mise run test` all pass. Docs: `docs/rules-qa.md`, `docs/rules-digest.md`, `docs/engine.md`, `DESIGN.md`.
- **Auto-resolve or elide `Dragonbound` when the active seat controls 0 vampires in torpor**: in `b7b335c2b96c9c8f` (`dec=58`), `crates/engine/src/game.rs` (`discard_dues`, `Modifier::TorporPoolBurn`) queues `Dragonbound` (`100581`) and blocks discard phase even when the active seat has 0 vampires in torpor (`n = 0` in `crates/engine/src/plays/options.rs`); verify whether zero-torpor `Dragonbound` can be auto-resolved or elided without affecting discard-phase ordering and eliminate the zero-pay stop. Done when a regression test covers 0-torpor `Dragonbound` in discard phase without prompting and `mise run test` passes. Docs: `docs/human-play.md` or none.
- **Expose live `sect` on `MinionView` and ability-called `ReferendumView.card` in `crates/api` + `crates/host`**: `MinionView` omits live `sect` / `sect_override` (`7f66d2d63166467c` `dec=118`: `Anarch Convert` turning `Nakhthorheb` Anarch leaves no marker for clients), and `ReferendumView.card` in `crates/host/src/view.rs` only reads `action.card` (leaving `null` for ability-called political actions like `Fee Stake: Corte`, `7f66d2d63166467c` `dec=377`); expose live `sect` on `MinionView`, fall back `ReferendumView.card` to `action.source` on non-blood-hunt political actions, regenerate `schema.json`/`openapi.json`/`protocol.ts`, and render live gained-sect badges in `web/`. Done when protocol schemas/TS types are regenerated, host + web tests cover gained `Anarch` sect and `Fee Stake` referendum card, and `mise run test` passes. Docs: `docs/protocol.md`, `docs/web-ui.md`.
- **Stop the network bot from self-ousting on `Business Pressure`**: in `2fc8723f5db336c4` (`dec=147–181`), bot seats spammed `CastCardVote { favor: true }` during `PoolForVotesRound` on an already-passing vote until self-ousting; add margin/pool-burn awareness (in Bot v2 training or `crates/bot` inference). Done when replay evaluation on `2fc8723f5db336c4` confirms bots pass instead of burning pool on an already-decided vote or self-ousting, and `mise run test` passes. Docs: `docs/bot-v2.md` or none.
