---
name: engine-review
description: >-
  Review a change to the zero-vtes game engine before it is committed: run on
  every diff touching crates/engine/src (cards included, generated tables
  excluded). Checks mechanism reuse, ruling satisfaction, card data in
  definitions, live reads, and the comment policy. Use when finishing engine
  work or reviewing an engine diff.
---

# Engine review

The engine stays tight only if every change is checked against it as a whole.
The compiler and definition-walking tests catch mechanical rules
(`docs/engine.md` §3); this checklist covers what needs judgement. It is not
adversarial: "clean, nothing to change" is a normal outcome.

## When and how

Run before landing any change under `crates/engine/src` except the generated
`crypt.rs`, `library.rs`, `twda.rs`:

1. Complete code, tests, `data/rulings-v5.csv`, `docs/rules-qa.md`, and fast
   targeted checks (touched engine/host test targets, `mise run lint-check`,
   and `mise run stale`) first.
2. Spawn the fresh-context `reviewer` subagent (`/ship` step 4) and include the
   engine checklist below alongside the diff, `docs/`, and the board line.
3. Address every **blocking** and **advisory** finding in the change (scope
   grows to take adjacent fixes; only genuinely separable work outside the
   line goes through `/intake`), re-running fast targeted checks and `reviewer`
   after blocking fixes, and record `Friction: review — …` trailers.
4. Once `reviewer` approves, run the full `mise run test` and `mise run stale`
   once before committing (`/ship` step 5).

## Engine checklist for `reviewer`

Read `AGENTS.md`, `docs/engine.md` (§2–5 whole, plus §6 for each touched
mechanism), and any cited `rules-qa` items and `data/rulings-v5.csv` rows. For
each card added or modified, read its definition, its KRCG rulings, and its
`../vtes-advanced-rules` entry:

1. **Reuse.** Every new `Effect`, `Requirement`, `Hook`, `Modifier`,
   `Interrupt`, or engine function: can an existing primitive or parameter
   express it (`cards/families.rs`, `cards/slots.rs`)? Two copies of one body
   are a finding; two variants that look alike for distinct rules reasons carry
   a one-line trap comment stating why.
2. **Data in definitions.** Card-printed numbers, names, clans, and Disciplines
   live in `cards/defs/` / `cards/vampires/`, never in engine code
   (`tests/lint.rs`). Every vampire carries all its text.
3. **Rulings.** Every ruling on touched cards (KRCG ledger, `rules-qa`,
   advanced rules) holds and is backed by a test where required; default
   readings apply; unsettled readings are recorded in a new `rules-qa` batch.
4. **Live reads and legality.** Conditions read live, never snapshotted; only
   illegal targets masked, legal no-ops kept (`rules-qa 17.4`, exception
   `122.215`); masks generated from definitions, never hand-written.
5. **Placement.** "Put this card on … / in play" uses `place_now` (`place_held`
   only when already in the ash heap); tests assert `!effect_only` and absence
   from the ash heap.
6. **Riders and abilities.** Riders fire through `fired_riders` /
   `printed_riders`; abilities go through `ability_gate`; delays through
   `Held`/`Release` or `Seat::timed` / `Minion::timed`.
7. **Tests and goldens.** Every behavior change has a boundary test failing
   without it; regressions outside the ledger stay out of `tests/rulings.rs`;
   fuzz/perft goldens move only with a stated behavioral reason.
8. **Comments** (`docs/engine.md` §5). Card text on definitions, ruling
   citations (RD dates and `vtes-advanced-rules` § first, including
   general-principle rulings across cards, then `rules-qa N.M`), 1–2 line docs
   on non-obvious variants, one-line traps; zero card-by-card lists or
   mechanism narration in core code.
9. **Guide, host, and web client surface.** Mechanism additions/changes update
   `docs/engine.md`; player-visible `Effect` variants map in
   `crates/host/src/effects.rs`; `Choice` order/variants stay stable or state
   their `obs` / `host` / `text` impact; any added or altered `Purpose`,
   `Window`, `OptionKind`, `EffectKind`, `EventKind`, `About.detail`, or
   player-visible decision flow is verified and adapted in `web/`
   (`web/src/lib/game/interaction.ts`, `web/src/lib/game/log.ts`, all five
   `web/src/lib/i18n/locales/*.ts` catalogs, and `web/tests/`) in the same
   change (not left dangling).
