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

- **Fix unplayable *Regarhagan's Hold* (`Window::UnlockPhaseAny` hand plays never polled) and guard all mode and ability windows**: poll `play_options` for `Window::UnlockPhaseAny` alongside `ability_options` in the unlock-phase impulse window (reported in game `b-acbd1718ef1b0cd6`, decision 624; check elision, `PromptMode::Smart`, and `zvtes-web` hand-play flow in `unlock_abilities`), audit every `CardDef` mode and ability window across the pool (including sibling Hold cards and out-of-turn masters) so no other special-window card or ability is silently unpolled, and add a lint test enforcing that every declared mode window has a `play_options` dispatch site and every declared ability window has an `ability_options` dispatch site. **Done when**: engine integration tests cover playing *Regarhagan's Hold* from hand during another Methuselah's unlock phase (and rejecting own-turn, empty reaction ash heap, duplicate Hold on the same Methuselah, and second out-of-turn master plays, while consuming the next master phase action) under both `All` and `Smart` prompt modes, `zvtes-web` handling of hand plays in `unlock_abilities` is verified, the window-dispatch lint test passes, and `mise run test` + `mise run lint-check` + `mise run stale` are green. Docs: none.
- **Surface the played card's target and announced terms in `card_as_played` cancel windows**: expose the in-flight card's source, target (minion, seat, card in play, or uncontrolled slot), mode disciplines, and announced play terms (e.g. *Hand Contract*'s target + chosen vampire, *Villein*'s X blood) on `card_as_played` decisions (reusing `Decision.source`/`about` or adding strictly additive `3.x` wire fields if needed), and display them on the `AS PLAYED` tabletop stage card, prompt, and target highlight in `zvtes-web` across all five locales (`en`, `fr`, `es`, `pt-BR`, `it`) alongside `crates/text` parity. **Done when**: `crates/host` and `web/tests/` cover targeted and terms-bearing cancelable plays (including *Hand Contract* countered by *Wash*), `mise run schema-check` passes, and `mise run test` + `mise run lint-check` + `mise run stale` are green. Docs: `docs/protocol.md`, `docs/web-ui.md` (plus `CHANGELOG.md` if `crates/api` bumps).
- **Diagnose `served-p23` policy failure modes (`DrawCrypt` blindness, suicidal *Smiling Jack*, heads-up passivity, and mis-timed modifiers/wakes)**: run a targeted diagnostic over `runs/served-p23.zvp` self-play and held-out human games quantifying (1) `DrawCrypt` rate when a seat has 0 ready and 0 uncontrolled vampires with `>= 4` transfers and spare pool, (2) *Smiling Jack, The Anarch* play rate at `<= 6` pool or under net pool drain, (3) zero-action minion-phase pass rate in heads-up / lethal-drain endgames with unlocked minions, and (4) zero-stealth bleed modifiers played into active blocks and redundant *On the Qui Vive* wakes, then record the measured baseline and `p24` remediation recommendations (reward shaping, exploration/BC weighting, or `obs` features) in `docs/bot-v2.md`. **Done when**: measured rates for all four failure modes across `served-p23` evals and `p24` action verdicts are recorded in `docs/bot-v2.md` and `mise run stale` is green. Docs: `docs/bot-v2.md`.

