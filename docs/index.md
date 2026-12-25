# zero-vtes docs: the map

What `zero-vtes` is, what was decided, and the rules it implements. Every page
under `docs/` is reachable from here (`python3 scripts/harness.py orphans`
checks it).

Work owed lives in [`../BOARD.md`](../BOARD.md), not here, and work that waits
on a date, recurrence, or outside trigger sits in [`../WATCH.md`](../WATCH.md).

## Start here

- [`bot-architecture.pdf`](bot-architecture.pdf) — 5-page overview of the Rust
  rules engine (timing, card data, Smart Pass) and AI player (source:
  [`bot-architecture.html`](bot-architecture.html)).
- [`principles.md`](principles.md) — human-chosen paradigms across architecture,
  rules, code, testing, review, and git. `/intake` and `reviewer` check against
  this page.
- [`roadmap.md`](roadmap.md) — post-Round-37 sequencing (Stage 1 foundation,
  Stage 2A dual-track UI, Stage 2B Bot v2), settled decisions, and queued
  Stage 1 design choices.
- [`../README.md`](../README.md) and [`../CONTRIBUTING.md`](../CONTRIBUTING.md)
  — quick start and contributor guide; [`../CHANGELOG.md`](../CHANGELOG.md)
  records every protocol version.

## Engine, protocol, and bot

- [`../DESIGN.md`](../DESIGN.md) — architecture and empirical record: vision
  and prior art (§1–2), card pool and decks (§3), decision-request engine and
  elision (§4), RL surface (§5), window census (§6), testing and fuzzing (§7),
  community surface (§8), performance (§9), modeling decisions (§10), slices
  and `p1`–`p20` run ledger (§11).
- [`engine.md`](engine.md) — the engine guide: dispatch, what is enforced vs.
  conventional, adding cards, comment policy (§5), and reference by mechanism
  (§6).
- [`protocol.md`](protocol.md) — wire contract between `zvtes-server` and
  clients (semver; embedded in `crates/api/openapi.json`; reference
  TypeScript client in `sdk/ts/`, `@krcg/zvtes-client`).
- [`online-plan.md`](online-plan.md) — authoritative server architecture on
  `engine.krcg.org`, crate boundaries, Postgres records, weights, and deploy.
- [`bot-v2.md`](bot-v2.md) — Bot v2 root-cause diagnosis, `B1`–`B5` neural and
  search upgrades, `< €100` staged compute plan, and the Human-Level Proof Gate.
- [`../data/records/README.md`](../data/records/README.md) — curated human game
  records and replay invariants.

## Domain (VTES rules)

- [`rules-qa.md`](rules-qa.md) — unsettled owner judge rulings and engine
  modeling calls by batch, cited in code as `rules-qa N.M` (never renumbered).
- [`rules-digest.md`](rules-digest.md) — concise mechanism reference, default
  readings (D1–D34), open RD questions, and auto-generated `rules-qa` index.

## Platforms

- [`web-ui.md`](web-ui.md) — Stage 2A first-party web client (`Zero VTES` /
  `zvtes-web`) UI, 4-layer VTES card compositor, 2-lane flat tabletop, and v1
  front-door design spec.
- [`human-play.md`](human-play.md) — human seat ergonomics in `zvtes-host`, the
  Succubus Club fork interface, online checks, and running the fork locally.
- [`platforms/sc.md`](platforms/sc.md) — Succubus Club integration log,
  Thomas Wajs's conventions, branches, PR state, recipes, and traps.
- [`platforms/jol.md`](platforms/jol.md) and
  [`platforms/elysium.md`](platforms/elysium.md) — how JOL and Elysium run games
  and what plugging `engine.krcg.org` in requires.

## Working on it

- [`operations.md`](operations.md) — local and `frankfurt` environments, checks
  (`mise.toml`), releases and deploys, and documentation lookup sources.
- [`hazards.md`](hazards.md) — non-local traps by subsystem. Read before
  touching anything it names.
- Harness: [`../AGENTS.md`](../AGENTS.md), `.agents/skills/` (`intake`, `ship`,
  `upkeep`, `watch-check`, `engine-review`, `add-cards`, `training`,
  `playtest`, `sc-change`), and `.agents/agents/` (`reviewer`, `mass-edit`,
  `miner`).
