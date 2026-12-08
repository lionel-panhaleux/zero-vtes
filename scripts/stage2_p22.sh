#!/usr/bin/env bash
# Stage 2 (Bot v2 `d22` -> `p22`) launcher (`docs/bot-v2.md` §7).
# Auto-tunes batch geometry for local Apple Silicon (Darwin) or cloud CUDA 12:
#   Phase 2A (`d22`): 120 iters cross-obs (`obs=5 -> obs=6`, nudge-free)
#                     distillation from `served-p21` + distributional Critic
#                     warmup + `T_SEAT` aux sidecar.
#   Phase 2B (`p22`): 1000 iters full-pool `NashPG` PPO (turn-clocked GAE,
#                     normalized entropy, AdamW, hybrid snapshots + `p21`/`p18`
#                     frozen league, cosine-tapered label-smoothed BC).
#
# Usage:
#   scripts/stage2_p22.sh [--dry-run] [--skip-setup] [--d22-only] [--p22-only]
set -euo pipefail

DRY_RUN=0
SKIP_SETUP=0
D22_ONLY=0
P22_ONLY=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY_RUN=1 ;;
    --skip-setup) SKIP_SETUP=1 ;;
    --d22-only) D22_ONLY=1 ;;
    --p22-only) P22_ONLY=1 ;;
    *) echo "unknown arg: $arg" >&2; exit 2 ;;
  esac
done

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
# Ignore any pre-activated container venv (e.g. Vast.ai's `/venv/main`).
unset VIRTUAL_ENV CONDA_PREFIX

resolve_asset() {
  local rel="$1"
  if [ -e "$rel" ]; then
    printf '%s\n' "$rel"
  elif [ -e "../../$rel" ]; then
    printf '%s\n' "../../$rel"
  else
    printf '%s\n' "$rel"
  fi
}

HELD_GAMES="2026-10-11T12-31-56,2026-10-11T15-45-47,2026-10-12T21-02-13,2026-10-12T21-50-21,e33fab34fee8ca4b,5dba3e6fc049f0b8,479c5dc6325e31b8,af299e69cc626225,2bee9103be47dfdc,1fdb12a004b14be8,3f390e5601f7bfd4,5af4d2bd173094f6,e79edc1df3520df7,7512b54e87ee02ee,40044b3e5a53807d,5150436d1548ad14,c6cf44988231afc0,2eba4903300cc1ce,02663047f37b00de,ddea072d86e8dddd,6306d19620836c71,c7b1ab172be6436b"

P21_CKPT="$(resolve_asset runs/served-p21.safetensors)"
P18_CKPT="$(resolve_asset runs/served-p18.safetensors)"
REC_MAIN="$(resolve_asset data/records)"
REC_SERV="$(resolve_asset data/server-records)"

TEACHER="${TEACHER:-$P21_CKPT}"
OPPONENTS="${OPPONENTS:-${P21_CKPT},${P18_CKPT}}"
BC_PATHS="${BC_PATHS:-${REC_MAIN},${REC_SERV}}"
BC_OPPONENT_WEIGHTS="${BC_OPPONENT_WEIGHTS:-}"

D22_ITERS="${D22_ITERS:-120}"
D22_LR="${D22_LR:-0.0003}"
D22_LR_FINAL="${D22_LR_FINAL:-0.3}"
P22_ITERS="${P22_ITERS:-1120}"
P22_LR="${P22_LR:-0.0001}"
P22_LR_FINAL="${P22_LR_FINAL:-0.3}"
P22_BC_COEF="${P22_BC_COEF:-0.015}"
P22_BC_COEF_FINAL="${P22_BC_COEF_FINAL:-0.1333}"

if [ "$(uname -s)" = "Darwin" ]; then
  GAMES="${GAMES:-1024}"
  MINIBATCH="${MINIBATCH:-1024}"
  ATTENTION_BUDGET="${ATTENTION_BUDGET:-32000000}"
  EVAL_GAMES="${EVAL_GAMES:-128}"
else
  GAMES="${GAMES:-2048}"
  MINIBATCH="${MINIBATCH:-2048}"
  ATTENTION_BUDGET="${ATTENTION_BUDGET:-64000000}"
  EVAL_GAMES="${EVAL_GAMES:-256}"
fi

COMMON_ARGS=(
  --decks precons,anniversary,sabbat,twda
  --games "$GAMES"
  --steps 64
  --epochs 3
  --minibatch "$MINIBATCH"
  --attention-budget "$ATTENTION_BUDGET"
  --d 256
  --layers 4
  --critic true
  --gw-weight 5.0
  --adamw-wd 0.0001
  --norm-entropy true
  --league true
  --opponents "$OPPONENTS"
  --served-temperature 0.5
  --bot-seats 0.6
  --eval-games "$EVAL_GAMES"
  --bots-every 0
  --keep-evals true
  --bc "$BC_PATHS"
  --bc-label-smooth 0.05
  --bc-deck-cap 400
  --bc-batch 256
  --bc-every 4
  --bc-games-weight zero-vtes-replay=2
  --bc-held-games "$HELD_GAMES"
  --obs 6
  --mech true
  --id-dropout 0.25
  --cross-attn true
  --combat-aux-coef 0.25
  --coalition-politics true
  --gru false
  --sidecar-per-game 24
  --sidecar-iters 3
  --sidecar-batch 256
  --sidecar-every 4
  --sidecar-critic-steps 4
  --dist-critic-coef 0.5
  --aux-deck-coef 0.1
  --aux-oust-coef 0.1
  --aux-return-coef 0.1
  --aux-hand-coef 0.05
)

if [ -n "$BC_OPPONENT_WEIGHTS" ]; then
  COMMON_ARGS+=(--bc-opponent-weights "$BC_OPPONENT_WEIGHTS")
fi

if [ "$SKIP_SETUP" -eq 1 ] && [ -x ".venv/bin/python" ]; then
  PY_CMD=(.venv/bin/python)
else
  PY_CMD=(uv run python)
fi

run_cmd() {
  if [ "$DRY_RUN" -eq 1 ]; then
    printf '+ '
    printf '%q ' "$@"
    printf '\n'
  else
    "$@"
  fi
}

if [ "$SKIP_SETUP" -eq 0 ] && [ "$DRY_RUN" -eq 0 ]; then
  if [ "$(uname -s)" = "Linux" ] && command -v apt-get >/dev/null 2>&1; then
    MISSING=()
    command -v cc >/dev/null 2>&1 || MISSING+=(build-essential)
    command -v curl >/dev/null 2>&1 || MISSING+=(curl ca-certificates)
    command -v tmux >/dev/null 2>&1 || MISSING+=(tmux)
    command -v rsync >/dev/null 2>&1 || MISSING+=(rsync)
    if [ "${#MISSING[@]}" -gt 0 ]; then
      apt-get update -qq && apt-get install -y -qq "${MISSING[@]}"
    fi
  fi
  if ! command -v cargo >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    export PATH="$HOME/.cargo/bin:$PATH"
  fi
  if ! command -v uv >/dev/null 2>&1; then
    curl -LsSf https://astral.sh/uv/install.sh | sh
    export PATH="$HOME/.local/bin:$PATH"
  fi
  if [ "$(uname -s)" = "Linux" ]; then
    nvidia-smi --query-gpu=name,memory.total,driver_version --format=csv,noheader
    uv sync --extra cuda12
  else
    uv sync
  fi
  uv run maturin develop --release -m crates/py/Cargo.toml
  "${PY_CMD[@]}" -c "import mlx.core as mx; assert mx.default_device().type == mx.DeviceType.gpu, f'GPU unavailable: {mx.default_device()}'; print('MLX:', mx.__version__, mx.default_device(), mx.device_info())"
fi

if [ "$DRY_RUN" -eq 0 ]; then
  IFS=',' read -r -a OPP_ARRAY <<< "$OPPONENTS"
  for req in "$TEACHER" "${OPP_ARRAY[@]}"; do
    if [ ! -f "$req" ]; then
      echo "missing required checkpoint: $req" >&2
      exit 1
    fi
  done
fi

if [ "$P22_ONLY" -eq 0 ]; then
  D22_DONE=0
  D22_RESUME_ARGS=()
  if [ -f runs/d22/model.safetensors ] && [ "$DRY_RUN" -eq 0 ]; then
    D22_CUR="$("${PY_CMD[@]}" -c "import json, mlx.core as mx; _, m = mx.load('runs/d22/model.safetensors', return_metadata=True); print(json.loads(m.get('meta', '{}')).get('iteration', 0))" 2>/dev/null || echo 0)"
    if [ "$D22_CUR" -ge "$D22_ITERS" ] && [ -f runs/d22/best.safetensors ]; then
      D22_DONE=1
    elif [ "$D22_CUR" -gt 0 ]; then
      D22_RESUME_ARGS=(--resume runs/d22/model.safetensors)
    fi
  fi
  if [ "$D22_DONE" -eq 1 ]; then
    echo "runs/d22/best.safetensors already at iter ${D22_CUR}/${D22_ITERS}; skipping Phase 2A (d22)."
  else
    echo "=== Phase 2A: d22 cross-obs distillation (obs=6, nudge-free, ${D22_ITERS} iters) ==="
    run_cmd "${PY_CMD[@]}" -m train.ppo \
      --out runs/d22 \
      --teacher "$TEACHER" \
      --distill-coef 1.0 \
      --critic-warmup 0 \
      --lr "$D22_LR" \
      --lr-final "$D22_LR_FINAL" \
      --bc-coef 0.015 \
      --iterations "$D22_ITERS" \
      --eval-every 20 \
      ${D22_RESUME_ARGS[@]+"${D22_RESUME_ARGS[@]}"} \
      "${COMMON_ARGS[@]}"
  fi
fi

if [ "$D22_ONLY" -eq 0 ]; then
  if [ -f runs/p22/model.safetensors ]; then
    P22_RESUME="runs/p22/model.safetensors"
  else
    P22_RESUME="runs/d22/best.safetensors"
  fi
  echo "=== Phase 2B: p22 full-pool NashPG PPO (resume=${P22_RESUME}, target iter ${P22_ITERS}) ==="
  run_cmd "${PY_CMD[@]}" -m train.ppo \
    --out runs/p22 \
    --resume "$P22_RESUME" \
    --lr "$P22_LR" \
    --lr-final "$P22_LR_FINAL" \
    --lam-intra 0.995 \
    --lam-turn 0.94 \
    --entropy-coef 0.02 \
    --entropy-target 0.38 \
    --entropy-step 1.1 \
    --ema-kl-coef 0.02 \
    --ema-decay 0.995 \
    --hybrid-snapshots true \
    --snapshot-every 25 \
    --habit-seats 0.15 \
    --bc-coef "$P22_BC_COEF" \
    --bc-coef-final "$P22_BC_COEF_FINAL" \
    --iterations "$P22_ITERS" \
    --eval-every 25 \
    "${COMMON_ARGS[@]}"

  echo "=== Export runs/p22/best.zvp ==="
  run_cmd "${PY_CMD[@]}" -m train.export runs/p22/best.safetensors runs/p22/best.zvp
fi
