# Principles

Human-chosen paradigms for `zero-vtes`. `/intake` checks every new ask against
this page; `reviewer` checks every diff against it. Overturning one of these is
valid work — violating one silently is not.

## Architecture

**The engine is a pure decision-request state machine.** `Engine`
(`crates/engine`, zero external runtime dependencies on default features; an
optional `snapshot` `serde` feature supports host Unlock-boundary checkpoints)
advances until a player owes a choice among two or more legal options
(`DecisionRequest`), auto-applying single-option windows (elision, `DESIGN.md`
§4.3). Two window primitives (`Rotation<Ordered>` for impulse/sequencing,
`Rotation<Polling>` for commitments) express all VTES timing.

**Card legality and execution derive from one representation.** Every card's
modes, abilities, requirements, and riders live as data (`cards/defs/`,
`cards/vampires/`) over KRCG's generated static tables (`crypt.rs`,
`library.rs`). Action masks are generated from those definitions — never
hand-written.

**The server is authoritative ("Engine-as-a-Service").** Online games run on
`engine.krcg.org` (`crates/api` ← `crates/host` ← `crates/server`, with
`crates/text` rendering English over `api` only). Hidden zones never leave the
server; copies are numbered per viewer; platforms consume only the versioned
wire contract (`docs/protocol.md`, `schema.json`, `openapi.json`,
`protocol.ts`) and never import or infer engine internals.

**Pure, unbiased Fisher-Yates shuffling.** No hand smoother or artificial draw
shaping: altering opening-hand or draw distributions warps 60-vs-90 card VTES
library math and crypt grouping. Randomness uses pure-Rust keyed `ChaCha8`
sub-streams (`library[seat]`, `crypt[seat]`, `effect`) with Lemire exact
bounded sampling (`crates/engine/src/rng.rs`, guarded by `tests/shuffle.rs`) so
localized rules fixes preserve replay trajectories (retaining legacy
`SplitMix64` only for pre-`2.42.0` record replay).

**Guidance, never an unnatural advantage.** Interfaces may help a player act on
table objects and filter out-of-moment noise (`prompt_mode: "smart"`), but must
never remind a player of a forgotten trigger, effect, or strategic threat.

## Rules and cards

**Card-printed data lives in definitions, never engine code.** Printed numbers,
card names, clans, and Disciplines belong in `cards/defs/` and `cards/vampires/`
(`tests/lint.rs` enforces the card-name ban). Every vampire definition quotes
all its printed text (`rules-qa 13.1`).

**Conditions are evaluated live, never snapshotted.** Even when no current card
appears to mutate a condition mid-resolution, evaluate it against live state.

**Legal no-op plays stay offered.** Cycling a card is a real VTES play; only
illegal targets are masked (`rules-qa 17.4`, with the owner's explicit
ash-heap-playability exception in `rules-qa 122.215`).

**Every ruling on an implemented card is accounted for.** `data/rulings-v5.csv`
maps every KRCG ruling to `test:<fn>` or `n/a:<reason>` (never `blocked:`). The
owner's judge rulings live in `docs/rules-qa.md` (cited as `rules-qa N.M`,
never renumbered) and `docs/rules-digest.md`.

**Changing a settled reading starts with a blast-radius audit.** Before
reversing a `rules-qa` item or standing engine rule, grep `rules-qa.md`,
`rules-digest.md`, `data/rulings-v5.csv`, definitions, and docs for every
citation, list sibling cards sharing the mechanism and chained interactions
(combats, referendums, replacements), and get the owner's word.

## Code

**Locality over DRY.** Co-locate what changes together. Extract a module,
trait, or enum variant only when its interface is much narrower than what it
hides, or when it expresses a distinct VTES mechanism (`cards/families.rs`,
`cards/slots.rs`).

**SoT for facts, repetition for shape.** Schemas, constants, wire ids, and
rules predicates live in one place. Similar-looking but causally unrelated code
stays separate.

**KISS means hazard-avoidance.** Big refactors are cheap; non-local
interdependencies and hidden state traps are expensive. Read `docs/hazards.md`
before touching any subsystem it names.

**Guards are for external input and runtime boundaries**, never dead branches
no card in the pool or message in the protocol can reach.

**Prefer exhaustive `match` on internal enums.** In classifiers and dispatchers
over `Effect`, `Modifier`, `Window`, `Requirement`, `Purpose`, `Interrupt`, and
`SceneResume`, avoid `_ =>` wildcards so adding a variant fails to compile
instead of silently falling through.

**Comments follow `docs/engine.md` §5 across all crates and scripts.** Keep:
(a) printed card text on definitions, (b) ruling citations (RD dates
`LSJ`/`ANK`/`PIB`/`RTR` and `vtes-advanced-rules` § first — including
general-principle rulings across cards — then `rules-qa N.M`), (c) 1–2 line
docs on non-obvious variants, and (d) one-line non-local traps invisible at the
call site. Delete card-by-card lists in core code, mechanism narration (belongs
in `docs/engine.md`), changelogs, comments repeating the docs or code, and all
parked-work markers (`tests/lint.rs`, `todo-lint`, and `comment-lint` hooks).

**No red builds.** Never report done over a failing build, test, lint, schema
check, ledger check, or `scripts/harness.py stale main`.

## Testing

**Boundary tests and property sweeps, zero mocks.** Test behavior through the
engine's, host's, and server's public interfaces, one test per invariant,
traceable to a ruling, `rules-qa` item, protocol clause, or docs claim. Use
property-style sweeps (`fuzz`, `perft`, `elision`, `events`, `keys`) for
non-local state invariants.

- Mocks are banned: test against the real engine, host, and store.
- Assert exact post-conditions (exact zone, cause, `!effect_only`, action
  ended), never weaker predicates that pass without the fix.
- Weakening or deleting a test that caught a bug, or re-blessing fuzz/perft
  goldens without attributing every moved seed, is a blocking review failure
  unless the declared behavior changed in the same diff.

## Review and git

**Every review finding is addressed.** The fresh-context `reviewer` returns
**blocking** or **advisory** findings; advisory means non-gating, never
ignored — fix it in the same change or route genuinely separable work through
`/intake`. "Looks good" is a normal verdict. Escalate to the owner after at
most two rejection rounds.

**One unit of work, one commit.** Code, named docs updates, and the deleted
`BOARD.md` line land together, carrying `Friction:` trailers (`correction`,
`review`, `surprise`, `check`, `reading`, or `none`) for `/upkeep` to mine.
Reference user-reported GitHub issues as `Reported in #N.` — never closing
keywords.
