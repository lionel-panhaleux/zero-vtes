# zero-vtes

Rules-enforcing VTES (Vampire: The Eternal Struggle) engine in Rust,
authoritative online server (`engine.krcg.org`), deep-RL self-play bot
(PyO3 + MLX), and web table clients.

## Three lifespans

Every artifact has exactly one. Anything you cannot assign a lifespan to is
noise: delete it.

- **Code** — permanent. The source of truth for *how*.
- **Docs** (`docs/` and [`DESIGN.md`](DESIGN.md)) — standing. The source of
  truth for *what is* and *what was decided*. Start at
  [`docs/index.md`](docs/index.md).
- **Task context** — ephemeral. Plans, findings, reasoning. Dies when the task
  completes. An in-flight board line may park elaborated context in
  `board/<slug>.md`, deleted with the line.

There is no third place. Not a TODO file, not a plan document, not a personal
memory store: project facts go in the right docs page, and a standing
correction goes in this file, a skill, an agent, a hook, or a lint check.

## The board

[`BOARD.md`](BOARD.md) is a list designed to shrink. One line per ask,
completion is deletion, position is priority, hard limit 15 lines, no waiting
state — work that waits on a date, recurs, or is externally gated sits in
[`WATCH.md`](WATCH.md) with a named trigger, its evidence on the docs page that
owns the subject. Read `BOARD.md` and [`docs/roadmap.md`](docs/roadmap.md)
before starting anything.

## The loops

- **`/intake`** — no work reaches the board unchallenged. Conflict against a
  docs decision, completability, scope, doc-impact.
- **`/ship`** — take the top line, execute, land it as one change, spawn the
  fresh-context `reviewer`.
- **`/upkeep`** — the maintenance pass: `/watch-check`, docs lint, board
  eviction, and the friction retrospective.

Skills live under `.agents/skills/`: the loops above plus domain skills
**`engine-review`** (checklist for `crates/engine/src` diffs), **`add-cards`**
(adding newly released card sets), **`training`** (pinned self-play runs and
human-game harvest), **`playtest`** (blind agent playtests and post-game X-ray
against served bots), and **`watch-check`** (`WATCH.md` triggers).

Subagents live under `.agents/agents/`: `reviewer` (`inherit`, read-only +
shell), `mass-edit` (`flash`, no subagent tools), and `miner` (`flash`,
read-only). Hooks live under `.agents/hooks.json` (`todo-lint` blocks
parked-work markers and `comment-lint` guards core Rust comment parsimony via
`PreToolUse`; `test-diff-flag` flags touched test files via `PostToolUse` +
`PostInvocation`).

**A unit of work lands as one change**: code changed, the docs pages named at
intake updated (or their absence justified), the board line deleted. Docs
currency is mechanical, not aspirational. Never leave the board longer than you
found it, minus the line you completed.

Scope grows in place — when exploration or review reveals adjacent necessary
work, an engine bug, a stale page, or a rough edge sharing the same
abstraction, fix it inside the task. Only genuinely separable work outside the
line's scope goes back through `/intake`.

## Domain and key invariants

The full statement is [`docs/principles.md`](docs/principles.md) and
[`DESIGN.md`](DESIGN.md); the engine mechanism reference is
[`docs/engine.md`](docs/engine.md) (§2–5 required before engine edits).

- **Single-sourced legality and execution**: `Engine` is a decision-request
  state machine with two window primitives (ordered impulse, polling
  commitments) and provably empty window elision. Action masks derive from card
  definitions — never hand-written.
- **Card pool and KRCG data**: 100% of non-banned VTES cards are implemented.
  `crypt.rs`, `library.rs`, and `twda.rs` are generated from KRCG's v5 schema
  via `scripts/gen_*.py` (`scripts/krcg.py`), never edited by hand.
- **Rulings and rules Q&A**: Official Rules Director rulings
  (`LSJ`/`ANK`/`PIB`/`RTR`, including general-principle rulings like
  `ANK 20250121` applied across cards) and `vtes-advanced-rules` outrank
  `rules-qa` — cite them first whenever one governs.
  [`docs/rules-qa.md`](docs/rules-qa.md) holds only genuinely ambiguous owner
  rulings (not already answered by card text, rulebook, KRCG rulings, or
  `../vtes-advanced-rules`) and deliberate engine modeling/UX calls (cited in
  code as `rules-qa N.M`, never renumbered);
  [`docs/rules-digest.md`](docs/rules-digest.md) is the concise mechanism
  reference and index (`scripts/digest_index.py --check`, which also rejects
  dangling `rules-qa` citations); [`docs/engine.md`](docs/engine.md) §6 stays a
  concise mechanism reference without per-card logs; `data/rulings-v5.csv`
  (CRLF) tracks every KRCG ruling as `test:<fn>` or `n/a:<reason>` (never
  `blocked:`, checked by `scripts/rulings_v5.py --check`);
  `data/window-matrix-reviewed.csv` (CRLF) pins card windows
  (`scripts/window_matrix.py --check`).
- **Card-printed data lives in definitions** (`cards/defs/`, `cards/vampires/`),
  never in engine code (`tests/lint.rs`). Every vampire definition quotes all
  its printed text. Conditions are evaluated live, never snapshotted. Legal
  no-ops stay offered (`rules-qa 17.4`, exception `122.215`).
- **Changing a settled reading requires a blast-radius audit first**: grep
  `rules-qa.md`, `rules-digest.md`, `data/rulings-v5.csv`, card definitions,
  and docs for everything resting on it, list cards sharing its mechanism and
  chained interactions, and get the owner's word before building.
- **Online layering**: `crates/api` (serde wire contract, **beta** `3.x` strict
  semver enforced by `scripts/schema_compat.py --check` — breaking wire changes
  require a major bump and new `/vN/` prefix while unprefixed routes alias the
  latest major — [`docs/protocol.md`](docs/protocol.md), `schema.json`,
  `openapi.json`, `protocol.ts`) ← `crates/host` (views per seat, events,
  replay) ← `crates/server` (HTTP/WS + Postgres); `crates/text` renders English
  over `api` only; `web/` (`zvtes-web`) consumes `api` via `sdk/ts`. Platforms
  read the protocol only, never engine internals. Any engine, host, or protocol
  change that adds or alters a `Purpose`, `Window`, `OptionKind`, `EffectKind`,
  `EventKind`, `About.detail`, or player-visible decision flow must verify and
  adapt `web/` (`interaction.ts`, `log.ts`, all five `i18n/locales/*.ts`
  catalogs, and `web/tests/`) in the same change.

## Working rules

- **Comments are for traps, ruling citations, and card text only**
  ([`docs/engine.md`](docs/engine.md) §5). Allowed: printed card text on
  definitions (`cards/defs/`, `cards/vampires/`), ruling citations (RD dates
  `LSJ`/`ANK`/`PIB`/`RTR` and `vtes-advanced-rules` § first — including
  general-principle rulings across cards — then `rules-qa N.M`), one-line
  non-local traps, and 1–2 line docs on non-obvious variants. No card-by-card
  lists or example inventories in core engine/host code, no mechanism narration
  (put it in `docs/engine.md`), no changelogs, **no TODOs** (`tests/lint.rs`,
  `todo-lint`, and `comment-lint` hooks).
- **Locality over DRY.** Explicit greppable local code over shallow wrappers.
  Factor facts (schemas, constants, rules); keep causally unrelated shapes
  separate.
- **No red builds.** Run `mise run test`, `mise run lint-check`, and
  `python3 scripts/harness.py stale main` before calling work done
  ([`docs/operations.md`](docs/operations.md)).
- **Look it up.** Use `Context7` for libraries and frameworks; use the
  `primogen` MCP server, `vtes.json`, `docs/rules-qa.md`, and
  `../vtes-advanced-rules` for VTES cards and rulings — never cite a director
  ruling date or quote from a web-search summary without verifying it directly
  via `primogen` or `vtes.json`; use the built-in `agy-customizations` /
  `antigravity-guide` skills or `https://antigravity.google/docs` for
  Antigravity features — never answer from memory.
- **Read [`docs/hazards.md`](docs/hazards.md)** before touching the subsystems
  it names.
- **Tests at boundaries, no mocks.** Test through engine, host, and server
  interfaces, one per invariant, plus property sweeps (`fuzz`, `perft`,
  `elision`, `events`, `keys`). Weakening or deleting a test that caught a bug
  is blocking unless the declared behavior changed.

## Git

- **Trunk-based on `main`.** Worktrees live under `.worktrees/<name>` only for
  pinned training runs (`pN`), clean `main` sweeps/harvests, or explicit
  parallel isolation, then merge back to `main`.
- **Stage and commit explicit paths** (`git commit -- <paths>`), never
  `git add -A` or `git commit -a`. Re-read `git status --short` and
  `git diff -- <shared-file>` before committing when another session shares the
  tree. Never `git stash` in a shared checkout.
- **Pushes, tags, and deploys** follow
  [`docs/operations.md`](docs/operations.md) (only when asked by the owner,
  fast-forward `main`, blue-green draining deploys on `engine.krcg.org`).

## Operating the environments

- **Local machine**: check `pgrep -f train.ppo` before running release builds
  or full fuzz sweeps so memory pressure never kills a live training run (`ci`
  profile checks are safe). Kill processes by PID, never broad `pkill -f`.
- **`frankfurt` (`engine.krcg.org`, `zero.krcg.org`)**:
  pyinfra + sops deployment (`deploy/`). Never play automated test games against
  `https://engine.krcg.org` — they pollute the recorded training corpus; run a
  local `zvtes-server` instead.
- **Secrets never enter context**: never print, echo, or commit
  `~/.config/zvtes/admin_token`, `deploy/` sops plaintext, or `.env` values.

## Talking to the owner

Built for a professional owner (VEKN judge, Rulemonger/IC, and KRCG author):
decisions, not narration. Interrupt only for red/ambiguous card rulings,
paradigm choices (short option sets with a recommendation), genuine scope
changes, outward-facing actions (production deploys), and a review deadlock
after two rounds.

- **One decision per message, recommendation first.** Number the questions and
  quote every card text, ruling, or code excerpt needed so the owner never
  opens a file to answer.
- **A decision write-up ends its turn.** Text before a tool call is hidden in
  some consoles; end the turn with the write-up and ask the question next turn
  if needed.
- **Spikes and evaluations go one step at a time.**
- **Mechanical fan-out passes use `mass-edit`**, never `self` or a `pro`
  subagent.

Effort goes into the harness, not the code: the retrospective turns a repeated
correction into a standing rule or mechanical check.
