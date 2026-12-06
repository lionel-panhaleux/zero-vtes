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
   (`89%` train vs. `52%` held-out) memorizes specific IDs.
2. **Stateless Markovian policy** (`train/model.py`): `Policy.__call__` carries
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
  compile-time 96d mechanical feature vectors extracted directly from the
  engine's canonical `CRYPT`/`LIBRARY` and `CardDef`/`VampireDef` definitions
  (`zvtes_env::mech::vocab_mech()`, the same definitions exported to
  `data/defs.json`, carrying CardType, costs, Disciplines, clan/sect/path,
  title/votes, windows, action kinds, stealth/intercept/bleed/vote/combat/
  bounce/wake/tutor bits), combined as
  `Linear(mech) + SmallResidualEmbedding(vocab_id)` with 20–30% card-only ID
  dropout during training, plus copy-weighted role-bucketed remaining-deck
  counts (`deck_mech`) replacing `with_deck`'s flat mean (`V5` adds
  `Minion::path` and dedicated `Choice::FollowPath`).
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

Medium ragged token sets (~80–120 tokens) paired with Rayon `GamePool` run on
Apple MLX (`bf16` + bucketed `mx.compile`, Metal on M6 at ~16 s/iter for
`d=96, L=2`; `mlx[cuda12]` extra on Linux NVIDIA). Prosumer Ada/Blackwell GPUs
(`RTX 5090` / `L40S` with 16–32 vCPU at `$0.60–$0.90/hr`, ~2,500–4,500 dec/s)
handle full-pool `d=256, L=4` scaling at ~1/4th the cost of an H100.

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

## 5. Implementation and Stage 0 offline measurements

All five architecture levers (`B1`–`B5`) are implemented across `crates/engine`,
`crates/env`, `crates/policy`, `crates/py`, and `train/`, with pre-v2
checkpoint resume parity (`remap_vocab` zero-inits new residual projections)
and Rust/Python `.zvp` forward parity (`train/tests/test_export.py`):

- **`B1`** (`--obs 5 --mech true --id-dropout 0.25`): `zvtes_env::mech`
  compile-time 96d table folded into `Net.vocab` at `.zvp` load time, plus
  copy-weighted `deck_mech` and `V5` `Minion::path` / `Choice::FollowPath`
  (`id_dropout` applies on supervised BC only, keeping PPO surrogate ratios
  and bootstrapped `Critic` TD targets exact between `.eval()` and `.train()`).
- **`B2`** (`--cross-attn true --combat-aux-coef 0.25`): `OptAttn`
  option-to-tokens cross-attention + 4-output combat outcome head supervised by
  opt-in `Engine::combat_outcomes` (`GamePool(..., track_combat=True)`).
- **`B3`** (`--gru true --bptt 16 --board-aux-coef 0.1`): per-seat `GRUCell`
  episodic state (`Net::forward_with_state`, `NetAgent`, `humanset`,
  `strength`, `assess`, `position`), truncated BPTT sub-chunked under
  `attention_budget`, `STAR_FEATURES` in `context::names()`, and training-only
  2-round `board_aux` regularizer (stripped on `.zvp` export).
- **`B4`** (`--coalition-politics true`): `VOTE_LEDGER` in `context::names()`
  (excluding cast votes and burned Edge during polling), `coalition_mask` /
  `coalition_terms_choice` Pareto packages + `polices_table` (plus
  `PoolForVotesRound` margin/budget/pool-floor guarding in both `mask` and
  `coalition_mask`), `.zvp` header `coalition_politics 1`.
- **`B5`** (`NetAgent::combat_search(k)`, `--search K` in `waste` / `decks`):
  determinized combat micro-search in `crates/policy/src/search.rs` strictly
  over `Engine::rollout_clone` (`legal_view`), opt-in (off on `NETWORK`).

### Stage 0 offline & 0-training results (2026-12-02)

1. **Human-winner BC generalization (`data/records`, 3 seeds, `d=64, L=2`,
   6 epochs, 3,024 train / 496 val / 459 unseen-card decisions)**:
   - `pre-B1` (tabular): val NLL `1.440 ± 0.052`, acc `50.9 ± 3.3%`
     (unseen-card NLL `1.495 ± 0.057`, acc `48.8 ± 3.4%`).
   - `B1` (`mech + id_dropout=0.25`): val NLL `1.258 ± 0.023` (`-0.182`),
     acc `55.8 ± 1.0%` (`+4.9pp`); unseen NLL `1.304 ± 0.021` (`-0.191`),
     acc `54.0 ± 1.1%` (`+5.2pp`).
   - `B1+B2` (`+ cross-attention`): val NLL `1.229 ± 0.030`, acc `55.6 ± 2.7%`;
     unseen NLL `1.273 ± 0.032`, acc `53.7 ± 2.9%`.
   - `B1+B2+B3` (`+ GRU BPTT`): val NLL `1.224 ± 0.008` (`-0.216`),
     acc `56.6 ± 0.6%` (`+5.7pp`); unseen NLL `1.272 ± 0.008` (`-0.223`),
     acc `54.7 ± 0.6%` (`+5.9pp`).
2. **0-training `B5` on `runs/served-p18.zvp` (`NETWORK` profile, `t=0.5` +
   served nudges)**:
   - `waste` (20 4p games, `--search 16` vs `0`): rush takedowns
     `31% -> 49%` (`+18pp`), rusher self-loss `29% -> 9%` (`-20pp`), blocker
     self-loss `19% -> 13%` (`-6pp`).
   - `decks --served` (128 seats vs 3x `p18`, control `0.895 ± 0.249` VP):
     `0.883 ± 0.255` overall with strong gains on Nosferatu (`0.29 -> 1.57`),
     Banu Haqim (`0.86 -> 1.14`), and Tremere (`0.86 -> 1.14`), kept opt-in
     (off on served `NETWORK`).

### Stage 0 M6 MPS PPO ablations (2026-12-02 — 2026-12-03)

All runs resumed `runs/served-p18.pt` (`d=96, L=2`, 10 critic-warmup + 200 PPO
iters, `lr=1e-4` flat, `0` engine panics):

1. **`bench-b1`** (`B1` only: `--obs 5 --mech true --id-dropout 0.25`, 5 slow
   decks `0,3,5,9,118`, `--bc-coef 0.02`, `best.zvp`):
   - Exposed two training invariants fixed on `main`: `id_dropout` must be
     disabled on both PPO surrogate updates (`drop_ids=False`, `ccb3555e`) and
     bootstrapped PPO `Critic` TD targets (`id_dropout=0.0`, `f69af9f1`),
     applying strictly on supervised BC (`imitation_loss`).
   - `humanset` (9 held-out human wins, 2,188 decisions): agreement
     `49.7% -> 56.4%`, log-prob `-1.825 -> -1.308`, `<1%` collapse
     `11.4% -> 5.2%`; replay wins dropped `26%/50%/62% -> 14%/31%/60%`.
   - `waste`: rush takedowns `31% -> 62%`, blocker self-loss `19% -> 10%`,
     but crypt draws jumped `8% -> 28%` and `decks --served` (256 seats) fell
     to `0.555 ± 0.148 VP` (vs `bench-a` `0.891 ± 0.164`): fine-tuning shared
     `mech_proj` on only 5 slow decks + strong `bc_coef=0.02` shifted shared
     weights away from the other 15 decks.
2. **`bench-v2-precons`** (`B1 + B2 + B4`: `--obs 5 --mech true --id-dropout
   0.25 --cross-attn true --combat-aux-coef 0.25 --coalition-politics true`,
   all 14 V5 `--decks precons`, `--bc-coef 0.01`, `best.zvp` at iter `6060`;
   MPS `smooth_l1_loss` contiguity fixed in `2abae56d`):
   - Training evals vs `served-p18`: `best.pt` (iter `6060`) reached
     `frozen_mean 2.356`, `vs_frozen4 1.199 VP` (`29.3%` GW), `vs_frozen5
     1.086 VP` (`21.1%` GW); final iter `6070` reached `vs_frozen4 1.379 ±
     0.191 VP` (`31.2% ± 5.8%` GW). `combat_loss` fell `0.527 -> 0.228–0.269`.
   - `waste` (20 4p games, `search 0`, served `NETWORK` nudges): rush
     takedowns **`31% -> 52%`** (`+21pp`, own down `29% -> 19%`), block
     combat inverted from `12%` opp / `19%` own to **`18%` opp / `10%` own**,
     crypt draws fixed (`28% -> 4%`), predator/prey blocks `63%/31%`, futile
     blocks `0%`, prey `R -3.68 ± 0.48`/turn.
   - `humanset` (9 held-out wins): agreement `51.3%`, log-prob `-1.547`,
     `<1%` collapse cut **`11.4% -> 6.4%`**, replay wins fully recovered at
     **`22% / 50% / 64%`** (`0.97 / 2.08 / 2.93 VP`).
   - `decks --served` (256 seats vs 3x `served-p18`): **`0.941 ± 0.167 VP`**
     overall (beating `served-p18` control `0.895` and `bench-a` `0.891`),
     splitting into **`1.049 VP`** on the 14 trained V5 precons (vs `bench-a`
     `1.011`), **`1.230 VP`** on the 2 unseen Anniversary precons (vs `bench-a`
     `0.845`; Stanislava `2.00 VP`), and `0.372 VP` on the 4 unseen Sabbat
     Path precons (whose `obs=5` `FollowPath` slice saw zero gradient during
     V5-only training).
3. **`bench-v2-gru`** (`B1 + B2 + B3 + B4`: exact `bench-v2-precons` config
   plus `--gru true --bptt 16 --board-aux-coef 0.1`, after vectorizing
   transformer + critic across BPTT steps in `7aaf32a3`, cutting `update_s`
   from `146.5s -> 84–95s`, still ~`1.9x` slower per iter than non-GRU;
   `best.zvp` at iter `6040`):
   - Training evals vs `served-p18`: `best.pt` (iter `6040`) reached
     `frozen_mean 2.25`, `vs_frozen4 1.062 VP`, `vs_frozen5 1.078 VP`,
     `combat_loss 0.196`, `board_loss 0.065`, `bc_val_nll 1.442` (`56.2%` with
     `h=None`).
   - `waste` (20 4p games, `search 0`): improved prey `R` (`-4.04 ± 0.59`),
     empty bleeds (`0.0%`), discard cycling (`92% -> 87%`), and blocker
     self-loss (`10% -> 8%`), but became rush-shy (`16% -> 3%` rush rate,
     `20%` opp down / `0%` own down).
   - `humanset` (9 held-out wins, live recurrent `h_t`): agreement `52.0%`,
     log-prob `-1.659`, `<1%` collapse `7.7%`; replay wins dropped to
     `18% / 38% / 54%` (`0.85 / 1.67 / 2.56 VP`) vs `bench-v2-precons`'s
     `22% / 50% / 64%`.
   - `decks --served` (256 seats vs 3x `served-p18`): `0.887 ± 0.163 VP`
     overall (`1.027` on 14 V5, `0.925` on 2 unseen Anniversary, `0.333` on 4
     Sabbat) — trailing `bench-v2-precons` across every split; head-to-head
     against 3x `bench-v2-precons`: `0.896 ± 0.169 VP` (`18.8%` GW).
   - **Stage 0 Final Verdict**: **keep `B1 + B2 + B4`** (plus `obs=5`
     `STAR_FEATURES`) for **Stage 1 (`p21`)**; **drop `B3` GRU (`--gru false`)**
     for Stage 1 (nearly `2x` training cost while trailing `B1 + B2 + B4` on
     `decks`, unseen transfer, `humanset` replays, and rush aggression); keep
     **`B5` opt-in / off on `NETWORK`**.

## 6. Stage 1 (`p21`) cloud execution plan

Ready to launch once the open engine/bot fixes on [`BOARD.md`](../BOARD.md)
finish (no additional local M6 pre-training needed).

- **Primary provider — OVHcloud Public Cloud (€200 first-project free credit,
  30-day expiry):** covers Stage 1 (`p21`) plus Stages 2–3 (`p22`–`p23`,
  ~80–90 GPU-hours total) for `€0` once GPU quota is active on the existing
  paid OVH account.
  - Activate the €200 Public Cloud project only when ready to run `p21`
    within the 30-day window; verify **Project Management → Quotas** allows a
    GPU instance (request quota unlock via OVH Support if initially `0`;
    **AI Training / AI Notebooks** is an alternate entry point if raw instance
    quota lags).
  - **Preferred flavor:** `l40s-1-gpu` (1× NVIDIA L40S 48 GB, 13 vCPUs,
    80 GB RAM, ~`€1.42/hr`, ~11–13h for `p21`) on Ubuntu 24.04/22.04 GPU
    image with NVIDIA drivers.
  - **OVH fallback:** `l4-1-gpu` (1× NVIDIA L4 24 GB, 20 vCPUs, 80 GB RAM,
    ~`€0.75/hr`, ~18–22h). Skip older Turing `RTX 5000` (no native BF16).
- **Backup provider (if OVH declines GPU quota on trial credit):** Vast.ai
  verified on-demand `1× RTX 5090` (`~$0.55–$0.64/hr`, CUDA `>= 12.8`) or
  `1× RTX 4090` (`~$0.35–$0.47/hr`) with `>= 16 vCPU`, `>= 32 GB RAM`,
  `50 GB` disk, `>= 98%` reliability, CUDA 12 Linux image (`uv sync --extra
  cuda12` installs `mlx[cuda12]`, `~€4–€7` for `p21`).
- **Pre-launch checks (on `main` before syncing):**
  1. Confirm `runs/served-p18.safetensors` and
     `runs/bench-v2-precons/best.safetensors` (converted from legacy `.pt` via
     `train.convert_pt`) load cleanly against current `obs::vocab_keys()`.
  2. Check `bc_stopped` on `data/records` + `data/server-records` and append
     any newly harvested human wins to `HELD_GAMES` in
     [`scripts/stage1_p21.sh`](../scripts/stage1_p21.sh).
- **Execution (`scripts/stage1_p21.sh`):**
  1. `rsync` the repo (excluding `.git`, `target`, `.venv`, `.worktrees`,
     `runs`, `web`, `deploy`) plus the 3 untracked inputs (~76 MB total:
     `runs/served-p18.safetensors`, `runs/bench-v2-precons/best.safetensors`,
     `data/server-records/`) to the GPU host — no GitHub credentials on the
     cloud box.
  2. Launch inside `tmux`: `./scripts/stage1_p21.sh 2>&1 | tee stage1_p21.log`
     (`train/ppo.py` auto-selects MLX GPU with `bf16` compute and bucketed
     `mx.compile`).
     - **Phase 1A (`d21`, 120 iters, ~30–45 min):** distills
       `runs/bench-v2-precons/best.safetensors` (`d=96, L=2`) into `d=256,
       L=4` (`B1+B2+B4`) + critic warmup across
       `precons,anniversary,sabbat,twda`.
     - **Phase 1B (`p21`, 1,000 iters, ~10–13h, ~70–80M learner decisions):**
       resumes `runs/d21/best.safetensors` for full-pool PPO against
       `runs/served-p18.safetensors` with `--bc-coef 0.01`, then exports
       `runs/p21/best.zvp`.
  3. Pull back `runs/p21/{best.safetensors,best.zvp,metrics.jsonl}` and
     `runs/d21/{best.safetensors,metrics.jsonl}`, destroy the cloud instance,
     and run the Stage 1 exit-gate eval (`decks --served`, `decks --file`,
     `humanset`, `waste`).

## 7. Stage 2 (`p22`) representation, supervision, and guardrail plan

Architectural refinements settled while Stage 1 (`p21`) trains, designed to
keep representations dense, avoid hand-coded strategic biases, and **warm-start
directly from `runs/p21/best.safetensors`** (all widened `mech_proj`,
`deck_mech`, and `ctx` layers zero-pad in `remap_vocab`, and new `T_SEAT`
projections zero-init).

### 7.1 Uncollapsed card/vampire AST features (`crates/env/src/mech.rs`)

Extend `MECH_DIM` (`96d -> ~112d`, 100% AST-derived) to separate strategic
mechanics currently collapsed into single bits:

- **Bleed and bleed defense**: split `M_BOUNCE_REDUCE` into `M_BOUNCE`
  (`RedirectBleed`) vs. `M_BLEED_REDUCE`; add continuous `M_BLEED_MAG` (`+1`
  vs. `+2`/`+3`).
- **Orthogonal combat axes** (*Disabling / Grinding / Resisting* postures):
  split `M_STRIKE_DAMAGE`, `M_STRIKE_DEFENSE`, and `M_MANEUVER_PRESS` into
  `M_RANGED_STRIKE`, `M_AGGRAVATED`, `M_NO_SCE_GRAPPLE`, `M_ADD_STRIKE`,
  `M_MANEUVER`, `M_PRESS`, `M_SCE_DODGE`, and `M_PREVENT`.
- **Politics**: add `M_VOTE_PUSH` (vote enhancers such as *Bewitching Oration*,
  *Awe*, *Voter Captivation*, *Closed Session*, *Cryptic Rider*) and
  `M_VOTE_POOL_BURN` (*Kine Resources Contested*, *Parity Shift*, *Conservative
  Agitation*).
- **Bloat vs. table pressure**: split `M_POOL_ECON` into `M_POOL_GAIN` (leech,
  action, and vote bloat such as *Villein*, *Vessel*, *Powerbase: Montreal*,
  *Parity Shift*) vs. `M_POOL_BURN` (*Smiling Jack*, *Constant Revolution*,
  *Creeping Sabotage*, *Anarch Revolt*, *Fame*).

### 7.2 Dense per-seat capabilities, peaks, and `T_SEAT` injection

Keep `context::names()` existing columns intact (including legacy `VOTE_LEDGER`
slots for `p21` warm-start compatibility) and append dense per-seat signals
with **no new lock/unlock splits** (minions unlock every turn; `unlocked` stays
solely for immediate defensive readiness on other seats; starting crypt size
`F_CRYPT` on `T_SEAT` already flags 24+ Tupdog crypts; crypt-transfer patterns
are omitted):

- **Discipline ceiling (`context.rs`)**: append `max_disc_level[29]` (`0.0`
  none, `0.5` inferior only, `1.0` superior) beside summed levels so `2× [aus]`
  no longer aliases `1× [AUS]`.
- **Live board capabilities (`context.rs`)**: `live_ready_bleed` (via
  `GameState::current_bleed`), `ready_vampires` vs. `ready_allies`,
  `live_perm_intercept`, and live title classes (`prince_justicar`, `baron`,
  `inner_circle`, `sabbat_titled` — capturing *Second Tradition* vs. *Organized
  Resistance* / *Bait and Switch* and gained titles).
- **Observed ceilings, split defenses, and hand churn (`profile.rs`)**:
  - Action ceilings: `max_action_stealth`, `max_block_intercept`,
    `max_bleed_declared` (measured pre-bounce/reduce), and
    `mean_bleed_declared`.
  - Split defense, vote, and recency counts: `bounces_shown`,
    `bleed_reduces_shown`, `wakes_shown`, `cancels_shown`, `sce_shown`,
    `prevent_shown`, `grapple_shown`, `vote_push_shown`, `vote_pool_burned`,
    and `draws_since_combat`.
- **`T_SEAT[0..N]` injection (`train/model.py`, `crates/policy`)**: project
  each seat's `ctx` slice directly onto its `T_SEAT[k]` token via a zero-init
  residual `seat_ctx` layer, alongside a copy-weighted `observed_mech` summary
  pooled over that seat's public `T_ASH` and in-play `T_CARD` tokens (so
  observed tech such as `[PRE]` vote vs. `[PRE]` bleed persists past the
  32-choice `HISTORY` window).

### 7.3 Training-only seating, archetype, and belief supervision

Attach lightweight training-only heads to `T_SEAT[0..N]` (stripped cleanly on
`.zvp` export; true PPO reward stays pure `(VPs + 5 * GW) / 5`):

- **Opponent deck-profile head (`T_SEAT[1..N]`)**: predict each opponent's true
  continuous `deck_mech` role profile from public state alone (with
  `id_dropout=0.25` active on the aux loss for zero-shot homebrew
  generalization while amplifying signature-vampire residuals such as *Antonio
  d'Erlette*, *Jacob*, *The Unnamed*, and *Lutz*).
- **Table-balance / oust-order heads (`T_SEAT[0..N]`)**: predict
  `P(next_oust = seat k)` (masked softmax over live seats) and per-seat final
  returns `E[return_k]`, forcing self-attention to learn clockwise seating
  matchups and runaway-table threats with denser, lower-variance gradients than
  scalar `V(me)` alone.
- **Opponent-hand belief head (`T_SEAT[1..N]`)**: predict opponent hand role
  bits (S:CE, prevent, grapple, bounce, wake, stealth) from ash-heap depletion
  plus `draws_since_combat`.
- **Deck-aware omniscient Critic**: provide every seat's true `deck_mech` on
  `T_SEAT[0..N]` to the training-only `Critic` so Turn-1 seating advantage
  sharpens early-game GAE advantages.
- **Pre-`p22` `€0` M6 validation probe**: once `runs/p21/best.safetensors`
  completes, run an offline `train.value` check on `p21` self-play games to
  verify Q1/H1 Critic $R^2$ lift and Turn 2/4/8 unseen-TWDA opponent-profile
  accuracy before spending cloud GPU budget on `p22`.

### 7.4 Guardrail refinements (`B4.1` politics and `B5` determinizer)

- **Vote-aware `B4.1` coalition politics (`crates/env/src/politics.rs`)**:
  consult `context::seat_votes`; when votes are contested, surface pool-bribe
  packages (`2–1` on Parity Shift `Allocate`, ally `ChooseSeat` on Camarilla's
  Iron Fist and Lily Prelude `[MEL]`) for non-leader opponents with public
  votes or the Edge; let `polices_table` override small positive bribes against
  kingmaking ousts; filter mandatory `min_seats: 2` splash points on
  `BurnAllocated` around predator and 0-vote seats while keeping full-burn
  predator/leader options.
- **Depletion-aware `B5` determinizer (`crates/policy/src/search.rs`)**:
  replace sampling with replacement from `ash + in_play` (which over-samples
  already-spent cards) with a discipline- and observed-card-conditioned
  posterior over the library pool that subtracts seen copies and samples
  opponent hands without replacement.
