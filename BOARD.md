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

- **Implement p24 obs/mech tactical features and symmetric rare-action BC weighting**: add free-slot obs features from the 2026-12-25 served-p23 diagnostics (T_MINION M_WOKEN and M_HUNTS_TO_TORPOR, T_CONTEXT alive_seats and C_OWN_TURN, T_REFERENDUM viewer_voted_for/against, T_SEAT/SEAT_CTX self_unlock_drain, DrawCrypt ptr/flags, wake block-reach/margin), append normalized scalar magnitude columns (stealth, intercept, bleed-reduce, prevent, votes, combat damage) plus mandatory controller-upkeep (PoolToCounter) in mech.rs while keeping frozen columns 0..108 intact for obs <= 9 parity and exact step-0 warm-start, extend habits::is_rare_action symmetrically for premature Attempt bleed-mods, premature Open/Attempt vs. Declined bleed-reduction, redundant wakes, empty-unc DrawCrypt, and ActionWouldBeSuccessful ability passes, and verify on an M6 bench ablation. Done when backward-compatible implementation, Rust/Python parity tests, and M6 ablation verdict land in docs/bot-v2.md with mise run test green. Docs: docs/bot-v2.md
- **Fix political guardrail defects in `politics.rs` (lethal self-oust, over-voting, 3p snowballing, and `PoliticalReferendumPassed` riders)**: update `seat_favor`, `vote_mask`, `stake`/`pool_burn_on`, and `terms_mask` in `crates/env/src/politics.rs` so a seat always opposes a referendum that burns lethal pool from itself even when prey burns more, `vote_mask` never forces non-callers to cast additional free votes (or inflates non-vote polling wakes by masking `Pass`) once the referendum is already passing against all uncast opposition, 3-player `polices_table` / `seat_favor` never forces a predator to vote for a 1-VP snowballing prey's vote, `stake`/`pool_burn_on` account for AST-derived `Hook::PoliticalReferendumPassed` pool burns (*Lutz von Hohenzollern* and siblings), and `terms_mask` audits optional opponent-harm targets (*Cold War* Cardinal location pick and siblings). Done when `crates/env` unit tests cover each case, `1v3`/`2v2` eval shows no regression on `served-p23`, and `mise run test` passes. Docs: docs/bot-v2.md
- **Audit and tighten third-party `stealth_strippable` in bot block reachability**: measure how often human winners vs. `served-p23` declare blocks that only pass `Engine::block_can_reach` via speculative third-party hidden-hand stealth strips, split bot block-reachability masking (`zvtes_policy::reachable_blocks` and `O7_BLOCK_REACHES`) to require own-hand or in-play reachability while keeping `Engine::block_can_reach` compatible with pre-`73.8` replay, and verify no regression on `replay` tests and `1v3`/`2v2` evals. Done when the corpus numbers, split implementation, replay verification, and eval verdict land in `docs/bot-v2.md` with `mise run test` green. Docs: docs/bot-v2.md, docs/engine.md
- **Quantify and triage post-playtest `served-p23` waste modes and align `play xray` polarity flags**: measure frequency in `served-p23` self-play vs. the human-winner corpus for duplicate-unique uncontrolled investment (*Zillah's Valley* and transfers), same-turn `+1/-1` influence transfer oscillation, full-blood *The Coven* `UnlockAbilities` activations, self-harming zero-cost `DiscardPhase` Events (*The Bitter and Sweet Story*) and optional upkeep/ally-fetch pool burns into lethal range, and voluntary *Infernal* unlocks into mandatory unlock-phase self-ousts (verifying `seat_unlock_drain` honors rider `requires` for *Judgment: Camarilla Segregation*), record concrete `p24` action verdicts in `docs/bot-v2.md` §7.7, and align `play xray`'s `target_polarity_anomaly` with `obs=9` AST polarity so hostile contracts like *Dirty Contract* are flagged. Done when the diagnostic table and `p24` verdicts land in `docs/bot-v2.md` and `play xray` flags hostile-contract self-targeting with `mise run test` green. Docs: docs/bot-v2.md

