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

- **Quantify and fix target-polarity blindness on targeted masters and combat prevention**: audit wrong-polarity targeting across served-p23 self-play and the human-winner corpus (hostile curses/burns placed on own minions, beneficial skill cards/buffs/prevention played on opponents, e.g. Fame, Discipline skill cards, Martyr's Resilience), add target-polarity features to the observation/mechanic encoding for p24 without per-card masks, and verify on an M6 bench ablation. Done when the diagnostic counts, feature implementation with backward-compatible loading, and M6 ablation verdict land with all tests green. Docs: docs/bot-v2.md
- **Add strictly-dominated agent chores and vote-consistency guardrails**: in crates/policy/src/chores.rs, withhold AST-strictly-dominated same-cost inferior Choice::Play modes (excluding BleedMod upgrades and paid-cost riders) and plain own-minion Rescue when blood == 0 && !v.locked && st.hunts_to_torpor(t).is_some() && st.rescue_discount(acting, t).1 == 0 and another option exists; in crates/env/src/politics.rs::vote_mask, lock already-committed seats in unmasked referendums against opposite-side votes while keeping Pass open; in crates/env/src/habits.rs, exclude that same futile rescue predicate from forced Habit::Rescue in +habits opponents (engine legality rules-qa 17.4 untouched). Done when boundary unit tests (including non-dominated exclusions, locked/Saulot's Healing Touch rescue exclusions, and legal_view parity), docs/bot-v2.md update, and mise run test are green. Docs: docs/bot-v2.md
- **Implement p24 obs/mech tactical features and symmetric rare-action BC weighting**: add free-slot obs features from the 2026-12-25 served-p23 diagnostics (T_MINION M_WOKEN and M_HUNTS_TO_TORPOR, T_CONTEXT alive_seats and C_OWN_TURN, T_REFERENDUM viewer_voted_for/against, T_SEAT/SEAT_CTX self_unlock_drain, DrawCrypt ptr/flags, wake block-reach/margin), append normalized scalar magnitude columns (stealth, intercept, bleed-reduce, prevent, votes, combat damage) plus mandatory controller-upkeep (PoolToCounter) in mech.rs while keeping frozen columns 0..108 intact for obs <= 9 parity and exact step-0 warm-start, extend habits::is_rare_action symmetrically for premature Attempt bleed-mods, premature Open/Attempt vs. Declined bleed-reduction, redundant wakes, empty-unc DrawCrypt, and ActionWouldBeSuccessful ability passes, and verify on an M6 bench ablation. Done when backward-compatible implementation, Rust/Python parity tests, and M6 ablation verdict land in docs/bot-v2.md with mise run test green. Docs: docs/bot-v2.md

