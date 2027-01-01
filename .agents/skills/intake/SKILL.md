---
name: intake
description: The intake loop — challenge an incoming request, idea or discovery before it reaches BOARD.md, then either add a line, fold it into an existing one, promote it to the docs, or refuse it. Use whenever new work is proposed, a discovery surfaces mid-task, or the user asks to add something to the board.
---

# Intake

No work reaches the board unchallenged. Refusing a line is much cheaper than
evicting one later.

An issue met on the way (an engine bug, a stale page, a rough edge sharing the
change's abstraction) is fixed inside the current change, not parked here. Only
genuinely separable work outside the current task, or new work proposed with no
change in flight, enters `/intake`. Intake **proposes**; the owner accepts
before writing new scope to `BOARD.md`.

## 1. Read the board first

```sh
cat BOARD.md
```

The header carries the ranking rules, the hard limit, and the no-waiting-state
rule. Everything below depends on them.

## 2. Four challenges

Run all four. Any one of them can end the intake.

**Conflict** — does this contradict a decision already recorded in `docs/`,
`DESIGN.md`, `docs/rules-qa.md`, or `docs/protocol.md`, or duplicate an
existing line? Grep for it:

```sh
grep -rin '<keyword>' docs/ DESIGN.md BOARD.md WATCH.md
```

Changing a standing decision is valid work; **silently violating one is not**.
If it conflicts, say so explicitly and make the decision change the ask, not a
side effect (and for a settled ruling, run the blast-radius check in
`docs/principles.md` first). If it duplicates, fold it into the existing line.
For player-reported UI/UX asks, check them explicitly against `docs/web-ui.md`
§2 (**Quiet optionality rule**) and `docs/protocol.md` §8 (*Guidance vs.
Advantage*): usable optional choices must stay accessible and orderable, not
promoted into prominent reminders or nagging prompts — the display should still
let a player forget an optional effect. Push back on feedback that makes
choices too obvious; prefer quiet discoverability (rim + hover hint) instead.

**Completability** — can you state "done" for it, machine-verifiably where
possible (a test passes, a `--check` is clean, a grep is empty, a field is in
`schema.json`)? If not, it is a subject, not an ask: it belongs on a docs page.
A subject promoted to `docs/` is a *successful* intake, not a rejection.

Waiting work does not go on the board — the board holds no waiting state. If
the ask is real and completable but waits on a date, recurs, or waits on
something outside our control, it becomes an item in `WATCH.md`: its **When**
(a named trigger, never "later"), how to **Check** it, and what happens when it
has **Fired**. `/watch-check` reads the file; a fired item returns through this
loop as an ordinary line.

**Scope** — split only on real abstraction boundaries (crate, wire contract,
independent subsystem) so an agent holds each part in context. **Never split to
defer.** A large cohesive change is one line. Whenever a defect in a card's
interpretation is detected, include a sibling audit of all similar cards
(sharing the same mechanism, requirement, window, or wording) inside the same
line.

**Doc-impact** — name the docs pages this work will touch before it starts.
Review checks that list. "None" is a legitimate answer and must be justified.
Domain rulings (`docs/rules-qa.md`) change only when the owner rules or a
source was misread.

## 3. Check the limit

The board holds at most **15 lines**. If it is full, adding one means dropping
or promoting another — present that trade to the owner as part of the proposal,
oldest-first among candidates. Do not quietly exceed it.

## 4. Rank it

Place the line by the board's ranking rules, applied top to bottom:

1. player-reported defects and wrong card or rule behavior
2. engine, replay, and protocol correctness
3. blocking work, Stage 1 architecture, and useful refactorings
4. bot strength and evaluation
5. polish and new platform or developer capability

Position *is* the priority — there are no tags, no estimates, no ids, no
created dates. The line's own text identifies it and git history knows its age.

## 5. Shape the line

One physical line, however long. Open with the bold ask (`- **<ask>**: …`),
carry a **Done when** clause, record the **doc-impact durably** (`Docs:
<pages | none>` on the line, or in `board/<slug>.md` when bulky elaboration —
scope, hazards, measured evidence — needs a temporary file that dies with the
line), and include `Feedback: <id>` when the ask originates from an open
`/admin/feedback` report so post-deploy knows which reporter to answer. Never
use `#N` for anything other than a GitHub issue.

## 6. Propose, then act

Present as **plain text that ends the turn**: the ask in one line, what the
four challenges found, the doc-impact list, the proposed position, and the line
verbatim. Once accepted, write `BOARD.md`.

## Sources that feed this loop

- **Conversation** — the owner, or a genuinely separable discovery mid-task.
- **Player reports & GitHub** — `/admin/feedback` records (`mise run feedback`,
  showing feedback IDs and reply/triage state) and GitHub issues on
  `zero-vtes`. Reply timing for `/admin/feedback` (`mise run feedback-reply
  <id> <reply>`):
  - **Refused / discarded / non-code feedback**: reply immediately and directly
    once triaged.
  - **Accepted fix (added to `BOARD.md`)**: do **not** reply at intake — carry
    `Feedback: <id>` on the board line and wait until *after* the fix deploys
    live (`docs/operations.md`) before posting the reply.
- **Harvest & sweeps** — recurring bot weaknesses or invariant failures.
- **`/upkeep`** and **`/watch-check`** — docs lint findings, retrospective
  amendments, and fired watch triggers.
