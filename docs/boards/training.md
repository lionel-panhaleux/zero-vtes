# Training board

Goal: a really great opponent (roadmap objective A), trained in runs from
a pinned worktree (`.claude/worktrees/pN`) and fed by the games humans play on
`engine.krcg.org`. Skill: `training`. Docs: DESIGN §5 (the agent), §11.2
"Policy surface and training runs" (the agent's surface, what measurement
settled, the measures, one entry a run), `data/records/README.md`, the
harvest reports (`data/server-records/reports/`, ignored).

A shrinking list (CLAUDE.md "Harness"; the milestone tokens: roadmap
"Milestones"). Order (owner, 2026-11-09: humans win 79% against p14
(and p10) and bot-against-bot is flat since p10, so the next gain is
looked for where humans beat the bot): the observation. Empty while
training waits on the open beta (owner, 2026-11-15; the next run's
candidate, paths in the observation with it: docs/watch.md "The platform
opened").

- [doing: Z-train] **Training deals contested crypts as they come; the deck measure deals as the server does** (owner, 2026-11-28: "For training, let's allow for contest between crypts if that happens (good to still train on it if needed)", reversing 2026-09-28's redraw): `crates/py/src/lib.rs`'s redraw of a deck sharing more than 20% of its crypt with one at the table dropped; `crates/policy/examples/decks.rs` seats its precons by the server's rule (the engine board's dealing line, after it), and p18 re-measured on the new roster (after the cards board's 18-month line), Z-main redeploying `served-p18.decks.json`. Done when a test draws a table with a contested crypt and the served measure names only the new roster's TWDA decks. Docs: DESIGN §3 "Training decks" and "Bots on any deck", the training skill where it names the redraw.
