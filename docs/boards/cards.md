# Cards board

Goal: every card in the pool (roadmap objective B), added in a loop where
the owner rules only on readings likely to be wrong. Skill: `add-cards`.
Docs: `docs/engine.md` (§2–5, the reference by mechanism),
`docs/rules-digest.md`, `docs/rules-qa.md`, `data/rulings-v5.csv`,
`data/window-matrix-reviewed.csv`. This board holds the card definitions,
their readings and the ledger; a rulebook mechanism no card carries is on
the engine board.

Pool (`scripts/coverage.py`, KRCG `vtes.json` and `twda.json` of 2026-11-28; 2
crypt and 18 library cards banned, out of scope, owner 2026-10-14): crypt 1,820
of 1,820 (100%), library 2,359 of 2,372 (99.5%); 50 of 51 sets complete (KRCG's
v5 sets: every promo in one "Promo" set, 146 of 159), the 1994–2000 sets and
Print on Demand the last in (round 36). TWDA decks in the pool 3,938 of 4,709,
kept 806; recent (2025+) 636 of 644 in the pool, kept 95. Demand (the server's
counts to 2026-11-12): 150 ids asked, 50 cards then not in the pool, none asked
more than 3 times (Nangila Were, Palace Hunting Ground, both in since round 32);
299999 (asked 61 times) is a client's placeholder, no card. VEKN's two-player
allowed list all in the pool (round 20).

A shrinking list (CLAUDE.md "Harness"; the milestone tokens: roadmap
"Milestones"). Order (owner, 2026-10-15: "you're supposed to add cards"): wrong
behaviour in cards already defined first (beta games meet them), then a round of
cards, then one review line before the next round; the cleanup lines ride with
the rounds that meet their cards (the ship skill's scope rule). Rounds go set by
set, the TWDA analysis no longer choosing the cards (owner, 2026-10-30); the
lines below group the incomplete sets, newest first, a set's reprint with it,
promo-only cards last (owner, 2026-11-09: "We aim to add all the cards
ultimately. Let's work set by set. You can make board lines to work by groups
that make sense"). A line's count is the cards it adds after the lines above it
(an older set is mostly reprinted in a newer one); done when `coverage.py
--sets` shows its sets at 100%.

- **Complete the promo-only cards**: 13 library cards, the last of the pool (promos were skipped until the owner's 2026-11-09 "all the cards"). Done when `coverage.py` shows crypt and library at 100% and 51 of 51 sets complete. Docs: rules-qa (a new batch), rules-digest, this header's coverage.
- **Keep only the last 18 months' TWDA decks, one an archetype plus the variations distinct enough** (owner, 2026-11-28: "reduce the scope of decks used for training and proposed as valid decks for the bot to play online to only TWDA decks from the last 18 months. Keep one version of each archetype (the one which won the biggest event), plus variations if they're different enough (I'll let you decide on a percentage)"; Z-main's threshold, from twda.json of 2026-11-28: 531 decks in the pool dated from 2025-04-25, about 84 archetypes and 37 variations kept, 165 at today's 50%): `scripts/gen_twda.py` keeps a TWDA deck only when dated within 18 months of `twda.json`'s newest deck (so `--check` stays deterministic), an archetype still a crypt sharing more than 25% (Anarch Convert ignored; a precon its first version), its first version the biggest event's, a further one only with a library sharing at most 30% (was 50%) with each version kept, at most 3; the precons stay; `twda.rs` regenerated, the fuzz goldens re-blessed, the server's and `decks.rs`'s TWDA tests followed; Z-train told (the roster's indices move). Done when `gen_twda.py --check` is clean under the new rule and the server's catalog test finds no TWDA deck dated before the window. Docs: DESIGN §3 "Training decks", gen_twda's docstring, this header's TWDA counts.

