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

- **Fix unplayable *Regarhagan's Hold* (`Window::UnlockPhaseAny` hand plays never polled) and guard all mode windows**: poll `play_options` for `Window::UnlockPhaseAny` alongside `ability_options` in the unlock-phase impulse window (including elision and `PromptMode::Smart` checks), audit every `CardDef` mode and ability window across the pool so no other out-of-turn or special-window card is silently unpolled, and add a lint test enforcing that every declared mode window has an engine dispatch site. **Done when**: engine integration tests cover playing *Regarhagan's Hold* from hand during another Methuselah's unlock phase (and rejecting own-turn / empty-ash plays) under both `All` and `Smart` prompt modes, the window-dispatch lint test passes, and `mise run test` + `mise run lint-check` + `mise run stale` are green. Docs: none.
- **Surface the played card's target and announced terms in `card_as_played` cancel windows**: expose the in-flight card's source, target (minion, seat, card in play, or uncontrolled slot), mode disciplines, and announced play terms (e.g. *Hand Contract*'s target + chosen vampire, *Villein*'s X blood) on `card_as_played` decisions (reusing `Decision.source`/`about` or adding strictly additive `3.x` wire fields if needed), and display them on the `AS PLAYED` tabletop stage card, prompt, and target highlight in `zvtes-web` across all five locales (`en`, `fr`, `es`, `pt-BR`, `it`) alongside `crates/text` parity. **Done when**: `crates/host` and `web/tests/` cover targeted and terms-bearing cancelable plays (including *Hand Contract* countered by *Wash*), `mise run schema-check` passes, and `mise run test` + `mise run lint-check` + `mise run stale` are green. Docs: `docs/protocol.md`, `docs/web-ui.md` (plus `CHANGELOG.md` if `crates/api` bumps).

