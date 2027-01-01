# Human play: the human seat

Humans play the engine and its bots through `zvtes-web` at
`https://zero.krcg.org` ([`web-ui.md`](web-ui.md)) against
`https://engine.krcg.org`. What a client reads is
[`protocol.md`](protocol.md); how the server is built,
[`online-plan.md`](online-plan.md). This page covers the settled decisions on
human play, what the host does for a human seat beyond the protocol, and the
online verification checks. Active work sits in [`../BOARD.md`](../BOARD.md);
multi-human redaction, per-window stops, and spectators landed in Protocol
`3.0.0` ([`protocol.md`](protocol.md) §2, §8, §9).

## Settled

- **The view is a dedicated DTO** (`TableView`, protocol §6), never the
  engine's state serialized: the engine's layout keeps changing, a
  platform must not depend on it.
- **The bots a human meets are the trained network** (the server's
  `network` profile, online-plan.md "The bots"), not the scripted bots.
- **License**: MIT + the Dark Pack notice (`LICENSE`, `README.md`).
- **The natural move is the input** (owner, 2026-09-30): every option
  is reachable by a real move on the table, a panel only the fallback;
  refusing table moves and asking to "pick an option" did not work as
  an interface in the first owner session.
- **JOL, Elysium**: not plugged in; what it would take in
  [`platforms/jol.md`](platforms/jol.md),
  [`platforms/elysium.md`](platforms/elysium.md).

## The host's human ergonomics

The commands a human seat has beyond `answer` (`allocate`, `vote_all`, `undo`,
protocol §4), the options it is offered (copies alike in hand one option, a
search's zone, any card named in one `name_card` answer, protocol §7) and its
settings (`prompt_mode` and the lone pass passing by itself, protocol §8) are
the protocol's. What the host (`crates/host/src/session.rs`) adds to them:

- **Smart-pass delegation** (`Settings.prompt_mode: "smart"`, protocol §8):
  when `prompt_mode` is `"smart"` and the pending window has no explicit `stop`
  override, `Session::advance` and `Session::shown` delegate all noise and
  zero-effect classification to `Engine::smart_filter`
  (`crates/engine/src/relevance.rs`, `docs/engine.md` §6.24): hiding
  out-of-moment wakes/unlocks, legal no-ops, pure block denials and
  unmatched-attempt options, early bleed reductions, early combat-untimed
  aggravation/anti-aggravated effects, and out-of-moment `AnyImpulse` options
  while always prompting `DeclareBlock` declines and keeping legitimate wake
  and cycling opportunities in their natural window, and auto-resolving
  zero-effect mandatory phase triggers (detected generically via clone-probe,
  such as 0-torpor `Dragonbound`, `Nightmares upon Nightmares` with no affected
  minion, or `Recalled to the Founder` with fewer than 3 same-clan vampires) or
  a decision left with `Pass` alone. Once a human seat in `smart` mode (without
  a window `stop`) explicitly passes a `Relevant` wake/unlock prompt
  (`Engine::is_wake_option`) in `ActionBlock` or `ActionBlocksDeclined`,
  `Session` suppresses repeat wake/unlock prompts in that window for the rest
  of the same action unless stealth drops (`ActionBlock`), bleed increases
  (`ActionBlocksDeclined`), the bleed target redirects, or the action continues
  after a block, restoring that state on undo.
  A hidden option keeps its engine index; the record keeps the options shown.
- **All votes one way** casts the seat's vampires' votes and prisci ballots,
  its political card's vote, and any card-granted votes (`CastGrantedVotes`)
  as each turn of the polling comes (including a 0-vote priscus or an untitled
  vampire with printed ballots); the Edge, a card burned for a vote, Business
  Pressure pool-for-votes, plays, and abilities stay single options. A
  vote bonus reaches only a vampire that has not cast yet: play cards
  before ordering the votes.
- **Undo** against bots (owner, 2026-10-18: "cancel anything anytime"):
  in solo games (`solo`), the session keeps the engine before each human
  decision, the bots with it so they answer again alike, 64 at most (an
  engine clone late in a game is 20–30 KB: 64 games of 64 about 120 MB,
  under the service's 3 GB); past them, no undo. A solo seat can also undo
  its last decision after a natural game-over (`humans_ousted`,
  `last_standing`, or `time_limit`) while the table remains live in memory
  (`Over.undo` / `Over.decision`, reopening the live game and clearing its
  persisted end state in the store). In multi-human games, undo is limited
  to the seat's own previous decision while live when no other seat acted
  and nothing hidden was revealed since.
- **Window Stops** (`Settings.stops`, protocol §8): per-window `stop` or
  `auto_pass` overrides take precedence over `prompt_mode` (mandatory
  windows without `Pass` always prompt); `auto_passed` events are private
  to the seat and never broadcast.
- **AST-derived structured decision metadata** (`crates/host/src/describe.rs`,
  `crates/host/src/effects.rs`, protocol §5–7): every `use_ability` option
  emits non-empty curated `effects` (including cost prefixes and target
  filters) and distinct `apart` across co-offered sibling abilities; every
  terms window (`play_terms`, `action_terms`, `rider_terms`,
  `referendum_terms`) emits an explicit `about.detail` slot code; and every
  allocation / referendum view exposes explicit point/term `effects` polarity
  so clients render concise prompts and labels without scraping English text.

## Checks

- `cargo test --profile ci -q` covers the host and the renderer (default
  members); `HOST_SEEDS=n` deepens `crates/host/tests/events.rs` (the
  table kept from the events against each view, undo, allocations and
  vote orders, every option and decision told), `HOST_SEED_FROM=n`
  starts there, `HOST_REDUCE=1` names each view field the events missed
  and `HOST_TRACE=1` prints the events and views; engine-side
  allocation shapes in `tests/politics.rs` / `tests/precon.rs`;
  `crates/host/tests/records.rs` reads the corpus whole.
- `cargo clippy -p zvtes-server --all-targets --profile ci -- -D warnings`
  and `cargo test -p zvtes-server --profile ci` (not a default member: a
  restart resuming a game left going and ending a stale one, the games
  left going ended when they cannot be, on the file store, and on Postgres
  with `ZVTES_TEST_DATABASE_URL` naming a scratch database);
  `scripts/check_ts.sh` (a game typed against `protocol.ts`); with a
  server running (Node 22 or later, for its `WebSocket`), `node
  crates/server/tests/client.mjs <url>` plays a game over HTTP and
  WebSocket (its seed the server's, not the one it asks), has a deck
  with a card outside the pool refused and one checked by its cards'
  names (`/cards`, `/decks/check`) (with `ZVTES_ADMIN_TOKEN`, its
  feedback read back from `/admin/feedback`, one spec dealt twice
  differently and the operator's seed kept), `node
  crates/server/tests/load.mjs <url> <n>` n at once, `node
  crates/server/tests/rejoin.mjs <url>` a seat joining again (after its
  last `seq`, after an older one, afresh, on a second socket taking the
  seat from the first). `uv run --script scripts/minimal_client.py
  <url>` plays protocol §2's Python client against it.
