# The zvtes protocol

<!-- The one protocol document. The server shows it as the intro of its
API reference (https://engine.krcg.org/docs: `crates/api/openapi.json`,
generated with this file as `info.description`, its title line dropped):
write for outside readers. The reference is `crates/api` (Rust);
`schema.json` (JSON Schema 2020-12), `openapi.json` (OpenAPI 3.1) and
`protocol.ts` (TypeScript) are generated from it, the version is
`PROTOCOL_VERSION`. Code cites sections as `docs/protocol.md §N`: keep
the numbers. -->

How a client plays a game of *Vampire: The Eternal Struggle* on the
zero-vtes engine: a rules-enforcing engine with bots, served at
`https://engine.krcg.org/v3` (pinned major, recommended; unprefixed
`https://engine.krcg.org` always aliases the latest major). The client shows
the table and turns its user's moves into answers; the engine decides
what is legal, runs the bots and says what happened. No account: a game
is created by one request, each interactive seat claims its own private
token once, and each plays over a WebSocket. Every game is recorded,
anonymously, and kept two years to train and test the engine (§11).

Version **3.23.0**. The types: the models of the [API
reference](https://engine.krcg.org/v3/docs), also as
[JSON Schema](https://engine.krcg.org/v3/schema.json) (2020-12) and
[TypeScript](https://engine.krcg.org/v3/protocol.ts) (all also served
unprefixed at `/docs`, `/schema.json`, `/protocol.ts`). A zero-dependency
reference TypeScript client (`@krcg/zvtes-client`, `sdk/ts/`) re-exports the
generated types and wraps the HTTP routes, one-time claim handshake,
WebSocket session (`after` catch-up, auto-reconnect, `rate_limited` retry,
`seat_taken` handling, `presence`, `feedback`), and typed commands.

## 1. Model

- A **game** has 2 to 5 seats in seating order (0, 1, …), each a `human`,
  an `external_agent`, or a `bot` (at least one interactive seat: `human`
  or `external_agent`). `network` runs the served neural policy;
  scripted profiles (`aggro_bleed`, `wall`, `random`) remain built in.
  A game of 2 seats plays VEKN's two-player variant: a contested vampire
  stays in play and acts (a `contested` marker, its contest cost, 1 pool
  or more by Democritus, in each of its controller's unlock phases or
  yielded; no `leaves_play`), two contested copies' title is not contested,
  and the first player gets 3 transfers in their first influence phase,
  then everyone 4. Its decks follow the variant: a library of 40 to 60
  cards, every card on VEKN's list of allowed cards in 2-player VTES (else
  `SpecError` `two_player_deck`: `seat`, `cards` off the list, `library`);
  `GET /catalog?seats=2` lists VEKN's suggested 2-player decklists.
- A Methuselah whose library is exhausted and whose turn began short of
  a full hand may announce a **withdrawal** in their unlock phase
  (`withdraw_from_game`): kept until their next turn begins — no pool
  lost or spent, no blood a vampire of theirs loses or spends, no minion
  of theirs in combat — they leave the game with half a victory point,
  their predator gaining nothing (rules-qa 90.9; tournament rules).
- While a First Tradition: The Masquerade is in play, each Methuselah's
  turn begins with the `may_skip_turn` decision: `skip_turn` skips their
  entire turn (nothing of it happens, the next Methuselah's turn begins), `pass`
  plays it.
- In their influence phase, a Methuselah's Sabbat vampire following no
  **path** may burn 1 blood to follow one (`follow_path`: its `minion`,
  the path its `value`: `caine`, `cathari`, `death_and_the_soul`,
  `power_and_the_inner_voice`); the path a vampire follows is its trait
  (`path_of_…`, §6) (rules-qa 49.7; Black Chantry 2025-06-12).
- A vampire meeting a card's requirement once each game (Vidal
  Jarbeaux), on a requirement listing alternatives, has its Methuselah
  choose which it meets as the card is played (`meet_as`, the decision's
  `about.detail` `meet_as`: its `minion`, the alternative its `value`: a
  clan, sect or title, `votes` for a nondescript "X votes" title meeting
  "titled", `black_hand`, `seraph`, `slave`, `circle`, a path, `flight`,
  `untitled`, `not_red_list`, `not_sterile`), asked only when more than one
  is left (owner, 2026-11-12).
- A combat's windows ask every Methuselah in turn: the acting one, the
  defending one, then the others clockwise from the acting one, a
  Methuselah outside the combat offered only what reaches it (spec
  §2.1.1; from 2.15.0).
- The engine asks one **decision** at a time, of one seat: a list of
  **options**, every legal move, each a whole move (card, mode, actor,
  target). The seat answers with an option's `index` (a `name_card` option
  with the card it names, §7). Nothing else changes the game.
- A client sends **commands** for its seat and receives **messages**
  addressed to it. Between two of the human's decisions the host answers
  the bots' and sends what happened as **events**.
- Windows nobody can act in are skipped (the engine's shortcuts).

The client never needs the rules: what is legal is the option list, what
happened is the events, what is on the table is the view. All three are
structured data — ids, seats, cards, amounts — and the client composes
what it displays, its own way. An English rendering comes alongside only
for a client that asks (the `text` setting, §8).

## 2. Lifecycle

```
client                                  host
  POST /games  {spec}          ──────▶   validates, deals
               ◀──────  {game, seats: [{seat, claim}], spectator_token, dealt}
  POST /games/{game}/claim {claim} ──▶   redeems one-time claim
               ◀──────  {game, seat, token}
  WS /games/{game}/ws          ──────▶
  {"type":"join","token":"…"}  ──────▶
               ◀──────  joined {game, seat, seats, settings, view}   seq 1
               ◀──────  events  (the deal)                            seq 2
               ◀──────  events  (a bot's decision and what followed)  …
               ◀──────  decision {decision: 7, options, view}
  {"type":"answer","decision":7,"option":3} ─▶
               ◀──────  events  (decided 7, its effects)
               ◀──────  events  (each bot decision, one message each)
               ◀──────  decision {decision: 15, …}
  …
               ◀──────  over {vp_halves, winner, reason, view}
```

- `POST /games` returns one-time `claim` codes (one per `human` or
  `external_agent` seat) and a `spectator_token` for read-only public
  spectators. Each participant redeems its own claim once at
  `POST /games/{game}/claim` to receive a private WebSocket `token`
  (a second redeem answers 409, so the creator cannot hold another
  player's token once claimed).
- Every message carries `seq`, numbered per seat from 1. After a
  disconnection the client sends `join` with `after`: the last `seq` it
  received. The host resends what followed (or, if it no longer holds
  it, `joined` and the pending decision: a fresh start from the view).
- A client that rebuilds its table from the game's start (a refreshed page)
  joins `after` 0. When the host still holds every message, it sends `replay`
  (unnumbered), then the messages from `seq` 1: those up to `replay.through`
  are the game so far, told again; what follows (the pending decision, or the
  end) is live. Otherwise it answers as a fresh start, with no `replay`.
- In multi-human games, when one seat answers a decision, the host pushes
  the resulting redacted `events` (and next `decision`, if applicable)
  immediately over every other connected seat's WebSocket.
- A **spectator** connects to the same `/games/{game}/ws` endpoint and
  sends `join` with `spectator_token`. Spectators receive `joined` with
  `seat: null`, `spectator: true`, and `seq` set to the current public
  broadcast cursor (`0` before the first public event, or `N` mid-game,
  so subsequent broadcast messages continue at `N + 1` and `after: N`
  resumes cleanly). Spectators share read-only public views (never
  evicting each other, never receiving `decision`, `looked`, or
  `auto_passed`, and any non-`join` command refused with `not_your_turn`).
  When `spec.spectator_delay` is set (seconds), live spectator frames are
  buffered for that duration before delivery.
- A seat plays on one connection: the newest `join` takes it. The
  connection it was on gets `seat_taken` (unnumbered) and is closed; a
  client receiving it must not join again from there (another tab or
  device has the seat). A refreshed page wins over a socket the host has
  not yet seen die.
- While a game is live, connecting, disconnecting, or reconnecting an
  interactive seat (`human` or `external_agent`) emits a numbered
  `presence` message (`{seat, connected}`) to every other joined
  interactive seat and spectator (buffered under `spectator_delay` when
  set). A seat never receives `presence` for itself, replacing a live
  socket on the same seat (`seat_taken`) emits no disconnect, and
  `joined.seats[].connected` reports each interactive seat's current
  connection state (absent for bots).
- A command accepted has no reply of its own: its effect comes as
  events (an `answer` as an `events` message starting with `decided`);
  but `feedback`, answered `noted`. A refused command changes nothing
  and is answered by an `error`. Both carry the command's `id` as
  `reply_to`.
- Commands are limited per connection (a few dozen a second): over it,
  a command is refused with `rate_limited` (unnumbered: `seq` 0, no
  `reply_to`). It was not taken: send it again a moment later. A client
  answering at once, with no user in the loop, meets it.
- The game ends when one Methuselah is left, at the time limit, when
  every interactive seat (`human` and `external_agent`) has been ousted
  (`humans_ousted`; when one human is ousted while another remains in the
  game, play continues), or when an active interactive seat leaves
  (`abandoned`). After the idle timeout (`joined.idle_timeout`), the host
  evicts the game from memory with `over` (`idle_timeout`). A claimed seat
  reconnecting later with its token to `/games/{game}/ws` lazily resumes an
  `idle_timeout` or `server_restart` game from its record: every seat
  joining gets a fresh start (`joined` and any pending decision, interactive
  seats named `human` or `external_agent` — a record keeps no display name).
  A server restart resumes active games still within their idle window at
  startup and marks the rest `server_restart` (§11); if a record can no
  longer replay (a rules change or a bot no longer served as recorded),
  joining it is refused (`over` or 404, §10).

### A minimal client

Python, with the `websockets` package: it plays the first option of
every decision against three scripted bots. It is
`scripts/minimal_client.py` (the api crate's tests keep the two alike):
`uv run --script scripts/minimal_client.py [server]`, the server's base
URL (`https://engine.krcg.org` by default, `http://127.0.0.1:8040` for a
local one).

```python
# /// script
# dependencies = ["websockets"]
# ///
"""Plays the first option of every decision against three scripted bots:
`uv run --script scripts/minimal_client.py [https://engine.krcg.org]`."""

import asyncio, json, sys, urllib.request
import websockets

SERVER = sys.argv[1] if len(sys.argv) > 1 else "https://engine.krcg.org"

def get(path):
    return json.load(urllib.request.urlopen(f"{SERVER}{path}"))

async def main():
    decks = dict(get("/catalog"))
    deck = decks["Toreador (Fifth Edition)"]
    # The bots sent with no deck: the server deals theirs.
    seats = [{"name": "Me", "deck": deck, "player": {"type": "human"}}] + [
        {"name": f"Bot {i}", "player": {"type": "bot", "profile": "wall"}}
        for i in range(1, 4)
    ]
    body = json.dumps({"seats": seats, "client": "my-client 0.1"}).encode()
    request = urllib.request.Request(
        f"{SERVER}/games", body, {"Content-Type": "application/json"}
    )
    created = json.load(urllib.request.urlopen(request))
    game = created["game"]
    claim_body = json.dumps({"claim": created["seats"][0]["claim"]}).encode()
    claim_req = urllib.request.Request(
        f"{SERVER}/games/{game}/claim", claim_body, {"Content-Type": "application/json"}
    )
    claimed = json.load(urllib.request.urlopen(claim_req))
    socket = SERVER.replace("http", "ws", 1)
    async with websockets.connect(f"{socket}/games/{game}/ws") as ws:
        await ws.send(json.dumps({"type": "join", "token": claimed["token"]}))
        answer = None
        async for frame in ws:
            message = json.loads(frame)
            if message["type"] == "decision":
                option = message["options"][0]["index"]
                answer = {"type": "answer", "decision": message["decision"], "option": option}
                await ws.send(json.dumps(answer))
            elif message["type"] == "error" and message["error"] == "rate_limited":
                await asyncio.sleep(1)  # not taken: send it again
                await ws.send(json.dumps(answer))
            elif message["type"] == "over":
                print(message["reason"], message["vp_halves"])
                break

asyncio.run(main())
```

## 3. Identities

| What | Type | Notes |
|---|---|---|
| Seat | integer from 0 | seating order; prey is the next seat |
| Card | `KrcgId` | KRCG card id ([vtes.json](https://static.krcg.org/data/vtes.json)); a deck lists ids as strings, or names (`GET /cards`, §10), recorded by ids |
| Copy | `CopyId` | one physical card as the viewer follows it; a minion is its card's copy |
| Decision | `DecisionNo` | decisions taken so far, all seats; answers name it |
| Option | `index` | the engine's index in the pending decision |

**Copies.** Cards are numbered where the viewer can follow them: on the table
(minions, cards in play and stored on them or on a minion, the viewer's own
uncontrolled vampires; another seat's face down ones are backs), in face-up
piles (ash heaps, removed, limbo) and in the viewer's own hand (another seat's
while a card reveals it, or a card in it drawn face up: Agaitas). A card in a
hidden place — another seat's hand, any library or crypt — has no number: a card
back, `{}`; one an effect reveals from a library or a crypt (a top card: Mesu
Bedshet, Petra Resonance, Andrew Stuart; a search's find the card says to
reveal: Sakhar, Disciple of Lazarus) is told to every seat by a `revealed`
event, its `id` without a number; another seat's hand an effect lets the seat
look at (SchreckNET, Vaticination) is told to that seat alone by a `looked`
event, the cards as they stood, ids without numbers (the look lasts while the
action does); a `hand` event tells another seat's hand turning face up or down
for the viewer (an open hand, a look), each card's number while it is open. A
card coming into a numbered place from a hidden one takes a fresh number, never
used before for this viewer, once a view has shown it out of sight; one out of
sight and back between two views keeps its number (its moves in and out told:
the same physical copy, nothing more). So a number tells nothing the card's face
and its moves do not. Two seats may number the same card differently; records
use the engine's own numbers.

**Labels.** A card whose face the viewer sees carries `nth`: its label
among the copies of that card from the same deck ("Embrace #2"), the
lowest number no other visible copy holds, given as it comes into sight.
A minion, in the view and as it enters or leaves play, also carries
`numbered` from the second minion of its name the viewer meets in the
game, whatever its deck ("War Ghoul (2)"), kept once given (an undo
takes back those given since); never a ghoul token.

## 4. Commands (client → host)

A JSON object tagged by `type`, with an optional client `id` (echoed by
an `error`).

| `type` | Fields | Effect |
|---|---|---|
| `join` | `token`?, `after`? | take the seat (the first frame on a server connection: the seat's token); `after`: resend the messages after that `seq` (0: the whole game, behind a `replay`, §2) |
| `answer` | `decision`, `option`, `card`? | take an option; a `name_card` option with `card`, the library card named (a KRCG id of `GET /cards`) |
| `allocate` | `decision`, `amounts` | an allocation of points answered whole (one amount per `allocation.recipients`) |
| `vote_all` | `decision`, `favor` | all the votes `votes` counts, one way; holds for the rest of the polling |
| `undo` | `decision` | take back the seat's previous decision, from the pending `decision` or a solo game-over `over` (when `undo` is true); sent twice, undoes once. In a solo game (one interactive seat against bots), takes back up to 64 of its own decisions with every bot decision, vote order (`vote_all`'s) and pass since (the bots answer again as they did), including after a natural end (`humans_ousted`, `last_standing`, `time_limit`) while the table is still live in memory; in a multi-human game, only while live and when no other seat or bot acted and nothing hidden was revealed or drawn since; the view as first sent at that decision, the numbers given since never given again (§3) |
| `settings` | `prompt_mode`?, `views`?, `text`?, `stops`? | change some settings (§8); allowed at any time (even when not this seat's turn); if this seat has a pending decision, it is sent again |
| `leave` | — | end the game, recorded as abandoned (refused with `not_your_turn` if this seat is already ousted while another interactive seat remains) |
| `feedback` | `text` (1 to 4,000 characters, trimmed) | a problem or a remark, kept in the record at the pending decision (else the last one), also once the game is over; answered `noted` |

## 5. Messages (host → client)

A JSON object with `seq`, `reply_to`? and a `type`:

| `type` | Fields |
|---|---|
| `joined` | `protocol`, `engine` (commit), `game`, `seat` (`null` for a spectator), `spectator` (`true` for a spectator), `seats` (`name`, `kind`: `human` / `bot` / `external_agent`, `bot` profile, `connected`? for interactive seats), `settings`, `idle_timeout`, `view` |
| `events` | `events`: one step — a decision taken and what it did until the next — or the engine's run before a decision, a scene end (`action_ends`, `combat_ends`, `referendum_ends`), or the end (§9); `view` after a step, after a scene end when further events follow, or after the run before a decision the host takes, when `views` is `steps` (§8) |
| `decision` | `decision`, `seat`, `window`, `source`?, `purpose`?, `about`?, `play`?, `due`?, `options`, `undo`, `allocation`?, `votes`?, `unplayable`?, `unplayable_by_actor`?, `unplayable_in_play`?, `view`; `prompt` with `text` |
| `over` | `vp_halves` (per seat), `winner`? (the most VPs, at least 2, alone), `reason` (`{"type": …}`: `last_standing`, `time_limit`, `humans_ousted`, `abandoned` + `seat`, `idle_timeout`, `engine_error`; in a record only, `server_restart`), `undo`? (true when a solo interactive seat may still `undo` from a natural end while live in memory), `decision`? (`DecisionNo` to send with `undo` when `undo` is true), `view` |
| `noted` | `decision`: the seat's `feedback` recorded, at that decision (`reply_to` its `id`); optional `receipt` (128-bit lowercase hex per-report token issued by the server for anonymous reply lookup via `POST /feedback/replies`, absent in offline hosts) |
| `presence` | `seat`, `connected`: an interactive seat connected (`true`) or disconnected (`false`), sent to other joined interactive seats and spectators while the game is live |
| `replay` | `through`: sent first, unnumbered, to a seat joining `after` 0 (§2): the messages up to this `seq` are the game told again, the ones after it are live |
| `error` | `error`: `stale` (+ `expected`), `not_your_turn`, `option` (+ `index`), `card` (+ `id`: a `name_card` answer without a library card of the host's, or a card sent with another option), `no_undo`, `allocation` (+ `reason`: `none`, `length`, `total`, `cap`, `min_nonzero`), `no_votes`, `over`, `not_joined`, `malformed` (+ `reason`), `rate_limited`, `seat_taken` |

`window` is a stable id (`minion_phase`, `action_block`, `combat_strike`,
…: the schema's `Window`). `source` is the card whose terms or effect
the decision chooses, or the in-flight card being responded to in a
`card_as_played` window, when it is one: the options' `effects` say what
each choice gets. On `card_as_played` decisions, `play` (`PlayView`)
exposes the in-flight play's player (`seat`), acting minion (`actor`),
played `mode` (Disciplines, level, card type), `target` (a Methuselah,
minion, card in play, or viewer-visible uncontrolled vampire), targeted
uncontrolled `slot` (`SlotRef`, keeping face-down uncontrolled cards
hidden to other seats), and announced play terms (`x`, `detail`,
`minions`, `points`, `slots`, `cards`, `term_seat`, `discipline`,
`clan`; cards named from a hidden hand are omitted from `cards` for
viewers who cannot see that hand).
`purpose` is what an effect asks the choice for, when one does (ids of
the schema's `Purpose`: `pay_or_burn`, `store_search`…, one per kind of
effect choice the engine asks). The purpose says the verb
(`remove_uncontrolled`: the slot chosen is removed); where it has
parameters, each option's `effects` give them (`minion_of`: what the
chosen minion gets — `lock`, `unlock`, `corruption`, `blood`, `damage`,
`burn`, `intercept`, `block` (a joint block's blocker), `cancel`
(`detail` `maneuver`: its maneuver canceled), a card `move`d onto it;
`ashur_picks`: `move` `to` the hand or the library;
`ash_to_library_top`: `move` `to` the library's top, `cut_library`:
`set_x` the cards cut from the top to the bottom; `retake_from_ash`:
`move` `to` the hand (the card taken back) or a draw; `replace_from_ash`:
`move` `to` the hand (the ash heap card picked), or beside Visit from the
Capuchin `draw_library` (replaced as the rules do: its counter);
`library_to_hand` with `about.detail` `may_search` (Porphyrion's "you
can search"): `resolve_printed` searches, `pass` neither searches nor
shuffles;
`may_lock_for_blood`: `resolve_rider` the lock;
`may_burn_looked_master`: `resolve_rider` the burn, `about.n` the blood
— asked only on a master, so its `decided` tells every seat a master was
seen on that library (accepted: the look itself is the looker's alone);
`x_convictions`: a conviction burned (`burn_in_play`) for `card`'s X;
`blood_or_burned`: the blood paid, or what burns on a pass); a secret
pick (`secret_number`, Game of Malkav; `rock_paper_scissors`) is told to
the other seats without its amount or effects, its `index` 0. `about` holds the
particulars a prompt names, beyond the purpose, the source and the options: `n`
(how many: still to pay, at most, to discard), `m` (a second amount), `cap`,
`seat` (whose minions, ash heap or hand), `minion` and `to` (the minions blood
moves between, a block attempt's; `margin_blood`: the recipient its pass skips),
`card` (named or in play), `clan` (or a circle), and `detail`, what sets it
apart within its purpose or terms window. Every `play_terms`, `action_terms`,
`rider_terms`, and `referendum_terms` decision carries an explicit
`about.detail` derived from the card AST (`second_unblockable_non_bleed`,
`blood_range`, `x_blood`, `x_convictions`, `discard`, `discard_any`,
`put_on_source`, `cost_reductions`, `grant_payer`, `title_grant`,
`cost_counters`, `count`, `blood_on_target`, `hand_to_bottom`,
`discard_at_random`, `chosen_blood`, `steal_pool`, `pool_or_blood`,
`pool_or_hand_cards`, `pool_or_ash_cards`, `pool_or_burn`, `gains_pool`,
`gives_pool`, `burn_allocated`, `move_allocated`, `lock_burn_allocated`,
`take_equipment`, …). A client renders its prompt from these structured fields
alone, as the server's English rendering (the `text` setting) does. `due` says
why a minion phase offers no `pass`: what it must do before it ends, each
`{kind, copy}` — `hunt` (a vampire with no blood, or one a card says must hunt,
hunts before any other action: spec §3.1.4; other minions' actions wait),
`action` (a vampire's printed mandatory action, Elen Kamjian's bleed),
`take_control` (the card taking control of its host this phase, Puppet Master),
`bleed` (a vampire a card put in play must bleed before the phase ends: Chain
of Command); empty whenever `pass` is offered. `unplayable` lists public
reasons why unplayable cards in the deciding seat's own hand are not offered
(`wrong_window` with `expected`, `no_master_phase_action`,
`mandatory_action_due`, `hidden_by_smart_pass`, `missing_discipline`, `barred`
with public `source`, `insufficient_blood`, `not_needed`, `no_target`,
`condition_not_met`, …, refined by structured `condition`
(`UnplayableCondition`), optional tag `detail`, and numeric `n`),
`unplayable_by_actor` gives the same structured reason per `(minion, id)` when
a hand card offered for another minion cannot be played by a specific staged
candidate minion, and `unplayable_in_play` gives the same structured reason per
own in-play `copy` (card or minion) whose active ability is timed in the
current window but cannot currently be used — never leaking hidden zones (§8).

## 6. The view

`TableView`: the table as the seat sees it — a snapshot to diff against
the previous one, never the engine's state.

- `turn`, `active`, `phase` (`unlock`, `master`, `minion`, `influence`,
  `discard`; `over` in the `over` message's view, however the game
  ended), `decision` (the next one's number), `transfers`? (the active
  seat's transfers left, during its influence phase), `turns_reversed`?
  (turns go to the right, to each seat's predator: Reversal of Fortunes;
  the prey still to the left), `active_effects`? (public active table, seat,
  minion, action, and combat effects and restrictions, updated via
  `active_effects` events).
- `seats[]`: `name`, `pool`, `vp_halves`, `turns_taken` (number of turns this
  seat has started so far, kept after oust), `ousted` (out of the game: ousted,
  or withdrawn), `withdrawing`? (a withdrawal announced, not broken),
  `withdrew`? (out by a withdrawal), `edge`, `shattered`? (the pool a
  shattered counter burns each unlock phase, Shatter the Gate), `prey`,
  `predator`; zones as cards `{copy?, id?, crypt?, nth?, numbered?}` —
  `crypt`, `library` (top last; while the seat searches it, the cards it may
  take show their `id`; the top of its own crypt or library a seat sees,
  Grendel the Worm-Eaten's or Tusk's, shows its `id` and number to that
  seat), `hand`, `research`? (Research's face-down area: backs to the other
  seats; zone `research`), `ash_heap`, `removed`, `limbo` (cards being
  played; Charming Lobby until its action ends); an ousted seat's places
  empty (its cards out of the game); `training[]` (library cards in the
  uncontrolled region with training counters, Web of Knives Recruit: as
  `in_play[]`'s, the counters the training's); `uncontrolled[]` (`card`,
  `counters`, `banished`, `cards`: the cards on a banished vampire, a
  created one's own its `card`); `ready[]`, `torpor[]` and `incapacitated[]`
  minions (an imbued that lost its last life, controlled and not ready, its
  `blood` the life it has gained there since (Rejuvenate): the rulebook's
  incapacitated region, its own zone `incapacitated`); `in_play[]` (cards on
  no minion; a lasting effect whose card is in the ash heap, Deploy the
  Hand's target counter, with no number).
- Minion: `card`, `kind` (`vampire`, `ally`: a library card, or a crypt one
  for an imbued raised as an ally (Pressing Flesh), `created`, `token`,
  `imbued`: a crypt card as a mortal ally, its `blood` its life), `name`,
  `blood`, `capacity`, `locked`, `contested`, `title` (id), `sect`
  (`camarilla`, `anarch`, `independent`, `sabbat`, `laibon`: live sect,
  printed, overridden, or considered; absent for non-vampires or while
  contested), `owner` (its card's Methuselah, when not its controller),
  `cards[]` (in play on it), `markers[]` (`kind`, `seat`, `n`, `card`),
  `traits[]` (`black_hand`, `infernal`, `red_list`, `blood_cursed`, `scarce`,
  `sterile`, `seraph`, `path_of_caine`, `path_of_cathari`,
  `path_of_death_and_the_soul`, `path_of_power_and_the_inner_voice`: as they
  stand, Black Hand gained, infernal made and a path followed included, none
  while it is contested; a Red List minion marked this turn carries a
  `red_list_mark` marker, its `seat` the marking Methuselah; a minion out of
  play with its cards, an `out_of_play` one; one contested yet in play, a
  `contested` one, its `contested` field false: a two-player game, §1),
  `disciplines[]` (`{discipline, superior}`: live effective Disciplines and
  virtues — printed, gained, granted, or lent; omitted while contested),
  `stored[]` (cards stored on it face down, Hukros, or on an ally's card,
  Shadow Court Satyr: hidden to the other seats, top last), `strength` and
  `bleed` (live base strength / bleed when differing from printed, e.g.
  superior ally versions, base-strength overrides, or life-scaled stats;
  omitted when matching printed or while contested), `mode` (`Mode`, recruited
  version of a multi-mode ally card; omitted for single-mode cards, non-allies,
  or while contested). An in-play card (`InPlayView`) also carries optional
  `mode` when a multi-mode card (e.g. a multi-level retainer) is uncontested
  and not on a contested minion.
- `action`: `seat`, `acting`, `kind` (`bleed`, `hunt`, …, `card`), `step`
  (`announced`, `open`, `attempt`, `declined`, `would_succeed`,
  `blocked`, `after_combat`, `resolved`, `diablerie`: the cards played
  on a diablerie and its blood hunt; a diablerie in combat, Amaranth's
  or Liquefy [VIC]'s, holds them with `combat` still set, the combat
  resuming after), the `card` and its `mode` and `x`, `source`, `target`,
  `bleed_target`, `directed_seats` (all Methuselahs the action is directed at,
  in seating order; `[]` for undirected actions, updated via `action_state`
  when redirected), `bleed`, `stealth`, `blocker`, `intercept`,
  `joint_blocker` (Coterie Tactics: the second vampire of a joint block
  attempt, or of a joint block the one not picked as the blocker),
  `declined`, `declining` (the attempt under way is short of the stealth and its
  Methuselah passed: blocks are not declined yet, and it declines unless
  the table helps the attempt before the round ends, rules-qa 82.1),
  `bleed_breakdown`?, `stealth_breakdown`?, `intercept_breakdown`? (public
  source-attributed `StatPart` lists summing to `bleed`, `stealth`, and
  `intercept`).
  A copy gone from the viewer's sight (with its ousted Methuselah: the card
  granting the action, a blocker; a target out of play) is none.
  `acting` is a minion on the table: the action ends (`action_ends`,
  `ousted`) once its Methuselah is ousted, mid-way too (a cost paying
  the last pool: RTR 19960530), and the effects under way
  (other seats' interrupts, a Life Boon) have settled.
- `combat`: `minions` (acting first), `round`, `range`, `sides[]`
  (`strike` once declared — the blocker chooses knowing the acting
  minion's — `maneuvers`, `presses`, and a minion out of the combat
  striking beside it, `second` (Winged Second), with its `second_strike`
  once declared: its strike request is the side's `combat_strike`, its
  options naming it). A strike: `kind`, `n`, `ranged`, `aggravated`, `card`,
  `resolved`, `text`, `breakdown`? (public source-attributed `StatPart` list
  summing to `n` for damage strikes). In a combat, a damage strike's (`hand`,
  `melee`, `damage`) `n` and `aggravated` are what it inflicts now if it lands,
  before prevention: the minion's strength and its bonuses, the opposing
  minion's reductions, aggravated as it resolves; `resolved`, once the pair
  resolved, the strike's damage, before prevention.
- `referendum`: `caller`, `step` (`terms`, `polling`, `shortfall`),
  `calling`, `card` (the political action card, or the card or vampire whose
  ability called it; absent for a blood hunt), `votes_for`, `votes_against`
  (live standing totals matching the engine tally, including the 3-vote prisci
  block, doubled votes, ignored/corrupted casts, and coalition withdrawals),
  `ballots_for`, `ballots_against` (standing prisci sub-referendum ballots on
  each side, omitted when 0; a strict majority adds the 3-vote prisci block to
  that side's votes), `terms` (`seats`, `cards`, `clan`, `allocated`,
  `effects` — each `allocated[]` entry carries `effects` stating what each
  allocated point does, such as `pool: -1` burned vs `pool: +1` gained or
  `burn` on a card, and `terms.effects` carries the referendum's effect on
  `seats`/`cards`), every `vote` cast (`seat`, `source`, `copy`: none once gone
  with its ousted Methuselah, its votes still counted, `favor`, `n`, `ballots`:
  prisci sub-referendum ballots cast alongside `n`, omitted when 0,
  `canceled`). A vote counted per something (ready Anarchs, counters, Red List
  minions) is counted again until the tally: its `n`, and the totals, are the
  count now, not the count at the cast.

## 7. Options

```json
{"index": 3, "kind": "play", "card": {"id": 100845}, "actor": 41,
 "mode": {"index": 0, "line": 0, "disciplines": [{"discipline": "dom", "superior": false}]},
 "target": {"kind": "seat", "seat": 2}}
{"index": 4, "kind": "resolve_rider", "card": {"id": 101011, "copy": 9},
 "effects": [{"kind": "pool", "seat": 0, "n": -2}, {"kind": "keep", "copy": 9}]}
```

(Play Govern the Unaligned at basic Dominate with minion 41, bleeding
seat 2; burn 2 pool to keep card 9.)

- **The key** — what the option is: `kind` (`pass`, `play`, `use_ability`,
  `take_action`, `declare_block`, `cast_votes`, `transfer`, `hand_strike`,
  `find_card`…), and, all optional: `card` (`id`; `copy` for one
  physical card; `from` a card or minion it is stored on: Hukros), `actor` (the
  minion playing or acting), `minion` (the minion it is otherwise about),
  `target` (`{"kind":"seat","seat":n}` or `{"kind":"card","copy":n}`), `action`,
  `mode` (`index`, `line`, `disciplines` with levels, `card_type` for a
  multi-type card, `apart`: the effects setting it apart from the other modes
  sharing its printed tags, offered or not), `amount`, `favor`, `blood`,
  `zone` (where a card taken or played is: `find_card`'s library, hand or ash
  heap and whose, none for a card only named (Master: Discipline, `name_card`)
  or stored on a card; `take_from`'s, `ash_vampire`'s, its crypt or the ash heap
  and whose (Shroud of Decay: the prey's), none for a vampire only named
  (Gramle); the ash heap or library a card is played from and whose, Spiritual
  Guidance's own ash heap, Vestgeir's another Methuselah's, Mikael Birkholm's
  own library), `value` (a clan, Discipline or circle id), `ability`, `slot`
  (`{seat, slot}`: an uncontrolled vampire by its place in the view's
  `uncontrolled`, its card face down to the others — an option's `target` or
  `card` names it only to who sees it). Two options of a decision never share a
  key (copies alike in hand are one option: the copy a `play` took is its
  `card_moves` into limbo, §9). Each key names what its kind is about, so
  a log reads it without its English (`crates/host/tests/keys.rs` holds the
  list): a `play` its `card` and `mode`, a `version` the `card` a search or a
  storage card puts in play and the `mode` it enters at, a `use_ability` its
  `card` or `minion` and `ability`, a `take_action` its `actor`, `action` and,
  a bleed, the seat bled (`target`: the prey); a choice among minions its
  `minion` (`declare_block`, `cast_votes`, `choose_minion`, `resolve_printed`,
  `burn_blood_from`, …); `transfer`, `transfer_back`, `influence_out`, `merge`,
  and `slot` their `slot` (the Great Beast's Discipline slot its `value`);
  `follow_path` its `minion` and the path's `value`; `meet_as` its `minion` and
  the requirement's `value`; a combatant's choice (`hand_strike`,
  `round_strike`, `use_maneuver`, `use_press`, `use_prevent`,
  `strike_combat_ends`, `committed_strike`, `gain_strength` (with the granting
  action `card` when present and its `strength` bonus in `effects`),
  `cancel_combat`, `end_combat`) and the acting minion's own (`continue_action`,
  `take_damage_after_resolution`, `torpor_after_resolution`) its `actor`;
  `diablerise` the blocker diablerising as `actor`, the acting vampire as
  `minion`; a card chosen (`discard`, `bottom`, `find_card`, `take_from`,
  `resolve_rider`, `burn_in_play`, `burn_for_vote`, …) its `card`; `set_x` and
  `pay_rescue` their `amount`; `allocate_to` and `allocate_to_card` their
  `target` and `amount`; `choose_seat` its `target`; `choose_clan`,
  `choose_circle`, `choose_discipline` their `value`; `cast_edge`,
  `cast_card_vote`, `cast_granted_votes` their `favor`; a contest's its
  `minion` or `card`; `name_card` none as offered, the card named once taken
  (`decided`). The rest (`pass`, `edge_pool`, `withdraw_from_game`, `skip_turn`,
  `burn_pool`, `draw_library`, `draw_crypt`, `pay_block_toll`, `pay_to_cancel`,
  `burn_blood_to_avoid`) read from their `effects` and the decision's `source`
  and `purpose`, which `decided` repeats.
- **`name_card`** — a play naming any library card (Precision, Sibyl's
  Tongue) asks one option, `name_card`, for every name: the `answer` carries
  the card (`card`), any library card of `GET /cards` (a crypt card or none
  refused, `card`); the name is the client's to complete. A record keeps it as
  the `find_card` of the card named (§11).
- **`effects`** — what taking it does: an ability's effects, a play's
  mode's, a cost, what a chosen Methuselah or minion gets. A curated
  vocabulary, not the engine's own effects: each
  `{kind, n?, x?, on?, seat?, copy?, cost?, when?, card?, to?, action?,
  favor?, strike?, range?, role?, clan?, detail?}`.
  - `kind` (open): `pool`, `blood`, `life`, `counters`,
    `transfers`, `damage`, `strike`, `strength`, `stealth`,
    `intercept`, `bleed`, `prevent`, `press`, `maneuver`, `range`,
    `end_combat`, `enter_combat`, `immune`, `burn`, `lock`, `unlock`,
    `move`, `steal`, `draw`, `discard`, `search`, `votes`,
    `referendum` (called), `fails`, `cancel`, `action` (declared:
    `action`; without it, a phase's action: `detail` `master_phase`, the
    master phase action spent as a cost, or `discard_phase`, a discard
    phase action gained), `hunt`, `hand_size`, `cost` (reduced),
    `corruption`, `keep`, `role`, `end_phase` and `block` (a pass's,
    below; §12).
  - `n` signed (+ gained, − lost or spent), per X with `x`; `cost`: paid
    to take the option; `when`: `successful`, `bleed_successful`.
  - `range`: the one a `range` effect sets; a `maneuver`'s, in combat,
    the one it moves to (offered: away from the range standing; told:
    where it moved), none for an optional one (`detail: optional`, a
    maneuver banked for later); `use_maneuver` carries one `maneuver`.
  - `on`: whom, from the option — `target`, `host` (the minion the card
    or ability is on), `actor`, `acting`, `chosen`, `card` (the card
    itself), `uncontrolled`, `prey`; the seat's own when absent; `copy`
    the wire copy when known.
  - `detail`: what sets it apart within its kind, snake_case —
    `this_round`, `guns`, `not_guns`, `non_aggravated`, `strike` (of
    the opposing strike's damage only), `strike_non_aggravated`,
    `strike_all`, `x_plus` (X + `n`), `each_round`, `beyond_first`,
    `beyond_first_non_aggravated`, `to_pool`, `optional` (a maneuver),
    `from_pool`, `per_counter`, `then_bottom`, `master_phase`,
    `conviction` (a burn of the imbued's convictions, `n` of them),
    `all_boons` (a `burn` of every boon in play, any Methuselah's: Blood
    Trade), `opponent_strength`, `after_prevention` (damage, not strike
    damage, inflicted once the preventions are done: Twisting the Knife),
    `target_host` (the target card's vampire), `each_ready_vampire` (each
    of the target Methuselah's)….
  - A vote's: `votes` (`n` cast, `favor`; `detail: prisci_ballot` the
    ballots a priscus or untitled vampire with printed ballots casts with
    them; `on: card` the political action card's own vote); `cast_edge`,
    `cast_granted_votes`, and `burn_for_vote` also carry `votes` with their
    live vote count; in Business Pressure's round, a `cast_card_vote` burns 1
    pool for its votes: `pool` (`cost`, -1) and `votes`.
  - A referendum's terms: what the chosen Methuselah or minion gets
    (`on: chosen`: `pool` gained, burned or — `detail: allocated` —
    given, `steal`, `move` `to: removed` banished or the card put on it,
    `lock`, `role: expelled`), what an allocation does (`pool` burned,
    or gained with the chosen's `pool` lost — populated on
    `Decision.allocation.recipients[].effects`, `ReferendumView.terms.effects`,
    and `ReferendumView.terms.allocated[].effects`);
    `view.referendum.terms.pending`: who is allocated to next (the last gets
    the rest; public, as the terms it follows from).
  - Every `use_ability` option across the card pool emits non-empty curated
    `effects` (including `cost: true` prefixes such as `lock` on `card`/`actor`,
    `burn` Edge, or blood/pool costs, plus target clan/kind filters), and
    `apart` compares rendered sibling effects so multi-ability cards stay
    distinct.
  - A card's chosen vampire (Toreador Grand Ball's second, chosen after
    the play): `role` with its `clan`; a play locking its target says
    so (`lock`, `on: target`). A play's or an ability's effects `on:
    target` carry the `clan` its target must be (Grand Ball's first:
    `toreador`); a card put on its target, `move` `to: in_play`, `on:
    target`, `card` the card played (Priority Contract).
  - A round's strike granted by a card (`round_strike` without a card):
    `strike`.
  - A cost's terms: `cost` (kind) for a card's or a vampire's reduction,
    `blood` (`cost`, `on: chosen`) for a vampire paying 1 of it.
  - A `set_x` option's (the key's `amount`): what the amount does, by
    the terms asking it — `blood` (`x`: the card calls it X; `copy`:
    the vampire it is taken from, or with `on: target` and a positive
    `n` put on; a blood range's, then where it goes: `pool`, or `blood`
    `on: uncontrolled`, its `copy`), `pool` (`on: target` given away;
    `detail: from_blood` the referendum's margin to the pool),
    `counters` (a cost reduced), `draw` (`detail: then_bottom`), `move`
    (`to: library`, `detail: hand_to_bottom`), `discard` (`detail:
    at_random`, from `seat`'s hand); a rider's units: `burn` (`detail:
    hand_at_random`) or `move` (`to: removed`, `detail: ash_at_random`),
    the rest in `pool` (`cost`).
    A `discard` putting the card on the source instead (Fleshforge
    Chamber): `move` (`to: in_play`, `on: card`, `card` the source,
    `detail: on_source`).
- `abilities` — a `use_ability`'s: how many its source has (`ability`
  in the key says which); `apart` — what sets it apart from its
  source's other abilities, offered or not: its effects not all of them
  have (as a mode's `apart`), alike on every option of the ability
  whatever its actor or target, so a client asking which ability names
  each by it; empty for a lone ability or one its effects do not tell
  apart (then its number, `ability` + 1).
- `user` — a `use_ability`'s: who uses it, `{"kind":"minion","copy":n}`
  (the key's `actor` when it has one — the minion declaring the action
  it grants, a vampire using a card it is not on —, else the minion the
  card is on, the ally it is — War Ghoul burning a location —, the
  vampire whose text it is) or `{"kind":"methuselah","seat":n}` (the
  deciding seat, with no minion: a master's, a location's, a vampire's
  text its controller's prey uses; the seat said, so a `user` reads
  alone). An absent `actor` is not the
  Methuselah: `user` says.
- `low_impact` — optional boolean (`true` when set, omitted when false) on
  offered `Decision.options[]`: true when the engine's relevance classifier
  marks the option as cycle/no-effect noise (`Noise(_)` — e.g. out-of-moment
  wakes, unneeded stealth reductions or block denials, or legal no-op
  abilities). Clients may use it to render a subtler rim while keeping the
  option playable.
- `count` — optional integer (`>= 2`, omitted when 1 or inapplicable) on
  offered `Decision.options[]`: how many identical copies in the searched pool
  a deduplicated `find_card` option represents (e.g. duplicate copies in a
  `Reorder` top-N slice or library/ash-heap search). Clients can expand small
  reveals into individual cards or render a copy-count badge.
- A pass doing more than declining the options beside it says what in
  its `effects`: `end_phase` (`detail`: `master`, `minion`,
  `influence`, `discard`) ends the phase; in `action_block`, `block`
  `detail: declines` is the seat's final decline to block (no attempt
  pending), and `block` with `copy`, its own minion's attempt under way,
  lets it stand (it blocks if it meets the stealth as the round ends;
  with `declines`, short of it, the pass is the decline); `block`
  `detail: resigned` resigns a block attempt (a toll unpaid); what it
  burns, locks or damages (`burn`, `lock`, `damage`, `copy`), a vampire
  made Camarilla (`role: camarilla`), transfers lost (`transfers`,
  `detail: none_next_influence`), pool gained. A pass with no effects
  takes none of the options beside it: a search stops, nothing more is
  moved or drawn, the card stays; the decision's `purpose` says which
  choice, `combat_press` presses no further, a polling's passes for now.
- A client may match a user's gesture to options by their keys
  (dragging a card onto a minion: `play` options with that `card` and
  `actor` or `target`) and ask only what still differs.
- `allocation` (`points`, `recipients` with `to`, `cap` and what a point
  does, `min_nonzero`) and `votes` (`favor`, `against`, `ballots_favor`,
  `ballots_against`: votes and prisci ballots castable each way — offered
  whenever any vote or prisci ballot is castable, including a 0-vote priscus
  or an untitled vampire with printed ballots) allow the whole answer at once
  (`allocate`, `vote_all`); the step-by-step options stay offered.

## 8. Settings

Per interactive seat (`human` or `external_agent`), in the spec
(`player.settings`; fields left out take their default) and changed at
any time by `settings`:

- `prompt_mode` (`all` or `smart`, default `all`): `smart` hides options that
  interrupt play out of their moment while keeping legitimate cycling
  opportunities once in their natural window — wakes and reaction unlocks
  (`Deep Ecology`, `Guard Dogs`) outside an action that concerns the seat, a
  wake as a card is played (unless the woken minion can then act there), or
  while blocks are open outside the seat's own block moment, or in the
  blocks-declined window on anything but a bleed at the seat, or in a
  referendum (unless the woken minion can then play a card there), or after
  resolution (unless the woken minion gains a new play or ability there);
  pure bleed reductions (`Telepathic Counter`, `Dummy Corporation`) before
  blocks are declined (hand cards stay offered once at `action_blocks_declined`
  even at 0 bleed for cycling); pure block denials short of the action's
  stealth (side-effect denials such as `Command` and `Siren's Lure` stay
  offered); stealth reductions once blocks are declined, outside the seat's
  block moment while open, or during an attempt already meeting stealth; the
  acting seat's options other than `pass` (and side-effect denials) while an
  attempt under way is short of stealth; combat-untimed aggravation and
  anti-aggravated options before strikes are chosen (hand cards stay offered
  once at `combat_before_resolution` for cycling, in-play anti-aggravated
  abilities only when aggravated damage is incoming); `AnyImpulse` options
  outside their natural moments when nothing else pauses (between minion-phase
  actions on another Methuselah's turn, `phase_impulse` pauses non-active seats
  for active-minion locks and `NoActionUnderway` abilities while the active seat
  still has a ready unlocked minion, `ANK 20210608`); and legal no-op
  abilities — while `declare_block` declines always stay prompted.
  A decision left with `pass` alone — or a zero-effect mandatory phase trigger
  (such as 0-torpor `Dragonbound`, `Nightmares upon Nightmares` with no
  affected minion, or `Recalled to the Founder` with fewer than 3 same-clan
  vampires) — auto-resolves (`auto_passed`, sent privately to this seat only).
- `stops` (default `{}`): map of `Window` → `StopMode` (`stop` or
  `auto_pass`). Per-window overrides take precedence over `prompt_mode`:
  - `stop`: always prompt in that window with every legal option, even
    when `prompt_mode` is `smart`.
  - `auto_pass`: automatically take `pass` whenever `pass` is legal in
    that window (emitting a private `auto_passed` event to this seat
    alone); mandatory windows where `pass` is not legal still prompt.
  - In `SettingsPatch.stops`, setting a window to `null` clears its
    override back to the default `prompt_mode` rule.
- `views` (default `decisions`): `steps` adds the view to every `events`
  message — a client animating each move. The engine's run before a
  decision the host takes (a bot's, an auto pass) is then a message of its
  own, with the table as that decision finds it; a run that crosses a scene
  end (`action_ends`, `combat_ends`, or `referendum_ends`) also cuts there
  with its exact `TableView` whenever further events follow before the next
  decision or `over` (or when no `decision` follows for that viewer), and
  those cuts are preserved verbatim in `join { after: 0 }` replays. Each
  view is the table right after exactly the events of its message. With
  `decisions`, no scene-end cuts are emitted and that run is told in the
  message of the decision, ahead of its `decided`. Larger: compression
  (permessage-deflate) is on at the server.
- `text` (default `false`): English renderings beside the data — `text`
  on options, events, strikes and markers, a decision's `prompt` (a
  minion phase's: what it owes first, its `due`) — for a client that
  does not compose its own. Options and events are told from the
  data sent alone, the names the client was shown, as a client could
  tell them itself.

### Guidance vs. Advantage

The host enforces one fairness boundary across all clients and UIs:

- **Guidance (permitted):** displaying legal options, costs, modifiers,
  active effects, public counts, card text, and personal stop/auto-pass
  preferences derived strictly from the seat's protocol stream.
- **Advantage (prohibited):** computing win probabilities, recommended
  moves, bluff/hand-content inference from timing or pass patterns, or
  exposing hidden-zone information not present in the seat's view.

The server enforces the hidden-information half of this boundary on the
wire (§9): no seat or spectator sees another seat's `auto_passed` events,
hidden-zone picks, secret/guessed numbers, unplayed hand cards in
`ActionView.card`, or silent effectless passes in hidden-hand impulse
windows (no "waiting on seat X" tells).

## 9. Events

`{"kind": …, …}` in order (`text` added with the `text` setting). Each
`events` message tells, in order, what happened since the last message:
a step (`decided`, `auto_passed` or `undone` first, then what the
decision did, up to the next decision), or the engine's run before a
decision, a `views: steps` scene-end cut (`action_ends`, `combat_ends`,
`referendum_ends`), or the game's end is sent (no decision event: the
turn, draws, an action resolving through windows no one could act in). Every
change is told, a decision's own included, in the order it happened: an
action's events between its `action_starts` and its `action_ends` (the
acting minion's `locked` after `action_starts`, `action_blocked` before
the blocker's `locked` — after both lock on a Coterie Tactics joint block
— and before `combat_begins`, an ousting bleed's `pool` and `ousted`
before its end), a minion's `enters_play` before the actions it takes, a
turn's `turn` before the events of that turn. `text` is set on the events
the English log tells (it leaves out what a decision's own text says).

Events are redacted per recipient (each interactive seat receives its own
view; spectators receive `GameState::public_view()` where all private
hands, libraries, crypts, research areas, non-banished uncontrolled
vampires, and face-down stored cards are hidden). A card an event names
is shown (`id`), numbered as the recipient knows it (§3), a card that
came and went between two views numbered fresh; `card_moves` is told as
the recipient may know the card (a back where neither place shows it,
except a card drawn face up into another seat's hand, Agaitas).
Additionally:

- `auto_passed` is sent **only** to the seat that auto-passed, never to
  other seats or spectators.
- Another seat's effectless `pass` in a hidden-hand optional impulse
  window (`card_as_played`, `phase_impulse`, `action_as_announced`,
  `action_after_resolution`, `action_blocks_declined`, `action_blocked`,
  `action_after_combat`, `combat_before_range`, `combat_before_strikes`,
  `combat_before_resolution`, `combat_end_of_round`) is suppressed from
  other seats' and spectators' event streams so passing never reveals
  that a seat held a legal reaction or cancel. Note that global
  `DecisionNo` values (`view.decision` / `decision.decision`) remain
  indexed to the engine's full decision log for deterministic records, so
  suppressed passes can advance the counter between visible events.
- Another seat's hidden-zone `decided` picks (`find_card` in
  `library_search` and hidden `resolution_choice` interrupts, `bottom`,
  `draw_stored`, non-ash-heap `take_from`, hidden `discard` in
  `hide_one_card` / face-down host storage, and `ash_vampire` in
  crypt-pick/crypt-search) omit both `card.id` and `card.copy`; secret
  and guessed numbers (`secret_number`, `guess_number`) omit `amount`,
  `index`, and `effects`.
- `action.card` (along with `action.mode`, `action.x`, and `action.target`)
  shows `Charming Lobby` until its named hand card is actually played, and
  drops `copy` once an action's card has returned to hand.
- `looked` is sent only to the looking seat, never to spectators.
- `effect`: a lasting effect whose card is in the ash heap (a marker on
  its minion, §6), no copy of its own.

| `kind` | Fields |
|---|---|
| `decided` | `decision`, `seat`, `window`, `source`?, `purpose`? (as the decision tells them to its seat: the card whose terms or effect it chose, what an effect asked for), `choice` (an option, as the recipient may know it) |
| `auto_passed` | `decision`, `seat`, `window` |
| `undone` | `seat`, `to`: drop what was shown since decision `to` |
| `turn` | `turn`, `active`: its unlock phase begun (increments `seats[active].turns_taken`) |
| `turn_order` | `reversed`: the turn order reversed or restored (Reversal of Fortunes), the view's `turns_reversed` |
| `phase` | `phase`: a phase begun (never `unlock`, its `turn`'s; never `over`, the `over` message's) |
| `transfers` | `left`: the active seat's transfers left, as its influence phase begins and at each change |
| `draw` | `seat`, `n`, `crypt`, `cause`? |
| `revealed` | `seat`, `card` (its `id`, `crypt`; no number): a card of a crypt or library an effect revealed to all (a top card, a search's find) |
| `hand` | `seat`, `open`, `cards`: `seat`'s hand as this seat sees it now, told as it turns face up (`open`) or face down for it (an open hand: Aura Reading, Revelations; a look), after the moves of its step: each card's face with its copy number, or its back; while open, a card moving into it is told with its face |
| `looked` | `seat`, `cards` (their `id`s; no number), `zone`?: `seat`'s hand as it stood when an effect let this seat look at it (SchreckNET, Vaticination), or only the replacements it drew during a referendum (Slag), told to the looking seat only; `zone: library`, the top of `seat`'s library, top first: its own (Anna "Dictatrix11" Suljic) or the active Methuselah's (Weirding Stone); `zone: crypt`, the top of `seat`'s crypt (Sabbat Inquisitor) |
| `resolved` | `seat`, `card`, `effects`? (the options' vocabulary, §7, `on` as it applies): a card played resolved — what its mode does (none when it takes no effect: its payer burned paying), the changes it makes told by the events after it, so its `pool`, `blood` and `life` effects at once are not among `effects` (their events follow, the card their `cause`; one that comes later, its `when` set, stays); an action card's end is its `action_ends` |
| `canceled` | `seat`, `card`: a card played canceled (still played: to the ash heap) |
| `pool` | `seat`, `delta`, `pool`, `cause`? |
| `blood` | `minion`, `delta`, `blood` (an ally's life), `cause`? |
| `enters_play` | `card`, `seat` (its controller), `on`?, `minion`? (its kind, for a minion), `effect`?, `owner`? (a minion's owner when not its controller: a vampire banished to its last controller's region, Banishment, and influenced back), `mode`? (entered-play `Mode` of a multi-mode ally or in-play card) |
| `moves` | `card`, `on`?, `effect`? |
| `card_moves` | `card` (as the recipient may know it: a back, `{}`, where neither place shows it), `from`, `to` (`{seat, zone, on?}`: `zone` a §6 place, `stored` on a card or a minion (Hukros), `training`; `on` the card or minion it is stored on, the minion it is on, a banished vampire's slot its cards are with, the minion a merged vampire's card is now): every card's move between places, in play included (drawn, discarded, played into limbo, entering or leaving play, a card on a minion moved to another, a card or minion changing hands (the cards stored on a card with it, their faces to its new controller: Storage Annex), a merge: the base card onto its minion, in no view's list; a vampire moved within its uncontrolled region, a reshuffle's); `seat` the place's holder as it moved (a zone's seat, a card's controller, a minion's, the minion's for a card on it); `slot`, in an uncontrolled region: `from`'s which of its cards left (a face-down one's too), `to`'s where it goes, each from the first, the moves told before applied; `face_down`? (into an uncontrolled region face down, a new vampire there with nothing kept: from play, The Capuchin, Anarch Convert burned; or a banished vampire back face down within it, Kaymakli Nightmares) |
| `leaves_play` | `card`, `to`? (the zone it went to), `minion`? (its kind), `contested`? (into a contest: a vampire, a unique card, or the cards on a contested minion with it, each told `enters_play` again as the contest resolves in its favor; with no `to` and not contested, out of play with its minion: Descent into Darkness, its `out_of_play` marker, `enters_play` again on return), `effect`?, `seat`? (an effect on no minion, Deploy the Hand's target counter: the seat whose `in_play` it leaves) |
| `torpor` | `minion`, `enters` |
| `incapacitated` | `minion`, `enters`: an imbued into the incapacitated region (true) or out of it |
| `locked` | `copy`, `locked`: a minion or a card in play locked or unlocked, or one in a contest (its unlock phase) |
| `counters` | `copy`? (a card in play or in training), `slot`? (`{seat, slot}`: an uncontrolled vampire, its place in the region as the events have kept it when told; another seat's a back), `delta`, `counters`, `cause`? (as `pool`'s) |
| `vandal_counters` | `copy` (a location in play), `delta`, `vandal`, `cause`?: its vandal counters (Dominique), apart from its own `counters` |
| `controller` | `copy`, `seat`: a minion or a card in play now controlled by `seat` (a minion taken, The Coven's predator) |
| `capacity` | `minion`, `capacity`?: a minion's capacity now |
| `title` | `minion`, `title`? (absent: none): a vampire's title now |
| `markers` | `minion`, `markers` (§6's): a minion's markers now, told when they changed since the last view, or as it returns to play (a Red List mark, a counter of a kind; a lasting effect, its card told entering play too) |
| `traits` | `minion`, `traits` (§6's): a minion's traits now, told when they changed since the last view, or as it returns to play (Black Hand gained, made Red List or infernal) |
| `disciplines` | `minion`, `disciplines` (§6's): a minion's live effective Disciplines and virtues now, told when they changed since the last view, or as it returns to play |
| `minion_stats` | `minion`, `strength`?, `bleed`?: a minion's overridden live base strength and/or bleed now (absent when matching printed), told when they changed since the last view, or as it enters/returns to play |
| `victory_points` | `seat`, `vp_halves`: a Methuselah's victory points now, told when they changed since the last view (an oust's predator, as the table stood before the Methuselahs ousted at once; the last standing; a survivor at the time limit) |
| `ousted` | `seat` |
| `withdrawal_announced` | `seat`: a withdrawal announced (§1) |
| `withdrawal_broken` | `seat`: the withdrawal broken (pool or a vampire's blood lost or spent, a minion in combat) |
| `withdrew` | `seat`: out of the game by the withdrawal (in place of `ousted`: the seat's `ousted` and `withdrew` true; no `victory_points` for the predator) |
| `edge` | `seat`? (who holds the Edge now; absent: burned) |
| `block_fails` | `minion` (its block attempt ended without a block; the action goes on, or ends) |
| `action_blocked` | `seat`, `acting`, `action`, `blocker`, `joint_blocker`?: the action was successfully blocked, told before the blocker locks (on a Coterie Tactics joint block both vampires lock before the blocker is chosen) and before `combat_begins` (`joint_blocker`: the second vampire of a joint block) |
| `action_starts` | `seat`, `acting` (the minion's card, numbered by its name, as `enters_play` tells one: it may have come into play in the same run), `minion` (its kind), `action`: an action announced, by a decision or by the engine itself (a forced action: a hunt, Elen Kamjian's bleed); its `action_ends` follows, however short the action, before the next is announced |
| `acting_changes` | `seat`, `acting`, `minion` (as `action_starts` tells them): another minion of the action's Methuselah now acting in it (Mask of a Thousand Faces); the action goes on as theirs, its `action_ends` naming them |
| `action_state` | `action` (§6's): the action under way as it stands, told when it changed since the last view, or again after a `action_ends` (its step, stealth and intercept, the bleed, the seats that declined) |
| `action_ends` | `seat`, `acting`, `action`, `outcome` (`succeeds`, `blocked`, `fails`, `fizzles`, `ousted`, `ends`), `blocker`? |
| `referendum_state` | `referendum` (§6's): the referendum under way as it stands, told when it changed since the last view, or again after a `referendum_ends` (its step, terms and votes) |
| `referendum_ends` | `outcome` (`passes`, `fails`, `canceled`), `votes_for`, `votes_against`, `action`? (the political action), `hunted`? (a blood hunt's diablerist) |
| `combat_begins` | `minions` |
| `combat_state` | `combat` (§6's): the combat under way as it stands, told when it changed since the last view, or again after a `combat_ends` (its round, range, each side's strike, maneuvers and presses) |
| `strike_declared` | `minion`, `strike`? (none: no strike) |
| `strikes` | `round`, `pair`, `range`, `sides` (`minion`, `strike`?, `damage`: before prevention, its retainers' and environmental damage included; `strike_damage`: the strike's share) |
| `combat_ends` | — |
| `active_effects` | `effects` (`ActiveEffectView[]`, §6's): public active table, seat, minion, action, and combat effects and restrictions, told when `active_effects` changed since the last view |

`action`: `{kind, card?, source?, target?, directed_seats}` — the action's
kind, its card, what grants it (a card in play, another vampire), what it is
aimed at as it stands when told (`{"kind":"seat"}`: a Methuselah, a bleed's
the one bled; `{"kind":"card"}`: the minion or card in play it targets; an
uncontrolled vampire not named), and `directed_seats` (all Methuselahs the
action is directed at when told, in seating order; `[]` for undirected
actions).

`cause`: `{kind, card?, rule?}` — what made a `pool`, `blood` or
`counters` change
(always sent; absent only from a host before 2.5.0). `kind`: `cost`
(paid for it) or `effect` (done by it). `card`: a card played or in
play, or a minion (its own action — a bleed, a hunt — its ability, its
rider, its strike's damage after combat, its own cost: a maneuver, an
infernal unlocking; its blood or life as it comes into play, when
nothing else put it there); an action's own effects name its card, or its
acting minion. `rule`, with no card: `strikes` (combat blood: damage, a
strike stealing it; the `strikes` event before it), `transfer` (the
influence phase: 1 pool to or from an uncontrolled vampire, or for a
crypt card drawn), `oust` (the
predator's 6 pool, the ousted Methuselah's pool gone), `edge` (the Edge
burned for pool), `contest` (a contested card or title paid for),
`diablerie`, `capacity` (blood above capacity draining, an uncontrolled
vampire's counters beyond it as it comes into play), `vote` (pool
burned for votes: Business Pressure's round), `disease` (a disease
counter's blood as its vampire unlocks), `withdrawal` (a withdrawing
Methuselah's pool gone with them). Pool burned by several cards at
once (their ousts simultaneous) names the first of them.

Events tell what happened; the view says what is. A client keeping the
table from events alone has the next view: the last view, each event
applied in order, is the next decision's (`over`'s too) — the host's
tests hold every view to it. What it applies:

- each card's place by its `card_moves` (a reducer reads those; `draw`,
  `enters_play`, `leaves_play`, `moves` and `resolved` tell the same moves
  for a log, in words): a card told into a place goes last (into an
  uncontrolled region, at its `slot`: the region's order is the events',
  which `counters` name places by); it keeps its state from place to place
  (a slot its counters, a card in play its own, a minion its own), a hidden
  place (a library, a crypt, another seat's hand but while a `hand` event
  told it `open`) shows it as a back, its face told or not; an uncontrolled
  vampire comes into play with its counters as blood (its `owner` its
  `enters_play`'s, else its region's seat when not its controller's:
  Parmenides to the predator), a minion or card leaving play into the
  uncontrolled region is banished there (face up), but one told `face_down`
  into it, a new vampire there with nothing kept (The Capuchin; a banished
  vampire drawn back out face down, Kaymakli Nightmares), a minion taken
  keeps its `owner`, a card onto a minion is in its `cards`; a merge makes
  the minion the base vampire's under the advanced card (the advanced card's
  counters burned), its `numbered` the move's;
- a minion or card coming into play (or back from a contest, or into one at
  once) has what it brought (a vampire its counters, a minion back its own
  blood, else nothing; unlocked; a card its place's holder as controller, a
  card back its counters), then each difference told after its move:
  `blood`, `locked`, `counters`, `controller`, and a minion's `capacity`,
  `title`, `sect`, `markers`, `traits`, `disciplines`, and `minion_stats` as
  the view finds them (its name is its card's, none for a nameless `token`:
  Absimiliard's Army; its kind and `mode` its `enters_play`'s, or the
  `leaves_play`'s of one into a contest at once, its `numbered` its move's or
  its `enters_play`'s);
- a contest: `leaves_play` `contested` puts a minion out of play there (no
  title, sect, capacity, traits, disciplines, mode, strength nor bleed while
  it lasts) or a card in its own contest (`contested`; the cards on a
  contested minion are out of play with it, unmarked: one in its own contest
  told so as its minion goes, its own contest over; `mode` is omitted while
  contested, including on a contested minion), told after its move when it
  comes into the contest at once (a second copy influenced out, a unique card
  played, a card back with its minion into a contest of its own);
  `enters_play` ends it;
- the rest by the event of its field: `pool`, `blood`, `torpor` (ready or in
  torpor), `incapacitated` (ready or incapacitated), `locked` (a card or
  minion in a contest too), `counters` (a card's, in training too; a slot by
  its place), `vandal_counters` (a location's `vandal`), `controller` (a card
  in a contest on a minion taken too), `capacity`, `title`, `sect`, `markers`,
  `traits`, `disciplines`, `minion_stats`, `hand` (a hand turned face up or
  down for the viewer), `victory_points`, `edge`, `turn` (its unlock phase),
  `turn_order`, `active_effects` and `phase`, `transfers` (none once a phase
  begins), a decision's number after `decided` and `auto_passed` (which may
  trail `view.decision` by suppressed hidden-hand silent passes of other
  seats), and the action, combat and referendum under way: `*_state` to set it,
  `action_ends`, `combat_ends`, `referendum_ends` to end it; `over`'s view
  the phase `over`;
- what follows from other events: prey and predator from the seats
  `ousted` or `withdrew` (each seat's next still in the game, a gone
  one's too), every card of a seat `ousted` or `withdrew` gone from its
  places (its own and those it controlled on others' minions), a card
  moved into such a seat's place since gone too (burned to its ousted
  owner's ash heap); a `withdrew` seat's `ousted`, `withdrew` true and
  `withdrawing` false.

Where a card sits within its place is the next view's to show (a minion
out of torpor, a card come into play); so are the cards a search shows
its seat in its library (the decision's, §6). A card is numbered as the
next view numbers it (one that went out of sight and back between two
views keeps its number, §3). The `*_state` events, `sect`, `markers`,
`traits`, `disciplines`, `minion_stats`, `victory_points`, training
counters and a minion's state as it comes into play are told as a view finds
them (after the events of that moved them; none against the view an `undone`
drops): their values are computed (a stealth, an intercept, the votes), not
moved by one change. A client animating from events resyncs on the next
view. The host's tests also hold their order: an action told announced
before a view shows it and before its acting minion's `locked`,
`action_blocked` before the blocker's `locked` (after the pair locks on a
Coterie Tactics joint block) and before `combat_begins`, and ended before
the next is announced; a combat begun, its strikes, then ended; every card
`resolved` or `canceled` told played (`card_moves` into limbo, the copy the
play took).

## 10. Transports

**Server** (`https://engine.krcg.org/v3`, pinned major, recommended; unprefixed
`https://engine.krcg.org` always aliases the latest major — every route below is
mounted at both `/v3/...` and `/...`):

| | |
|---|---|
| `GET /health` | liveness probe (`200 OK` while accepting traffic; `503` while draining) |
| `GET /docs` | the API reference: this document, the routes and the types (its test requests are reads only) |
| `GET /openapi.json`, `/schema.json`, `/protocol.ts` | the API reference's document, and the types as JSON Schema and TypeScript |
| `GET /version` | protocol, engine commit, bot profiles offered (`network` plus built-ins), the neural policy weights' SHA-256 (`weights`, null without one), limits (`seats: [2, 5]`, `humans: [1, 5]`, time limit, idle timeout, games per hour) |
| `GET /catalog` | the decklists the engine ships, `[name, list]`; `?seats=2`: VEKN's suggested 2-player decklists (the variant's, §1) |
| `GET /catalog/decks` | what each of `GET /catalog`'s decks is, in its order (`CatalogDeck`): its `name`, `title` (the deck's own name: `name` without its ` (set)`, `Hecata`, or a tournament winner's ` (event, date)`), `kind` (`precon`: the V5 precons, the anniversary and Sabbat V5 decks; `starter`: a New Blood mini-starter, a half deck; `twda`: a tournament-winning deck), `list`, and a `twda` deck's `twda` id, `event` and `date` (`YYYY-MM-DD`) |
| `GET /catalog/taught` | the decks the bot plays worst: the training line's measure of the served weights on the catalog's tournament-winning decks (`TaughtDecks`): `weights` (`GET /version`'s), `engine`, `measured` (a day), `measure` (how, one line), `decks` the lowest VP share first, each its catalog `name`, its `title` (the deck's own name: `name` without ` (event, date)`), `list`, `twda` id, `event`, `date`, `games`, `wins`, `vp` (a game), `vp_share` (0.25 even at four seats). 404 while the served weights have no measure |
| `GET /cards` | the cards the engine plays, `[id, name]`: KRCG id, and the name a decklist may give for it (a vampire whose name several carry with KRCG's suffix: `Theo Bell (G2)`, `Theo Bell (G6)`; `(ADV)` an advanced vampire) |
| `POST /decks/check?seats=` | body: a decklist (`DeckList`, as a seat's `deck`); `{"playable": true}`, or the `SpecError` (400) a game of `seats` (2 to 5, default 4; 2: the two-player variant, §1) would refuse it with, its `seat` 0: `unsupported` naming each card outside the pool, `deck_size`, `two_player_deck` |
| `POST /feedback/replies` | body: `FeedbackRepliesRequest` (`{"receipts": ["…"]}`, at most 64 per-report `receipt` tokens from `noted`, sent in the body so tokens stay out of access logs); returns `FeedbackRepliesResponse` (`{"replies": [{receipt, reply, replied_at, decision}]}`), silently omitting unknown or unreplied receipts |
| `POST /games` | body: a `GameSpec` (2 to 5 seats, 1 to 5 interactive seats, optional `spectator_delay` in seconds, optional `bot_pool`: `mix` default or `meta`); returns `CreatedGame` (`{game, seats: [{seat, claim}], spectator_token, dealt}`), or a `SpecError` (400). The deal's seed is the server's, 128 random bits from OS CSPRNG formatted as 32 lowercase hex digits: a spec's `seed` is kept only with the admin token (a playtest's fixed deal), 1–32 hex digits, else `SpecError` `seed`. A bot seat sent with no `deck` is dealt one, by the seed: under `mix` (default), a precon or a recent tournament winner the served weights take a VP share of at least 0.15 with (`GET /catalog/taught`), drawn uniformly; under `meta`, only recent tournament winners with a VP share of at least 0.15, weighted sublinearly (`sqrt(wins)`) toward widespread 18-month TWDA archetypes (falling back to precons when no measure is loaded); at two seats one of VEKN's two-player lists (`GET /catalog?seats=2`), so that no two seats share a vampire (by name: advanced and base, every group, one) but Anarch Convert and one other at 1–2 copies in each crypt holding it, else the draw sharing least; `dealt` names each seat's dealt deck as `GET /catalog` does (`null`: a deck sent, played as sent) |
| `POST /games/{game}/claim` | body: `{"claim": "…"}`; exchanges one interactive seat's one-time claim code for `{"game", "seat", "token"}` (200), or 404 (no such game), 401 (bad claim), 409 (already claimed) |
| `GET /games/{game}/ws` | WebSocket: one JSON command or message per text frame; the first command is `join` with either a claimed seat `token` or `spectator_token`. Reconnecting with a seat token lazily resumes a game evicted on `idle_timeout` or `server_restart` (§2). 404 to any request once the game is permanently gone, so a client whose socket will not reopen can `fetch` it to tell |
| `GET /games/{game}/record` | the game's record (§11), `Authorization: Bearer <token>` (any claimed seat token or `spectator_token`), once the game is permanently over (409 while live or resumable on `idle_timeout`/`server_restart`: the record replayed would show the hidden cards) |
| `GET /admin/games?since=&engine=&limit=` | the games recorded, oldest first: `id`, `engine`, `client`, `started`, `ended` (absent: going on the server now), `result`, `entries` (the operator's: `Authorization: Bearer <admin token>`) |
| `GET /admin/games/{game}/record` | any game's record, as far as it went (the operator's) |
| `GET /admin/feedback?since=&limit=` | the players' feedback, oldest first: `id` (`{game}:{n}`), `game`, `engine`, `at` (Unix ms), `decision`, `text`, `has_receipt`, and optional `reply` / `replied_at` (Unix ms) (the operator's) |
| `POST /admin/feedback/{id}/reply` | body: `{"reply": "…"}` (1 to 4,000 characters, trimmed); persists an operator reply for feedback `{id}` outside `game_entries` (never exposed in `GameRecord`), returning `{id, game, decision, reply, replied_at, has_receipt}` (404 if not a feedback entry; the operator's) |
| `POST /admin/drain` | begin graceful slot draining (refuse new games and exit once live games finish; the operator's) |

**Bot weights**: `engine.krcg.org` also serves the exported `.zvp` policy
weights statically at host root (unprefixed, not under `/v3/`):
`GET https://engine.krcg.org/weights/latest.zvp` (current served weights) and
`GET https://engine.krcg.org/weights/<sha256>.zvp` (any archived weights
matching `GET /version`'s `weights` hash or a game record's `bots[*].weights`,
immutable).

No account: the token is the seat, never in a URL. Any page may play
(`engine.krcg.org` allows every origin, the WebSocket's too): the
token is the gate, no cookie or credential rides a request.

## 11. Records

Every game served is recorded (`GameRecord`), and served to its seats
and spectators once the game is over (§10): the spec with its seed
(128-bit lowercase hex string from 3.0.0; historical 53-bit and 32-bit
integer seeds from 2.x/1.x still deserialize and replay identically;
interactive seat names replaced with `human` or `external_agent`; its
decks by KRCG ids, a card the request named by its id from 2.12.0), the
bot profiles (weights' hash, temperature, seed, also at most `SEED_MAX`,
a network's nudges by name), each decision answered — seat, time, option
index, its key with the engine's copy numbers (a `name_card` answer as
the `find_card` of its card), by whom (`human`, `bot`, `order`, `auto`,
`external_agent`), the options shown when settings hid some, from 2.4.0
its window and the digest of the position it was taken on — from 2.42.0
per-turn Unlock-boundary `checkpoint` entries (`turn`, `decision`,
`state`: base64+gzip JSON snapshot of the engine at the turn boundary,
skipped by live server restarts and used by offline replay to resync at
Turn `T+1` after a mid-turn rules divergence), undos (recorded before
the decisions the game takes on from them, decision numbers then
repeating from `to`: a reader drops what they take back), settings
changes, refused commands, the players' feedback (at its decision), the
result (with the turn the game ended on, `turns`; for a game a restart
ended, the turn its record reads to) and any engine failure. A game
going when its server restarts is resumed from its record, its entries
kept (the record names the engine it started on); one the restart cannot
resume is ended at the restart, `server_restart`: its victory points
where its record reads to on the restarted server's engine, `failure`
saying why when it does not read to its end (rules fixes change the
engine, §14). A decision's `digest` is 16 hex digits of FNV-1a 64 over
the position as KRCG ids, the same on every engine while the position
is: for each seat in table order its pool, hand, library ash heap and
crypt ash heap (sorted), library and crypt (bottom first), uncontrolled
region (sorted, with counters; a banished created vampire by its library
card), cards in play on no minion (sorted), and its minions in play
(sorted, each with its blood, lock, torpor and the cards on it, sorted;
contested and out-of-play ones included). An opaque hash: the record
holds no hidden card in plain while the game runs. Its definition is
frozen: changed, it would stop every record written since 2.4.0, so a
new one is read by the record's `protocol`. A record read on a later
engine stops at the first decision whose position differs (a rules change
that moved hidden state with no decision, as a shuffle: the game read is
no longer the game played, though its choices are still offered), or
that was taken in a window other than the one asked (a window newly
asked). A replay reads past the Passes recorded in a window the engine
no longer asks when the decision after them is the one asked, in its
window and position; a resumed game ends there instead, `server_restart`,
as its decision numbers would no longer be the session's. The digest is
strict: a fixed cost or gain stops the records it touches too. A record
replays by index on its engine commit, and reads by key on a later
engine (a key written before its kind's fields grew matches the option
whose fields it has, alike: a bleed's before it named its seat; a record
from before every block attempt was offered reads past the block windows
its engine skipped; one from before rules-qa 82.1 (protocol before
1.9.0), whose engine reopened the block window at the acting Methuselah
after an attempt failed short of the stealth, reads past the passes it
recorded there, and after a play there (read as the engine asks it) the
round of passes that closed it; the engines from 22cf131 to it, never
deployed, left no record read; one from before LSJ 20080106, whose
engine ordered Anarch Revolt's burn among the unlock-phase riders, reads
past the rider orders the engine no longer offers by their key, a last
one too as the game ends before it (and likewise trailing post-game `Pass`
decisions recorded before ANK 20220210 cut off after-resolution on the
final oust); one from before 2.12.0 passes unread the burn option of a
master card requiring a ready Seraph (Watchtower: Four Ride Forth), never
offered then; one from before spec §2.1.1 (protocol before 2.15.0), whose
engine polled the combatants' Methuselahs alone, passes unread a combat's
ordered window asked of a Methuselah outside the combat; one from before
spec §3.7.6's correction (2026-11-13), whose engine gave an undirected
action's impulse clockwise from the acting Methuselah, the predator last,
reads the decision of the seat asked now when the passes before it are
those of seats that order asked first and the prey, then the predator,
order asks after it, those passes read at their seats' turns (a play
among them, the record stops); and any record reads past a Pass recorded
by a seat this engine elides there, as sure as the digest of the decision
after it: a second Wall of Filth before spec §1.1.3, refused, left the
seat a lone Pass; from 2.42.0 the engine uses keyed `ChaCha8` sub-streams
(`library[seat]`, `crypt[seat]`, `effect`) with Lemire exact bounded
sampling while pre-2.42.0 records continue to replay under legacy
single-stream `SplitMix64`; generic `Pass`-imputation (`imputed: true`)
speculatively passes up to 8 newly added optional windows when doing so
lands on the exact next recorded `(seat, window, choice, digest)` without
advancing the record entry; and offline replay resyncs past a mid-turn
divergence to the next valid Turn `T+1` `checkpoint`). Kept two years, to
test the engine; anonymous.

## 12. Open sets

Snake_case ids from sets the protocol does not close:

- Clans: KRCG clan names (`banu_haqim`, `ministry`, `toreador`…);
  Disciplines: KRCG abbreviations (`dom`, `aus`…); circles likewise; card
  types (`action_modifier`, `reaction`, `combat`…).
- Titles: `primogen`, `prince`, `baron`, `justicar`, `inner_circle`,
  `archbishop`, `bishop`, `cardinal`, `priscus`, `regent`, `magaji`,
  `independent`, `laibon` or `camarilla` (a unique title, its name in
  `of`: Karsh's `Imperator`), `votes` (a title by its votes only).

Closed sets (`Window`, `OptionKind`, `EffectKind`, `Role`, `MarkerKind`,
`Sect`, `Trait`, `Zone`…) are listed in the schema; a client should read a
value a later host adds as unknown.

## 13. In and out of scope

The host does the rules, the bots, what each seat may see, undo, the
settings above, records, and an optional English rendering. The client
does the display and its wording, gestures and their matching to
options, pacing and animation, decklists and accounts (if any). Out of
the protocol: the engine's internal state, card images, layout.

## 14. Versioning

`protocol` is **beta** (`3.x`, exited alpha after `3.13.0`) under strict semver:
a new field or a new id in a set is a minor version (readers ignore what they do
not know), and so is a route's new refusal by a status its clients already
handle, or a request field the server now decides itself (`POST /games`'s seed);
a removed or renamed field or a changed meaning is a major version (2.0.0: the
seeds' range widened past 32 bits; 3.0.0: multi-human claim handshake, 128-bit
hex seeds, 2–5 seats, spectators, redaction audit, per-window stops, and removal
of deprecated `TaughtDeck.recent` and `SpecError.seed.max`; `4.0.0+` for any
future breaking wire change). Clients pin their major protocol version in the
URL path prefix (`/v3/...`, `/v4/...` across HTTP, WebSocket, `/docs`,
`/schema.json`, and `/protocol.ts`), while unprefixed routes (`/...`) always
alias the latest major version; older majors can stay served behind nginx as
separate frozen binaries during deprecation windows without in-process wire
shims. An option kind a client cannot answer is the exception to ignoring: its
decision waits on that client (2.33.0's `name_card` needs `card`), so the host
serves one only once its known clients answer it. The api crate's own readers,
1.3.0 on, read past a record entry type they do not know, and read an end
reason, an error or a value of a §12 closed set (a decision's `by` among them)
they do not know as `unknown` (never sent); any other new value still fails the
read, and a reader built before 1.3.0 needs records no newer than its engine.
`engine` is the commit: rules fixes ship without a protocol change.
`CHANGELOG.md` lists every version; `scripts/schema_compat.py --check` enforces
a major bump for every removed or renamed schema path.
