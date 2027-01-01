# `p25` standing-threat removal foundation (`obs::Version::V9`)

Context for the `BOARD.md` line; delete this file when the line lands.

## Empirical diagnosis (`p24` / `ab54fe4a8f5a`, `data/server-records/`)

Measured across 95 counted `p24` human games (2026-12-31 → 2027-01-01; 4p
24/40 = 60.0% GW, 5p 35/55 = 63.6% GW), 47 of which included standing-threat
decks:

- **Per-turn burn attempt rates (`minion_phase`, excluding `SELF`)**:
  - `p24` vs **predator** threats (3–5p): **1 / 172 turns (`0.6%`)** total —
    *Creeping Sabotage* **0/37 (`0/107` decs)**, *Army of Rats* **0/12
    (`0/37`)**, *Anarch Revolt* **0/22 (`0/42`)**, *Smiling Jack* **1/42
    (`2.4%`, `1/104`)**, other burnable **0/59 (`0/131`)**.
  - `p24` vs **prey** / **2p**: *Smiling Jack* **4/46 (`8.7%`)** vs prey and
    **6/11 (`54.5%`)** heads-up; *Creeping Sabotage* **1/7 (`14.3%`)**
    heads-up.
  - **Humans** vs predator threats: *Creeping Sabotage* **3/14 (`21.4%`)**,
    *Smiling Jack* **2/20 (`10.0%`)**, *Constant Revolution* **1/2 (`50%`)**.
- **Reference games**:
  - `a-a010defe8ecdcb62.json` (5p, H2 3 VP GW, 5× *Creeping Sabotage* + *Army
    of Rats*): turns 20 and 25, S4 faces 2–3 pool/turn drain with predator
    tapped out (`pred_unlk = 0`) and ends minion phase with unlocked minions
    (`z = -9.01` vs `-3.82` Pass).
  - `b-2c5772f698babf4e.json` (5p, H4 3 VP GW, 4× *Creeping Sabotage* in
    play): S0 (Oblivion swarm with 4–5 unlocked minions + stealth) attempts
    0/35 decisions (`z = -10.16` to `-12.81` vs `-7.52` Pass).
  - `b-9ef4f5197cc9a170.json` (5p, H3 4 VP GW, 3× *Creeping Sabotage* + *Army
    of Rats*): S4 dies at turn 33 after passing turn 30 with 2 unlocked
    minions at 6 pool / 4 drain (`z = -7.64` vs `-3.54` Pass).
  - `b-f143c555466efabd.json` (5p, H0 3 VP GW, 3× *Anarch Revolt*): 0/47 bot
    decisions calling referendum to burn (`z = -8.03` vs `-2.97` Pass).
  - `b-8ae02d417c5922a6.json` (4p, H0 3 VP GW, *Smiling Jack*): S3 (H0 is
    prey) scores burn `-5.87` > Pass `-5.94` and S2 (cross) scores `-2.67` >
    Pass `-2.99`, while S1 (H0 is predator) scores `-10.70` vs Pass `-5.73`.

## Root causes and exact scope

1. **Preserve `obs::Version::V8` bit-identical for `runs/served-p24.zvp`**
   and introduce `obs::Version::V9` (keeping step-0 warm-start equivalence
   from `runs/served-p24.safetensors` and Rust/Python `.zvp` parity).
2. **Dead target-seat and polarity encoding on card-granted removal
   abilities**:
   - `crates/env/src/obs.rs`: for `Choice::UseAbility { source:
     AbilitySource::Card(c), ability, target: Target::None, .. }` whose mode
     declares `ActionKind::BurnCard`, `ActionKind::StealCard`, or
     `Effect::CallReferendum` with `RefEffect::BurnSource`, resolve
     `target_seat` to `Some(st.card_controller(c))` (populates `O7_TARGET_*`,
     `O8_TARGET_SELF`, `O8_TARGET_OPP`, `O8_POLARITY_MATCH`,
     `O8_POLARITY_MISMATCH`).
   - `crates/env/src/mech.rs`: in `mode_target_polarity`, treat card-granted
     `BurnCard`, `StealCard`, and `RefEffect::BurnSource` abilities as
     targeted (currently short-circuits at `if !is_targeted` so the existing
     `ActionKind::BurnCard | ActionKind::StealCard => (false, true)` arm in
     `effect_polarity` is dead code). Also check whether
     `encode_library_ability` should carry the card's pool-burn rider signal
     on burn abilities.
3. **Per-card live pool-drain signal on `T_CARD`**:
   - Reuse a free `T_CARD` slot in `V9` to expose live `card_unlock_pool_drain`
     against `viewer` (reusing `crates/env/src/context.rs`'s existing
     `card_unlock_pool_drain` logic so *Creeping Sabotage*, *Army of Rats*,
     *Smiling Jack*, *Constant Revolution*, *Anarch Revolt*, *Judgment:
     Camarilla Segregation*, etc. all light up automatically for the seats
     they actually drain, and stay `0.0` for seats they do not hurt).
4. **Training habits & rare-action BC coverage**:
   - `crates/env/src/habits.rs`: include `CallReferendum` with
     `RefEffect::BurnSource` (*Anarch Revolt* and siblings) in `Habit::Burn`
     and `is_rare_action` (consider symmetric tagging when a draining predator
     threat is offered so BC captures both take and pass cleanly, or keep
     burn-taken upweighting — verify on BC corpus).
   - Make `habits::choice` for `Habit::Burn` threat-aware (burn opponent cards
     with live `card_unlock_pool_drain > 0` for `me`, or predator standing
     threats, rather than blindly burning harmless prey/cross-table cards).
5. **Audit strictly-dominated self-burns (`crates/policy/src/chores.rs`)**:
   - Check whether burning one's own `ActionKind::BurnCard` permanent whose
     riders only harm prey and never harm its controller (pure AST check,
     excluding *Smiling Jack* / *Constant Revolution* / *Anarch Revolt* /
     *Coven* / any self-upkeep or global-harm card) is strictly dominated
     with zero legal exceptions (e.g., check contest/capacity/X-cost edge
     cases before gating; skip if any legitimate self-burn exists).
