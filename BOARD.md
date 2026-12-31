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

- **Specific localized unavailable-play explanations under the Loupe**: Extend `Decision.unplayable` with a strictly additive, non-over-engineered structured condition/detail schema covering all referendum-term feasibility failures (e.g. *Camarilla's Iron Fist* / *Kine Resources Contested* in a 2-player duel, *Parity Shift* when no Methuselah has more pool, Edge/VP/capacity/unchosen/ash/contest terms), all play-mode term failures (equip/employ from hand, paired/second targets, uncontrolled/ash picks), a broad audit of high-frequency hand-card actor/table requirements (sect, title, clan, path, minion kind, capacity, blood, Edge, Gehenna, action/combat/window state, copy/turn limits) and target-kind/filter availability, plus staged-minion mismatches (hovering a hand card while a minion is staged explains why it is globally unplayable or why that staged minion cannot play it) and in-play active-ability unavailability (hovering an own in-play card with a printed ability in the current window explains why the ability cannot be used right now, e.g. locked, already used, missing requirement/cost/target, quiet at rest); fix diagnosis priority so shallower missing actor traits report before downstream term failures, allow muted Loupe hover hints to wrap cleanly without truncation, and add idiomatic translations across all five locales (`en`, `fr`, `es`, `it`, `pt-BR`) with clean generic fallback for rare one-offs. Done when engine/host tests cover *Camarilla's Iron Fist* in a duel, *Parity Shift* with no richer Methuselah (and without a Prince/Justicar), staged-minion mismatches, in-play ability blocks, and a representative sweep of audited requirement/target/referendum failures, `scripts/schema_compat.py --check` passes as an additive `3.x` bump, web/i18n tests verify Loupe hover rendering across all five locales, and `mise run test` + `mise run lint-check` are green. Docs: `docs/protocol.md`, `docs/engine.md`, `docs/web-ui.md`, `CHANGELOG.md`.

