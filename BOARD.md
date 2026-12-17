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

- **Replace played cards before resolving their effect interrupts (Ashur Tablets + sibling audit)**: in `crates/engine/src/plays/effects.rs`, ensure a played non-delayed card's replacement draw resolves before any controller `Interrupt` pushed by its own effects (fixing the bug where `Effect::AshurTablets` queues `Interrupt::AshurPicks` before `replace_played`, causing `draws_interrupt(s)` to push `DrawUp` behind `AshurPicks` in violation of `PIB 20111208`), and audit all sibling effects in `plays/effects.rs` that push controller interrupts before `replace_played` (`LibraryToHand`, `SearchOnto`, `PutInPlaySearch`, `BaseSearch`, `StoreOwnHand`, `LookedToHand`, `DiscardChosen`, `MastersFromHand`, `AllySearch`, `CryptSearch`, `RemoveFromAsh`, `DrawRise`, etc.). Done when `Ashur Tablets` and audited sibling tests verify replacement happens before resolution interrupts (including with draw alternatives), and `mise run test`, `mise run lint-check`, and `mise run fuzz-quick` pass. Docs: `docs/engine.md` (if replacement ordering notes change), `data/rulings-v5.csv` (if ruling links change).
- **Relax Smart Pass `EarlyBleedReduction` for bleed-reduction hand plays**: in `crates/engine/src/relevance.rs`, stop classifying pure bleed-reduction cards played from hand (`is_play == true`, e.g. *Protected District*, *Telepathic Counter*) as `NoiseReason::EarlyBleedReduction` during `ActionState::Open | ActionState::Attempt(_)` so players can cycle or reduce a bleed before declining to block while keeping `EarlyBleedReduction` for non-cycling in-play abilities. Done when `crates/engine/tests/mechanics/relevance.rs` covers hand-card vs. in-play-ability bleed reduction before blocks are declined, and `mise run test` and `mise run lint-check` pass. Docs: `docs/engine.md`.
- **Fix `zvtes-web` decision and search UX bugs (Learjet draw CTA, multi-zone `take_from`, Form of Mist `continue_action`, Ashur Tablets step cue, attachment counter badge)**: (1) surface `draw_library` in `StagePanel` alongside the Library pile click so optional extra draws (*Learjet* and siblings) have a clear "Draw" button next to "Draw no more"; (2) clearly group/badge Hand vs. Library (and other zones) on multi-zone `take_from` searches in `SearchOverlay` and include zone in `describeOption` (*Antonio d'Erlette* and siblings); (3) make `continue_action` in `action_after_resolution` unmistakable (prompt and button wording showing blood cost / stealth rather than reading as an already-ended blocked action); (4) add a clear step badge/indicator in `SearchOverlay` distinguishing `ashur_picks` pick 1 (to hand) from remaining picks (shuffle into library); and (5) position `.live-counters` on tucked `MinionStack` attachments inside the exposed top strip so attachment counters stay readable without hover, localized across all five locales. Done when `web/tests/` cover all five cases and 5-locale parity, and `mise run web-check` and `mise run web-test` pass. Docs: `docs/web-ui.md`.
- **Zero VTES interface tour and contextual VTES rules guide (`web/`)**: add two independent, cleanly toggleable/resettable client-side tutorials under a compact `?` menu on the Front Door and right-rail footer (persisted in `localStorage`, zero chrome when off, with a quiet dismissible first-visit prompt offering Interface tour on and VTES rules guide opt-in): (1) a once-only spotlight **Interface tour** pausing pacing while active and explaining Front Door setup plus tabletop seating, pool/zone badges/Edge, lanes, Hand dock & rim colors, Loupe/hover hint/`Z` zoom, Log/Stage, and `Pass`/`Undo`/`Smart pass`, and (2) an opt-in once-per-concept **VTES rules guide** driven purely by live `TableView`/`Decision`/`Event` state (general VTES phases, Predator/Prey/VP, transfers, bleed, stealth/intercept/block, combat, torpor, politics — strictly honoring Quiet Optionality and Guidance vs. Advantage with zero move advice or trigger nudges) plus a `?` Quick Reference drawer and optional 1-click V5 Precon beginner table preset, localized across all five `web/` locales. Done when unit tests cover trigger-once/toggle/reset/all-5-locale i18n parity, `mise run web-check` and `mise run web-test` pass, and desktop `1366x768` layout stays unclipped. Docs: `docs/web-ui.md`.
- **Adjustable bot playback speed in `zvtes-web`**: add a compact, persisted (`localStorage`) playback speed control (e.g. Fast / Normal / Slow multiplier) scaling opponent pacing delays and ensuring a brief readable beat on 0-decision blocks/combats involving the human seat, localized across all five locales. Done when unit tests cover speed scaling, persistence, and 5-locale parity, and `mise run web-check` and `mise run web-test` pass. Docs: `docs/web-ui.md`.
