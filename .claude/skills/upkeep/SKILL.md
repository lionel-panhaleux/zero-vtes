---
name: upkeep
description: The maintenance loop — lint the docs against the code and its sources, run oldest-first eviction verdicts on the board, and turn recurring review findings and owner corrections into standing rules. Use every 20 completed board lines or monthly, or when asked to do a maintenance, cleanup or health-check pass.
---

# Upkeep

A recurring pass over three surfaces. **The unit of time is a completed board
line**; this runs every 20 completed lines, or monthly, whichever comes first
(`python3 scripts/harness.py due`).

Run `/watch-check` first: a fired trigger may add a line this pass then ranks.
Everything this pass proposes goes through `/intake` — **it does not write new
work to the board directly**.

## 1. Docs lint

- **Reachability and mechanical indexes**:

```sh
python3 scripts/harness.py orphans
python3 scripts/digest_index.py --check
python3 scripts/rulings_v5.py --check data/rulings-v5.csv
python3 scripts/window_matrix.py --check data/window-matrix-reviewed.csv
```

- **Contradictions** — cross-check overlapping pages: `DESIGN.md` vs
  `docs/engine.md` vs `docs/protocol.md` vs `docs/principles.md` vs
  `CLAUDE.md`.
- **Claims stale against code** — sample load-bearing symbol names, file paths,
  counts (`DESIGN.md` §11's definitions line), and CLI commands across `docs/`.
- **Domain claims** — check KRCG data currency and `../vtes-advanced-rules`
  alignment; `docs/rules-qa.md` items are the owner's rulings and do not age,
  unless a newer director ruling contradicts one (`docs/rules-digest.md` §23).
- **Eviction and size** — fold pages that became summaries of summaries; cut
  done-row journals or reasoning trails down to *what is*; remove
  `docs/hazards.md` entries that the code now makes impossible.

## 2. Board and watch eviction

Walk active lines in `BOARD.md` **oldest first** (`python3 scripts/harness.py
age` or `git blame BOARD.md`). Every line on trial (≥20 cycles) gets one of
four verdicts:

- **do** — still right and wanted; keep or reorder by ranking rules;
- **watch** — real, but gated on a date or outside event; move to `WATCH.md`
  with a named trigger;
- **promote** — a subject rather than an ask; fold into `docs/` and delete;
- **drop** — no longer wanted; delete (if promised on a GitHub issue, reply).

Give every `WATCH.md` item the same keep-or-drop scrutiny. If `BOARD.md` is at
its 15-line cap, the pass must produce at least one drop or promotion.

## 3. Retrospective

The only way the harness changes. **Two occurrences of the same class is a
harness problem, not a code problem.**

**Mine.** Run `python3 scripts/harness.py friction` and spawn the read-only
`miner` subagent over the last 30 days across both transcript stores:

```sh
git log --since=30.days --format='%h %s%n%(trailers:key=Friction,valueonly)'
find ~/.claude/projects/"$(pwd | tr / -)" -maxdepth 1 -name '*.jsonl' -mtime -30
find ~/.gemini/antigravity*/brain -name 'transcript.jsonl' -mtime -30
```

**Judge.** Group recurring review findings, owner corrections, or rediscovered
traps by root cause. Each class seen **twice** becomes a proposed amendment
with its evidence (shas or session quotes) and **one line of why**: a principle
line, a `reviewer` charter line, a `docs/hazards.md` entry, a skill edit, or —
for a correction repeated twice — a mechanical check in `tests/lint.rs`,
`scripts/harness.py`, or `.agents/hooks/`.

**Remove.** Walk `CLAUDE.md`, `AGENTS.md`, `docs/principles.md`, the skills,
the agents, and the hooks: propose removal of any rule whose cause is gone or
that carries no reason. **Nothing joins the harness because it seems useful.**

## 4. Land and report

Present lint fixes, eviction verdicts, mined friction classes, and proposed
harness amendments/removals concisely to the owner. Land approved upkeep edits
in one commit carrying the upkeep marker trailer:

```
Upkeep: <cycles> cycles, <n> lines evicted, <m> pages reviewed, <k> rules proposed, <r> removals proposed
```
