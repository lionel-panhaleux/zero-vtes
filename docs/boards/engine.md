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

- **The events tell a banished vampire leaving the uncontrolled region** (Z-add, 2026-11-29, met landing the 18-month TWDA roster; predates it, the new roster only deals the game reaching it): `HOST_SEED_FROM=498 HOST_SEEDS=498 HOST_REDUCE=1 cargo test --profile ci -p zvtes-host --test events the_events_tell_what_the_views_show` misses `.seats[].uncontrolled` at decision 196: a banished vampire (201318, two cards on it, 3 counters) leaves the uncontrolled region and no event tells it; a 41–1500 sweep finds only this one. Done when that seed's sweep is clean and the seed is in `KEPT` (`crates/host/tests/events.rs`). Docs: `docs/protocol.md` and its CHANGELOG if an event or a field is added (semver), else none.
- **Re-probe `KEPT`'s seeds on the 18-month roster** (Z-add, 2026-11-29: the catalog's TWDA decks went from 811 to 122, so every host sweep seed deals other decks; `KEPT`'s comment: each seed "re-probed on its own as the catalog changes"; only seed 97 → 523, "no card into an open hand", was redone): each of the other 48 seeds' named causes (731 Trophy: Progeny, 4314 Inceptor, …) reached again by its seed, or by a new seed in its place; `crates/host/tests/keys.rs`'s kept seeds too (178 Undele, 239 look-to-hand: not asserted one by one, Z-add 2026-11-29). Done when every `KEPT` seed in `crates/host/tests/events.rs` and each kept seed in `keys.rs` is shown (`HOST_TRACE=1` or the reducer) to reach its named cause. Docs: none.
- **Deprecate `DecksMeasure.recent` now the catalog is the 18-month window** (Z-add's egress review, 2026-11-29: "dated within two years of `measured`", so true of every catalog TWDA deck and the recent/older split says nothing; the fork's Teach tab filters on it, `DeckPanel.vue:683`, so it stays on the wire, a removal waiting for a major): the field documented deprecated and always true (`docs/protocol.md:794`), `crates/api` and the CHANGELOG (a minor, no removal), DESIGN:953 and the training skill's `--weak-decks` reworded, `crates/policy/examples/decks.rs:271-332` no longer computing a split; `GET /catalog`'s description (`crates/api/src/openapi.rs:88`) names the window; Z-train and Z-succubus told. Done when `schema_compat --check` is clean, the schema marks `recent` deprecated, and `grep -n "two years" docs/protocol.md DESIGN.md .claude/skills/training/SKILL.md` finds none of `recent`'s. Docs: docs/protocol.md, its CHANGELOG, DESIGN §3 "Bots on any deck", the training skill.
