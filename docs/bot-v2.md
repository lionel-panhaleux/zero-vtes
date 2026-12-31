# Bot v2: breaking the `p10`–`p20` plateau (`< €100` R&D plan)

Standing diagnosis, architecture, and staged validation gate for Stage 2B
([`roadmap.md`](roadmap.md)). Existing policy mechanics and `p1`–`p23`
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
  compile-time mechanical feature vectors (`MECH_DIM = 117` under `V8`, `108`
  under `V7`) extracted directly from the engine's canonical `CRYPT`/`LIBRARY`
  and `CardDef`/`VampireDef` definitions (`zvtes_env::mech::vocab_mech()`, the
  same definitions exported to `data/defs.json`, carrying CardType, costs,
  Disciplines, clan/sect/path, title/votes, windows, action kinds, target
  polarity, scalar magnitudes, and combat/bounce/wake/tutor bits), combined as
  `Linear(mech) + SmallResidualEmbedding(vocab_id)` with 20–30% card-only ID
  dropout during training, plus copy-weighted role-bucketed remaining-deck
  counts (`deck_mech`) replacing the earlier flat deck mean.
- **`B2` — Option-to-Hand/Board Cross-Attention + Combat Outcome Head**:
  replace the additive MLP scorer with a cross-attention layer where candidate
  options attend over `T_HAND` and board tokens, paired with a self-play
  auxiliary head predicting `[P(target_torpor), P(actor_torpor),
  E[d_blood_actor], E[d_blood_target]]` fed into Rush/Block option queries.
- **`B3` — Per-Seat GRU Episodic Memory (*retired and deleted post-`p23`*)**:
  rejected in Stage 0 M6 ablations; star-vampire investment features moved into
  `SEAT_CTX` and the distributional Critic + `T_SEAT` sidecar shipped without
  recurrence.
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
| Stage 4 (`d24` + `p24` `obs=8` + `combat_gate` + debiased Critic, **done**) | Local Apple M6 (32 GB) | `d24` 60-iter `obs=7->8` warm-start (`teacher_logit_cap=0`) + `p24` 2,000 PPO iters (`1024/1024/64M`, `lr=7e-5`, `sidecar_human_rate=0.10`, `30.1M` samples, `190.3k` games, `0` panics) | ~56h | `€0` | **Promoted (`runs/served-p24.zvp`, `it-4350`, `22.44 MB`, `ab54fe4a8f5a`)**: beats `p23` (`1v3` `1.201 VP`, `1v4` `1.104 VP`, `2v2` `1.180 VP / 55.5% GW`, TWDA `2v2` `1.162 VP / 53.9% GW`, Rust `decks` `1.305 VP`), `p23-holdout` `humanset` `65.5% -> 66.1%` (`<1%` collapse `6.4% -> 2.7%`), TWDA VP share `0.243` (`91/126 >= 0.15`, weak 38 `0.093 -> 0.123`), human Critic $R^2$ `0.506 / 0.511 / 0.591 / 0.777`, precons `waste` A&B `1.88 -> 2.18` / prey `R` `-2.83 -> -3.70` / rush `42% -> 52%`, TWDA cross-rush `6% -> 3%` (`DESIGN.md` §11.2). |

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

- **`B1`** (`--mech true --id-dropout 0.25`): `zvtes_env::mech` compile-time
  table (`108d` under `V7`, `117d` under `V8`) folded into `Net.vocab` at
  `.zvp` load time, plus copy-weighted `deck_mech` and `Minion::path` /
  `Choice::FollowPath` (`id_dropout` applies on supervised BC only, keeping PPO
  surrogate ratios and bootstrapped `Critic` TD targets exact between `.eval()`
  and `.train()`).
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
§11.2). Stages 2–3 (`p22`–`p23`) are complete; cloud GPU providers remain
available for `p24+` full-pool runs:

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

### 7.7 Stage 3 (`d23` → `p23`) and `p24` foundation

#### Settled Stage 3 (`d23` → `p23`, served since 2026-12-24)

- **Foundation (`obs::Version::V7`, kept for `served-p23`)**: `TOK_F = 72`,
  `OPT_F = 28`, `SEAT_CTX_LEN = 73`, `MECH_DIM = 108` — seat-role
  disambiguation (`F_PREY`, `F_PREDATOR`, `C7_BLEED_*`, `C7_VIEWER_UNLOCKED`,
  `O7_TARGET_*`, `O7_BLOCK_REACHES`/`MARGIN`), exported public value heads
  (`Net::public_value`, opt-in `B5 ΔV` off on `NETWORK`), packed CPU GEMM
  (`6.2 ms/forward` single-core at `d=256, L=4`), and `winner_only` silent BC
  replay (`3.7×` faster).
- **Stage 3 training verdicts (`scripts/stage3_p23.sh`)**: warm-start `d23`
  with soft logit bounds (`logit_cap = 15`, `z_loss_coef = 1e-4`,
  `teacher_logit_cap = 10`), unmasked-count `norm_entropy`, HL-Gauss
  distributional Critic (`σ = 0.375`), `lam_turn = 0.94`, `d = 256, L = 4`,
  `opt_interact = "none"`, `bc_rare_weight = 3.0`, locked 24-game
  `data/p22-holdout.txt`, `partner_rate = 0.15`, `best_2v2_weight = 0.35`, and
  `pikl_coef = 0.0`. Rejected in M6 bench ablations (trimmed from code):
  `opt_interact` (`deepsets`/`attn`), `piKL`, `L = 6` depth expansion, and
  `three_vs_one_rate`.
- **Outcome & hardware takeaway**: `p23` ran on OVHcloud `l4-90` (`~92h`,
  `~€69` free credit, `251.6k` games, `0` panics), peaking at iter `2350`
  (`runs/served-p23.zvp`, `8f34b9930352`, full metrics in `DESIGN.md` §11.2).
  Rent only high-bandwidth GPUs (`L40S`/`5090`/`H100`) for `p24+`.

#### Shipped `p24` foundation (`obs::Version::V8` + post-`p23` cleanup)

- **Legacy cleanup & single `V8` surface**: dropped `V1`–`V6`, the 96d v5 mech
  table, flat `Obs::ctx` / `context::features()`, per-token ash heaps, retired
  additive nudges, the rejected `B3` GRU path across Rust and Python, and the
  `.pt` converter. Collapsed all `p24`-prep observation additions into one
  `obs::Version::V8` (default for `p24`), retaining `V7` solely for
  `served-p23` with verified `0.00e+00` step-0 warm-start equivalence from
  `runs/served-p23.safetensors` and `<= 2e-4` Rust/Python `.zvp` parity.
- **`V8` representation (`TOK_F = 72`, `OPT_F = 32`, `SEAT_CTX_LEN = 74`,
  `MECH_DIM = 117`, `choice_kinds = 67`, `token_types = 78`)**:
  - Asymmetric `tok_ptr_a` / `tok_ptr_b` projections and zero-init pre-trunk
    `host_agg` (`T_CARD -> host T_MINION` mean pool).
  - Free-slot tactical cues: combat side and attachment count
    (`M8_IS_SIDE0`/`1`, `M8_ATTACHMENT_COUNT`), `M8_WOKEN`,
    `M8_HUNTS_TO_TORPOR`, `C8_ALIVE_SEATS`, `C8_OWN_TURN`,
    `R8_VIEWER_VOTED_FOR`/`AGAINST`, `DrawCrypt` `ptr_a -> T_SEAT[0]` with
    `O8_EMPTY_UNC`/`O8_STRANDED_CRYPT`, `O7_BLOCK_REACHES`/`MARGIN` on wake
    options, `UseAbility` event-source fix, tightened `H6_PLAYABLE_READY`,
    `SEAT_CTX[73]` `seat_unlock_drain` (evaluating `r.requires` per seat to
    avoid false positives on conditional unlock riders), `Choice::Withdraw`
    recorded in `public_choice()` (skipped on `V7`), un-aliased
    `Choice::UnlockInfernal` (`K_UNLOCK_INFERNAL = 66`, `O_N = 0.1`, event
    token type `77` keeping `T_ACTION_CARD = 76` aligned for `V7`), and live
    `O_N` pool-cost + card/minion pointers on `Choice::BurnPool`,
    `Choice::PayToCancel`, and `Choice::PayContest`.
  - Pure-AST `mech.rs` columns (`108..117`): target polarity
    (`M_TARGET_BENEFICIAL`, `M_TARGET_HOSTILE`, inspecting attached permanent
    riders/abilities while skipping curse-escape actions), matched in `OPT_F`
    by `O8_TARGET_SELF`/`OPP` and `O8_POLARITY_MATCH`/`MISMATCH` (dual-polarity
    cards stay neutral), plus 6 normalized scalar magnitudes (`M_STEALTH_MAG`,
    `M_INTERCEPT_MAG`, `M_BLEED_REDUCE_MAG`, `M_PREVENT_MAG`,
    `M_VOTE_PUSH_MAG`, `M_COMBAT_DMG_MAG`) and `M_CTRL_UPKEEP`.
- **Training & rollout pipeline**:
  - Learner-only `rows`/`shaped` slicing, on-device sampling, and
    `max_opponents_per_rollout = 4` (`-8.5%` wall-clock; fp16 `pad_rows`,
    `17.5M` budget, and dual-half overlap rejected).
  - **Pre-`p24` M6 MLX training-loop pass**: learner-only `critic_agents`
    encoding/packing in `GamePool` (`roll.pool.act` `3.20s -> 2.52s`,
    `observe` `0.28s -> 0.17s`), Rayon-parallel deterministic `sidecar_targets`
    (`0.50s -> 0.09s`, `5.5×`), single-drain rollout (`act_lazy`,
    `critic_chunks_lazy`, `_precompute_ref_logp_lazy`) and minibatch
    (`sync=False` + compiled `clip_grads`) `mx.eval` batching (`447 -> 99.5`
    syncs/iter), token-only `Policy.forward_aux` + `collate_tokens` for sidecar
    aux, `bfloat16` aggregation/pooling (`apply_tok_ptrs` `host_agg`,
    `with_seat_deck`, `with_seat_ash`; `float32` `.zvp` path unchanged),
    `(tok_bucket, opt_bucket)` minibatch sorting (`63/89` policy minibatches at
    `O=16`), and bounded GPU cache limit (`4 GB`, skipping twice-per-iter
    `mx.clear_cache()` on macOS Metal). Controlled M6 benchmark (`p24` config,
    `games=512, mb=512, budget=32M`, steady-state iters `3..6`): `231.1 ->
    257.2 smp/s` (`+11.3%`, late-game iter 6 `205.5 -> 231.3 smp/s`, `+12.6%`),
    peak Metal memory `9.57 -> 5.34 GB` (`-44%`). Geometry sweep on M6:
    `512/512/32M` (`257.2 smp/s`, `5.34 GB`) beat `512/512/64M` (`240.6`,
    `9.09 GB`), `1024/512/64M` (`244.7`, `9.05 GB`), and `1024/1024/64M`
    (`249.1`, `12.18 GB`).
  - BC `bot_mask` parity via `zvtes_policy::filter_decision`, optional
    `Policy(combat_gate=True)` (introduce in `d24`, not mid-PPO), independent
    `g_ppo`/`g_bc`/`g_aux` grad clipping (`max_norm = 1.0`), and pairwise-margin
    PFSP.
  - Perspective-randomized quarter-stratified Critic sidecar folded into
    `Trainer.update()` (`encode_critic_as`, `sidecar_human_rate = 0.10`,
    `critic_dist_align = 0.0`, keeping `GamePool` `time_limits = (60, 90)`):
    cut same-state `rel=0` GW bias `-5.56pp -> +0.30pp` and raised held-out
    human Q1/Q2 $R^2$ from `-0.019 / -0.098` to `+0.198 / +0.154`.
  - Symmetric `habits::is_rare_action` (`bc_rare_weight = 3.0`): tags both
    plays and passes across premature `Attempt` zero-stealth bleed mods,
    `Open`/`Attempt` vs. `Declined` pure bleed reductions, redundant late or
    already-woken wakes, empty-uncontrolled `DrawCrypt`, `DiscardPhase` Events,
    dup-only `Choice::Transfer` / paid uncontrolled investments (excluding free
    location abilities), `ActionWouldBeSuccessful` vampire abilities, and
    both-polarity targets.
  - M6 200-iter `V8` bench verdict vs. `served-p23`: `p22-holdout` BC NLL
    `1.0747 -> 0.8080`, unseen `humanset` `67.6% -> 72.8%` (`<1%` collapse
    `3.5% -> 0.8%`), `2v2` `1.062 VP / 46.9% GW`, `+0.10 ms/dec` CPU overhead.
  - **M6 `p24` passivity, reward, clock, and logit-reg verdict (5-arm
    controlled ablation from shared 30-iter `d24` `obs=8`, `combat_gate=True`,
    `teacher_logit_cap=10` warm-start, 120 PPO iters on the 8-deck bench,
    `ema_kl=0.02`, `sidecar_human_rate=0.10`, `critic_dist_align=0.0`,
    `bc_rare_weight=3.0`, `0` panics / `0` truncations; eval at served
    `T=0.5`, `time_limit=100`)**:
    - **Keep linear `vps + 5*gw`, flat `time_limits=(60, 90)`, `logit_cap=15`,
      and `z_loss_coef=1e-4` on `d24` (`combat_gate=True`)**: the clean `d24`
      + `V8` baseline (`ctrl`) alone slashed self-play passivity vs.
      `served-p23` — 4p bench `last_standing` `54.5 -> 44.1` turns (p95
      `81.4 -> 59.7`, 0-action minion-phase passes `26.3% -> 14.7%`), 5p bench
      `66.3 -> 54.4` turns (timeouts `9.4% -> 1.6%`, 0-action passes
      `27.7% -> 12.6%`), and unseen 4p TWDA `48.8 -> 42.5` turns (`22.2% ->
      17.3%`) — while posting the highest `frozen_mean` (`2.100`), best `2v2`
      vs. `p23` (`0.977 VP / 42.2% GW`), strong `p22-holdout` `humanset`
      (`69.7%`, logp `-0.841`, `<1%` `1.2%`; `TakeAction` `37.4% -> 42.9%`),
      and beating all four candidate arms in direct `1v3`/`2v2` H2H GW.
    - **Rejected and trimmed from code**:
      - *Convex VP schedule* (`0 -> 0`, `0.5 -> 0.1`, `1 -> 1`, `2 -> 4`,
        `3 -> 9`, `4 -> 10`, `5 -> 11` over the 11-bin Critic): alone (`cvx`)
        weakened `0 -> 1 VP` gradient (`0.125` vs. `0.200`), making self-play
        slower and more passive (`4p 48.8t / 21.9%`, `5p 62.1t / 21.0%`,
        `TWDA 47.4t / 24.1%`) with lower `frozen_mean` (`1.750`), `2v2`
        (`0.920`), H2H (`15.2% / 46.1%` vs. `ctrl`), and `humanset` (`68.2%`,
        `TakeAction 30.6%`); paired with scaled `12–15`-round clocks (`cvx-tl`),
        bench timeouts fell (`0.0% / 0.8%`, `humanset 71.2%` / `<1% 1.7%`) at
        severe strength (`1v3 0.633 / 12.1%`, `2v2 0.887 / 35.9%`, H2H
        `18.4% / 41.4%`) and TWDA passivity (`46.0t / 25.3%`) cost.
      - *Table-size-scaled `round_limits=(12, 15)`* (`tl`): under linear VP,
        tighter clocks (`48..60` 4p, `60..75` 5p) tripled rollout timeouts and
        increased evaluation timeouts (`5p 1.6% -> 4.7%`, `4p 0.8% -> 1.6%`,
        `frozen_mean 1.980`, H2H `19.1% / 39.8%`, `TakeAction <1% 7.5%`).
      - *Stronger logit reg (`logit_cap=12, z_loss_coef=3e-4`)* (`reg`):
        regressed `frozen_mean` (`1.890`), `1v3` (`0.742 / 13.3%`), H2H
        (`19.9% / 39.1%`), `TakeAction` (`24.5%`, `<1% 9.5%`), and slowed
        self-play (`4p 48.9t`, `5p 61.3t`, `TWDA 46.0t`).
    - Kept `timeouts`/`turns` logging in `train/ppo.py` and `O(N)`
      spec-bucketed `load_replays` + early `human_winner` filtering in
      `train/data.py`.
- **Stage 4 (`d24` → `p24`) launch assets (`scripts/stage4_p24.sh`)**:
  - Locked `data/p23-holdout.txt`: 24 stratified `p23` (`8f34b9930352`)
    human-winner games (`12` 4p + `12` 5p across `24` distinct winning decks,
    `10,009` winner decisions), paired with `data/p22-holdout.txt`
    (`@data/p22-holdout.txt,@data/p23-holdout.txt`, `48` total held-out games).
  - Corpus replay check on `main` (`obs=8`, `coalition_politics=True`,
    `chores=True`): `150,505` train + `6,943` `p22-holdout` + `9,752`
    `p23-holdout` filtered BC decisions; `113/114` `p23` human wins replay
    cleanly end-to-end (`1` stops on its final turn after the last checkpoint
    from the first-strike/retainer deferral fix).
  - Refreshed weak-deck pairing from `runs/served-p23.decks.json` (`38` TWDA
    decks `< 0.15` VP share paired with `13` `>= 0.40` predators), BC opponent
    weights `8f34b993=4,51de4a97=3,c35682a6=2`, human-win starts
    `8f34b993,51de4a97`, frozen `served-p23` (`obs=7`) + punishing habits
    (`habit_seats=0.15`) + rolling learner snapshots (`hybrid_snapshots=true`),
    `sidecar_human_rate=0.10`, `critic_dist_align=0.0`, `teacher_logit_cap=0.0`
    (since `served-p23` is already capped at `15`), and final-checkpoint
    handoff (`runs/d24/model.safetensors`). On M6, `512/512` at `lr=1e-4` from
    5-iter `d24@2355` ran noisy (`kl 0.035–0.040`, `clipfrac 0.21–0.24`) and
    stalled below `p23` (`~0.62 VP`, PFSP `0.35–0.43` through iter `3230`); M6
    defaults now use `games=1024, mb=1024, budget=64M`, `d24` 60 iters
    (`2351..2410`), and `p24` 2,000 iters (`2411..4410`) at `lr=7e-5`. That
    run completed cleanly (`30.08M` PPO samples, `0` panics) and `it-4350` was
    promoted as `runs/served-p24.zvp` (`ab54fe4a8f5a`, live on
    `engine.krcg.org` with `v3.20.0`; full numbers in `DESIGN.md` §11.2).
- **Strictly-dominated agent guardrails (zero per-card masks for non-dominated
  plays)**:
  - `crates/policy/src/chores.rs`: `is_dominated_play` withholds same-cost
    strictly inferior discipline modes (excluding bleed upgrades and paid-cost
    riders); `habits::is_futile_torpor_rescue` withholds own-turn 0-blood
    unlocked *Pulled Fangs* rescues when no discount/gain applies;
    `is_full_blood_ability` withholds pure `BloodToTarget` abilities onto
    already full-blood controlled vampires (*The Coven*);
    `is_voluntary_lethal_pool` withholds immediate or same-phase mandatory
    lethal `UnlockInfernal` and optional immediate lethal `BurnPool` /
    `PayToCancel` / `PayContest` / `TakeFrom` burns (*Spectral Servitor*,
    contests, cancels, paid searches); `is_influence_oscillation` withholds
    same-turn same-slot `+1/-1` `Transfer`/`Withdraw` reversals when no
    `Modifier::CounterPerOwnTransfer` targets that slot.
  - `crates/env/src/politics.rs`: `vote_mask` enforces same-referendum vote
    consistency from `r.records` when `seat_favor == None` (keeping `Pass`
    open).
  - `Engine::block_can_reach_known`: splits bot block reachability from
    speculative third-party hidden-hand stealth strips (eliminated `909/909`
    zero-success speculative declarations, `+0.199 VP` on Ravnos tables; full
    `block_can_reach` retained only for pre-`rules-qa 73.8` replay).
  - `crates/policy/examples/play.rs`: `play xray` aligns target-polarity
    anomalies with `mech.rs` AST polarity.

#### Deferred `p24` levers

- **`time_pressure` clock**: wait until `zvtes-web` adds optional game clocks;
  bridge via a coarse noisy `time_pressure ∈ [0, 1]` scalar on 50% timed / 50%
  untimed tables.
