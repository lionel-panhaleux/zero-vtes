#!/usr/bin/env bash
# Stage 3 (Bot v2 `d23` -> `p23`) launcher (`docs/bot-v2.md` §7.7).
# Auto-tunes batch geometry for OVHcloud / Linux CUDA 12 (`l40s-1-gpu` 48 GB,
# `l4-1-gpu` 24 GB, RTX 4090/5090) or local Apple Silicon (Darwin):
#   Phase 3A (`d23`): 30 iters warm-start cross-obs (`obs=6 -> obs=7`)
#                     distillation from `served-p22` with soft-capped teacher
#                     logits (`teacher_logit_cap=10`), bounded student logits
#                     (`logit_cap=15`, `z_loss=1e-4`), HL-Gauss Critic alignment,
#                     and `T_SEAT` aux sidecar.
#   Phase 3B (`p23`): 1,200 iters full-pool `NashPG` PPO (`d=256, L=4, obs=7`,
#                     `lam_turn=0.94`, HL-Gauss + `critic_dist_align=0.5`,
#                     `partner_rate=0.15`, `best_2v2_weight=0.35`, weak-deck
#                     predator pairing, weighted/rare-upweighted BC on locked
#                     `@data/p22-holdout.txt`, and `p22` human-win starts).
#
# Usage:
#   scripts/stage3_p23.sh [--dry-run] [--skip-setup] [--d23-only] [--p23-only]
#   scripts/stage3_p23.sh --sync-to user@host[:~/zero-vtes] [--dry-run]
#   scripts/stage3_p23.sh --pull-from user@host[:~/zero-vtes] [--dry-run]
set -euo pipefail

DRY_RUN=0
SKIP_SETUP=0
D23_ONLY=0
P23_ONLY=0
SYNC_TO=""
PULL_FROM=""
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) DRY_RUN=1 ;;
    --skip-setup) SKIP_SETUP=1 ;;
    --d23-only) D23_ONLY=1 ;;
    --p23-only) P23_ONLY=1 ;;
    --sync-to)
      shift
      SYNC_TO="${1:?--sync-to requires user@host[:dir]}"
      ;;
    --pull-from)
      shift
      PULL_FROM="${1:?--pull-from requires user@host[:dir]}"
      ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
  shift
done

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
# Ignore any pre-activated container venv (e.g. Vast.ai's `/venv/main`).
unset VIRTUAL_ENV CONDA_PREFIX

run_cmd() {
  if [ "$DRY_RUN" -eq 1 ]; then
    printf '+ '
    printf '%q ' "$@"
    printf '\n'
  else
    "$@"
  fi
}

parse_remote() {
  local spec="$1"
  if [[ "$spec" == *:* ]]; then
    REMOTE_HOST="${spec%%:*}"
    REMOTE_DIR="${spec#*:}"
  else
    REMOTE_HOST="$spec"
    REMOTE_DIR="zero-vtes"
  fi
}

if [ -n "$SYNC_TO" ]; then
  parse_remote "$SYNC_TO"
  SSH_CMD=(ssh)
  RSYNC_SSH="ssh"
  if [ -n "${SSH_OPTS:-}" ]; then
    # shellcheck disable=SC2206
    SSH_CMD+=(${SSH_OPTS})
    RSYNC_SSH="ssh ${SSH_OPTS}"
  fi
  echo "=== Syncing zero-vtes Stage 3 assets to ${REMOTE_HOST}:${REMOTE_DIR} ==="
  run_cmd "${SSH_CMD[@]}" "$REMOTE_HOST" "mkdir -p '${REMOTE_DIR}/runs' '${REMOTE_DIR}/data'"
  run_cmd rsync -az --delete -e "$RSYNC_SSH" \
    --exclude '.git' \
    --exclude '.DS_Store' \
    --exclude 'target' \
    --exclude '.venv' \
    --exclude '.worktrees' \
    --exclude 'runs' \
    --exclude 'web' \
    --exclude 'deploy' \
    --exclude 'sdk' \
    --exclude 'data/server-records' \
    ./ "${REMOTE_HOST}:${REMOTE_DIR}/"
  run_cmd rsync -az -e "$RSYNC_SSH" \
    runs/served-p22.safetensors \
    runs/served-p21.safetensors \
    "${REMOTE_HOST}:${REMOTE_DIR}/runs/"
  run_cmd rsync -az --delete -e "$RSYNC_SSH" \
    --exclude 'reports/' \
    data/server-records/ \
    "${REMOTE_HOST}:${REMOTE_DIR}/data/server-records/"
  echo "Sync complete. Launch on remote inside tmux:"
  echo "  ${RSYNC_SSH} ${REMOTE_HOST}"
  echo "  tmux new -s p23 'cd ${REMOTE_DIR} && scripts/stage3_p23.sh 2>&1 | tee p23.log'"
  exit 0
fi

if [ -n "$PULL_FROM" ]; then
  parse_remote "$PULL_FROM"
  RSYNC_SSH="ssh"
  if [ -n "${SSH_OPTS:-}" ]; then
    RSYNC_SSH="ssh ${SSH_OPTS}"
  fi
  echo "=== Pulling Stage 3 outputs from ${REMOTE_HOST}:${REMOTE_DIR} ==="
  run_cmd mkdir -p runs/d23 runs/p23
  run_cmd rsync -az -e "$RSYNC_SSH" "${REMOTE_HOST}:${REMOTE_DIR}/runs/d23/metrics.jsonl" runs/d23/ || true
  run_cmd rsync -az -e "$RSYNC_SSH" \
    "${REMOTE_HOST}:${REMOTE_DIR}/runs/p23/best.safetensors" \
    "${REMOTE_HOST}:${REMOTE_DIR}/runs/p23/best.zvp" \
    "${REMOTE_HOST}:${REMOTE_DIR}/runs/p23/model.safetensors" \
    "${REMOTE_HOST}:${REMOTE_DIR}/runs/p23/metrics.jsonl" \
    runs/p23/
  run_cmd rsync -az -e "$RSYNC_SSH" "${REMOTE_HOST}:${REMOTE_DIR}/p23.log" runs/p23.log || true
  exit 0
fi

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

P22_CKPT="$(resolve_asset runs/served-p22.safetensors)"
P21_CKPT="$(resolve_asset runs/served-p21.safetensors)"
REC_MAIN="$(resolve_asset data/records)"
REC_SERV="$(resolve_asset data/server-records)"
HELD_FILE="$(resolve_asset data/p22-holdout.txt)"

TEACHER="${TEACHER:-$P22_CKPT}"
OPPONENTS="${OPPONENTS:-${P22_CKPT},${P21_CKPT}}"
BC_PATHS="${BC_PATHS:-${REC_MAIN},${REC_SERV}}"
BC_OPPONENT_WEIGHTS="${BC_OPPONENT_WEIGHTS:-51de4a97=3,a78e7429=2}"

# 33 TWDA decks below 0.15 VP share in `runs/served-p22.decks.json`, paired
# with aggressive/top-performing predators (`>= 0.40` share + Brujah/Malk).
WEAK_DECKS="${WEAK_DECKS:-137,113,126,120,124,138,116,45,78,145,106,144,89,127,122,131,135,142,157,37,153,118,48,59,121,156,75,130,103,81,93,83,146}"
WEAK_RATE="${WEAK_RATE:-0.20}"
WEAK_MATCHUP_DECKS="${WEAK_MATCHUP_DECKS:-79,133,134,34,97,98,55,51,8,2}"
WEAK_MATCHUP_RATE="${WEAK_MATCHUP_RATE:-0.50}"

# served-p22 is at iter 1120: d23 runs 30 warm-start iters (1121..1150),
# p23 runs 1200 full-pool PPO iters (1151..2350).
D23_ITERS="${D23_ITERS:-1150}"
D23_LR="${D23_LR:-0.0001}"
D23_LR_FINAL="${D23_LR_FINAL:-0.3}"
P23_ITERS="${P23_ITERS:-2350}"
P23_LR="${P23_LR:-0.0001}"
P23_LR_FINAL="${P23_LR_FINAL:-0.3}"
P23_BC_COEF="${P23_BC_COEF:-0.015}"
P23_BC_COEF_FINAL="${P23_BC_COEF_FINAL:-0.3333}"

if [ "$(uname -s)" = "Darwin" ]; then
  GAMES="${GAMES:-1024}"
  MINIBATCH="${MINIBATCH:-1024}"
  ATTENTION_BUDGET="${ATTENTION_BUDGET:-32000000}"
  EVAL_GAMES="${EVAL_GAMES:-128}"
else
  VRAM_MB=0
  if command -v nvidia-smi >/dev/null 2>&1; then
    VRAM_MB="$(nvidia-smi --query-gpu=memory.total --format=csv,noheader,nounits 2>/dev/null | head -n 1 | tr -d ' ' || echo 0)"
  fi
  GAMES="${GAMES:-2048}"
  MINIBATCH="${MINIBATCH:-2048}"
  if [ "${VRAM_MB:-0}" -gt 0 ] && [ "$VRAM_MB" -lt 40000 ]; then
    ATTENTION_BUDGET="${ATTENTION_BUDGET:-16000000}"
  else
    ATTENTION_BUDGET="${ATTENTION_BUDGET:-64000000}"
  fi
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
  --logit-cap 15.0
  --z-loss-coef 0.0001
  --hl-gauss-sigma 0.375
  --critic-dist-align 0.5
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
  --bc-opponent-weights "$BC_OPPONENT_WEIGHTS"
  --bc-rare-weight 3.0
  --bc-held-games "@${HELD_FILE}"
  --obs 7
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

if [ "$SKIP_SETUP" -eq 1 ] && [ -x ".venv/bin/python" ]; then
  PY_CMD=(.venv/bin/python)
else
  PY_CMD=(uv run python)
fi

if [ "$SKIP_SETUP" -eq 0 ] && [ "$DRY_RUN" -eq 0 ]; then
  SUDO=""
  if [ "$(id -u)" -ne 0 ] && command -v sudo >/dev/null 2>&1; then
    SUDO="sudo"
  fi
  if [ "$(uname -s)" = "Linux" ] && command -v apt-get >/dev/null 2>&1; then
    MISSING=()
    command -v cc >/dev/null 2>&1 || MISSING+=(build-essential)
    command -v curl >/dev/null 2>&1 || MISSING+=(curl ca-certificates)
    command -v tmux >/dev/null 2>&1 || MISSING+=(tmux)
    command -v rsync >/dev/null 2>&1 || MISSING+=(rsync)
    if [ "${#MISSING[@]}" -gt 0 ]; then
      $SUDO apt-get update -qq && $SUDO apt-get install -y -qq "${MISSING[@]}"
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
    CUDA_EXTRA="${CUDA_EXTRA:-}"
    if [ -z "$CUDA_EXTRA" ]; then
      if [ -x /usr/local/cuda/bin/nvcc ] && /usr/local/cuda/bin/nvcc --version | grep -q "release 13\."; then
        CUDA_EXTRA="cuda13"
      else
        CUDA_EXTRA="cuda12"
      fi
    fi
    uv sync --extra "$CUDA_EXTRA"
  else
    uv sync
  fi
  uv run maturin develop --uv --release -m crates/py/Cargo.toml
  "${PY_CMD[@]}" -c "import mlx.core as mx; assert mx.default_device().type == mx.DeviceType.gpu, f'GPU unavailable: {mx.default_device()}'; x = mx.ones((4, 8)); y = mx.take(x, mx.array([0, 2], dtype=mx.int32), axis=0) @ x.T; mx.eval(y); print('MLX:', mx.__version__, mx.default_device(), mx.device_info())"
fi

if [ "$DRY_RUN" -eq 0 ]; then
  IFS=',' read -r -a OPP_ARRAY <<< "$OPPONENTS"
  for req in "$TEACHER" "$HELD_FILE" "${OPP_ARRAY[@]}"; do
    if [ ! -f "$req" ]; then
      echo "missing required asset: $req" >&2
      exit 1
    fi
  done
fi

if [ "$P23_ONLY" -eq 0 ]; then
  D23_DONE=0
  D23_RESUME="$TEACHER"
  if [ -f runs/d23/model.safetensors ] && [ "$DRY_RUN" -eq 0 ]; then
    D23_CUR="$("${PY_CMD[@]}" -c "import json, mlx.core as mx; _, m = mx.load('runs/d23/model.safetensors', return_metadata=True); print(json.loads(m.get('meta', '{}')).get('iteration', 0))" 2>/dev/null || echo 0)"
    if [ "$D23_CUR" -ge "$D23_ITERS" ] && [ -f runs/d23/best.safetensors ]; then
      D23_DONE=1
    elif [ "$D23_CUR" -gt 1120 ]; then
      D23_RESUME="runs/d23/model.safetensors"
    fi
  fi
  if [ "$D23_DONE" -eq 1 ]; then
    echo "runs/d23/best.safetensors already at iter ${D23_CUR}/${D23_ITERS}; skipping Phase 3A (d23)."
  else
    echo "=== Phase 3A: d23 warm-start distillation (obs=6 -> obs=7, resume=${D23_RESUME}, target iter ${D23_ITERS}) ==="
    run_cmd "${PY_CMD[@]}" -m train.ppo \
      --out runs/d23 \
      --resume "$D23_RESUME" \
      --teacher "$TEACHER" \
      --teacher-logit-cap 10.0 \
      --distill-coef 1.0 \
      --critic-warmup 0 \
      --lr "$D23_LR" \
      --lr-final "$D23_LR_FINAL" \
      --bc-coef 0.015 \
      --iterations "$D23_ITERS" \
      --eval-every 15 \
      "${COMMON_ARGS[@]}"
  fi
fi

if [ "$D23_ONLY" -eq 0 ]; then
  if [ -f runs/p23/model.safetensors ]; then
    P23_RESUME="runs/p23/model.safetensors"
  else
    P23_RESUME="runs/d23/best.safetensors"
    if [ "$DRY_RUN" -eq 0 ] && [ ! -f "$P23_RESUME" ]; then
      P23_RESUME="runs/d23/model.safetensors"
    fi
  fi
  echo "=== Phase 3B: p23 full-pool NashPG PPO (resume=${P23_RESUME}, target iter ${P23_ITERS}) ==="
  run_cmd "${PY_CMD[@]}" -m train.ppo \
    --out runs/p23 \
    --resume "$P23_RESUME" \
    --lr "$P23_LR" \
    --lr-final "$P23_LR_FINAL" \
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
    --partner-rate 0.15 \
    --best-2v2-weight 0.35 \
    --weak-decks "$WEAK_DECKS" \
    --weak-rate "$WEAK_RATE" \
    --weak-matchup-decks "$WEAK_MATCHUP_DECKS" \
    --weak-matchup-rate "$WEAK_MATCHUP_RATE" \
    --starts "$REC_SERV" \
    --start-opponent 51de4a97 \
    --start-tables 0.08 \
    --start-winner true \
    --start-defender true \
    --bc-coef "$P23_BC_COEF" \
    --bc-coef-final "$P23_BC_COEF_FINAL" \
    --iterations "$P23_ITERS" \
    --eval-every 25 \
    "${COMMON_ARGS[@]}"

  echo "=== Export runs/p23/best.zvp ==="
  run_cmd "${PY_CMD[@]}" -m train.export runs/p23/best.safetensors runs/p23/best.zvp
fi
