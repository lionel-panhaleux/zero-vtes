# zero-vtes — Engine guide

## 1. Purpose and use

The engine guide for implementers adding cards and reviewers checking a
diff: how a definition becomes options and effects, what the compiler and
the tests enforce, what is still convention, how to add a card, where
comments go, and where each mechanism lives with the modeling calls not
obvious from the code or the rulebook. Decisions, phases and open gaps stay
in [`DESIGN.md`](../DESIGN.md) (§4 the architecture, §10 the modeling
decisions, §11 the slices, gaps and what remains); rules answers live in
[`docs/rules-qa.md`](rules-qa.md), cited here as `rules-qa N.M` pointers
only; "spec §x" is
[vtes-advanced-rules](https://github.com/vtes-biased/vtes-advanced-rules).
Sections and their `###` headings are stable: cite them as
"docs/engine.md §6.5 Actions". Paths are under `crates/engine/src` unless
said otherwise.

## 2. Dispatch architecture

**Decision requests.** `Engine::run` (`game.rs`) settles what needs no
choice (interrupts, a deferred oust, draw-up, excess blood, hostages), then
asks `Engine::request`: an `Interrupt` first (`draws/interrupt.rs`: a choice
owed by one player in the middle of a resolution), then a waiting oust
(`ousting.rs`), a discard-down, then the current `Flow`. A request is a
`DecisionRequest { seat, window, options: Vec<Choice> }` (`decision.rs`),
each option listed once. A request with one option is applied at once and
recorded, not logged (window elision, DESIGN §4.3); otherwise `run` returns
`Step::Decision`. `Engine::run_stepping` is the opt-in variant for
`views: steps` (`crates/host`), yielding `RunStep::SceneEnd` after an action,
combat, or referendum closes before advancing further (`Engine::run` compiles
yielding out for training, fuzz, and perft). `Engine::choose(idx)` logs the
index and applies the `Choice` (`Engine::apply`). A game is `(seed, log)`.
`Choice` variants and their order are the policy's action space and the
`host`/`text` crates' input: changing them is not a refactor.

**Windows.** `window.rs`: `Rotation<Ordered>` (impulse and sequencing:
a play resets the impulse to the acting Methuselah) and `Rotation<Polling>`
(commitments, no reset); both close on a full rotation of consecutive
passes (DESIGN §4.2). `Window` (`cards/vocab.rs`) is a definition's timing;
`WindowLabel` (`decision.rs`) is the request's.

**Definitions.** One representation per card (DESIGN §4.5):
`cards/defs/` (`DEFS`: `CardDef { modes, abilities, riders,
delayed_replacement, … }`, sharded by primary `CardType`), `cards/vampires/`
(`VAMPIRES`: `VampireDef`, alphabetical shards `a_c`–`s_z`, printed text: stat
modifiers, abilities, riders), over the generated static half (`library.rs`,
`crypt.rs`: costs, Disciplines, labels; §6.18). A mode or an ability is a
`ModeDef { windows, actor, requires, target, terms, limit, effects }`; a rider
is `Rider { hook, scope, requires, effects }`. Options are generated from
these, never hand-written:

- card plays: `Engine::play_options` (`plays/options.rs`) walks the hand's modes
  open in the current windows (actor, Discipline tags, `requires`, target
  filter, costs through layers and potential reductions, limits,
  out-of-turn);
- in-play abilities: `Engine::ability_options` and
  `vampire_ability_options` find each ability's candidate users by
  `Actor`; `ability_gate` checks every candidate alike (§2, gate below);
- riders are not options: they fire at their hook (§2, riders below), and
  the ones a player orders or may decline become pending choices.

**Applying a choice.** A play: `announce_play` → `Flow::PlayTerms`
(terms) → `Flow::CostTerms` (reductions) → `Flow::AsPlayed` (the
as-played window, a nested cancel stack) → `resolve_play`, which runs the
mode's effects one by one through `apply_card_effect`. An action card
declares its action (`Effect::DeclareAction`); its effects resolve as the
action succeeds (`actions/resolve.rs` `succeed`). An ability: `use_ability(seat,
…)` → `Flow::AbilityTerms` → `resolve_ability` (`resolve_ability_with`
when the terms named a hand card: Nosferatu Bestial's employ, through
`ability_employ_apply`; `ability_gate` masks the ability with none to
name).

**Effect families** (`cards/families.rs`). `Effect::family` is exhaustive
(no `_` arm): a new variant does not compile until classified. Each family
names its interpreter:

| Family | Interpreter |
|---|---|
| `Play` | `Engine::apply_card_effect`'s own arms (`plays/effects.rs`) |
| `Shared` | `Engine::apply_shared_effect`: the same body from a play and an ability (`By::Play` / `By::Ability` where the reading differs) |
| `Ability` | `Engine::resolve_ability`'s own arms, costs included |
| `Action` | `Engine::apply_action_effect` (`actions/effects.rs`), an action under way |
| `Combat` | `Engine::apply_combat_effect` (`combat/effects.rs`) |
| `Vote` | `Engine::apply_vote_effect` (`referendum.rs`) |
| `Success` | `Engine::succeed`: an action card's, a granted action's, a successful bleed's (`bleed_successful_effects`) |
| `Entry` | `Engine::apply_entry_effects`: an ally or retainer entering play |
| `Rider` | the loop firing its hook only |
| `Marker` | read by name where offered, declared or played (`effects.contains(&Effect::X)`); the interpreters pass it |

`apply_card_effect` and `resolve_ability` end in one `match e.family()`;
a family that cannot reach them is `unreachable!`. A granted action's
success (`succeed`'s `ActionKind::Ability`) dispatches on
`Effect::granted` instead (`Granted`: passed, its own arm, the play's or
the shared body): an effect it does not list cannot sit there. An
`Action` effect from an ability needs an action under way: such
abilities are offered in an action's windows only (tested, §3).

**Requirement slots** (`cards/slots.rs`). `Requirement::slots` (exhaustive)
names the evaluators that really read each requirement: `holds` (`Slot::Play`:
the play's context), `holds_for_host`, `holds_for_card`, the target
evaluators (`holds_for_minion`, `holds_for_uncontrolled`, `holds_for_seat`,
`holds_for_card_target`), `GameState::printed_holds` (`Slot::Printed`),
`rider_holds`' own arms (`Slot::Rider`), or engine code reading it by name
(`Slot::Engine(Site)`: `play_options`, `ability_gate`, `ability_holds`,
`as_played_request`, a hook's rider site, …). Any other evaluator passes it
as `true`. A requirement belongs in a position whose evaluators meet its
slots. `implied_requirement(payer, cost)`: the requirement an ability cost
implies (`LockSelf` → `CardUnlocked`, `LockHost` → `HostUnlocked`,
`HostBurnBlood`/`HostBurnLife(n)` → `HostBloodAtLeast(n)`, or
`ActorBloodAtLeast(n)` where the user pays); abilities only, a rider burns
what there is.

**Riders.** `Engine::fired_riders(hook, &HookAt)` (`plays/riders.rs`) is the one
collector of card riders: present, text not lost, on the cards
`HookAt::on` names, scope read against `HookAt::seat`, requirements by
`rider_holds` — or in the action's context at a `Hook::reads_action` hook
(`HookAt::acting`). `rider_fires` is its per-rider test, read again as a
rider chosen earlier resolves. `Engine::printed_riders(m, hook, seat)` is
the vampire counterpart. Each site keeps its own order and batching;
`apply_rider_effect` resolves the effects whose body is the same at every
hook (`BurnSelf`, `AddCounter`, `RemoveCounter`, `BurnSelfWithoutCounters`,
`BurnSelfWithoutStored`) and owns the "not a <hook> rider effect" panic.
§6.11 has the semantics.

**Ability legality.** `ability_user(source, ability, seat, user) ->
AbilityUser { seat, host, actor }` (`plays/abilities.rs`) is the one answer to
who uses an ability, read by the enumeration, `resolve_ability`'s header and
every terms request; `use_ability` takes the seat that chose it.
`ability_gate(seat, window, source, ability, user)` holds every check: the
user's seat, never a "steal this card" of the seat's own card (spec §6.3),
phase requirements and phase uses, the limit ledger, cost bars
(an ally pays no blood; `cards::plays_card_as_vampire`), each terms kind
having an option (cards to discard: `GameState::discard_terms_met`; an
equipment or retainer from hand; an ash heap card), `cb.allows_from`,
granted-action checks (`may_take_granted`, the turn's political action,
Delaying Tactics, a referendum feasible), then `ability_holds` (the
requirements read by name, the card's, host's and play's evaluators).
`limit_slot(limit, source, ability)` maps a `Limit` to its `Ledger`
(combat, round, exchange, action, referendum, turn, game:
`GameState::game_uses`), key and allowed uses, read by `limit_spent` and
written by `mark_limit`.
`Engine::gains_nothing` tells a legal no-op for interfaces that hide it
(rules-qa 17.4: the engine still offers it); `Engine::ability_used_by`
tells interfaces who uses an offered ability (the seat, and the minion when
it is the user's own); `Engine::dues` what a minion phase withholding its
end waits for (the hunts due, read from the same `starving` the options are
built from; the mandatory actions; Puppet Master).

**Placement.** "Put this card on … / in play": `Engine::place_now(card,
ModeLayers, one_per_vampire)` as the card resolves (the card itself enters
play; a title card's title; "a vampire can have only one" as a legal no-op
through `GameState::holds_its_name`). `ModeLayers::FromEffects`: the mode's
own `Effect::Layer`s follow the placement in the effect loop;
`ModeLayers::Push`: no loop runs them (a referendum's card, Pillars Fall
after combat). `place_held` (`combat/strikes.rs`) only for a card already in the
ash heap (after combat, on a hit): an effect-only stand-in
(`CardInPlay::effect_only`; rules-qa 21.1, 47.1). `enter_play` is the
primitive under both.

**Held and Release.** `state::Release` names the moments held replacements are
drawn; `Held` is `[u8; Release::COUNT]` indexed by it (`Seat::held`;
`Seat::held_draws`: the extra draws waiting, by source and card). `Until` is
the definitions' vocabulary (`CardDef::delayed_replacement`); `Until::release`
maps it to a `Release`, `LeavesPlay` to none (`Seat::held_in_play`: a list of
cards). `Weakens`, `MasterPhase`, `MinionPhaseEnd` are engine delays. Every
release goes through `Engine::replace_held` (`release_held` loops it over the
seats).

**Timed seat modifiers.** `Seat::timed` (`state::Timed`): an amount per
`TimedStat` (`HandSize`, `HuntStealth`, `ExtraDraws`) until each `Expiry`
(`EndOfTurn`, `DiscardPhase`, `UnlockPhase`, `MasterPhase`, `Combat`, `Round`,
`Never`), each swept at one line (`Timed::expire`): `DiscardPhase` in
`end_influence` after the held discard-phase replacements, `EndOfTurn` in
`end_turn` after temporary control ends (every seat's: Shahid's, gained in
another's turn), `UnlockPhase` in `begin_turn` before the held unlock-phase
replacements, `MasterPhase` in `start_master_phase`, `Combat` as the combat
ends. Other shapes stay fields (`combat_open_hand`, `no_transfers_next`,
`transfers_next`, `mpa_next`, `veil_left`).

**Timed minion bonuses.** `Minion::timed`: `(Lasting, Expiry, SeatId)`
entries — `Lasting::{Stealth, Strength, Superior(discipline), Bleed,
AggravatedHands, UnlockAtEndOfTurn, Votes, AsMortalAlly, Expelled, …}` — read
by `GameState::lasting` (stealth, strength), `lasting_bleed` (Andre LeRoux's
bleed this turn), `lasting_votes` (Political Struggle's, `Expiry::Never`,
summed into both vote formulas), the Discipline level and the combat's hand
strike damage (aggravated), swept beside `Seat::timed`: `EndOfTurn` in
`next_turn`, `UnlockPhase` in `begin_turn` and `MasterPhase` in
`start_master_phase` for the seat recorded (the controller's, "until your
unlock phase", Camarilla Vitae Slave's "until their next master phase");
`Round` in `new_round` (Patagia's flight, a superior Discipline for the round),
`Round` and `Combat` for every minion in `GameState::leave_combat`, which every
combat end passes through (a Psyche! or Coordinate Attacks combat next
included). Not `Timed` (a numeric table, and a Discipline is not a number) nor
a layer (`Scope` has no turn scope). Dive into Madness [dem], Gear Up. An
`UnlockAtEndOfTurn` entry (`GameState::unlock_at_end_of_turn`: Enkidu, The
Noah's employ) unlocks its minion as `next_turn` sweeps it.

**Layers.** `Layer { scope: InPlay | Action, modifier, source }` in
`GameState::layers`, pushed by `Effect::Layer` / `Effect::ActionLayer` and
`push_mode_layers`; `GameState::layer_active` suspends a contested card's, a
weapon's its bearer cannot use (`weapon_unusable`), and passive benefit layers
of barred equipment (`equipment_unusable`, classified exhaustively by
`Modifier::is_bearer_benefit()`, `RTR 20010711`, `LSJ 20050204`) while keeping
restrictions, drawbacks, and non-bearer effects active. Stats and combat
riders read layers live through `in_play_layers` / `global` (never raw
`layers.iter()`). Printed vampire text is not layered: `GameState::printed_mod`
reads it live (§6.12), beside the text a card gives its bearer as printed
(`Modifier::BearerPrints`: Imperator's), read with its card present, never
`layer_active` (which reads printed text: a loop).

**Secrecy and reachability helpers.** Public action-card visibility goes
through `ActionCtx::public_card()` (hiding a pending named card until played);
hand-named play visibility goes through `PlayCtx::visible_named(st, viewer)`;
printed minion `(strength, bleed)` before live modifiers goes through
`GameState::printed_stats(m)`. Block reachability (`intercept_reachable`,
`stealth_strippable` in `actions/blocking.rs`) evaluates cards and abilities
under a hypothetical attempting blocker using zero-clone `ActionView` through
`reaction_mode_playable`, `ability_gate_at`, and `ability_targets_at`.
Resolved strikes for the current combat pair live on
`CombatCtx::resolved_strikes` (`ResolvedStrikes`, populated unconditionally in
`resolve_strikes_noted` and cleared in `begin_pair`/`new_round`), read directly
by `crates/host` without mirroring `CombatNote::Strikes` in session state.

## 3. Enforced and conventional

**Enforced by the compiler.** `Effect::family`, `Requirement::slots`,
`Modifier::is_bearer_benefit`, `Terms::uses_x`, and `Terms::ash_is_crypt`
are exhaustive; `Effect::prevents` is classified in `family`'s own match
(the one prevention class, never a list by hand; the host's
`every_prevention_is_told` fails for one it has no arm for);
`Release`, `TimedStat`, `Expiry` are enums indexing their
tables; `limit_slot` matches every `Limit`; `Engine::ability_terms_feasible`
(`plays/abilities.rs`) matches every `Terms` variant; `found_in`
(`crates/host/src/describe.rs`) matches every `Interrupt` and `Terms`
variant exhaustively.

**Enforced by tests over every definition** (unit tests in the engine's
`--lib`, the rest under `crates/engine/tests/`):

- `every_effect_sits_where_its_family_resolves` (`cards/families.rs`): each
  effect of `DEFS`/`VAMPIRES` sits in a position whose interpreter resolves
  its family (a mode, an action card's mode, an ability, a rider, an `If`
  bonus, an `IfBleedSuccessful` body); a granted action's, what
  `Effect::granted` lists, or for another kind what its resolver,
  stealth or declaration reads by name (the test's list by kind); every
  card and vampire rider's `(Hook, Effect)` pair is verified exhaustively
  against its hook's dispatch site (`rider_resolves`, exhaustive on `Hook`);
- `first_strike_follows_strike` (`cards/families.rs`): `Effect::FirstStrike`
  follows `Effect::Strike` / `Effect::CommittedStrike` in every mode and
  ability (`Side::set_strike` resets first strike);
- `every_ability_terms_is_covered_by_ability_gate` (`plays/abilities.rs`):
  every ability `Terms` in `DEFS`/`VAMPIRES` is gated by
  `Engine::ability_terms_feasible`;
- `abilities_changing_the_action_are_used_in_one` (same file): an
  ability's `Action` effect is offered in an action's windows only (a
  wake outside one has its own arm: Gracetius);
- `every_requirement_sits_where_it_is_read` (`cards/slots.rs`): each
  requirement of every mode, ability (by actor), rider (by hook), target
  filter, printed modifier, `If`, term choice and `AnyOf` sits where an
  evaluator reads it; an unclassified actor or hook fails closed;
  `KNOWN_GAPS` is empty (an entry nothing matches fails as stale);
- `every_ability_cost_carries_its_requirement` (same file): every ability
  cost carries its `implied_requirement`;
- `every_card_put_on_the_opponent_needs_it_present` (same file): a mode
  with `PutOnOpponent` carries `OpponentPresent` (RTR 20030519);
- `no_reduction_waits_for_a_need` (same file): a mode or ability reducing
  stealth or intercept requires no `StealthNeeded` / `InterceptNeeded`
  unless it adds some too (LSJ 20020612; rules-qa 3.2);
- `every_addition_waits_for_a_need` (same file): every non-declaration mode
  or ability adding stealth or intercept carries its `*Needed` requirement
  with `!waives_needed`, except printed "even if … not yet needed" exemptions
  (TOM 19951109; advanced rules §1.6.5, §3.2.1);
- `every_card_is_defined_and_its_modes_match_the_reviewed_windows`
  (`tests/plays.rs`): every library card defined, every vampire definition
  resolving to its crypt card, the modes' windows equal to
  `data/window-matrix-reviewed.csv`;
- `plain_stat_halves_apply_and_every_vampire_has_all_its_text`
  (`tests/vampires.rs`): no `incomplete` left (rules-qa 13.1);
- `legal_no_ops_are_offered_and_known_to_gain_nothing` (`tests/precon.rs`).
- `no_card_name_in_engine_code` (`tests/lint.rs`): no card name as a string
  in hand-written engine code (`crates/env`'s included) outside the
  definitions; each exception in `CARD_NAMES_ALLOWED` carries its reason,
  a stale one fails.
- `core_comments_are_parsimonious` (`tests/lint.rs`): enforces §5 across
  hand-written `crates/engine/src` (outside `cards/defs/` and
  `cards/vampires/`) and `crates/host/src` (at most 3-line `//`/`///`
  blocks, 4-line `//!` headers, no multi-word card names or `[DIS]` card
  tags outside explicit rules-term exceptions, and comment-ratio ceilings).
- `pool_and_blood_go_down_through_their_primitives` (`tests/lint.rs`):
  pool and blood are lowered only by `Seat::lose_pool` / `set_pool` and
  `GameState::lose_blood` / `set_blood` / `burn_blood` (a minion leaving
  play: `Minion::clear_blood`; a non-decreasing set: `raise_blood`), the
  one place a loss breaks a withdrawal (§6.17); pool rises only by
  `GameState::gain_pool` (The Rising's bank, §6.16); a blood gain may add
  in place.
- `during_abilities_are_once` (`tests/lint.rs`): a definition whose quoted
  text grants a "during" ability has an ability of its own once in its span
  (a `Limit`, phase windows only, a cost spending the card or its host's
  unlock) or says in `DURING_ONCE_ELSEWHERE` how it is once, a rider of a
  played card included (rules-digest D7); a stale entry fails.
- `per_phase_limits_are_enforced` (`tests/lint.rs`): `Limit::PerPhaseEach` and
  `Limit::PerPhaseEachTarget` sit only on phase-scoped abilities (never card
  modes, minion targets only for `PerPhaseEachTarget`), and every phase-gated
  `Window::AnyImpulse` ability is `limited`.
- `defs_shards_match_primary_card_type` and
  `vampires_shards_match_alphabetical_range` (`tests/lint.rs`): every library
  card definition sits in the `cards/defs/` shard matching `library.rs`
  `types[0]` (A–M / N–Z above 250 cards), and every crypt vampire sits in its
  alphabetical `cards/vampires/` shard (`a_c`–`s_z`), with only synthetic
  templates in `vampires/mod.rs`.
- `immediate_placement_uses_place_now` (`tests/lint.rs`): `plays/effects.rs`
  never calls `place_held`, and deferred `place_held` effects sit only on
  cards whose printed text carries a deferred trigger (`rules-qa 21.1, 47.1`).
- `trifles_match_printed_text`, `usable_by_locked_allows_locked_actor`,
  `enters_play_in_influence_phase_is_gated`,
  `vampire_only_bearer_modifiers_check_vampire`, and
  `enter_combat_targets_require_ready` (`tests/lint.rs`): master
  trifle flags, "Usable by a locked" permissions, influence-phase `EntersPlay`
  riders, vampire-only retainer/equipment bearer modifiers, and
  `EnterCombatWithTarget` rush filters match each definition's printed text
  and readiness rules.
- `circle_requirements_read_angelo_only_on_sanguinus_cards`
  (`tests/rounds_16_25/twda_round17.rs`): a circle requirement's `sanguinus`
  flag is the card's Sanguinus requirement, never on a vampire, and the circle
  readers without the flag sit on Sanguinus cards only (rules-qa 68.1).

**Enforced by play.** The fuzz fixtures (`tests/fuzz.rs`: invariants,
conservation of copies, replay of every 4th seed, each fixture's `covers`
keys taken by random play) and their goldens (`tests/golden/`, DESIGN
§7.3); perft counts (§7.5); `tests/shuffle.rs` (100k-deal 60-card library and
12-card crypt Fisher-Yates chi-squared uniformity, opening-hand frequencies,
90-card intra-deal and cross-seed autocorrelation, Lemire `below()`
uniformity, and per-seat/zone sub-stream isolation); `tests/elision.rs`
(elision is observationally equivalent); `crates/env/tests/obs.rs` and
`bots.rs` (nothing read beyond the legal view); `crates/host/tests/keys.rs`
(no choice offered twice, a key per option); `crates/host/tests/events.rs`
(each decision's view the last one with the events since applied, protocol.md
§9); `crates/host/tests/full_pool.rs` (full-pool sweep dealing all `LIBRARY`
and `CRYPT` cards across 20 5-player games for copy conservation, non-empty
requests, `legal_view` non-leakage, and host event-reducer consistency). A
refactor keeps the goldens and perft green without `GOLDEN_BLESS`; a bless
names the moved seeds and decision ranges.

**Enforced by scripts.** `scripts/rulings_v5.py --check
data/rulings-v5.csv` (every ledger row across all `LIBRARY` + `CRYPT` cards
backed: `test:` / `n/a:`, never `blocked:`); `scripts/window_matrix.py --check
data/window-matrix-reviewed.csv`; the
generators' `--check` (`gen_crypt.py`, `gen_library.py`, `gen_twda.py`);
and the canonical card AST export (`mise run defs-check`:
`cargo run -p zero-vtes-engine --features export --profile ci --example
export_defs -- --check` plus `tests/export.rs` validating every `LIBRARY` and
`CRYPT` entry against `data/defs.schema.json`).

**Still convention** (recurring hazards no check enforces):

- A predicate meaningful on printed text: `holds` and `printed_holds` are
  two evaluators; `slots` checks where a requirement sits, not that both
  agree. Shared readings go through one helper (`ActionCtx::is_hunt` /
  `PrintedCtx::is_hunt`, `ActionCtx::is_employ_action` /
  `PrintedCtx::employ_action`, `GameState::ready_named`).
- An engine-checked requirement (`Slot::Engine`) needs its real check in
  the site its slot names; the slot is declared by hand from the arm that
  reads it.
- `Marker` effects are read by name scans; a new marker needs its reader.
- A new seat number "until …" of another shape than `Seat::timed`
  (a flag, a grant consumed later) is a field with its reset at the line
  the card names, cited with its ruling.
- "Only one" is checked twice by design: a mask from definition data as
  the card is played (`ActorWithout`, `TargetWithout`), a legal no-op as it
  resolves (`holds_its_name`).
- The `Interrupt` pay-or-suffer family (`PayOrBurn`, `BloodOrBurned`,
  `LockOrPay`, …) is one request/apply pair each: factored only once a
  round brings several more, keeping the `Choice` values.
- `host/src/effects.rs` tells an effect to clients where curated (`add`)
  and names every other one, by its family, in its untold arms: no `_` arm,
  so a new `Effect` does not compile until told or listed untold (owner,
  2026-10-25).
- Card-name literals in engine code: four reasons / six entries in
  `CARD_NAMES_ALLOWED` (`crates/engine/tests/lint.rs`: Mithraic ×3, Regent,
  Anarch Convert, Life Boon); any other name or printed number belongs in
  `cards/defs/`.
- Conditions are read live, never snapshotted (`principles.md`): no
  test can see a snapshot that nothing changes yet.
- Own-hand and in-play intercept and stealth strips must be counted by
  `block_can_reach_known` (§6.6), or the network bots never make a live
  attempt, in training and on the server alike
  (`zvtes_policy::reachable_blocks`): no game would show the loss. Full
  `block_can_reach` (including speculative third-party hidden-hand stealth
  strips) also stands for the pruning of the engines before rules-qa 73.8 when
  a record of theirs is read (`Engine::futile_blocks`, `Replay::elided`): a
  change to it moves which windows such a record reads past, and only
  `data/records` checks it.

## 4. Adding a card

1. **Read the rulings first** (`principles.md`): the card's KRCG
   rulings, its rows in `data/rulings-v5.csv`, `../vtes-advanced-rules`,
   `docs/rules-digest.md` (§2 default readings D1–D34 and the card's mechanism
   sections), and `docs/rules-qa.md` for genuinely unsettled readings. The
   design satisfies each ruling.
2. **Find an existing primitive** before adding a variant. Search
   `Effect` by family: the arms of `Effect::family` in `cards/families.rs`
   list every variant of a family together; grep a sibling card's
   definition in `cards/defs/` (sharded by primary `CardType`) for its spelling.
   Search `Requirement` by slot in `cards/slots.rs` (the evaluator the
   position runs). A `Modifier` behind `Effect::Layer` /
   `Effect::ActionLayer` covers most "+n X" text; a timed seat amount is a
   `TimedStat`; a delayed replacement an `Until`. Parameters live in the
   definition, never in which interpreter runs (`CircleBloodMoves {
   equipment }`).
3. **A new variant**: classify it in `Effect::family` / `Requirement::slots`
   with the arm that reads it; implement it in that one interpreter; a
   cost effect gets an `implied_requirement` line; a rider effect is
   handled at its hook's site or in `apply_rider_effect`. A doc of one or
   two lines (§5).
4. **The definition**: printed numbers and names in the definition, not
   engine code; a vampire carries all its text (rules-qa 13.1). The card's
   windows must match `data/window-matrix-reviewed.csv`; a new timing is
   a generator change (`scripts/window_matrix.py`) kept in sync with the
   reviewed matrix. Legal no-ops stay offered; only illegal targets are
   masked (rules-qa 17.4), but for one owner exception: Spiritual
   Guidance and Reality Mirror, offered only where an ash heap card is
   playable (rules-qa 122.215).
5. **Tests**: add modules to the consolidated `crates/engine/tests/` binaries
   (`mechanics/`, `sets/`, `rounds_02_15/`–`rounds_36_37/`, registered in their
   `main.rs`) rather than adding top-level binaries (`docs/operations.md`);
   `tests/common` helpers (`CardInPlay::new`, `never_offered_until` to prove a
   non-offer, `plain` for a vanilla vampire). Window elision affects naive tests
   (docs/hazards.md "Engine tests"). Futile block attempts are offered
   (rules-qa 73.8):
   `pick` and `expect` decline a block window offering only attempts that
   cannot reach the stealth on their way (`futile_blocks`; the window the
   engine elided before), `request` returns it; `decline_futile` passes
   them, `never_reaching_until` proves an attempt cannot reach the stealth.
   A bare fixture's seats (empty library and hand) are offered a
   withdrawal each unlock phase: `expect` and `pick` pass a window
   offering only it on the way (`withdrawal_only`), `request` returns it.
   A test in `tests/rulings.rs` backs a ledger row; regressions go
   elsewhere.
6. **Ledger**: each of the card's rows in `data/rulings-v5.csv` (CRLF)
   gets `test:<fn>` or `n/a:<reason>` (a gap is built, never `blocked:`);
   run the `--check`.
7. **Fuzz**: add the card to a fixture's `slice` and a `covers` key
   (`"play:<card>"`, `"ability:<name>"`, …) for what random play must
   reach; `seeds` one and a half times the seed where the last key first
   appears (DESIGN §7.2; `FUZZ_STATS=<file>` names it). Adding a card
   reshuffles the fixture's games: re-bless with `GOLDEN_BLESS=1`, the
   change explained in the commit. Also diff a `{:#?}` dump of
   `DEFS`/`VAMPIRES` for a refactor.
8. **Unsettled readings**: a genuinely ambiguous point not settled by card
   text, rulebook, KRCG rulings, or `../vtes-advanced-rules` is recorded in a
   new `docs/rules-qa.md` batch (and indexed in `docs/rules-digest.md`); do not
   log obvious card-text or RD-settled readings. An issue met on the way is
   fixed in the change, or, clearly outside its line, goes through the `intake`
   skill (`AGENTS.md`).
9. **Elsewhere**: a new effect is told in `crates/host/src/effects.rs` or
   named in its untold arms (the host does not compile until it is); a new
   `Choice` kind needs its obs slot (§6.21); the checks in `docs/operations.md`
   pass before calling it done.

## 5. Comment policy

Applies to every crate and script. Code comments are limited to:

- (a) the card's printed text on its definition (`cards/defs/`,
  `cards/vampires/`; every vampire quotes all its text, `AGENTS.md`);
- (b) ruling citations on the code they justify. Official Rules Director
  rulings (`LSJ`/`ANK`/`PIB`/`RTR`, including general-principle rulings
  applied across cards such as `ANK 20250121` on `ZeroEffectTrigger` in
  `crates/engine/src/relevance.rs`) and `vtes-advanced-rules` § outrank
  `rules-qa`: cite the RD ruling or spec § first whenever one governs, and
  `rules-qa N.M` only for owner rulings on genuinely unsettled points;
- (c) a one-line "why" (non-local trap) where the code cannot say it.

Card-by-card lists, example card names, and mechanism narration do not
belong in core engine or host code (`crates/engine/src` outside definitions
and `crates/host/src`); grep `cards/defs/` or `cards/vampires/` to find
which cards use a primitive, and keep mechanism explanations in §6 here.
Self-explanatory enum variants, fields, and branches carry no comment at
all; non-obvious vocabulary variants (`Effect`, `Requirement`, `Hook`,
`Modifier`, `Stat`, `Interrupt`) get 1–2 lines stating only non-obvious
semantics and ruling citations, never card-name lists. Enforced mechanically
by `.agents/hooks/comment-lint.py` (`PreToolUse`) and
`core_comments_are_parsimonious` (`tests/lint.rs`).

**Before** (`cards/effect.rs`, `Effect::HostBurnBlood`):

```rust
/// The host of this card in play burns n blood: blood for a vampire,
/// life for an ally, an ally left with no life burned (owner, rules-qa
/// 73.5; `GameState::burn_blood_or_life`). A rider's "blood or life"
/// (Phantasmagoria, Sculpt the Flesh), a vampire's "burns 1 blood"
/// (Marialena, Condemnation: Mute); as an ability's cost (Bowl of
/// Convergence [AUS]) a blood cost, which an ally never pays (advanced
/// rules 5.5.1, `ability_gate`): an ally's own "burn n life" is
/// `HostBurnLife`.
HostBurnBlood(u8),
```

**After:**

```rust
/// Host burns n blood, an ally life (rules-qa 73.5; as a cost never an
/// ally's, adv. 5.5.1).
HostBurnBlood(u8),
```

**Before** (`plays/replace.rs`, `Engine::replace`):

```rust
/// `n` cards that left the seat's hand are replaced now (rulebook
/// "Drawing Cards"; spec §6.8.3: every replacement, whatever took the
/// card out of hand). Each replacement is first offered to the
/// `WouldReplace` riders of the cards the seat controls, `except` the
/// card being replaced itself ("a card other than this card"): Visit
/// from the Capuchin burns a counter instead, its hand size shrinking
/// with it. With an empty library nothing is replaced, so nothing is
/// replaced instead. Beside a draw alternative (Black Market Cache,
/// Shilmulo Tarot) the player picks one treatment per replacement (ANK
/// 20200905), queued in order. The hand is then drawn up.
```

**After** (the mechanism is §6.14):

```rust
/// Replace `n` cards that left `s`'s hand, `except` this card's own
/// rider (spec §6.8.3; ANK 20200905).
```

**Already right** (`plays/mod.rs`, `limit_slot`): an arm with its ruling
and nothing else.

```rust
// Per copy per action (ANK 20221102-2); once each action or referendum
// for this ability, whoever uses it (rules-qa 16.1, 6.6).
Limit::PerAction => (Ledger::Action, source.action_key(ability), 1),
```

## 6. Reference by mechanism

Where each mechanism lives and the modeling calls not obvious from the code or
the rulebook. Per-card behavior lives in `cards/defs/` and `cards/vampires/`,
not here; grep those directories to find card tenants of a primitive.

### 6.1 Crate layout

`crates/engine/src`: `game.rs` (`Engine`, `Flow`, run loop, turn structure,
`public_choice`), `window.rs` (`Rotation<Ordered>`, `Rotation<Polling>`),
`decision.rs` (`Choice`, `WindowLabel`, `ActionKind`), `state.rs` (`GameState`,
`Seat`, `Minion`, `CardInPlay`, `Layer`, `Timed`), `ids.rs`, `agent.rs`,
`control.rs`, `notes.rs`, `profile.rs`, `explain.rs`, `export.rs`,
`relevance.rs` (`OptionRelevance`, `NoiseReason`, `AutoResolveReason`,
`SmartDecision`), `rng.rs` (`GameRng`), `snapshot.rs` (`TurnSnapshot`),
`copies.rs` (`CopyId`, `census`), `contests.rs`, `influence.rs`,
`referendum.rs`, `ousting.rs`, `decks.rs`, `cards/` (`vocab.rs`, `effect.rs`,
`requirement.rs`, `modifier.rs`, `families.rs`, `slots.rs`, `eval.rs`,
`query.rs`, `defs/`, `vampires/`), `plays/` (`mod.rs`, `replace.rs`,
`options.rs`, `announce.rs`, `effects.rs`, `abilities.rs`, `riders.rs`),
`actions/` (`mod.rs`, `ctx.rs`, `declare.rs`, `blocking.rs`, `effects.rs`,
`resolve.rs`, `outcomes.rs`, `options.rs`), `combat/` (`mod.rs`, `side.rs`,
`ctx.rs`, `flow.rs`, `strikes.rs`, `close.rs`, `effects.rs`), `draws/`
(`mod.rs`, `interrupt.rs`, `settle.rs`, `request.rs`, `apply.rs`,
`search.rs`), plus generated `crypt.rs`, `library.rs`, and `twda.rs`.

### 6.2 Run loop and interrupts

`game.rs`, `draws/`.

- `Engine::run` settles pending interrupts and deferred ousts, draws up, drains
  excess blood (`drain_all_excess`), releases hostages, settles hand-size rises,
  and asks `Engine::request`; single-option requests auto-apply (elision,
  DESIGN §4.3). `Engine::elided_passes` records elided lone Passes for replay.
- Hand size is settled live both ways: discard-down whenever `hand_excess > 0`;
  draw-up (`settle_draw_up`) between plays only; hand-size rises draw at once
  (`settle_hand_rises`, spec §6.8.1). `GameState::hand_load` counts hand,
  `held`, `held_in_play`, and mid-resolution `resolving`.
- Mid-resolution choices owed by one seat go into `Engine.interrupts`
  (`draws/interrupt.rs`), served FIFO ahead of `Flow`; `settle.rs` /
  `request.rs` / `apply.rs` dispatch every `Interrupt` variant.

### 6.3 Turn and phases

`game.rs`, `contests.rs`, `influence.rs`, `plays/`.

- Turn order: Unlock → Master → Minion → Influence → Discard, each ending on an
  impulse rotation over other seats (`Flow::Abilities`, `Pending`; rules-qa 3.7,
  7.9).
- Unlock: cards unlock at start unless held (`Minion::skip_unlock`,
  `CardInPlay::skip_unlock`, `Modifier::HostDoesNotUnlock`, `ClanDoesNotUnlock`,
  `CounterInsteadOfUnlock`); `Engine::unlock_released` ensures every hold is
  paid before unlocking (`Children of Osiris`, rules-qa 131.1). Contest upkeep,
  mandatory riders, Edge pool, and abilities order freely before passing;
  phase-end checks (`Anarch Revolt`, `LSJ 20080106`) resolve as the active seat
  passes. The burn option is once per unlock phase (`Seat::burn_option_used`,
  `ANK 20240610`).
- Master: one MPA plus trifles/bonuses; out-of-turn masters consume the next
  MPA (`Seat::out_of_turn`, spec §6.7.1).
- Minion: `Engine::dues` enforces mandatory hunts and mandatory actions before
  phase end; after each action finishes (`Engine::end_action`), a
  between-actions `PhaseImpulse` rotation (`Flow::PhaseRotation { closing:
  false }`, `ANK 20210608`, spec §2.1.3) runs clockwise from the active seat
  (elided when empty) before returning to `Flow::MinionPhase`; passing to end
  the minion phase opens `Enkil Cog` (`closing: true`, rules-qa 49.6).
- Influence: transfers (`influence::transfers_for_turn`, reading `Format`) and
  Sabbat path following (rules-qa 49.7, 129.1).
- Discard: one discard-phase action (plus bonuses) and at most one event per
  phase (`Seat::event_played`, spec §6.8).

### 6.4 Card plays

`plays/`: `PendingPlay`, `PlayCtx`.

- `play_options` enumerates legal hand plays from definitions (windows, actor,
  Discipline/clan/sect/path requirements, targets, limits, affordability with
  potential reductions).
- Flow: `announce_play` → `Flow::PlayTerms` → `Flow::CostTerms` →
  `Flow::AsPlayed` (nested cancel/wake stack; wakes and cancels only, no draws
  until outermost close, rules-qa 2.4, 96.4, 110.1) → `resolve_play`.
- Canceled plays pay no cost unless the canceler charges it; canceled cards
  still count for per-action/turn/game limits (`ANK 20190104`, spec §1.8.3).
- Cards played from ash heap or search (`Spiritual Guidance`, `Reality Mirror`,
  `Blood of the Cobra [QUI]`) follow rules-qa 67.4, 122.215, 131.5.

### 6.5 Actions

`actions/`: `ActionCtx`, `ActionState`, `ActionKind`, `ActionId`.

- Every action enters via `declare_action` (noting `Note::Action` before
  locking the acting minion) and exits via `drop_action`, successful blocks
  note `Note::ActionBlocked` before blocker locking and combat, and `Mask of a
  Thousand Faces` swaps `acting` via `Note::Acting`. `ActionCtx::cause_source`
  attributes burns and effects while `self.action` is taken during resolution
  (`succeed`).
- State sequence: `AsAnnounced` → `BlockLoop` (stealth/intercept and block
  attempts) → `WouldSucceed` (bleeds ≥ 1 and political actions) → resolution
  (`succeed`, `ActionCtx::oust_held` deferring last-pool oust until resolution
  effects finish) → `QueuedCombat` (if any) → `AfterResolution` (unified window
  for post-combat, post-block-resolution, continuations, and after-resolution
  plays; rules-qa 132.1–132.3).
- Fizzle check (`ANK 20210124`, rules-qa 117.3): target-illegal and
  effect-prevented checks run before action cost payment; unpayable costs pay
  as much as possible. Non-bleed `"your prey"` actions re-read `"your prey"` at
  resolution (`Engine::reread_prey_target`, rules-qa 124.42).
- Diablerie of an older vampire asks the master Discipline search before
  diablerie-keyed cards (rules-qa 81.1); general after-resolution plays wait
  until after the blood hunt (rules-qa 88.4).

### 6.6 Block loop

`actions/blocking.rs`.

- Eligibility (`eligible_blockers`) applies the prey/predator/target rule plus
  wideners (`can_attempt_block_anyone`) and live bars (`blocker_barred`, checked
  both at offer time and against an ongoing attempt after action effects).
- Engine offers every legal block attempt including futile ones (rules-qa 73.8);
  `DeclareBlock` stays `Relevant` under `prompt_mode: "smart"`, while
  `Engine::block_can_reach_known` computes own-hand and in-play reachability
  (excluding speculative third-party hidden-hand stealth strips) for bot masking
  (`zvtes_policy::reachable_blocks`) and `Engine::block_can_reach` keeps full
  third-party hidden-hand reachability for `Engine::futile_blocks` and
  pre-`73.8` replay.
- Passing on a short attempt declines further blocks once the rest of the table
  passes without helping it reach stealth (rules-qa 48.3, 82.1); failed
  attempts are not re-offered unchanged (rules-qa 48.6).

### 6.7 Combat

`combat/`: `CombatCtx`, `CombatOrigin`, `Side`, `Step`, `Damage`, `Held`.

- `CombatCtx::origin` (`CombatOrigin::{Block(MinionId), ActionSuccess,
  FollowUp}`) tracks what initiated the current combat separately from the
  `at_resolution` action-lifecycle flag (`LSJ 20050129`, `LSJ 20010814`,
  `ANK 20200115`, `ANK 20200714`): `"resulting combat"` effects and
  block-origin combat requirements (`CombatFromSuccess`, `CombatFromBlock` in
  combat windows, `ActorBlockedThisCombat`, `BlockCombatRound`, `BlocksOlder`,
  `held_at_block`, and block-combat close triggers) apply only to the initial
  `Block` or `ActionSuccess` combat and never to queued/replacement/follow-up
  combats (`Psyche!`, `Blissful Agony`, `Illusions of the Kindred`, `Coordinate
  Attacks`, `Hedonism`, `Hidden Lurker`, slave/stand-in combats), while
  after-resolution block checks (`CombatFromBlock` with `combat: None`,
  `ActorHasBlocked`) still read the action's block state.

- Round steps: `BeforeRange` → `DetermineRange` (alternating maneuvers) →
  `BeforeStrikes` → `ChooseStrike` (acting first, followed by one aim decision,
  rules-qa 62.1) → `BeforeResolution` → strike resolution (combat ends first,
  first strike next, else simultaneous; environmental/retainer damage,
  second-minion strikes, and round drains wait for normal strike resolution
  and are skipped if first strike ends combat, `RTR 19941109`, `TOM 19951216`,
  `PIB 20140324`, `ANK 20200422`, `LSJ 20070509`; dodged strikes resolve
  without damage, spec §4.6.2) → `Prevention` (acting first, then out-of-combat
  preventers; deferred `AimExtraDamage` opens nested prevention only if base
  strike damage survives, shelving base damage first, `LSJ 20070930`,
  `LSJ 20090709`, while `AimStrikePlus` adds pre-prevention) → damage
  application → additional strikes (after first exchange only, spec §4.3.5) →
  `Press` → `EndOfRound` (shared with would-end replacements).
- Ordered combat windows poll all seats via `CombatCtx::ring` (acting,
  defending, then remaining seats clockwise; spec §2.1.1).
- Post-damage marking (`Tracker's Mark`) uses `Side::just_lost` and
  `CombatCtx::marking` (rules-qa 124.235); mid-round combatant swaps
  (`become_combatant`, `Free Fight`) resume at the press step (rules-qa 124.89).
- `"At the end of combat"` currently fires before a queued `Psyche!` combat
  (`LSJ 20020915`; rules-qa 128.1); `"after combat"` waits for
  `ActionState::AfterResolution` (rules-qa 132.1).
- Damage immunity (`Stat::DamageImmuneFromOpponent`) is separate from
  prevention/reduction so `"inflicts"` vs `"successfully inflicted"` stays
  exact (rules-qa 116.138, 116.44).

### 6.8 Referendums

`referendum.rs`: `ReferendumCtx`, `RefKind`, `RefStep`, `Source`, `VoteRecord`,
`TermsState`.

- Terms are chosen stepwise by the caller after action success (never
  targeting, D6); infeasible terms fizzle unpaid (`LSJ 20100129`).
- Political referendums open `ReferendumCtx::pre_vote` (ordered rotation in
  action order for `"before any votes and ballots are cast"` effects), then
  polling (`Rotation<Polling>`) from the caller; blood hunts and auto-pass
  referendums skip `pre_vote` (blood hunts may run inside a suspended combat,
  resuming combat in `after_referendum`).
- Vote sources: vampires (atomic cast), Methuselah ballots (Edge, calling card,
  one burned political card), and prisci ballots (majority grants the 3-vote
  prisci block, unaffected by vote reductions, `ANK 20180307-1`). Per-count
  sources recount live until tally (rules-qa 125.1).

### 6.9 Contests and titles

`contests.rs`, `state.rs`.

- `Contest::{Card, Title, Library}`: contested cards are out of play
  (`present()` false, layers and hosted cards suspended, spec §1.13.3); library
  cards enter contest after entry effects resolve (spec §1.13.2).
- Same-controller self-contest is masked for cards (`controls_unique_copy`),
  never for titles (two vampires under one Methuselah contest a unique title,
  rules-qa 3.1).
- Two-player games (`Format::TwoPlayer`, rules-qa 91.1) keep contested crypt
  cards in play (`Minion::contested_in_play`, 1 pool upkeep, same-vampire
  titles uncontested) while library cards contest normally.

### 6.10 Minions

`state.rs`: `Minion`, `MinionKind::{Vampire, Ally, Imbued, Created, Token,
CryptAlly}`.

- `settle_entries` stamps `entered_at` / `entered_turn` (not on merge or
  control change) and clears `was_contested` once out of play (both `Unhashed`).
- Merging (`merge_partner`) matches by name and advanced flag regardless of
  group (`ANK 20220805-2`), switching to `vampires::MERGED` text.
- Capacity read by another Methuselah goes through `capacity_by` / `younger_by`
  (`Modifier::CapacityToOthers` after `Wormwood`'s ceiling, `LSJ 20051205`).
- Effective titles (`effective_title`) exclude contested, yielded, off-sect,
  and `No Confidence` titles; sect overrides (`Field Training`, `The Red
  Question`) restore the prior sect when removed (rules-qa 104.3).

### 6.11 Cards in play

`state.rs` `CardInPlay`, `cards/`.

- `GameState::set_host` is the single path for moving cards between hosts
  (handling `CountersClearOnNewBearer`). `CardInPlay::controller_override`
  supports stolen hosted non-equipment/non-retainer cards (rules-qa 131.3).
- Hidden choices on cards in play use `Modifier::ChosenHidden` (cleared in
  other seats' `legal_view` and host narration; rules-qa 125.4).
- Riders fire through `fired_riders` / `printed_riders` and re-check
  `rider_fires` before each chosen rider resolves (§2).
- `Engine::burn_without_counters` (`plays/replace.rs`) burns empty
  `BurnSelfWithoutCounters` cards immediately, offering unlocked any-time
  counter-adding location abilities (`Interrupt::MaySaveEmptyLocation`,
  `LSJ 20050105-1`) before location-guard replacement
  (`Interrupt::MayBurnAllyForLocation`, `LSJ 20001121`).

### 6.12 Printed vampire text

`cards/vampires/`: `VampireDef`, `Printed`.

- `crypt.rs` is generated; behavior lives in `VampireDef` keyed by name (plus
  `MERGED` for merged vampires). Every vampire definition carries all printed
  text (rules-qa 13.1).
- Plain stat modifiers are read live via `GameState::printed_mod` (not layers),
  gated by `cards::printing` and `GameState::printable` (widened as crypt cards
  enter play; off in `Engine::bare`). Printed predicates evaluate against
  `PrintedCtx`.

### 6.13 Equipment

`plays/`, `actions/`.

- Equip from hand (+1 stealth, cost at resolution) and equip from another own
  minion (`EquipFrom`, free, no requirement check) both count as equip actions
  (`LSJ 20060222`).
- `GameState::can_hold` enforces unique limits (`"only one vehicle"`, etc.) and
  equipment bars (locquipments are locations once in play, `LSJ 20050315`).
  `GameState::weapon_unusable` bars strikes/abilities and layers of unusable
  weapons (`LSJ 20040608`), and `GameState::equipment_unusable` bars abilities
  and passive benefit layers (`Modifier::is_bearer_benefit()`) of barred
  equipment while keeping drawbacks, restrictions, and non-bearer effects
  active (`LSJ 20050204`, `ANK 20231122`, `RTR 20010711`).

### 6.14 Replacement, hand size, draws, searches

`plays/replace.rs`, `draws/`.

- Hand size is derived live (`GameState::hand_size`); `Seat::held` and
  `Seat::held_in_play` track delayed replacements by `Release` (longest delay
  wins, spec §1.9.2).
- `Engine::replace` offers `Hook::WouldReplace` riders (excluding the card
  itself) before drawing; empty libraries replace nothing (spec §6.8.3).
  Non-delayed card plays resolve their replacement (and any replacement draw
  interrupts) ahead of interrupts queued by the card's own effects
  (`resolve_play`, `PIB 20111208`, spec §1.9.1). Replacements inside
  `CARD_AS_PLAYED` wait until the outermost as-played window closes (rules-qa
  110.1).
- Empty library/crypt searches are masked
  (`every_search_needs_its_zone_not_empty`, rules-qa 122.213); crypt-top draws
  stay offered (`LSJ 20060620`).

### 6.15 Costs and reductions

`plays/announce.rs`, `plays/options.rs`.

- Optional reductions are announced in `Flow::CostTerms` (`PlayCtx::discounts`,
  `CostSource`); `Engine::reduced` orders blood-or-pool discounts before
  blood-only and counter sources (spec §1.7.3).
- Action-only discounts (`GameState::recruit_discount`) apply only to recruit
  actions, not card-driven recruits (`LSJ 20090115-1`). Card rescue surcharges
  apply symmetrically with rescue discounts (rules-qa 131.2).
- Multiple paid Discipline grants ask the payer in play terms (rules-qa 122.85).

### 6.16 Events

`plays/options.rs`, `plays/replace.rs`, `cards/defs/event.rs`.

- One event per discard phase (`Seat::event_played`), once per game table-wide
  (`GameState::once_played`). Global layers (`capacity_ceiling`, `SectFallen`,
  `OnlyMustHunt`, `torpid_surcharge`, `NoGehennaEvents`, `NoBoons`) are read
  live; mandatory discard-phase dues (`Engine::discard_dues`) are read live so
  events played in a discard phase apply that same phase (D10).

### 6.17 Ousts and Life Boon

`ousting.rs`: `Ousting`.

- `oust_batch` ousts immediately (`oust_now`, `ANK 20220210`) unless a seat
  holds a `Window::Ousting` card (`Life Boon`, `Extremis Boon`), in which case
  `Seat::oust_pending` defers the oust (keeping negative pool owed) until
  `Engine::ousting` polls holders ahead of queued interrupts (`asking_queued`),
  then `settle_ousting` / `after_deferred_oust` resolves remaining ousts.
  Atomic multi-step effects finish before a held Boon is asked (rules-qa 118.4).
- Game end and withdrawal follow VEKN Tournament Rules (≥ 2 VP strict majority,
  0.5 VP withdrawal; rules-qa 90.9).

### 6.18 Generated data

`scripts/gen_crypt.py` → `crypt.rs`, `scripts/gen_library.py` → `library.rs`
(both `--check`), from KRCG v5 (`scripts/krcg.py`).

- `window_matrix.pool_order` appends `ADDED_BATCHES` in stable order so
  existing card indices never shift for trained policies.
- Labels (`Weapon`, `Melee`, `Electronic`, `Location`, `Discipline`, `Grapple`,
  `Aim`, `Title`, `Boon`, `Investment`, `Flight`, ally subtypes, etc.) are
  derived mechanically from KRCG text and type lines (melee weapons strictly by
  explicit `"Melee weapon"` wording, rules-qa 127.236).

### 6.19 Decklists

`decks.rs`, `twda.rs` (generated by `scripts/gen_twda.py`).

- Families exposed by `decks::Deck`: `precon` (14 V5 precons), `mini` (14 New
  Blood starters), `anniversary` (reviewed 25th/30th anniversary lists),
  `sabbat` (4 Sabbat V5 path decks), `twda` (18-month TWDA catalog), and `all`.
  `data/two-player.json` (`scripts/two_player.py`) holds the VEKN 2-player
  allowed card list (rules-qa 91.1).

### 6.20 Legacy additions

`cards/defs/`, `cards/vampires/`, `tests/sets/`, `tests/rounds_*`.

- 100% of non-banned VTES cards across all 51 KRCG v5 sets (`1,820` crypt,
  `2,372` library) are defined on the shared primitives in `cards/`; newly
  released sets enter via the `add-cards` skill.

### 6.21 Observations and the legal view

`state.rs` (`GameState::legal_view`), `crates/env`.

- `legal_view(viewer)` replaces hidden identities with `HIDDEN` (stripping
  their `CopyId`), preserving zone sizes and public counters/flags: hides
  libraries/crypts (keeping viewer's own sorted deck contents and any
  `SeesOwnCryptTop` / `SeesOwnLibraryTop` card), hides other hands unless open
  (`hand_visible_to`, `Seat::face_up`), hides uncontrolled crypt identities
  from other seats, and clears `Modifier::ChosenHidden` targets (rules-qa
  125.4).
- Adding a new `Choice`, `WindowLabel`, or `ActionKind` variant requires
  updating `crates/env` observation tables (`tests/obs.rs`, `tests/bots.rs`).

### 6.22 Card copies

`copies.rs`: `CopyId`, `CopyCounter`, `census`.

- Every physical card receives a deterministic `CopyId` at deal time in
  decklist order, carried across zones for client tracking and physical-card
  rules. `CopyId` fields stay `Untracked` (excluded from state hashes and
  observations). `census` verifies copy conservation across every `Place`
  (fuzz invariant).

### 6.23 RNG sub-streams and Unlock-boundary snapshots

`rng.rs`, `snapshot.rs`.

- `GameRng::Streams` uses zero-dep pure-Rust keyed `ChaCha8` sub-streams
  (`library[seat]`, `crypt[seat]`, `effect`) with Lemire exact bounded sampling
  `below(n)` so a rules change on `effect` never shifts seat draws;
  `GameRng::Legacy` retains pre-`2.42.0` single-stream `SplitMix64` for legacy
  record replay.
- `TurnSnapshot` (optional `snapshot = ["dep:serde"]` feature; default crate
  stays zero-dep) captures full state at Turn Unlock boundaries
  (`Engine::enable_checkpoints`, `take_checkpoints`, `from_snapshot`) with
  `#[serde(default)]` for forward-compatible replay recovery.

### 6.24 Option relevance and smart-pass

`relevance.rs`: `OptionRelevance`, `NoiseReason`, `AutoResolveReason`,
`SmartDecision`, `Engine::classify_option`, `Engine::smart_filter`,
`Engine::is_wake_option`.

- The engine still offers every legal move (`rules-qa 17.4`), and classifies
  each option in a `DecisionRequest` into `Relevant`, `Noise(NoiseReason)`, or
  `AutoResolve(AutoResolveReason)` so `crates/host` (`prompt_mode: "smart"`)
  filters out-of-moment noise while keeping every legal `DeclareBlock`
  `Relevant` (bot reachability masking uses `Engine::block_can_reach_known` via
  `zvtes_policy::reachable_blocks`, and optional bot chores stay separate in
  `crates/policy/src/chores.rs` so humans can still forget them).
- `NoiseReason` variants: `NoOp` (`Engine::gains_nothing`, 0-bleed ability
  reductions, and `Choice::ChooseMinion` marking a non-ready/torpid Red List
  minion in `MasterPhase`), `OutOfMomentWake` (card and ability wakes outside
  `wake_moment` for hand plays or `wake_in_action` / `wake_cancels` /
  `wake_plays_in_referendum` / `wake_plays_after` — hand wakes stay `Relevant`
  at `wake_moment` so players can wake to block or cycle at their `block_moment`
  (covering directed targets, prey/predator on undirected actions, and
  cross-table eligible blockers such as `Stat::BlocksAnyVampire`), on short own
  attempts, and on directed bleeds in `ActionBlocksDeclined`, while
  `wake_in_action` probes `after_wake` with an empty library to keep ability
  wakes, non-bleed `ActionBlocksDeclined` wakes, and `ActionState::Open`
  cross-table wakes (when the seat holds a `Requirement::CanAttemptBlockAnyone`
  card such as `Eagle's Sight` or `Falcon's Eye`) relevant whenever waking
  enables a `DeclareBlock` or newly `Relevant` non-wake option including
  cross-table block plays and `ActionWouldBeSuccessful` reactions such as
  `Strix`; `ReactionUnlock` follows `(is_play && wake_moment) || wake_in_action`
  in `ActionBlock` and `ActionBlocksDeclined`, and `ReactionUnlockAttempt` stays
  `Relevant` at `block_moment` for cycling/unlocking), `OutOfMomentAnyTime`
  (`Window::AnyImpulse` abilities and plays outside their natural moments —
  another Methuselah's `Master` `PhaseImpulse` for `Effect::LockTarget` /
  `Effect::ToggleLockTarget` targeting a ready unlocked minion of the active
  seat (`ANK 20210608`), another Methuselah's between-actions `Minion`
  `PhaseImpulse` (`!closing`) for those active-minion locks or
  `Requirement::NoActionUnderway` abilities while the active seat still has a
  ready unlocked minion (`ANK 20210608`, spec §2.1.3), predator's `Discard`
  `PhaseImpulse` for unlimited self-locking recurring resources and
  non-unlocking `NotOwnTurn` hand plays, own `UnlockAbilities` for
  draw/hand-size or cycling, own `MinionPhase`/`MasterPhase` for phase-scoped
  or unlock options, `ActionBlock` for `Effect::LockTarget` /
  `Effect::ToggleLockTarget` locking an unwoken blocker on a matching attempt
  (`LSJ 20010702`), action windows for `ActionUnderway` or minion-unlocking
  options (`wake_moment || wake_in_action` in `ActionBlock`, `wake_in_action`
  in `ActionBlocksDeclined`, `wake_moment` elsewhere), and non-damage-resolution
  combat windows (`CombatBeforeStrikes`, `CombatPress`, `CombatEndOfRound`) for
  `Effect::BloodToTarget` / `Effect::BloodToTargetToStart` targeting a hurt
  combatant — kept whenever another option pauses), `UnneededDenial`
  (pure `AttemptingIntercept(<0)` while `intercept < stealth`, exempting
  side-effect denials such as `Command` / `Siren's Lure`; pure stealth
  reduction via `ReduceStealth`, `ReduceStealthToZero`, or `ActionStealthMinus`
  — exempting side-effect modes such as `Scobax` `[STR]` / `Divine Image` and
  `AsAnnounced` plays such as `Car Bomb` — once blocks are declined, outside
  `block_moment` while open, or during an attempt already meeting stealth),
  `UnneededIntercept` (`Effect::TargetBurnsBloodForIntercept` abilities in
  `ActionDuring` / `ReactionDuringAction` outside a short
  `ActionState::Attempt(x)` targeting `x` with spendable blood beyond existing
  grants), `UnmatchedAttempt` (acting-seat options during a short block attempt
  except side-effect denials, `rules-qa 82.1`), `EarlyBleedReduction` (pure
  non-cycling bleed-reduction abilities before `ActionBlocksDeclined`, keeping
  hand plays and discard-cycling abilities relevant during `ActionBlock` and at
  0 bleed in `ActionBlocksDeclined` for cycling), and `EarlyCombatEffect`
  (`CombatUntimed` / `CombatBeforeResolution` aggravation and anti-aggravated
  options before `CombatStep::BeforeResolution` — keeping anti-aggravated
  options relevant in `BeforeRange` when pre-range aggravated damage is staged
  via `CombatCtx::side_takes_pre_range_aggravated` — showing hand cards once at
  `BeforeResolution` for cycling and in-play anti-aggravated abilities only when
  aggravated damage is incoming via `CombatCtx::side_takes_aggravated`).
- `AutoResolveReason::ZeroEffectTrigger`: generic clone-probe on mandatory
  phase `Choice::ResolveRider` / `Choice::ResolvePrinted` options
  (`UnlockAbilities`, `DiscardPhase`, `MasterPhase`, `MinionPhase`,
  `InfluenceTransfers`) with redacted libraries and crypts (`Pile::redact`,
  preserving pile lengths so hidden identities never leak while draws/mills
  still mutate state), classifying a trigger as zero-effect when applying it
  and settling interrupts produces no interrupt, ousting, burn order, flow
  transition, note, or `GameState` change aside from clearing that pending
  trigger (`ANK 20250121`; `spec §1.1.2`; `rules-qa 17.4`).
  `Engine::smart_filter` returns `SmartDecision::AutoTake` on an `AutoResolve`
  trigger or when filtering leaves `Choice::Pass` alone, and
  `SmartDecision::Ask(shown)` otherwise.

### 6.25 Public clarity diagnostics (`explain.rs`)

Read-only public diagnostics surfaced through `crates/host` and `crates/api`
(`docs/protocol.md` §8 *Guidance vs. Advantage*; zero hidden-zone leakage):

- **Unplayable hand-card and in-play ability reasons**
  (`Engine::explain_unplayable_card`, `Engine::explain_unplayable_for_actor`,
  `Engine::explain_in_play_card`, `Engine::explain_in_play_minion`): given a
  `DecisionRequest`, classifies why a hand card (globally or for a specific
  staged candidate minion) or an own in-play card/minion ability timed in the
  current window cannot be used (`UnplayableKind` + optional `ExpectedTiming`,
  structured `UnplayableCond`, public bar/copy source card, tag `detail`, or
  numeric `n`) by calling the shared engine evaluators directly —
  `Engine::play_windows_for`, `Engine::ability_windows_for`,
  `ReferendumDef::infeasible_reason`, `play_target_terms_reject`, the
  structured `Result<(), GateReject>` mode/actor gates in `plays/options.rs`,
  `mode_req_holds`, and `ability_gate_check` / `ability_valid_targets` in
  `plays/abilities.rs` (ordering shallower missing actor traits ahead of
  downstream referendum/term failures). `crates/host` (`describe::unplayable`,
  `describe::unplayable_by_actor`, `describe::unplayable_in_play`) checks
  `HiddenBySmartPass` first when Smart Pass hid a low-impact legal option, then
  falls back to `explain.rs`.
- **Source-attributed stat breakdowns** (`bleed_breakdown`,
  `stealth_breakdown`, `intercept_breakdown`, `strike_breakdown`): delegate
  directly to zero-overhead `StatSink`-parameterized collectors in
  `ActionCtx` (`collect_bleed`, `collect_stealth`, `collect_intercept`) and
  `CombatCtx` (`collect_strike_told`) so emitted `StatTerm` lists share the
  exact live evaluation math and sum identically to `ActionCtx::bleed_amount`,
  `ActionCtx::stealth`, `ActionCtx::intercept_of`, and
  `CombatCtx::strike_told`.
- **Active public effects** (`Engine::active_effects`): collects live public
  table, seat, minion, action, and combat restrictions, timed modifiers, turn
  order reversal, barred cards, and lasting `effect_only` / Event / Gehenna
  cards in play into `TableView.active_effects` (synced on change by
  `EventKind::ActiveEffects`).
