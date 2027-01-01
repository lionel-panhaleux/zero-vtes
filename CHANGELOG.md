# Protocol changelog

Every `PROTOCOL_VERSION` of [`docs/protocol.md`](docs/protocol.md), semver
as its §14 says what a minor and a major are. `GET /version` says which the
server runs.
`python3 scripts/schema_compat.py` lists what a schema change adds or
removes; `3.x` moved from alpha to beta after `3.13.0`, and `--check` enforces
a major bump for any removed or renamed schema path (`docs/protocol.md` §14).

## 3.23.0

Additive solo undo after natural game-over (no field or id removed):

- Add optional `undo` (`#[serde(default, skip_serializing_if = "Not::not")]`,
  `boolean`) and `decision` (`Option<DecisionNo>`) to `Message::Over`
  (`Out[over]`), allowing a solo interactive seat to send `Command::Undo` after
  `humans_ousted`, `last_standing`, or `time_limit` while the table remains
  live in memory (reusing the existing solo snapshot and `Entry::Undo` replay
  path; multi-human games and spectators unchanged).

## 3.22.0

Additive directed-seat lists on actions (no field or id removed):

- Add `directed_seats` (`#[serde(default)]`, `Seat[]`) to both `ActionView` and
  `ActionRef`, listing all Methuselahs an action is directed at in seating
  order (`[]` for undirected actions), snapshotted at event time on action
  events and updated via `action_state` whenever an action is redirected.

## 3.21.0

Additive structured unavailable-play diagnostics on `Decision` (no field or id
removed):

- Add `UnplayableCondition` enum and optional `condition` / `n` fields on
  `UnplayableCard` refining `UnplayableReason` with specific public referendum
  term, play term, minion/table requirement, limit, and target-availability
  reasons.
- Add optional `Decision.unplayable_by_actor` (`UnplayableActorCard[]`)
  explaining why a hand card offered for another minion cannot be played by a
  specific staged candidate minion.
- Add optional `Decision.unplayable_in_play` (`UnplayableInPlay[]`) explaining
  why an own in-play card or minion with an active ability timed in the current
  window cannot currently use it.

## 3.20.0

Additive per-seat turn counter on `TableView` (no field or id removed):

- Add `turns_taken` (`#[serde(default)]`, `u32`) to `SeatView` reporting how
  many turns each seat has started so far (preserved after oust; incremented on
  each `turn` event for `seats[active]`).

## 3.19.0

Additive anonymous per-report operator replies to player feedback (no field or
id removed):

- Add optional `receipt` (128-bit lowercase hex per-report token, omitted by
  offline hosts) to `Message::Noted` (`Out[noted].receipt`), stored as a
  SHA-256 hash outside `game_entries` so game records never expose receipts or
  operator replies.
- Add `POST /feedback/replies` (`FeedbackRepliesRequest` /
  `FeedbackRepliesResponse` / `FeedbackReply`) for anonymous batch reply lookup
  by per-report receipt tokens in the JSON request body (capped at 64 receipts,
  unknown/unreplied omitted).
- Extend operator `GET /admin/feedback` rows with `id` (`{game}:{n}`),
  `has_receipt`, and optional `reply` / `replied_at`, and add
  `POST /admin/feedback/{id}/reply`.

## 3.18.0

Additive public clarity diagnostics on decisions, views, and events (no field
or id removed):

- Add optional `Decision.unplayable` (`UnplayableCard[]` with
  `UnplayableReason`, optional `ExpectedWindow`, public bar `source`, and
  `detail`) reporting strictly public/viewer-known reasons why hand cards are
  not offered in the current decision, including `hidden_by_smart_pass`.
- Add optional source-attributed `StatPart[]` breakdowns
  (`ActionView.bleed_breakdown`, `ActionView.stealth_breakdown`,
  `ActionView.intercept_breakdown`, and `Strike.breakdown`) summing to the
  live stat values without leaking hidden hand cards.
- Add optional `TableView.active_effects` (`ActiveEffectView[]`) and
  `EventKind::ActiveEffects` (`"active_effects"`: `effects`) synchronizing
  public lasting effects, timed modifiers, and turn/action/combat restrictions.

## 3.17.0

Additive in-flight play context on `card_as_played` decisions (no field or id
removed):

- Populate `Decision.source` (and matching `EventKind::Decided.source`) with
  the top in-flight card's `CardRef` on `Window::CardAsPlayed`.
- Add optional `Decision.play` (`PlayView`) exposing the in-flight play's
  `seat`, optional `actor`, `mode` (Disciplines, level, card type), `target`,
  uncontrolled `slot` (`SlotRef`, preserving face-down secrecy), and announced
  play terms (`x`, `detail`, `minions`, `points`, `slots`, `cards`,
  `term_seat`, `discipline`, `clan`) (`docs/protocol.md` §5), rendered by
  `crates/text` and `zvtes-web`.

## 3.16.0

Additive live minion stats and entered-play mode fields (no field or id
removed):

- Add optional `strength`, `bleed` (live base stats when differing from
  printed), and `mode` (`Mode`, recruited version of multi-mode allies) to
  `MinionView`, plus optional `mode` to `InPlayView` and `EventKind::EntersPlay`
  for multi-mode cards/retainers entering play.
- Add `EventKind::MinionStats` (`"minion_stats"`: `minion`, optional
  `strength`, optional `bleed`) to synchronize overridden live base stats in
  event-reduced clients (`docs/protocol.md` §9).
- Suppress spurious post-resolution `strike_declared` (`no strike`) events
  after `resolve_strikes` clears resolved strikes while keeping
  `chosen == true`.

## 3.15.0

Additive optional `cause` on `EventKind::Draw` (no field or id removed):

- Add optional `cause` (`Cause`) to `EventKind::Draw` in
  `crates/api/src/event.rs` so card-caused draws (e.g. `Deadly Secrets` `[OBF]`)
  carry their source card in events, `crates/text` rendering, and the web log,
  while routine card replacements omit `cause`.

## 3.14.0

Additive `EventKind` variant and chronological action-lifecycle event
ordering (no field or id removed):

- Emit `action_starts` before the acting minion's `locked` (and other
  announcement-time mutations in `declare_action`), matching
  `docs/protocol.md` §9 and the VTES rulebook.
- Add `EventKind::ActionBlocked` (`"action_blocked"`: `seat`, `acting`,
  `action`, `blocker`, optional `joint_blocker`) in
  `crates/api/src/event.rs`, emitted when a block succeeds before the
  blocker locks and `combat_begins` (with English `text` rendered in
  `crates/text`).
- Suppress spurious `block_fails` for the attempting vampire when its
  partner is chosen as the blocking vampire in a `Coterie Tactics` joint
  block.

## 3.13.0

Additive `Purpose` variant (no field or id removed):

- Add `Purpose::MaySaveEmptyLocation` (`"may_save_empty_location"`) in
  `crates/api/src/ids.rs` for locking an unlocked any-time counter-adding
  location ability (`Church of the Order of St. Blaise`) before a zero-counter
  location burns (`LSJ 20050105-1`).

## 3.12.0

Alpha 3.x schema refinement (`docs/protocol.md` §14; historical record replay
preserved):

- Rename wire `OptionKind::Withdraw` (`"withdraw"`) to
  `OptionKind::TransferBack` (`"transfer_back"`) in `crates/api/src/ids.rs`,
  disambiguating retro-influence transfers (moving 1 blood from an uncontrolled
  vampire back to pool for 2 transfers) from `withdraw_from_game` tournament
  withdrawals. Historical `GameRecord` `ChoiceKey` entries with
  `"kind": "withdraw"` still deserialize as `OptionKind::TransferBack` for
  record replay.

## 3.11.0

Additive selectable bot deck pool on `GameSpec` (no field or id removed):

- `BotPool` (`mix` | `meta`) and optional `GameSpec.bot_pool` (default `mix`,
  ignored at 2 seats) in `crates/api/src/spec.rs`: `mix` deals auto-dealt bot
  seats uniformly from precons plus measured recent TWDA decks
  (`vp_share >= 0.15`); `meta` deals only those qualifying recent TWDA decks,
  weighted sublinearly (`sqrt(wins)`) by 18-month TWDA archetype win counts.

## 3.10.0

Additive Prisci sub-referendum ballot fields on referendum views and vote totals
plus live tally alignment (no field or id removed):

- `ReferendumView.votes_for` and `ReferendumView.votes_against`
  (`crates/host/src/view.rs`): now report the engine's live `tally(&state)`
  including the 3-vote Prisci block, doubled votes, ignored/corrupted casts,
  and coalition withdrawals.
- `ReferendumView.ballots_for`, `ReferendumView.ballots_against`, and
  `Vote.ballots` (`crates/api/src/view.rs`, omitted when 0): expose standing
  Prisci sub-referendum ballot totals and per-cast Prisci ballots.
- `VoteTotals.ballots_favor` and `VoteTotals.ballots_against`
  (`crates/api/src/option.rs`, omitted when 0): expose castable Prisci ballots
  alongside votes; `Decision.votes` and `Command::VoteAll` are offered whenever
  any vote or Prisci ballot is castable (including a 0-vote Priscus or untitled
  vampire with printed ballots, plus card-granted votes), and omitted on
  non-polling choices (`coerced_side`) and Business Pressure rounds.
- `cast_edge`, `cast_granted_votes`, and `burn_for_vote` options in
  `crates/host/src/describe.rs` now carry `votes` `Effect`s with their live
  modified counts, `cast_votes` uses live referendum-adjusted ballot counts, and
  `favor_auction` (`Igoli's Loyalty`) accept options carry pool/vote `Effect`s.

## 3.9.0

Additive copy-count hint on deduplicated `find_card` options and richer
`gain_strength` option metadata (no field or id removed):

- `OptionView.count` (`Option<u8>`, omitted when absent or `<= 1`) in
  `crates/api/src/option.rs` and `crates/host/src/describe.rs`: reports how
  many identical copies in the searched pool a deduplicated `find_card` option
  represents on offered `Decision.options[]` (e.g. duplicate cards in a
  `Reorder` top-N slice or library/ash-heap search).
- `gain_strength` options in `crates/host/src/describe.rs` now carry the
  granting action `card` on `ChoiceKey` and a `strength` `Effect` with the
  signed bonus `n` on `actor`.

## 3.8.0

Additive `replay` message and `idle_timeout` end reason (no field or id
removed):

- `Message::Replay { through }` (`crates/api/src/message.rs`): sent first,
  unnumbered, to a seat joining `after` 0 when the host holds every message;
  the messages up to `through` are the game told again, the ones after it (the
  pending decision, or the end) are live. A host that no longer holds the
  first message answers as a fresh start, without it.
- `EndReason::IdleTimeout` (`crates/api/src/message.rs`): distinguishes a
  game paused and evicted on idle timeout from an explicit `Command::Leave`
  (`Abandoned`). A seat reconnecting to `/games/{game}/ws` with its token
  lazily resumes an `idle_timeout` or `server_restart` game from its record.

## 3.7.0

Additive live minion disciplines on `MinionView` and `EventKind::Disciplines`
(no field or id removed):

- `MinionView.disciplines` (`Vec<DisciplineLevel>`, omitted when empty or while
  contested) in `crates/api/src/view.rs` and `crates/host/src/view.rs`: reports
  each minion's live effective Disciplines and virtues (printed, gained,
  granted, or lent), including non-crypt minions such as *The Great Beast*.
- `EventKind::Disciplines { minion, disciplines }` in `crates/api/src/event.rs`
  and `crates/host/src/game.rs`: emitted when a minion's effective Disciplines
  change or as it enters/returns to play.

## 3.6.0

Additive cycle/no-effect option hint on `OptionView` (no field or id removed):

- `OptionView.low_impact` (`crates/api/src/option.rs`, omitted when false):
  true on offered `Decision.options[]` that the engine classifies as
  `OptionRelevance::Noise(_)` (e.g. out-of-moment wakes, unneeded stealth
  reductions or block denials, or legal no-op abilities), allowing clients to
  render a subtle cycle/no-effect rim while keeping every legal move playable.

## 3.5.0

Additive referendum term/allocation polarity and complete AST-derived ability
and terms metadata (no field or id removed):

- `Terms.effects` and `Allocated.effects` on `ReferendumView`
  (`crates/api/src/view.rs`): carry the referendum's effect on chosen targets
  and per-point polarity on each allocated entry (e.g. `pool: -1` burned vs
  `pool: +1` gained or `burn` on a card), alongside
  `Allocation.recipients[].effects` now populated from the referendum AST.
- Complete `about.detail` slot/role codes across `play_terms`, `action_terms`,
  `rider_terms`, and `referendum_terms` (e.g. `second_unblockable_non_bleed`,
  `gains_pool`, `burn_allocated`, `move_allocated`) and complete non-empty
  `OptionView.effects` + cost prefixes + rendered-effect `apart` across every
  `use_ability` in the card pool.

## 3.4.0

Alpha `3.x` refinement replacing `Settings.opportunities` with
`Settings.prompt_mode` (first-party clients updated in lockstep; historical
`1.x`–`3.3` records with `opportunities` still deserialize and replay cleanly):

- `PromptMode` (`all` | `smart`, default `all`), `Settings.prompt_mode`, and
  `SettingsPatch.prompt_mode` replace `Settings.opportunities` and
  `SettingsPatch.opportunities`. `prompt_mode: "smart"` delegates all
  option-relevance classification and zero-effect auto-resolution to the
  unified engine classifier (`crates/engine/src/relevance.rs`), keeping
  legitimate cycling opportunities once in their natural window (pure bleed
  reductions once at `action_blocks_declined`, combat-untimed aggravation and
  anti-aggravated hand cards once at `combat_before_resolution`,
  `ReactionUnlockAttempt` at `block_moment`, and side-effect block denials on
  short attempts).
- Lockstep update of `../succubus-club` (`opportunities: false` →
  `prompt_mode: "smart"`) is required before deploying `3.4.0` to production.

## 3.3.0

Additive live minion sect and ability-called referendum card resolution (no
field or id removed):

- `Sect` (`camarilla`, `anarch`, `independent`, `sabbat`, `laibon`),
  `MinionView.sect`, and `EventKind::Sect`: exposes a vampire's live sect
  (printed, overridden, or considered; absent for non-vampires or while
  contested) and emits `sect` events when it is set or changes.
- `ReferendumView.card`: falls back to the calling ability's card or vampire
  (`action.source`) on political actions (`RefKind::Political`), remaining
  `null` on blood hunts (`RefKind::BloodHunt`).

## 3.2.0

Additive purpose for out-of-combat damage prevention with Surge counters (no
field or id removed):

- `Purpose::MayPreventOutOfCombat` (`may_prevent_out_of_combat`): offered when
  an imbued with Surge counters takes preventable non-aggravated damage out of
  combat (`set_x` from `0` up to `min(about.n, counters)` on `about.card`).

## 3.1.0

Additive seat presence notifications for multi-human tables and spectators (no
field or id removed):

- `Message::Presence` (`{"type": "presence", "seat", "connected"}`): numbered
  notification emitted to other joined interactive seats and spectators
  whenever an interactive seat connects, disconnects, or reconnects while the
  game is live (never sent to the seat itself, never flickered across
  `seat_taken` socket takeovers, omitted after `over`, and delayed alongside
  events when `spectator_delay` is set).
- `SeatInfo.connected`: optional boolean on `joined.seats[]` reporting each
  interactive seat's current connection state (absent for bots).

## 3.0.0

Breaking major release for multi-human Engine-as-a-Service, redaction
hardening, and per-window stops (historical `1.x`/`2.x` records continue
to deserialize and replay intact):

- **Multi-human `POST /games` & one-time claim handshake**: 2–5 seats
  (previously 2–6) and 1–5 interactive seats (`human` or `external_agent`,
  recording `By::ExternalAgent`). `POST /games` returns
  `CreatedGame` (`{game, seats: [{seat, claim}], spectator_token, dealt}`)
  and each interactive seat exchanges its one-time claim at
  `POST /games/{game}/claim` for a private WebSocket `token` (409 on
  second redeem). Live multi-human push delivers redacted updates across
  all connected seats; games continue until all interactive seats are
  ousted (`humans_ousted`).
- **128-bit hex `GameSpec.seed`**: 32-character lowercase hex string drawn
  from OS CSPRNG (`SpecError::Seed` drops `max`; legacy `1.x`/`2.x`
  integer seeds still deserialize for replay).
- **Live & delayed public spectators**: connect on `/games/{game}/ws`
  using `spectator_token` (`Joined.seat: null`, `Joined.spectator: true`,
  `SeatInfo.kind`), backed by `GameState::public_view()` and optional
  `GameSpec.spectator_delay` buffering (seconds).
- **Redaction audit & Guidance vs. Advantage**: `AutoPassed` is private to
  its seat; other seats' effectless `Pass` in hidden-hand impulse windows
  is suppressed (no "waiting on seat X" tells); hidden-zone `Decided`
  picks (`FindCard` in hidden `ResolutionChoice`, `AshVampire` in
  crypt-pick/search, `GuessNumber` alongside `SecretNumber`) redact card
  id/copy and amounts; `ActionView.card` hides Charming Lobby's unplayed
  hand card and drops `copy` on returned hand cards.
- **Per-seat Window Stops**: `Settings.stops` (`BTreeMap<Window, StopMode>`
  with `stop` / `auto_pass`) and `SettingsPatch.stops` (with `null` to
  clear), accepted out-of-turn.
- **Removed deprecated wire fields**: `TaughtDeck.recent` (`2.40.0`) and
  `SpecError::Seed.max`.

## 2.42.0

- `GameRecord` adds `checkpoint` entries (`turn`, `decision`, `state`:
  base64+gzip JSON snapshot captured at each Turn Unlock boundary via
  `crates/engine`'s optional `snapshot` feature); live server restarts skip
  them while offline replay (`Replayer::resync` / `zvtes_py.replay_decisions`)
  uses them to recover at Turn `T+1` after a mid-turn rules divergence.
- Engine RNG moves from single-stream `SplitMix64` to zero-dep pure-Rust keyed
  `ChaCha8` sub-streams (`library[seat]`, `crypt[seat]`, `effect`) with Lemire
  exact `below()`; records with `protocol < 2.42.0` retain legacy `SplitMix64`
  replay.
- Offline replay adds generic `Pass`-imputation (`imputed: true`) across up to
  8 newly added optional windows when speculative passes land on the exact next
  recorded `(seat, window, choice, digest)`; imputed passes are excluded from
  BC loss and human agreement metrics.

## 2.41.0

- `card_moves.face_down` also marks a banished vampire back face down
  within its uncontrolled region, nothing kept (Kaymakli Nightmares
  shuffling it into the crypt and drawing it out again).
- Told now: a minion's change of hands while it goes into a contest or
  stays in one (a Parmenides on its owner's board), a banished vampire
  influenced back into a contest at once; the reduction takes a minion's
  kind from the `leaves_play` of one into a contest at once (an imbued).

## 2.40.0

- `DeckMeasure.recent` (`GET /catalog/taught`) is deprecated: always true,
  every catalog TWDA deck being of the last 18 months. It stays on the
  wire until a major; the schema marks it deprecated.

## 2.39.0

- `card_moves` gains `face_down`?: a minion from play into an uncontrolled
  region face down, a new vampire there with nothing kept (The Capuchin,
  Anarch Convert burned); else one leaving play for it is banished there.
- `enters_play` gains `owner`?: a minion's owner when not its controller (a
  vampire banished to its last controller's region, Banishment, and
  influenced back by that Methuselah).
- Told now: a card stored on a card changing hands moves with it, its face
  to the new controller (Storage Annex); another Methuselah's card in an
  ousted seat's hand removed to its owner; a card back with its minion from
  the minion's contest into one of its own, and one in its own contest
  leaving it as its minion goes into a contest (`leaves_play` `contested`,
  unmarked).
- The view: a contested minion has no `traits`; a minion's `stored` holds
  the cards stored on its own card in play (an ally's: Shadow Court
  Satyr); `limbo` holds Charming Lobby until its action ends; an optional
  copy gone from the viewer's sight (with its ousted Methuselah: an
  action's `source` or `blocker`, a vote's `copy`; an action's `target`
  out of play) is none.

## 2.38.0

- A seat's `deck` may be left out on a bot seat: `POST /games` deals one
  from the bot pool (the precons, and the tournament winners the served
  weights take a VP share of at least 0.15 with; at two seats VEKN's
  two-player lists), no two seats sharing a vampire but Anarch Convert and one
  other at 1–2 copies, else the draw sharing least; its answer gains
  `dealt`, each seat's dealt deck by its catalog name (`null`: the deck
  sent).

## 2.37.0

- Round 36 adds the `Purpose` ids `may_burn_ally_for_location` (Guardian
  Ghoul: another Methuselah's card would burn `seat`'s location `card`:
  one of their Guardian Ghouls burned instead, `burn_in_play`, or the
  location, `pass`), `counter_destination` (Goth Band: the card `seat`
  controls its counter goes to, named as the action is announced,
  `choose_card`), `time_auction` (Malkavian Time Auction: `seat` bids pool
  for control of `minion` or `card`, `set_x`, above `about.seat`'s high
  bid of `about.n` if any, or passes) and `remove_clan_vampire_or_burn`
  (Reliquary: Shango Remains entering play: a vampire of `seat`'s ash heap
  removed from the game, `ash_vampire`, or for `about.n` pool one of the
  uncontrolled region, `slot`, or `card` burned, `pass`). No id removed.
- The `about.detail` values `blood_to_bishop` (Rigby: `about.n` blood
  to a bishop below capacity, the minion chosen), `contested_card` (Thanks
  for the Donation's play terms: the contested card chosen) and
  `yields_contest` (Praxis Solomon's terms: the Methuselah yielding
  `about.card`).
- The event `vandal_counters` (`copy`, `delta`, `vandal`, `cause`?) and the
  in-play card's `vandal`: the vandal counters on a location (Dominique),
  apart from its own `counters`.
- `leaves_play` gains `seat`?: a lasting effect on no minion (Deploy the
  Hand's target counter), the Methuselah whose `in_play` it leaves; an
  option's effect on such an effect names no copy.
- A card in a contest on a minion taken is told its new `controller`; a
  vampire put into another seat's ready region from its own uncontrolled
  one (Parmenides) has that region's seat as its `owner`; the events of a
  run before a merge (Epiphany on the acting vampire) name the minion as it
  was; a ghoul `token` (Absimiliard's Army) is nameless, its `name` empty.
- An option's effects tell three more: Twisting the Knife's damage as
  `damage` `detail: after_prevention`, Mehemet of the Ahl-i-Batin's burn as
  `blood` −n `on: target` `detail: target_host`, and Summon the Abyss's as
  `blood` −n `detail: each_ready_vampire`.

## 2.36.0

- Round 35 adds the `Purpose` ids `may_gain_pool_for_card` (The Realm of
  the Black Sun, `card`: its controller's prey gained pool in their master
  phase; `resolve_rider` gains `about.n` pool, `pass` declines),
  `may_ready_chosen` (Tomb of Rameses III, `card`: at the end of the
  chooser's influence phase, its chosen vampire to the ready region,
  `resolve_rider`, or `pass`), `choose_uncontrolled_for_card` (Tomb of
  Rameses III, `card`, its control changed: the vampire of the chooser's
  uncontrolled region it now chooses, `slot`), `action_x` (The Ghouls of
  Plaza Morería: the X `minion`'s granted action names as it is
  announced, `set_x`, 1 up to the card's counters),
  `may_put_discarded_on_actor` (Sleight of Hand [CHI]: one of the
  equipment cards just discarded from `about.seat`'s hand put on
  `minion`, `find_card` in that Methuselah's ash heap, or `pass`),
  `prey_replacement` (Agaitas: a played card's replacement from the own
  library, `draw_library`, or the prey's, `choose_seat`),
  `equip_from_hand_on_entry` (Jack Dawson: a vampire leaving the
  uncontrolled region may equip a weapon from hand, `employ_from_hand`,
  its cost paid, or `pass`) and `name_clan` (Qadir ul-Ghani: the clan,
  any other than his, his action names as it is declared,
  `choose_clan`). No id removed.
- Round 35 adds the `MarkerKind` ids `status_counters` (Aziz),
  `allegiance_counters` (Tegyrius), `derangement_counters` (Theron),
  `trap_counters` (Unre) and `pathos_counters` (Grasp the Ghostly's
  equipment, Ambrosius's retainer: on the minion bearing the card, `card`
  that card, `n` its counters).
- A card drawn face up (Agaitas's replacement from the prey's library) is
  shown in another seat's hand to every viewer, its id and copy.
- The influence phase may offer `ash_vampire` (Qufur am-Heru: back from
  the ash heap to the uncontrolled region, no transfer spent).

## 2.35.0

- Round 34 adds the `Purpose` ids `may_discard_to_keep` (Brothers Grimm
  taken: its controller discards a master card to keep it, `discard`, or
  passes), `boon_auction` (Extremis Boon: a bid, `set_x`, to keep
  `about.seat` in the game over the high bid `about.n`, or a pass for
  good), `hide_one_card` (Celestial Harmony: the hand card the player keeps
  hidden, `discard`, the others shown to `about.seat`), `look_prey_slot`
  (Harrod: the card of `about.seat`'s uncontrolled region to look at,
  `slot`), `may_lock_for_discipline_search` (Path of Death and the Soul,
  `card`: a ready vampire of the chooser's, `choose_minion`, gets 1 blood
  and a Master: Discipline card searched, or `pass`), `coerced_side`
  (Kindred Coercion [DOM]: the pick `minion` abstains, `pass`, or its
  votes turn to a side, `cast_votes`), `played_card_to_hand` (The Art of
  Memory: a card `minion` played this action, from the chooser's ash heap
  to hand, the action card included, `find_card`), `name_target_ash_card`
  (Imogen: the library card of `about.seat`'s ash heap, `find_card`) and
  `may_cancel_hunting_ground` (Klaus van der Veken: `resolve_rider`
  cancels a use of the prey's hunting ground `card`, `pass` lets it
  resolve). No id removed.
- Round 34 adds the `MarkerKind` ids `research_counters` (Nahir) and
  `seduction_counters` (Makarios).
- `TableView.turns_reversed` (omitted when false): turns go to the right,
  Reversal of Fortunes passed an odd number of times; the prey is still to
  the left. Event `turn_order` (`reversed`) tells it as it changes.
- Details: `steal_from_slot` gains `burn` (Cairo Int'l Airport: the
  uncontrolled minion burns `about.n` blood); `minion_of` gains
  `move_to_younger_locked` (Kindred Society Games moving on); a terms
  window gains `title_grant` (Matteus, Flesh Sculptor: `pass`, or the
  vampire's `choose_minion` paying the title grant's blood when the card's
  requirement is met otherwise) and the count `steal_pool` (Extremis
  Boon).
- Event `looked` gains `zone: uncontrolled` (Harrod: a crypt card, or a
  banished created vampire's library card).
- Behaviour clients see: an uncontrolled-slot index a play's terms name
  may point into the player's prey's region (Brainwash, Memory's Fading
  Glimpse): the slot's keys and faces are that region's.

## 2.34.0

- Round 33 adds the `Purpose` ids `may_join_sect` (Ravnos Acceptance,
  Giovanni Acceptance, Invitation Accepted, Revocation of Tyre: `minion`,
  entering play, joins the sect `about.detail`, `choose_minion`, or keeps
  its sect, `pass`; those in play as the card passes are picked in the
  referendum's `choose` step),
  `burn_locations_for_pool` (Insurance Scam: `choose_card` burns a
  location the chooser controls, `about.n` the count so far; `pass` stops
  and gains that much pool), `placed_clan` (a trophy awarded from out of
  play choosing its clan, Trophy: Clan Respect: `choose_clan`,
  `about.card` the trophy), `retainer_damage_order` (Bloodstorm of
  Chorazin: damage on `minion` and on the Ilomba `card` on it at once, its
  controller picking which takes it first, `choose_minion` or
  `choose_card`), `may_move_edge_pool` (Heather Florent: the Edge's pool
  moved to `minion` as blood, `resolve_printed`, or gained as pool,
  `pass`), `name_ash_retainer` (Patrizia Giovanni: the retainer of the ash
  heap she will employ, named as her action is declared, `find_card`) and
  `may_hunt_blood_to_pool` (Rabbat's hunt: 1 blood to `seat`'s pool,
  `resolve_printed`, or kept, `pass`). No id removed.
- Round 33 adds the `OptionKind` id `cast_granted_votes` (Trumped-Up
  Charges: the chosen minion's controller casts the votes the card gives
  them, 2 per Red List minion in play, all on `favor`'s side; once a
  referendum) and the `VoteSource` id `granted` (that cast's record).
- The `OptionKind` id `version` and the `Purpose` id `found_version`: a card
  a search or a storage card puts in play (Magic of the Smith, Delivery
  Truck, Muricia's Call, Children of Stone, Trophy: Retainers, The
  Summoning; Patrizia Giovanni's named retainer) enters at the version its
  player chooses, asked (`about.minion`, `about.card`) only when the
  vampire's Disciplines meet more than one; each option names its `card`
  and `mode`. Such a card no longer enters at the highest version met.
- `minion_of`'s `about.detail` gains `blood_from_to` (Glass Walker Pact: a
  ready vampire of `about.clan` receives `about.n` blood, mandatory),
  `guess_chosen` (Betrayer: burn `about.n` pool to guess `about.card`'s
  hidden vampire among one's own, or `pass`; Betrayer's chosen vampire is
  in no view or event but its player's) and `baron_city` (`card` the title
  card: Vlad Tepes's Anarch Secession makes him baron of a city held in
  play, the option a vampire holding that city's title, or of a made-up
  city, `pass`). `minion_of` `corrupt` may offer the minions of every
  Methuselah an action was directed at (Weigh the Heart [AUS][SER]).
- An option's effects tell `prevent` `detail: strike` (Ignore the Searing
  Flames [dai]: all the opposing strike's aggravated damage, no `n`),
  `immune` `detail: this_round` (its [DAI]), `press` `detail: each_round`
  (Fear of the Void Below [dai]) and `votes` `on: chosen` with `favor`
  (Distant Friend's burn).
- A seat's own crypt or library top card it sees (Grendel, Tusk, while
  ready) carries its `id` and number in `seats[].crypt` / `seats[].library`
  (last), for that seat only; seeing it bars an undo.
- Behaviour clients see: the strike-choice order may be swapped for a pair
  (Rapid Thought [CEL]: the opposing side's `combat_strike` request comes
  first); a play's terms may name an uncontrolled vampire of another
  Methuselah's region (Undue Influence [chi]: `choose_seat`, then `slot`
  in that seat's region); a `resolution_choice` of `host_card` may move a
  card just taken onto a vampire of the player's (Shepherd's Innocence
  [ANI]); a minion phase's `due` `action` may name a vampire whose
  mandatory action is any diablerie (Phillipe Rigaud); a card contest may
  cost more than 1 pool (Democritus), `pay_contest` withheld when the pool
  (Olugbenga's blood counted) falls short and `contest_payment` asked once
  per unit owed; a vampire may be offered a block an action's bars deny
  vampires, change control in a discard phase by its controller's
  predator's `use_ability` and land in its owner's removed crypt cards
  (Sonja Blue); a stolen master card's `InPlayView.controller` is the
  taker (Ethan Locke); Shared Nightmare [CHI] asks exactly three picks;
  per-count votes (Aisha az-Zahra, Powerbase: Madrid, Bastille Opera
  House, Trumped-Up Charges, Ayo Igoli, Gerald Windham, Carter
  Vanderweyden, Xeper) are read again through the polling, the referendum
  view's totals and each vote's `n` the count now; an action's cost paid
  with its Methuselah's last pool ousts them as its effect resolves, not
  before (Lorrie Dunsirn's bleed ousts both Methuselahs at 1 pool at once);
  a look at a library's top is not offered with that library empty.

## 2.33.0

- A play naming any library card (Precision, Sibyl's Tongue) asks one
  option, the new `OptionKind` `name_card`, instead of one `find_card` per
  name: `answer` takes an optional `card`, the library card named (a KRCG
  id of `GET /cards`), required by `name_card` and refused with any other
  option by the new error `card` (+ `id`). Taken, the option (`decided`)
  names the card; a record keeps it as the `find_card` of that card, as
  before, and reads as before. No id removed. A client must answer it
  (§14): one that ignores it stalls at Precision.

## 2.32.0

- Round 32 adds the combat side fields `second` (a minion out of the
  combat striking beside the side's, Winged Second) and `second_strike`
  (its strike this round, once declared). The second chooses its strike
  in a `combat_strike` request of its own, after its side's: `pass` (no
  strike), `hand_strike`, a melee weapon's `use_ability` or a strike
  card's `play`, the options naming the second as their `minion`; the
  `combat` view keeps the side's own minion and range meanwhile. Target
  Retainer gets a third mode, aimed at the opposing second; a ranged
  strike may be aimed at it as at a retainer (`target` the minion). No id
  added or removed.
- Round 32 adds the `Purpose` ids `retainer_burns_weapon_or_damage` (Duma
  Rafiki, before the strikes resolve: `seat`'s retainer `about.card`
  burns a weapon `minion` has, `burn_in_play`, or inflicts its damage,
  `pass`), `master_from_hand_or_burn` (Bima entering play: a master
  Discipline card from hand put on `minion`, `take_from`, or `minion`
  burned, `pass`), `may_burn_blood_to_peek` (Reliquary: Biague: `minion`
  burns 1 blood, `resolve_printed`, for `seat` to look at `about.seat`'s
  hand, or `pass`), `combat_stand_in` (Ohoyo Hopoksia: `seat` locks
  the ally `about.card`, `resolve_rider`, to fight the acting minion
  instead of `minion`, or `pass`), `retainer_search` (Children of Stone
  [vis]: `seat` searches library and hand for a gargoyle creature retainer
  `minion` employs, `take_from` the library or the hand, or none, `pass`).
  `may_set_next_range` may come without its `pass` (Ananasi Vampirephile sets
  the range). No id removed.
- Round 32 adds the `Purpose` id `burn_blood_up_to` (Lazarene
  Inquisitor's action resolving: `seat` sets how much blood `minion` burns,
  1 to `about.n`, `set_x`). A `search_onto` may come without its `pass`
  (Static Virtue: the second card of an Aye and Orun pair is owed), from
  `seat`'s hand too (`take_from` the hand). No id removed.
- Round 32 adds the `Purpose` id `favor_auction` (Igoli's Loyalty: `seat`
  casts all its vampires' votes and ballots in favor for `about.n` pool,
  `set_x`, or declines, `pass`, the Ishtarri `minion` then burning 1 blood
  to raise the price for the next Methuselah), and the terms detail
  `chosen_blood` (King's Favor's count: blood from the vampire the card
  chose to the other). No id removed.
- Round 32 adds the `MarkerKind` id `transfusion_counters` (Transfusion
  [THN]: `seat`'s counters on the minion, `n`; at 3 of one Methuselah's
  they burn and that Methuselah takes the minion). A minion phase may come
  without its `pass` while a Massassi's Honor hand-off is owed (`dues`
  names its minion). No id removed.
- Round 32 adds the `Purpose` ids `extra_hires` (Zhenga, after her
  successful recruit or employ action: `minion` recruits or employs one
  more ally or retainer from the player's hand, `employ_from_hand`, cost
  and requirements as normal, `about.n` the most still allowed, or stops,
  `pass`; the cards replaced after the last) and `contest_payment`
  (Olugbenga: `seat` pays the contest of vampire `minion` with
  `burn_pool` or `burn_blood_from`, the contested vampire or Olugbenga).
  `retainer_search` also serves Muricia's Call (the library only, the
  library shuffled either way). No id removed.
- Round 32's `minion_of` details: `become_combatant` (Free Fight: one of
  the Blood Brothers it locked becomes the chooser's combatant, before
  range each round or as the combatant leaves the ready region; `pass`
  declines) and `cancel_maneuver` (Rigor Mortis [THN]: the opposing
  minion's maneuver just used canceled, the maneuvering minion offered,
  `pass` declines; the option's effect `cancel`, detail `maneuver`); the
  "lock" role also for a mandatory lock of a ready minion (Spirit
  Marionette [obe]). A `burn_equipment` strike may carry `n`, the damage
  it inflicts beside burning the equipment (Fractured Armament [POT]).
- Round 32's play terms: the grant payer choice (`detail: grant_payer`)
  may offer a vampire (`choose_minion`) beside the cards (Phagian lending
  basic Necromancy, the card's cost 1 blood more); the details
  `ash_heap_pick` (choose the ash heap) and `ash_pick` (the card in it: a
  `find_card`, or an `ash_vampire` for a crypt card; Emergency Rations,
  Ghost-Eater, Kiss of Lachesis [TEM]), and `contested_vampire` (Clio's
  Kiss [TEM]: the player's contested vampire, `choose_minion`).
- Round 32's other shapes: `about.detail` `top` on the `bottom` purpose
  (Hourglass of the Mind [tem]: the hand cards go to the top of the
  library, one at a time, the last on top; the options stay `bottom`);
  `may_draw_extra` may come with a card (`about.card`) and a count
  (`about.n`; Pandora's Whisper [myt]: "can draw 2 cards", all or none);
  `ash_to_library_top` also offers the cards just discarded down
  (Pandora's Whisper [MYT]); Hanging Fermata is played in the
  `influence_transfers` window (its own influence phase); the effect kind
  `pool` is told for Clio's Kiss [dom] (on the target).

## 2.31.0

- Auto-da-fé adds the `Purpose` id `pool_or_minion_burned`: the chosen
  vampire's controller burns `about.n` pool (`burn_pool`, offered only
  while they have it) or lets `minion` burn (`pass`). No id removed.
- Sabbat Inquisitor's look at a crypt's top card is told to the looking
  Methuselah as `looked` with `zone: crypt`, the card a crypt card.
- A lasting effect whose card is in the ash heap and is on no minion
  (Deploy the Hand's target counter, its Methuselah's) is shown in its
  controller's `in_play`, its card with no copy number.
- Cracking the Wall and Malkavian Game add the `Purpose` id
  `rock_paper_scissors`: `seat` secretly chooses rock (`set_x` 1), paper
  (2) or scissors (3), told to the other seats as a `secret_number` is
  (no amount, `index` 0). Club Zombie's unlock-phase gain is a
  `minion_of` with the detail `gain_blood` (`about.n` blood). No id
  removed.
- Courier adds the `Purpose` id `may_lock_to_discard_looked`: after a
  successful bleed, `seat` may lock `about.card` (`resolve_rider`) to
  discard the top card of `about.seat`'s library it looked at, or pass.
  Corrupt Construction adds `entry_remove_for_life`: as it enters play,
  `seat` removes an ally, retainer or vampire card of their ash heap or
  hand (`take_from`, `ash_vampire`), `minion` gaining 1 life, asked again
  until they stop (`pass`). Shadow Court Satyr's entry is a
  `store_own_hand` offering `pass`; his use of the card on him is a `play`
  of it (as stored cards are). No id removed.
- Skin Trap [VIC] adds the `Purpose` id `blood_or_no_strike`: the opposing
  vampire `minion` burns `about.n` blood now (`burn_blood_to_avoid`), or
  cannot strike this round (`pass`); an ally, or a vampire without the
  blood, is not asked. Abandoning the Flesh: a vampire about to be burned
  waits on its controller holding the card, asked in a
  `resolution_choice` request with no purpose (as Redline's blood hunt
  burn): `pass`, or the card played. Reality Mirror's play names the
  opposing minion's controller's ash heap as its `zone` (as Vestgeir's).
- Nickolai, The Survivor adds the `Purpose` id `name_action_discipline`:
  his action announced, the player names the Discipline `minion` gains
  (`choose_discipline`). Rico Loco adds `named_onto_or_damage`: the named
  `card` moved from the player's hand or ash heap onto `minion`
  (`take_from`), or `minion` takes `about.n` damage (`pass`); his master
  phase due is a `resolve_printed` in the master phase window, no `pass`
  while due. Terrifisto adds `damage_voter_for_blood`: at his
  referendum's tally, before its effects, `minion` burns 1 blood to
  inflict `about.n` damage on a ready vampire that voted against
  (`choose_minion`), or not (`pass`); the referendum view stays at its
  polling step meanwhile.
- Rave reuses `circle_blood`: with no `about.clan` it moves blood (an
  ally's life) and equipment from the acting minion (`about.minion`) to
  the player's other ready vampires, one move at a time; equipment is
  offered only to a minion able to hold it (Redistribution's moves too).
- Vox Senis played out of turn to the ash heap shows its 3 votes as a
  `card` vote source (no copy), its effect told as `votes` with `favor`;
  a blood hunt's polling may now offer a master play (Vox Senis only).
- A new option kind `end_combat` (Monomancy): offered to a combatant
  before range in the first round, its `actor` the combatant; the combat
  ends and the action card goes on that minion. `search_equip_for` also
  serves Bauble (a non-unique non-location equipment, at no cost).
- Lucubratio adds the `Purpose` id `may_discard_for_block`: as his block
  succeeds, once each turn, `seat` may discard a hand card of the printed
  kind (`discard`, the hand index) instead of locking `minion`, or pass
  and lock (told as `lock`). `MinionView` gains `stored` (Hukros: cards
  stored face down on the minion, backs to the other seats); a card played
  from there names the minion in the option's `card.from`; its moves are
  told `stored` with `on` the minion. Lord Aaron Wesley Wilkshire: a
  frenzy card played on him may offer `burn_pool` in the play terms (the
  +1 paid in pool instead of blood). No id removed.
- A card played through Infernal Familiar or Amulet of Temporal
  Perception with two such cards able to pay it (two Familiars with
  different counters, a Familiar and an Amulet) asks the player which pays
  in the play terms: `choose_card` options, `about.detail` `grant_payer`,
  `about.minion` the vampire lacking the Discipline. No id added.
- Konrad Fleischer adds the `Purpose` id `may_take_aggravated_as_normal`:
  outside his combat, as aggravated damage would be dealt to `minion`
  (`about.n`), his player treats 1 as normal (`resolve_printed`) or takes
  it all aggravated (`pass`). Count Zaroff's cancel is offered once the
  blood hunt on him passed, before the burn (a `use_ability` targeting him,
  beside Dogs of War's), no longer in the polling. No id removed.

## 2.30.0

- Precision [CEL] adds the `Purpose` id `may_burn_blood_to_burn_pool`: after
  the prey discarded the named card, the acting `minion` may burn
  `about.m` blood to burn `about.n` of `about.seat`'s pool
  (`resolve_printed`), or not (`pass`). Precision's name is chosen among
  every library card name (`find_card`, a play's terms). No id removed.
- Khazar's Diary and Spell of Life add the `Purpose` ids
  `name_any_ash_minion` (the Diary's action announced: the ash heap first,
  `choose_seat`, then the minion card in it, `ash_vampire` a crypt card or
  `find_card` an ally card, `about.seat` the heap) and `represent_picks`
  (up to `about.n` more uncontrolled vampires into play as mummies,
  `slot`, or `pass`); with more than five copies in play, Spell of Life's
  user first picks the five to burn, anyone's, one at a time
  (`burn_copies_pick`: `choose_card`, `about.card` the card, `about.n`
  still to pick). A minion representing a card (a mummy, the Diary's
  wraith) is an `ally` `MinionKind`, its face the card it is (crypt or
  library), nameless for the wraith. No id removed.
- Lady Constancia adds the `Purpose` id `replace_from_ash`: the card she
  discarded at random replaced by another library card of `seat`'s ash
  heap (`find_card`), or, beside Visit from the Capuchin, as the rules
  replace it (`draw_library`: the Capuchin's counter). Gwen Brand adds the
  `MarkerKind` id `founder_counters` (`n`). The `StrikeKind` id
  `steal_equipment` is sent for Fast Hands', Spider's and Durga Syn's
  steal, any equipment for Durga's; `steal_weapon` is no longer sent. No
  id removed.
- Fata Amria, Target Hand and Target Head add the `Purpose` ids
  `may_burn_instead_of_unlock` (in its unlock phase, burn `card` instead
  of unlocking `minion` as normal, `burn_in_play`, or unlock it, `pass`),
  `may_burn_weapon` (burn a weapon `minion` has, `burn_in_play`, or none,
  `pass`) and `may_set_next_range` (the next round's range, `set_x` 0
  close or 1 long, or none, `pass`). No id removed.
- Lesser Boon adds the `Purpose` id `block_would_succeed`: `minion`'s
  block is about to succeed; its controller may play a card for the
  moment (`play`, the acting minion its target) or let it succeed
  (`pass`), with the `resolution_choice` window label. Proxy Kissed is
  offered in the influence phase's own request (`influence_transfers`)
  after a Giovanni moves to the ready region. No id removed.
- Paolo Sardenzo adds the `Purpose` id `may_gain_blood`: as a wraith
  enters play, `minion` may gain `about.n` blood (`resolve_printed`), or
  not (`pass`). Pentweret adds the `StrikeKind` id `steal_minion` (the
  opposing minion taken for good). Luna Giovanni's terms are a
  `choose_seat` (the ash heap), then a `find_card` per card removed, a
  `pass` ending after one. No id removed.
- Behaviour: a wake of another minion is offered in an action card's
  as-played window (Fillip, Shadow Sentinel [OBL]: a `play`, its `target`
  the woken minion; rules-qa 96.4); records before 2.30.0 read past it.
  `take_damage_after_resolution` also takes the acting minion's
  after-resolution burn (Ecstasy [SER]). The going-to-torpor step (label
  `combat_prevention`) also opens when the opposing minion would be
  burned (Lorenzo Detuono). A trophy has no effect until awarded and, on
  a vampire, is that vampire's controller's.
- Behaviour: Porphyrion's "you can search" first asks whether to search
  (`library_to_hand` with `about.detail` `may_search`, `about.minion` him:
  `resolve_printed` searches, `pass` neither searches nor shuffles).
- Behaviour: a card or vampire only named (Precision's, Gramle's
  `find_card` and `ash_vampire`) has no `zone`; the Diary's minion card
  and Luna Giovanni's removal name the ash heap chosen (`zone.seat`), not
  the player's. Alan Sovereign's investment counters paying an equip are
  a cost reduction option (`resolve_rider` with the investment card, then
  `set_x`), as Ravnos Cache's.
- Retain the Quick Blood adds the `Purpose` id `keep_spent_blood`: with
  two or more on `minion`, `seat` picks the one keeping the `about.n`
  blood `minion` spent on `about.card` (`choose_card`), at each payment.
  No id removed.
- Two or more standing replacements of a minion's burn (Byzar's own,
  Charigger, The Axe's, the Book of Going Forth by Night's) add the
  `Purpose` id `burn_replacement`: `seat`, the acting Methuselah (else
  the one whose turn it is), picks the one applying to `about.minion`:
  `resolve_printed` its own, `resolve_rider` a card's. No id removed.
- Behaviour: a diablerie or Sacrificial Lamb whose victim Charigger
  removes is unsuccessful, as with Byzar: no blood, no equipment, no
  Discipline, no blood hunt.
- Behaviour: Ambulance's burn of an incapacitated imbued is its own
  action (`ActionKind` `ability`, no longer `burn_imbued`), not the
  rulebook's: no equipment taken, no conviction burned to avenge it.

## 2.29.0

- Vidal Jarbeaux adds the `OptionKind` id `meet_as`: on a requirement
  listing alternatives ("prince or justicar", a clan list, "titled"), his
  Methuselah chooses which he meets as the card is played (`minion`, the
  alternative its `value`), the decision's `about.detail` `meet_as`; a
  "non-" requirement (non-titled, non-Red List, non-sterile) he meets too,
  once each. No id removed.
- First Tradition: The Masquerade adds the `OptionKind` id `skip_turn` and
  the `Purpose` id `may_skip_turn`: as a turn begins, its Methuselah skips
  it entirely (`skip_turn`) or plays it (`pass`). National Guard Support's
  counter votes are `in_play` votes of its card. No id removed.
- Scrounging, The Becoming and Will of the Council add the `Purpose` ids
  `looked_to_hand` (the top cards looked at moved to hand, `find_card`,
  `about.m` more), `masters_from_hand` (master Discipline cards from hand
  put on the new vampire, `take_from`, `about.n` more) and `may_take_title`
  (burn the card, `resolve_rider`, for its bearer to take the torpid
  prince's title, `about.detail`). Anima Gathering's stay-locked choice is
  `may_unlock`; The Summoning's recruit is `ally_search`, its prompt no
  longer mage-only. No id removed.
- Keepers of Tradition's masters add the `Purpose` ids `may_take_edge`
  (Instability: the prey takes the uncontrolled Edge, `choose_seat`, or
  `pass`), `torpor_massacre` (White Nights Massacre: one torpid vampire, or
  all by locking a werewolf ally, `choose_minion`, or discarding a copy,
  `discard`), `take_counters_up_to` (Bounty: 0 to `about.n` counters from
  `card`, `set_x`), `guess_number` (Malkavian Prank: the number
  `about.seat` holds, `set_x`) and `bid` (Hostile Takeover: a bid for
  `minion` above `about.seat`'s `about.n`, `set_x`, or `pass`). Special
  Report's pool for intercept is `burn_pool` in the block window. No id
  removed.
- Day Operation adds the `OptionKind` id `torpor_after_resolution`: after
  resolution, the acting vampire goes to torpor, its `actor` the acting minion,
  ordered by the acting Methuselah among the window's effects beside
  `take_damage_after_resolution` (no `pass` while either is due). Coterie
  Tactics adds the `minion_of` detail `joint_blocker`: of two vampires of a
  successful joint block, the one to be the blocking vampire (`choose_minion`,
  no `pass`); the effect `block` on the minion chosen. The action view adds the
  optional `joint_blocker`: the second vampire of a joint block attempt, or of a
  joint block the one not picked. Bundi's prevention is a `prevent` effect of
  detail `melee_weapon_strike`. No id removed.
- A wake (a wake card, Gracetius) is offered to the other Methuselahs after
  combat and after resolution too (LSJ 20091123), for the reactions played
  there; a record before 2.29.0 reads past it. No id added or removed.
- A card canceled as it is played is no longer offered for canceling again
  (a cancelling ability, a cancel card, a pay-to-cancel): the as-played
  window after a cancel may elide.
- Charming Lobby adds the `Purpose` id `named_x`: the X of the political
  action card the action named, chosen as the action succeeds (`set_x`, 0
  up to `minion`'s blood; My Kin Against the World). Its terms name that
  card with the existing `employ_from_hand` option (the card and its mode,
  shown to its player only), or a political action a card in play allows
  with the existing `use_ability` option. No id removed.
- Minor Boon: a vampire about to go to torpor that another Methuselah may
  save is asked of them in turn (`resolution_choice`, `pass` or the card's
  `play` at that vampire), in combat as the combat ends; no new id.

## 2.28.0

- The `Purpose` id `burn_order`: minions burned or sent to torpor
  together under Tension in the Ranks, the acting Methuselah sets the
  order in which their controllers burn pool, one `choose_seat` at a
  time, asked only when two Methuselahs or more would burn their last
  pool. No id removed.

## 2.27.0

- The effect `detail` `all_boons`: a `burn` of every boon in play, any
  Methuselah's (Blood Trade). No id removed.

## 2.26.0

- Round 28's cards (Heirs to the Blood) add two `Purpose` ids:
  `replace_from_research` (Development: its replacement taken from the
  research area, `find_card`, or drawn, `draw_library`) and
  `placed_discipline` (a master: Discipline put on a vampire rather than
  played, Agent of Power by Childe of the Revolution's search: its
  Discipline, `choose_discipline`). No id removed.
- Research adds the seat view's `research` (its face-down research area:
  the cards to the seat, backs to the others; omitted while empty), the
  `Zone` id `research` (a card's move into it, Development's take from
  it) and the `Purpose` id `research_search` (a library card to the
  research area, `find_card`, `about.n` more at most, or `pass`).
- Off Kilter and Scarlet Lore add two `Purpose` ids:
  `may_burn_edge_for_pool` (the Edge burned for `about.n` pool,
  `resolve_printed`, or kept, `pass`) and `library_to_top` (a library
  card, revealed, to the library's top once it is shuffled, `find_card`,
  or none, `pass`). Shatter the Gate adds the seat view's `shattered`
  (the pool its shattered counter burns each unlock phase; omitted with
  none).
- Dagger adds two `Purpose` ids: `second_copy_onto` (equipped from the
  hand, another copy of `card` from the hand or ash heap onto `minion`,
  `take_from`, or none, `pass`) and `return_before_burn` (Dagger out of
  play as the action ends with Cleave's burn due: the active Methuselah
  returns it first, `resolve_rider`, the burn then reaching it, or burns
  first, `pass`, the card spared).
- Byzar adds the `MarkerKind` id `burn_counters` (a minion's burn
  counters, `n`).
- La Viuda Blanca and Grotesque add two `Purpose` ids: `draw_up_to`
  (how many cards the action draws, 1 up to `about.n`, `set_x`) and
  `bind_location` (Grotesque entering play: the location bound to
  `minion`, `choose_card`).
- Lord Ephraim Wainwright adds the `Purpose` id `may_mill_copy` (another
  copy of `card`, the action card `minion` just played, from the library
  to the ash heap, `resolve_printed`, or none, `pass`).
- Slag: a `looked` event (no `zone`) may carry only the replacements
  `seat` drew during a referendum, not its whole hand. Troglodytia's look
  at a hand after a master card is a `looked` event as other looks.
- Blissful Agony adds the `Purpose` id `redirect_first` (played by both
  combatants: the acting Methuselah picks the striker whose resolves
  first, `choose_minion`, the other lost).
- Darkness Within adds the `Purpose` id `drain_before_steals` (beside a
  steal strike: the acting Methuselah has the card's drain first,
  `resolve_rider`, or the steals first, `pass`).
- Pressing Flesh: an imbued raised as a zombie is a Minion of `kind`
  `ally` whose `card` is its crypt card.
- The action step `diablerie` is listed in §6; a diablerie in combat
  (Amaranth's, Liquefy [VIC]'s) holds that step and its blood hunt with
  `combat` still set, the combat resuming after (rules-qa 113.10).

## 2.25.0

- Round 27's cards (Secrets of New York, Noites Brasileiras) add four
  `Purpose` ids: `may_bottom_top` (St. Patrick's Cathedral: the reordered
  top cards to the library's bottom, `resolve_rider`, or pass),
  `ash_to_library_bottom` (Academia de Campeões: `move` to the library's
  bottom, a pass stopping), `crypt_top_pick` (Porto de Santos: one of the
  crypt's top cards to the uncontrolled region, `about.n` how many) and
  `store_up_to` (Aaron Fletcher: an equipment card of the hand, then of
  the ash heap, put face down on him, a pass going on, `about.n` how many
  more). Three effect `detail`s: `aggravated` (a prevention of aggravated
  damage only: O Encourado), `if_passed` (a draw if the referendum
  passes: Deadly Secrets) and `to_controller` (a pool cost paid to the
  card's controller: Convento da Penha). No id removed.

## 2.24.2

- A move of a vampire's own blood to an uncontrolled vampire (Zayyat,
  The Sandstorm; Casino Reeds) is told: `blood`, `n` the amount, `on`
  `uncontrolled`, `detail` `from_host`, so each count's ability is told
  apart by its `apart`.
  Casino Reeds' move is three abilities, one a count (1, 2, 3; rules-qa
  111.51), as Zayyat's: a record using his move before 2.24.2 replays it
  as a move of 1. Zayyat's stealth ability moved from index 1 to 3 (his
  counts are 0 to 2): a record that used it before 2.24.2 no longer
  matches its key and replays only up to it.
- A granted political action's printed pool (War of Ages' "costs 1
  pool") is paid as it resolves (rules-qa 52.10): a record holding War of
  Ages' burn referendum before 2.24.2 replays up to it only. A game live
  across the redeploy whose record holds one of these ends
  `server_restart`.

## 2.24.1

- `opportunities` off (§8): a wake in a referendum is shown when the woken
  minion could then play a card there (Delaying Tactics); other wakes there
  stay hidden (the owner, 2026-11-08). No id changed.

## 2.24.0

- `GET /catalog/decks`: the catalog's decks in its order, each with what
  it is: its `kind` (`precon`, `starter` or `twda`), its own `title`, and a
  tournament winner's `twda` id, `event` and `date` (§10; `CatalogDeck`,
  `DeckKind`). `GET /catalog` keeps its `[name, list]` pairs. Ids added,
  none removed.

## 2.23.0

Round 26's cards (rules-qa Batch 111); ids added, none removed:

- `Purpose` `burn_from_library_top` (Tapestry of Blood): one of the top `n`
  cards of `target`'s Methuselah's library burned (`find_card`), or none;
  `crypt_to_ready` (Virolax Facility): a vampire of capacity below `n`
  from the crypt to the ready region (`ash_vampire`), or none;
  `steal_from_slot` (San Lorenzo de El Escorial): the uncontrolled minion
  of `target`'s Methuselah's region blood is stolen from (`slot`);
  `blood_for_votes` (Mob Rule): burn 1 blood of a ready vampire for votes
  (`choose_minion`), or pass, around the table; `store_from_ash_of` (the
  Holds): the card of `target`'s Methuselah's ash heap moved onto `card`
  (`find_card`); `blood_to_card_up_to` (Cold Amber's Hold): 1 up to `n`
  blood onto `card` (`set_x`); `may_lock_card_for_block` (Elysium:
  Sforzesco Castle): lock `card` instead of the blocking `minion`
  (`resolve_rider`), or pass; `blood_or_pool` (Afifa, The Herald): a ready
  vampire burns 1 blood (`choose_minion`), or 1 pool (`burn_pool`).
- `DueKind` `bleed` (Chain of Command): a vampire that must bleed before
  the minion phase ends.
- The title id `camarilla`: a unique Camarilla title named in `of`
  (Karsh's `Imperator`, merged), with its votes.
- A minion's equipment rearranged (Nod) is described with the detail
  `rearrange`.

## 2.22.0

- `GET /catalog/taught`: the decks the served bot plays worst, its
  weights' measure by deck from the training line, the lowest VP share
  first, each with its catalog list, its own title, TWDA id, event and
  date (§10; `TaughtDecks`, `TaughtDeck`); 404 while the served weights
  have none. Ids added, none removed.

## 2.21.1

- A card played in another card's as-played window (a wake, a cancel) is
  replaced as that window closes, not as it resolves: nothing is drawn
  there (rules-qa 110.1). A record whose wake was played there before
  2.21.1 replays up to the next decision only: a game live across the
  redeploy whose record holds one ends `server_restart`.

## 2.21.0

Round 25's cards (rules-qa Batch 109); ids added, none removed:

- `Purpose` `may_move_blood` (Bamba): move `n` blood from `minion` to the new
  vampire `target` (`resolve_printed`), or pass; `may_fail_action` (Familial
  Bond): the blocking Laibon failed, make `minion`'s action fail
  (`resolve_printed`), or pass; `may_lock_to_fight` (Familial Bond): `minion`
  locks to enter combat with the acting `to` (`resolve_printed`), or pass;
  `search_onto` (Nkishi, Umdava): an Aye or an Orun from library or ash heap
  onto `minion` (`take_from`), or pass; `hand_card_away` (Aisata Swanou): a
  hand card to the ash heap (`discard`) or the library's top (`take_from`);
  `exchange_looked` (Jara Drory): burn 1 blood to exchange the card looked at
  (`find_card`), or pass; `may_burn_for_block` (Lucas Halton): burn 1 blood
  instead of locking for the block (`resolve_printed`), or pass and lock;
  `may_bottom_looked` (Kurt Densch): burn `n` blood to move the card looked
  at to the library's bottom (`resolve_printed`), or pass;
  `may_return_discards` (Rachel Brandywine): the discard phase's discards
  shuffled into the library (`resolve_printed`), or pass;
  `burn_over_capacity` (Orun, Aye): a Laibon holding more of them than its
  capacity, its controller picks which kind burns (`burn_in_play`).
- A contested card another seat never showed is named by its id
  (`Pay to keep contesting …`).

## 2.20.3

- `opportunities: false` hides a reaction's unlock (Deep Ecology, Guard
  Dogs, Rat's Warning, Forced Vigilance) wherever it hides a wake: outside
  an action that concerns the seat, outside its own block moment, once
  blocks are declined but on a bleed at the seat, in a referendum (§8).

## 2.20.2

- An action ends (`action_ends`, `ousted`) once its Methuselah is ousted
  mid-way (Alastor's equipment paid with the last pool after the
  referendum) and the effects under way have settled, no longer when the
  turn passes: `acting` no longer shows `4294967295`, a minion gone with
  its seat.

## 2.20.1

- `award_trophy` offers each trophy by zone, `take_from` (`zone`, `card`)
  in place of `find_card`: the player picks hand, library or ash heap;
  only a library searched is reshuffled (a pick from hand no longer
  reshuffles it). A 2.20.0 record answering `award_trophy` with
  `find_card` replays up to that answer only: a game live across the
  redeploy whose record holds one ends `server_restart`.

## 2.20.0

Round 24's cards (rules-qa Batch 107); ids added, none removed:

- `Purpose` `burn_blood_to_anarch` (Jack Drake): the vampire just put in play
  may burn a blood to become Anarch (`choose_minion`), or pass;
  `swap_equip_from_prey` (Topaz): an equipment of the prey's hand instead of
  the one being equipped (`find_card`), or pass to equip it; `may_join_combat`
  (Marie-Pierre): `minion` locks to enter combat with the opposing minion
  (`choose_minion`), or pass; `may_new_combat` (Haven Hunting): the card
  burned for another combat (`resolve_rider`), or pass;
  `gain_victim_discipline` (Cloak of Blood): `choose_discipline`, or pass;
  `burn_or_fail` (Detect Authority, Drink the Blood of Ahriman): `minion`
  burns blood (`burn_blood_to_avoid`) or, passing, the action fails or `card`
  burns; `prey_slot_half` (The World's a Canvas): `slot`; `choose_card_circle`
  (Achilles' Heel): `choose_circle`; `award_trophy` (the Red List rule):
  `find_card` (`take_from` from 2.20.1), `resolve_rider`, or pass;
  `take_chosen` (Trophy: Chosen): `resolve_rider`, or pass to burn it;
  `move_clot` (Blade Clot): `resolve_rider`, or pass; `clot_fate`: `minion`
  burns (`choose_minion`) or goes to torpor (pass).
- `minion_of` details `blind_spot`, `lock_other_anarch`, `burn_ally_up_to`
  (`n` the bleed), `heal_host` and `move_onto_any`.
- `may_draw_extra`: `about` names what brings the draw, a card (Learjet) or a
  minion (Ira Rivers, Duality), and may be asked twice for one card.

## 2.19.0

Round 23's cards (rules-qa Batch 106); ids added, none removed:

- `Purpose` `retake_from_ash` (Steely Tenacity): `seat` replaces the card
  by taking it back from their ash heap (`find_card`) or by drawing
  (`draw_library`); `may_lock_for_blood` (Conniver): `seat` may lock the
  card for 1 blood from the bank on its vampire (`resolve_rider`), or pass;
  `may_burn_looked_master` (Weirding Stone): the master card just looked at
  on the active Methuselah's library burned for `n` blood of the card's
  bearer (`resolve_rider`), or pass.
- `store_own_hand` asked for Gift of Proteus too: its announced number one
  at a time (`about.n` left), not replaced.
- `looked` with `zone: library` may be another seat's library (Weirding
  Stone: the active Methuselah's), its `seat` that library's; a play from
  another Methuselah's ash heap (Vestgeir) names that heap in its `zone`.

## 2.18.0

The events miss no view path (the deep sweep's seven, engine board); an
event added, none removed:

- `hand` (`seat`, `open`, `cards`): a hand as the viewer sees it now,
  told as it turns face up or down for them (an open hand: Aura Reading,
  Revelations; a look), after its step's moves; while open, a card
  moving into it is told with its face. Its faces were the views' alone
  before.
- A minion's `owner` (the Methuselah whose ash heap it goes to, when
  not its controller): an ally stolen for good (Entrancement) and a
  minion under temporary control show it; neither did.
- A minion out of play in a contest has no `capacity` in the views (its
  title neither, as before); told again as it comes back.
- A card burned to an earlier ousted owner's ash heap (Disarm) is told
  moving there (`card_moves`): gone from the table (§9); it was told
  leaving play only.
- Call the Great Beast become a vampire is told as a move from its
  vampire to the ready region, after its `enters_play`; it was told
  leaving play.

## 2.17.1

An undo is recorded before the decisions the game takes on from it, its
`to` the decision undone to (§11: the numbers repeat from it), the
`undone` event's `to` likewise. They differed when the game took the
decision undone to itself (a setting changed since passing it, then the
bots): the undo was recorded after those decisions, `to` the next pending
one, and such a record neither replayed nor resumed. No field or id
changed.

## 2.17.0

Round 21's cards (rules-qa Batch 102); ids added, none removed:

- `Purpose` `ash_to_library_top` (Unity): `n` more cards requiring an
  imbued moved one at a time from `seat`'s ash heap to the top of their
  library (`find_card`); `cut_library`: a cut of `seat`'s library, `set_x`
  the cards moved from the top to the bottom, a pass none;
  `x_convictions`: a found or named "[X CONVICTION]" equipment's X paid a
  conviction at a time (`burn_in_play`), a pass stopping (Living Wood
  Staff through Moise Kasavubu or Angel of Berlin).
- Details: a terms window's `x_convictions` (X paid in convictions: Living
  Wood Staff); an effect's `leaves_incapacitated` (Bond: the target leaves
  the incapacitated region).
- A `library_search` window may offer `employ_from_hand`: an equipment
  from the hand instead of the library (Moise Kasavubu).

## 2.16.2

With `opportunities` off, a wake in a card's `card_as_played` window is
shown when the woken minion could then cancel that card (Rewind Time,
Touch of Clarity: 2.16.0's play), hidden otherwise as before (the owner,
2026-10-25). No field or id changed.

## 2.16.0

The ledger's gaps (rules-qa 96); ids added, none removed:

- `Purpose` `reduction_at_resolution`: Nergal's action card, announced
  without his reduction and unpayable without it as it resolves — he may
  take it (`resolve_printed`, or pass); `minion` is Nergal.
- `Purpose` `dual_form_kept`: several of a Dual Form set left the ready
  region at once — its controller chooses the one kept (`choose_minion`),
  the others burned; `minion` is the set's original.
- A locked minion's wake (On the Qui Vive, Eyes of Argus, Wake with
  Evening's Freshness) is offered in another Methuselah's action card's
  `card_as_played` window, before its action is declared, and lets it
  cancel the card there (Rewind Time, Touch of Clarity). Replays of
  records before 2.16.0 read these three as not offered.

## 2.15.1

`ash_vampire`'s `zone` names the ash heap the vampire is taken from,
another seat's too (superior Shroud of Decay: the prey's), as §7 says; it
named the chooser's own (the owner's playtest, 2026-10-25). No field or
id changed.

## 2.15.0

A combat's windows ask every Methuselah (rules-qa 98): the acting
Methuselah, the defending one, then the others clockwise from the acting
one, a Methuselah outside the combat offered what reaches a combat it is
not in (Rötschreck, Abjure, Maman Boumba, its out-of-turn and "any time"
effects). No field or id added or removed; a reader of a record from
before 2.15.0 passes those windows unread.

## 2.14.1

`GET /catalog?seats=2` lists VEKN's Tzimisce two-player decklist too: its
"Nesserian" is Neserian (in the pool, on the variant's list), read by an
alias; 18 lists. No field or id changed.

## 2.14.0

Sabbat paths followed (§1; rules-qa 97); ids added, none removed:

- `OptionKind` `follow_path`: in its influence phase, a Methuselah's
  Sabbat vampire following no path burns 1 blood to follow one; its key's
  `minion`, the path its `value` (`caine`, `cathari`,
  `death_and_the_soul`, `power_and_the_inner_voice`).
- `Trait` `path_of_caine`, `path_of_cathari`, `path_of_death_and_the_soul`,
  `path_of_power_and_the_inner_voice`: the path a vampire follows,
  printed or followed since (the `traits` event tells a change).

## 2.13.0

Tournament withdrawal (§1; rules-qa 95); ids and fields added, none
removed:

- `OptionKind` `withdraw_from_game`: offered in the unlock phase of a
  Methuselah whose library is exhausted and whose turn began short of a
  full hand.
- Events `withdrawal_announced`, `withdrawal_broken`, `withdrew` (a
  withdrawn seat is told `withdrew`, not `ousted`); `CauseRule`
  `withdrawal` (the withdrawing Methuselah's pool gone).
- `SeatView.withdrawing`, `SeatView.withdrew` (absent when false);
  `ousted` stays true for a seat out of the game either way.

## 2.12.0

A decklist checked without a game (§10); routes added, no field or id
removed:

- `GET /cards`: the cards the engine plays, `[id, name]`.
- `POST /decks/check?seats=`: a `DeckList`, answered `{"playable":
  true}` or the `SpecError` (400) a game would refuse it with, its
  `seat` 0.
- A `DeckList` (a seat's `deck`, the check's body) names a card by KRCG
  id or by its name as `/cards` gives it (any case): a vampire whose
  name several carry with KRCG's suffix (`Theo Bell (G2)`, `(ADV)`). A
  game records its decks by KRCG ids.
- `SpecError` `unsupported` names a card as the list does; `deck_size`'s
  doc says what it checks (a deal's 4 crypt and 7 library, a card past
  255); `unknown_card` is documented as never sent.

## 2.11.0

`find_card`'s key names its `zone` again (§7; lost when the
host replaced crates/protocol): the seat whose library (a search, a
reorder), hand (one looked at, Goblinism's haven) or ash heap
(Lenelle, The Erciyes Fragments, Trochomancy, Psychophagia, Sudario
Refraction, …) the card is taken from; none for a card only named
(Master: Discipline) or stored on a card. No field added or removed.

## 2.10.0

Two-player games under VEKN's variant (§1); ids added, none removed:

- A game of 2 seats plays the variant: a contested vampire (or imbued)
  stays in play and is used as normal; its upkeep is due as before
  (`pay_contest` / `yield_contest`, 1 pool), and no `leaves_play`
  `contested` is told for it: its minion carries the new marker
  `contested` instead (`MinionView.contested` stays false, meaning face
  down and out of play). Unique library cards contest as before.
- Two contested copies' title is not contested.
- Transfers: 3 in the first player's first influence phase, then 4.
- Its decks: a library of 40 to 60, every card on VEKN's list of allowed
  cards (`data/two-player.json`, from `scripts/two_player.py`), else the
  new `SpecError` `two_player_deck` (`seat`, `cards` off the list,
  `library`); `GET /catalog?seats=2` lists VEKN's 17 suggested
  decklists the engine plays (its Tzimisce one plays a card off the
  list).
- Games of 3, 4, 5 and 6 seats are unchanged.

## 2.9.0

What a pass does and what a play or an action targets, in the data (§7,
§9); ids and fields added, none removed:

- Effect kinds `end_phase` (`detail`: the phase) and `block`: a pass
  ending the master, minion, influence or discard phase says so; in
  `action_block`, `block` `detail: declines` the seat's final decline
  (no attempt pending), `block` with `copy` its own minion's attempt
  let stand (`declines` beside it: short of the stealth, the decline);
  `block` `detail: resigned` a block toll's pass.
- A pass that burns, locks or damages a minion, makes it Camarilla
  (role `camarilla`, added) or loses the next influence phase's
  transfers (`transfers`, `detail: none_next_influence`) carries that
  effect (Rotting Behemoth, Charnas the Imp, Nightmares upon Nightmares,
  Rutor's Hand, Waiting Game, Leandro).
- A pass with no effects takes none of the options beside it.
- `margin_blood`'s `about.minion`: the recipient its pass skips.
- A play's target told (Z-succubus): a play's or an ability's effects
  `on: target` carry the `clan` the target must be (Toreador Grand
  Ball's lock, Saulot's Avenging Fist's action on a Tremere); a card put on
  its target (Priority Contract and 53 more) tells `move` `to: in_play`
  `on: target`, `card` the card played; told alike in `resolved`.
- `action` (`action_starts`, `action_ends`, `referendum_ends`) gains
  `target`: the Methuselah it is aimed at (a bleed's: the one bled), else
  the minion or card it targets, as it stands when told.
- The English (`text`): a pass reads from its own data; the block
  window's passes beyond these read "Pass"; a decided pass is told in
  the events whenever it has effects.
## 2.8.0

The cards players asked for (rules-qa Batch 89); ids added, none removed:

- Choice kind `cancel_combat`: cancel the combat a minion is in, its
  `actor` the combatant — Stone Travel [MYT]'s blocked acting vampire,
  and Foresee's imbued, whose cancel was offered as `continue_action`
  (the option's index unchanged: a record reads the same).
- Purpose `put_found_on`: Goblinism [MYT]'s haven, just searched to the
  hand, put on the acting vampire instead (`find_card`, its cost paid)
  or kept (`pass`), asked before the hand is discarded down.

## 2.7.1

Behaviours only, no field or id (rules-qa Batch 88, the play-changing
contradictions):

- Anarch Revolt's choice no longer asked: its ready Anarch read as the
  unlock phase ends, resolved as the active Methuselah passes; a record
  answering that choice reads past it (§11).
- A window between the combats Psyche! queues (Obedience, Promise of
  1528): `action_after_combat` again, elided when empty.
- Taking the Skin: Minion offered before a diablerie's blood hunt only,
  Yawp Court's action ended as it reaches resolution, the Meddling of
  Semsith's held replacements drawn when it leaves mid-phase.

## 2.7.0

The Imbued (rulebook "Appendix: Imbued Rules"): a crypt card as a mortal
ally, its region when it has no life, its powers and convictions; ids
added, none removed.

- Minion `kind` `imbued`: a crypt card in play as an ally, its `blood`
  its life, its creed and virtues the card's clan and Disciplines.
- Zone `incapacitated` and `SeatView.incapacitated[]` (its minions, as
  `ready` and `torpor`'s); event `incapacitated` (`minion`, `enters`),
  the minion moved between `ready` and `incapacitated` as `torpor`
  moves it (§9's reducer).
- Action kinds `power` (an imbued gets a power: +1 stealth) and
  `burn_imbued` (an incapacitated imbued burned, its equipment taken).
- Purposes `gain_conviction`, `burn_convictions`, `avenge_imbued`,
  `name_conviction`, `power_search`, `may_cancel_combat` (88 ids).
- Event `looked`: `zone` (`library`: the top of the looking seat's own
  library, top first); absent, the hand as before.

## 2.6.0

The table kept from events alone: the last view with the events since
applied is the next (§9, the rule a client reduces by, held by the
host's tests on every decision's view); one field and one event added,
the rest behaviours with no field or id.

- `card_moves`: `slot`, in an uncontrolled region: `from`'s which of its
  cards left (a face-down one's place: its counters had no other name),
  `to`'s where it goes (a redraw fills the places the old ones left); a
  vampire moved within its region told so (a reshuffle's), from and to
  it, so the region's order is the events' too; a card moved into a
  minion's place `numbered` (a merged vampire had none told).
- Event `victory_points` (`seat`, `vp_halves`), told when a view finds
  them changed: Methuselahs ousted at once score each predator as the
  table stood before them, which `ousted` in a row could not say.
- `counters`: `slot` is the vampire's place in the region as the events
  have kept it when told (it was the next view's: wrong across a
  reshuffle, Kaymakli Nightmares); a vampire's counters coming with it
  into the region, and a training card's counters, now told.
- A minion or card coming into a contest at once (a second copy
  influenced out, a unique card or ally played) told `leaves_play`
  `contested` after its move, its state as for one coming into play.
- A minion or card coming into play, or back from a contest: what it
  has beyond what it brought told after its move — `blood` (an ally's
  life; a vampire's beyond its counters), `locked`, `counters`,
  `controller` (a card on a minion controlled by another than the
  minion's), and a minion's `capacity`, `title`, `markers` and `traits`
  (none were told: the view had them first); a vampire's counters
  beyond its capacity drained as it comes in, `rule: capacity`.
- `locked`: told for a card or minion in a contest too (its unlock phase
  unlocked it untold).
- The view: an ousted seat's places empty (its crypt cards in the ash
  heap and its removed cards stayed shown); the `over` message's
  `phase` `over` and no `transfers`, however the game ended (the
  humans ousted mid-phase kept the phase).

## 2.5.0

Round 18's cards (rules-qa Batch 85), the events `action_starts` and
`acting_changes`, the `cause` of `pool` and `blood`, option keys
complete and `decided`'s `source` and `purpose`, additions only;
`action_ends` now told for every action (one within a message too),
every event in the order it happened, `resolved` without what its events
tell, and undo against bots, behaviours with no field or id; the
table's state and every card's moves told by events of their own.

- `Purpose`: `store_own_hand` — Storage Annex as it is played: the card of
  the hand put face down on `card` (`find_card`), replaced.
- Event `action_starts` (`seat`, `acting`: the minion's numbered card,
  `minion`: its kind, `action`): every action announced, a forced action
  the engine takes by itself included (a hunt, Elen Kamjian's bleed);
  each is followed by its `action_ends`, an action announced and resolved
  within one message too (a bot's employ had none). The `action` effect
  without its `action` field documented (§7: `master_phase`,
  `discard_phase`).
- Events in the order they happened (§9): an action's between its
  `action_starts` and `action_ends` (an ousting bleed's `pool` and
  `ousted` had come after its end), a minion's `enters_play` before the
  actions it takes (a vampire created and hunting in one run), a turn's
  `turn` before the turn's events (a forced hunt had come before it).
- `pool` and `blood`: `cause` (`kind`: `cost` or `effect`; `card`, or
  `rule`: `strikes`, `transfer`, `oust`, `edge`, `contest`, `diablerie`,
  `capacity`, `vote`, `disease`), what made the change.
- `resolved`: its `pool`, `blood` and `life` effects at once no longer
  among `effects` (they repeated the events after it, which name the card
  as their cause); one that comes later (`when`) stays.
- Option keys complete (§7, each kind's fields listed): `slot`
  (`{seat, slot}`), an uncontrolled vampire by its place, on
  `transfer`, `withdraw`, `influence_out`, `merge`, `slot` and
  uncontrolled targets (a face-down one had named a copy 4294967295, and
  a `slot` choice the id of another seat's face-down vampire); a bleed's
  `target`, the seat bled; the combatant's `actor` on `hand_strike`,
  `round_strike`, `use_maneuver`, `use_press`, `use_prevent`,
  `strike_combat_ends`, `committed_strike`, `gain_strength`, the acting
  minion on `continue_action`, `take_damage_after_resolution`;
  `diablerise` the blocker as `actor`, the acting vampire as `minion`; a
  card come into play since the last view numbered in a told option's
  key and `source`, as the events number it. A record's older key reads
  by the fields it has (§11).
- `decided`: `source` and `purpose`, as the decision told them.
- `text`: markers told (`Marker::text`, from their data); a strike from a
  card named by it in the combat view and the `strike_declared` and
  `strikes` events; every purpose prompted (a draw alternative, a
  margin, Heart of Nizchetus's draws and bottom among those that had
  none) and its pass told by what declining does; a minion phase's
  prompt tells what its minions owe first (`due`). Behaviour, no field.
- Event `acting_changes` (`seat`, `acting`, `minion`): another minion
  now acting in the action under way (Mask of a Thousand Faces); its
  `action_ends` names them (it had ended an action no event announced).
- A banished created vampire's uncontrolled slot: viewed and digested by
  its library card (the view and the digest had failed on it, §11's
  definition otherwise unchanged).
- The table's state told (§9): the events `phase`, `transfers`,
  `locked`, `counters` (on a card in play, or an uncontrolled vampire by
  its `slot`, with its `cause`), `controller` (a minion's or a card's),
  `capacity`, `title`, `markers` and `traits`, and `action_state`, `combat_state` and `referendum_state`
  (each the view's own, told when it changed since the last view): a
  view's state no longer changes untold between two decisions (a lock,
  the phase, a transfer's counters had no event). The view's
  `transfers` stand during a window the influence phase opens (another
  seat's impulse had shown none); the view's `phase` at a found
  equipment's cost terms (Ravnos Cache, Vast Wealth, Filchware's Pawn
  Shop) is the minion phase (it had shown `over`).
- Every card's moves told (§9): the event `card_moves` (`card`, a back
  where neither place shows it; `from`, `to`: `ZoneRef {seat, zone,
  on?}`), for every move between places, in play included (a draw, a
  discard, a play into limbo, entering or leaving play, a card on a
  minion moved, a card or minion changing hands, a merge); the copy a
  play took told as it goes into limbo. `Zone`: `stored`, `training`.
  The view's `training[]`: a seat's Web of Knives Recruits in training
  (they had been in no part of the view). §3 says a card out of sight
  and back between two views keeps its number (it did, unsaid).
- `undo` against bots (one human seat: every server game) is open at
  every decision after the seat's first, one human decision back each
  time, across the bots' decisions, vote orders (`vote_all`, the order
  taken back with its decision), passes, reveals, looks and searches, as
  far as 64 of the seat's own decisions; the bots answer again as they
  did; the view as first sent at the decision undone to, the numbers
  given since never given again (§3: they had been handed out again,
  to other cards).

## 2.4.0

- A record's `decision` entry: `window`, the window it was asked in, and
  `digest`, the position it was taken on (§11), so a record read on a
  later engine stops where its game is no longer the one played (a rules
  change shuffling a library with no decision read on silently before);
  a replay reads past the Passes of a window the engine no longer asks, a
  resumed game ends there. Records before 2.4.0 have neither and read as
  before.
- Terms told in their unit and for what (the owner: Jake Washington's
  "how many cards"): `about.detail` adds `discard_any`, `put_on_source`,
  `cost_counters`, `blood_on_target`, `hand_to_bottom`,
  `discard_at_random`, and a rider's `pool_or_blood`,
  `pool_or_hand_cards`, `pool_or_ash_cards`, `pool_or_burn`; a blood
  range's `minion` and `to`. A `set_x`'s effects say what each count is
  of (§7): Nehemiah's and Ilonka's were `blood`, The Gate of Acheron's
  and Constant Revolution's cards `discard`; Fleshforge Chamber's pick a
  `move` on it.

## 2.3.0

Round 17's cards (rules-qa Batch 84); additions only.

- `Purpose`: `may_gain_hand_size` — "you can get +n hand size until the
  end of the turn" printed on `minion` (Sascha Vykos): `resolve_printed`,
  or `pass`.
- `Purpose`: `ready_titled_left` — a ready titled vampire of `seat`'s was
  burned or sent to torpor: the out-of-turn card played for it
  (Leadership Vacuum), or `pass`.
- `Purpose`: `name_master_discipline` — Legion's action announced: the
  Master: Discipline card named (`find_card`), from hand or ash heap.
- `Purpose`: `name_ash_equipment` — Filchware's Pawn Shop's action
  announced: the ash heap (`choose_seat`), then the equipment in it
  (`find_card`).
- `Purpose`: `buy_title` — Victor Pelletier entering play: `set_x` pays
  n pool for the title its option's effect names, or `pass`.
- `MarkerKind`: `taint` (`n`; Barbaro Lucchese).
- `StrikeKind`: `burn_life` — life burned from the opposing ally, not
  damage (Argent Baton).
- `discard_chosen`'s `detail` may be `animal` (Call the Wild Hunt's X
  animals) beside `combat`.

## 2.2.0

- The `looked` event (`seat`, `cards`): another seat's hand as it stood
  when an effect let this seat look at it (SchreckNET, Vaticination),
  told to the looking seat only. The look lasts while the action does, so
  the next view hides the hand again (the owner's playtest: "schrecknet
  does not reveal the target's hand"). No undo goes back past it.

## 2.1.0

- `Purpose`: `may_store_aim` — "you can move any aim card the bearer uses
  to this card" (Light Intensifying Goggles): `resolve_rider` moves the aim
  card just used from the ash heap onto it, `pass` leaves it.
- `Purpose`: `discard_from_hand_of` may first be asked with no
  `about.seat` and `choose_seat` options (Vaticination: which other
  Methuselah's hand), then with `about.seat` and `find_card` options as
  before.
- A game never joined ends at its idle timeout, `abandoned`, as one
  joined does; one whose reply failed to render ends `engine_error`:
  both records were left going. No schema change.

## 2.0.0

- Seeds of 53 bits: `GameSpec.seed` and `BotRecord.seed` are at most
  `SEED_MAX` (2^53 − 1, exact as a JSON number in every language), the
  server's drawn from 53 random bits; a reader keeping them in 32 bits
  fails, hence the major. A 32-bit seed could be found from the opening
  hand in a minute, and the deal replayed. `SpecError` `seed` (`max`):
  a spec's seed past it. Records before 2.0.0 hold 32-bit seeds and read
  as before.
- Events name a minion by the copy it had when they happened: a merge
  between two views (the bots' turns) no longer names it in the earlier
  events by its merged copy, one the viewer had not seen. No schema change.

## 1.9.0

- The `resolved` (`seat`, `card`, `effects`) and `canceled` (`seat`,
  `card`) events: how a card played finished.
- `ActionView.declining`: a blocker short of the stealth passed, its
  decline standing unless the table helps the attempt (rules-qa 82.1).
  The block loop it belongs to: that pass is the decline, and the impulse
  goes on from the next seat, never the acting one's until blocks are
  declined. With `opportunities` off, the acting seat's options other
  than the pass against a short attempt are hidden.

## 1.8.0

- A server restart resumes the games going from their records (a fresh
  `joined` for the seat's next join); it ends only those it cannot resume,
  `server_restart`. No schema change.
- `OptionView.apart`: what sets an ability apart from its source's other
  abilities, alike on every option of it (the "which ability?" step).
- `OptionView.user`: who uses an ability, `{kind: minion, copy}` or
  `{kind: methuselah, seat}`; an absent `actor` is not the Methuselah.
- `Decision.due` (`Due {kind, copy}`, `DueKind`: `hunt`, `action`,
  `take_control`): why a minion phase offers no `pass`.
- `Card.numbered`: a minion's number among the minions of its name
  ("War Ghoul (2)"), in the view and as it enters or leaves play.
- `Purpose`: `give_card_to`; `Trait`: `seraph`; `MarkerKind`: `pact`,
  `out_of_play`.

## 1.7.0 (never deployed)

- `GET /games/{game}/record` answers 409 until the game is over: a live
  game's record (its seed, every decision) is no longer served.
- `POST /games`: the server draws the deal's seed; a spec's `seed` is kept
  only with the admin token.
- `MinionView.traits` (`Trait`: `black_hand`, `infernal`, `red_list`,
  `blood_cursed`, `scarce`, `sterile`); `MarkerKind`: `red_list_mark`.
- The `revealed` event (`seat`, `card`): a library or crypt card an effect
  reveals, told to every viewer.
- Records: `BotRecord.nudges`, `GameResult.turns`.
- `GET /admin/unsupported`: the cards refused decks named, counted.
- `Purpose`: `diablerie_equipment`, `may_prevent_for_blood`, `may_unlock`,
  `move_card_to_oldest`, `put_in_play_search`, `shortfall_picks`.

## 1.6.0

- A strike's `n` and `aggravated` are the damage the engine deals now
  (strength, bonuses and prevention applied), in the combat view and the
  strike events; `StruckSide.strike_damage`: the strike's share of the
  damage a side took.

## 1.5.0

- `Purpose`: `move_off_burned_bearer`, `name_ash_vampire`,
  `search_equip_for`, `secret_number`.

## 1.4.0

- One socket a seat: the newest `join` takes the seat, the older
  connection gets the `seat_taken` error and is closed.

## 1.3.0

- Tolerant readers: the api crate reads a record entry type, an end reason,
  an error or a closed-set value it does not know as `unknown` (never
  sent).

## 1.2.0

- The `feedback {text}` command, answered `noted {decision}`, kept in the
  record (`Entry::Feedback`) at its decision; `GET /admin/feedback` lists
  them.

## 1.1.0

- `EndReason`: `server_restart`, in records of the games a restart ended.

## 1.0.0

- The contract as served first on engine.krcg.org: games over HTTP and
  WebSocket, views per viewer, typed events, options with their curated
  effects, the `text` setting's English, records (§11); `GET /docs` and
  `/openapi.json` (the API reference), `GET /admin/games` and
  `/admin/games/{game}/record`.
