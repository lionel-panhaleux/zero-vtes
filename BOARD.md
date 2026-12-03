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

- **Fix referendum end outcome when the calling Methuselah ousts mid-referendum**: in `2fc8723f5db336c4` (`dec=183`), the caller self-ousted during `Business Pressure` and `crates/host/src/narrate.rs` emitted `ReferendumEnds { outcome: fails }` despite ~100–0 votes; verify the VTES ruling for a caller ousted during polling and emit the ruled outcome (`canceled`/aborted vs `fails`) consistently across `crates/engine/src/referendum.rs` and `crates/host/src/narrate.rs`. Done when a regression test covers caller oust mid-`Business Pressure` and `mise run test` passes. Docs: `docs/rules-qa.md` (if ruling added) or none.
- **Fix host `opportunities: false` filtering for `Eyes of Argus`, `The Coven`, `Dreams of the Sphinx`, and `Nakhthorheb`**: in `crates/host/src/session.rs`, stop pausing on unplayable/unneeded `Eyes of Argus` (`100680`) windows (`077123d9b5386b27` `dec=103–105`), prompt at the end of the predator's turn for unlocked `The Coven` (`100435`, `81dc3cdc8d90cce7` `dec=542`), prompt at unlock before `MasterPhase` for unlocked `Dreams of the Sphinx` (`100588`, `7f66d2d63166467c` `dec=237–238`), and prompt during own `MinionPhase` for locked `Nakhthorheb`'s unlock ability (`201033`, `7f66d2d63166467c` `dec=246`). Done when `crates/host` unit tests cover all four cases with `opportunities: false`, `docs/human-play.md` is updated, and `mise run test` passes. Docs: `docs/human-play.md`.
- **Auto-resolve or elide `Dragonbound` when the active seat controls 0 vampires in torpor**: in `b7b335c2b96c9c8f` (`dec=58`), `crates/engine/src/game.rs` (`discard_dues`, `Modifier::TorporPoolBurn`) queues `Dragonbound` (`100581`) and blocks discard phase even when the active seat has 0 vampires in torpor (`n = 0` in `crates/engine/src/plays/options.rs`); verify whether zero-torpor `Dragonbound` can be auto-resolved or elided without affecting discard-phase ordering and eliminate the zero-pay stop. Done when a regression test covers 0-torpor `Dragonbound` in discard phase without prompting and `mise run test` passes. Docs: `docs/human-play.md` or none.
- **Expose live `sect` on `MinionView` and ability-called `ReferendumView.card` in `crates/api` + `crates/host`**: `MinionView` omits live `sect` / `sect_override` (`7f66d2d63166467c` `dec=118`: `Anarch Convert` turning `Nakhthorheb` Anarch leaves no marker for clients), and `ReferendumView.card` in `crates/host/src/view.rs` only reads `action.card` (leaving `null` for ability-called political actions like `Fee Stake: Corte`, `7f66d2d63166467c` `dec=377`); expose live `sect` on `MinionView`, fall back `ReferendumView.card` to `action.source` on non-blood-hunt political actions, regenerate `schema.json`/`openapi.json`/`protocol.ts`, and render live gained-sect badges in `web/`. Done when protocol schemas/TS types are regenerated, host + web tests cover gained `Anarch` sect and `Fee Stake` referendum card, and `mise run test` passes. Docs: `docs/protocol.md`, `docs/web-ui.md`.
- **Stop the network bot from self-ousting on `Business Pressure`**: in `2fc8723f5db336c4` (`dec=147–181`), bot seats spammed `CastCardVote { favor: true }` during `PoolForVotesRound` on an already-passing vote until self-ousting; add margin/pool-burn awareness (in Bot v2 training or `crates/bot` inference). Done when replay evaluation on `2fc8723f5db336c4` confirms bots pass instead of burning pool on an already-decided vote or self-ousting, and `mise run test` passes. Docs: `docs/bot-v2.md` or none.
