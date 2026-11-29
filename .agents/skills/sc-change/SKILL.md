---
name: sc-change
description: >-
  Work on the Succubus Club (SC) fork (sc-bot.krcg.org) or prepare bounded
  upstream PRs for Thomas Wajs's Succubus Club: playtest fixes, builds, and
  clean hook-only re-cuts onto origin/dev. Use for any work in ../succubus-club.
---

# Changing Succubus Club

SC is Thomas Wajs's project, not ours. Every change respects his time, his
architecture, and his rules; the fork never leaks upstream unasked. Read
`docs/platforms/sc.md` first and update it when new lessons land.

## Rules

1. **The owner stands behind every upstream contribution, and AI involvement
   stays disclosed.** Anything sent upstream is small, focused, reviewed and
   approved by the owner, written plainly without walls of text or emoji, with
   `Co-Authored-By` trailers preserved. Never open, push, or comment on an
   upstream PR without the owner's explicit word.
2. **Honor SC's `AGENTS.md` and `docs/platforms/sc.md`.** Check added lines for
   `GameType.` (in upstream re-cuts), `!.`, `!)`, `any`, `border-radius`,
   `box-shadow`, `!important`, emoji, and semicolons. Never alter SC's fixed
   layout constants.
3. **Hooks only in SC files** for upstream branches (`engine-game` off
   `origin/dev`): keep engine code in `src/client/engine/` and `Engine*.vue`
   components (including `<EngineCardChips/>`), gated through
   `useEngineMode()` / `useUIFeatures`, with engine display state in the engine
   store rather than SC's synced `Card`.
4. **Trunk-based on `zero-vtes-engine`** in `../succubus-club` for the live
   `sc-bot.krcg.org` fork. Push with explicit refspecs
   (`git push fork <b>:refs/heads/<b>` because `push.default=upstream` is set
   globally).
5. **Protocol boundary.** Read `docs/protocol.md` (`crates/api/protocol.ts`)
   only, never engine internals. If the client would have to infer something
   the protocol could state, file a `BOARD.md` line through `/intake` instead
   of hard-coding it.
6. **Guidance, not advantage** (`docs/principles.md`, `docs/protocol.md` §8):
   help the player act and hide out-of-moment noise (`opportunities`), never
   remind them of a forgotten trigger or effect.

## Procedure

1. Fix in-scope issues directly, or route separable work onto `BOARD.md` via
   `/intake`. Diagnose game bugs from the server record (`--example replay`),
   not guesswork.
2. Verify with `npx vue-tsc --noEmit`, `npx eslint .`, and
   `npx prettier --check .`. Never run automated test games against
   `https://engine.krcg.org` — use a local `zvtes-server` so the training
   corpus stays clean.
3. Commit and push `zero-vtes-engine` with explicit refspecs; redeploy
   `sc-bot.krcg.org` only on the owner's word when zero games are live
   (`docs/operations.md`).
4. For Stage 2A's bounded upstream pass (`docs/roadmap.md`), cut cleanly from
   `origin/dev`, verify `vue-tsc` at every commit, and present the diff and PR
   draft to the owner before anything leaves the machine.
