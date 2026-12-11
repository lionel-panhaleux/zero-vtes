# Human play: the human seat and the fork

A human plays the engine and its bots through a fork of
[Succubus Club](https://github.com/thomasWajs/succubus-club) (SC),
served at `https://sc-bot.krcg.org` against `https://engine.krcg.org`.
What a client reads is [`protocol.md`](protocol.md); how the server is
built, [`online-plan.md`](online-plan.md); the fork's working log
(Thomas's style, branches, PRs, recipes, traps),
[`platforms/sc.md`](platforms/sc.md). This page: the decisions on human
play, what the host does for the human seat beyond what the protocol
states, the fork's interface, the checks and running the fork. Active
work sits in [`../BOARD.md`](../BOARD.md); multi-human redaction,
per-window stops, and spectators landed in Protocol `3.0.0`
([`protocol.md`](protocol.md) §2, §8, §9).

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
  under the service's 3 GB); past them, no undo. In multi-human games,
  undo is limited to the seat's own previous decision when no other seat
  acted and nothing hidden was revealed since.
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

## The fork's interface

The table is the interface (owner, 2026-10-01): the engine knows what
can be done, so it replaces SC's guesses (the hand's glow, a
declaration's valid targets, the usage editor) instead of a list of
options. The fork's code says how (`src/client/engine/interaction.ts`,
`driver.ts`, `projection.ts`, `log.ts`); where each option is answered
is sc.md "The integration's shape".

- **Highlights carry the meaning**: usable (a card that can be played,
  a minion with something to do), candidate (click to choose it), staged
  (the card being played).
- **A click narrows the engine's options** (each a whole combination:
  card, mode, actor, target); what still differs is asked in table
  order (the card, the minion playing it, the Disciplines and level, the
  target), candidates glowing; one option left, it is taken. Escape or a
  right click cancels; drags say the same.
- **The central box** shows what is going on (the action, the
  referendum, the combat, on SC's own panels, read-only) and the choice
  under way; SC's controls that mean an engine option are that option,
  the others hidden. SC has no combat UI to imitate: a combat's choices
  are buttons.
- **SC's controls**: Cancel (Backspace) is the engine's undo, the fixed
  Pass (→ / Space) the decision's pass; one switch for `prompt_mode`.
- **The log is the engine's**: composed from the events' data, SC's
  per-mutation lines off while the fork projects the engine's views.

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

## Running the fork

Served at `https://sc-bot.krcg.org`: the fork's `zero-vtes-engine`, the
bots-only edition (the engine game, decks, preferences, About), built on
frankfurt by `deploy/sc_bot.py` (`SC_COMMIT=<sha>`, `operations.md`).

Locally, the fork plays on `https://engine.krcg.org` by default (the server's
network bots: temperature 0.5 and the nudges their weights trained with,
`zvtes_policy::profiles::NETWORK`): a session never plays test games there
(they pollute the recorded corpus, sc-change); a visual check the owner asks
for plays on a local server (below):

```
cd ../succubus-club && npm install                # once
npx vite --config vite/config.dev.mjs --port 5188 # then http://localhost:5188
```

`VITE_ENGINE_SERVER=http://localhost:8040` plays on a local server
instead (`ZVTES_POLICY=target/policy.zvp cargo run -p zvtes-server
--release`; its configuration: `crates/server/src/main.rs`).

Pick a deck (Preconstructed → Fifth Edition …: the server refuses a deck with
cards outside its pool, the fork names them), then "Play against Bots (rules engine)".
Dev flags: `VITE_FAST_TRACK_ENGINE_GAME=1` starts a game at once;
`VITE_ENGINE_AUTOPLAY=1` plays your seat at random with the consistency check.
The fork's own checks: `npx vue-tsc --noEmit`, `npx eslint .`,
`npx prettier --check .`. Look at the table in a visible tab: a hidden one
gets no animation frame (Phaser draws nothing) and throttled timers (the
soak mode uses no timer). Editing the fork while a game runs hot-reloads
the game screen: don't.

What the fork changes in SC: `src/client/engine/` (new: `host.ts` the
server client, `api.ts` copied from `crates/api/protocol.ts`, `log.ts` the
log), `store/engine.ts`, `Engine*.vue` components (`central/`,
`ui/ingame/EngineText.vue`, `rightColumn/EngineLog*.vue`; sc.md "The
integration's shape"), and hooks in `types/state.ts` (`GameType`),
`state/gameMutations.ts` (the gate), `state/setup.ts` (stop on reset),
the table's objects, `MainMenu.vue`: inline `GameType.Engine` tests (the
re-cut's are `useEngineMode()`). The bots-only edition removes the rest
of SC: the lobby, rooms, chat, availability, TrainBot, Puppeteer, saved
games, the SC server and Vercel functions, firebase, Ably and Sentry.
