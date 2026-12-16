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

## Sequencing: focused enablers first, then Bot v2 and `zvtes-web` v1

Near-term milestone (owner alignment, 2026-12-01): **make the single `network`
bot genuinely strong (`Bot v2`) and ship the first-party 4p/5p solo-vs-bots web
table (`zvtes-web` v1)**, keeping `Stage 1` trimmed to the exact enablers those
two and the bounded Succubus Club upstream pass depend on:

1. **Immediate queue (`BOARD.md`, in order)**:
   - Bounded Succubus Club upstream re-cut & PR to Thomas (owner approval
     before opening the PR).
2. **Stage 2A + 2B in parallel**:
   - **Stage 2A (`zvtes-web` v1)**: 4p/5p solo-vs-bots table with the authentic
     4-layer VTES card compositor (`static.krcg.org` cropped art + V5 frames +
     vector icons/text; [`web-ui.md`](web-ui.md)).
   - **Stage 2B (`Bot v2`, `< €100` cap)**: local Apple M6 5-archetype
     ablations (`B1`–`B4`, plus `B5` combat micro-search kept only if it beats
     pure neural beyond `2 SE` within `< 10 ms`), then rented RTX 5090 / L40S
     full-pool runs (`p21`–`p23`, `~€50–€70`) toward the 35–45% human win-rate
     Proof Gate ([`bot-v2.md`](bot-v2.md)).
3. **Deferred (on the roadmap, off `BOARD.md` until explicitly pulled in)**:
   - Multi-human `3.x` table controls (action timers, consent undo
     `propose_undo`, `replace_seat_with_bot`, and stateless REST/webhook async
     play).
   - Developer/LLM extras: single-game Python/Rust `Game` SDK + scenario
     builder, and `zvtes` MCP server.
   - `zvtes-web` post-v1 milestones: 2p/3p tables, multi-human invite rooms,
     Replay + `train.assess` inspector, and (only if the owner pivots
     `zvtes-web` later) chat/lobby/tournament layers.
   - Persisting unclaimed `claim` codes across server reboots (claimed seat
     tokens already persist in Postgres; unclaimed codes only matter if
     slow-start/async invites are added later).

## Explicit non-goals and guardrails

Do not build any of the following without an explicit owner decision:

- **No accounts, login, matchmaking, or ELO/ratings on `engine.krcg.org`**:
  the engine server stays anonymous; external platforms own accounts/lobbies.
- **No bot difficulty tiers or artificially weakened bots**: single strongest
  `network` bot only (plus the built-in scripted profiles).
- **No mobile/phone layout or built-in deckbuilder in `zvtes-web`**: desktop
  `1366x768+` only, using auto-refreshed external deckbuilder links, Precons,
  and Teach the Bot.
- **No speculative protocol or server features without an immediate consumer**:
  never add wire fields, modes, or endpoints until `zvtes-web`, SC, or an
  explicit owner ask requires them.
- **No past event-log replay on full snapshot / server restart**: `Joined`
  delivers live `TableView` + pending `Decision`; brief disconnects use the
  4,096-frame `after` buffer.

## Settled decisions and explicit rejections

| Topic | Decision | Rationale |
|---|---|---|
| Lean 4 formal proofs | Dropped permanently | Proving 4,200 English card defs lacks an independent spec; property sweeps (`fuzz`, `elision`, `events`, `rulings-v5.csv`) cover invariants pragmatically. |
| Frontend strategy | Dual-track (minimal SC upstream + flagship first-party WoD client) | Free-move sandboxes cannot match engine-native UX, yet upstream SC bot support stays valuable with minimal hook-only touch. |
| Shared engine commons | Open Engine-as-a-Service (`engine.krcg.org`) | One rules-correct oracle any platform (SC, `zvtes-web`, Elysium, Meia Lua, JOL) can host games on. |
| Bots in SC human rooms | Engine-backed room (`>= 1` bot runs state on `engine.krcg.org`) | Bots cannot parse un-refereed free-drag mutations; SC keeps Lobby, Presence, and Chat while `engine.krcg.org` runs the table. |
| Shuffling policy | 100% pure unbiased Fisher-Yates (no hand smoother) | Hand smoothing warps 60-vs-90 VTES deck math; keep uniform permutations backed by statistical verification tests. |
| Bot compute budget | Strict `< €100` cap (`€0` M6 ablations + `~€50–€70` cloud GPUs) | Validate architecture locally on a 5-deck `bench` first; only consider raising €2k+ community/sponsor compute after clearing the Human-Level Gate. |
| Protocol versioning | **Beta** `3.x` under strict semver + URL major prefix (`/v3/...`) with unprefixed alias always on latest major (owner, 2026-12-16) | `3.x` exited alpha after `3.13.0`: `schema_compat.py --check` enforces a major bump (`4.0.0+`) for any breaking removal/rename, and pinning majors in the URL path works uniformly for HTTP, browser WebSockets, `/docs`, `/schema.json`, and nginx multi-binary routing without extra DNS/TLS certs or in-process wire shims. |
| RNG and turn snapshots | Pure-Rust zero-dep keyed `ChaCha8` sub-streams + per-turn compressed JSON `Entry::Checkpoint` | `ChaCha8` (128-bit hex seed) keeps `crates/engine` zero-dep, spans 60–90 card libraries, and resists state inversion in multi-human play; Unlock-boundary `Entry::Checkpoint` via optional `snapshot` `serde` feature (`#[serde(default)]`) survives additive `GameState` edits and loses at most one turn on divergence. |
| Monolith sharding | `cards/defs/` by primary `CardType` (A–M/N–Z above 250), `cards/vampires/` alphabetical, `cards/` vocabulary/queries/eval, `plays/`, `draws/`, `actions/`, and `combat/` by responsibility | Co-locates shared card mechanics (~13 files of 3–9k LOC in `defs/`), keeps uniform ~5k LOC vampire shards, separates `Interrupt` definitions/dispatch from draws/search, and isolates card AST types, actions, and combat for snapshot `serde` derives and `defs.json` export without changing crate exports. |
| `zvtes-web` topology | Monorepo (`web/` + `sdk/ts/` for `@krcg/zvtes-client`) | Shares `crates/api/protocol.ts`, `mise.toml` (`node = "24"`), CI, and `deploy/` atomically while keeping `@krcg/zvtes-client` publishable for external platforms. |
| Reusable card compositor | Static assets + build-generated `/art/<slug>.webp` on `static.krcg.org` (`krcg-static`); renderer package in `sdk/card/` (`@krcg/vtes-card`: headless core + Svelte 5 + `<vtes-card>` Web Component) | Keeps `zero-vtes` single-repo to build and evolve (mirroring `sdk/ts/`) while giving any VTES platform, deckbuilder, blog, or Codex both open static assets (`manifest.json`, frames, cropped art, OFL fonts) and a framework-agnostic embed. |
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
- **Live table sync primitives (`3.x` additive)**:
  - **Shipped (`3.1.0`, bundled with `3.0.0` at deploy)**: seat
    connect/disconnect/reconnect `presence` notifications and
    `joined.seats[].connected`.
  - **Deferred (when multi-human / async play is pulled in)**: optional action
    timers, multiplayer consent undo (`propose_undo`), host/timeout recovery
    (`replace_seat_with_bot`), and optional stateless REST/webhook hooks for
    async play.
- **Developer and LLM surfaces**:
  1. **Shipped**: canonical card AST export (`data/defs.json` +
     `data/defs.schema.json`, generated and `--check`ed via
     `mise run defs-check`).
  2. **Shipped**: reference TypeScript client in monorepo `sdk/ts/`
     (`@krcg/zvtes-client`, re-exporting `crates/api/protocol.ts` and shared
     with `web/`) and reusable 4-layer card compositor in `sdk/card/`
     (`@krcg/vtes-card`: headless `/core`, native Svelte 5 `/svelte`, and
     `<vtes-card>` Web Component mirrored with its open static assets onto
     `static.krcg.org`).
  3. **Deferred**: single-game Python/Rust SDK (`Game` wrapper with `.clone()`,
     `.step()`, and YAML/dict scenario builder) alongside `GamePool`, and
     `zvtes` MCP server.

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
  consuming `@krcg/zvtes-client` (`sdk/ts/`) and `@krcg/vtes-card`
  (`sdk/card/`), styled in Black Chantry V5 Print Charcoal with steel-blue
  primary CTAs, strict semantic crimson (blood, pool, damage, torpor, warnings
  only), and self-hosted OFL fonts.
- **Authentic 4-layer VTES card compositor**: cropped art (`/art/`) + 65 naked
  transparent-window frames (`/frame/`, `manifest.json`) hosted on
  `static.krcg.org`, tightened official KRCG SVGs, vectorized V5 text hierarchy,
  Full 5:7 proportions across board, hand, and Loupe, and fixed square slots
  for in-place 90° locking.
- **Symmetric-inward 2-lane flat tabletop**: physical clockwise seating (**Prey
  on left, Predator on right**), uniform in-play card size, two sub-lanes per
  player (non-minion permanents closer to center, minions behind), zero-scroll
  flat crowding escalation (shingled stacks -> elastic growth -> uniform scale),
  global `A`–`E` seat letters, physical Edge token, flush peeking Hand dock,
  and a flush `244–320px` Loupe / SVG-Log / Stage / Pass right column.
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
