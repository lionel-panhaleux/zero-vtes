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

- **Fix split-mode discipline blood discounts (*The Path of Paradox*, *Karavalanisha Vrana*, and siblings)**: map play mode through `cards::library_mode` in `GameState::unconditional_cost_off` so `ClanDisciplineBloodOff` and `HostDisciplineBloodOff` read the played printed line's discipline tags on multi-mode cards (*Fata Morgana*, *Sensory Deprivation*, *Mirror's Visage*, and non-identity `lines` cards); audit every printed-mode index and cost-reduction reader across engine/host/env and add a lint guard against raw `lib.modes` indexing. Done when regression tests cover both clan and host discipline discounts on split-mode cards (including `mode >= lib.modes.len()` and `lines[mode] != mode`), the lint check catches raw indexing, and `mise run test`, `mise run lint-check`, and `mise run stale` pass. Docs: none (restores existing spec §1.12.2 discount behavior with no rule, protocol, or UI change).
