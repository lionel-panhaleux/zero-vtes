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

- **Fix mid-resolution replacement under delayed replacement (`dec7a1268685efaf` dec 579)**: Prevent `Effect::EquipNamed` (and any sibling mid-resolution `replace`/`draw_up` effects audited across `crates/engine/src/plays/` under `Blood Weakens`, `Meddling of Samedi`, and `Until::*` delayed replacements) from drawing for the still-resolving card before its own replacement is held; Done when regression tests for `Blood Weakens` + `Disguised Weapon` and audited siblings pass under `mise run test` and `mise run fuzz-quick`. Docs: none.
- **Fix `zvtes-web` playtest defects and right-column order (`3d80ecb9204cfe07` dec 165, `f74be81307b73cab` dec 273, 372 & 637, `dec7a1268685efaf` dec 76)**: Make `burn_pool` on per-counter riders (`PoolOrBloodPerCounter` and siblings) batch-send `burn_pool` for all `N` remaining counters in `zvtes-web` so `"Burn N pool"` does what it says (stopping if the rider window ends), log non-hidden effect-resolution choices (`discard`, `use_ability`, `pay_to_cancel`, etc.) in `web/src/lib/game/log.ts`, prioritize `resolveLimboCard` over action/source during `card_as_played` in Stage and Loupe, fix the spurious `Cold War` hand highlight at `action_blocks_declined`, and flip the right column in `RightColumn.svelte` to `Loupe / Log / Stage / Pass`; Done when Vitest unit tests cover the four behavioral fixes, `docs/web-ui.md` §5 and `docs/roadmap.md` reflect the new column order, and `mise run test` is clean. Docs: `docs/web-ui.md`, `docs/roadmap.md`.
- **Fix `zvtes-web` `move_between` prompts and non-hand `play` presentation (`4610daf7d2731691` dec 207, `59aa1d5738b0928f` dec 262)**: Add `move_between` handling to `formatPurposePrompt`, `formatSetXOption` (`0 blood` / `N blood`, noting equipment/retainers follow), and `formatPurposePassOption` (`Move nothing more`) in `web/src/lib/game/interaction.ts` (covering `Heidelberg Castle, Germany`, `Communal Haven: Cathedral`, and auditing any sibling `Purpose` falling through to raw `X = N`), present pure non-hand `play` decisions (`Spiritual Guidance`, `Reality Mirror`, `library_play_due` where all non-pass options have `zone !== 'hand'`) explicitly in an ash/library card chooser with card art and discipline/mode pills (and surface mixed-window non-hand `play` options in Stage instead of hiding them behind `actor`), and populate `OptionView.zone = Zone::Library` for `LIBRARY_PLAY` in `crates/host/src/describe.rs`; Done when Vitest tests cover `move_between` and non-hand `play` decisions, a host test covers `LIBRARY_PLAY` `zone`, and `mise run test` is clean. Docs: none.
- **Display Priscus ballots clearly and fix live referendum tally (`b1268dd2eec71817` dec 63)**: Switch `ReferendumView.votes_for`/`votes_against` in `crates/host/src/view.rs` to `r.tally(&e.state)` (including the 3-vote Prisci block, doubled votes, ignored/corrupted casts, and coalition withdrawals), add additive Prisci ballot fields (`ReferendumView.ballots_for`/`ballots_against`, `Vote.ballots`, `VoteTotals.ballots_favor`/`ballots_against` — offering `Decision.votes` even for a 0-vote Priscus or untitled vampire with printed ballots) with a minor protocol bump (`3.10.0`), and surface vote + Priscus ballot counts and the Prisci sub-referendum tally (`+3` block) in `zvtes-web` (`StagePanel.svelte`, `interaction.ts`, and `log.ts`) while auditing sibling vote options and modifiers (`cast_votes`, `cast_card_vote`, `cast_edge`, `cast_granted_votes`, Business Pressure, `Igoli's Loyalty`, and untitled printed ballots); Done when host tests cover `ReferendumView` tally/ballots and `VoteTotals` for Prisci and audited siblings, Vitest tests cover the `zvtes-web` display and log formatting, and `mise run schema-check` and `mise run test` are clean. Docs: `docs/protocol.md`, `CHANGELOG.md`, `docs/web-ui.md`.
- **Show interactive decklist preview and card Loupe in the `zvtes-web` deck chooser**: Add a read-only decklist preview (Crypt with capacity/counts and Library grouped by card type with copy counts) alongside an interactive `Card.svelte` Loupe preview (hover to preview, click to pin) to `FrontDoor.svelte` (covering `Precons`, `Teach the Bot`, and `Deckbuilder Link` cached lists) and `DeckPickerModal.svelte` (previewing a highlighted opponent deck before confirming), built on a shared `DeckListPreview.svelte` component and pure grouping/sorting helpers in `web/src/lib/game/decks.ts` fitting the `1366x768+` desktop floor; Done when Vitest tests cover decklist grouping/sorting and counts, `mise run web-check`, `mise run web-build`, and `mise run test` are clean, and `docs/web-ui.md` §6 documents the preview. Docs: `docs/web-ui.md`.
