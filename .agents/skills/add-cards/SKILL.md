---
name: add-cards
description: >-
  Add newly released VTES card sets to the zero-vtes engine: regenerate KRCG
  tables, research each card's text and rulings, design on existing mechanisms,
  test, and grade open readings so the owner answers only red ones. Use when a
  new VTES expansion or promo bundle is released.
---

# Adding cards

All 51 historical sets (`1,820` crypt, `2,372` library, non-banned) are
implemented. Use this procedure when Black Chantry / VEKN releases a new set or
promo bundle (`BOARD.md` line via `/intake`).

Read first: `AGENTS.md`, `docs/engine.md` §2–5, and `docs/rules-digest.md`
("Default readings" and "What counts as X" always).

- **Never from memory.** Read and quote every card text, ruling, and
  `rules-qa` item directly from `vtes.json`, `data/rulings-v5.csv`,
  `docs/rules-qa.md`, `../vtes-advanced-rules`, or the `primogen` MCP server.

## 1. Prepare the set batch

1. Download KRCG's `vtes.json`, `twda.json`, and `v5/expansions.json` into a
   scratch tmp directory and run `python3 scripts/coverage.py <vtes.json>
   --twda <twda.json> --sets`.
2. Append the new set's missing card ids as one `ADDED_BATCHES` entry in
   `scripts/window_matrix.py` so existing card indices stay stable for trained
   policies (`remap_vocab`). Non-deck "Precon" bundles go in `PACK_BUNDLES`.
3. Regenerate `crypt.rs`, `library.rs`, and `twda.rs` (`scripts/gen_*.py`),
   append and review draft rows in `data/window-matrix-reviewed.csv` (fix
   generator patterns rather than hand-editing rows; `--check` at 0), and
   regenerate `data/rulings-v5.csv` (`scripts/rulings_v5.py`). Both CSVs use
   CRLF (`\r\n`).

## 2. Research each card, in order

1. Exact text, KRCG rulings, Primogen `vtes_cards` text-change history
   (`rules-digest` D34), and `../vtes-advanced-rules` YAML rulings.
2. Ledger rows in `data/rulings-v5.csv` (including `mention in <card>`): every
   row must end at `test:<fn>` or `n/a:<reason>` (never `blocked:`).
3. `docs/rules-digest.md` sections for the card's mechanisms and cited
   `rules-qa` items.
4. Analog definitions in `crates/engine/src/cards/` and the rulebook.

## 3. Design

- Reuse existing `Effect` / `Requirement` / `Modifier` primitives (adding a
  parameter if needed) over card-named variants. Classify any genuinely new
  mechanism in `Effect::family()` / `Requirement::slots()`.
- New interrupts, purposes, choice kinds, or window labels: update `api`,
  `host`, `text`, regenerate `schema.json` / `openapi.json` / `protocol.ts`,
  add a `CHANGELOG.md` entry, verify and adapt `web/` (`interaction.ts`,
  `log.ts`, all five `i18n/locales/*.ts` catalogs, and `web/tests/`), and check
  `obs.rs` id tables if `Choice`, `WindowLabel`, or `ActionKind` grows
  (`training` skill "Taking a new engine").
- Vampires carry all printed text; check crypt groups before setting
  `group: None`. "Put this card on …" uses `place_now` and asserts
  `!effect_only` and ash-heap absence.

## 4. Grade every reading (owner reviews only red)

Run a blind second-reader subagent given only the card text, rulings, and
default readings (answering who chooses when, targets/direction, counts-as,
controller pronouns, "during X" once-per-span limits, timing, costs, and
combinations). Diff against your design and grade:

- **Green**: settled by a ruling, `rules-qa`, or default reading.
- **Amber**: follows a cited precedent and both reads agree; listed in one line
  to the owner, no block.
- **Red**: reads disagree, no precedent, unscoped "counts as", bent primitive,
  or unruled combination. Check `primogen` (`vtes_rules_case`,
  `vtes_rulings_archive`) first; present remaining red items to the owner as
  concrete yes/no scenarios before committing.

Record only genuinely ambiguous owner rulings or engine modeling calls (not
readings already answered by card text, rulebook, KRCG rulings, or
`../vtes-advanced-rules`) in the next `docs/rules-qa.md` batch and index them
in `docs/rules-digest.md` (`python3 scripts/digest_index.py --check`).

## 5. Tests, fuzz, and landing

- Add >=1 test per card and `rules-qa` item as modules inside the consolidated
  `crates/engine/tests/` binaries (`mechanics/`, `sets/`, `rounds_*`;
  `docs/operations.md`, `docs/engine.md` §4 — never add a new top-level test
  binary per round); re-check existing `"in the pool"` comments and `n/a:`
  ledger claims against the new cards.
- Add fuzz fixture coverage (`FUZZ_QUICK=1` while iterating; full `fuzz` run at
  most twice: once on merged code, once to attribute and `GOLDEN_BLESS=1`).
- Run `/ship` (`mise run test`, `python3 scripts/harness.py stale main`,
  `reviewer` with `engine-review` checklist, delete the `BOARD.md` line, and
  record `Grading:` + `Friction:` trailers).
