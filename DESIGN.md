# zero-vtes — Design Document

A rules-enforcing VTES engine (100% of non-banned KRCG cards) and a self-play
deep-RL agent.

What the engine and the agent are, the decisions that hold and the engine's
phases (§11); the engine reference by mechanism is
[`docs/engine.md`](docs/engine.md). History lives in git; rules answers
live in [`docs/rules-qa.md`](docs/rules-qa.md), not repeated here. Sources:
the [VEKN rulebook](https://www.vekn.net/rulebook),
[vtes-advanced-rules](https://github.com/vtes-biased/vtes-advanced-rules) ("spec §x":
judge-level semantics, the spec for effect semantics), the
[play procedures draft](https://gist.github.com/lionel-panhaleux/766eedd27ff26ae30169508ddc6bf95c)
(shortcuts, declarations), the
[jol-rebuild](https://github.com/VTES-JOL/jol-rebuild) window taxonomy (studied, not
reused), card data from [KRCG](https://static.krcg.org/data/vtes.json).

---

## 1. Vision

1. **A fast, rules-enforcing VTES engine** (Rust): deterministic, replayable,
   driven through a serializable decision protocol any client can use.
2. **A self-play agent** (Apple MLX, AlphaStar-style scaled down) playing legal,
   competent, eventually strong VTES on 4–5 player tables across precons and
   TWDA decks.
3. **A pluggable bot**: the policy behind the engine-as-rules-oracle, a community
   training partner.

Non-goals (v1): open deck building, negotiation ("silent VTES": signals only
through actions and votes). Objective B (every non-banned KRCG card across all
51 sets) is complete (§3).

## 2. Prior art — what we take and what we reject

| Source | Take | Reject |
|---|---|---|
| **AlphaZero** | Self-play + policy/value net spirit | MCTS on true state (hidden info), two-player zero-sum assumptions |
| **AlphaStar** | Entity-transformer encoding, auto-regressive factored actions with masking, asymmetric critic (omniscient value net, legal-view policy), league training (main + exploiters + snapshots, PFSP) | Imitation bootstrap (no VTES replay corpus), TPU-scale compute |
| **Pluribus** | License to proceed without multiplayer equilibrium guarantees; fixed non-adapting strategy; cheap play-time compute | CFR/blueprint (needs short horizons and information abstraction VTES lacks) |
| **jol-rebuild** | Window taxonomy + anchor-card method, mechanics coverage checklist, convergent validation of impulse/sequencing | Client-first architecture, legality-as-guards (vs enumeration), permissive/enforced dual mode, card-text parsing for behavior |

VTES is turn-based with engine-enumerable legal actions and low per-decision
branching; the burden is rules complexity — the engine is most of the project.

## 3. Scope: card pool and decks

All 51 KRCG v5 sets (`1,820` crypt and `2,372` library non-banned cards) are
implemented. The original V5-era products sit first in `crypt.rs` /
`library.rs`; legacy cards and newer releases are appended in batches
(`ADDED_BATCHES` in `scripts/window_matrix.py`) so existing card indices stay
put for trained policies. New releases enter incrementally via the `add-cards`
skill.

- **The pool's counts**: DESIGN §11's count line (definitions) and
  `scripts/coverage.py` (the pool against KRCG's, the TWDA decks in it).
  V5 library by type: Master 124, Combat 63, Action 59, Action Modifier 53,
  Reaction 40, Equipment 23, Event 20, Ally 19, Political Action 19, Retainer 12
  (multi-type cards counted per type).
- **Engine pool = the whole pool**, Events included (conditional delayed
  replacement, tokens, global capacity/sect layers, randomness, mandatory unlock
  decisions). Playing an event is an optional discard-phase action, so events
  stress the effects framework, not the decision protocol.
- **Training decks**: deck families drawn per seat (`--decks`, beside deck
  indices naming decks one by one: `train.league.deck_list`): the 14
  full-size precons (Fifth Edition 7 · Anarch 4 · Companion 3, from KRCG's
  precon bundles, `krcg.sets`: 379 unique cards), the reviewed anniversary
  decks (`Deck::anniversary`), the Sabbat V5 precons (`Deck::sabbat`) and the
  TWDA decks of the last 18 months (owner, 2026-11-28; counted back from
  the archive's newest deck) fully in the pool (`Deck::twda`,
  `scripts/gen_twda.py`), capped at 3 versions of a deck (owner: decks
  sharing more than 25% of their crypt are the same deck; a precon is its
  deck's first version, else the biggest event's winner; a further version
  only with a library sharing at most 30% with each kept one). A seat
  draws a clan uniformly, then a deck of it, contested crypts dealt as they
  come (owner, 2026-11-28; the server's bots are dealt none beyond its
  rule, "Bots on any deck").
  The New Blood mini-starters are decklist data (`Deck::mini`) outside the
  roster — half decks, not legal (owner): never trained on; the
  singles-only cards (Fall of London, Echoes of Gehenna, part of Shadows of
  Berlin — all the events) are in no precon.
- **No V5 tenant**: burn replacement, bidding free-for-alls, torpor
  replacement outside combat (legacy cards serve all three: Reform Body's
  and Guardian Ghoul's burns replaced, Hostile Takeover's and Malkavian Time
  Auction's bids, Minor Boon; in combat the going-to-torpor step,
  `Step::GoingToTorpor`, serves Decapitate and Undying Tenacity).

The set list is configuration: extending toward legacy means adding cards and
enabling deferred windows, not changing the framework.

## 4. Engine architecture

### 4.1 The core inversion: decision requests

The engine is a resumable state machine. It advances deterministically until some
player must choose, then emits a **decision request**
(`DecisionRequest { seat, window: WindowLabel, options: Vec<Choice> }`; the
observation, built from the requester's legal view, is §5's). The answer is an
index into `options`: the entire interface for the network, scripted bots, the
fuzzer and human clients. One exception, at the protocol only (owner,
2026-11-14): a play naming any library card is one `name_card` option answered
with the card, the host mapping it to the engine's `FindCard` of that name
(docs/protocol.md §7); the engine and its log keep the index.

**Factoring rule**: combinatorial choices are decomposed into unit choices
(1 pool at a time, one target at a time, terms stepwise). No decision enumerates
a product space. This matches the auto-regressive policy head and the tournament
declaration protocol (play procedures §X.1).

**Determinism & replay**: a game is `(seed, [answers])`, the seed 128 bits
from OS CSPRNG (32 lowercase hex digits from Protocol `3.0.0`; legacy 53-bit
integer seeds remain replayable for `1.x`/`2.x` records); all randomness
(shuffles, random discards, coin flips) comes from the engine's own zero-dep
pure-Rust keyed `ChaCha8` sub-streams (`library[seat]`, `crypt[seat]`,
`effect`) with Lemire exact `below()` (`rng.rs`; pre-`2.42.0` records retain
legacy single-stream `SplitMix64` replay). The decision log (`Engine.log`, real
decisions only) is the replay format and the corpus of human games; host
records from `2.42.0` also emit per-turn Unlock-boundary `Entry::Checkpoint`
snapshots (base64+gzip JSON via `crates/engine`'s optional `snapshot` feature)
so offline replay can resync at Turn `T+1` after a mid-turn rules divergence.
Rewind = truncate + resimulate (the mechanism behind undo, §8).

### 4.2 Two window primitives

Everything with timing instantiates one of two primitives (`window.rs`) plus
deterministic auto-steps:

**Ordered window (impulse/sequencing)** — `OrderedWindow`, rulebook Sequencing:
offers rotate in a defined order (acting Methuselah first; directed → target
first; undirected → prey, predator; then clockwise); any play returns the impulse
to the acting Methuselah; closes when all pass consecutively. Parameterized by
ordering and legality filter (one `Window` per filter). The **as-played window**
(rules-qa 2.4) admits exactly wakes and cancel-as-played effects — no unlock
reactions, no in-play abilities. During an action it opens after every card play
(a wake there resolves before the played card's effect); in the master phase it
admits cancels only — the others may also play out-of-turn masters in the phase,
nothing else (spec §6.7.1).

**Unordered commitment window (polling)** — `PollingWindow`: no priority holder,
no reset. Repeated rotations from the acting Methuselah, clockwise; each offer is
an **irrevocable** commitment or a pass **without forfeit**; closes when a full
rotation passes consecutively, so every commitment reopens a response opportunity
for everyone before tally. The atomic unit is the **source** (spec §3.7.6): a
vampire or a Methuselah (Edge, card-discard ballots, Methuselah-vote effects);
a source casts all its votes at once, all agreeing; sources are independent.

They **interleave**: during polling, votes use the polling window while card plays
stay ordered and commit within the same rotation. Witness: **Scalpel Tongue**
(targets "vampires who have cast votes") — so per-vampire vote-cast state and
"referendum passing automatically" are engine-visible, and early-vs-late commitment
is strategically live; the rotation scheme preserves the option to wait at the
cost of a positional artifact within a rotation (§10.1).

### 4.3 Window elision — the formal analog of human shortcuts

> **Elision rule**: a decision request is emitted only if the player has more
> than one option. A request whose only option is pass is auto-passed; a forced
> move (single mandatory option) is auto-played.

Implemented in `Engine::run`: any single-option request is applied without
logging. Soundness: an auto-pass must be **observationally identical** to a chosen
pass from every other seat (no hidden-hand information leaks) — tested by
`tests/elision.rs` (a hand-swap counterfactual, §7.2). A forced move (a lone
option that is not a pass) has no counterfactual: its elision is the shared
`apply` itself. Elision is what makes self-play viable (only live choices reach the
network; credit assignment shortens accordingly). Every legal block attempt
is offered, one that cannot reach the stealth included (rules-qa 73.8:
every legal play), and stays prompted under `prompt_mode: "smart"` while
`Engine::block_can_reach_known` masks unreachable attempts for bots
(`zvtes_policy::reachable_blocks`; docs/engine.md §6.6, §6.24).

The human-facing shortcut protocol of the play procedures (binding shortcuts,
interrupt-and-rewind, "stops") is a client-layer concern on top of the decision
log (§8); training never sees it.

### 4.4 Workflow state machines

The rulebook's structures are taken literally as nested state machines (`Flow` in
`game.rs`, `ActionState`, combat `Step`, `RefStep`); each state is bookkeeping or
hosts a window.

- **Turn**: Unlock → Master → Minion → Influence → Discard, with phase budgets
  (master phase actions, transfers 1/2/3/4, discard phase actions). The master and
  discard phases are first-class offer windows (master plays and abilities with
  cancel sub-windows; discard-or-event as the discard phase action). Each of the
  active Methuselah's phases ends on an impulse rotation over the other seats
  (`Flow::PhaseRotation`, rules-qa 7.9), and a between-actions impulse rotation
  opens clockwise from the active Methuselah after each minion-phase action
  (`ANK 20210608`, spec §2.1.3). Unlock-phase ordering: §10.7.
  **Contest upkeep factoring**: each Methuselah settles *their side* of each
  contest during *their own* unlock phase, so no cross-player simultaneity
  exists; two of their own vampires claiming one title (rules-qa 3.1) are
  both settled there, in their order. Each contested object is a binary
  pay/yield decision (1 pool for a card, 1 blood for a contesting titled
  vampire); forced yields (no resource, torpor) are elided;
  gaining another title while contesting yields the contested one. Two broke
  princes resolve naturally: whoever's unlock phase comes first is
  force-yielded. Yielded cards burn with everything on them; a card whose
  rivals all yielded returns face up on its controller's next unlock phase.
- **Action** (rulebook "Detailed action flow"): declare (lock, announce card and
  choices) → as-announced window → block loop → [blocked: block resolution →
  queued combats] / [unblocked: resolution] → after-resolution window →
  possible **continuation** (Form of Mist re-enters the block loop with declines
  kept, spec §3.6.1). "After combat" and "after block resolution" share the
  single after-resolution window once all queued combats of the action finish
  (ANK 20250716, rules-qa 132.1); non-combat combat-starters there enter combat
  immediately and reopen after-resolution afterward (132.2).
  **Block loop** (spec §3.3): one ordered window, not a success/failure
  checkpoint. A declared attempt stays pending until all pass consecutively (any
  play voids prior passes), so third parties can still add intercept or strip
  stealth after the attempting Methuselah passes. At closure intercept ≥ stealth
  → block; short of it, the attempting Methuselah's pass in that round was
  its decline, and the open window goes on from the seat after it, never
  back to the acting one, whose impulse there is only the window's first
  and the one after a play (rules-qa 82.1). Failed otherwise (an effect,
  a lock, a toll unpaid), the loop returns to "no attempt" (rulebook B.4),
  where the same Methuselah may attempt again (spec §3.3). A pass **with no
  ongoing attempt is a final decline**, reopened only by a change of target
  (bounces: Deflection, Telepathic Misdirection — not the card Change of Target,
  which ends the action). Hence a third party's help cannot reopen a final
  decline; a reduction of stealth or intercept needs no attempt
  (spec §3.3, LSJ 20020612).
  **NRA** (spec §3.5.2): enforced in legal-action generation; locked on
  *resolution* (blocked counts, canceled-as-announced does not); identity by card
  **name** for played cards, by **copy** for cards in play; one bleed and one
  political action per minion per turn; other rulebook actions unrestricted
  unless a card says "cannot take the same action".
- **Combat**: rounds of {before range → determine range (alternating maneuvers)
  → before strikes → strike choice (acting first; a maneuver from a strike card
  or weapon commits the strike) → before resolution → resolution (combat ends
  first, else simultaneous) → prevention → damage → additional strikes → press
  → end of round}, with would-end replacement (Telepathic Tracking); combat
  ends at once when a combatant is not ready. Impulse-reset within each step
  (spec §2.1.1). "Acting minion" = the minion performing the action, blocked or
  rushed; the other is a "blocker" only if it blocked. Combats with no acting
  minion exist: first opportunity goes to the acting Methuselah's minion, else
  clockwise.
- **Referendum**: terms (stepwise, factored) → polling (unordered votes + ordered
  plays; "before votes are cast" is a requirement inside polling, not a window
  — a political referendum opens with a pre-vote stage for those cards, in
  the action's normal sequencing: spec §3.7.6) → tally → the action's
  after-resolution window.
- **Diablerie / blood hunt**: one workflow whatever the entry path; the blood hunt
  is a restricted referendum (vote sources only, no cards, no terms) inside the
  diablerie action, the after-resolution window after it.

Window names are specific (`ActionAsAnnounced`, not "interrupt") — one name per
legality filter.

### 4.5 Cards and effects: one representation, two derivations

> **Playability and execution derive from the same card representation.**
> There is no hand-written `can_play` separate from `execute`. The legal-action
> mask is *generated*, and therefore cannot drift from behavior.

- **Static data** (name, types, cost, disciplines, clan, capacity, group, title,
  requirements, burn option, ally body, labels) is generated from KRCG data —
  never hand-typed (`crypt.rs`, `library.rs`).
- **Behavior**: a card is a set of *modes* (its printed Discipline/type lines);
  a mode is `ModeDef { windows, actor, requires, target, terms, waives_needed,
  limit, effects }`; a `CardDef` adds in-play `abilities` (same shape),
  `riders`, trifle/out-of-turn/delayed-replacement flags, and takes its printed
  cost from the generated half. The **legality half** is a **closed data
  vocabulary** of named predicates evaluated by the engine — no card decides
  its own legality in custom code — so the mask is enumerated from data. The
  **execution half** is interpreted primitives (`Effect`, `RefEffect`) with
  custom arms where needed. In-play abilities have the same shape with an
  in-play source; continuous effects are layers; riders bind to named `Hook`s.
  Behavior is authored as sharded Rust data tables (`cards::defs` by primary
  `CardType`, `cards::vampires` alphabetically) keyed by printed name, checked
  by the compiler against the generated static half. Numeric terms are stepwise
  sub-decisions at play (Villein) or at the referendum's terms step (spec
  §3.1.1). - **Mask policy** (owner, rules-qa 17.4): the mask removes only what
  the rules or the card forbid — alternation, per-scope limits, "only when
  needed" (stealth/ intercept plays carry `StealthNeeded`/`InterceptNeeded`
  unless waived, rules-qa 3.2), "cannot be played with no damage to prevent". A
  legal play with no effect stays offered: cycling a card is common and
  deliberate.
- **Scopes**: layers (`Layer { scope, modifier, source }`) are `Scope::InPlay`
  (while the source is in play and present) or `Scope::Action` (dropped when the
  action ends). Round/combat state lives on `CombatCtx`/`Side`, action state on
  `ActionCtx`, per-phase/turn use counts on `GameState.phase_uses`/`turn_uses`.
  Everything conditional is **read live**, never snapshotted (docs/engine.md §6.5).
- Weird cards get custom code behind the same interface; the framework is sized
  against the stress set (§6), not the median card.

Semantics authority for requirements vs costs, cancellation vs replacement,
stacking, simultaneity, NRA, changing acting minion: **vtes-advanced-rules**.

### 4.6 State representation

Flat, arena-style, plainly cloneable, no interior mutability (`GameState`:
`seats`, `minions`, `cards`, `layers`, …; entries are never removed — flags mark
what left play). Zones per rulebook: ready / controlled / uncontrolled / torpor /
incapacitated / ash heap / hand / library / crypt (+ removed). Counters, Edge, pool, labels as
plain data. `GameState::hash` for replay checks. Card behavior resolved to static
tables (`cards::lookup` is indexed by library index). `GameState::format`: the
rules a game is played under, set as it is dealt — VEKN's two-player variant
for 2 seats (rules-digest §18.5), the rulebook's otherwise.

## 5. RL-facing surface

`Engine::run`/`choose`, the legal view, observations (`zvtes_env::obs`),
the batched pool (`crates/py`), the model and its PPO loop (`train/`);
§11.2 "Observations" and "Training" describe them, the omniscient critic,
the league and the remaining-deck tokens included.

- **Legal view** (`GameState::legal_view(viewer)`, a redacted `GameState`:
  `Hash + Eq`): what `viewer` may know — the state, every hidden card identity
  replaced by `HIDDEN` in place (zone sizes, counters, blood, pool and flags
  kept). Hidden: every seat's library and crypt (order unknown; a search
  shuffles; the cards Heart of Nizchetus puts at the bottom are hidden too —
  the policy remembers its own decisions), the viewer's own keeping their
  contents, sorted (owner: a Methuselah knows their decklist and
  sees every card leaving or entering their library and crypt — what remains
  is theirs to know, its order is not; a client shows them face down); another
  seat's hand unless `hand_visible_to` (Revelations [AUS], Owl Companion), but
  for its cards face up (Agaitas); another seat's research area (Research);
  another seat's face-down uncontrolled vampires (rulebook: a Methuselah looks
  at their own), a banished vampire's slot excepted (it left play in view of
  all); cards stored face down on a card (Shilmulo Tarot,
  `Effect::StoreTopCards`) or a minion (Hukros) except to its controller.
  Public: ash heaps, removed cards, minions and cards in play (contested cards
  keep their identity), counters, `held` counts. The rng is on `Engine`, not in
  the state. The action, combat and referendum contexts and the as-played stack
  are public (announced plays, targets, windows) except a card named from hand
  as a play or action is announced (`PlayCtx::named`, `ActionCtx::exchange`'s
  hand card), which need not be shown (advanced rules §1.14.2): the observation
  must redact it when it adds the contexts. Owner's calls: the banished slot and
  contested cards kept public; a vampire revealed on its way to the uncontrolled
  region (`RevealCryptTop`) hidden like any other.
- **Dual observations**: every request carries the decider's legal view; training
  can also request the omniscient view for the asymmetric critic. Nothing
  omniscient reaches the policy.
- **Options as feature vectors**: the policy scores the options presented
  (pointer-network style), not indices into a fixed vocabulary — pool growth
  changes data, not network shape.
- **Batched stepping**: `crates/py`'s `GamePool` advances N games to their
  next decisions and returns the batches for one GPU inference; the
  serialized protocol is for clients.
- **Encoding sketch**: entity tokens (players with relative-seat encoding,
  minions, hand, in-play cards, packed ash heaps, last public choices, cards
  revealed to all, §11.2), transformer trunk, auto-regressive head over
  options; the viewer's remaining deck pooled onto `T_SEAT[0]`
  (`train/model.py`); reward = tournament scoring (VPs, GW) — a
  potential-based shaping by the position, tried in p15, cut the rushes
  and was dropped (§11.2 "p15"; `--shaping` kept), as was a survival
  shaping; league = current agent + snapshots + exploiters + scripted
  bots, PFSP (`train/league.py`); decks × seats sampled per episode.
- **The seats' context** (`zvtes_env::context::seat_features`, `SEAT_CTX_LEN =
  74` per seat): every observation carries per-seat `Obs::seat_ctx` in relative
  seat order (injected onto `T_SEAT[0..N]` beside `obs_mech` and packed
  `ash_ids`): live board/lunge/star counts, live vote ledger and title classes,
  ready-vampire Discipline ceilings, non-ash gameplay profile/peaks from
  `Engine::profiles` (`zvtes::profile`), and public mandatory unlock drain
  (`V8`). Public only (the legal view's encoding equals the full state's,
  `crates/env/tests/obs.rs`). Narrow `V7` (`73d`) checkpoints zero-pad
  appended columns on load (`remap_vocab`, `Net::load`).

## 6. Window census (V5 pool)

The per-card truth is [`data/window-matrix-reviewed.csv`](data/window-matrix-reviewed.csv):
every library card classified per *mode* by play window plus flags (delayed
replacement, out-of-turn, in-play granted actions, bounce, …), hand-reviewed and
owner-arbitrated (rules-qa 2.2–2.5).
[`scripts/window_matrix.py`](scripts/window_matrix.py) generates the draft
and, with `--check data/window-matrix-reviewed.csv`, verifies it still
reproduces the reviewed matrix — the regression check against card-data updates. `gen_library.py` takes
the windows from it. The plays test checks that split modes' windows cover the
matrix exactly.

Scale of the V5 pool (a regex census, indicative): prevention ~30 cards,
polling ~47, press 18, additional strike 11, events 20, cancel-as-played
9, wakes 5, bleed redirect 5; torpor/burn replacement and bidding **0**.

**Stress set** (the framework had to express these; all defined):
Archon Investigation · Scalpel Tongue · Form of Mist · Telepathic Tracking ·
Deflection · Eyes of Argus · Sudden Reversal · Consign to Oblivion · Immortal
Grapple · Blur · Villein · Homunculus · Anarch Revolt · Kine Resources Contested ·
a contested unique and a contested title (`tests/mechanics/contests.rs`,
`game.rs` unit tests).

## 7. Testing strategy

The engine's value is trust; trust is measured, not asserted. One test profile,
`ci` (release optimizations with debug assertions and overflow checks,
incremental): `cargo test --profile ci`, about 25 s for the full check after an
engine edit on an Apple M3.

### 7.1 Rulings as tests

`data/rulings-v5.csv` is the ledger: the vtes-rulings YAML (card-keyed prose with
provenance — hand-translated, not generated) filtered to the pool. Every row on an
implemented card (`DEFS` or `VAMPIRES`) carries a `status`: `test:<fn>` (a
`#[test]` under `crates/engine/tests/` whose comment cites the row's references;
new ones in `tests/rulings.rs`) or `n/a:<reason>` (not engine-observable, or the
card is only the ruling's example); never `blocked:`, a gap a ruling names being
built with its card. Rows on unimplemented vampires have no status yet.
`scripts/rulings_v5.py --check data/rulings-v5.csv` verifies the ledger against
the tests offline; regeneration keeps the statuses of unchanged rows and drops
reworded ones as stale. The invariant is the ruling's assertion: a script is
corrected as a script (fixture, window order), but engine behavior is never bent
to a script — a real divergence is fixed in the engine. Scenario tests are
decision scripts using KRCG card names.

### 7.2 Property fuzzing

`tests/fuzz.rs`: random-legal games from the opening, a seeded midgame, and one
table per card family (each new family gets its own `random_games_with_*` test and
coverage keys). Invariants: card and counter conservation modulo explicit sources
and sinks (`Seat.removed`, cards stored or face down on banished vampires), no
negative resources, capacity ceilings, every card in play has a living
controller, a game ends only with ≤1 Methuselah or at the time limit, step budget
(every window terminates), no empty request, decision-log resimulation reproduces
identical state hashes (every 4th seed; the goldens pin the rest). A fixture
plays one and a half times the seed where its last coverage key first
appears, rounded up to ten, 30 to 300 (`FUZZ_STATS=<file>` appends each
fixture's last key and CPU time; the openings play 300): depth is the weekly
sweep's, not every run's (owner, 2026-11-20: "fuzz is far too long").
`FUZZ_QUICK=1` plays each fixture's first 16 seeds, checking the invariants
and replays only (no goldens, coverage keys or ousts): the confirmation run
in the middle of a change. `FUZZ_SEEDS=n` sweeps deeper:
weekly at `main`'s tip, with the host's `HOST_SEEDS` (`scripts/sweeps.py`, 600
and 400 seeds; Z-main's schedule, never beside a training run), its report in
the main checkout's `data/sweeps/`, a failure through `intake` and its seed
kept. A fixture's seeds play across threads, a seed a core over all the
fixtures (`Core`), merged in seed order; a failure is the lowest failing
seed's, and `FUZZ_TRACE` plays on one thread. On the 12-core machine the
suite takes about 2,900 core-seconds (5 minutes' wall, more under load),
the quick run about 500 (a minute), most of it the engine's (2026-11-20).

`tests/elision.rs`: elision's observational equivalence (§4.3), from the opening
and three fuzz tables (`tests/common/tables.rs`), 100 seeds each. At every real
request to X whose options are one hand-independent option (a pass, the hand
strike) plus plays from hand, a clone gets X's hand swapped for as many copies
of a card X cannot play (a clan none of X's minions has) and must elide X's
window; the actual game takes that option, the clone follows its choices, and
until X's next real request the requests to others and `legal_view(Y)` for
every Y who cannot see X's hand (with the action, combat and referendum under
way) must be equal. A card of X's made public (Revelations looking at one
distinct card) ends the comparison. Coverage keys per window and role: blocks
and reactions, modifiers, strike, maneuver, press, polling, Sudden Reversal and
Direct Intervention out of turn, as-played cancels.

`crates/host/tests/full_pool.rs`: full-pool property sweep partitioning all
`LIBRARY` and `CRYPT` cards across 20 5-player games and checking copy
conservation (`zvtes::copies::census`), non-empty decision requests with no
panics, `GameState::legal_view` non-leakage for every seat, and host
event-reducer consistency (`reduce::Table` / `reduce::check`) on every step.

`crates/engine/tests/shuffle.rs`: 100k-deal statistical suite guarding the
keyed `ChaCha8` Fisher-Yates shuffle and Lemire `below()` — 60-card library and
12-card crypt chi-squared uniformity, opening-hand card frequencies, 90-card
intra-deal and cross-seed autocorrelation, Lemire `below()` uniformity, and
per-seat/zone sub-stream isolation + 128-bit key sensitivity.

### 7.3 Golden replays

`tests/golden/<fuzz test>.txt` pins every §7.2 game, checked in the same sweep
(no extra runs): per seed the real decisions, final turn, VPs and state hash,
and a checkpoint every 64 decisions — the low 32 bits of an FNV fold of each
decision (window name, seat, option count, choice) and of the state hash at the
checkpoint. A mismatch names the test, the first diverging seed (and how many
differ) and the 64-decision range of its first divergence, with the command
tracing it (`FUZZ_TRACE=1 SEED_FROM=n`, decisions numbered). An intended change
re-blesses: `GOLDEN_BLESS=1 cargo test --profile ci --test fuzz`; a missing
file fails, a partial sweep (`SEED_FROM`) skips the check. Identical in every
profile; the state hash is stable on 64-bit little-endian targets (lengths hash
as `usize`).

### 7.4 Coverage checklist

Every mechanic answers "where is it handled, where is it tested" — docs/engine.md
§6 is that map. The in-play hook vocabulary is closed: every hook has
tenants (the `Hook` enum's docs, docs/engine.md §6.11).

### 7.5 Perft-style counts

`tests/perft.rs`: the real-decision sequences to depth k (elided windows do not
branch; a game over is a leaf) from 7 positions — the opening, two random-play
midgames (canaries: any earlier change moves them), and scripted ones: an action
against modifiers and reactions, a blocked bleed's combat, a political action's
terms and polling, a master phase. Pinned with a per-window breakdown (decision
nodes, options offered) in `tests/golden/perft.txt`, so a legality regression
names its window; re-bless with `GOLDEN_BLESS=1 cargo test --profile ci --test
perft`. 0.2 s. Speed baseline (`perft_speed`, ignored,
depth +1, one `Engine` clone per step, one thread): ~0.6 M steps/s on an Apple
M3 (0.17 M on the later midgame/5).

## 8. Community surface

- **The contract**: `crates/api` (serde only, no engine; semver,
  `docs/protocol.md`): JSON messages per seat over one WebSocket a game.
  Served by `crates/server` on `engine.krcg.org`, the only host: the
  server is authoritative (hidden information stays hidden, every game
  logged, one engine version for everyone; `docs/online-plan.md`). Any
  platform plays through it, the server enforcing the rules; `zvtes-web`
  (`zero.krcg.org`, `docs/web-ui.md`) is the first-party client.
- **Human ergonomics layer** (`crates/host`, not in the core): what a
  human needs beyond the decision protocol — undo by log truncation and
  resimulation, delegating `prompt_mode: "smart"` filtering to
  `Engine::smart_filter`; the play-procedures document is the spec.
  `crates/text`: the optional English renderer, over the api only.
- **Bots**: server-side, the network's weights (`.zvp`, `train/export.py`)
  run on CPU by `crates/policy`, the scripted bots beside them.

## 9. Performance targets

- Engine step: µs-scale; a full 4p random-legal game in low single-digit ms.
- Self-play: thousands of concurrent games per box, NN inference the bottleneck.
- Full determinism under fixed `(seed, answers)` across platforms.
- Measured (`cargo run -p zero-vtes-engine --release --example perf`, the
  fastest of 5 batches; Apple M3, engine 8fcaaa3, 2026-10-25): a random
  4-seat precon game about 5.3 ms (92 turns, most to the 100-turn limit,
  520 decisions), 10 µs a decision: just above the game's low
  single-digit target; on a machine busy with other builds, its efficiency
  cores, up to 14 ms.

## 10. Explicit modeling decisions

Recorded so nobody mistakes them for oversights:

1. **Polling serialization**: free-for-all vote casting is serialized as repeated
   no-forfeit rotations from the acting Methuselah, clockwise (§4.2).
   Order-dependent edge cases (Scalpel Tongue) are preserved; pure simultaneity is
   not.
2. **Silent VTES**: no negotiation channel; deals are social, never mechanical.
3. **Elision**: provably-empty windows are skipped by the omniscient engine;
   observational equivalence is an invariant; live-play pacing tells are a
   client concern. 4. **Deferred windows**: burn replacement, bidding and
   torpor replacement outside combat — no V5 card opens them; the legacy cards
   that do bring their own interrupts, no general window (§3). 5. **Fixed
   decklists**: the training decks of §3; deck building is out of v1. 6.
   **Tournament scoring as reward**: VPs + GW. Time limit `TURN_LIMIT` = 100
   player turns (owner), checked at the turn boundary, 0.5 VP per survivor;
   training and evaluation tables draw 60–90 per game (owner;
   `Engine::time_limit`); VPs stored in half-points (`Seat.half_vps`);
   `GameState::game_win` = 2+ VP and a strict lead, ousted or not (a tie is a
   draw). Tournament withdrawal: 0.5 VP, an unlock-phase decision (rules-qa
   90.9); network seats never take it (`zvtes_policy::untrained`, in training
   and served), scripted styles score it under Pass, `random` plays any legal
   option. 7. **Unlock-phase ordering** (spec §5.2.1; rules-qa 3.7): cards
   unlock first, unordered; then one ordered window in which the active
   Methuselah settles their mandatory effects (contest upkeep and pending
   riders: `Pending::{Rider, Contest}`) in the order they choose among their
   optional ones (the Edge's pool, abilities), and cannot pass before the
   mandatory ones are done; the other players' unlock-phase abilities follow in
   rotation, the impulse returning to the active player after each — the Edge's
   pool still on offer then, lost once everyone passes. 8. **Mid-combat
   ousts**: a pool loss inside a combat (Fame's torpor rider) ousts at once
   (`apply_damage` reports the flow moved on). If the active Methuselah is
   ousted the turn passes with the action and combat torn down; if the
   opponent's Methuselah is ousted their minion leaves with them, the combat
   ends at once (no end-of-round window), and the action resumes at its
   after-resolution window without the ousted seat; a directed action whose
   target left is not continued (Form of Mist masked). Two seats left ends the
   game.

## 11. Phasing

### 11.1 Phases and slices

Engine foundation (`P0`–`P2` V5 pool, `P3`–`P4` training/league, `P5` online
host, and Objective B legacy card rounds through Round 37 across all 51 KRCG
v5 sets) is complete; `git log` holds the per-slice history (rounds 21–37 are
named by their `rules-qa` batch). Current post-v1 sequencing lives in
[`docs/roadmap.md`](docs/roadmap.md).

### 11.2 Policy surface and training runs

The engine reference by mechanism is [`docs/engine.md`](docs/engine.md) (owner,
2026-10-14: the engine guide for implementers and reviewers). What stays here
is the policy side: the bots, the observations, the training, the bot layer
around the network, the measures, what measurement settled, and one entry a
run. The full run journal to p17, cut on 2026-11-09: `git show
47bf76e:DESIGN.md`, §11.2.

**Bots: agents and scripted styles** (`agent.rs`: `Agent`, `RandomLegal`,
`play_out`; `zvtes_env::bots`: `Scripted`, `Style`)
- `Agent::decide(&Engine, &DecisionRequest)`: a policy may read the engine, but
  only what its seat's legal view shows. `crates/env/tests/bots.rs` answers
  every 3rd decision of bot tables again from `legal_view` (a bot reads the
  action's `seat`, `acting`, `kind`, `bleed_target`, `directed_seats`, the
  referendum's `caller`; never `ActionCtx::card`/`exchange`, which name a card
  from hand and are not redacted). `Agent::fork`: a copy of the agent as it
  stands, for an undo against bots (the host's `Session::solo`).
- The scripted styles score the options of the windows that define a style;
  everything else scores 0, ties broken by a seeded draw ("random with a
  spine"). Deck-agnostic. Common to all: master cards played rather than
  passing; contests paid; influence brings out every funded vampire, transfers
  onto the slot nearest funding while under a vampire target (3; wall 4) and
  above a pool floor (6; wall 8), draws from the crypt with at most one
  uncontrolled vampire left, never withdraws; hunt when empty or under a third
  of capacity (wall: half); striking or preventing combat cards over other
  combat cards over the hand strike; the discard phase discards a card no
  controlled minion could play; own referendums voted for (Edge and political
  cards burned for them), everyone else's against; political actions taken.
  Referendum terms: damage at the prey when it may be named, else the
  predator; gains to the caller; minions to banish, expel or lock among the
  prey's and the predator's at random; titles on the caller's own; the clan
  with most of the caller's vampires (owner, 2026-09-27). A failed block
  attempt is not repeated with the same minion in the same action; an attempt
  that cannot reach the action's stealth (`Engine::block_can_reach_known`) is
  offered (rules-qa 73.8) but scores below the pass (owner, 2026-10-15).
- Aggro-bleed: bleeds with every minion (the biggest first), plays bleed
  modifiers, blocks only actions directed at it. Wall: keeps one ready unlocked
  minion home (other actions only with two or more), blocks everything, plays
  intercept. No vote style (owner, 2026-09-27). Against three random seats
  aggro-bleed wins 94% of games, wall 83%; two of each at one table, aggro 1.51
  VPs a seat, wall 0.49; 2–5 ms a game. Too weak to train against or evaluate
  by since p9 (owner, 2026-10-10).

**Observations** (`zvtes_env::obs`: `encode`, `Obs`, `schema_json`)
- One request as its seat sees it: tokens — seats in relative order (pool, VPs,
  Edge, zone sizes, prey/predator, phase budgets), minions in play (contested
  ones too), the viewer's virtual hand (`Choice::Play` indexing), cards in play
  (host as a pointer), uncontrolled slots (the viewer's face up, others'
  `HIDDEN` but a banished one), what remains of the viewer's own library and
  crypt (a token per card with its copies, never the order), the political
  referendum under way (`T_REFERENDUM`: its card, the votes cast so far, a
  chosen clan, its terms on the tokens they name), a last context token
  (window; action kind, acting minion, bleed target, stealth, bleed amount;
  combat minions, range, round; referendum caller, calling minion or
  diablerist). Each token: ids `[type, vocabulary, pointer, pointer]` and
  `TOK_F` floats. Options: ids `[choice kind, vocabulary, pointer ×3]` (hand
  card, actor, target; the source of an ability; the minion, seat, card or slot
  named) and `OPT_F` floats (amount, favor, mode, zone, title contest, action
  kind). A card or minion an option names carries its identity too.
  Vocabulary: crypt, library, hidden, windows, clans.
- `crates/env/tests/obs.rs`: the encoding of the full state equals the encoding
  from the seat's legal view (every 2nd decision of bot, random and fuzz-table
  games; a planted leak of face-down vampires fails it), and every pointer
  names a token. Ash heaps, removed cards and cards stored on cards are sizes
  or tokens of public identity; `ActionCtx::card` is never read.
- Versions (`obs::Version`, a network's `obs`): a network reads the encoding it
  was trained on, the pool each network's (`net_obs`), the critic the
  learner's; a `.zvp` carries `obs N` (`7` or `8`) and `crates/policy`
  encodes with the file's version, so a new version needs a server built with
  it. Pre-`p23` versions (`V1`–`V6`, legacy ash-heap tokens, flat `Obs::ctx`,
  and the 96d v5 mech table) were dropped post-`p23`, leaving `V7` (retained
  for `served-p23`:
  packed `ash_ids`, per-seat `seat_ctx`, `obs_mech`, `T_EVENT` last `HISTORY`
  = 32 public choices via `game::public_choice`, `T_REVEAL` last 8 revealed
  cards, `T_ACTION_CARD`, `TOK_F = 72`, `OPT_F = 28`, `MECH_DIM = 108`,
  `SEAT_CTX_LEN = 73`) and `V8` (collapsed `p24` version: asymmetric
  `tok_ptr_a`/`tok_ptr_b`, pre-trunk `host_agg`, AST target polarity +
  `OPT_F = 32`, scalar magnitudes + controller upkeep `MECH_DIM = 117`,
  `seat_unlock_drain` `SEAT_CTX_LEN = 74`, un-aliased `UnlockInfernal`
  (`choice_kinds = 67`, `token_types = 78`), live pool-cost/card pointers on
  `BurnPool`/`PayToCancel`/`PayContest`, `Withdraw` history, and tactical
  free-slot features; `V8`-only columns/rows zeroed for `V7` for exact step-0
  warm-start from `served-p23`).

**Training** (`crates/py`: `zvtes_py.GamePool`, `replay`, `schema`,
`deck_names`, `deck_families`, `vocab_keys`; `train/`: `model.py`, `ppo.py`,
`league.py`)
- `GamePool(n, seats, seed, rotate, decks, budget, keep_logs, tables,
  time_limits)`: N games, each waiting on one network's decision; seats are
  "net:k" (a network answered from Python, 0 the learner), "random", "aggro"
  or "wall" (answered inside); decks drawn per seat from `decks`. `queue(specs)`
  replaces the tables new games take (4 or 5 seats, or 2, the two-player
  variant). `observe()` pads the batch (an `agent` column: the network to ask);
  `act(actions)` advances every game in parallel (rayon) and returns the games
  finished (seed, time limit, decks, seats, half-VPs, turns, truncated, log).
  Each game draws its time limit in 60–90 player turns (owner, 2026-09-28): 0.5
  VP per survivor, counting toward the game win (2 VP + 0.5 with a strict
  lead). `replay(seed, decks, log, time_limit)`. A game over `budget` decisions
  is cut (§11.3); a game the engine panics in ends as a truncated `panic`
  episode named on stderr with what replays it, its chains dropped (`panics`
  in the rollout's statistics).
- Vocabulary keys (`obs::vocab_keys`: `crypt:<KRCG id>`, `library:<KRCG id>`,
  `window:<k>`, `clan:<name>`): checkpoints record them; loading under another
  vocabulary moves each embedding row to its key's new id, new keys fresh,
  appended choice kinds and their event token types at zero
  (`model.remap_vocab`; the optimizer's moments dropped) — a card round keeps
  trained networks.
- Model: token embedding (vocabulary + type + features + asymmetric pointers
  `tok_ptr_a`/`tok_ptr_b`, pre-trunk `host_agg`, `B1` mechanical projection
  `mech_proj` over `zvtes_env::mech`, role-bucketed copy-weighted deck summary
  `deck_mech`, and per-seat `SEAT_CTX` injected into `T_SEAT[0..N]`),
  transformer trunk (`d=256, L=4` for served `p21`–`p23`; `d=96, L=2` CLI
  default); each option scored via `OptAttn` option-to-tokens cross-attention
  plus option kind, identity, features, pointers, and context token.
- PPO: a trained seat's decisions form its chain, rewarded at the end by (VPs +
  `gw_weight` × game win) / 5 (`gw_weight` 5, owner 2026-10-10: an oust then
  being ousted should pay little, a win much); γ 1, λ 0.95; truncated rollouts
  bootstrap from a chain's last decision. Entropy bonus adaptive toward
  `entropy_target` 0.65 (×1.1 or ÷1.1 after each update, within [0.001, 0.2],
  kept in the checkpoint): every early run peaked near 0.64 and declined under
  ~0.6. Minibatch 1024, dense option scoring (`Policy.__call__`) with fixed
  `(B, T, O, K, A)` bucket ladders (`ROW_BUCKETS`, `TOK_BUCKETS`, `OPT_BUCKETS`,
  `DECK_BUCKETS`, `ASH_BUCKETS`, padding masked), `(tok_bucket, opt_bucket)`
  minibatch sorting, and `attention_budget` chunking so `mx.compile` caches a
  tiny set of shapes without ragged recompiles; rollout and minibatch updates
  batch lazy GPU graphs into one `mx.eval` sync per step/minibatch, sidecar
  aux uses token-only `Policy.forward_aux`, and GPU runs use `bfloat16`
  matmuls/attention/pooling with `float32` master weights, heads, and Adam
  moments (`--bf16`, bounded 4 GB allocator cache). Checkpoints are single-file
  `.safetensors` archives with embedded JSON metadata.
- The omniscient critic (`critic`; `model.Critic`, `obs::encode_critic`): the
  learner's values come from a separate network reading `encode`'s tokens plus
  every other hand and every face-down uncontrolled vampire, trained on the
  same returns (its own optimizer); the policy plays from the legal view only.
  A new critic, or a change of `obs` or `gw_weight` on resume, trains alone
  for `critic_warmup` (10) iterations, the policy frozen.
- The league (`--league true`, `train/league.py`): each table 4 or 5 seats, one
  the learner's, with `--exploiter true` one the exploiter's (a second trained
  network playing only the learner's tables, frozen into the pool and
  restarted from the learner's weights once the learner beats it under
  `exploiter_beaten` or after `exploiter_reset` iterations; at its own rate,
  `--exploiter-lr`, and on one deck, the next of `--exploiter-decks` at each
  restart, its retired copies keeping it, but at a table begun from a human
  game, which keeps that game's decks), the others by PFSP (weight (1 −
  p)² + 0.02, p the learner's beat rate against that seat) among the bots and
  the learner's last snapshots — or, with `--opponents a.safetensors,b`, frozen
  checkpoints only (owner, 2026-10-03: "the opponents should be good enough to
  learn from"; each reads its own encoding), with the exploiter's retired
  copies at the training tables (never the evaluations', `vs_held` included).
  The learning rate tapers to `lr_final` × `lr` at the last iteration.
  Evaluation every `eval_every` (20): the learner at every seat against every
  order of the opponents (`eval_tables`: a fixed seating once made fake
  plateaus and fake gains), all games at once, `vs_frozen4`/`vs_frozen5`
  (VPs + `gw_weight` × wins, averaged); `best.safetensors` moves only when a
  candidate within `best_margin` (0.05) of the best is beaten again on
  `best_seeds` − 1 more seeds.
  Game-win benchmarks at a 5-seat table (owner): over 16% very good, over 30%
  very strong, near 50% top level.
- Imitation (AlphaStar's recipe: RL leads, the human term guides): `--bc`
  over the records, `--bc-coef` 0.02 (0.1 moved the policy too much),
  `--bc-every 4` (its term on every 4th minibatch at 4× the weight); only the
  human who won a game played out (owner, 2026-10-15), among the options they
  were shown (a record's `shown`, read from the entry each decision took);
  held-out games named with `--bc-held-games` (out of imitation and starts);
  `--bc-weak-weight`, `--bc-games-weight`, `--bc-combat-weight` weight by
  deck, by game and on the combat entries (a rush or a block declared, p19:
  `replay_decisions`' `combat`, logged `bc_combat`). Each iteration logs
  `bc_nll`, `bc_val_nll/acc` (held out) and `bc_fit_nll/acc`.
- Starts (`zvtes_host::start`, `GamePool(replays=)`): a training table begun
  from a decision in the last four fifths of a human game (`--starts`,
  `--start-tables`), every library and crypt shuffled again at the branch,
  hands, the uncontrolled region and the table kept, the time limit at least
  the position's turn + 20; `--start-winner` puts the learner in the winner's
  seat of a human win (p17). The trainer reads players' games only (played
  out, a human seat, not a test client's; owner, 2026-10-29).
- `--deck` pins the learner's deck at its tables and evaluations, over the
  weak-deck routing (the exploitability probe's).
- `--opponent-decks`, `--opponent-deck-rate`: that share of the frozen
  seats at a table not begun from a human game plays one of those decks
  (p19: the rush decks, `waste --by-deck`'s rush offered).
- **Stage 2 (`obs=6`, `d22` → `p22`, `docs/bot-v2.md` §7)**: `108d`
  `vocab_mech` + `5,700 × 108` compile-time `mode_mech` via `opt_ids[5]`,
  `TableView` parity in `TOK_F = 64` (live action/block/symmetric combat
  scoreboard, `T_ACTION_CARD`, live minion/slot/hand stats, Critic-only timeout
  clock), packed `ash_ids` pooling + per-seat `SEAT_CTX` (`73d`) + `obs_mech`
  (`108d`) + `deck_mech` injected onto `T_SEAT[0..N]`, masked `T_SEAT` value
  pooling, `opt_ctx`, subsampled full-game episode sidecar + distributional
  `(GW, VP)` Critic + stripped `T_SEAT` Policy aux heads, nudge-free `.zvp`
  (`nudges 0`) via cross-obs precomputed-logit distillation, turn-clocked GAE,
  normalized entropy, `AdamW`, masked label-smoothed/tapered BC, hybrid
  snapshot + `NashPG` EMA-KL league (`vs_2v2`), `B4.1` vote-aware coalition
  politics, and depletion-aware without-replacement `B5` search.
- **Stage 3 foundation (`obs=7`, `docs/bot-v2.md` §7.7)**: widens `TOK_F` to
  `72` and `OPT_F` to `28` (minimum supported version after `V1`–`V6` were
  dropped post-`p23`) to expose live `F_PREY`/`F_PREDATOR` on
  `T_MINION`/`T_CARD`, action bounce/role/lethality and viewer unlocked count
  on `T_CONTEXT` (`C7_*`), and option target-role, remaining-unlocked, and
  open-window `DeclareBlock` reach/margin on `OPT_F` (`O7_*`); exports optional
  `seat_return_head` + `seat_draw_head` in `.zvp` files for
  `Net::public_value` and opt-in `B5 ΔV` leaf scoring (`SearchCfg::dv_scale`,
  keeping `B5` off on `NETWORK`); packs batched linear weights into 8-row
  panels for zero-dep tiled CPU GEMM (`crates/policy`); and adds a silent
  `winner_only` fast path to `zvtes_py.replay_decisions`
  (`Replayer::new_silent`) for BC loading.
- **Human games as data** (owner, 2026-10-03: "use the game log as a teaching
  vector"): a record replays exactly, every decision as (observation,
  options, choice) for any seat (`zvtes_py.replay_decisions`,
  `crates/py/src/human.rs`), by meaning (a decision entry's `choice`, its
  option key, not its index, so an option change does not stop a game; generic
  `Pass`-imputation marks newly added optional windows `imputed: true` so BC
  loss in `train/ppo.py` and agreement metrics in `train/assess.py` skip them;
  a mid-turn rule divergence recovers via `Replayer::resync` at the next Turn
  `T+1` `Entry::Checkpoint`, reported in `resyncs`).
  `uv run python -m train.assess <replay.json> [checkpoint]` shows the human's
  choices the policy finds least likely. The corpus: `data/records/` (curated,
  committed, README) and the harvest (`data/server-records/`, ignored); a
  record from protocol 2.4.0 on carries a position digest and stops (or resyncs
  at Turn `T+1`) at the first divergence.

**The bot layer** (agent behaviour around the forward pass, applied alike by
the training pool, `NetAgent` (the server) and the examples; every option
stays offered and legal, rules-qa 17.4)
- **Default politics** (`zvtes_env::politics`; owner, 2026-10-04, after p4-vote:
  terms a coin flip, votes against its own interest; rewards could not teach
  it, a few decisions a game scored at its end): terms moving pool by rule
  (damage to the prey, then the predator, the caller only when forced; gains
  to the caller); votes masked by table-aware `seat_favor` across `me`,
  `prey(me)`, and `predator(me)` (supporting cross-table prey harm, opposing
  prey bloat ahead of small self-gains, leaving close self-vs-prey trade-offs
  open to the policy, covering `BloodHunt` and audited `RefEffect`s, with
  `polices_table` and `kingmaking_oust` taking precedence under
  `coalition_mask`), Pass masked while a free right-side vote is left (in
  Business Pressure's `PoolForVotesRound`, pool burns are never free: masked
  out whenever forced, pool <= 1, neutral, already ahead on public votes, or
  over the referendum's pool budget / safety floor); Banishment and Expulsion
  on a neighbour's minion (the network picks which); Revolutionary Council on
  the prey's pool and the others' locations; Disputed Territory for the
  caller; titles on the caller's biggest vampire; Consanguineous Boon naming
  the caller's main clan. Other referendums stay the network's.
  `tests/default_politics.rs` checks terms and masks over random games.
  Permanent (owner, 2026-11-09: no longer to be relaxed).
- **Chores** (`zvtes_policy::chores`; owner, 2026-10-08: "options a human is
  allowed to forget, but it's never good to do so"): Pass masked when the
  Edge's pool or a hunting ground's free blood is offered; optional effects
  rulings call never worse (Fever Pitch, Cursed Abattoir's counter); and
  strictly-dominated plays withheld whenever another option exists (own
  nightmare counter, same-cost strictly inferior modes, futile 0-blood torpor
  rescues, full-blood pure `BloodToTarget` abilities, voluntary immediate or
  same-phase mandatory lethal pool burns, and same-turn same-slot `+1/-1`
  influence reversals without a transfer trigger). No measurable strength lost.
- **Served temperature (`zvtes_policy::profiles::NETWORK`)**: temperature `0.5`
  on raw un-nudged logits (`0.5` against `1` is worth ~`+0.17 VP` a seat).
  Legacy additive logit `Nudges` (`opt_bias`) were retired in `p22` and deleted
  post-`p23`.
- **Futile blocks masked** (owner, 2026-10-15):
  `zvtes_policy::reachable_blocks`, the outermost mask of `NetAgent` and the
  pool: a network never attempts a block that cannot reach the stealth (no
  network told futile from reachable, 61% taken), a window of only futile
  attempts passes without asking it.
- **Opponents that punish** (`zvtes_env::habits`; owner, 2026-10-04: the bots
  tap out, keep no blocker, never rescue or diablerize, and no opponent at
  their tables punishes it): a `net:k+habits` frozen seat rescues its own
  vampire, burns another's card as the Ⓓ action it grants, diablerizes
  another's vampire in torpor, keeps its last ready minion home
  (`--habit-seats`, `--habits`; `vs_habits4/5`). Forced on the learner they
  cost strength (all four −0.57 VP a seat; rescue alone nothing); no
  run's entry names them.

**Faster iterations** (owner, 2026-10-05: "aim for a 2 to 5 times speed
improvement total … to make this project viable"). In place: evaluations play
all their games at once (`refill=False`), every 20 iterations; compact
entity/deck/ash observations (`V7`/`V8`); `learner_seats` 1; `--bc-every 4`; no
pairing. The rollout is mostly the networks' forwards (the frozen opponents
~45% of it), the engine ~10%; the update is GPU-bound (backward ~40%). On the
M6 (32 GB), MLX `bf16` with bucketed `mx.compile` (`bench-v2-precons`
`B1+B2+B4`, `d=96, L=2`, `games=1024, steps=64, epochs=3, minibatch=1024`,
~13,200 samples) runs at ~16.0 s/iter once warm (rollout 6.2 s, update 9.8 s);
full `p24` `d=256, L=4, V8` with `critic_agents`, single-drain eval batching,
`forward_aux`, `bf16` pooling, `(tok, opt)` bucketing, and Rayon
`sidecar_targets` runs at `257.2 smp/s` (`5.34 GB` peak Metal) at
`games=512, mb=512, budget=32M` (`docs/bot-v2.md` §7.7).

**The measures** (the training skill's steps 4 and 5 run them; ± two standard
errors)
- `crates/policy/examples/waste.rs` (owner, 2026-10-05: "it plays cards for
  the sake of it … cannot construct its hand"): per group (humans, bots by
  profile and weights; record paths or self-play), the counters — rescues,
  bleeds for nothing, stuck transfers, own nightmares, wakes and unlocks with
  nothing after, cycling, crypt draws, idle influence, Wider View, block
  windows (reachable, futile), rushes and their targets, combats — and the
  impact lines. `--by-deck` splits each group by deck (**Combat play by
  deck**, owner 2026-10-20: the rush decks seldom rush and their combats seldom
  put the opposing minion down); each group's combats are split by how they
  began (its rush, rushed, its block, its action blocked, other: no action
  under way or neither minion in it).
- **The impact ledger** (owner, 2026-10-25: "more actions and more impactful
  meaningful actions … missing opportunities in many places"; runs are judged
  by it, not by single counters): A&B a round — the seat's actions declared,
  blocks that landed and hindrances (another's action canceled, failed or
  unblocked-ended, a bleed bounced or cut to nothing), one a round whatever its
  minions' number; R = 2 × pool + the blood on its minions, its own, its prey's
  and its predator's change over its own turns; the hand (`--cards`): slots and
  dead slots a round, plays and cycles a round held. A measure, not a reward
  (p15). A&B rises with winning (seats that win 3.6 a round, the others 1.9):
  a yardstick, not the lever.
- `crates/policy/examples/decks.rs`: per-deck strength, and a network at one
  seat against three of another (its last line the VP a seat and game wins);
  `--file` writes the per-deck file (below). `examples/strength.rs`: one
  network's halves against each other, a rule or nudge on one (±0.1 VP is
  noise at 256 games).
- `crates/policy/examples/humanset.rs`: on human wins never trained on, the
  network's agreement with the human's choices, and from a quarter, half and
  three quarters of each game the network in the human's seat against the
  served bots, its wins (20 games a position) — the human-facing measure.
  `--apart` scores the held-out five apart from the newer wins; `--map`
  breaks the agreement down by window and kind of the human's choice, with
  the share under 1% ("Settled by measurement").
- **The exploitability probe** (owner, 2026-11-09): a learner from p17 on one
  deck (`--deck`) against p17 frozen at every other seat, no imitation or
  starts, p17's nudges and served temperature, `--lr 1e-4 --lr-final 1`; its
  `vs_frozen4/5` (512 games each) after 100 iterations, against its seed's
  baseline (`--lr 0`, one iteration). On Nosferatu, two seeds (2026-11-10,
  `066f47c`), VP a seat as the mean of 4 and 5 seats: p17 1.22, plain PPO
  1.33 (+0.10 ± 0.10, both seeds up). It shows exploitation; not step 4 of
  the training skill.
- **The critic against the position** (owner with Tom, 2026-10-22; `uv run
  python -m train.position`; `crates/env/src/position.rs`): the explained
  variance of each seat's result by the decision's share of the game, for the
  critic and a linear fit of 26 position features (pools of the seat, its prey,
  predator and cross-table, VPs, ready, unlocked and torpid minions and their
  blood, hand, library, turn, Edge, the lunge). p14 at training's settings, by
  quarter: the critic 0.16 / 0.21 / 0.39 / 0.72 (3,000 games), the features
  0.01 / 0.09 / 0.26 / 0.58, the deck alone ≤ 0.11; on the human records the
  critic is worse early (−0.23 / −0.12 / 0.10 / 0.48). The critic reads more
  than the features at every stage; at a pool's defaults (no politics, chores
  or nudges, which no network trained on) it reads far worse in the first
  half (0.02 / 0.11). `--phi` writes the features' fit as Φ
  (`runs/phi-p14.json`, p15's shaping, dropped).
- **The turn-level value** (owner, 2026-11-14; `train.value`): a critic fitted
  offline, supervised, to the seat's result on decisions sampled from a
  checkpoint's self-play at its training settings (`gen`, shards of rows; `fit`,
  from the checkpoint's critic or new, never ending worse than it began on the
  held-out games), measured as the critic is, by stage, beside it on the same
  decisions (`measure`). Its reward (`train.ppo --shaping <val.safetensors>`,
  needs `--critic`) is used only if it reads better than the critic at every
  self-play and on the human records. On p18 (2026-11-14; the engine at
  `b28d786`, `train.value` at `9a18a0f`: 20,000 self-play games, 3% of their
  decisions; 1,000 held out, 5%; 67 human records), fitted from p18's critic
  (`runs/value/v-critic.pt`): 0.14 / 0.21 / 0.41 / 0.70 by quarter against the
  critic's −0.09 / 0.12 / 0.38 / 0.68 on self-play, −0.33 / −0.17 / 0.15 / 0.54
  against −1.21 / −0.41 / 0.04 / 0.49 on the human records: it passes. Most of
  that is the critic's offset (in the first quarter it expects 0.64 where the
  seats average 0.40: it learned at tables of frozen opponents); offset removed
  (the squared correlation), the value gains +0.04 ± 0.03 in each of the first
  two quarters of self-play and +0.02 ± 0.02 after, nothing measurable on the
  human records, where neither reads the first half (0.04 at most). Fitted new
  at p18's size, it reads worse late. Even from the omniscient view, 20,000
  games leave about 85% of the first quarter's result unread (its squared
  correlation 0.15): its turn reward can take only a little of the noise out.
- The harvest report (`scripts/games_report.py`, `reports/total.md`): the
  humans' win rate and VP a seat against each served weights, the bots' waste
  and ledger at human tables.
- **Bots on any deck** (owner, 2026-10-26, via Z-succubus: humans teach the bot
  the recent TWDA decks it plays worst; served at `GET /catalog/taught`,
  protocol 2.22.0). `decks.rs --file <served.zvp> <games a deck>`: every TWDA
  deck the engine keeps at one seat, precons (V5, anniversary, Sabbat) at the
  three others dealt as the server deals its bots (`zvtes_host::deck::deal`),
  every seat the served bot (`NETWORK`), games ending at 75 player turns.
  Written beside the weights as `<served>.decks.json` (a
  `zvtes_api::DecksMeasure`: their SHA-256 — the server serves the file only
  while it names the weights served — the engine, the day, the measure in a
  line, and per deck, weakest first, its catalog name, TWDA id, event, date,
  games, game wins, VP a game and VP share, 0.25 even). It also sets the
  server's bot pools (`GameSpec.bot_pool`, protocol 3.11.0; owner, 2026-12-12):
  `mix` (default) deals uniformly from the precons plus the recent TWDA decks
  with a VP share of at least 0.15; `meta` deals only those qualifying recent
  TWDA decks, weighted sublinearly (`sqrt(wins)`) by 18-month TWDA archetype
  win counts (`scripts/gen_twda.py` `twda::Decklist::wins`; falling back to
  `mix` when unmeasured); a deck the file lacks stays out until measured; dealt
  to a bot seat sent with no deck, no two seats sharing a vampire but Anarch
  Convert and one other at 1–2 copies, owner, 2026-11-28; protocol 2.38.0),
  hence the re-measure when the kept TWDA decks gain one. p17's (2026-11-11 at
  `b1de838`, 216 decks, 100 games a deck, ~5 h on a shared machine): a TWDA
  deck at one seat wins 15.1% and takes a VP share of 0.18, the decks from
  0.005 to 0.71, 75 under 0.10; a deck's win rate at 100 games carries about ± 6
  points.

**Settled by measurement** (one line each; the entry or run named holds the
numbers)
- Self-play alone does not reach the scripted bots; the omniscient critic gave
  the first steady climb (the critic run).
- A falling entropy takes the strength with it; hence the adaptive bonus
  (p4-twda).
- Voting well paid nothing at self-play tables: politics by rule (p4-vote).
- Beaten bots stop teaching: frozen opponents of the network's own line
  (p5-self, p6-frozen).
- An exploiter with the learner's reward and weights never led the learner
  (the league runs); a learner from p14 against p14 alone stayed level for 300
  iterations (p17). On one deck at a learning rate of 1e-4, plain PPO gains
  ~0.1 VP on its frozen self in 100 iterations, at two errors (the
  exploitability probe). Deck-specialized exploiters at that rate, six of 50
  iterations each, never beat a learner from p17: none retired as beaten,
  its beat rate on the live one 0.59 to 0.69 at its 12 logged readings (p18).
- An exploration share (`066f47c`: a share of the decisions offering the
  collapsed kinds drawn from the policy flattened over them, PPO's ratio
  against that mixture) loses that gain, −0.15 VP at two errors (the probe,
  share 0.1): a collapsed option it tries sits under the clip's floor and
  learns almost nothing. Dropped (owner, 2026-11-11).
- On a narrow table (the bench: five decks, against p18 frozen, `--lr
  1e-4`, one run each, 200 iterations), Monte-Carlo returns (λ 1) and the
  turn-level value's reward each learn less than λ 0.95 (+0.10 / +0.18
  and +0.17 / +0.13 VP a seat at 4 / 5 seats, against +0.34 / +0.35): the
  critic's credit is not what holds the runs flat.
- The learning rate alone did not move the full pool: p18's run at `--lr
  1e-4` (p20, one run, 300 iterations) stays level against p18 (0.97 ± 0.09
  VP a seat), its prey's R worse; the bench's gain came with its narrow
  table.
- The network departs from the human winners mostly on the turn's own
  choices, barely on blocks' and combat's passes: p17 gives the human's
  choice under 1% on 49 imitated wins (and 3 held out) for 26.2% (100%) of
  the influence phase's crypt draws, 21.7% (61.5%) of the minion phase's
  abilities, 11.2% (25.0%) of its actions, 7.5% (18.4%) of its plays, 5.3%
  (12.7%) of transfers; blocks' passes 1.4% (6.2%) (`humanset --map`,
  2026-11-10). Inside a combat p18 plays as they did (its favourite their
  choice in 79–92% of most combat windows' decisions, on all human wins),
  but for the hand strike (65% of 101) and the range's abilities (47% of 36).
- The bots lose on which combats they enter (owner, 2026-11-12: "examine all
  combats"; `waste` on the harvest, every combat: p17 at the humans' tables,
  the humans at every network's): the combats p17's rushes began 23 (the
  opposing minion down 17%), the humans' 124 (54%); rushed, its minion down
  44% (the humans' 16%); its blocks put the actor down 18% (the humans' 32%);
  its actions blocked lose the minion 25% (the humans' 9%). 10% of p17's
  rushes there go at a seat neither prey nor predator (the humans' 2%; 17% in
  p18's self-play). Under p18 the rush-capable TWDA decks (a rush offered on
  30% of their turns, 35 of 216 at its measure) take a VP share of 0.14
  against the others' 0.20 (more rushes a turn, a weaker deck: r −0.19, a weak
  tendency). The lever tried (owner, 2026-11-12; p19): the human winners'
  rush and block declarations weighted up in imitation, and frozen
  opponents on the rush-capable decks — more rushes, more of them at the
  prey, no better outcome, the ledger worse.
- An option the network gives ~0 probability is never sampled, so never
  learned (the crypt draw: a median 6e-8 where the owner drew 11%); faded
  nudges let every nudged behaviour return (p8).
- The weak-deck routing (`--weak-rate`, the learner's seat on the weak decks)
  moves the decks round, not up (p10); not used from 2026-11-09
  (`--weak-decks` still names the decks `--bc-weak-weight` weights).
- A second learner across the table taught no cross-table restraint (p11, p12).
- Imitation of winners only holds the owner's style; imitation memorises (0.89
  on trained choices, 0.52 held out, the held-out loss rising through every
  run from p10 to p16).
- A potential-based shaping by the position cut the rushes (p15): no shaping
  by the position's features.
- A larger network distilled from p14 plays p14's game, no gain, nor in RL
  from it (d16, p16).
- Search in the minion phase on legal views: +0.10 ± 0.17 VP, 10 CPU-seconds a
  decision; dropped (owner, 2026-11-02).
- Rules laid on p14 (block whenever reachable, keep a minion home) cost 0.10 to
  0.22 VP a seat at bot tables.
- Starts from human wins, the learner in the winner's seat: +5 points on the
  human positions, level bot against bot (p17).
- Bot-against-bot strength is flat since p10 (each run against its
  predecessor 0.88 to 1.03 VP a seat): a run's rising score is recovery from
  its first evaluation's dip. Of the gradient, ~10% is usable, most of it
  "more decisive", which the served temperature already cashes; the game's
  result enters none of the first quarter's advantages.

**Where the bots stand**. `p24` (`runs/served-p24.zvp`, `ab54fe4a8f5a`,
`d=256, L=4`, `obs=8`, `combat_gate=true`, nudge-free) was promoted locally on
2026-12-31 (`runs/served-prev-2026-12-31-p23.zvp` archived; deploy to
`engine.krcg.org` held for the next release, where `p23` `8f34b9930352`
remains live until cutover). Full Stage 1–4 Bot v2 architecture and
measurements live in [`docs/bot-v2.md`](docs/bot-v2.md); live online play is
monitored daily in `WATCH.md`.

**The runs** (one entry a run, oldest first: its launch, the flags it changed,
its numbers, what it settled; the last run's command in full, the next
starting from it; see the `training` skill)
- **Self-play and the league runs** (2026-09-27/28): self-play beats random
  seats, not the scripted bots (0.4–0.7 VP against aggro/wall/aggro);
  the league runs' gains were the fixed seating's noise (hence `eval_tables`);
  the exploiter never led the learner (off since).
- **p4-twda** (2026-09-29): precons and TWDA decks; 1.44 VP at 150, then down
  as the entropy fell: the adaptive bonus.
- **Critic run** (2026-09-29/30): the omniscient critic, 1024 games, 3-seed
  selection; 1.44 → 2.12 VP against the bots, the first steady climb; it never
  rescues nor diablerizes (training removed both).
- **p4-deck**, **p4-vote** (2026-09-30 → 10-01): the remaining-deck and
  referendum tokens, each a higher plateau (2.31, 2.44); votes stayed a coin
  flip. p4-vote@1060 the first human-play bot.
- **p5-self**, **p6-frozen** (2026-10-02 → 04): bots one seat in ten, then the
  frozen opponents and `V2`; flat. MPS memory fixed (shapes rounded, chunks).
- **p7-politics** (2026-10-04 → 08): the default politics; +0.05 VP a 100
  iterations. Its self-play showed the habits no bot punishes.
- **p8-nudges** (2026-10-08 → 10): `V3`, lr 1e-4, the owner's starts 25%,
  nudges faded to 0 at 2600: 1.41 VP against p7; every nudged behaviour went
  back. Served 2026-10-10.
- **p9-imitation** (2026-10-10 → 12): imitation (bc 0.02), nudges permanent,
  the learner on the weak decks 40%; served 2026-10-12.
- **p10** (2026-10-13 → 14): five games held out by name; the weak list moved
  the decks round. Served 2026-10-14 (`7aaa9528fbf8`).
- **p11** (2026-10-14 → 16): `--partner-rate 0.5`; no restraint emerged, Wider
  View learned without a nudge; 0.99 against p10. Served 2026-10-16
  (`b9035931a527`).
- **p12** (2026-10-16 → 17): imitation winners only; 0.88 against p11, not
  served; the pairing off from p13.
- **p13** (2026-10-18 → 19): `--bc-every 4`; 0.97 against p11, better from the
  owner's positions. Served 2026-10-19 (`df66d54badf3`).
- **p14** (2026-10-21 → 22, `10b4369`): the rush and wall decks at the
  learner's seat 35%, their human choices ×3; rushes up only where the deck
  already rushed; 1.00 against p13. Served 2026-10-22 (`a78e74292acb`).
- **p15** (2026-10-23 → 25, `788eae4`): `--shaping runs/phi-p14.json`; 1.03
  against p14, the rushes cut (Brujah 41% → 24% of own turns); not served,
  the shaping dropped.
- **d16** (2026-10-25 → 26, `fed6d40`): d 192, 4 layers, distilled from p14
  (`--teacher`); 0.92 against p14, the human's choices more probable; not
  served.
- **p16** (2026-10-27 → 30, `a4d184d`): RL from d16, `gw_weight` 2 by
  omission; stopped at 478 of 680 (owner: going nowhere); not served.
- **p17** (2026-11-03 → 04, `08c5665`): half starts from human wins in the
  winner's seat, `lr=3e-5` flat against frozen `p14`; level vs `p14` (`1.065 ±
  0.09 VP`, `25.5% GW`), `humanset` `45.4%` vs `40.4%`, ledger worse on prey R;
  served as a trial (`f426338f6c80`, owner 2026-11-06).
- **p18** (2026-11-11 → 12, `c8d753e`): `p17` + exploiters on top human-win
  decks (`lr=1e-4`, 50-iter resets); `1.086 ± 0.093 VP` vs 3× `p17`, improved
  5/6 ledger lines (`A&B` and prey R), `humanset` `41.7%` vs `37.3%`; served
  (`0535d0a0be63`, owner 2026-11-12).
- **p19** (2026-11-13, `b28d786`): `p18` with `--bc-combat-weight 3` and rush
  opponents; raised rush rate (`23% → 28%`) without raising takedowns
  (`31–37%`) and dropped to `0.919 ± 0.086 VP` vs `p18`; not served.
- **The bench** (2026-11-14 → 15): 5-deck `lr=1e-4` ablation from `p18` gained
  `+0.33 VP` (`1.05 → 1.38` at 4p, `0.95 → 1.29` at 5p) with `λ=0.95`, proving
  embedding dilution across the full pool caused the plateau.
- **p20** (2026-11-15, `cb74d11`): full-pool `p18` at `lr=1e-4`; flat vs `p18`
  (`0.967 ± 0.087 VP`, worse prey R); not served — confirmed structural Bot v1
  plateau (`docs/bot-v2.md` §1).
- **p21** (`runs/d21` + `runs/p21`, 2026-12-06/07, `35c68db5`, MLX `bf16` on
  M6; `d21` 120 iters distilling `bench-v2-precons` into `d=256, L=4`,
  `B1+B2+B4`, `--obs 5 --mech true --id-dropout 0.25 --cross-attn true
  --combat-aux-coef 0.25 --coalition-politics true --gru false`, then `p21`
  1,000 PPO iters to iter `1120` on `--decks precons,anniversary,sabbat,twda
  --games 1024 --minibatch 1024 --attention-budget 8000000 --lr 1e-4
  --opponents runs/served-p18.safetensors --bc-coef 0.01`; 0 panics, 1
  truncation, ~73 s/iter, 24.5h): best at iter `1100` (`frozen_mean 1.921`:
  4p `0.988 ± 0.176 VP` / `24.2% GW`, 5p `0.963 ± 0.190 VP` / `18.4% GW`).
  TWDA h2h vs 3× `p18` (256g): **`1.137 ± 0.194 VP` (`27.7% GW`)**; 122-deck
  TWDA VP share (`served-p21.decks.json`, 25g/deck): **`0.217`** (`74/122`
  `>= 0.15`, vs `p18`'s `0.178`, `56/122`); `waste`: rush takedowns **68% /
  9% own** on TWDA (**43% / 18%** precons, vs `p18`'s `17% / 29%`), discard
  cycling **59%** on precons (from `92%`), `0%` futile blocks / empty bleeds;
  held-out `humanset` (8 unseen wins, 1,842 dec): **`56.7%`** agreement vs
  `p18`'s `53.1%` (`+3.6pp`), `<1%` collapse **`9.1%`** vs `11.5%`, replays
  `9% / 45% / 68%`; precons-only h2h vs 3× `p18` (`decks --served`): `0.482
  ± 0.135 VP`. Served as `runs/served-p21.zvp` (21.7 MB; owner, 2026-12-07).
- **p22** (`runs/d22` + `runs/p22`, 2026-12-07 → 09, `6196a271`, MLX `bf16` on
  M6, `€0`; `d22` 120 iters cross-obs distilling `served-p21` into `obs=6`,
  nudge-free `d=256, L=4`, `B1+B2+B4.1+B5`, distributional Critic + `T_SEAT`
  aux sidecar folded into `acc_p`, then `p22` 1,040 `NashPG` PPO iters
  `81 → 1120` via `scripts/stage2_p22.sh` with turn-clocked GAE `0.995/0.94`,
  normalized entropy target `0.38`, `AdamW wd=1e-4`, `ema_kl=0.02`, hybrid
  snapshots + `p21`/`p18` frozen league, `habit_seats=0.15`, cosine-tapered
  label-smoothed BC `0.015 → 0.002`; 0 panics, 2 truncations across ~120k
  games): `it-1120` won the 6-checkpoint GPU playoff (`1,280` paired games/ckpt
  at `T=0.5`, nudge-free vs nudged opponents): vs `p21` `1v3` **`1.312 ± 0.19
  VP` (`29.7% GW`)**, `1v4` **`1.246 ± 0.20 VP` (`25.8% GW`)**, `2v2`
  **`1.281 ± 0.13 VP` (`59.0% GW`)**, TWDA `2v2` **`1.133 ± 0.13 VP`
  (`52.0% GW`)** (`it-1100` `1.224 / 55.9%`), precons `1v3` vs `p18`
  **`0.855 ± 0.16 VP`** (`it-1100` `0.969`, up from `p21`'s `0.482`); exact
  Rust `.zvp` `decks --served` vs `p21` (64 seats): **`1.344 ± 0.391 VP`
  (`32.8% ± 11.7% GW`)**; 122-deck recent TWDA VP share
  (`served-p22.decks.json`, 25g/deck): **`0.239`** (`88/122` `>= 0.15`,
  `12/122` `< 0.10`, vs `p21`'s `0.217`, `74/122`); `train.position` held-out
  Critic $R^2$: Q1 **`0.167`** (nearly `2×` `p21`'s `0.09`), Q2 **`0.267`**,
  Q3 `0.276`, Q4 `0.652`; nudge-free `waste` (64g): `rescues 67.8%`,
  `empty_bleed 4.8%`, `stuck_transfer 1.8%`, `own_nightmare 0%`
  (`chores::mask`), stealth response `95%`, dead cards `0.85`, rush takedowns
  **`67% / 19% own`**; held-out `humanset` (8 wins, 1,842 dec): `52.9%`
  (`-5.06`, `15.6%` `<1%`; `p22-950` `60.1%`, `p22-1075` `57.3%`, late
  logit-scale drift under `bc_coef → 0.002` noted for `p23` z-loss). Promoted
  as `runs/served-p22.zvp` (`51de4a97ba34`, `21.84 MB`, `it-1120`; owner,
  2026-12-09), previous `runs/served-prev-2026-12-09-p21.zvp`.
- **p23** (`runs/d23` + `runs/p23`, 2026-12-20 → 23, `7a40c217`, MLX CUDA 13
  `bf16` on OVHcloud `l4-90`, ~92h, `~€69` of free €200 credit / `€0` out of
  pocket; `d23` 30-iter `obs=6 -> obs=7` warm-start distilling `served-p22`
  with `teacher_logit_cap=10`, `logit_cap=15`, `z_loss_coef=1e-4`, then `p23`
  1,225 PPO iters `1126 → 2350` via `scripts/stage3_p23.sh` on `d=256, L=4`,
  `hl_gauss_sigma=0.375`, `critic_dist_align=0.5`, `lam_turn=0.94`,
  `bc_coef 0.015 → 0.005`, `bc_rare_weight=3.0`, `p22`/`p21` frozen + rolling
  snapshot league, `partner_rate=0.15`, `best_2v2_weight=0.35`, `WEAK_DECKS`
  predator pairing, `start_tables=0.08` winner/defender starts; `0` panics, `0`
  OOMs across `251,564` games): `best.safetensors` peaked on the final iter
  `2350` (`frozen_mean 2.650`); GPU playoff (`256g`/match, `T=0.5`, `0`
  truncations): vs `served-p22` `1v3` **`1.281 ± 0.181 VP` (`29.7% GW`)**,
  `1v4` **`1.350 ± 0.192 VP` (`25.0% GW`)**, `2v2` **`1.303 ± 0.128 VP`
  (`59.8% GW`)**, TWDA `2v2` **`1.325 ± 0.126 VP` (`60.5% GW`)**; vs `p21`
  `1v3` **`1.383 ± 0.191 VP` (`33.2% GW`)**, `2v2` **`1.361 ± 0.132 VP`
  (`64.8% GW`)**; precons `1v3` vs `p18` `0.838 ± 0.156 VP` (parity with
  `p22`'s `0.855`); exact Rust `.zvp` `decks` vs 3× `served-p22` (`64` seats):
  **`1.258 ± 0.369 VP` (`26.6% GW`)**; 126-deck TWDA VP share
  (`served-p23.decks.json`, 25g/deck): **`0.242`** (`88/126 >= 0.15`; targeted
  33 weak decks `0.097 -> 0.134`, `12/33 >= 0.15`); `humanset` on locked unseen
  `data/p22-holdout.txt` (`16` full-read wins, `5,182` dec): **`66.9%`**
  agreement (`-1.030` log-prob, **`3.4%`** `<1%` collapse) vs `served-p22`'s
  `45.4%` (`-5.632`, `21.8%` `<1%`); `train.position` held-out Critic $R^2$
  (`512g`): Q1 `0.130`, Q2 `0.258`, Q3 **`0.411`** (`+0.135`), Q4 **`0.697`**
  (`+0.045`); nudge-free TWDA `waste` (`64g`, `T=1.0` vs `p22`): rescues
  `55.2%` (from `47.4%`), stuck transfers `12.8%` (`18.7%`), wasted wakes `74%`
  (`87%`), dead cards `0.84` (`0.67` at `T=0.5`), own `R -0.60` (`-1.31`),
  cross-table rushes `3%` (`7%`), rush takedowns **`66% / 6% own`** (`68% / 14%`
  at `T=0.5`), Wider View waste `0%`, futile blocks / own nightmare `0%` (note:
  TWDA empty bleeds `10.2%`, precons `1.2%` at `T=0.5`). Promoted as
  `runs/served-p23.zvp` (`8f34b9930352`, `21.87 MB`, `it-2350`; owner,
  2026-12-24), previous `runs/served-prev-2026-12-24-p22.zvp`.
- **p24** (`runs/d24` + `runs/p24`, 2026-12-28 → 31, `328c8971`, MLX Metal
  `bf16` on local Apple M6, `€0`; after an initial `512/512` `lr=1e-4` run
  from 5-iter `d24@2355` stalled at `~0.62 VP` through iter `3230` and was
  archived in `runs/p24-v1-512/`, relaunched at `games=1024, mb=1024,
  budget=64M`: `d24` 60-iter `obs=7 -> obs=8` warm-start distilling
  `served-p23` with `combat_gate=true`, `teacher_logit_cap=0.0`, handing off
  final `d24/model.safetensors`, then `p24` 2,000 `NashPG` PPO iters `2411 →
  4410` via `scripts/stage4_p24.sh` at `lr=7e-5 → 2.1e-5`,
  `sidecar_human_rate=0.10`, `critic_dist_align=0.0`, locked `p22`+`p23`
  holdouts, refreshed 38-deck weak pairing; `30.08M` PPO samples, `0` panics,
  `25` truncations across `190,300` games, timeouts `9.8% -> 7.0%`): `it-4350`
  (`best.safetensors`, `frozen_mean 2.365`) won the 6-checkpoint GPU playoff
  (`256g`/format, `T=0.5`) vs `served-p23` at **`1.162` avg VP**: `1v3`
  **`1.201 ± 0.182 VP` (`25.4% GW`)**, `1v4` **`1.104 ± 0.191 VP` (`21.9%
  GW`)**, `2v2` **`1.180 ± 0.133 VP` (`55.5% GW`)**, TWDA `2v2` **`1.162 ±
  0.127 VP` (`53.9% GW`)**; exact Rust `.zvp` `decks` vs 3× `served-p23`
  (`64` seats, `--served`): **`1.305 ± 0.370 VP` (`29.7% ± 11.4% GW`)**;
  126-deck TWDA VP share (`served-p24.decks.json`, 25g/deck): **`0.243`**
  (`91/126 >= 0.15`, `16/126 < 0.10`; 38 weak decks `0.093 -> 0.123`, `13/38
  >= 0.15`); `humanset` on locked unseen `data/p23-holdout.txt` (`7,503` dec):
  **`66.1%`** (`-1.019` log-prob, **`2.7%`** `<1%` collapse) vs `served-p23`'s
  `65.5%` (`-1.218`, `6.4%` `<1%`), and `data/p22-holdout.txt` (`4,738` dec):
  `66.7%` (**`-0.957`**, **`2.2%`** `<1%`) vs `p23`'s `66.8%` (`-1.035`,
  `3.5%`); `train.position` Critic $R^2$ (`512g` + 48 unseen holdouts):
  held-out human Q1–Q4 **`0.506 / 0.511 / 0.591 / 0.777`**, exact perspective
  bias **`-1.3pp`**, self-play Q4 **`0.754`** (`+0.057`); `waste` (`64g`,
  `T=0.5` vs `p23` on same engine): precons turns `3,102 -> 2,479` (`-20%`),
  A&B **`1.88 -> 2.18 ± 0.12`**, prey `R` **`-2.83 -> -3.70 ± 0.26`**, rush
  takedowns **`42% -> 52%`**, cross-rushes `4% -> 2%`; TWDA turns `2,914 ->
  2,553` (`-12%`), A&B `1.86 -> 2.06`, prey `R` `-3.22 -> -3.59`, idle
  influence **`70% -> 52%`** (`69% -> 41%` with no ready minion), cross-rushes
  **`6% -> 3%`** (`60% / 10%` takedowns), empty bleeds `4.6% -> 3.5%` (`10.2%
  -> 4.9%` at `T=1.0`), Wider View waste `11–20% -> 0%`, futile blocks / own
  nightmare `0%`. Promoted locally as `runs/served-p24.zvp` (`ab54fe4a8f5a`,
  `22.44 MB`, `it-4350`; owner, 2026-12-31, deploy held for next release),
  previous `runs/served-prev-2026-12-31-p23.zvp`.

### 11.3 Open gaps

What the engine does not yet do or does only in part, true today.

- **Inert clauses, no pool tenant**: self-damaging weapons (rows n/a).
- **Mechanisms missing**: immunity to damage from a source.
- **Known edges**:
  - Waiting for a pool card (none reaches them):
    `Effect::PoolToHostBlood` ousts through `oust_and_pass`, its users (Blood
    Doll's master phase, Vessel's own unlock phase) the active seat; a
    cancelling ability marks the play canceled as it is used
    (`as_played_apply`), none having terms its user could back out of.
  - Decisions are unbounded within an action: `TURN_LIMIT` bounds turns, but
    the rulebook allows block re-attempts as often as wished. A failed
    attempt is not offered again in the same situation (rules-qa 48.6,
    `ActionCtx::attempt_print`), so a repeat needs a change — a card played,
    blood moved; still, a driver with a deterministic policy (the P3 greedy
    evaluation, a human client) keeps a decision budget; the scripted bots
    remember their attempts.
- No printed sterile baron exists, so Childe of the Revolution's sterile
  mask is tested on a sterile vampire made a baron (Effie Lowery).

The objectives still open are the roadmap's (`docs/roadmap.md`).

Definitions: 2372 library, 1260 vampires

## Outlook: deck building (post-v1)

Once engine + pilot work, deck building is the natural extension: fast simulator
+ competent pilot = the deck-evaluation oracle prior deckbuilding AIs lacked;
pointer-style policy makes new decklists data; engine pool ⊃ training roster.

- **Formulation**: co-evolve a metagame, not "find the best deck" — population /
  quality-diversity search (archetype descriptors as diversity axes), fitness =
  expected tournament score vs the current population.
- **Pilot–deck chicken-and-egg**: unfamiliar archetypes score low through the
  pilot. Mitigations: a deck-conditioned policy (the remaining-deck tokens,
  §5), per-candidate fine-tuning, full co-evolution.
- **Assets**: the TWDA (~4k winning decklists via KRCG) as a generative prior;
  deck legality already solved in krcg.
- **Bridge study — precon tuning**: frozen pilot, ≤10 swaps from a precon,
  hill-climb; exercises the loop, measures pilot bias, and an improved precon
  is a community artifact.

## Glossary

Terms the owner uses, as recorded in rules Q&A:

- **Combo**: a single line of Discipline icons, "[dom][pre] X": every one
  is needed (Iron Glare; KRCG's discipline requirement `Combo`).
- **Choice**: separate lines, "[pre] X / [tem] Y": one Discipline is
  chosen, at one level (Line Brawl). A card printing "more than one
  Discipline can be used" lets any set of them combine, each effect
  applying (Break the Bonds).
- **Outferior**: the inferior-only option of a card that a vampire can use
  without the card's bloodline Discipline (Outside the Hourglass; rules-qa
  25.2).

## Resolved questions

The owner's settled answers; they hold until the owner reopens them.

- **Training decks**: the precons and the decks of §3; the New Blood
  minis are never trained on (half decks); the singles-only cards are
  implemented, in no precon.
- **Polling rotation order**: starts at the acting Methuselah, clockwise; closure
  on a full rotation of consecutive passes guarantees universal response
  opportunity to every commitment (§4.2).
- **Events**: implemented with the rest of the engine pool. Playing one is
  an optional discard-phase action (discard a card, *or* play an event; each event
  once per game per player) — nothing forces an event play, an event in hand can
  always simply be discarded. Hence the non-minion play windows (Master
  phase, Discard phase) are first-class offer windows (§4.4).
- **Contest upkeep factoring**: each Methuselah resolves their side of a
  contest during their own unlock phase, two of their own vampires claiming
  one title included (rules-qa 3.1); per-object binary pay/yield decisions
  in canonical order; forced yields elided (§4.4).
- **Window census vs per-card reality**: the matrix is generated, then
  hand-reviewed card by card and arbitrated by the owner (rules-qa
  2.2–2.5); the generator reproduces the reviewed matrix (§6).

## Process: rules Q&A pass

Rules questions go to the project owner (VEKN judge) in batches organized
by subsystem; the answers are recorded in `docs/rules-qa.md`, each backed
by a scenario test so the engine's behavior and the recorded ruling can
never drift apart.
