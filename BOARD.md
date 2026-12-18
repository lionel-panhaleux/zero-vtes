# Board

A list designed to shrink. **The goal is zero.** Completion is deletion — there
is no closed state, no archive; git history is the record and `git blame` knows
a line's age.

**Order is priority.** Ranking rules, applied top to bottom when two unrelated
lines compete:

1. player-reported defects and wrong card or rule behavior
2. engine, replay, and protocol correctness
3. blocking work, Stage 1 architecture, and useful refactorings
4. bot strength and evaluation
5. polish and new platform or developer capability

**Hard limit: 15 lines.** Adding a sixteenth forces a drop or a promotion to
the docs. **No waiting state**: work that waits on a date, recurs, or waits on
an outside trigger sits in [WATCH.md](WATCH.md), and returns through `/intake`
when its trigger fires.

**Every line must be completable** — if "done" cannot be stated, it is a
subject: promote it to a [docs](docs/index.md) page and delete the line.
Context lives in the docs; asks live here. Bulky context for an in-flight line
goes in `board/<slug>.md`, deleted with the line.

Board changes ride the commit that earns them.

- **Make `Pillars Fall` post-combat placement optional (`PutOnActorIfOpposingNotReadyAfterCombat` + sibling audit)**: offer the controller a choice to place or decline *Pillars Fall* in `combat/close.rs:972` (`"you can put this card on this acting vampire"` — `rules-qa 47.1` governs physical-card placement, not optionality), audit all sibling conditional-placement effects (`PutOnActorIfBleedSuccessful`, `PutOnActorIfNoBlock`, `PutOnActorIfHuntSuccessful`, `PutOnActingIfBlocks`) so `"you can/may put"` cards offer decline while mandatory ones stay automatic, and verify `host`/`web` prompt rendering (all five locales if touched). Done when engine tests cover both attaching and declining *Pillars Fall* and audited siblings, and `mise run test` and `mise run lint-check` pass. Docs: `docs/rules-digest.md`, `docs/web-ui.md` (if `web/` prompt handling changes; else none).
- **Recognize `EquipNamed` equip-from-hand actions in `PlainEquipFromHandOncePerTurn` (`The British Museum, London` + `Children of Stone` sibling audit)**: update `Requirement::PlainEquipFromHandOncePerTurn` in `crates/engine/src/cards/eval.rs:1801` so actions that equip from hand via `Effect::EquipNamed` (`a.is_equip_action(st)` + `st.equipped_named`, e.g. *Children of Stone* `[tha]` equipping *Cooler*) qualify for *The British Museum, London*'s once-per-turn unlock when the equipped card is non-electronic/non-vehicle/non-weapon, and audit all sibling `ActionKind::Equip` / `equipped_named` / `PlainEquipDiscount` checks. Done when engine tests cover *Children of Stone* + *The British Museum, London* (plain vs. excluded equipment) and audited siblings, and `mise run test` and `mise run lint-check` pass. Docs: none.
- **Add Smart Pass natural moment for `Angel of Berlin` equip mode (and sibling out-of-turn `AnyImpulse` plays)**: in `crates/engine/src/relevance.rs` (`any_time_moment`), treat *Angel of Berlin*'s `EquipNamed` mode (and any audited sibling `Window::AnyImpulse` + `NotOwnTurn` hand plays that lack a `locks_self` permanent trigger) as relevant at a natural `PhaseImpulse` (e.g. end of predator's discard phase) so Smart Pass does not skip them when no blockable actions occur. Done when `crates/engine/tests/mechanics/relevance.rs` covers *Angel of Berlin* equip without blockable actions and audited siblings, and `mise run test` and `mise run lint-check` pass. Docs: `docs/engine.md`.
- **Fix `zvtes-web` stored-card, targeted-ability, `+X` popover, combat-strike, and ash-heap Conviction UX bugs**: (1) surface `stored` cards from `InPlayView`/`MinionView` (quiet count badge, Loupe summary, and clickable `ZonePopover` inspection respecting face-down visibility) for *Storage Annex*, *Shilmulo Tarot*, *The Erciyes Fragments*, and *Hukros*; (2) include card-targeted `use_ability` modes in `isMinionActionMenu`'s `menuPillOptions` (`web/src/lib/game/interaction.ts:3245`) so clicking *Barachiel*, *ECTU Operative*, and sibling minions displays their printed actions alongside direct target-click shortcuts; (3) render `locked`, `counters`, `vandal`, and `contested` indicators on cards inside `ZonePopover.svelte`'s `+X` attachments view; (4) include self-hosted weapon-targeted combat strike abilities (*Strike with Conviction*) in `getCombatDirectChoices` (`interaction.ts:4284`); and (5) add a quiet usable rim on the Ash Heap pile in `HandDock.svelte` and allow clicking playable ash-heap cards (e.g. Convictions) inside `ZonePopover.svelte` (honoring `docs/web-ui.md` §2 Quiet Optionality — no auto-popup), localized across all five locales. Done when `web/tests/` cover all five fixes and 5-locale parity, and `mise run web-check` and `mise run web-test` pass. Docs: `docs/web-ui.md`.
- **Make `zvtes_env::politics` vote evaluation table-aware (`prey`/`predator` net stake) and cover `BloodHunt` + missing `RefEffect`s**: update `seat_favor` in `crates/env/src/politics.rs:602` to weigh net `stake` across `me`, `prey(me)`, and `predator(me)` (leaving genuinely close self-vs-prey trade-offs open to the policy while stopping bots from voting against cross-table *KRC*/*Parity Shift*/*Banishment* hurting their prey or forcing `favor = true` when a small self-gain feeds larger prey bloat, keeping `polices_table` and `kingmaking_oust` intact), and audit `RefKind::BloodHunt` plus all `RefEffect` variants in `crates/engine/src/cards/vocab.rs` (`BurnPerMinion`, `BurnChosen`, `CallerTitle`, `AnarchSalon`, `CallerGainsPool`, `PoolPerReadySect`, `ChosenBurnOthersGain`, etc.) so high-frequency referendums no longer fall through `stake()` to `None`. Done when `crates/env/tests/default_politics.rs` covers prey-bloat opposition, cross-table prey-harm support, `BloodHunt`, and audited `RefEffect`s, and `mise run test` and `mise run lint-check` pass. Docs: `docs/bot-v2.md`, `DESIGN.md`.
- **Allow manual hand card reordering in `zvtes-web`**: let players drag cards horizontally within `HandDock.svelte` to reorder their hand (keeping client-local copy/slot order stable across draws, plays, and discards without interfering with drag-to-play onto board targets or seats). Done when `web/tests/` cover reordering and hand-diff reconciliation, and `mise run web-check` and `mise run web-test` pass. Docs: `docs/web-ui.md`.
