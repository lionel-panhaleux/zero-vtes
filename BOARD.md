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

- **Expose live `sect` on `MinionView` and ability-called `ReferendumView.card` in `crates/api` + `crates/host`**: `MinionView` omits live `sect` / `sect_override` (`7f66d2d63166467c` `dec=118`: `Anarch Convert` turning `Nakhthorheb` Anarch leaves no marker for clients), and `ReferendumView.card` in `crates/host/src/view.rs` only reads `action.card` (leaving `null` for ability-called political actions like `Fee Stake: Corte`, `7f66d2d63166467c` `dec=377`); expose live `sect` on `MinionView`, fall back `ReferendumView.card` to `action.source` on non-blood-hunt political actions, regenerate `schema.json`/`openapi.json`/`protocol.ts`, and render live gained-sect badges in `web/`. Done when protocol schemas/TS types are regenerated, host + web tests cover gained `Anarch` sect and `Fee Stake` referendum card, and `mise run test` passes. Docs: `docs/protocol.md`, `docs/web-ui.md`.
- **Prune redundant tests across Rust and Python to bring the full test loop under 1 minute (excluding build time) and review before slow gates**: audit all test layers (`crates/engine/tests/` 78 binaries / 239k LOC / 7,135 tests, `crates/host/tests/`, `train/tests/` 45 PPO tests taking ~7.5 min, `sdk/ts/tests/` 11s rate-limit wait) and evict low-signal, duplicate-coverage, and low-regression-risk tests across both Rust and Python (consolidating `crates/engine/tests/` binaries and repointing `data/rulings-v5.csv` where a surviving test already covers a ruling, while preserving genuine regression, boundary, and invariant coverage), and update `.agents/skills/{ship,engine-review}/SKILL.md` so fast targeted checks run before `reviewer` and the full gate runs once after approval. Done when the full `mise run test` execution time (excluding compilation) is under 1 minute, `scripts/rulings_v5.py --check` and all invariant suites pass with zero lost regression coverage, and `ship`/`engine-review` skills reflect the review-first workflow. Docs: `docs/operations.md`, `docs/engine.md`, `.agents/skills/ship/SKILL.md`, `.agents/skills/engine-review/SKILL.md`.
- **Enforce comment parsimony mechanically and prune card-by-card comments in core Rust**: codify in `AGENTS.md` and `docs/engine.md` §5 that Rules Director rulings (`LSJ`/`ANK`/`PIB`/`RTR`, including general-principle rulings like `ANK 20250121` on `Dragonbound` in `crates/host/src/session.rs`) outrank `rules-qa` and that card-by-card lists/narration do not belong in core engine/host code; add a mechanical hook/lint check (`.agents/hooks.json` and/or `crates/engine/tests/lint.rs`) guarding against comment proliferation outside card definitions; run a `mass-edit` pass to strip non-trap card-by-card comments across `crates/engine/src` (non-def core, currently 21.3k comment lines / 18.4%) and `crates/host/src` and restore `ANK 20250121` on `Dragonbound`. Done when the comment lint/hook blocks new card-by-card/narration bloat, core comment lines drop materially with zero lost trap/ruling citations, and `mise run test` passes. Docs: `AGENTS.md`, `docs/engine.md`.
- **Prune redundant `docs/rules-qa.md` entries, audit contradictions against primary rulings, and compact `docs/rules-digest.md` and `docs/engine.md`**: evict `rules-qa.md` items (owner rulings and settled readings alike) that merely restate what card text, rulebook, KRCG rulings, `../vtes-advanced-rules`, or `primogen` already answer with high certainty, keeping only items that settle genuinely ambiguous points or meaningfully speed up engine comprehension; surface any `rules-qa` item that contradicts card text + official rulings for owner reconsideration; replace code citations to evicted items with the underlying RD ruling / `vtes-advanced-rules` § (or drop redundant ones); compact `rules-digest.md` and `docs/engine.md` §6 into concise mechanism references without per-card logs and update `scripts/digest_index.py` and `AGENTS.md`. Done when `rules-qa.md` + `rules-digest.md` + `engine.md` shrink substantially under the new retention bar, any ruling contradictions are escalated to the owner, zero dangling `rules-qa` citations remain, and `scripts/digest_index.py --check`, `scripts/harness.py stale main`, and `mise run test` pass. Docs: `docs/rules-qa.md`, `docs/rules-digest.md`, `docs/engine.md`, `AGENTS.md`.
- **Stop the network bot from self-ousting on `Business Pressure`**: in `2fc8723f5db336c4` (`dec=147–181`), bot seats spammed `CastCardVote { favor: true }` during `PoolForVotesRound` on an already-passing vote until self-ousting; add margin/pool-burn awareness (in Bot v2 training or `crates/bot` inference). Done when replay evaluation on `2fc8723f5db336c4` confirms bots pass instead of burning pool on an already-decided vote or self-ousting, and `mise run test` passes. Docs: `docs/bot-v2.md` or none.
