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

- **Burn `Powerbase: Barranquilla` immediately when empty and fix `[LSJ 20050105-1]` (`b792a3c3e6f95dda` #786)**: remove `Powerbase: Barranquilla`'s `Hook::UnlockPhaseEnd` rider and delete the single-tenant `burns_empty_at_unlock_phase_end` / `empty_check_at_phase_end` helpers so it burns immediately via `BurnSelfWithoutCounters` / `burn_if_emptied` when its last counter is removed (unlock ability or external effects like `Goth Band`) or when played with `X = 0` (allow playing it with no ready Sabbat vampire per `[LSJ 20050105-1]`); offer an unlocked `Church of the Order of St. Blaise` to add 1 counter before any counter-using location burns for having 0 counters; update `church_of_st_blaise_saves_an_emptied_barranquilla` and `guardian_ghoul_offered_when_goth_band_empties_a_powerbase`; and audit all sibling `"burn if/when no counters/blood"` cards (`Powerbase: Mexico City`, `Powerbase: New York`, `Secret Horde`, investments, etc.) for consistent immediate zero-counter burning and `Church` / `Guardian Ghoul` interplay. Done when `burns_empty_at_unlock_phase_end` and `empty_check_at_phase_end` are gone, Barranquilla burns immediately on empty (including `X = 0` entry and `Goth Band` raid) with `Church of the Order of St. Blaise` able to save it first, `data/defs.json` is regenerated, and `mise run test` and `mise run stale` pass. Docs: `docs/engine.md`.
