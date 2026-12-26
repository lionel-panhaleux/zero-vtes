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
   cards (`T_HAND`, `T_CARD`, ash heaps, `T_DECK`) and vampires (`T_MINION`,
   `T_SLOT`) were originally represented only by an atomic `vocab` row index,
   omitting card types, costs, Discipline requirements/levels, clan/sect,
   printed stat modifiers, and AST mechanics; remaining library/crypt tokens
   collapsed via an unweighted mean that washed out tactical card counts; human
   BC (`89%` train vs. `52%` held-out) memorized specific IDs.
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
  counts (`deck_mech`) replacing the earlier flat deck mean (`V5` added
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
| Stage 1 (`p21` scaling, **done**) | Local Apple M6 (32 GB) | `d21` distill (`bench-v2-precons -> d=256, L=4`) + `p21` 1,000 PPO iters full TWDA + precons (`B1+B2+B4`, `obs=5`, ~70M dec) | 24.5h | `€0` | **Served (`runs/served-p21.zvp`, `21.7 MB`)**: TWDA VP share `0.178 -> 0.217`, TWDA rush takedowns `68% / 9% own`, `humanset` `56.7%` (`DESIGN.md` §11.2). |
| Stage 2 (`d22` + `p22` `obs=6` + `NashPG`, **done**) | Local Apple M6 (32 GB) | `d22` cross-obs distill (`p21 + nudges -> obs=6` raw) + `p22` 1,040 iters hybrid league, `NashPG` EMA-KL, distributional Critic & `T_SEAT` aux | ~35h | `€0` | **Promoted (`runs/served-p22.zvp`, `it-1120`, `21.84 MB`, nudge-free)**: beats `p21` (`1v3` `1.312 VP`, `2v2` `1.281 VP / 59.0% GW`, Rust `decks` `1.344 VP / 32.8% GW`), TWDA VP share `0.217 -> 0.239` (`88/122 >= 0.15`), Q1 Critic $R^2$ `0.09 -> 0.167`, precons vs `p18` `0.482 -> 0.855 VP`, nudge-free `waste` clean (`DESIGN.md` §11.2). |
| Stage 3 (`d23` + `p23` `obs=7` + logit bounds + HL-Gauss, **done**) | 1× OVHcloud L4 (`l4-90`, 24 GB) | `d23` 30-iter `obs=6->7` warm-start + `p23` 1,225 PPO iters (`d=256, L=4`, `logit_cap=15`, `z-loss`, HL-Gauss + `critic_dist_align`, `bc_rare_weight=3`, `251.6k` games, `0` panics) | ~92h | `€0` (`~€69` credit) | **Promoted (`runs/served-p23.zvp`, `it-2350`, `21.87 MB`, `8f34b9930352`)**: beats `p22` (`1v3` `1.281 VP`, `1v4` `1.350 VP`, `2v2` `1.303 VP / 59.8% GW`, TWDA `2v2` `1.325 VP / 60.5% GW`, Rust `decks` `1.258 VP`), unseen `p22-holdout` `humanset` `45.4% -> 66.9%` (`<1%` collapse `21.8% -> 3.4%`), TWDA VP share `0.242` (weak 33 `0.097 -> 0.134`), Q3/Q4 Critic $R^2$ `0.411 / 0.697`, TWDA `waste` rush `66%/6%`, cross-rush `3%` (`DESIGN.md` §11.2). |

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
- **`B3`** (*retired and deleted post-`p23`*): Stage 0 tested a per-seat GRU
  episodic state + truncated BPTT + 2-round board-advantage regularizer (star
  features moved into `seat_ctx`). After Stage 0 rejected `B3`, the GRU code
  path was deleted post-`p23`.
- **`B4`** (`--coalition-politics true`): per-seat vote ledger in `seat_ctx`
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
   plus per-seat GRU with truncated 16-step BPTT and 0.1 board-advantage aux,
   after vectorizing transformer + critic across BPTT steps in `7aaf32a3`,
   cutting `update_s` from `146.5s -> 84–95s`, still ~`1.9x` slower per iter
   than non-GRU; `best.zvp` at iter `6040`):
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
   - **Stage 0 Final Verdict**: **keep `B1 + B2 + B4`** (plus star-vampire
     features) for **Stage 1 (`p21`)**; **drop `B3` GRU** for Stage 1 (nearly
     `2x` training cost while trailing `B1 + B2 + B4` on `decks`, unseen
     transfer, `humanset` replays, and rush aggression); keep **`B5` opt-in /
     off on `NETWORK`**.

## 6. Stage 1 (`p21`) completion and cloud GPU notes

Stage 1 (`d21` + `p21`) ran locally on the Apple M6 (`€0`, `24.5h`, `~73
s/iter`, `0` panics, `1` truncation) via
[`scripts/stage1_p21.sh`](../scripts/stage1_p21.sh) and shipped as
`runs/served-p21.zvp` (`21.7 MB`; full metrics in [`../DESIGN.md`](../DESIGN.md)
§11.2). Cloud GPU providers remain reserved for Stages 2–3 (`p22`–`p23`,
`~50–60` GPU-hours, `~€33–€50` paid or `€0` on trial credit):

- **Primary provider — OVHcloud Public Cloud (€200 first-project free credit,
  30-day expiry):** activate only when ready to launch within the 30-day window
  and confirm GPU instance quota (`l40s-1-gpu` 48 GB at `~€1.42/hr`, fallback
  `l4-1-gpu` 24 GB at `~€0.75/hr`; skip Turing `RTX 5000` with no native BF16).
- **Backup provider:** Vast.ai verified on-demand `1× RTX 5090`
  (`~$0.55–$0.64/hr`, CUDA `>= 12.8`) or `1× RTX 4090` (`~$0.35–$0.47/hr`) with
  `>= 16 vCPU`, `>= 32 GB RAM`, `50 GB` disk, `>= 98%` reliability, CUDA 12
  Linux image (`uv sync --extra cuda12` installs `mlx[cuda12]`).
- **Sync hygiene:** `rsync` the repo (excluding `.git`, `target`, `.venv`,
  `.worktrees`, `runs`, `web`, `deploy`) plus only the required checkpoint and
  `data/server-records/` inputs (no GitHub credentials on the cloud box), pull
  back `best.safetensors`, `best.zvp`, and `metrics.jsonl`, then destroy the
  instance.

## 7. Stage 2 (`d22` → `p22`) architecture, supervision, and training plan

Architectural and training upgrades settled as Stage 1 (`p21`, `DESIGN.md`
§11.2: `21.7 MB`, TWDA VP share `0.178 -> 0.217`, TWDA rush takedowns `68% /
9% own`, `humanset` agreement `56.7%`, but Q1 replays `9%` vs. Q3 `68%` and
precons h2h vs. 3× `p18` `0.482 VP`) ships on `engine.krcg.org`. Designed to
close the Q1 credit-assignment, mode-blindness, and live action/combat gaps
while staying **strictly frugal on vector widths, memory traffic, and parameter
count** (`< €100` budget, `< 2 ms` pure-Rust CPU serving).

Stage 2's code (`obs=6`, `mode_mech`, distributional Critic + episode sidecar,
cross-obs `d22` distillation, `NashPG` EMA-KL + hybrid snapshot league, `B4.1`
politics, and depletion-aware `B5` search) shipped `p22`. Post-`p23`, pre-`p23`
legacy (`V1`–`V6`, 96d v5 mech table, flat `context::features()`, per-token ash
heaps, additive logit nudges, `B3` GRU, and the legacy `.pt` converter) was
deleted, retaining `V7` (`served-p23`) and collapsing unserved `V8`/`V9`/`V10`
into one `p24` version (`V8`, §7.7).

### 7.1 Vector sizes and parameter footprint budget (`d=256, L=4, heads=4`)

Exact counts against `p21`'s `5,412,358`-parameter (`21.7 MB` `.zvp`, `vocab =
4,311`, `token_types = 76`, `choice_kinds = 66`) baseline — net served Policy
growth is **`+0.5%`** while mid/late-game attention runs **`~1.8–2.2×`
faster**:

| Tensor / component | `p21` (`obs=5`) | `p22` (`obs=6`) | Footprint & speed impact |
|---|---|---|---|
| `TOK_F` / `OPT_F` | `64` / `24` | **`64` / `24` (unchanged)** | `0` new floats; live action/combat/minion/slot/hand features reuse disjoint unused slots per token type. |
| `OPT_IDS` | `5` | **`6`** (`+1` `i32` `mode_id`) | Indexes compile-time `mode_mech()` (`5,700 × 108`, `~2.46 MB` VRAM); reuses `mech_proj` (`0` new params, no float copies over PyO3). |
| `MECH_DIM` | `96` (v5 table) | **`108`** (`+12` AST slots; `V8` extends to `117`) | `mech_proj` `+3.1K` (`27.6K`), `deck_mech` `+6.1K` (`55.3K`), `T_ACTION_CARD` `token_type` `+0.3K`. |
| Seat context | Flat `ctx` `[5 × 74 = 370]` on `T_CONTEXT` (`94.7K` params) | Shared per-seat `seat_ctx` **`[73]`** on `T_SEAT[0..N]` (`18.7K` params) | **Saves `76.0K` params** vs. `p21`; drops duplicates of `T_SEAT.tok_f`, `sum_disc[29]`, and ash-redundant profile counts. |
| Ash heaps | `~80–120` tokens in self-attention | Packed **`ash_ids: [B, A, 3]`** (`[rel_seat, vocab_id, copies]`, **no `ash_f`**) + `obs_mech` `[108]` (`+27.6K` params) on `T_SEAT[0..N]` | **22.7× smaller** ash transfer (`12 B` vs. `272 B`/entry), cuts late-game `T` by **~35–50%** (`256 -> 96–128` buckets; **~1.8–2.2× faster attention**), stops ash dilution of value pooling. |
| `OptAttn` query | `opt` only (blind to `ctx`) | `opt + Linear(ctx)` (`+65.5K` params) | Gives pointer-less options (`Pass`, `HandStrike`, `DrawCrypt`, `UsePress`, `UsePrevent`) window-conditioned cross-attention. |
| **Served Policy (`.zvp`)** | **`5.41M` params (`21.7 MB`)** | **`5.44M` params (`21.8 MB`, `+26.6K` = `+0.5%`)** | Faster mid/late-game forward pass than `p21`; zero extra runtime deps. |
| **Training-only Policy aux** | `0` | **`~16.3K` params (`0.3%`)** on `T_SEAT[0..N]` | Stripped on `.zvp` export (`opp_deck_mech` `40d`: `10.3K`, `seat_return` `12d` + `draw`: `3.6K`, `opp_hand_belief` `8d`: `2.1K`, `next_oust` `1d`: `0.3K`). |
| **Training-only Critic** | `d=256, L=4`, scalar `2d->d->1` (`131.6K`) | `d=256, L=4`, packed ash, shared `deck_mech` on `T_SEAT[0..N]` (`0` extra), distributional `d->d->12` + `draw` (`69K`, **`-62K` net**) | Faster and slightly smaller than `p21`'s Critic; stripped on export. |

### 7.2 Uncollapsed card/vampire AST and per-mode option mechanics (`crates/env/src/mech.rs`)

1. **Uncollapsed `MECH_DIM` (`108d` in `V6`/`V7`, `117d` in `V8`, 100%
   AST-derived)**:
   - Extended the original 96d table to `108` (`+12`, later `117` in `V8`):
     - **Bleed and bleed defense (`+2`)**: split bounce/reduce into `M_BOUNCE`
       (`RedirectBleed`) vs. `M_BLEED_REDUCE`; add continuous `M_BLEED_MAG`
       (`+1` vs. `+2`/`+3`).
     - **Orthogonal combat axes (`+6`)** (*Disabling / Grinding / Resisting*):
       split strike damage, strike defense, and maneuver/press into
       `M_MELEE_DAMAGE`, `M_RANGED_STRIKE`, `M_AGGRAVATED`, `M_NO_SCE_GRAPPLE`,
       `M_ADD_STRIKE`, `M_MANEUVER`, `M_PRESS`, `M_SCE_DODGE`, and `M_PREVENT`.
     - **Politics (`+2`)**: add `M_VOTE_PUSH` (*Bewitching Oration*, *Awe*,
       *Voter Captivation*, *Closed Session*, *Cryptic Rider*) and
       `M_VOTE_POOL_BURN` (*Kine Resources Contested*, *Parity Shift*,
       *Conservative Agitation*).
     - **Bloat vs. table pressure (`+1`)**: split pool economy into
       `M_POOL_GAIN` (*Villein*, *Vessel*, *Powerbase: Montreal*, *Parity
       Shift*) vs. `M_POOL_BURN` (*Smiling Jack*, *Constant Revolution*,
       *Creeping Sabotage*, *Anarch Revolt*, *Fame*).
     - **Cancels vs. permanent removal (`+1`)**: split cancel/removal into
       `M_CANCEL` (*Sudden Reversal*, *Wash*, *Direct Intervention*, *Delaying
       Tactics*) vs. `M_REMOVAL` (*Banishment*, *Pentex Subversion*,
       *BurnWeapon*, *Diablerie*).
2. **Per-mode / per-ability `mode_mech()` on options (closes `B1`'s mode
   blindness)**:
   - Currently `vocab_mech()` unions every `ModeDef` and `Ability` of a card,
     leaving `Choice::Play { mode }` and `Choice::UseAbility { ability }`
     distinguished only by scalar `f[O_MODE]` — blinding zero-shot and
     `id_dropout` play on dual-purpose VTES staples (*Govern the Unaligned*,
     *Telepathic Misdirection*, *Deep Song*, *Swallowed by the Night*, *Eyes of
     Argus*, *Form of Mist*, *Majesty*, *Blood Doll*, *Vessel*, *Dreams of the
     Sphinx*).
   - Build a compile-time `mode_mech()` table covering all library modes
     (`3,665`), library abilities (`1,180`), crypt abilities (`759`),
     `merged_def` abilities (`91`), synthetic `VampireDef` abilities (`4`:
     `GREAT_BEAST` ×2, `REPRESENTED_RUSH`, `RECRUITED_SLAVE`), plus pad `0`
     (`5,700 × 108`, `~2.46 MB` VRAM, recomputed at load time in Rust).
   - **Strict mode isolation**: populate `M_DISC` strictly from
     `card.modes[cards::library_mode(index, mi)].tags` (never unioning all
     modes, so `[dom]` vs. `[DOM]` stay distinct), and never inherit play-mode
     windows on `CardDef.abilities`.
   - `obs.rs` writes `mode_id` into `opt_ids[5]` (`0` = card-level
     `vocab_mech`) on `Choice::Play`, `Choice::UseAbility`,
     `Choice::EmployFromHand`, and `Choice::Version` (tighten pointer checks in
     `crates/env/tests/obs.rs` from `ids[2..]` to `ids[2..5]`).
   - In Python `Policy`, options with `mode_id > 0` compute
     `vocab(vocab_id) + mech_proj(mode_mech[mode_id])` (with `id_dropout`
     touching `vocab(vocab_id)` only). In Rust `Net::load`, keep `self.vocab`
     pre-folded with `mech_proj(vocab_mech)` for fast token lookups, and keep
     `vocab_raw` + pre-projected `mode_proj` (`mech_proj(mode_mech)`) for exact
     `mode_id > 0` option lookups (verified by `train/tests/test_export.py`).

### 7.3 `obs=6` `TableView` parity, ash-heap pooling, `T_SEAT` injection, and `OptAttn`

Keep `TOK_F = 64` and `OPT_F = 24` unchanged by placing `obs=6` features into
verified collision-free slots (`F_ACTION` spans `36..51` with `N_ACTION_KINDS =
15`, `F_CALLER` spans `57..63`, leaving `6..32`, `34..36`, and `63` free on
`T_CONTEXT`):

- **Live Action / Block / Combat parity (`T_CONTEXT`, matching
  `crates/host/src/view.rs` and `docs/hazards.md`)**:
  - **Active action & block (`6..13`, 7 slots)**: `intercept / 5`,
    `flag(intercept >= stealth)` (non-linear block-success indicator replacing
    linearly redundant `stealth - intercept`), and 5-way `ActionState` one-hot
    (`Open`, `Attempt`, `Blocked`, `Declined`, `WouldSucceed`; `AsAnnounced` /
    `AfterResolution` / `AfterDiablerie` / `QueuedCombat` are already carried
    by `req.window`). Populate `F_REL[0..6]` for all `directed_seats` (giving
    `is_directed` for free via `sum > 0`). When `combat` and `referendum` are
    `None`, point `b_ptr` to the attempting/confirmed blocker
    (`Attempt`/`Blocked`) else the action target (`torpor_target`, `a.target`,
    `active_card.target`, or `combat_target`). Emit at most one
    `T_ACTION_CARD = 76` (`token_types = 77`, compile-time
    `assert!(T_ACTION_CARD >= T_EVENT + N_CHOICE_KINDS as i32)`) carrying the
    redacted public `active_card` (`[T_ACTION_CARD, library_id, acting_ptr,
    target_ptr]`, `F_MODE = mode`) while an action card is in flight.
  - **Active combat scoreboard (`13..32`, 19 slots, slot `63` spare)**:
    symmetric per combatant side `i ∈ {0, 1}` aligned with `a_ptr`/`b_ptr`,
    reading `c.combatant_side(i)`, `c.combat_range()`, and
    `pub CombatCtx::strength_now` (respecting `second_swap` per
    `docs/hazards.md`; while `combat.is_some()`, including `hunt_in_combat`,
    `referendum` never overwrites `b_ptr`): `pending_normal[2] / 6`,
    `pending_agg[2] / 4`, `eff_strength[2] / 6`, `maneuvers[2] / 3`,
    `presses[2] / 3`, per-side `no_sce[2]`, `declared_evade[2]` (`-1` dodge,
    `0` none, `+1` S:CE), `declared_strike_dmg[2] / 6`, `declared_agg[2]`, plus
    `hand_only_grapple`.
  - **Critic-only timeout clock (`34..36`, `encode_critic` only)**:
    `let rem = e.time_limit.saturating_sub(st.turn);` emitting
    `turns_left = rem as f32 / 90.0` (`34`) and `near_timeout = flag(rem <= 10)`
    (`35`), always `0.0` in `encode` (zero collision with `F_CALLER[57..63]`).
- **Live per-minion, influence-slot, and hand-sculpting features**:
  - **`T_MINION` (`6..10`)**: `live_strength / 6`, `live_bleed / 5`,
    `live_intercept / 4`, and `live_votes / 4` (fixes `F_TITLED` 1-bit aliasing
    between 1-vote Primogens and 4-vote Inner Circles).
  - **`T_SLOT` (`6..10`)**: `deficit = (cap - counters) / 11`,
    `can_influence_now`, `self_unique_dup`, and `table_contested_unique`
    (reads strictly public `in_play` and public banished slots — never
    opponents' face-down uncontrolled slots; guards `slot.card == CREATED` and
    opponent-owned banished slots).
  - **`T_HAND` (`6..9`)**: `playable_by_ready`, `playable_by_uncontrolled`, and
    `copies_in_hand / 4` (evaluated against the hand's owner in
    `encode_critic`).
- **Compact ash-heap pooling out of self-attention onto `T_SEAT[0..N]`**:
  - Ash-heap tokens had zero incoming pointers yet accounted for ~80–120 tokens
    in late 5p games. Extract ash heaps into packed integer rows `ash_ids: [B,
    A, 3]` =
    `[rel_seat, vocab_id, copies]` (**no `ash_f` tensor** — **22.7× smaller**
    than `[B, A, 64]`, coarse `ASH_BUCKETS = (0, 64, 128, 256)` to keep
    `mx.compile`'s shape cache tight).
  - Inject per-seat copy-weighted `embed_vocab(ash)` plus copy-weighted
    `observed_mech` (`108d` over each seat's `ash` library cards and owned
    in-play `T_CARD`s, shared `Linear(108, d)`) directly onto `T_SEAT[0..N]`.
- **Frugal deduplicated per-seat `SEAT_CTX` (`73d`) & `deck_mech` on
  `T_SEAT[0..N]`**:
  - Replace the flat `ctx` (`370d`) projection on `T_CONTEXT` with one shared
    `seat_ctx: Linear(73, d)` (`18.7K` params, **saving `76K` params** vs.
    `p21`) onto `T_SEAT[0..N]` (extended to `74d` in `V8`; the earlier flat
    context was deleted post-`p23`):
    - **Live board, lunge, and star (`16`)**: `ready_vampires`, `ready_allies`,
      `unlocked`, `ready_blood`, `torpor`, `lunge`, `lunged`, `prey_margin`,
      `ready_capacity`, `ready_equipment`, `live_ready_bleed`,
      `live_perm_intercept`, `star_max_cap`, `star_max_blood`, `star_max_gear`,
      `uncontrolled_invested`.
    - **Live votes and title classes (`8`)**: `ready_unlocked_votes`,
      `ready_locked_votes`, `edge_vote`, `caller_vote_margin`,
      `prince_justicar`, `baron`, `inner_circle`, `sabbat_titled`.
    - **Discipline ceiling (`29`)**: `max_disc_level[29]` (`0.0` none, `0.5`
      inferior, `1.0` superior; drops redundant `sum_disc_level[29]` since
      ready vampires on `T_MINION` already carry their individual `29d`
      disciplines via `vocab_mech`).
    - **Non-ash gameplay profile & peaks (`20`)**: the `14` action/outcome
      counts from `PROFILE[21]` (omitting the `7` `plays_*` counts already in
      `observed_mech[M_TYPES]`), plus `6` non-ash fields stored as separate
      `#[serde(default)]` fields on `Profile` (never overflowing `Counts(u32)`
      and updating `tests/obs.rs` for public draws): `max_action_stealth`,
      `max_block_intercept`, `max_bleed_declared`, `mean_bleed_declared`,
      `vote_pool_burned`, and `draws_since_combat` (the `8` `*_shown` defense/
      vote flags are already exact AST columns of `observed_mech[108]`).
  - Move viewer `deck_mech` (`216d`) injection from `T_CONTEXT` onto
    **`T_SEAT[0]`**, so `Critic` shares the exact same `deck_mech` layer across
    `T_SEAT[0..N]` (`0` extra Critic params; clean `strict=False` warm-start).
- **Masked `T_SEAT` value pooling & `ctx → opt_q`**:
  - Replace `glob = concat([ctx, mean(all_tokens)])` with
    `glob = concat([ctx, mean(T_SEAT)])` masked strictly by
    `tok_ids[..., 0] == T_SEAT` (supports 2p–6p tables; keeps ousted seats
    since their VPs determine GW) so `T_EVENT` tokens never dilute value heads.
  - Add `opt = opt + Linear(ctx)` before `opt_norm`/`opt_q` in `OptAttn` so
    pointer-less options (`Pass`, `HandStrike`, `DrawCrypt`, `UsePress`,
    `UsePrevent`) form window-conditioned queries over hand and board.

### 7.4 Full-game episode sidecar, distributional Critic, and `T_SEAT` supervision

Attach lightweight training-only heads to `T_SEAT[0..N]` (`~16.3K` total on
Policy, stripped cleanly on `.zvp` export; true PPO reward stays pure
`(VPs + 5 * GW) / 5`):

- **Subsampled full-game episode sidecar (fixes 64-step chain flushing)**:
  - Because `train/ppo.py` flushes `learner.chains` every 64 pool steps,
    `closed[learner.agent]` holds only the final ~1–15 decisions of a finished
    game — starving Q1/Q2 supervision on `P(next_oust)` and `E[return_k]`.
  - Keep PPO strictly on-policy on the 64-step stream, while keeping a per-game
    reservoir of **`20–32` subsampled observations** tagged with their
    oust-epoch across all turns (paired with a short 2–4 iter sliding queue of
    completed non-truncated, non-panic episodes so each iter has `~3,000–6,000+`
    unbiased Q1–Q4 samples). When an episode ends, emit exact ground-truth
    `(next_oust_after_epoch, winner_or_draw, vps[0..N], opp_unseen_lib_40d,
    opp_hand_8d)` to train both the distributional Critic and Policy `T_SEAT`
    aux heads on unbiased full-game Monte-Carlo targets.
- **Structured Distributional `(VP, GW)` Omniscient Critic**:
  - Uses the same `obs >= 7` `d=256, L=4` backbone (packed ash, not in
    attention), shares `deck_mech` across `T_SEAT[0..N]`, and reads Critic-only
    `turns_left`/`near_timeout` on `T_CONTEXT[34..36]`.
  - Replaces scalar MSE onto bimodal `(VPs + 5 * GW) / 5` with a per-seat
    distributional head (`Linear(d, d) + GELU + Linear(d, 12)` + `draw` logit
    `Linear(2d, 1)` from `glob`, `~69K` params — **`-62K` smaller** than
    `p21`'s `131.6K` scalar head):
    - **Joint table `GW` softmax** over `[GW_seat_0, ..., GW_seat_{N-1}, draw]`
      (never masking out ousted seats, since an ousted `>= 2 VP` seat can win
      the GW in VTES; enforces `sum P(GW_k) <= 1`).
    - **Categorical / HL-Gauss `11`-bin VP head** (`0, 0.5, ..., 5.0`) per seat,
      reconstructing `V_k = (E[VP_k] + gw_weight * P(GW_k)) / 5` for GAE.
- **Training-only `T_SEAT` auxiliary heads on Policy (`~16.3K` params)**:
  - **Opponent deck-profile head (`T_SEAT[1..N]`, `40d`, `10.3K`)**: predict
    the `40` active tactical role columns (`M_TYPES[12]` + `28` AST mechanics)
    of each opponent's remaining unseen library (`library + hand`, copy-
    weighted, Huber loss, `id_dropout=0.25` strictly on this sidecar forward
    and BC — never on PPO surrogate updates).
  - **Table-balance / oust-order heads (`T_SEAT[0..N]`, `3.9K`)**: predict
    `P(next_oust = seat k)` (masked softmax over live seats, loss masked to `0`
    on snapshots with no subsequent oust) and per-seat distributional `(GW, VP)`
    returns from public state alone.
  - **Opponent-hand belief head (`T_SEAT[1..N]`, `8d`, `2.1K`)**: predict 8
    opponent hand role bits (S:CE, prevent, grapple, bounce, wake, stealth,
    intercept, bleed-mod) from ash-heap depletion + `draws_since_combat`.
- **Pre-`p22` `€0` M6 validation probe**: add a `critic_obs` override to
  `GamePool` (so `p21` at `obs=5` can emit `obs=6` Critic data cleanly) and run
  `train.value` on `p21` self-play games to verify Q1/H1 distributional Critic
  $R^2$ lift and Turn 2/4/8 unseen-TWDA opponent-profile accuracy before
  spending cloud GPU budget.

### 7.5 Distillation (`d22`), nudge retirement, credit assignment, and `NashPG` league

- **Phase 2A (`d22`, ~120 iters) — cross-obs distillation & nudge retirement**:
  - Distilled nudged `p21` into nudge-free `d22`/`p22` (`.zvp` header
    `nudges 0`; legacy additive nudges were then deleted entirely post-`p23`).
  - Precompute the frozen teacher's `t_logp = log_softmax(p21(teacher_obs) +
    teacher_bias)` **once per iter during rollout** (`[O]` `float16`, never
    storing `obs=5` `teacher_obs` in `learner.chains` — saves `~3–5 GB` RAM and
    cuts teacher GPU work `3×`), distilling `p21 + p21_nudges` into `d22`'s raw
    un-nudged logits alongside distributional Critic warmup.
  - Retiring external nudges ends the BC-vs-Nudges logit tug-of-war and stops
    `temperature = 0.5` from doubling hardcoded biases on unseen/Star decks.
    `d22-cal` `waste` confirmed `stuck_transfer` (`2.3%`), `empty_bleed`
    (`2.4%`), `rescue` (`73.8%`), and `draw`/`idle` learn cleanly without
    nudges; only strictly-dominated `own_nightmare` (`39%`) moved to
    `chores::mask`, keeping the rest 100% learned.
- **Phase 2B (`p22`) credit assignment & optimization**:
  - **Turn-clocked GAE $\lambda$**: emit exact integer `turn: [B] i32` from
    `GamePool::observe()` and decay by `lam_t = λ_intra` (`0.995`) when
    `dt == 0` else `λ_turn ** dt` (`λ_turn = 0.94`, `dt = turn[t+1] - turn[t]`),
    preventing 12-decision combats from cutting credit by `0.54×` within one
    turn and pushing terminal VP/GW directly into `p21`'s `9%` Q1 gap.
  - **Normalized entropy targeting**: normalize both the PPO entropy bonus and
    the adaptive controller metric by `log(max(opt_n, 2))` with a recalibrated
    normalized target (`~0.30–0.40`, not raw `0.65`) so binary windows and
    40-option `MinionPhase` windows share one balanced exploration scale.
  - **`AdamW` with light weight decay** (`1e-4`, especially on residual
    `vocab.weight`) to prevent card-ID residuals from overriding `mech_proj`.
- **Winner-only open-beta BC guardrails**:
  - Keep BC strictly **winner-only** (cleanest zero-account filter for
    `zvtes-web`), with **masked label smoothing (`ε = 0.05–0.1`)** distributed
    strictly over valid unmasked options `(bias > -1e8) & (ar_o < opt_n)`,
    **cosine-tapered `bc_coef` (`0.015 -> 0.002`)**, **opponent-strength game
    weights** keyed on `record["bots"][*]["weights"]` SHA-256 prefixes (wins
    vs. `p21`/`p22` weighted above `p14`/`p18`), and a **per-deck sample cap**
    keyed on `frozenset(seat["deck"].items())`. Pair with winning-human
    `--starts`.
- **Hybrid League + `NashPG` EMA-KL**:
  - Seed `--opponents` with **both** `runs/served-p21.safetensors` and
    `runs/served-p18.safetensors` (so PFSP automatically closes `p21`'s `0.482`
    precons gap while pushing TWDA higher), and unlock rolling learner
    snapshots in **both** `train/league.py` (`League.opponents()` includes
    `learner_snapshots()` while `League.candidates()` stays frozen-only for
    evals) and `train/ppo.py` (snapshot saving & init).
  - Add `NashPG` reverse-KL to a slow EMA anchor (`pi_ema`), precomputing
    `ema_logp` (`[O]` `float16`) **once per iter during rollout** (cuts EMA GPU
    work `3×` and keeps `pi_ema` out of `_policy_chunk_fn`'s compiled state).
  - Add `vs p21+habits` and/or `2v2` mirror-pair eval checks beside
    `vs_frozen4/5` to detect 1v3 fish-farming early.

### 7.6 Guardrail refinements (`B4.1` politics and `B5` determinizer)

- **Vote-aware `B4.1` coalition politics (`crates/env/src/politics.rs`)**:
  consult `context::seat_votes`; when votes are contested, surface pool-bribe
  packages (`2–1` on Parity Shift `Allocate`, ally `ChooseSeat` on Camarilla's
  Iron Fist and Lily Prelude `[MEL]`, avoiding burn allocation onto a bribed
  `chosen` ally on *Lily Prelude*'s `Among::Any`) for non-leader opponents with
  public votes or the Edge; fix `polices_table` so a 2-VP leader burning prey's
  pool on `BurnAllocated` (where `stake(caller) == 0`) or Banishing/Expelling
  prey's minion also triggers policing, and let `polices_table` override small
  positive bribes against kingmaking ousts; restrict mandatory `min_seats: 2`
  splash points on `BurnAllocated` to predator or 0-vote seats while keeping
  full-burn predator/leader options; make `seat_favor` table-aware across
  `me`, `prey(me)`, and `predator(me)` (`4*my - 3*prey - pred`, leaving close
  self-vs-prey trade-offs open to the policy while supporting cross-table
  prey-harm votes and opposing prey bloat ahead of small self-gains, keeping
  `polices_table` and `kingmaking_oust` first), and cover `RefKind::BloodHunt`
  plus the audited `RefEffect` pool/removal/title variants in `stake()`.
- **Political guardrail defect fixes (`crates/env/src/politics.rs`,
  2026-12-25)**:
  - `seat_favor` checks `lethal_self_burn` first so any seat always opposes a
    referendum burning lethal pool from itself even when its prey burns more
    (and even as caller when a post-pass rider or *Treachery* turns the vote
    lethal).
  - `vote_mask` keeps `Choice::Pass` open (`force_free = false`) for
    non-callers once `already_passing` holds against all non-allied public
    uncast votes, Edge bonuses, granted votes, and Prisci block swings (or when
    `auto_pass` / `forced_fail` fixes the outcome), avoiding unnecessary
    over-voting and preventing masked `Pass` from inflating polling wakes while
    preserving caller free-vote casting.
  - 3-player `polices_table` lowers the leader threshold from `2 VP` to `1 VP`
    (`half_vps >= 2` when `st.living() == 3`), and `seat_favor` never forces a
    predator to vote for a `>= 1 VP` snowballing prey's political referendum on
    a 3-player table.
  - `stake` and `pool_burn_on` compute `base_pool_delta` (`gain - loss`,
    honoring gain-before-loss) plus AST `Hook::PoliticalReferendumPassed`
    `PreyBurnsPool` riders (*Lutz von Hohenzollern* and siblings, skipping
    controllers ousted by base effects per ANK 20220808) and
    `ActionCtx::caller_pool_if_passed` (*Treachery*).
  - `terms_mask` audits opponent-harm `RefEffect` targets — including optional
    follow-up picks (`Cold War` Cardinal/Regent location/seat, *The Secret Must
    Be Kept* Magaji second card, multi-seat `ChooseSeats*`, *Hand Intervention*,
    *Montecalme*, *Confiscation*, *Blood Siege*, and hostile minion-removal
    referendums) — withholding self/own-card targets while keeping optional
    `Pass` legal.
  - Head-to-head `served-p23.zvp` eval (`T=0.5`, new vs. prior `politics.rs`):
    precons `1v3` `0.910 ± 0.240 VP` / `21.1% GW` (`n=128`), precons `2v2`
    (`64` swapped deals) NEW `0.955 ± 0.163` (`20.3% GW`) vs. OLD `0.977 ±
    0.163` (`20.7% GW`); TWDA `1v3` `1.059 ± 0.257 VP` / `24.2% GW` (`n=128`),
    TWDA `2v2` (`64` swapped deals) NEW `0.977 ± 0.172` (`24.2% GW`) vs. OLD
    `0.975 ± 0.170` (`23.0% GW`) — no regression.
- **Depletion-aware `B5` determinizer (`crates/policy/src/search.rs`)**:
  replace sampling with replacement from `ash + in_play` (which over-samples
  already-spent cards) with a discipline- and observed-card-conditioned
  posterior over the library pool that subtracts seen copies and samples
  opponent hands without replacement.

### 7.7 Stage 3 (`d23` → `p23`) and post-`p22`

Scoped out of `p22` and refined from the first `241` counted online `p22` games
(`163` human wins, `67.6%` win rate across `106` distinct winning decks; owner +
Darby playtest feedback, 2026-12-18..19):

- **Implemented Rust foundation (`obs=7`, public value export + `B5 ΔV`, packed
  CPU GEMM, fast BC replay)**:
  - **`obs::Version::V7` (`crates/env/src/obs.rs`)**: widens `TOK_F` `64 -> 72`
    and `OPT_F` `24 -> 28` (retained as the minimum supported version after
    `V1`–`V6` were dropped post-`p23`):
    - Seat-role disambiguation: populates `F_PREY` (`15`) and `F_PREDATOR`
      (`16`) on `T_MINION` and `T_CARD`, adds `C7_BLEED_BOUNCED` (`64`),
      `C7_ACTOR_PREY` (`65`), `C7_ACTOR_PREDATOR` (`66`), `C7_BLEED_LETHAL`
      (`67`), `C7_BLEED_FRAC` (`68`, `min(bleed / max(target_pool, 1), 2.0)`),
      and `C7_VIEWER_UNLOCKED` (`69`, ready unlocked count `/ 4`) on
      `T_CONTEXT`, and populates `OPT_F[20..26]` (`O7_TARGET_PREY`,
      `O7_TARGET_PREDATOR`, `O7_TARGET_CROSS`, `O7_UNLOCKED_AFTER`, and on
      `DeclareBlock` even during `ActionState::Open`: `O7_BLOCK_REACHES` and
      `O7_BLOCK_MARGIN = clamp((stealth - intercept) / 5, -2, 2)`). No
      lethal-bleed chore in `chores.rs`: the network learns oust defense
      directly from `obs=7`, logit bounds, and human games (owner, 2026-12-18).
    - Keep `SEAT_CTX`'s all-ready predator bleed sum as-is (predator unlocks
      before viewer's next turn, so all ready predator minions are live threat
      when weighing blocks on prey's actions; owner, 2026-12-18).
  - **Exported public value head & opt-in `B5 ΔV` (`train/export.py`,
    `crates/policy/src/lib.rs`, `crates/policy/src/search.rs`)**: `obs >= 6`
    `.zvp` exports retain `seat_return_head` and `seat_draw_head` (`+14 KB`;
    only `opp_deck_head.`, `next_oust_head.`, `opp_hand_head.`
    stay stripped). `Net::public_value` computes `(evp0 + 5 * p_gw0) / 5`
    without option scoring (calibrated on `p22`: Q1–Q4 $R^2$ `+0.04 / +0.08 /
    +0.54 / +0.71`; offline 120-position `p22` probe raised `human_blk_win`
    agreement `47.5% -> 57.5%` at `s=10`). `NetAgent::search_dv(scale)` /
    `SearchCfg::dv_scale` enables `ΔV = V_public(leaf) - V_public(root)` leaf
    scoring (with exact terminal returns on `Step::Over` or oust with `< 2 VP`),
    keeping `B5` opt-in / off on `NETWORK`.
  - **Zero-dep packed CPU GEMM (`crates/policy/src/lib.rs`)**: `Packed` packs
    batched projection weights at `Net::load` into 8-row panels
    `[ceil(rows / 8), cols, 8]` and evaluates `4`-token × `8`-row tiles with
    packed 4-token input panels (`TB = 32`), bringing `d=256, L=4` single-core
    CPU inference to `6.22 ms/forward` (`5.90 ms/public_value`, `avg_tok=51.8`,
    `~1.8×` faster trunk GEMM and `~2.1–2.5×` faster full forward) at `<= 2e-4`
    Rust/Python parity.
  - **Fast `winner_only` BC replay loader (`crates/host/src/replay.rs`,
    `crates/py/src/human.rs`, `train/ppo.py`)**: `Replayer::new_silent` +
    `zvtes_py.replay_decisions(record, obs, winner_only=True)` skips narration,
    `OptionView` construction, critic/position encoding, and non-winner seats
    (`3.7×` faster on curated records; identical policy rows and `stopped`
    detection).
- **Implemented Stage 3 training pipeline (`train/model.py`, `train/ppo.py`,
  `train/export.py`, `train/assess.py`, `crates/env/src/habits.rs`,
  `crates/policy/src/lib.rs`, `crates/py/src/human.rs`,
  `data/p22-holdout.txt`)**:
  - **Logit bounds & distillation**: soft logit capping (`logit_cap`,
    `C * tanh(z / C)`, exported as `.zvp` `logit_cap` header and mirrored in
    `crates/policy/src/lib.rs` within `2e-4`), `logsumexp^2` z-loss
    (`z_loss_coef`), and soft-capped teacher logits (`teacher_logit_cap`) so
    `p22`'s dead `-100` logit zones stay explorable during `d23`.
  - **Unmasked-count `norm_entropy`**: divides normalized policy entropy by
    `log(max(unmasked_n, 2))` using `(arange < opt_n) & (bias > -1e8)` across
    PPO, GRU, and warmup chunks.
  - **HL-Gauss distributional Critic & alignment**: `hl_gauss_targets` (11 VP
    bins on `[0, 5]`, `σ = 0.375`, `hl_gauss_sigma`) in `distributional_loss`
    for both the Critic and Policy sidecar, plus `critic_dist_align` mixing
    HL-Gauss distributional loss on completed-episode outcomes directly into
    main PPO Critic updates (`sample_mask` zeros incomplete chains).
  - **Locked `p22` holdout, starts & rare-action BC**: stratified 24-game
    `p22` human-winner holdout slice in `data/p22-holdout.txt` (`12` 4p + `12`
    5p, `24` distinct winning decks, `7,210` winner decisions; loaded via
    `--bc-held-games @data/p22-holdout.txt`), `start_defender` alongside
    `start_winner` (50/50 when both enabled) + `start_opponent` prefix filter
    and `Start::new` readability screening, `habits::is_rare_action` tagging
    (`Choice::Diablerise`, minion-phase `Habit::Diablerie`, opponent-card
    `Habit::Burn`, and `ActionBlocksDeclined` bleed-modifiers) with
    `bc_rare_weight`, and `imitation_check()` cadence aligned to `eval_every`
    (capping `bc_fit` at `1,024`).
  - **League, selection & depth warm-start**: `vs_2v2` mixed into
    `best.safetensors` selection (`best_2v2_weight`, scaling team `2v2` GW by
    `0.5` to match `1v3` per-seat scale), archetype-stratified weak-deck
    predator pairing (`weak_matchup_decks`/`weak_matchup_rate`) alongside
    `partner_rate`, periodic hard NashPG magnet (`ema_sync_every`), and
    zero-residual depth expansion in `remap_vocab` (`L=4 -> L=6` at exact
    step-0 behavioral identity). Rejected M6 ablation branches (`opt_interact`
    and `piKL`) were trimmed from code after recording their measurements
    below.
- **Stage 3 M6 `€0` bench ablations (2026-12-19)**:
  All runs branched from a single 20-iter warm-started `d23` base checkpoint
  (`runs/m6-base`: `--resume` + `--teacher runs/served-p22.safetensors`,
  `--teacher-logit-cap 10`, `--logit-cap 15`, `--z-loss-coef 1e-4`, `--obs 7`)
  on an 8-deck bench (`2,4,5,8,9` V5 precons + `48` *Press 9 to Call the Great
  Beast*, `113` *Agnieszka*, `131` *Beauty and the Beast* weak TWDA wall/combo
  decks) for 200 PPO iterations (`1141 -> 1340`, `games=256, steps=64,
  epochs=3, minibatch=512, partner_rate=0.15, best_2v2_weight=0.35, seed=0`,
  `0` panics, `0` truncations across all 8 runs). Evaluated on `256` `1v3`
  games (`32`/deck) + `128` `2v2` games vs. `served-p22`, the locked 24-game
  `p22-holdout.txt` BC slice (`7,210` decisions, `22` rare), and `64`-game
  self-play Critic $R^2$:

  | Arm | Ablation | `1v3` VP (`256g`, `2SE`) | Precons / Wall-Combo VP | `2v2` VP (`128g`) / GW | Held-out BC (`nll` / `acc` / `<1%` / `rare`) | Critic $R^2$ (`Q1 / Q2 / Q3 / Q4`) |
  |---|---|---|---|---|---|---|
  | `m6-base` (step 0) | Warm 20-iter `d23` | `0.953 ± 0.236` (`21.9%`) | `0.838` / `1.146` | `1.055` / `46.9%` | `1.317` / `59.8%` / `5.31%` / `45.5%` | `0.116 / 0.240 / 0.329 / 0.631` |
  | `m6-pihuman` (pure BC) | 200-step BC anchor | `1.082 ± 0.256` (`23.4%`) | `0.869` / `1.438` | `0.422` / `23.4%` | `0.834` / `69.7%` / `0.71%` / `40.9%` | — |
  | **`m6-a-none`** | **(a)/(b)/(c)/(d) ref** (`none`, `λ=0.94`, HL-Gauss, `L=4`) | **`1.139 ± 0.178`** (`27.0%`) | `1.053` / **`1.281`** | **`1.025`** / `46.1%` | `1.076` / `61.4%` / **`1.79%`** / `13.6%` | **`0.250 / 0.391 / 0.452 / 0.666`** |
  | `m6-a-deepsets` | (a) `opt_interact=deepsets` | `1.096 ± 0.177` (`25.8%`) | **`1.094`** / `1.099` | **`1.029`** / **`48.4%`** | `1.066` / `62.9%` / `2.62%` / `36.4%` | `0.136 / 0.191 / 0.234 / 0.729` |
  | `m6-a-attn` | (a) `opt_interact=attn` | `1.012 ± 0.174` (`23.0%`) | `1.025` / `0.990` | `1.004` / `46.1%` | **`1.032`** / **`64.7%`** / `2.93%` / `45.5%` | `0.199 / 0.281 / 0.393 / 0.691` |
  | `m6-b-mse94` | (b) `λ=0.94`, discrete/MSE | `0.975 ± 0.162` (`20.7%`) | `1.050` / `0.849` | `1.010` / `49.2%` | `1.013` / `64.4%` / `2.12%` / `40.9%` | `0.165 / 0.259 / 0.299 / 0.650` |
  | `m6-b-hl97` | (b) `λ=0.97` + HL-Gauss | `1.096 ± 0.172` (`23.4%`) | **`1.094`** / `1.099` | `1.023` / `44.5%` | `1.059` / `62.1%` / `2.47%` / **`50.0%`** | `0.118 / 0.240 / 0.358 / 0.605` |
  | `m6-c-starts` | (c) `rare=3` + `15%` `p22` starts | `0.996 ± 0.170` (`19.9%`) | `1.050` / `0.906` | `0.961` / `43.0%` | `1.223` / `61.2%` / `5.37%` / `45.5%` | `0.249 / 0.275 / 0.284 / 0.606` |
  | `m6-c-pikl` | (c) `starts` + `piKL 0.05` | `1.002 ± 0.174` (`23.8%`) | `0.988` / `1.026` | `0.912` / `38.3%` | **`1.000`** / **`66.1%`** / `2.18%` / `45.5%` | **`0.272 / 0.358 / 0.468 / 0.785`** |
  | `m6-d-l6` | (d) zero-res warm-start `L=6` | `1.023 ± 0.174` (`21.9%`) | `0.969` / `1.115` | `0.980` / `42.2%` | `1.038` / `62.8%` / `2.69%` / `9.1%` | `0.062 / 0.106 / 0.355 / 0.718` |

  - **Selected `d23` → `p23` Stage 3 config (M6 verdict,
    [`scripts/stage3_p23.sh`](../scripts/stage3_p23.sh))**:
    1. **Direct warm-start `d23` (`obs=6 -> obs=7`, ~20–30 iters)**: `--resume`
       + `--teacher runs/served-p22.safetensors`, `--teacher-logit-cap 10`,
       `--logit-cap 15`, `--z-loss-coef 1e-4`, `--obs 7` (reaches `~1.0 VP`
       parity in 20 iters instead of 120 random-init iters).
    2. **Architecture**: keep **`d=256, L=4`** and **`opt_interact="none"`**
       (`L=6` trailed on `1v3`, wall/combo, `2v2`, and Q1/Q2 $R^2$ at `+21%`
       GPU time and `+1.58M` CPU params; `deepsets`/`attn` lifted BC only while
       trailing `none` on RL strength and Critic $R^2$, so `crates/policy`
       stays lean with zero option-interaction overhead). Defer `d=384, L=6` to
       `p24` only if full-pool `d=256` saturates.
    3. **Critic & GAE**: keep **`hl_gauss_sigma=0.375` +
       `critic_dist_align=0.5`** (`+0.164` `1v3` VP, `+0.432` wall/combo VP,
       `+0.085..+0.153` Q1–Q3 $R^2$ vs. discrete/MSE) and keep
       **`lam_turn=0.94`** (`0.97` halved Q1/Q2 $R^2$ and trimmed wall/combo
       VP).
    4. **Human anchoring & league**: keep cosine-tapered BC (`bc_coef=0.015`,
       `bc_coef_final=0.3333` → `0.005` floor, `bc_label_smooth=0.05`,
       `bc_opponent_weights="51de4a97=3,a78e7429=2"`, **`bc_rare_weight=3.0`**
       which restored rare-action acc `13.6% -> 45.5%`,
       `--bc-held-games @data/p22-holdout.txt`), light in-distribution
       `--starts data/server-records --start-opponent 51de4a97
       --start-tables 0.08 --start-winner true --start-defender true` on full
       pool, `partner_rate=0.15`, `best_2v2_weight=0.35`, and **drop `piKL`
       (`pikl_coef=0.0`)** (`0.05` dragged `2v2` `1.025 -> 0.912 VP` and spiked
       discard-keep cycling `1.5% -> 29.7%`).
- **Stage 3 (`d23` → `p23`) completion (2026-12-20 → 23, promoted
  2026-12-24)**: ran cleanly on OVHcloud `l4-90` (`mlx[cuda13]`, `~92h`, `~€69`
  of the free €200 credit, `0` panics / `0` OOMs across `251,564` games),
  peaking on final iter `2350` (`frozen_mean 2.650`, full serving-gate metrics
  in [`../DESIGN.md`](../DESIGN.md) §11.2). Hardware takeaway for `p24+`: L4
  (`300 GB/s`) was only ~15–20% faster per sample than the local M6 because
  `~52%` of wall-clock (`~115s` rollout) sat in single-threaded Python
  batching; rent only high-bandwidth GPUs (`L40S`/`5090`/`H100`) now that the
  rollout throughput pass below has landed.
- **Rollout & batching throughput (`p24` prep, 2026-12-24)**: controlled local
  M6 GPU bench (`d=256, L=4, obs=7`, 3 frozen opponents + rolling snapshots,
  1 warmup + 3 timed iters, `games=512, steps=64, minibatch=512, budget=16M`):
  - **Kept** — learner-only `rows(obs, indices)` (`6.79ms -> 0.59ms/step`,
    `11.5×`), pre-sliced `shaped(obs, idx)` + `ash_n`/`critic_ash_n` trim
    (`1.89ms -> 0.57ms` on wide `opt_n` outliers, `3.3×`), on-device
    `nn.log_softmax` + `mx.random.categorical` + `mx.take_along_axis` in
    `act()` (removing `[B, O]` `float64` host copies and Python `rng.choice`),
    and `Config.max_opponents_per_rollout=4` (`League.begin_rollout()`,
    rotating every 4 rollouts). Controlled `512`-game delta: `rollout_s`
    `10.84s -> 10.24s` (`-5.5%`), `update_s` `9.40s -> 8.27s`, total
    `20.24s -> 18.51s` (`-8.5%`, peak `6.73 -> 6.81 GB`); mid-game
    `1024`-game 7-opponent steady-state delta from `max_opponents_per_rollout=4`
    alone: `14.37s -> 13.34s` (`-7.2%`).
  - **Rejected** — `pad_rows()` float16 staging + GPU cast (`0.73ms -> 2.21ms`,
    `3×` slower than NumPy float32), `attention_budget=17.5M` vs `16M`
    (`update_s` `17.05s -> 17.17s` at `games=1024` with `+1.44 GB` peak VRAM,
    `53.91s -> 53.71s` noise at `minibatch=512`), and dual-half `2×512`
    CPU/GPU overlap (`13.41s -> 14.81s`, `+10.4%` slower due to halved GPU
    batch occupancy vs `~1.4s` `pool.act`).
- **BC bot-mask parity, gated `combat_in`, independent PPO/BC/aux clipping, and
  `League` PFSP fixes (`p24` prep, 2026-12-24)**:
  - `replay_decisions` now emits `bot_mask` via `zvtes_policy::filter_decision`,
    and `imitation()` intersects it with `shown` so unreachable `ActionBlock`
    options and masked coalition votes stop polluting BC and `bc_label_smooth`
    (filtering `p22-holdout` `7,210 -> 6,984` decisions).
  - `Policy(..., combat_gate=True)` (additive `.zvp` `combat_gate 1` header,
    off by default for `p21`–`p23` parity) gates `combat_in(c_feat)` strictly
    to `DeclareBlock`, `RedListHunt`, and Rush (`mode_mech` `M_RUSH_COMBAT` +
    `M_W_ACTION_DECLARE`) options in both MLX and Rust.
  - `g_ppo`, `g_bc`, and `g_aux` are each clipped independently (`max_norm=1.0`)
    before summing into `Learner.apply_grads()`.
  - `League.draw()` weights `+habits` frozen seats by their own
    `self.p[n + HABITS]` (preserved across resume), `League.record()` scores
    PFSP by pairwise tournament-return margin `sigmoid(2 * (ret[s] - ret[o]))`
    skipping `0-vs-0` ties, and `League.load_opponents()` disambiguates flat
    `runs/` checkpoints by stem instead of parent dir (`served-p23@2350`).
  - **200-iter M6 `3v1` ablation** (from `served-p23` iter `2350 -> 2550`,
    8-deck bench `2,4,5,8,9,48,113,131`, `games=256, steps=64, minibatch=512,
    combat_gate=True`, `0` panics / `0` truncations across both arms, evaluated
    at `temp=0.5` vs `served-p23` shark):

    | Arm | `1v3` VP (`256g`, `2SE`) / GW | `2v2` VP (`128g`, `2SE`) / GW | `3v1` cand VP / GW (shark VP / GW) | Bot-masked `p22-holdout` BC (`nll` / `acc`) |
    |---|---|---|---|---|
    | `served-p23` (step 0) | `1.020 ± 0.168` / `21.9%` | `0.631 ± 0.145` / `26.6%` | `0.975 ± 0.096` / `61.7%` (`0.891` / `18.4%`) | `1.0495` / `66.29%` |
    | **`p24-prep-ctrl`** (`3v1=0.0`) | **`0.914 ± 0.164`** / `18.8%` | **`0.695 ± 0.151`** / **`29.7%`** | `0.917 ± 0.092` / `55.9%` (`1.100` / `25.4%`) | `0.9586` / `64.98%` |
    | `p24-prep-3v1` (`3v1=0.15`) | `0.777 ± 0.148` / `14.5%` | `0.674 ± 0.142` / `25.8%` | `0.932 ± 0.096` / `59.0%` (`1.131` / `27.7%`) | `0.8727` / `68.60%` |

    **Verdict**: drop `three_vs_one_rate` (regressed `1v3` `-0.137 VP` and `2v2`
    `-0.021 VP` while shark VP/GW in `3v1` rose `1.100/25.4% -> 1.131/27.7%`).
    Note: enabling `combat_gate=True` directly on `served-p23` drops its trained
    non-combat `combat_in` residual at step 0, so `p24` should introduce
    `combat_gate=True` during `d24` warm-start distillation rather than mid-PPO.
- **Debiased omniscient Critic (`p24` prep, 2026-12-24)**:
  - Added `encode_critic_as(e, req, viewer, v)` in `crates/env/src/obs.rs` and
    `GamePool.sidecar_targets(slots, randomize_critic=True)` so every sidecar
    Critic snapshot rotates `viewer` uniformly across live seats `0..N-1`
    (independent of learner seat and deciding seat).
  - Replaced flat sidecar reservoir sampling with quarter-stratified turn
    buckets (`sidecar_bucket`: `<=12 / <=24 / <=40 / >40`, `q_cap = k // 4`)
    and folded sidecar Critic updates directly into `Trainer.update()`'s epoch
    loop (removing post-epoch `update_sidecar()` MC jerk and clipping `acc_c`
    and `g_c_side` independently to `1.0`).
  - Kept `GamePool` `time_limits=(60, 90)` unchanged per the owner call and
    human game-length audit below (`4p` p95 `48t`, `5p` p95 `61t`, `0` games
    reached `100t`; widening would worsen timeout passivity).
  - Added `exact_perspective_bias` and live-seat-only `return_gw_bias` to
    `train/position.py`, and ablated `sidecar_human_rate` (`load_human_critic`
    quarter-stratified, perspective-randomized snapshots from completed
    non-holdout human games) over 50 Critic-only warmup iterations from
    `served-p23` (`games=256, steps=64, sidecar_every=4, dist_critic_coef=0.5,
    sidecar_iters=8, critic_dist_align=0.0`, `time_limits=(60, 90)`):

    | Arm | Exact same-state `rel=0` GW bias | Self-play $R^2$ (`Q1 / Q2 / Q3 / Q4`, `96g`) | Held-out human $R^2$ (`Q1 / Q2 / Q3 / Q4`, `24g`) |
    |---|---|---|---|
    | `served-p23` (base) | `-5.56pp` | `0.318 / 0.335 / 0.566 / 0.838` | `-0.019 / -0.098 / -0.146 / +0.179` |
    | `sp-only` (`0%` human) | `+2.81pp` | `0.166 / 0.256 / 0.500 / 0.829` | `-0.062 / -0.090 / -0.082 / +0.351` |
    | **`human10` (`10%` human)** | **`+0.30pp`** | **`0.225 / 0.272 / 0.541 / 0.877`** | **`+0.198 / +0.154 / +0.125 / +0.486`** |

    **Verdict**: keep `sidecar_human_rate` (`0.10` recommended for `p24`,
    `0.0` default) and set `critic_dist_align=0.0` on `p24` (leaving
    learner-perspective `critic_dist_align=0.5` on re-introduced `+2.91pp`
    perspective bias vs `-0.91pp` without it). `human10` eliminated same-state
    `rel=0` GW bias (`-5.56pp -> +0.30pp`), raised held-out `24g` human Q1/Q2
    $R^2$ from `-0.019 / -0.098` (full-corpus `p23`: `-0.066 / -0.087`) to
    `+0.198 / +0.154`, and beat `sp-only` on every self-play quarter while
    lifting Q4 `0.838 -> 0.877`.
- **`obs=8` asymmetric entity pointers, `host_agg`, and `obs.rs` fixes (`p24`
  prep, 2026-12-24)**:
  - Split symmetric `tok_ptr(ids[2] + ids[3])` into separate `tok_ptr_a` /
    `tok_ptr_b` projections and added zero-init pre-trunk `host_agg`
    (`T_CARD -> host T_MINION` mean pool) in `train/model.py` (`Policy` and
    `Critic`) and `crates/policy/src/lib.rs` (legacy `obs <= 7` `.zvp` files
    clone `tok_ptr.weight` into both slots with `host_agg = None`; `remap_vocab`
    copies `tok_ptr.weight` into both `tok_ptr_a`/`tok_ptr_b` and zero-inits
    `host_agg.weight`, giving exact `0.00e+00` step-0 warm-start equivalence
    from `runs/served-p23.safetensors` on logits, values, and Critic).
  - Under `obs::Version::V8` (`TOK_F = 72` unchanged): populated free
    `T_MINION` slots `M8_IS_SIDE0` (`10`), `M8_IS_SIDE1` (`11`), and
    `M8_ATTACHMENT_COUNT` (`12`, attachments `/ 4.0`), fixed `T_EVENT`
    `UseAbility` card-source overwrite (preserving card source alongside
    target or actor), and tightened `hand_playability` (`H6_PLAYABLE_READY`)
    with pool affordability (respecting `defer_oust` zero-cost plays),
    `has_disciplines`, static `ControlsReady*` / `Actor*` mode requirements,
    and controlled-minion / uncontrolled-slot target checks.
  - **200-iter M6 controlled bench** (`obs=8` vs `obs=7`, warm-started from
    `served-p23` iter `2350 -> 2550`, 8-deck bench `2,4,5,8,9,48,113,131`,
    `games=256, steps=64, minibatch=512, ema_kl_coef=0.04, bc_coef=0.02,
    sidecar_human_rate=0.10, critic_dist_align=0.0`, `0` panics / `0`
    truncations across both arms, eval `temp=0.5` vs `served-p23`):

    | Arm | Rust CPU (`3×1,501` dec) / `.zvp` | `1v3` VP (`256g`, `2SE`) / GW | `2v2` VP (`128g`, `2SE`) / GW | Bot-masked `p22-holdout` BC (`nll` / `acc`) | `p22-holdout` `humanset` (`5,182` dec: fav / logp / `<1%`) |
    |---|---|---|---|---|---|
    | `obs=7` ctrl | `10.833 ms/dec` / `21.87 MB` | `1.086 ± 0.176` / `22.3%` | `0.941 ± 0.166` / `39.8%` | `0.8861` / `70.13%` | `71.0%` / `-0.868` / `2.0%` |
    | **`obs=8` cand** | `10.897 ms/dec` (`+0.064 ms`) / `22.39 MB` | **`1.135 ± 0.180`** / **`24.6%`** | `0.938 ± 0.162` / `39.8%` | **`0.8333`** / **`71.08%`** | **`72.2%`** / **`-0.799`** / **`1.6%`** |

    Head-to-head `obs=8` vs `obs=7`: `2v2` `0.996 ± 0.174 VP` / `43.8% GW`,
    `1v3` `0.959 ± 0.168 VP` / `20.3% GW`; M6 iter wall-clock `15.35s -> 16.57s`
    (`+7.9%`). **Verdict**: promote `obs=8` for `p24` — cuts held-out BC NLL
    `-0.0528`, lifts unseen `p22-holdout` `humanset` `+1.2pp` (`<1%` collapse
    `2.0% -> 1.6%`), adds `+0.049 VP` / `+2.3pp GW` in `1v3` vs `served-p23`,
    and costs only `+0.064 ms/dec` on CPU (`<< 0.5 ms` budget).
- **Post-`p23` passivity watch & `p24` reward-shaping candidate (2026-12-24)**:
  initial owner playtest found `p23` clearly stronger than `p22` but somewhat
  passive — matching rollout game length drifting `43.3 -> 53.4` turns across
  `p23` (`p22`: `39.7 -> 45.7`), well above real human-played full games to
  `last_standing` on `engine.krcg.org` (`data/server-records/` through
  2026-12-20, `TURN_LIMIT = 100`, excluding early `humans_ousted` stops:
  **4p** `n=213` mean `35.3` / med `34.0` / p90 `45.0` / p95 `48.0` / max `67`,
  `8.8` rounds; **5p** `n=107` mean `47.3` / med `45.0` / p90 `59.4` / p95
  `61.0` / max `85`, `9.5` rounds; **0** games reached `100`). Waiting for
  wider player feedback (`WATCH.md`); if confirmed, ablate on M6 before `p24`
  — preserving a non-zero survival floor over getting ousted (`0.0`) so behind
  bots still defend rather than folding, while making pool-hoarding for
  `0.5 VP` clearly dominated by investing pool into influence/board power to
  oust (today `1 VP` is only `2×` a `0.5 VP` timeout survival under linear
  `vps + 5*gw`). Candidate convex VP schedule from owner: `0 -> 0`,
  `0.5 -> 0.1`, `1 -> 1`, `2 -> 4`, `3 -> 9`, `4 -> 10`, `5 -> 11` (convex
  `VP²` up to the 3-VP GW lock, then `+1`/VP, with half-VPs and `2`/`2.5`-VP
  GW bonus handled cleanly; maps directly onto the distributional Critic's
  existing 11-bin VP head as `sum_b p(b) * R[b]`, leaving real VTES scoring
  intact for evals), optionally paired with table-size-scaled `time_limits`
  (~`12–15` rounds) rather than flat `(60, 90)`.
- **`served-p23` policy failure-mode diagnostic & `p24` verdicts (2026-12-25)**:
  measured on `runs/served-p23.zvp` (`obs=7`, `nudges=0`, `coalition=1`,
  `logit_cap=15`) across `384` 4p self-play games at served `T=0.5` (`96`
  precons + `128` TWDA + `96` *Smiling Jack*-targeted + `64` *On the Qui
  Vive*-targeted; `avg 48.4–49.9` turns, `4.2%–7.8%` timeouts), `64` TWDA 4p
  games at `T=1.0`, controlled counterfactual probes (`80` stripped-board
  `InfluenceTransfers` states, `37` real `MasterPhase` *Smiling Jack* offers),
  strictly full-read `data/p22-holdout.txt` (`15` full-read / `24` prefix
  unseen human wins), and the full readable human-winner corpus (`305` games in
  `data/records` + `data/server-records`, auditing BC coverage):

  | Failure mode | `served-p23` self-play (`T=0.5`, `384` 4p games) | Held-out `p22-holdout` (human vs `p23 P(0.5)`) | Full human-winner corpus (`305g`, BC audit) | Root cause |
  |---|---|---|---|---|
  | **1. `DrawCrypt` blindness** (`0` ready vamp, `0` unc, `>=4` tr, `pool>=5`) | **`9.1%` (`6/66`)** drawn, `89.4%` passed (precons `0/6`, TWDA `4/27`, `0` ready min `1/35 = 2.9%`; TWDA `T=1.0` `1/4`). Counterfactual `0` in-play/`0` unc: `P(0.5)` `0.1% / 0.3% / 1.2% / 10.2%` at `pool = 5/8/12/18` (`dLogit = -4.32..-1.96`, `0/80` top-1 at `pool <= 12`). | Human `1/1 (100%)` vs `p23` **`0.7%`** (`dLogit = -2.49`). (`>0` ready, `0` unc: human `30.8%` vs self-play `9.6–15.4%`.) | Only **`2` stranded examples** (`2/2 = 100%`, `p23 1.0%`) and `129` empty-unc (`65/129 = 50.4%`) in the whole BC corpus. | Severe BC/exploration starvation post-nudge retirement (`P(T=1) = 2–6%` never explores a 3–5 turn payoff under `lam_turn=0.94`), plus pointer-less zero-feature `Choice::DrawCrypt` (`[37,0,0,0,0,0]`) and smooth `uncontrolled/6` scalar. |
  | **2. Suicidal *Smiling Jack*** (`pool <= 6` or net pool drain) | **`97.4%` (`189/194`)** overall; **`96.2%` (`25/26`)** at `pool <= 6` (`68.0%` ousted `<=3r`); **`97.6%` (`82/84`)** under net drain; **`97.7%` (`85/87`)** union (`T=1.0`: `15/16 = 93.8%`). Counterfactual `pool = 25 -> 2`: `dLogit = +12.09 -> +9.20`, **`98.0%` (`37/37` top-1) even at `pool = 2`**. | Human `1/2 (50%)` vs `p23` **`99.9%`** (`dLogit = +9.28`); `0` human offers at `pool <= 6`. | **`0` offers at `pool <= 6`** (`10/19 = 52.6%` overall, `1/3` at `pool 7..12`, `p23 99.2%` / `100%` top-1). | Saturated `+10..+13` 0-cost Master logit prior (`P(Pass) ~ 1e-5` kills PPO exploration); `M_POOL_BURN` conflates opponent burn with mandatory controller upkeep (`PoolToCounter`); no `self_unlock_drain` feature in `obs`. |
  | **3. Endgame passivity** (0-action minion-phase pass w/ unlocked minion) | **3+ alive**: `28.4%` (`3,430/12,093`; precons `31.7%`, TWDA `26.9%`, `T=1.0` `22.5%`). **Heads-up (`2` alive)**: **`11.4%` (`213/1,863`)** (`17.9%` behind/tied vs `4.5%` ahead; TWDA `19.8%` behind, `T=1.0` `11.0%`). **Lethal drain (any)**: **`26.7%` (`300/1,122`)** (TWDA `32.7%` vs `T=1.0` `17.7%`). **Heads-up + lethal**: **`23.6%` (`70/296`)**; **union**: **`16.5%` (`443/2,689`)**. | 3+ alive: human `3.0%` (`4/134`) vs `p23 9.6%`. Heads-up: human `3.3%` (`1/30` full-read) vs `p23 5.3%`. Lethal drain: human `0/19 (0%)` vs `p23 5.8%`. | 3+ alive: human `4.0%` (`59/1,490`) vs `p23 13.9%`. Heads-up: human `3.1%` (`8/256`; behind `1.4%` vs `p23 7.5%`). Lethal drain: `3.0%` vs `p23 10.6%`; heads-up + lethal: **`0/22 (0%)` vs `p23 13.7%` (`18.2%` top-1)**. | Linear `vps + 5*gw` rewards `0.5 VP` timeout-turtling when behind; `T=0.5` sharpens single `Pass` over split minion actions (`17.7% -> 32.7%` under lethal drain); `obs` lacks explicit `alive_seats`/`heads_up` and `self_unlock_drain`. |
  | **4a. Zero-stealth bleed mods into active blocks** | **`19.3%` (`96/498`)** into winning blocks (`ic >= stealth`; **`79.2%` blocked**), **`60.5%` (`141/233`)** into losing blocks (`ic < stealth`), **`32.4%` (`237/731`)** into all `Attempt`s (`41.4%` blocked), `51.2%` into `Open` (`29.9%` blocked), `72.7%` in safe `WouldSucceed` (`2.3%` blocked). | `Attempt` winning: human **`0/7 (0%)`** vs `p23` **`21.4%`**; all `Attempt`: human **`0/15 (0%)`** vs `p23` **`33.9%`** (24-game prefix `0/17` vs `30.1%`, `dLogit = +0.34`). | `Attempt` winning: human **`1.2%` (`2/161`)** vs `p23 9.5%`; losing: **`0/104 (0%)`** vs `p23 32.0%`; all `Attempt`: **`0.8%` (`2/265`)** vs `p23 18.3%` (`P(T=1)=24.2%`). | **`obs=7` already has `C6_STATE[Attempt]`, `C6_BLOCK_REACHES`, and `mode_mech[M_BLEED/M_STEALTH]`**; bug is asymmetric BC weighting — `habits::is_rare_action` upweighted `ActionBlocksDeclined` plays (`3×`) without upweighting paired `Attempt` passes (`99.2%` human Pass). |
  | **4b. Redundant *On the Qui Vive* wakes** | **`57.9%` (`752/1,299`)** wasted (no block & no follow-up reaction; precons `54.3%`, TWDA `61.7%`, `T=1.0` `76.0%`; non-OtQV wakes `57.5%`). **Already-awake minion double-woken `25.3%` (`96/380`; TWDA `40.7%`)**. Window waste: `ActionBlocksDeclined` **`89.8%` (`168/187`)**, `ActionBlock/Attempt` **`92.8%` (`103/111`)**, `ActionAfterResolution`/`ReferendumPolling` **`100%` (`46/46`)**, `Open` `44.9%`. `61.8%` of waste had `>=1` unlocked minion; `35.9%` unreachable w/ no hand reaction. | OtQV wasted: human `2/10 (20.0%)` full-read (`2/12 = 16.7%` prefix); `Declined/WS/Blk`: human `1/38 (2.6%)` vs `p23 3.5%`. | OtQV wasted: human **`21.6%` (`27/125`)** (`ActionBlocksDeclined` `1/9 = 11.1%`); non-OtQV wakes **`8.5%` (`11/129`)**; already-awake double-wakes **`0/69 (0.0%)`** vs `p23 P(T=1)=13.0%` (`P(T=0.5)=4.6%`). | **Direct `obs` blindness**: `ActionCtx::woken` is missing from `T_MINION` in `obs=7` and `obs=8` (`F_LOCKED` stays `1.0`, causing `25–41%` double-wakes), and `O7_BLOCK_REACHES`/`O7_BLOCK_MARGIN` are omitted on `Effect::Wake` plays; 0-cost wake cycling adds noisy RL draw bias. |

  **`p24` action verdicts (ordered by leverage, all M6-ablatable before cloud
  launch; no per-card masks or blanket nudge revivals)**:
  1. **`obs` additions (zero tensor-width bump, bundle into `obs=8` before
     `p24` or as `obs=9`)**:
     - Add `M_WOKEN` (`a.woken.contains(&id)`) on `T_MINION` (free slot `13`)
       and populate `O7_BLOCK_REACHES` / `O7_BLOCK_MARGIN` on `Effect::Wake`
       `Choice::Play` options so the policy directly sees already-awake minions
       and whether waking reaches stealth (directly attacks mode **4b**).
     - Add `alive_seats / 5.0` (or `is_heads_up`) on `T_CONTEXT` (free slot
       `70`) and `self_unlock_drain` (mandatory public unlock-phase pool/blood
       drain from *Smiling Jack*, *Anarch Revolt*, *Constant Revolution*,
       *Dragonbound*, *Tension in the Ranks*, and `PoolToCounter` controller
       riders) on `T_SEAT` / `SEAT_CTX`, plus flag mandatory controller-upkeep
       cost in `mech.rs` (directly attacks modes **2** and **3**).
     - Point `Choice::DrawCrypt`'s `ptr_a` at `T_SEAT[0]` and expose crisp
       `is_empty_unc` / `is_stranded_crypt` flags in `OPT_F` free slots
       `26..28` (directly attacks mode **1**).
  2. **Symmetric BC rare-action weighting (`crates/env/src/habits.rs`, zero
     `obs` cost)**:
     - Extend `is_rare_action` (`bc_rare_weight=3.0`) to cover: (a) **passing**
       when a zero-stealth bleed modifier is offered in `ActionState::Attempt`
       (`263/265 = 99.2%` human passes — pairs symmetrically with existing
       `ActionBlocksDeclined` play upweighting, directly fixing mode **4a**);
       (b) `Choice::DrawCrypt` when `uncontrolled.is_empty()` and `pool >= 5`
       (`67` human draws, directly helping mode **1**); and (c) wake decisions
       and wake-window passes in `ActionBlocksDeclined`, `ActionBlock/Attempt`,
       `ActionAfterResolution`, `ReferendumPolling`, and already-woken states
       (helping mode **4b**).
  3. **Reward shaping & exploration/logit regularization (M6 ablation before
     `p24`)**:
     - Ablate the owner's **convex VP reward schedule** (`0 -> 0`,
       `0.5 -> 0.1`, `1 -> 1`, `2 -> 4`, `3 -> 9`, `4 -> 10`, `5 -> 11`) with
       table-size-scaled `time_limits` (`~12–15` rounds) to eliminate
       `0.5 VP` timeout-turtling (primary fix for mode **3**, also boosts
       long-horizon `DrawCrypt` investment in mode **1**).
     - Ablate stronger logit regularization (`z_loss_coef` `1e-4 -> 3e-4` or
       `logit_cap` `15 -> 12`) plus including *Smiling Jack* / pool-drain decks
       in `weak_matchup_decks` / low-pool `--starts` so 0-cost Master logits do
       not saturate at `+12` (`P(Pass) ~ 1e-5`) and PPO can explore holding
       back *Smiling Jack* at low pool (primary RL fix for mode **2**).
     - Only if M6 ablations of (1)–(3) still leave stranded `DrawCrypt`
       below `80%`, test a strictly bounded `chores::mask` fallback withholding
       `Pass` solely when `ready_minions == 0 && uncontrolled.is_empty() &&
       pool >= 5 && crypt > 0` with `DrawCrypt` as the sole non-Pass option
       (never masking general wakes, bleed modifiers, or *Smiling Jack*).
- **`served-p23` strictly-dominated & self-contradictory play diagnostic &
  `p24` verdicts (2026-12-25)**: measured on `runs/served-p23.zvp` (`obs=7`,
  `nudges=0`, `coalition=1`, `logit_cap=15`) across `480` 4p self-play games at
  served `T=0.5` (`96` precons + `128` TWDA + `64` vote-targeted + `64`
  bleed-reduction-targeted + `64` *Andre LeRoux* + *Enkil Cog* + `64` *Pulled
  Fangs*; `avg 51.3` turns, `2.9%` timeouts, `387.6k` decisions), `64` TWDA 4p
  games at `T=1.0`, `40`-seed controlled counterfactual probes (*Andre LeRoux*,
  zero-blood *Pulled Fangs* 1st & same-turn 2nd rescue, *Telepathic Counter* in
  `Open` vs `Declined`), `data/p22-holdout.txt` (`15` full-read / `24` prefix
  unseen human wins), and the full readable human-winner corpus (`305` games in
  `data/records` + `data/server-records`; `1,072` all-human-seat games):

  | Failure mode | `served-p23` self-play (`T=0.5`, `480` 4p games) | Held-out `p22-holdout` (human vs `p23 P(0.5)`) | Full human-winner corpus (`305g`, BC audit) | Root cause |
  |---|---|---|---|---|
  | **1. Same-cost inf vs. sup discipline plays** (`134` AST-strict same-cost pairs, excl. paid unlocks) | **`7.4%` (`292/3,944`)** all strict (`8.7%` `286/3,296` non-bleed, `0.9%` `6/648` bleed; precons `12.8%`, TWDA `T=0.5` `4.0%`, `T=1.0` `11.5%`). Pure AST-identical scalar pairs: **`7.6%` (`210/2,771`)** (`12.8%` precons, `14.1%` TWDA `T=1.0`). Top: *Hidden Strength* `32.1%`, *Bewitching Oration* `25.9%`, *Hunger of Marduk* `17.2%`, *Earth Control* `24.3%`, *Soul Burn* `36.8%`, *Forgotten Labyrinth* `11.9%`, *Indomitability* `11.5%`. | Human **`0/67` (`0.0%`)** (`0/46` full-read) vs `p23` cond `P(0.5\|play)` **`26.3%`** (`P(1.0)=35.0%`, `top1_inf=13.4%`, `dL(sup-inf)=+0.69`). | Human **`1/594` (`0.17%`)** (`1` *Blur*; `0%` bleed/stealth/combat_dmg/intercept/prevent/votes) vs `p23` cond `P(0.5\|play)` **`21.6%`** (`P(1.0)=30.5%`, `top1_inf=9.4%`, `dL=+1.03`). | `66/134` (`49.3%`) strict pairs have **identical `mode_mech[73..108]` AST vectors** because only `M_BLEED_MAG` encodes scalar magnitude (`M_STEALTH`, `M_INTERCEPT`, `M_PREVENT`, `M_VOTE_PUSH`, `M_MELEE_DAMAGE`, `M_RANGED_STRIKE` are binary `1.0`); non-bleed same-cost strict upgrades are strictly dominated. |
  | **2. Voting both for & against same referendum** | **`1.4%` (`80/5,793`)** multi-vote ref-seats, **100% (`80/80`) when `vote_mask` returned `None`** → **`30.4%` (`80/263`)** of unmasked multi-vote ref-seats (precons **`57.1%`**, TWDA `T=0.5` `26.7%`, `T=1.0` **`42.9%`**, vote-targeted `28.0%`). Per unmasked opp-vote offer: **`8.8%` (`81/918`)** (`22.9%` precons). Top: *Camarilla's Iron Fist* (`21`), *Banishment* (`13`), *Consanguineous Boon* (`10`), *Ancilla Empowerment* (`9`), *Anarchist Uprising* (`5`), *Cold War* (`5`). | Human unmasked multi-vote **`0/4` (`0.0%`)** (`0/8` prefix; `1/15` / `1/28` opp-vote offer) vs `p23` **`50.9%`** (`top1=46.7%`; prefix `46.9%` / `42.9%`). | Human unmasked multi-vote **`0/55` (`0.0%`)** (`2/220 = 0.9%` opp-vote offers; `3/810 = 0.4%` all) vs `p23` **`40.1%`** (`P(1.0)=42.4%`, `top1=39.5%`). | `politics::vote_mask` already masks `94.1%` (`14,714/15,632`) of opp-vote offers, so PPO never learns vote consistency; when `seat_favor == None`, `vote_mask` does not check `r.records` for prior votes by `me`, and `T_REFERENDUM` omits `viewer_voted_for/against`. |
  | **3. Bleed reduction before blocking same action** (pure `ReactionDuringAction` reduce, also legal in `Declined`) | Played in `Open` **`30.0%` (`131/437`)** (`28.3%` `113/399` w/ reachable block; TWDA `T=0.5` `62.1%`, `T=1.0` `53.1%`), `Attempt` **`35.7%` (`119/333`)** (safe `Declined` `37.8%`). Of `230` early-reduced actions, **`85.7%` (`197/230`)** then declared a block on the **same action** (**`43.9%` `101/230`** self-blocked, `4.8%` bounced); **`70.4%` (`197/280`)** of blocked actions holding early reduce played it before blocking. Counterfactual (*Telepathic Counter* in `Open` w/ reachable block, `40` seeds): `P(0.5)=26.9%` (`P(1.0)=42.0%`, `dL(TC-Blk)=-0.85`). | Human `Open` `1/9 (11.1%)` (`1/13` prefix), `Attempt` **`0/9 (0.0%)`**, **before-block `0/5 (0.0%)`**, `Declined` `3/3 (100%)`, vs `p23` `Open` `18.4%`, `Attempt` `24.4%`. | Human `Open` `12.9%` (`26/201`, reaction cycling), `Attempt` **`5.5%` (`6/109`)**, **before-block `7.7%` (`5/65`, `1/31 = 3.2%` self-blocked)**, `Declined` **`63.5%` (`73/115`)**, vs `p23` `Open` `20.0%`, `Attempt` **`35.9%`**, `Declined` `44.3%`. | Exact defender-side mirror of `eb33ff5a` mode 4a: `obs=7` already carries `C6_STATE[Open/Attempt/Declined]` and `M_BLEED_REDUCE`, but zero-cost immediate draw/replace yields noisy RL bias in `Open`/`Attempt` and `habits::is_rare_action` lacks symmetric `Open`/`Attempt` vs `Declined` weighting. |
  | **4. Out-of-turn *Andre LeRoux* on *Enkil Cog*** (and unusable *Andre* triggers) | **OOT (*Enkil Cog*, `active != seat`, `acting != Andre`)**: **`85.7%` (`6/7`)**; **own turn, Andre locked/torpor/bled**: **`92.6%` (`87/94`)** (TWDA `96.3%`, `T=1.0` `81.2%`); valid ready `93.7%`, self-bleed `99.3%`. Counterfactual (`40` seeds): OOT *Enkil Cog* **`P(0.5)=91.4%` (`100%` top-1, `dL=+1.21`)**, own-turn locked **`93.4%` (`+1.36`)**, `bled_this_turn` `67.6%` (`+0.39`) — indistinguishable from valid ready (`91.6%`, `+1.24`). | `0` offers. | `0` OOT *Enkil Cog* offers; own-turn Andre unusable **`0/12` (`0.0%`)** vs `p23` **`42.4%`** (`top1=41.7%`); own-turn ready `38/60 (63.3%)` vs `p23 66.0%`. | Rare card (`6/126` TWDA decks, `2/126` w/ *Enkil Cog*, `0` human OOT examples) trained into an unconditional `+1.2` free-ability click; `T_CONTEXT` lacks explicit `C_OWN_TURN` (`st.active == viewer`). |
  | **5. Same-turn double-rescue of zero-blood *Pulled Fangs* vampires** | **1st rescue (`0`-blood + PF)**: **`41.2%` (`103/250`)** (TWDA `57.6%`, `T=1.0` `83.3%`, identical to `42.8%` no-PF control); **2nd+ same-turn rescue**: **`73.3%` (`33/45`)** (TWDA `100%` `4/4`). **`134/136` (`98.5%`)** bounced straight back to torpor via `settle_hunts_to_torpor`, causing **`28` same-turn double-rescues**. Counterfactual (`40` seeds): 1st rescue **`P(0.5)=97.8%` (`100%` top-1, `dL=+2.19`)**, 2nd same-turn rescue **`99.2%` (`100%`, `+2.69`)** vs no-PF control (`99.2%`, `+2.81`). | Human `0`-blood PF **`0/10` (`0.0%`)** prefix vs `p23 13.4%` (`top1=20.0%`); `>=1`-blood PF `1/1 (100%)`. | Human `0`-blood PF 1st rescue **`1/45` (`2.2%`)** (`8×` below `17.3%` no-PF control); **same-turn double-rescue `0/1` (`0.0%`, `0` incidents in `1,072` human games)**. | `obs=7` lacked `host_agg`, `T_MINION` lacks `M_HUNTS_TO_TORPOR` (`st.hunts_to_torpor(id).is_some()`), `mech.rs` collapses `HostHuntsToTorpor` into generic `M_REMOVAL`, and `habits::choice` unconditionally force-rescues `0`-blood PF targets in `+habits` opponents. |

  **`p24` action verdicts (honoring `docs/principles.md` & `rules-qa 17.4` —
  engine legality untouched, zero per-card masks for non-dominated choices)**:
  1. **Strictly-dominated agent guardrails & `habits` fix (implemented, zero
     retrain, AST/state-derived only)**:
     - **`crates/policy/src/chores.rs` (modes 1 & 5)**: (a) `is_dominated_play`
       withholds a `Choice::Play { card, mode: m_inf, actor, target }` whenever
       `req.options` co-offers a same-`(card, actor, target)`, same-cost
       (`terms` and `limit` identical, no added cost/drawback, no `CardMode`
       rider/ability dependency) AST-strictly-superior mode `m_sup` —
       **explicitly excluding `BleedMod` upgrades** (*Archon Investigation* at
       bleed `>= 4`) and paid-cost riders (`UnlockActingForActorBlood`,
       `UnlockForCorruption`); (b) `habits::is_futile_torpor_rescue` withholds
       plain own-minion `ActionKind::Rescue` when `st.active == seat &&
       blood == 0 && !v.locked && st.hunts_to_torpor(t).is_some() &&
       st.rescue_discount(acting, t).1 == 0` and another option exists (leaving
       out-of-turn rescues, locked victims, *Saulot's Healing Touch* gain
       rescues, `BurnCard` on *Pulled Fangs*, and `>= 1`-blood rescues open).
     - **`crates/env/src/politics.rs::vote_mask` (mode 2)**: when `seat_favor`
       returns `None` and `committed_favor` finds non-canceled
       `by_methuselah()` votes by `me` on one side in `r.records`, withholds
       opposite-side votes and wrong-side vote-push cards in the same
       referendum while keeping `Pass` (abstaining) open.
     - **`crates/env/src/habits.rs` (mode 5)**: excludes
       `is_futile_torpor_rescue` targets from forced `Habit::Rescue` in
       `+habits` training opponents.
  2. **No chore mask on modes 3 & 4 (non-dominated VTES plays)**:
     - Early `ReactionDuringAction` bleed reduction (mode **3**) can cycle in
       `Open` to dig for intercept/wake/bounce (`12.9%` in human winners), and
       *Andre LeRoux* (mode **4**) is a single low-frequency card whose `-1`
       bleed can legally dodge *Archon Investigation* at bleed `>= 4`. Both
       stay unmasked and are addressed via `obs`/`mech` + BC below.
  3. **`p24` `obs`/`mech` & symmetric-BC bundle (fold with `eb33ff5a` `p24`
     prep, sequenced after `obs=9` target-polarity)**:
     - **`obs` free slots (zero tensor-width bump)**: `M_HUNTS_TO_TORPOR` on
       `T_MINION` (slot `14`, beside `M_WOKEN` `13`), `C_OWN_TURN`
       (`st.active == viewer`) on `T_CONTEXT` (slot `71`, beside `alive_seats`
       `70`), and `viewer_voted_for` / `viewer_voted_against` on
       `T_REFERENDUM`.
     - **Appended `mech.rs` columns (preserving frozen `obs <= 9` parity &
       exact step-0 warm-start)**: append normalized scalar magnitude columns
       for stealth, intercept, bleed-reduce, prevent, votes, and combat damage
       (past frozen `obs <= 9` columns `0..110`, mirroring `M_BLEED_MAG` beside
       `M_BLEED`) plus `eb33ff5a`'s mandatory controller-upkeep bit
       (`PoolToCounter`), keeping legacy `mech` widths zero-padded on load.
     - **Symmetric BC rare-action weighting (`crates/env/src/habits.rs`)**:
       extend `is_rare_action` (`bc_rare_weight=3.0`) to upweight human choices
       when pure `ReactionDuringAction` bleed-reduction options are offered in
       `ActionState::Open`/`Attempt` (`87–95%` human pass/block) paired
       symmetrically with `ActionState::Declined` bleed-reduction plays
       (`63.5%` human play), plus `ActionWouldBeSuccessful` vampire-ability
       passes (`0/12` unusable *Andre*).
- **`obs=9` target-polarity blindness audit, AST encoding, and M6 ablation
  verdict (`p24` prep, 2026-12-25)**:
  - **Diagnostic audit on `runs/served-p23.zvp`** (`obs=7`, `nudges=0`,
    `coalition=1`, `logit_cap=15`) across `416` 4p self-play games at served
    `T=0.5` (`96` precons + `128` TWDA + `128` targeted masters/skills + `64`
    *Martyr's Resilience* slice; `353,984` decisions) plus `64` targeted games
    at `T=1.0`, locked `data/p22-holdout.txt` (`24` games, `7,194` winner
    decisions), and the full readable human-winner corpus (`314` games in
    `data/records` + `data/server-records`, `71,193` decisions). "Both-legal"
    counts decisions offering both right- and wrong-polarity targets; "all"
    includes wrong-only offers:

    | Target-polarity class | `served-p23` self-play (`T=0.5`, `416` 4p games) | Held-out `p22-holdout` (human vs `p23 P(0.5\|play)`) | Full human-winner corpus (`314g`, human vs `p23`) | Root cause |
    |---|---|---|---|---|
    | **Hostile targeted masters on own minions** (*Fame*, *Haven Uncovered*, *Pentex(TM) Subversion*, *Misdirection*, *Society of Leopold*, *Dirty/Hand Contract*, *Vampiric Disease*, *Shakar*, *Rötschreck*) | **`72.6%` (`491/676`)** both-legal (`73.9%` precons, `66.2%` TWDA, `67.1%` targeted, `79.3%` Martyr slice; `T=1.0` `70.4%`). Per-card: *Fame* `61.9–76.6%`, *Haven* `66.7–82.1%`, *Misdirection* `66.7–94.4%`, *Pentex* `20.0–50.0%`, *Society* `41.7–75.0%`. | Human **`0/2` (`0.0%`)** vs `p23` **`82.1%`** (`top1_w=87.5%`). | Human **`0/51` (`0.0%`)** vs `p23` **`70.7%`** (`top1_w=77.1%`; *Fame* `77.0%`/`97.9%`, *Haven* `89.5%`/`98.9%`, *Pentex* `56.4%`, *Misdirection* `80.5%`). | `mode_mech` omitted `def.riders`/`def.abilities` on `PutOnTarget` modes (collapsing *Fame*, *Haven*, *Vessel*, *Society* to identical `M_PERMANENT=1`), `mech` had no polarity axis, and `OPT_F` aliased self-targeted and untargeted options (`O7_TARGET_*=0`). |
    | **Discipline skill cards on opponents** (`Master: Discipline`) | **`19.5%` (`92/471`)** both-legal (`23.7%` precons, `12.5%` TWDA, `20.7%` targeted; `T=1.0` `20.6%`), **`39.8%` (`251/630`)** all plays (`51–55%` when wrong-only). Worst: *Oblivion* `42.1–50.0%`, *Animalism* `40.0–43.1%`, *Dominate* `44.4%`, *Protean* `25.0–27.7%`. | `0` both-legal offers. | Human **`0/16` (`0.0%`)** both-legal (`3/15 = 20.0%` intentional Trifle *Oblivion* cycling when wrong-only — proving why per-card masks must not be added, `rules-qa 17.4`) vs `p23` **`11.8%`** (`T=1.0` `20.8%`), `52.9%` wrong-only. | Missing `O8_TARGET_SELF` vs `O8_TARGET_OPP` and explicit polarity alignment against `GainDiscipline` modes. |
    | **Other beneficial masters on opponents** (*Vessel*, *Charisma*, *Giant's Blood*, *Life in the City*, *Libertas*) | **`10.5%` (`76/722`)** both-legal (`T=1.0` `16.1%`), driven by *Vessel* **`17.0%` (`59/347`; `T=1.0` `33.3%`)** and *Charisma* **`31.9%` (`15/47`)** (*Giant's Blood* `0.4%`). | Human **`0/13` (`0.0%`)** vs `p23` *Vessel* **`45.9%`**. | Human **`0/106` (`0.0%`)** both-legal vs `p23` **`10.3%`** (*Vessel* `22.2%`). | Same `PutOnTarget` rider blindness (*Vessel* / *Charisma*) + missing target ownership/polarity alignment. |
    | **Targeted combat prevention on opponents** (*Martyr's Resilience*) | **`50.9%` (`27/53`)** both-legal (`50.0%` TWDA, `55.6%` targeted, `50.0%` `21/42` Martyr slice), **`59.4%` (`38/64`)** all plays (`P(w\|play)=45.4–62.1%`, `top1_w=42.4–80.0%`). | `0` offers. | `2` offers (`0` plays), `p23` `P(w\|play)=28.7%` (`T=1.0` `38.8%`). | `M_PREVENT` did not encode beneficial target polarity and `OPT_F` lacked `target_self` / polarity match bits on `TargetKind::Minion` combat plays. |
    | **Other targeted non-masters** (*Seduction*, *Rewilding*, *CrimethInc.*) | `hostile_other` `4.3%` (`12/276`) both-legal. | — | Human `hostile_other` `0/48` vs `p23 8.8%` (*Rewilding* `96.6%`); *CrimethInc.* `0/7` vs `p23 79.4%` (`100%` top-1 wrong). | Same missing AST polarity & ownership alignment. |

  - **Implementation (prototyped as `obs=9`, collapsed into `obs::Version::V8`
    post-`p23`; zero per-card masks, `V7 -> V8` warm-start compatible)**:
    - **`crates/env/src/mech.rs`**: appended 2 pure-AST columns past `V7`'s
      columns `0..108` (`M_TARGET_BENEFICIAL = 108`, `M_TARGET_HOSTILE = 109`;
      `OPP_DECK_DIM = 40` untouched). `mode_target_polarity(m, def)` inspects
      targeted `ModeDef` effects/layers (`TargetKind::Minion | Card | Seat`)
      plus the attached permanent's `CardDef` `riders` and `abilities`
      (skipping host curse-escape actions containing `BurnCard`, `BurnSource`,
      or `MoveSourceToTarget` so *Haven Uncovered* and *Society of Leopold*
      stay purely hostile; dual-polarity effects like `RemoveTargetForPool` on
      *Golconda: Inner Peace* set both `(true, true)`).
    - **`crates/env/src/obs.rs`**: widened `OPT_F` `28 -> 32` (`E_OPT + OPT_F
      = 40 <= TOK_F = 72`; active under `obs::Version::V8`). Populates
      `O8_TARGET_SELF = 28`, `O8_TARGET_OPP = 29`, `O8_POLARITY_MATCH = 30`,
      `O8_POLARITY_MISMATCH = 31` from target seat ownership and
      `mode_id_target_polarity` (plus `TakeAction` `Rescue` beneficial /
      `Diablerie | BurnImbued | RedListHunt` hostile). Match and mismatch fire
      only on unambiguous polarity (`ben ^ hos`), leaving dual-polarity cards
      neutral `(0, 0)` and `V7` slots `28..32` at `0.0`.
    - **Compatibility & parity (`crates/policy`, `crates/py`,
      `train/model.py`)**: `Net::load` and `remap_vocab` zero-pad narrow
      `opt_f`, `mech_proj`, `deck_mech`, and `obs_mech` weights from `V7`
      `.zvp` and `.safetensors` files — verified exact `0.00e+00` step-0
      warm-start equivalence on logits, values, and Critic from
      `runs/served-p23.safetensors` and `<= 2e-4` Rust/Python `.zvp` parity.
  - **200-iter M6 controlled bench ablation** (`obs=9` vs `obs=8`, warm-started
    from `served-p23` iter `2350 -> 2550`, 8-deck bench `2,4,5,8,9,48,113,131`,
    `games=256, steps=64, minibatch=512, ema_kl_coef=0.04, bc_coef=0.02,
    sidecar_human_rate=0.10, critic_dist_align=0.0`, `0` panics / `0`
    truncations across both arms, eval `temp=0.5`):

    | Arm | Rust CPU / `.zvp` | `1v3` vs `p23` (`256g`, `2SE`) / GW | `2v2` vs `p23` (`128g`, `2SE`) / GW | Bot-masked `p22-holdout` BC (`nll` / `acc` / `<1%`) | Zero-shot *Martyr's Resilience* (`64g`, both / all / wrong-only) | Zero-shot `skill_master` (`128g`) / Holdout *Vessel* `P(w\|play)` |
    |---|---|---|---|---|---|---|
    | `obs=8@2400` (best) | `22.96 ms/dec` / `22.41 MB` | `0.975 ± 0.162` / `20.3%` | **`1.066 ± 0.151`** / `44.5%` | `0.8553` / `70.66%` / `1.56%` | — | — |
    | `obs=8@2550` (final) | `22.96 ms/dec` / `22.41 MB` | `1.006 ± 0.167` / `20.3%` | `1.025 ± 0.160` / **`45.3%`** | `0.8217` / `70.06%` / `1.19%` | `56.7%` / `69.8%` / `8.3%` | `23.0%` / `64.7%` |
    | **`obs=9@2550` (best)** | **`22.07 ms/dec`** (`+0.0 ms`) / `22.41 MB` | **`1.041 ± 0.173`** / **`23.8%`** | `0.953 ± 0.150` / `40.6%` | **`0.8117`** / **`71.54%`** / **`1.01%`** | **`37.1%` / `38.9%` / `0.6%`** (`-19.6pp` / `-30.9pp`) | **`20.1%`** / **`38.2%`** (`-26.5pp`) |

    Head-to-head `obs=9@2550` vs `obs=8@2400`: `1v3` **`1.068 ± 0.176 VP` /
    `24.2% GW`**, `2v2` **`1.109 ± 0.150 VP` / `49.2% GW`** (vs `obs=8@2550`:
    `1v3` `0.920 ± 0.168 VP` / `20.7% GW`, `2v2` `1.066 ± 0.151 VP` /
    `44.5% GW`). M6 iter wall-clock `21.38s -> 22.82s` (`+6.7%`, zero CPU
    inference regression).
  - **Training-dynamics finding & controlled `ema_kl`-free BC representation
    probe**: in the 200-iter PPO run anchored by `ema_kl_coef=0.04` to
    `served-p23`, `hostile_master` barely moved (`56.2%` `obs=9` vs `52.8%`
    `obs=8`) because only `51` `hostile_master` plays exist in `53,886` BC
    rows (~`9` sampled draws in 200 iters, not upweighted by `bc_rare_weight`),
    leaving `opt_f[:, 31]` (`O8_POLARITY_MISMATCH`) at norm `0.259` (vs
    `1.45–1.96` on existing `opt_f` cols; `mech_proj[:, 108:110]` norm `0.07`).
    A controlled 200-step `ema_kl`-free BC probe from `served-p23` (`160`
    non-holdout human-winner games, `5×` weight on targeted-polarity rows,
    `obs=8` vs `obs=9`) confirmed that `obs=9` breaks polarity blindness across
    both seen and zero-shot unseen cards once freed from `p23`'s saturated
    own-minion curse anchor:

    | Probe metric (`obs=8` -> `obs=9`, `T=0.5` self-play both-legal) | `obs=8` | `obs=9` | Delta |
    |---|---|---|---|
    | Held-out `p22-holdout` BC (`nll` / `acc`) | `0.8798` / `65.79%` | **`0.8491` / `69.05%`** | `-0.0307` / **`+3.26pp`** |
    | Holdout `P(w\|play)`: `hostile_master` / `skill_master` / `buff_master` (*Vessel*) | `54.0%` / `38.2%` / `48.0%` (`46.4%`) | **`42.4%` / `2.3%` / `9.4%` (`9.3%`)** | `-11.6pp` / **`-35.9pp`** / **`-38.6pp`** |
    | In-bench self-play (`64g`): `hostile_master` / `skill_master` / `buff_master` | `63.1%` / `51.9%` / `23.2%` | **`38.1%` / `12.0%` / `6.0%`** | **`-25.0pp` / `-39.9pp` / `-17.2pp`** |
    | Zero-shot unseen skills+masters (`64g`): `hostile_master` / `skill_master` / `buff_master` | `66.7%` / `34.7%` / `23.0%` | **`38.5%` / `10.9%` / `14.5%`** | **`-28.2pp` / `-23.8pp` / `-8.5pp`** |
    | Zero-shot *Martyr's Resilience* (`64g`): *Martyr's* / `hostile_master` / `buff_master` | `50.0%` (`top1 70.5%`) / `68.5%` / `26.1%` | **`0.0%` (`top1 18.0%`) / `45.8%` / `9.0%`** | **`-50.0pp` / `-22.7pp` / `-17.1pp`** |

    **Verdict**: promote `obs=9` (`MECH_DIM=110`, `OPT_F=32`) for `p24` — zero
    per-card masks, zero CPU overhead, beats `obs=8` on `1v3` vs `p23`, H2H,
    held-out BC, and zero-shot *Martyr's Resilience* / *Vessel* / skills even
    under tight `ema_kl=0.04` — and pair `p24` with targeted-polarity
    `bc_rare_weight` upweighting (in `habits::is_rare_action`) plus a clean
    `d24` / lower initial `ema_kl` so `served-p23`'s own-minion curse prior
    does not anchor against the new polarity columns.
- **Post-playtest `served-p23` waste-mode triage, `seat_unlock_drain` audit,
  and `play xray` polarity alignment (`p24` prep, 2026-12-25)**: measured on
  `runs/served-p23.zvp` (`obs=7`, `nudges=0`, `coalition=1`, `logit_cap=15`)
  across `352` 4p self-play games at served `T=0.5` (`48` precons + `64` TWDA +
  `48` *Zillah's Valley* + `48` *The Coven* + `48` *Bitter and Sweet Story* /
  Events + `48` Infernal×Drain + `48` Upkeep/Ally-fetch×Drain; `avg 47.2`
  turns, `1.1%` timeouts, `244,466` decisions), `32` TWDA 4p games at `T=1.0`
  (`21,615` decisions), controlled counterfactual probes, `data/p22-holdout.txt`
  (`15` strict full-read / `24` prefix+full unseen human wins), and the full
  readable human-winner corpus (`305` games, `56,593` decisions; `1,257`
  all-human-seat cross-check):

  | Waste mode | `served-p23` self-play (`T=0.5`, `352` 4p games) | Held-out `p22-holdout` (human vs `p23 P(0.5)`) | Full human-winner corpus (`305g`, human vs `p23`) | Root cause |
  |---|---|---|---|---|
  | **1. Duplicate-unique uncontrolled investment** (*Zillah's Valley* & transfers) | **Transfers**: **`10.0%` (`1,225/12,300`)** all (`2.3%` `139/5,982` both-legal, **`17.2%` `1,086/6,318`** dup-only; TWDA `T=1.0` `11.8%` / `18.2%`). ***Zillah's Valley***: **`7.5%` (`19/254`)** all (`1.2%` `1/80` both-legal, **`10.3%` `18/174`** dup-only; precons `30.0%`; CF dup-only **`99.9%`**, `dL=+3.44`). **All unc-blood cards**: `28.5%` (`908/3,185`, `15.8%` both-legal; *Dreams* `21.7%`, *Govern* `16.4%`, *Unholy Sacrament* `25.5%`, free *Powerbase: Montreal* `77.5%`). | Transfers: **`0/184` (`0.0%`)** vs `p23` `1.4%` (`P(1.0)=4.0%`, dup-only `3.5%`). All unc-blood cards: `16.5%` (`15/91`, **`0/21` both-legal**; free *Powerbase: Montreal* / *Church* / *Ecoterrorists* only) vs `p23` `20.1%`. | Transfers: **`0.8%` (`14/1,711`)** (`0.4%` both-legal, `1.7%` dup-only) vs `p23` `2.3%` (`P(1.0)=5.1%`; dup-only `5.7%`/`9.7%`). ***Zillah***: `8.3%` (`1/12`, `0/6` both-legal). All unc-blood: `6.4%` (`107/1,677`, **`0.2%` `1/434` both-legal**; *Dreams* `0.2%`, *Powerbase: Montreal* free gift `36.5%`). | `obs=7` already carries `T_SLOT[S6_SELF_DUP]` (so both-legal avoidance works at `1.2–2.3%`), but post-`d22` nudge retirement leaves strong generic "spend transfer / play Master" priors on dup-only offers (`17.2%` / `10.3%` / CF `99.9%`) with no dup-only BC upweighting. |
  | **2. Same-turn `+1/-1` influence transfer oscillation** | **`6.43%` (`655/10,179`)** of active influence turns (**`21.9%` `655/2,995`** of withdraw turns; precons `6.07%`/`29.4%`, TWDA `T=0.5` `6.46%`/`19.2%`, TWDA `T=1.0` **`10.04%`/`28.5%`**); **`4.9%` (`825/16,881`)** of same-slot reverse offers (`3.9%` `Withdraw` after `+1`, `8.9%` `+1` after `Withdraw`; cross-slot `2.15%`). | **`0/148` (`0.0%`)** turns (`0/260` reverse offers) vs `p23` **`2.4%`** (`P(1.0)=4.5%`, `top1=1.9%`). | **`0.17%` (`3/1,796`)** active turns (`1.9%` `3/155` withdraw turns; **`0.2%` `5/3,077`** reverse offers) vs `p23` **`2.9%`** (`P(1.0)=4.8%`, `top1=2.5%`). | `Choice::Withdraw` is omitted from `public_choice()` / `Engine::history`, and `T_SLOT` carries no same-turn transfer-direction bits — leaving the Markov policy blind to having just transferred to or withdrawn from the same slot. |
  | **3. Full-blood *The Coven* `UnlockAbilities` activations** | **`15.2%` (`232/1,530`)** of `UnlockAbilities` *Coven* acts target a full-blood (`blood >= cap`) vampire (`17.3%` `326/1,883` all windows; TWDA `T=0.5` `13.3%`, `T=1.0` `18.7%`, *Coven* slice `18.7%`). Full when hungry sibling exists: **`8.0%` (`59/733`)** (TWDA `13.6%`/`19.0%`). **When all own ready vampires are full**: **`40.4%` (`173/428`)** (`47.1%` `165/350` own turn vs `10.3%` `8/78` opp turn; *Coven* slice `50.4%`, *BSS* `58.9%`). | **`0/2` (`0.0%`)** full in `UnlockAbilities` (`0/6` when hungry avail vs `p23 1.6%`). | **`0/37` (`0.0%`)** full in `UnlockAbilities` (`0/81` when hungry avail vs `p23 1.3%`; **`0/13` (`0.0%`)** when all full, `0/10` own turn vs `p23 P(0.5)=6.0%`, `P(1.0)=15.9%`; all windows `5.4%` `7/130`). | `T_MINION` exposes separate `blood/10` and `cap/11` without a crisp `blood_deficit`/`is_full` feature, and `chores.rs` guards `HuntingGroundBlood` with `blood < cap` while leaving pure `BloodToTarget` (*The Coven*) unguarded when full. |
  | **4a. Self-harming 0-cost `DiscardPhase` Events** (*The Bitter and Sweet Story*) | ***Bitter & Sweet Story***: **`91.1%` (`92/101`)** overall; **strictly self-harming (`my_vp == 0 && max_opp_vp > 0`)**: **`71.4%` (`10/14`)** (*Zillah* `6/6`, *BSS* `3/3`, TWDA `1/3`); `all_vp == 0` `94.7%` (`72/76`). Counterfactual: **`Play z=+3.52` (`P(0.5)=100.0%`, `P(1.0)=99.7%`)** at `0 vs 2 VP`, identical to `z=+3.31` at `2 vs 0 VP` (`dL=+8.6` over `Pass`). | `0` BSS offers; other Events played selectively (`25%–100%`). | `0` BSS offers behind in VP (`3/4` at `0-all`/ahead vs `p23 100.0%`); humans selectively pass other Events (*NRA PAC* `22.2%`, *Recalled* `25.0%`, *Restricted Vitae* `33.3%`, *Dragonbound* `50.0%` vs `p23 55%–100%`). | Saturated 0-cost free-replacement logit prior (`+8.6` dLogit kills `Pass` exploration, identical to *Smiling Jack*); `mech.rs` has no VP-asymmetry / global-Event symmetry signal. |
  | **4b. Optional upkeep & ally-fetch pool burns into lethal range** | **Upkeep** (`BurnSelfUnlessPool`/`PayOrBurn`/`PayContest`): `44.4%` (`533/1,201`) all; **`10.5%` (`2/19`)** into `pool <= 0`, **`20.0%` (`5/25`)** into `pool <= drain` (***Spectral Servitor*** `BurnSelfUnlessPool`: **`38.5%` `5/13`** lethal, CF **`69.0%` immediate self-oust at `pool = 1`**, `54.2%` at `pool = 2` + *Anarch Revolt* vs `53.3%` safe `pool = 10`!; `PayContest` `5.0%` `1/20`); `31.0%` (`9/29`) into `pool <= 2`. **Ally-fetch** (`AllySearch`, *Nephandus*): `85.7%` (`30/35`) all, `1/1` into `pool <= 0`, `1/3` into `pool <= drain` (CF *Antonio->Nephandus* `1.5%` at `pool=2`, `2.3%` at `pool=3+drain` vs `27.4%` safe); direct ally-play `13.3%` (`2/15`) into `pool <= 0`, `12.9%` (`4/31`) into `pool <= drain`. | Upkeep `0/0` lethal (`0/6` into `pool <= 2`); ally-play `0/9` lethal. | Upkeep `0/0` lethal (`0/7` into `pool <= 2` vs `p23 2.9%`); ally-fetch `0/0` (`1/2` safe all-human); ally-play **`0/10` (`0.0%`)** lethal (`p23 0.2%`). | `Choice::BurnPool` and `Choice::PayToCancel` are pointer-less zero-feature option kinds (`[kind,0,0,0,0]`) carrying neither pool cost nor triggering card, and `obs=7` lacks `self_unlock_drain`. |
  | **5. Voluntary *Infernal* unlocks into mandatory unlock-phase self-ousts** | `UnlockInfernal` taken `48.2%` (`454/941`) all: **`41.2%` (`14/34`)** at **`pool == 1`** (immediate self-oust), **`41.9%` (`13/31`)** into **survivable same-phase mandatory unlock self-oust** (`pool > rem_drain && pool - 1 <= rem_drain`; `32.7%` `16/49` all same-phase ousts, `42.3%` `11/26` into `true_unlock_drain`) — nearly identical to safe `pool > 2` (`49.9%` `421/844`). Counterfactual: **`66.2%` (`P(1.0)=58.3%`) at `pool = 1`**, **`59.7%` at `pool = 2` + *Anarch Revolt*** vs `65.4%` at `pool = 10`. | `0` offers. | `38/73` (`52.1%`, all-human `56/97`) safe; **`0`** lethal self-ousts. | **Direct `obs` aliasing bug (`crates/env/src/obs.rs`)**: `Choice::UnlockInfernal` (1 **pool**, can oust) is folded into `Choice::UnlockForBlood` (kind `52`, 1 **blood**, cannot oust) with zero distinguishing feature, plus missing `self_unlock_drain`. |

  - **`seat_unlock_drain` rider-`requires` audit (*Judgment: Camarilla
    Segregation* and siblings)**: `seat_unlock_drain`
    (`crates/env/src/context.rs`, `SEAT_CTX[73]` under `obs=10`) evaluates
    `r.requires` against seat `s` (handling `ActiveControlsNonSect` and
    `ActiveIsAgainst` per seat, `OneCopyPerTurn` deduplication, and host/card
    requirements via `rider_card_holds`/`holds_for_host`), guards
    `!st.text_suppressed(cid)`, handles `TortureBurnPool` (any seat with a
    tortured vampire), `BurnPoolPerHuntingGround`, `ActiveBurnsPoolFixedX`,
    and vampire printed unlock riders (*Anu Diptinatpa*, *Marianna*), avoiding
    the `12.38%` human-corpus / `15.48%` self-play false-positive rate that
    unchecked rider summing caused on ready *Fame* and pure-Camarilla
    *Judgment: Camarilla Segregation* boards.
  - **`play xray` polarity alignment (implemented,
    `crates/policy/examples/play.rs`)**: replaced `target_polarity_anomaly`'s
    partial ad-hoc effect list with `obs=9` AST polarity
    (`zvtes_env::mech::{library_play_mode_id, ability_mode_id,
    mode_id_target_polarity}` plus `TakeAction` `Rescue` / `Diablerie` /
    `BurnImbued` / `RedListHunt` across `Minion` / `Card` / `Seat` targets) so
    `play xray` flags hostile contracts like *Dirty Contract* and *Hand
    Contract* on own minions (`self_harm_target`), beneficial plays/abilities
    on opponents (`help_opp_target`), and keeps dual-polarity cards (*Golconda:
    Inner Peace*) neutral, backed by a unit regression test.
  - **`p24` action verdicts (honoring `docs/principles.md` & `rules-qa 17.4` —
    engine legality untouched, zero per-card masks for non-dominated plays)**:
    1. **Strictly-dominated agent guardrails (`crates/policy/src/chores.rs`,
       zero retrain, AST/state-derived)**:
       - **Full-blood pure `BloodToTarget` abilities (mode 3)**: withhold
         `Choice::UseAbility` whose sole non-lock effect is
         `Effect::BloodToTarget(_)` onto a controlled vampire already at
         `blood >= capacity` (*The Coven*, `0/37` human vs `15.2%` / `40.4%`
         all-full `p23`) whenever `Pass` or a hungry target is offered.
       - **Voluntary immediate & same-phase mandatory self-ousts (modes 4b &
         5)**: withhold `Choice::UnlockInfernal` when `pool <= 1` (`41.2%`
         `p23`, CF `66.2%`) or when `pool > rem_mandatory_unlock_drain && pool
         - 1 <= rem_mandatory_unlock_drain` (`41.9%` `p23`, CF `59.7%`), and
         withhold optional non-VP-gaining pool burns (`Choice::BurnPool` beside
         `Choice::BurnInPlay`, `Choice::PayToCancel` beside `Choice::Pass`,
         `Choice::PayContest` beside `Choice::YieldContest`, `Choice::TakeFrom`
         beside `Choice::Pass`) when `pool <= cost` (immediate self-oust, `0%`
         human vs `10.5–100%` `p23`, CF `69.0%` on *Spectral Servitor*),
         leaving `pool > cost` open to the policy.
       - **Same-slot `+1/-1` influence oscillation (mode 2)**: record
         `Choice::Withdraw` in `public_choice()` / `Engine::history` (or track
         same-turn slot direction in `chores.rs`) and withhold reversing
         `Transfer`/`Withdraw` on the same uncontrolled slot in the same
         `InfluenceTransfers` phase when no `Modifier::CounterPerOwnTransfer`
         layer targets that slot (`0.17%` human winners vs `6.43%` active /
         `21.9%` withdraw turns `p23`).
    2. **`p24` `obs` fixes (zero per-card masks)**:
       - Un-alias `Choice::UnlockInfernal` from `Choice::UnlockForBlood` (kind
         `52`) via a distinct choice kind or explicit `OPT_F` pool-cost bit,
         and populate `OPT_F` pool-cost + card pointer on `Choice::BurnPool` /
         `Choice::PayToCancel` / `Choice::PayContest` (modes **4b** & **5**).
       - Land the `r.requires`-honoring `seat_unlock_drain` fix above (modes
         **4b** & **5**).
    3. **Non-dominated choices left unmasked — address via `p24` BC + logit
       regularization (modes 1 & 4a)**:
       - Keep duplicate-unique uncontrolled investments (mode **1**, where
         free *Powerbase: Montreal* banking is `36.5%` in human winners) and
         `DiscardPhase` Events (mode **4a**, *The Bitter and Sweet Story*)
         unmasked; extend `habits::is_rare_action` (`bc_rare_weight=3.0`) to
         cover dup-only `Choice::Transfer` / paid `BloodToUncontrolled`
         decisions (`1,697` human-winner passes) and `DiscardPhase` Event
         decisions, paired with `z_loss_coef` (`1e-4 -> 3e-4`) / `logit_cap`
         (`15 -> 12`) and `d24` warm-start to break saturated `+8.6` free-Event
         and dup-only Master logit priors.
- **Third-party `stealth_strippable` bot block-reachability audit & split
  (2026-12-25)**:
  - **Root cause**: `Engine::block_can_reach` (`stealth_strippable` in
    `crates/engine/src/actions/blocking.rs`) treated any non-ousted third party
    holding `>= 1` hidden card and a ready minion meeting a stealth-stripping
    card's requirements (*Night Terrors* Ravnos `[obf][pre]`, *Draba* `[CHI]`,
    *Ignis Fatuus* `[chi]`, *Scobax* `[str]`) as giving `i32::MAX` intercept
    reach — even when the third-party deck contains none of those cards (e.g.
    V5 Ravnos precons with *Doc Martina* / *Sreelekha*).
  - **Corpus & `served-p23` audit** (`runs/served-p23.zvp`, `obs=7`, `T=0.5`,
    `nudges=0`, `coalition=1`, measuring `DeclareBlock` offers that pass
    `block_can_reach` only via speculative third-party hidden-hand stealth
    strips, across `1,252` unique records in `data/records` +
    `data/server-records` and `256` 4p `served-p23` self-play games):

    | Slice | Games | `ActionBlock` decs (`DeclareBlock`) | Spec-offered (`Spec-only` win) | Spec declared (`%` offered / `%` all blk) | Spec blocked |
    |---|---|---|---|---|---|
    | Human winners (full-read) | `160` | `7,538` (`855`) | `22` (`17`) | **`1` (`4.5%` / `0.12%`)** | **`0/1` (`0.0%`)** |
    | Human winners (full+prefix) | `301` | `9,662` (`1,127`) | `33` (`28`) | **`1` (`3.0%` / `0.09%`)** | **`0/1` (`0.0%`)** |
    | Human winners (`p22-holdout`, full / prefix) | `15` / `24` | `785` (`91`) / `915` (`112`) | `2` (`2`) / `2` (`2`) | **`0` (`0.0%`)** | — |
    | All human seats (full-read) | `219` | `8,723` (`1,056`) | `26` (`21`) | `2` (`7.7%` / `0.19%`) | **`0/2` (`0.0%`)** |
    | `served-p23` self-play: precons | `64` | `10,965` (`1,593`) | `430` (`363`) | **`150` (`34.9%` / `9.4%`)** | **`0/150` (`0.0%`)** |
    | `served-p23` self-play: precons + Ravnos | `64` | `11,678` (`1,939`) | `1,105` (`978`) | **`418` (`37.8%` / `21.6%`)** | **`0/418` (`0.0%`)** |
    | `served-p23` self-play: TWDA | `64` | `6,987` (`1,230`) | `56` (`44`) | **`20` (`35.7%` / `1.6%`)** | **`0/20` (`0.0%`)** |
    | `served-p23` self-play: TWDA + Ravnos/`[chi]` | `64` | `16,222` (`1,412`) | `568` (`516`) | **`321` (`56.5%` / `22.7%`)** | **`0/321` (`0.0%`)** |

    On the `33` full+prefix human-winner spec-offered decisions, legacy
    `served-p23` assigned mean `P(T=0.5) = 17.2%` (`P(T=1.0) = 26.0%`,
    `top-1 = 6.1%`; `50.6%` / `50.0%` on `p22-holdout`); across all `256`
    self-play games, `served-p23` declared **`909/2,159` (`42.1%`, `14.7%` of
    all declared blocks)** speculative-only blocks with **`0/909` (`0.0%`)**
    actually blocking.
  - **Split implementation & `O7_BLOCK_REACHES` check**:
    - Added `Engine::block_can_reach_known`
      (`crates/engine/src/actions/blocking.rs`) requiring own-hand or in-play
      reachability (own virtual hand, in-play stealth strips/reductions, in-play
      third-party intercept abilities such as *Maris Streck* / *Marciana
      Giovanni* / *The Rumor Mill*, and face-up in-play stored cards such as
      *Erciyes Fragments*, preserving `legal_view` equivalence), while keeping
      `Engine::block_can_reach` and `Engine::futile_blocks` intact for
      pre-`rules-qa 73.8` replay (`crates/host/tests/records.rs` 4/4 green).
    - Switched `zvtes_policy::reachable_blocks`, `zvtes_env::bots::Scripted`,
      and `crates/policy/examples/waste.rs` to `Engine::block_can_reach_known`.
    - Verified `O7_BLOCK_REACHES` in `crates/env/src/obs.rs` already computes
      live in-play `a.intercept_of(st, minion) >= a.stealth(st)` without
      consulting `block_can_reach` or third-party hidden hands (no `obs.rs`
      change needed; `obs <= 9` parity preserved).
  - **`served-p23` `1v3` / `2v2` eval (`tight` `block_can_reach_known` vs.
    `legacy` `block_can_reach`, `T=0.5`, `time_limit=75`, `512` 4p games /
    `768` candidate seats)**:

    | Matchup | Games (cand seats) | Tight cand VP (`±2 SE`) / GW (`±2 SE`) | Legacy ctrl VP / GW |
    |---|---|---|---|
    | `1v3` precons | `128` (`128`) | **`1.012 ± 0.244`** / **`25.0% ± 7.7%`** | `0.970` / `18.5%` |
    | `2v2` precons | `64` (`128`) | **`0.992 ± 0.228`** / **`18.8% ± 6.9%`** | `0.953` / `18.0%` |
    | `2v2` precons + Ravnos | `64` (`128`) | **`1.090 ± 0.238`** / **`23.4% ± 7.5%`** | `0.891` / `18.0%` |
    | `1v3` TWDA | `128` (`128`) | `0.812 ± 0.213` / `16.4% ± 6.5%` | `1.039` / `23.2%` |
    | `2v2` TWDA | `64` (`128`) | `0.953 ± 0.237` / `21.1% ± 7.2%` | `1.027` / `22.7%` |
    | `2v2` TWDA + Ravnos/`[chi]` | `64` (`128`) | **`0.992 ± 0.232`** / **`21.9% ± 7.3%`** | `0.969` / `20.3%` |

    **Verdict**: ship the split — no regression across `512` games (`0.975 VP` /
    `21.1% GW` vs. `0.985 VP` / `20.3% GW` pooled, all random-TWDA swings
    within `2 SE` where only `0.80%` of block windows offer a speculative
    strip), **`+0.199 VP` (`+5.4pp GW`)** on Ravnos precon tables and
    **`+0.023 VP` (`+1.6pp GW`)** on Ravnos/`[chi]` TWDA tables, with `100%` of
    zero-success speculative third-party block declarations eliminated and all
    pre-`73.8` replay tests green.
- **`obs=10` tactical free-slot features, scalar magnitudes, symmetric
  rare-action BC weighting, and M6 ablation verdict (`p24` prep, 2026-12-25)**:
  - **Implementation (prototyped as `obs=10`, collapsed into `obs::Version::V8`
    post-`p23`; zero `TOK_F`/`OPT_F` width bump, `V7 -> V8` warm-start
    compatible)**:
    - **`crates/env/src/obs.rs` & `crates/env/src/context.rs`**: under
      `v >= Version::V8`, populated free slots `M8_WOKEN = 13` and
      `M8_HUNTS_TO_TORPOR = 14` on `T_MINION`, `C8_ALIVE_SEATS = 70` and
      `C8_OWN_TURN = 71` on `T_CONTEXT`, `R8_VIEWER_VOTED_FOR = 40` and
      `R8_VIEWER_VOTED_AGAINST = 41` on `T_REFERENDUM`, `Choice::DrawCrypt`
      `ptr_a -> T_SEAT[0]` + `O8_EMPTY_UNC = 26` / `O8_STRANDED_CRYPT = 27`
      in `OPT_F`, and `O7_BLOCK_REACHES` / `O7_BLOCK_MARGIN` on `Effect::Wake`
      / `Effect::WakeTarget` options (including any mode intercept bonus).
      Widened `SEAT_CTX_LEN` `73 -> 74` with `seat_unlock_drain(st, s)` at
      slot `73` (zeroed when `v < Version::V8`).
    - **`crates/env/src/mech.rs`**: appended 7 pure-AST columns past `108..110`
      (`MECH_DIM = 117`, `0..108` bit-for-bit untouched for `V7`): normalized
      scalar magnitudes `M_STEALTH_MAG = 110`, `M_INTERCEPT_MAG = 111`,
      `M_BLEED_REDUCE_MAG = 112`, `M_PREVENT_MAG = 113`, `M_VOTE_PUSH_MAG =
      114`, `M_COMBAT_DMG_MAG = 115`, and mandatory controller upkeep
      `M_CTRL_UPKEEP = 116` (`PoolToCounter`, `Controller` unlock-phase pool
      burns).
    - **`crates/env/src/habits.rs`**: extended `is_rare_action` symmetrically
      (tagging both play and pass on the human's actual choice) across
      premature `Attempt` zero-stealth bleed modifiers, `Open`/`Attempt` vs.
      `Declined` pure bleed-reduction reactions, redundant wakes (late windows
      `ActionBlocksDeclined` / `Attempt` / `ActionAfterResolution` /
      `ReferendumPolling` or already-woken minions, leaving valid `Open` wakes
      untagged), empty-uncontrolled `DrawCrypt` (`pool >= 5`),
      `ActionWouldBeSuccessful` vampire-ability decisions, and unambiguous
      both-polarity targeted decisions (`bc_rare = 6,661 / 53,884 = 12.36%`).
    - **Compatibility, parity & host fix (`crates/policy`, `crates/py`,
      `crates/host/src/view.rs`, `train/model.py`, `train/ppo.py`)**:
      `Net::load` and `remap_vocab` zero-pad narrow `V7` `seat_ctx`
      (`73 -> 74`), `mech_proj`, `obs_mech`, and both halves of `deck_mech`
      (`108 -> 117`) — verified exact `0.00e+00` step-0 warm-start equivalence
      from `runs/served-p23.safetensors` on Policy and Critic, and `<= 2e-4`
      Rust/Python `.zvp` parity. Fixed an adjacent
      `crates/host/src/view.rs::stat_parts` bounds panic on `HIDDEN` (`65535`)
      cards surfaced by `load_human_critic` replay.
  - **200-iter M6 controlled bench ablation** (`obs=10` + symmetric
    `bc_rare_weight=3.0`, warm-started from `served-p23` iter `2350 -> 2550`,
    8-deck bench `2,4,5,8,9,48,113,131`, `games=256, steps=64, minibatch=512,
    ema_kl_coef=0.04, bc_coef=0.02, sidecar_human_rate=0.10,
    critic_dist_align=0.0`, `0` panics / `0` truncations, mean `27.4s/iter`,
    best at iter `2550` with `frozen_mean = 1.968`, `22.44 MB` `.zvp`, Rust
    CPU `--profile ci` `40.20 ms/dec` vs `40.10 ms/dec` for `served-p23` =
    `+0.10 ms/dec` / `+0.25%` overhead):

    | Arm | `.zvp` | `1v3` vs `p23` (`256g`, `2SE`) / GW | `2v2` vs `p23` (`128g`, `2SE`) / GW | Bot-masked `p22-holdout` BC (`nll` / `acc` / `<1%`) | Rare-subset BC (`705` dec: `nll` / `acc` / `<1%`) | Unseen `p22-holdout` `humanset` (`4,972` dec: fav / logp / `<1%`) |
    |---|---|---|---|---|---|---|
    | `served-p23` (`obs=7`) | `21.87 MB` | `1.000` / `25.0%` | `1.000` / `50.0%` | `1.0747` / `66.39%` / `3.79%` | `1.1380` / `69.50%` / `4.68%` | `67.6%` / `-1.020` / `3.5%` |
    | `obs=8@2550` (ctrl) | `22.39 MB` | `1.006 ± 0.167` / `20.3%` | `1.025 ± 0.160` / `45.3%` | `0.8217` / `70.06%` / `1.19%` | — | `72.2%` / `-0.799` / `1.6%` (`5,182` dec) |
    | `obs=9@2550` (ctrl) | `22.41 MB` | **`1.041 ± 0.173`** / **`23.8%`** | `0.953 ± 0.150` / `40.6%` | `0.8117` / **`71.54%`** / **`1.01%`** | — | — |
    | **`obs=10@2550` (best)** | `22.44 MB` | `0.951 ± 0.168` / `19.1%` | **`1.062 ± 0.178`** / **`46.9%`** | **`0.8080`** / `70.87%` / `1.03%` | **`0.8234`** / **`73.62%`** / **`1.99%`** | **`72.8%`** / **`-0.766`** / **`0.8%`** |

    Per-window unseen `p22-holdout` `humanset` lifts (`served-p23 -> obs=10`):
    `ActionBlock | Pass` (`560` dec) **`79.1% -> 87.5%` (`+8.4pp`, logp `-0.633
    -> -0.386`, `<1%` `1.6% -> 0.2%`)**, `ActionBlocksDeclined | Pass` (`278`
    dec) **`84.5% -> 93.9%` (`+9.4pp`, logp `-0.407 -> -0.207`)**,
    `ActionWouldBeSuccessful | Pass` (`89` dec) **`82.0% -> 100.0%` (`+18.0pp`,
    logp `-0.402 -> -0.083`)**, `MasterPhase | Play` (`110` dec) **`65.5% ->
    72.7%` (`+7.2pp`, `<1%` `6.4% -> 0.9%`)**, and `InfluenceTransfers |
    DrawCrypt` (`12` dec) logp **`-2.657 -> -1.950` (`+0.707`)**. Internal
    iter-2550 eval hit `vs_frozen4 1.156 VP / 25.0% GW`, `vs_frozen5 1.117 VP /
    23.4% GW`, `vs_habits4 1.742 VP / 37.5% GW`.
    **Verdict**: promote the full `obs=10` bundle (`MECH_DIM=117`,
    `SEAT_CTX_LEN=74`) and symmetric `habits::is_rare_action`
    (`bc_rare_weight=3.0`) as the `p24` baseline — lowest held-out BC NLL
    (`0.8080`), best `2v2` vs `served-p23` (`1.062 VP / 46.9% GW`), best
    unseen `humanset` (`72.8% / -0.766 / 0.8%`, cutting `<1%` collapses
    `4.4×` vs `served-p23` and `2×` vs `obs=8`), strong lifts across every
    targeted failure window, `+0.10 ms/dec` CPU overhead, and zero per-card
    masks. Pair with a clean `d24` warm-start and convex VP reward ablation for
    full `p24`.
- **Post-`p23` legacy cleanup & `p24` `V8` collapse (2026-12-26)**:
  - Dropped pre-`p23` obs/policy legacy: `V1`–`V6`, the 96d v5 mech table,
    legacy flat `Obs::ctx` / `context::features()`, per-token ash heaps,
    context/deck fusion branches, scalar `Critic` value head, retired additive
    logit nudges / legacy `GamePool` path, the rejected Stage 0 `B3` GRU
    recurrence path across Rust and Python, and the obsolete `.pt` converter.
  - Collapsed the three unserved `p24`-prep versions (`V8` asymmetric
    `tok_ptr_a`/`tok_ptr_b` + `host_agg` + combat/playability fixes, `V9` AST
    target polarity + `OPT_F = 32`, and `V10` tactical free slots + scalar
    magnitudes + `seat_unlock_drain` + `MECH_DIM = 117` / `SEAT_CTX_LEN = 74`)
    into one `obs::Version::V8` (default for `p24`), retaining `V7` solely for
    `served-p23` (`obs_mech[108..]` and `seat_ctx[73]` zeroed when `v < V8`;
    verified `0.00e+00` step-0 warm-start equivalence from
    `runs/served-p23.safetensors` to `V8` and `<= 2e-4` Rust/Python `.zvp`
    parity).
- **Policy `time_pressure` clock**: defer until `zvtes-web` implements optional
  game clocks; bridge live wall-clock timers via a coarse, noisy
  `time_pressure ∈ [0, 1]` scalar trained on 50% timed / 50% untimed (`0.0`)
  tables.
