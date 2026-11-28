# Engine board

Goal: the engine clearly separated, complete and legal, agnostic of humans
and bots, behind an API convenient for platforms, agents and developers
(roadmap: architecture, objective C). Skill: `engine-review` on every
engine commit. Docs: `docs/engine.md`, `docs/protocol.md` (the contract,
semver), `crates/api` (`schema.json`, `openapi.json`, `protocol.ts`),
`docs/online-plan.md` (the architecture as built), DESIGN §4, §9. Covers
the engine's architecture, `api`, `host`, `text`, `server`, performance,
the rulebook mechanisms no card carries (card definitions and readings
are the cards board's), and the harness (CLAUDE.md, the `intake`, `ship`
and `upkeep` skills, `docs/index.md`).

A shrinking list (CLAUDE.md "Harness"; the milestone tokens: roadmap
"Milestones"). Order: what the community beta's games meet first (the server's
records and restarts, a rule players hit), then the protocol leaks the Succubus
Club fork works around, then the API for outside platforms and contributors,
then the training layer split, the remaining mechanisms, the review leftovers,
the harness.

- [doing: Z-engine] **The events tell what the per-seed sweep finds at bf80f6a** (Z-add, 2026-11-18; seeds at bf80f6a, round 34's catalog: `HOST_SEED_FROM=n HOST_SEEDS=6000 HOST_REDUCE=1 cargo test --profile ci -p zvtes-host --test events the_events_tell`, resumed past each panic): (1) a card's `contested` flag told by no event, set or cleared (3706, 4616, 4765, 4983; Pentex(TM) Subversion's among them; 184 in round 35's catalog); (2) a copy no event numbered ("a copy unnumbered"): a blocker of a Methuselah ousted mid-attempt still the action's `blocker` (2526), a combat still shown with a combatant gone (3373, 3505), an action's `source` card burned (4928), a bleed's blocker after its target seat was ousted (1501, round 35's); (3) a vampire's `kind` changing to `imbued` (712), a `red_list` trait lost (2525), cards stored on a minion (3968, 5128; 1165, round 35's), two Trophy: Progeny (4561, the reducer's panic); round 35's catalog: a minion's `owner` (266), a minion's `name` blanked (1174: Govern the Unaligned, Lost in Crowds); round 36's catalog (Z-add, 2026-11-28, seeds 799–1600, re-checked once round 36 lands; six more fixed in the round): Charming Lobby left in limbo (1050, 1055, 1065), Strange Day removed (1077), Leathery Hide stored on a minion (1235), The Capuchin's banished slot (1334). Done when that sweep over 1–6000 passes at main, each fixed cause pinned by a test or a kept seed in `crates/host/tests/events.rs`. Docs: `docs/protocol.md` and its CHANGELOG if an event or a field is added (semver), else none.
- **The server deals a bot seat's deck when the client sends none, no crypt contested at the table** (owner, 2026-11-28: "select crypts that do not contest with each other nor with the player with an exception for Anarch Convert or 1 to 2 copies of a single vampire (but not more)"; today each client picks its bots' decks, the fork with no contest check, `setup.ts`): a `bot` seat's `deck` optional in the game spec (protocol minor); the server draws each from its bot pool, the precons and the kept TWDA decks (the cards board's 18-month line) whose served measure gives a VP share of at least 0.15 (owner, 2026-11-08, moved from the fork; a deck not measured stays out), so that no two seats, the human's own deck included, share a vampire but Anarch Convert and at most one other at 1–2 copies (the least-sharing draw when no deal qualifies); a deck the client sends is played as sent. Done when a server test deals the bots around a human deck with no two seats sharing beyond the exception, and the field is in the schema and the CHANGELOG. Docs: docs/protocol.md (the game spec, CHANGELOG), DESIGN §3 "Bots on any deck".
- **harness.py stale names a changed rules-qa item's citations**: when a diff changes a rules-qa item's line (a superseded or narrowed reading), `stale` lists every page, digest entry, ledger row and code comment citing that item (`rules-qa N.M`, `(N.M)`), to re-read before review; the friction it closes: 59.14's three blocking rounds (e39549c), 100.1 and 76.2 left cited (b1de838), DESIGN:199 and Screamer after ac981e7. Done when a pytest shows `stale` listing a citing page for a changed item. Docs: CLAUDE.md "Harness" (the stale bullet), the ship skill §3.
