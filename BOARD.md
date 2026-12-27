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

- **Defer environmental and retainer combat damage to normal strike resolution**: ensure environmental damage (Groaning Corpse, Carrion Crows, and siblings) and retainer damage never resolve during a first-strike pass when first strike ends combat (RTR 19941109, PIB 20140324, ANK 20200422). Done when boundary tests cover first-strike torpor/burn stopping environmental and retainer damage (and normal pass still applying them when both survive) and all engine/lint/golden gates pass. Docs: docs/engine.md.
- **Land remaining p24 dominated-play guardrails, V8 un-aliasing, and rare-action BC weighting**: guard full-blood pure BloodToTarget abilities (The Coven), voluntary immediate/same-phase lethal UnlockInfernal and optional lethal upkeep pool burns (Spectral Servitor), and same-slot +1/-1 influence oscillation; un-alias UnlockInfernal and populate pool-cost/card pointers on BurnPool, PayToCancel, and PayContest in V8; and add dup-only uncontrolled investments and discard-phase Events to symmetric rare-action BC. Done when boundary tests, V7->V8 zero-diff warm-start and Rust/Python export parity tests, and lint gates pass. Docs: docs/bot-v2.md, DESIGN.md.
- **Profile and optimize the M6 MLX training loop before p24**: profile rollout and update bottlenecks on M6 and ship measured speedups (skipping non-learner critic encoding/packing, batching independent GPU forwards and minibatch updates to cut sync barriers, bfloat16 aggregation/pooling, skipping option scoring in sidecar aux, token+option minibatch bucketing, bounded Metal cache limit, and M6 batch geometry), keeping only changes that improve wall-clock with parity tests. Done when controlled M6 benchmarks record the net speedup in docs and all pytest/Rust gates pass. Docs: docs/bot-v2.md, DESIGN.md.
- **Prepare p24 training launch assets and launcher script**: lock a p23 human-win holdout alongside p22-holdout, refresh the weak-deck list from served-p23.decks.json, update BC opponent weights and human-win starts for p23, verify clean replay across the human corpus, and add the two-phase p24 M6 launcher script. Done when the launcher dry-runs cleanly, replay verification reports zero unexpected stops, and training tests pass. Docs: docs/bot-v2.md.
