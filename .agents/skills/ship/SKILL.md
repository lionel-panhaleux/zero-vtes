---
name: ship
description: Take a line off BOARD.md and land it as one change — code, docs, and the deleted board line — then send the diff to a fresh-context reviewer. Use when asked to work the board, pick up the next thing, or implement a specific board line.
---

# Ship

One line in, one change out. The unit of work is **one change**: code changed,
doc-impact docs pages updated, board line deleted — in one commit.

## You are not alone in the tree

Other agents may work this checkout at the same time on their own paths:

- **A change you did not make is a sibling's work in progress, not debris.**
  Never discard it: no revert, `git stash`, `git checkout --`, `git restore`,
  `git reset`, or `git clean` over it.
- **A file can change between your read and your edit.** Re-read and re-apply
  your hunk; never overwrite from a stale copy.
- **No separate worktree by default** unless parallel work overlaps heavily or
  pins an engine commit for a training run (`.worktrees/<name>`).
- **Tree-wide mutators run on your paths only** when sharing a dirty checkout
  (`cargo fmt -- <files>`, and check `crates/engine/src` is clean before a
  `GOLDEN_BLESS=1` or table regeneration).

## 1. Claim the line

```sh
cat BOARD.md
git status --short
```

Take the **top** line unless the owner named a different one. Read its
`board/<slug>.md` if present, the docs pages it names, and `docs/hazards.md`
for every subsystem you are about to touch (plus `docs/engine.md` §2–5 for
engine work).

**Commit explicit paths — `git commit -- <paths>`**, never `git add -A` or
`git commit -a`. Diff `BOARD.md` and shared `docs/` files in the same shell
invocation as the commit so a sibling's concurrent edit cannot ride along
unnoticed. Never run bare `git commit --amend --no-edit` over a shared index.

## 2. Confirm the contract

Before writing code, confirm:

- the **done-condition**, from the line;
- the **doc-impact**: which docs pages change, or why none do;
- anything the line assumed that turns out to be false (if the premise is
  wrong, send it back through `/intake` rather than silently reinterpreting).

## 3. Execute

Follow the relevant domain skill when touching its surface: `engine-review`
(`crates/engine/src`), `add-cards` (new card sets), `training` (self-play runs
and evaluation).

**Scope grows in place.** When exploration reveals adjacent necessary work, an
engine bug, a missing event mapping, or a stale page sharing the same
abstraction, fix it inside this task. Whenever fixing a defect in a card's
interpretation, examine all similar cards (sharing the same mechanism,
requirement, window, or wording) for the same defect and fix them in the same
change. Whenever an engine or protocol change adds or alters a `Purpose`,
`Window`, `OptionKind`, `EffectKind`, `EventKind`, `About.detail`, or
player-visible decision flow, verify and adapt `web/` (`interaction.ts`,
`log.ts`, all five `i18n/locales/*.ts` catalogs, and `web/tests/`) in the same
change. Only genuinely separable discoveries go through `/intake`. Never leave
the board longer than you found it, minus the line you completed.

### Key code rules (`docs/principles.md`)

- **Comments are for traps, ruling citations, and card text only**
  (`docs/engine.md` §5). Keep printed card text on definitions, ruling
  citations (`rules-qa N.M`, director dates, advanced rules §), 1–2 line
  variant docs, and one-line non-local traps. Delete mechanism narration and
  any comment restating a docs page or the code. **No parked-work markers.**
- **Locality over DRY.** Factor facts (schemas, constants, rules); keep
  causally unrelated shapes separate.
- **Delete as you go.** Remove dead branches, shims, and guards no input of
  today's pool or protocol can trigger.
- **Tests at boundaries, no mocks.** Assert exact zones, causes, and behaviors
  at engine/host/server interfaces, one test per invariant, traceable to a
  ruling, `rules-qa` item, protocol clause, or docs claim.

## 4. Prepare and review (before slow gates)

1. **Docs.** Update the named pages in the same change. Pivots overwrite old
   statements cleanly — never leave "Resolved:" or deprecated history in prose.
2. **Board.** Delete the line from `BOARD.md`, and delete `board/<slug>.md` if
   it had one.
3. **Comment pass.** Inspect `git diff` for added/adjacent comments and strip
   anything the docs or code already says.
4. **Fast targeted checks.** Run only the fast checks covering touched surfaces
   (touched crate/test binaries, `pytest` files, or `ts-test`/`web-test` — and
   always include `mise run web-test` whenever engine or protocol surfaces
   changed) plus `mise run lint-check` and `mise run stale`. Re-read every item
   `harness.py stale` lists under `to re-read` (including citations of any
   modified `rules-qa` item). Defer the full `mise run test` until after
   review approval.
5. **Review.** A docs-only change skips subagent review and moves straight to
   step 5. Every code change spawns the fresh-context `reviewer` subagent with
   **only**:

   - the diff (`git diff <base>..HEAD` or uncommitted `-- <paths>`);
   - `docs/` and `DESIGN.md` (plus the `engine-review` checklist when touching
     `crates/engine/src`);
   - the board line's text and done-condition, verbatim.

   Never pass your conversation history, plan, or explanation of intent.

   - **Blocking** findings: fix, re-run the fast targeted checks, and run
     `reviewer` again.
   - **Advisory** findings: fix in this same change (or file via `/intake` if
     genuinely separable).
   - **After two rejection rounds, stop and escalate to the owner** compressed
     to the single disagreement and your recommendation.

## 5. Final gate and commit

1. **Full gate (once, after approval).** Run `mise run test` and
   `mise run stale` and confirm green. If a late failure requires a code fix,
   re-run the reviewer on the fix before committing.
2. **Commit** (when checks and review are green, or per the owner's ask) with
   explicit paths and `Friction:` trailers:

```
Friction: correction — <owner correction or restated rule>
Friction: review — <blocking|advisory>, <finding class> (round N)
Friction: surprise — <false assumption or hazard>
Friction: check — <gate that failed unexpectedly and why>
Friction: reading — <round/rules-qa item missed by grading>
```

Use `Friction: none` when none occurred. Reference user-reported GitHub issues
as `Reported in #N.` (never closing keywords). When the shipped line carried
`Feedback: <id>`, keep that ID in the commit message and report — do **not**
run `mise run feedback-reply` yet; post the reply only *after* the fix is
deployed live (`docs/operations.md`).

### Friction kinds

- `correction`: the owner corrected the approach or restated a rule.
- `review`: a finding from the reviewer, blocking or advisory.
- `surprise`: code, docs, or tooling behaved counter to expectation.
- `check`: a verification gate went red unexpectedly.
- `reading`: a card reading graded green or amber later proved wrong.

## 6. Report

State concisely what shipped, which docs pages moved, which board line was
deleted, and how each review finding was resolved.
