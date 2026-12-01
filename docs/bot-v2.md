# Bot v2: breaking the `p10`–`p20` plateau (`< €100` R&D plan)

Standing diagnosis, architecture, and staged validation gate for Stage 2B
([`roadmap.md`](roadmap.md)). Existing policy mechanics and `p1`–`p20`
measurements live in [`../DESIGN.md`](../DESIGN.md) §5 and §11.2.

## 1. Root-cause diagnosis

The `p10`–`p20` plateau is structural rather than a raw compute or human-replay
volume ceiling:

| Empirical observation (`DESIGN.md` §11.2) | What it proves |
|---|---|
| 5-deck `bench-a` gained `+0.34 VP/seat` (`1.05 -> 1.38`) in 200 iters at `lr=1e-4`, while full-pool `p20` gained `+0.00 VP` (`0.967 +- 0.087`) | PPO learns when card embeddings get dense updates; dilution across 648+ TWDA decks and ~4,200 atomic card IDs stalls learning. |
| Inside combat, `p18` agrees with human winners `79–92%`; entering combat, human rushes torporize targets `54%` vs. bot's `17%`, and when rushed the bot loses its minion `44%` vs. humans' `16%` | Combat execution is decent; pre-combat Rush/Block matchup evaluation is nearly blind. |
| Upweighting rush/block imitation (`p19`, `--bc-combat-weight 3`) raised rush rate (`23% -> 28%`) without raising takedowns (`31–37%`) and lowered VP (`0.919`) | The network cannot distinguish winning rushes from losing rushes from its current representation. |
| `p17` gives `< 1%` probability to human winner choices on `26.2%` of crypt draws, `21.7%` of minion-phase abilities, and `11.2%` of actions; bots cycle on `85–92%` of discard phases | Stateless per-step policy reacts turn-by-turn instead of sculpting combo hands or multi-turn star setups. |
| Offline omniscient critic (`train.value` on 20k games) reaches only `R^2 ~= 0.15` in Q1 self-play and `R^2 <= 0.04` in H1 human games | End-of-game VP/GW returns across 500–800 steps carry ~85% variance in H1, starving multi-turn setup credit assignment. |

Four code bottlenecks drive those numbers:

1. **Tabular card blindness** (`crates/env/src/obs.rs`, `train/model.py`):
   cards (`T_HAND`, `T_CARD`, `T_ASH`, `T_DECK`) and vampires (`T_MINION`,
   `T_SLOT`) are represented only by an atomic `vocab` row index, omitting
   card types, costs, Discipline requirements/levels, clan/sect, printed stat
   modifiers, and AST mechanics; `with_deck` collapses remaining library/crypt
   tokens via an unweighted mean that washes out tactical card counts; human BC
   (`89%` train vs. `52%` held-out) memorizes specific IDs. (Include vampire
   `Minion::path` and a dedicated `Choice::FollowPath` kind here.)
2. **Stateless Markovian policy** (`train/model.py`): `Policy.forward` carries
   no recurrent state across decisions, and `Engine::history` keeps only the
   last 32 *public* choices (omitting discards, tutors, bottomed cards, and
   closed hand reveals).
3. **Pairwise and hand-conditioned blindness on combat entry**: `TakeAction {
   action: Rush }` is scored via an additive MLP over `lin0(actor) +
   lin2(target) + ctx` with **no cross-attention back to `T_HAND` or `T_CARD`
   tokens**, compressing all hand combat cards before knowing who rushes whom.
4. **Myopic hardcoded politics** (`crates/env/src/politics.rs`):
   `terms_choice` deterministically dumps 100% of damage on prey (`4–0` on KRC,
   never `3–1` to buy cross-table votes or `4` onto a lunging predator), and
   `stake` ignores referendums that give another Methuselah a game-winning oust.

## 2. Bot v2 architecture (`B1`–`B5` + `NashPG`)

- **`B1` — Compositional Card & Vampire Encoder + Structured Deck Summary**:
  compile-time ~64–96d mechanical feature vectors extracted directly from
  `data/defs.json` (the canonical, schema-validated `CRYPT`/`LIBRARY` and
  `DEFS`/`VAMPIRES`/`MERGED` AST export, schema in `data/defs.schema.json`,
  carrying CardType, costs, Disciplines, clan/sect/path, title/votes, windows,
  action kinds, stealth/intercept/bleed/vote/combat/bounce/wake/tutor bits),
  combined as `Linear(mech) + SmallResidualEmbedding(vocab_id)` with 20–30% ID
  dropout during training, plus role-bucketed remaining-deck counts replacing
  `with_deck`'s flat mean.
- **`B2` — Option-to-Hand/Board Cross-Attention + Combat Outcome Head**:
  replace the additive MLP scorer with a cross-attention layer where candidate
  options attend over `T_HAND` and board tokens, paired with a self-play
  auxiliary head predicting `[P(target_torpor), P(actor_torpor),
  E[d_blood_actor], E[d_blood_target]]` fed into Rush/Block option queries.
- **`B3` — Per-Seat GRU Episodic Memory + Distributional Critic**: lightweight
  recurrent state `h_t` stored on `NetAgent` (cloned in `Agent::fork`) updated
  across both private and public seat decisions (truncated BPTT len 16–32),
  plus role-aware star-vampire investment features and auxiliary 2-round
  board-advantage regularizers (never altering true VP/GW reward).
- **`B4` — Coalition- and VP-Leader-Aware Politics**: expose explicit table
  vote ledger features (`ready_unlocked_votes`, `ready_locked_votes`,
  `edge_vote`, `caller_vote_margin`), replace single deterministic
  `terms_choice` with 3–5 Pareto macro-packages scored by the policy, and add
  VP-leader policing to `stake` / `vote_mask`.
- **`B5` — Determinized 16-Rollout Combat Micro-Search**: on `Rush` or
  `DeclareBlock` decisions with >=2 plausible options, run `K = 16` closed
  combat-only rollouts in Rust (`crates/policy`, `< 10 ms` across threads)
  until `combat.is_none()`, measuring exact `(torpor, d_blood, hand_cost)` at
  play time and distilling Reanalyze targets during training.
- **Multi-agent league dynamics (`NashPG`)**: moving-magnet KL regularization
  against an EMA anchor policy, PFSP matchmaking across archetype-clustered
  opponents (*Wall, Stealth-Bleed, Rush, Vote/Breed, Star*), and a
  training-only opponent-hand belief auxiliary head.

## 3. Compute strategy and `< €100` staged budget

Medium ragged token sets (~80–120 tokens) paired with Rayon `GamePool` saturate
prosumer Ada/Blackwell GPUs (`RTX 5090` / `L40S` with 16–32 vCPU at
`$0.60–$0.90/hr`, ~2,500–4,500 dec/s) at ~1/4th the cost of an H100 while
avoiding local MPS shape-compilation overhead.

| Stage | Hardware | Scope | Time | Cost | Exit gate |
|---|---|---|---|---|---|
| Stage 0 (`B1`–`B5` ablations) | Local Apple M6 (32 GB) | Five 200-iter runs on 5-archetype `bench` (*Rush, Star, Vote, Wall, S&B*) + 0-training `B5` test | ~3.75h/run (~19h) | `€0` | Each kept lever beats `p18` beyond `2 SE` on its target metric (`decks.rs` unseen transfer, `waste` takedowns/sculpting). |
| Stage 1 (`p21` scaling) | 1x RTX 5090 / L40S | Full TWDA + precons, `d=256, L=4` + winning `B1`–`B4` (~70M dec) | ~12–15h | `~€8–€12` | Unseen TWDA VP share `0.18 -> >= 0.22`; Rush VP share `0.14 -> >= 0.20`. |
| Stage 2 (`p22` league + Reanalyze) | 1x RTX 5090 / L40S | Archetype exploiters + `NashPG` KL + distilled `B5` combat targets + beta games (~180M dec) | ~30–35h | `~€20–€28` | Beats `p21` decisively; strong `humanset` gain on actions, crypt draws, and combat entry. |
| Stage 3 (`p23` hardening) | 1x RTX 5090 / L40S | Broader beta harvest (`--starts` / `--bc`) + export single strongest `network` profile | ~30–35h | `~€20–€28` | Clears the Human-Level Proof Gate below (**total: `~€48–€68`**, `< €100`). |

## 4. The "convincing human-level" Proof Gate

Before considering any multi-thousand-euro community or sponsor compute run,
the `< €100` v2 bot must clear four benchmarks:

1. **Online human win rate (4p table)**: drops from `~79%` into the
   **`35%–45%` band** over `>= 200` counted open-beta games against experienced
   players.
2. **Combat and Rush competence**: bot rush takedown rate rises from `17%` to
   **`>= 42%`** (human baseline `54%`), minion loss when rushed drops from
   `44%` to **`<= 22%`**, and non-strategic cross-table rushes stay `< 5%`.
3. **Broad TWDA and Star-deck competence**: `< 10%` of TWDA decks below `0.15`
   VP share (down from `35%` under `0.10` in `p17`), with Star Vampire and
   Political decks at table parity (`0.22–0.25`).
4. **Table etiquette**: consistently polices `2-VP` table leaders in
   referendums and lunges rather than kingmaking.
