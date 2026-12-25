---
name: playtest
description: >-
  Play full VTES games blindly against the served bot using the stateless play
  CLI and run a post-game omniscient X-ray to uncover engine/host/text bugs and
  unknown policy blind spots. Use when evaluating a newly promoted served bot
  or auditing gameplay quality beyond aggregate evals.
---

# Playtest against the bot

Aggregate evals (`decks.rs`, `waste`, `humanset`) measure known metrics; full
adversarial games followed by an omniscient post-game X-ray catch unknown
policy blind spots and live engine/host/text bugs.

Use `cargo run --profile ci -p zvtes-policy --example play --` (or
`mise run play --`). Never play automated or agent test games against
`https://engine.krcg.org` — keep all sessions local under scratch/temp paths.

## 1. Pick a pod and study your deck

- List decks with `play decks [--filter <substr>]` (shows `vp_share` from the
  served `.decks.json` when present).
- Pick a diverse 4p or 5p pod (different archetypes — e.g., vote, bleed, wall,
  rush/combat — or target an archetype underperforming in `decks.rs`), avoiding
  mirrors unless testing a specific interaction.
- Start the session:
  ```sh
  play new <dir> --seats 4 --seat 0 --decks "<deck0>,<deck1>,<deck2>,<deck3>"
  ```
  `--weights` defaults to the newest `runs/served-*.zvp`; `auto` deals a
  non-contesting TWDA deck.
- Before playing turn 1, look up every unfamiliar card in your piloted deck via
  the `primogen` MCP server (`vtes_cards`, `vtes_guide`) so you play real VTES
  strategy rather than guessing card text.

## 2. Play strictly blind from the legal player view

- Advance turns with `play choose <dir> <idx>...` (pass multiple indices to
  batch trivial chains), `play alloc <dir> <n0> <n1>...` for referendum
  allocations, `play vote-all <dir> for|against`, and `play settings <dir>
  --prompt smart|all`.
- Do **not** run `play xray` or inspect hidden opponent hands until the game
  ends — judge decisions as a real player sees them.
- Drop inline notes whenever a bot play or engine/text output looks odd:
  ```sh
  play note <dir> "S2 played Fame on own vampire"
  ```
  Notes are stored in `<dir>/record.json` at the exact decision number.
- Surface brief narrative updates at key inflexion points when playing live
  with the owner.

## 3. Verify rules before calling an engine bug

Before filing any engine, host, or text behavior as a defect, check:
1. Card text and official RD rulings (`LSJ`/`ANK`/`PIB`/`RTR`) via `primogen`
   MCP (`vtes_cards`, `vtes_rulings_archive`, `vtes_rules_search`);
2. `../vtes-advanced-rules` and `docs/rules-qa.md`.

Only confirmed rules/protocol/narration bugs proceed as defects.

## 4. Run the post-game omniscient X-ray

Once the game ends (`record.json` is saved automatically on every step):

1. Run the summary X-ray:
   ```sh
   play xray <dir>
   ```
   Review the final VPs, inline notes, public value trajectory, and flagged
   anomalies (`self_harm_target`, `help_opp_target`, `self_empty_tap`,
   `futile_block`, `inferior_disc`, `idle_pass`, `v_cliff`; pass `--low-prob`
   to also scan all unflagged bot decisions for `P(0.5) < 0.05`).
2. Inspect each suspicious moment with hidden hands and top-k logits:
   ```sh
   play xray <dir> --decision <d> --top 5
   play xray <dir> --turn <a..b> --seat <s>
   ```
   Separate *informed plays* (hidden bounce/combat card in hand, valid table
   policing) from *real policy mistakes* (high-confidence self-harm, missed
   obvious lines, representation blindness).
3. Cross-check every bot finding against `docs/bot-v2.md` §7.7 and `BOARD.md`
   so already-known modes are noted as corroboration rather than duplicated.

## 5. Route outcomes

- **Engine, host, or text bugs**: fix in place if requested, or send through
  `/intake` with the exact card/ruling citation and repro decision.
- **Net-new bot weaknesses**: send through `/intake` citing the game seed,
  decision `#`, `P(0.5)` / `P(1.0)`, hidden hand, and whether the cause is
  observation blindness, BC coverage, or reward/exploration.
- Keep playtest directories in ephemeral scratch/tmp storage — never commit
  raw playtest `record.json` or `session.json` files to the repo.
