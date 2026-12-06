#!/usr/bin/env bash
# Stage 1 (Bot v2 `p21`) cloud GPU launcher (`docs/bot-v2.md` §3).
# Runs on a 1x RTX 5090 / L40S (24-32 GB VRAM, 16-32 vCPU) using MLX CUDA 12:
#   Phase 1A (`d21`): 120 iters distilling `bench-v2-precons` (d=96, L=2) into
#                     `d=256, L=4` (`B1+B2+B4`) + critic warmup (~30-45 min).
#   Phase 1B (`p21`): 1000 iters full-pool PPO (`precons,anniversary,sabbat,twda`,
#                     ~70-80M learner decisions, ~10-13h, ~EUR 8-12).
#
# Usage:
#   scripts/stage1_p21.sh [--dry-run] [--skip-setup] [--d21-only] [--p21-only]
set -euo pipefail

DRY_RUN=0
SKIP_SETUP=0
D21_ONLY=0
P21_ONLY=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY_RUN=1 ;;
    --skip-setup) SKIP_SETUP=1 ;;
    --d21-only) D21_ONLY=1 ;;
    --p21-only) P21_ONLY=1 ;;
    *) echo "unknown arg: $arg" >&2; exit 2 ;;
  esac
done

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
# Ignore any pre-activated container venv (e.g. Vast.ai's `/venv/main`).
unset VIRTUAL_ENV CONDA_PREFIX

HELD_GAMES="2026-10-11T12-31-56,2026-10-11T15-45-47,2026-10-12T21-02-13,2026-10-12T21-50-21,e33fab34fee8ca4b,5dba3e6fc049f0b8,479c5dc6325e31b8,af299e69cc626225,2bee9103be47dfdc,1fdb12a004b14be8,3f390e5601f7bfd4,5af4d2bd173094f6,e79edc1df3520df7,7512b54e87ee02ee,40044b3e5a53807d,5150436d1548ad14,c6cf44988231afc0,2eba4903300cc1ce,02663047f37b00de,ddea072d86e8dddd,6306d19620836c71,c7b1ab172be6436b"

TEACHER="${TEACHER:-runs/bench-v2-precons/best.safetensors}"
OPPONENT="${OPPONENT:-runs/served-p18.safetensors}"
D21_ITERS="${D21_ITERS:-120}"
P21_ITERS="${P21_ITERS:-1120}"

COMMON_ARGS=(
  --decks precons,anniversary,sabbat,twda
  --games 2048
  --steps 64
  --epochs 3
  --minibatch 2048
  --attention-budget 64000000
  --d 256
  --layers 4
  --critic true
  --gw-weight 5.0
  --league true
  --opponents "$OPPONENT"
  --served-temperature 0.5
  --bot-seats 0.6
  --eval-games 256
  --bots-every 0
  --keep-evals true
  --rescue-bonus 6
  --bleed-bonus 4
  --idle-bonus 3
  --draw-bonus 7
  --stuck-bonus 6
  --nightmare-bonus 6
  --bc data/records,data/server-records
  --bc-coef 0.01
  --bc-batch 256
  --bc-every 4
  --bc-games-weight zero-vtes-replay=2
  --bc-held-games "$HELD_GAMES"
  --obs 5
  --mech true
  --id-dropout 0.25
  --cross-attn true
  --combat-aux-coef 0.25
  --coalition-politics true
  --gru false
)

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
  uv run python -c "import mlx.core as mx; assert mx.default_device().type == mx.DeviceType.gpu, f'GPU unavailable: {mx.default_device()}'; print('MLX:', mx.__version__, mx.default_device(), mx.device_info())"
fi

if [ "$DRY_RUN" -eq 0 ]; then
  for req in "$TEACHER" "$OPPONENT"; do
    if [ ! -f "$req" ]; then
      echo "missing required checkpoint: $req" >&2
      exit 1
    fi
  done
fi

if [ "$P21_ONLY" -eq 0 ]; then
  if [ -f runs/d21/best.safetensors ] && [ "$DRY_RUN" -eq 0 ]; then
    echo "runs/d21/best.safetensors already exists; skipping Phase 1A (d21)."
  else
    echo "=== Phase 1A: d21 distillation (d=256, L=4, B1+B2+B4, ${D21_ITERS} iters) ==="
    run_cmd uv run python -m train.ppo \
      --out runs/d21 \
      --teacher "$TEACHER" \
      --distill-coef 1.0 \
      --critic-warmup 0 \
      --lr 0.0003 \
      --lr-final 0.3 \
      --iterations "$D21_ITERS" \
      --eval-every 20 \
      "${COMMON_ARGS[@]}"
  fi
fi

if [ "$D21_ONLY" -eq 0 ]; then
  if [ -f runs/p21/model.safetensors ]; then
    P21_RESUME="runs/p21/model.safetensors"
  else
    P21_RESUME="runs/d21/best.safetensors"
  fi
  echo "=== Phase 1B: p21 full-pool PPO (resume=${P21_RESUME}, target iter ${P21_ITERS}) ==="
  run_cmd uv run python -m train.ppo \
    --out runs/p21 \
    --resume "$P21_RESUME" \
    --lr 0.0001 \
    --lr-final 0.3 \
    --entropy-coef 0.033 \
    --entropy-target 0.65 \
    --entropy-step 1.1 \
    --iterations "$P21_ITERS" \
    --eval-every 25 \
    "${COMMON_ARGS[@]}"

  echo "=== Export runs/p21/best.zvp ==="
  run_cmd uv run python -m train.export runs/p21/best.safetensors runs/p21/best.zvp
fi
