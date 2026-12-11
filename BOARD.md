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

- **Display Priscus ballots clearly and fix live referendum tally (`b1268dd2eec71817` dec 63)**: Switch `ReferendumView.votes_for`/`votes_against` in `crates/host/src/view.rs` to `r.tally(&e.state)` (including the 3-vote Prisci block, doubled votes, ignored/corrupted casts, and coalition withdrawals), add additive Prisci ballot fields (`ReferendumView.ballots_for`/`ballots_against`, `Vote.ballots`, `VoteTotals.ballots_favor`/`ballots_against` — offering `Decision.votes` even for a 0-vote Priscus or untitled vampire with printed ballots) with a minor protocol bump (`3.10.0`), and surface vote + Priscus ballot counts and the Prisci sub-referendum tally (`+3` block) in `zvtes-web` (`StagePanel.svelte`, `interaction.ts`, and `log.ts`) while auditing sibling vote options and modifiers (`cast_votes`, `cast_card_vote`, `cast_edge`, `cast_granted_votes`, Business Pressure, `Igoli's Loyalty`, and untitled printed ballots); Done when host tests cover `ReferendumView` tally/ballots and `VoteTotals` for Prisci and audited siblings, Vitest tests cover the `zvtes-web` display and log formatting, and `mise run schema-check` and `mise run test` are clean. Docs: `docs/protocol.md`, `CHANGELOG.md`, `docs/web-ui.md`.
