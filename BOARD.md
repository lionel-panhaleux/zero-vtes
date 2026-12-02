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

- **Fix `Kindred Spirits` (`Effect::PoolIfSuccessful`) paying pool on a 0-bleed**: in `7f82f762d989c2b5` (`dec=394`), `Kindred Spirits` paid 1 pool when `Visions of Zapathasura` reduced the bleed to 0 because `crates/engine/src/actions/effects.rs` adds `Effect::PoolIfSuccessful(n)` to `a.pool_if_successful` (action success) in addition to `declare.rs` copying it into `a.bleed_pool_if_successful` (bleed >= 1); audit all `Effect::PoolIfSuccessful` tenants (`Kindred Spirits`, `I am Legion`, etc.) and separate action-success vs bleed-success pool gain cleanly. Done when engine tests verify `Kindred Spirits` pays 0 on a 0-bleed and exactly 1 on a >= 1 bleed while action-success tenants remain intact, and `mise run test` passes. Docs: none.
- **Fix referendum end outcome when the calling Methuselah ousts mid-referendum**: in `2fc8723f5db336c4` (`dec=183`), the caller self-ousted during `Business Pressure` and `crates/host/src/narrate.rs` emitted `ReferendumEnds { outcome: fails }` despite ~100–0 votes; verify the VTES ruling for a caller ousted during polling and emit the ruled outcome (`canceled`/aborted vs `fails`) consistently across `crates/engine/src/referendum.rs` and `crates/host/src/narrate.rs`. Done when a regression test covers caller oust mid-`Business Pressure` and `mise run test` passes. Docs: `docs/rules-qa.md` (if ruling added) or none.
- **Fix host `opportunities: false` filtering for `Eyes of Argus` and `The Coven`**: stop pausing on unplayable/unneeded `Eyes of Argus` (`100680`) windows (`077123d9b5386b27` `dec=103–105`) and prompt at the end of the predator's turn when an unlocked `The Coven` (`100435`) can lock for +2 blood before the seat's unlock phase (`81dc3cdc8d90cce7` `dec=542`) in `crates/host/src/session.rs`. Done when `crates/host` unit tests cover both cases with `opportunities: false`, `docs/human-play.md` is updated, and `mise run test` passes. Docs: `docs/human-play.md`.
- **Stop the network bot from self-ousting on `Business Pressure`**: in `2fc8723f5db336c4` (`dec=147–181`), bot seats spammed `CastCardVote { favor: true }` during `PoolForVotesRound` on an already-passing vote until self-ousting; add margin/pool-burn awareness (in Bot v2 training or `crates/bot` inference). Done when replay evaluation on `2fc8723f5db336c4` confirms bots pass instead of burning pool on an already-decided vote or self-ousting, and `mise run test` passes. Docs: `docs/bot-v2.md` or none.
