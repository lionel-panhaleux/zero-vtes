"""A checkpoint's policy as a `.zvp` file: what `zvtes-policy` loads to play
outside Python (the server's bots, docs/online-plan.md "The bots").

`uv run python -m train.export runs/<name>/best.safetensors policy.zvp`

The file: a text header — `zvp 1`, `d`, `layers`, `heads`, `obs <version>`
when the network reads `zvtes_env::obs::Version::V2` or later (absent: V1),
optionally `coalition_politics 1` (`B4`), one `vocab <key>`
line per vocabulary row, one `tensor <name> <dims…>` line per tensor — a
blank line, then the tensors' float32 values, little-endian, in header
order. The vocabulary keys let the loader re-key the embedding to its own
pool, as `remap_vocab` does here.
"""

import sys

import mlx.core as mx
import numpy as np

from train.model import AUX_HEAD_PREFIXES, load_checkpoint

NUDGE_KEYS = (
    "rescue_bonus",
    "pass_bonus",
    "reaction_bonus",
    "bleed_bonus",
    "idle_bonus",
    "draw_bonus",
    "stuck_bonus",
    "nightmare_bonus",
)


def dump(
    state,
    vocab,
    d,
    layers,
    heads=4,
    obs=1,
    coalition_politics=False,
    nudges=None,
    logit_cap=0.0,
    combat_gate=False,
):
    """The `.zvp` bytes of a policy's state dict saved under vocabulary
    `vocab` (keys by id), reading observation version `obs`."""
    assert len(vocab) == state["vocab.weight"].shape[0], "vocabulary and embedding differ"
    header = ["zvp 1", f"d {d}", f"layers {layers}", f"heads {heads}"]
    if obs != 1:
        header.append(f"obs {obs}")
    if coalition_politics:
        header.append("coalition_politics 1")
    if nudges is None and obs >= 6:
        nudges = False
    if nudges is not None:
        header.append(f"nudges {1 if nudges else 0}")
    if logit_cap and float(logit_cap) > 0.0:
        header.append(f"logit_cap {float(logit_cap):g}")
    if combat_gate:
        header.append("combat_gate 1")
    header += [f"vocab {key}" for key in vocab]
    blobs = []
    for name, tensor in state.items():
        if name.startswith(AUX_HEAD_PREFIXES):
            continue
        if isinstance(tensor, mx.array):
            tensor = tensor.astype(mx.float32)
        values = np.asarray(tensor, dtype="<f4")
        header.append(" ".join(["tensor", name, *map(str, values.shape)]))
        blobs.append(values.tobytes())
    return ("\n".join(header) + "\n\n").encode() + b"".join(blobs)


def export(checkpoint, out):
    saved = load_checkpoint(checkpoint)
    state = saved["model"]
    cfg = saved.get("config", {})
    d = state["vocab.weight"].shape[1]
    layers = cfg.get("layers") or 1 + max(
        int(k.split(".")[2]) for k in state if k.startswith("trunk.layers.")
    )
    obs = cfg.get("obs", 1)
    has_nudges = any(float(cfg.get(k, 0.0)) != 0.0 for k in NUDGE_KEYS)
    data = dump(
        state,
        saved["vocab"],
        d,
        layers,
        obs=obs,
        coalition_politics=bool(cfg.get("coalition_politics", False)),
        nudges=(has_nudges if obs >= 6 else None),
        logit_cap=float(cfg.get("logit_cap", 0.0)),
        combat_gate=bool(cfg.get("combat_gate", False)),
    )
    with open(out, "wb") as f:
        f.write(data)
    return len(data)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    size = export(sys.argv[1], sys.argv[2])
    print(f"{sys.argv[2]}: {size / 1e6:.2f} MB")


if __name__ == "__main__":
    main()
