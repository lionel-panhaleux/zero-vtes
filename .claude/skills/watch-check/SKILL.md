---
name: watch-check
description: Read WATCH.md and check every item's trigger — dated checks, recurring checks and externally-gated asks — then send each fired one through /intake as a board line and leave the rest. Use when asked to check the watch list, see whether anything waiting has become actionable, or run the watch check. /upkeep runs it first.
---

# Watch check

`WATCH.md` holds the work that waits. This pass asks each item one question:
**has it fired?** It writes nothing to `BOARD.md` itself; a fired item goes
through `/intake` like any other ask.

```sh
cat WATCH.md
```

## 1. Check every item

Run each item's **Check**, and only that. Some are yours to run locally or via
CLI (`scripts/harvest.py`, `scripts/sweeps.py`, `gh issue list`, `gh pr view`).
Others require the owner (an answer from the Rules Director, or an outward
decision like opening the beta) — group those into one concise message. Never
guess an outside party's answer, and never print `~/.config/zvtes/admin_token`.

The verdict on each item is one of three:

- **fired** — the trigger is observably met;
- **not yet** — it is observably not met; do what **Not yet** says, or nothing;
- **unknown** — the check could not be run; state which and why.

An item whose trigger fired earlier and whose ask is already satisfied in code
is deleted directly rather than sent to `/intake`.

## 2. Act on the fired ones

For each fired item, run `/intake` with its **Fired** text as the ask. A dated
or one-off event item is deleted from `WATCH.md` in the same change that adds
its board line (or completes it). A recurring item stays, its evidence file
recording the run.

## 3. Report

One line per item that is no longer **not yet**: fired and sent through
`/intake`, deleted as already done, or awaiting the owner's answer. "Nothing
fired" is a complete report.
