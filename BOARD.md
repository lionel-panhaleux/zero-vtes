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

- **Open a between-actions impulse rotation during minion phase (*Heidelberg Castle, Germany* and siblings; `ANK 20210608`)**: after an action finishes in `Engine::end_action`, rotate `WindowLabel::PhaseImpulse` (`Window::AnyImpulse`, elided when empty) before the active Methuselah declares a next action per `ANK 20210608` and `vtes-advanced-rules §2.1.3`, audit sibling `AnyImpulse` / `NoActionUnderway` cards (*Heidelberg Castle*, *The Louvre*, *Dreams of the Sphinx*, *The Coven*, etc.) and `relevance.rs::any_time_moment` for Smart Pass handling on another player's turn, and verify existing game replays via `Pass`-imputation. Done when tests prove non-active seats can use *Heidelberg Castle* and *The Louvre* strictly between Action 1 and Action 2 on another Methuselah's turn while empty rotations elide cleanly, and `mise run test`, `mise run lint-check`, and `mise run stale` pass. Docs: `docs/engine.md`, `docs/rules-digest.md`, `docs/rules-qa.md`, `docs/protocol.md`.
- **Fix split-mode discipline blood discounts (*The Path of Paradox*, *Karavalanisha Vrana*, and siblings)**: map play mode through `cards::library_mode` in `GameState::unconditional_cost_off` so `ClanDisciplineBloodOff` and `HostDisciplineBloodOff` read the played printed line's discipline tags on multi-mode cards (*Fata Morgana*, *Sensory Deprivation*, *Mirror's Visage*, and non-identity `lines` cards); audit every printed-mode index and cost-reduction reader across engine/host/env and add a lint guard against raw `lib.modes` indexing. Done when regression tests cover both clan and host discipline discounts on split-mode cards (including `mode >= lib.modes.len()` and `lines[mode] != mode`), the lint check catches raw indexing, and `mise run test`, `mise run lint-check`, and `mise run stale` pass. Docs: none (restores existing spec §1.12.2 discount behavior with no rule, protocol, or UI change).
- **Render the official KRCG advanced icon on advanced vampire cards**: replace the literal `ADV` text badge on advanced vampires in `@krcg/vtes-card` with the official KRCG `adv` SVG icon styled for legibility across full and miniature card titles while preserving title auto-fit, audit sibling KRCG card-face symbol icons (`burn`, `merged`, `directed`, `flight`) for contrast or text stand-ins, and rebuild the card package for `web/`. Done when card-package tests verify advanced vampires render the `adv` SVG icon instead of literal `ADV` text and `mise run card-check`, `mise run card-test`, `mise run card-build`, `mise run web-check`, `mise run web-test`, `mise run web-build`, and `mise run lint-check` pass. Docs: `docs/web-ui.md`.
- **Remove the status and Unpin bar below the decklist preview Loupe**: drop the redundant `.loupe-bar` caption and `Unpin` button beneath the card Loupe in `DeckListPreview.svelte` (used on both the Front Door and Deck Picker modal) while keeping hover preview and click-to-pin/unpin on card rows, prune the orphaned `deck.preview.{hoverOrPin,previewingPinned,unpin}` keys across all five locales, and check sibling preview surfaces for similar redundant captions. Done when `.loupe-bar` and the three orphaned locale keys are gone, pin/unpin behavior stays covered by `web/tests/`, and `mise run web-check`, `mise run web-test`, `mise run web-build`, and `mise run lint-check` pass. Docs: none (already matches `docs/web-ui.md` §2 anti-clutter and §6 hover/click-pin spec).
- **Mute own-permanent pure-burn actions on the tabletop (*Wasserschloss Anif, Austria* and siblings)**: in `web/src/lib/game/interaction.ts`, render viewer-controlled permanents whose only offered `use_ability` is a pure self-burn (`burn` with no positive gain) with the muted `--rim-low-impact` rim and stage a confirmation pill instead of 1-click auto-submitting while keeping the move legal in both `smart` and `all` modes; audit sibling `"Any minion can burn this card"` permanents so beneficial self-burns (*Wider View*) and opponent-controlled cards (*Pentex(TM) Subversion*, *Creeping Sabotage*) keep their bright usable rim. Done when `web/tests/` covers own pure-burn, own beneficial burn, and opponent-card burn cases and `mise run web-check`, `mise run web-test`, `mise run web-build`, and `mise run lint-check` pass. Docs: `docs/web-ui.md`.
- **Add anonymous per-report operator replies to player feedback (additive protocol `3.19.0`)**: return a random 128-bit per-report `receipt` token on `Event::Noted` (no accounts or cross-game user IDs), persist operator replies outside `game_entries` via `POST /admin/feedback/{id}/reply` (and include feedback IDs and reply state in `GET /admin/feedback`), expose batch lookup `POST /feedback/replies` (request body so tokens stay out of access logs), wrap it in `sdk/ts`, add `mise run feedback-reply` (and show reply/triage state in `mise run feedback`), and display unread replies in `zvtes-web` strictly as a compact dismissible Front Door notice (zero chrome when none exist, all 5 locales). Done when `schema_compat.py --check` and `gen_ts.py --check` pass for `3.19.0`, server (file + Postgres), `sdk/ts`, and `web/tests/` cover receipt issuance, reply posting, batch lookup, and Front Door dismissal, and `mise run test`, `mise run lint-check`, and `mise run stale` pass. Docs: `docs/protocol.md`, `crates/api/CHANGELOG.md`, `docs/web-ui.md`, `docs/operations.md`, `.agents/skills/intake/SKILL.md`.
