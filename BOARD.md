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

- **Fix `Powerbase: Los Angeles` Anarch-card labeling (`Galaric's Legacy`) and table-wide unlock prompt (#4)**: Update `scripts/gen_library.py` (`RequiresAnarch` / `MakesAnarch`) after auditing every library card in KRCG `vtes.json` that requires an Anarch/Baron or makes a vampire Anarch (fixing `Galaric's Legacy`'s *"to make them Anarch"*), regenerate `crates/engine/src/library.rs`, verify first-discard `Powerbase: Los Angeles` unlock behavior across discard orders and replacement/toll edge cases, and fix stale `"of yours"` wording in `crates/text/src/prompt.rs` and `web/src/lib/game/interaction.ts` for table-wide `unlock_anarch`. Done when unit tests cover `Galaric's Legacy` and first-discard `Powerbase: Los Angeles` unlocks and `mise run test` is clean. Docs: none.
