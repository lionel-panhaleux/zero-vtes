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

- **Fix standing-threat removal signals and training hooks (`p25` / `obs::Version::V9`)**: Keep `V8` frozen for `runs/served-p24.zvp` and add `V9` so bots recognize and remove predator/table standing threats (*Creeping Sabotage*, *Army of Rats*, *Smiling Jack*, *Constant Revolution*, *Anarch Revolt*, *Powerbases*, and siblings): populate `target_seat` (`O7_TARGET_*`, `O8_TARGET_*`) and AST hostile polarity (`M_TARGET_HOSTILE`, `O8_POLARITY_*`) on card-granted `BurnCard`, `StealCard`, and `BURN_THIS_CARD` referendum abilities; expose live per-card unlock-phase pool drain against the deciding seat on `T_CARD` tokens (and include card pool-burn riders in `mode_mech` for burn abilities where clean); extend `habits::Habit::Burn` and `habits::is_rare_action` to cover `BURN_THIS_CARD` referendums (*Anarch Revolt* and siblings) and make the training `Habit::Burn` policy threat-aware (prioritizing cards draining the seat or controlled by its predator rather than burning harmless cards); audit whether AST-derived strictly-dominated self-burns of prey-only cards (*Creeping Sabotage*, *Army of Rats*) belong in `chores::mask` (`board/p25-standing-threat-removal.md`). Done when unit tests cover `V9` target-seat/polarity/per-card drain, `V8` bit-identity on `served-p24`, step-0 warm-start equivalence from `runs/served-p24.safetensors`, Rust/Python `.zvp` parity, and `BURN_THIS_CARD` rare-action/habit behavior, with `mise run test`, `mise run lint-check`, and `mise run stale` green. Docs: docs/bot-v2.md, DESIGN.md.


