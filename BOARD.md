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
- **Show the target vampire on `Rescue` (and other torpor-targeted) actions in the Stage panel and tabletop (demo game `cbbc815ef88d08cd`, `dec=296`)**: verify `ActionView.target` is populated for `Rescue` (and all minion-targeted actions whose target is in torpor) and ensure `web/` clearly names and highlights the torporized target during `action_block` and action resolution so the player always sees *who* is being rescued. Done when `crates/host` and `web/` Vitest tests cover torpor-targeted `Rescue` display, `mise run test` passes, and `scripts/harness.py stale main` is clean. Docs: `docs/web-ui.md` or none.
- **Stop `smart` mode from spamming wake prompts across irrelevant or repeated windows on an action (demo game `cbbc815ef88d08cd`, `dec=366`)**: audit `crates/engine/src/relevance.rs` (`wake_moment`, `wake_plays_after`, `wake_cancels`) and `crates/host/src/session.rs` so `prompt_mode: smart` does not repeatedly prompt wakes across `Open`/`Attempt`/stealth-bump windows on the same action (or on undirected predator/prey actions where waking cannot meaningfully block/react or the player already declined waking on that action). Done when boundary tests in `crates/engine/tests/mechanics/relevance.rs` and a replay check on `cbbc815ef88d08cd` confirm wake prompts only fire when relevant and without per-action spam, `mise run test` passes, and `scripts/harness.py stale main` is clean. Docs: `docs/engine.md`, `docs/human-play.md` or none.
