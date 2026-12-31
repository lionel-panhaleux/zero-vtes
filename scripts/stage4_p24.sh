#!/usr/bin/env bash
# Stage 4 (Bot v2 `d24` -> `p24`) launcher (`docs/bot-v2.md` §7.7).
# Tuned for local Apple Silicon M6 (`games=1024, mb=1024, budget=64M`,
# ~12 GB peak Metal, ~249 smp/s) with Linux CUDA auto-tuning kept for
# high-bandwidth GPUs (`L40S`/`5090`/`H100`):
#   Phase 4A (`d24`): warm-start cross-obs (`obs=7 -> obs=8`) distillation
#                     from `served-p23` (`combat_gate=true`, already-capped
#                     teacher `teacher_logit_cap=0.0`, bounded student logits
#                     `logit_cap=15`, `z_loss=1e-4`, perspective-randomized
#                     HL-Gauss Critic sidecar `sidecar_human_rate=0.10`,
#                     `critic_dist_align=0.0`, and `T_SEAT` aux sidecar),
#                     handing off final `d24/model.safetensors`.
#   Phase 4B (`p24`): full-pool `NashPG` PPO (`d=256, L=4, obs=8`,
#                     `combat_gate=true`, `lam_turn=0.94`, linear `gw_weight=5`,
#                     `sidecar_human_rate=0.10`, `critic_dist_align=0.0`,
#                     frozen `served-p23` + punishing habits + rolling snapshots,
#                     `partner_rate=0.15`, `best_2v2_weight=0.35`, refreshed
#                     38-deck weak-deck predator pairing, weighted/rare-upweighted
#                     BC on locked `@data/p22-holdout.txt,@data/p23-holdout.txt`,
#                     and `p23`+`p22` human-win starts).
#
# Usage:
#   scripts/stage4_p24.sh [--dry-run] [--skip-setup] [--d24-only] [--p24-only]
#   scripts/stage4_p24.sh --sync-to user@host[:~/zero-vtes] [--dry-run]
#   scripts/stage4_p24.sh --pull-from user@host[:~/zero-vtes] [--dry-run]
set -euo pipefail

DRY_RUN=0
SKIP_SETUP=0
D24_ONLY=0
P24_ONLY=0
SYNC_TO=""
PULL_FROM=""
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) DRY_RUN=1 ;;
    --skip-setup) SKIP_SETUP=1 ;;
    --d24-only) D24_ONLY=1 ;;
    --p24-only) P24_ONLY=1 ;;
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
  echo "=== Syncing zero-vtes Stage 4 assets to ${REMOTE_HOST}:${REMOTE_DIR} ==="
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
    runs/served-p23.safetensors \
    "${REMOTE_HOST}:${REMOTE_DIR}/runs/"
  run_cmd rsync -az --delete -e "$RSYNC_SSH" \
    --exclude 'reports/' \
    data/server-records/ \
    "${REMOTE_HOST}:${REMOTE_DIR}/data/server-records/"
  echo "Sync complete. Launch on remote inside tmux:"
  echo "  ${RSYNC_SSH} ${REMOTE_HOST}"
  echo "  tmux new -s p24 'cd ${REMOTE_DIR} && scripts/stage4_p24.sh 2>&1 | tee p24.log'"
  exit 0
fi

if [ -n "$PULL_FROM" ]; then
  parse_remote "$PULL_FROM"
  RSYNC_SSH="ssh"
  if [ -n "${SSH_OPTS:-}" ]; then
    RSYNC_SSH="ssh ${SSH_OPTS}"
  fi
  echo "=== Pulling Stage 4 outputs from ${REMOTE_HOST}:${REMOTE_DIR} ==="
  run_cmd mkdir -p runs/d24 runs/p24
  run_cmd rsync -az -e "$RSYNC_SSH" "${REMOTE_HOST}:${REMOTE_DIR}/runs/d24/metrics.jsonl" runs/d24/ || true
  run_cmd rsync -az -e "$RSYNC_SSH" \
    "${REMOTE_HOST}:${REMOTE_DIR}/runs/p24/best.safetensors" \
    "${REMOTE_HOST}:${REMOTE_DIR}/runs/p24/best.zvp" \
    "${REMOTE_HOST}:${REMOTE_DIR}/runs/p24/model.safetensors" \
    "${REMOTE_HOST}:${REMOTE_DIR}/runs/p24/metrics.jsonl" \
    runs/p24/
  run_cmd rsync -az -e "$RSYNC_SSH" "${REMOTE_HOST}:${REMOTE_DIR}/p24.log" runs/p24.log || true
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

P23_CKPT="$(resolve_asset runs/served-p23.safetensors)"
REC_MAIN="$(resolve_asset data/records)"
REC_SERV="$(resolve_asset data/server-records)"
HELD_P22="$(resolve_asset data/p22-holdout.txt)"
HELD_P23="$(resolve_asset data/p23-holdout.txt)"

TEACHER="${TEACHER:-$P23_CKPT}"
OPPONENTS="${OPPONENTS:-$P23_CKPT}"
BC_PATHS="${BC_PATHS:-${REC_MAIN},${REC_SERV}}"
BC_OPPONENT_WEIGHTS="${BC_OPPONENT_WEIGHTS:-8f34b993=4,51de4a97=3,c35682a6=2}"
START_OPPONENT="${START_OPPONENT:-8f34b993,51de4a97}"

# 38 TWDA decks below 0.15 VP share in `runs/served-p23.decks.json`, paired
# with the 13 top-performing predators (`>= 0.40` share in `served-p23.decks.json`).
WEAK_DECKS="${WEAK_DECKS:-114,116,45,119,120,137,37,126,153,121,138,127,49,87,157,63,78,86,108,59,48,106,80,70,101,131,60,118,124,83,61,89,53,110,128,58,129,81}"
WEAK_RATE="${WEAK_RATE:-0.20}"
WEAK_MATCHUP_DECKS="${WEAK_MATCHUP_DECKS:-55,133,51,47,100,132,102,36,41,98,72,44,79}"
WEAK_MATCHUP_RATE="${WEAK_MATCHUP_RATE:-0.50}"

# served-p23 is at iter 2350 (already soft-capped at logit_cap=15, so keep
# teacher_logit_cap=0.0). On M6 (`1024/1024`), d24 runs 60 iters (~850k
# samples, matching d23) and p24 runs 2,000 iters (~28.5M samples) at lr=7e-5;
# on Linux CUDA (`2048/2048`), d24 runs 30 iters and p24 runs 1,200 at 1e-4.
D24_LR="${D24_LR:-0.0001}"
D24_LR_FINAL="${D24_LR_FINAL:-0.3}"
D24_TEACHER_LOGIT_CAP="${D24_TEACHER_LOGIT_CAP:-0.0}"
P24_LR_FINAL="${P24_LR_FINAL:-0.3}"
P24_BC_COEF="${P24_BC_COEF:-0.015}"
P24_BC_COEF_FINAL="${P24_BC_COEF_FINAL:-0.3333}"

if [ "$(uname -s)" = "Darwin" ]; then
  GAMES="${GAMES:-1024}"
  MINIBATCH="${MINIBATCH:-1024}"
  ATTENTION_BUDGET="${ATTENTION_BUDGET:-64000000}"
  EVAL_GAMES="${EVAL_GAMES:-128}"
  D24_ITERS="${D24_ITERS:-2410}"
  P24_ITERS="${P24_ITERS:-4410}"
  P24_LR="${P24_LR:-0.00007}"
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
  D24_ITERS="${D24_ITERS:-2380}"
  P24_ITERS="${P24_ITERS:-3580}"
  P24_LR="${P24_LR:-0.0001}"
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
  --critic-dist-align 0.0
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
  --bc-held-games "@${HELD_P22},@${HELD_P23}"
  --obs 8
  --combat-gate true
  --mech true
  --id-dropout 0.25
  --cross-attn true
  --combat-aux-coef 0.25
  --coalition-politics true
  --sidecar-per-game 24
  --sidecar-iters 3
  --sidecar-batch 256
  --sidecar-every 4
  --sidecar-human-rate 0.10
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
  for req in "$TEACHER" "$HELD_P22" "$HELD_P23" "${OPP_ARRAY[@]}"; do
    if [ ! -f "$req" ]; then
      echo "missing required asset: $req" >&2
      exit 1
    fi
  done
fi

if [ "$P24_ONLY" -eq 0 ]; then
  D24_DONE=0
  D24_RESUME="$TEACHER"
  if [ -f runs/d24/model.safetensors ] && [ "$DRY_RUN" -eq 0 ]; then
    D24_CUR="$("${PY_CMD[@]}" -c "import json, mlx.core as mx; _, m = mx.load('runs/d24/model.safetensors', return_metadata=True); print(json.loads(m.get('meta', '{}')).get('iteration', 0))" 2>/dev/null || echo 0)"
    if [ "$D24_CUR" -ge "$D24_ITERS" ]; then
      D24_DONE=1
    elif [ "$D24_CUR" -gt 2350 ]; then
      D24_RESUME="runs/d24/model.safetensors"
    fi
  fi
  if [ "$D24_DONE" -eq 1 ]; then
    echo "runs/d24/model.safetensors already at iter ${D24_CUR}/${D24_ITERS}; skipping Phase 4A (d24)."
  else
    echo "=== Phase 4A: d24 warm-start distillation (obs=7 -> obs=8, combat_gate=true, resume=${D24_RESUME}, target iter ${D24_ITERS}) ==="
    run_cmd "${PY_CMD[@]}" -m train.ppo \
      --out runs/d24 \
      --resume "$D24_RESUME" \
      --teacher "$TEACHER" \
      --teacher-logit-cap "$D24_TEACHER_LOGIT_CAP" \
      --distill-coef 1.0 \
      --critic-warmup 0 \
      --lr "$D24_LR" \
      --lr-final "$D24_LR_FINAL" \
      --bc-coef 0.015 \
      --iterations "$D24_ITERS" \
      --eval-every 15 \
      "${COMMON_ARGS[@]}"
  fi
fi

if [ "$D24_ONLY" -eq 0 ]; then
  if [ -f runs/p24/model.safetensors ] && [ "$DRY_RUN" -eq 0 ]; then
    P24_RESUME="runs/p24/model.safetensors"
  else
    P24_RESUME="runs/d24/model.safetensors"
  fi
  echo "=== Phase 4B: p24 full-pool NashPG PPO (resume=${P24_RESUME}, target iter ${P24_ITERS}) ==="
  run_cmd "${PY_CMD[@]}" -m train.ppo \
    --out runs/p24 \
    --resume "$P24_RESUME" \
    --lr "$P24_LR" \
    --lr-final "$P24_LR_FINAL" \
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
    --start-opponent "$START_OPPONENT" \
    --start-tables 0.08 \
    --start-winner true \
    --start-defender true \
    --bc-coef "$P24_BC_COEF" \
    --bc-coef-final "$P24_BC_COEF_FINAL" \
    --iterations "$P24_ITERS" \
    --eval-every 25 \
    "${COMMON_ARGS[@]}"

  echo "=== Export runs/p24/best.zvp ==="
  run_cmd "${PY_CMD[@]}" -m train.export runs/p24/best.safetensors runs/p24/best.zvp
fi
