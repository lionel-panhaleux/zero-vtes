# zero-vtes roadmap

What `zero-vtes` is building next, in what order, and what has been settled or
explicitly rejected. Active asks live in [`../BOARD.md`](../BOARD.md); items
waiting on a date, recurrence, or external party live in
[`../WATCH.md`](../WATCH.md).

## Who it is for

- **VTES players**: a rules-enforced table to test any deck solo against bots
  or play live 2–5 player games with bot seat-fillers, backed by an opponent
  worth playing.
- **Online platforms and AI developers**: one open-source rules oracle and
  sync API (`engine.krcg.org`), exported card AST data, SDKs, and MCP tools any
  client or agent can plug into.

## Baseline: 100% card pool complete

Objective B (every non-banned VTES card, Imbued included) is complete as of
Round 37 (`coverage.py` at 100% across all 51 KRCG v5 sets: `1,820` crypt and
`2,372` library cards; 18-month TWDA window 536/536 in pool). Newly released
sets enter incrementally via the `add-cards` skill.

## Sequencing: Stage 1 first, then Stage 2A and Stage 2B in parallel

1. **Stage 1 — Core Engine KISS, Rulings Consistency, Replay/RNG Resilience,
   and Turnkey Engine-as-a-Service API** (sequential foundation).
2. **Stage 2A — Platforms**: bounded Succubus Club upstream pass followed by
   the first-party adaptive World of Darkness web client (`zvtes-web`) and
   Open Beta launch.
3. **Stage 2B — Bot v2 (`< €100` cap)**: local Apple M6 5-archetype ablations
   (`B1`–`B5`, `€0`) followed by rented RTX 5090 / L40S full-pool runs
   (`p21`–`p23`, `~€50–€70`) targeting the 35–45% human win-rate Proof Gate
   ([`bot-v2.md`](bot-v2.md)).

Running Stage 1 sequentially first prevents post-launch rules fixes from
truncating harvested human replays (`bc_stopped`), finalizes the card AST
vocabulary before Bot v2's compositional encoder (`B1`), and locks the
multi-human wire contract once before touching either frontend.

## Settled decisions and explicit rejections

| Topic | Decision | Rationale |
|---|---|---|
| Lean 4 formal proofs | Dropped permanently | Proving 4,200 English card defs lacks an independent spec; property sweeps (`fuzz`, `elision`, `events`, `rulings-v5.csv`) cover invariants pragmatically. |
| Frontend strategy | Dual-track (minimal SC upstream + flagship first-party WoD client) | Free-move sandboxes cannot match engine-native UX, yet upstream SC bot support stays valuable with minimal hook-only touch. |
| Shared engine commons | Open Engine-as-a-Service (`engine.krcg.org`) | One rules-correct oracle any platform (SC, `zvtes-web`, Elysium, Meia Lua, JOL) can host games on. |
| Bots in SC human rooms | Engine-backed room (`>= 1` bot runs state on `engine.krcg.org`) | Bots cannot parse un-refereed free-drag mutations; SC keeps Lobby, Presence, and Chat while `engine.krcg.org` runs the table. |
| Shuffling policy | 100% pure unbiased Fisher-Yates (no hand smoother) | Hand smoothing warps 60-vs-90 VTES deck math; keep uniform permutations backed by statistical verification tests. |
| Bot compute budget | Strict `< €100` cap (`€0` M6 ablations + `~€50–€70` cloud GPUs) | Validate architecture locally on a 5-deck `bench` first; only consider raising €2k+ community/sponsor compute after clearing the Human-Level Gate. |
| Protocol versioning | Clean breaking Protocol `3.0.0` | No external platforms have integrated yet; bundle multi-human claims, redaction fixes, Window Stops, and 128-bit hex seeds into `3.0.0`, update `sc-bot.krcg.org` in lockstep, and keep `Replay` reading `1.x`/`2.x` records. |
| RNG and turn snapshots | Pure-Rust zero-dep keyed `ChaCha8` sub-streams + per-turn compressed JSON `Entry::Checkpoint` | `ChaCha8` (128-bit hex seed) keeps `crates/engine` zero-dep, spans 60–90 card libraries, and resists state inversion in multi-human play; Unlock-boundary `Entry::Checkpoint` via optional `snapshot` `serde` feature (`#[serde(default)]`) survives additive `GameState` edits and loses at most one turn on divergence. |
| Monolith sharding | `cards/defs/` by primary `CardType` (A–M/N–Z above 250), `cards/vampires/` alphabetical, `cards/` vocabulary/queries/eval, `plays/`, `draws/`, `actions/`, and `combat/` by responsibility | Co-locates shared card mechanics (~13 files of 3–9k LOC in `defs/`), keeps uniform ~5k LOC vampire shards, separates `Interrupt` definitions/dispatch from draws/search, and isolates card AST types, actions, and combat for snapshot `serde` derives and `defs.json` export without changing crate exports. |
| `zvtes-web` topology | Monorepo (`web/` + `sdk/ts/` for `@krcg/zvtes-client`) | Shares `crates/api/protocol.ts`, `mise.toml` (`node = "24"`), CI, and `deploy/` atomically while keeping `@krcg/zvtes-client` publishable for external platforms. |
| Bot difficulty tiers | Dropped (single strongest `network` bot only; owner, 2026-12-01) | Current model is not fit for tiering and weaker artificial bots add little table value; focus exclusively on making the single `network` bot as strong as possible for the foreseeable future. |
| Spectator delay | Optional (`spectator_delay` defaults to `None` / live zero-delay; owner, 2026-12-01) | Casual games (friends watching) and tournament judge intervention need live zero-delay views; keep delay opt-in for future competitive play. |

## Stage 1: Core engine, rulings audit, replay resilience, and API

### 1.1 KISS and rulings consistency audit ("code smell <-> ruling smell")

- Mechanically inventory every `Effect`, `Requirement`, `Window`, `Interrupt`,
  and `Seat`/`Minion` field in `crates/engine/src/cards/`,
  `draws/interrupt.rs`, and `state.rs` with **<= 2 card tenants**, alongside
  unconfirmed readings in `docs/rules-digest.md` (§24.1):
  - **Pure compression**: merge redundant primitives introduced across separate
    card rounds; fold stray `Seat` booleans into `Seat::timed` / `Minion::timed`
    where clean.
  - **Suspect arbitration**: flag special cases violating general defaults
    (`D1`–`D34`, `../vtes-advanced-rules`) for owner judge review so engine
    code becomes more consistent and smaller simultaneously.

### 1.2 Replay, training, and RNG resilience (`rng.rs`, `replay.rs`)

1. **Per-`(Seat, Zone)` keyed `ChaCha8` sub-streams + unbiased sampling**:
   replace the single shared `Engine.rng` stream with independent deterministic
   pure-Rust zero-dep `ChaCha8` streams (`library_rng[seat]`, `crypt_rng[seat]`,
   `effect_rng`) seeded from a 128-bit OS CSPRNG hex seed (retaining legacy
   `u64` `SplitMix64` replay for `1.x`/`2.x` records), using Lemire exact
   multiply-shift in `below()` and a 100k-deal `tests/shuffle.rs`
   uniformity/autocorrelation suite. A shuffle added or removed on Seat 2 never
   alters Seat 0's draws.
2. **Generic `Pass`-imputation on newly added windows**: if a newer engine
   opens an optional window absent at a record's version and `Choice::Pass`
   reaches the next recorded `(seat, window, ChoiceKey, digest)`, auto-impute
   `Pass` marked `imputed: true` (excluded from BC loss, preserving downstream
   trajectory steps).
3. **Turn-boundary state snapshots in `GameRecord`**: emit per-turn
   Unlock-boundary `Entry::Checkpoint` snapshots (gzip/zstd+base64 JSON via an
   optional `snapshot` `serde` feature on `crates/engine` with
   `#[serde(default)]`) so `replay_decisions` can resync at Turn `T+1` past a
   localized card cost/effect fix, salvaging the rest of the game for training.

### 1.3 Turnkey Engine-as-a-Service API (`Protocol 3.0.0`) and developer surfaces

- **Multi-human room and claim lifecycle (`3.0.0`)**: `POST /games` supports
  2–5 seats (`human`, `bot`, or `external_agent`), issuing one-time per-seat
  `claim` codes (so room creators never see other humans' seat tokens) plus
  live/optional-delay public spectator tokens; games run until *all* humans are
  ousted; `sc-bot.krcg.org` updates in lockstep while `Replay` keeps reading
  `1.x`/`2.x` records.
- **Redaction and guidance audit (`3.0.0`)**: close `PlayCtx::named`, `limbo`,
  `ActionView.card`, and "waiting on seat X" tells; formalize *Guidance vs.
  Advantage* in `docs/protocol.md` §8 plus per-seat **Window Stops / Auto-Pass
  preferences**.
- **Live table sync primitives (`3.x` additive)**: seat presence events,
  optional action timers, multiplayer consent undo (`propose_undo`),
  host/timeout recovery (`replace_seat_with_bot`), and optional stateless
  REST/webhook hooks for async play.
- **Developer and LLM surfaces**:
  1. Exported card AST (`defs.json` + JSON Schema), generated and `--check`ed.
  2. Single-game Python/Rust SDK (`Game` wrapper with `.clone()`, `.step()`,
     and YAML/dict scenario builder) alongside `GamePool`.
  3. Reference TypeScript client in monorepo `sdk/ts/` (`@krcg/zvtes-client`,
     shared with `web/`) and `zvtes` MCP server.

## Stage 2A: Succubus Club upstream pass and first-party WoD web client

### 2A.1 Bounded Succubus Club upstream pass

- Re-cut cleanly onto SC `origin/dev` (`docs/platforms/sc.md`): extract
  `CardGO.vue` chip lines into `<EngineCardChips/>`, replace inline
  `GameType.Engine` checks with `useEngineMode()` / `useUIFeatures`, honor
  Thomas's `AGENTS.md` strictly, and pitch optional *Solo vs. Bots /
  Engine-Backed Bot Seat* support (tracked in `WATCH.md`).

### 2A.2 First-party adaptive WoD web client (`zvtes-web`)

Detailed in [`web-ui.md`](web-ui.md):

- **Stack and aesthetic**: Svelte 5 + Vite + TypeScript static SPA in `web/`
  consuming `@krcg/zvtes-client` (`sdk/ts/`), styled in Black Chantry V5 Print
  Charcoal with steel-blue primary CTAs, strict semantic crimson (blood, pool,
  damage, torpor, warnings only), and self-hosted OFL fonts.
- **Authentic 4-layer VTES card compositor**: cropped art + ~55 naked
  transparent-window V5 frames hosted on `static.krcg.org`, tightened official
  KRCG SVGs, vectorized V5 text hierarchy, Full 5:7 proportions across board,
  hand, and Loupe, and fixed square slots for in-place 90° locking.
- **Symmetric-inward 2-lane flat tabletop**: physical clockwise seating (**Prey
  on left, Predator on right**), uniform in-play card size, two sub-lanes per
  player (non-minion permanents closer to center, minions behind), zero-scroll
  flat crowding escalation (shingled stacks -> elastic growth -> uniform scale),
  global `A`–`E` seat letters, physical Edge token, flush peeking Hand dock,
  and a flush `244px` Loupe / Stage / SVG-Log / Smart-Pass right column.
- **v1 launch and follow-ons**: bots-only v1 (`Zero VTES`) with auto-refreshing
  deckbuilder links, Teach the Bot, Precons, bot supertype/deck selection,
  `Report` feedback, and a `1366x768`–`1920x1080` Stress-Fixture Harness;
  multi-human invite rooms (Action + Game clocks, live zero-delay spectators)
  and the Replay + `train.assess` inspector follow on the same tabletop shell.

## Stage 2B: Bot v2 R&D (`< €100` cap)

Detailed in [`bot-v2.md`](bot-v2.md): five local M6 ablations (`B1`
Compositional Card AST Encoder + Structured Deck Summary, `B2` Option-to-Hand
Cross-Attention + Combat Outcome Head, `B3` Per-Seat GRU Memory, `B4`
Coalition & VP-Threat Politics, `B5` 16-Rollout Determinized Combat
Micro-Search), followed by three cloud full-pool runs (`p21`–`p23`) toward the
35–45% human win-rate Proof Gate.
