"""One-time converter from legacy PyTorch `.pt` checkpoints to MLX `.safetensors`
format without requiring `torch` at runtime.

    uv run python -m train.convert_pt runs/served-p18.pt runs/served-p18.safetensors
    uv run python -m train.convert_pt runs/bench-v2-precons/best.pt runs/bench-v2-precons/best.safetensors
"""

import collections
import io
import pickle
import sys
import zipfile

import mlx.core as mx
import numpy as np

from train.model import save_checkpoint

_STORAGE_DTYPES = {
    "FloatStorage": np.dtype("<f4"),
    "DoubleStorage": np.dtype("<f8"),
    "HalfStorage": np.dtype("<f2"),
    "LongStorage": np.dtype("<i8"),
    "IntStorage": np.dtype("<i4"),
    "ShortStorage": np.dtype("<i2"),
    "CharStorage": np.dtype("<i1"),
    "ByteStorage": np.dtype("<u1"),
    "BoolStorage": np.dtype("?"),
}


class _StorageType:
    def __init__(self, dtype):
        self.dtype = dtype


def _rebuild_tensor_v2(storage, storage_offset, size, stride, requires_grad, backward_hooks):
    if storage.dtype == "bfloat16":
        raw = np.frombuffer(storage.data, dtype=np.uint16, offset=storage_offset * 2)
        arr = (raw.astype(np.uint32) << 16).view(np.float32)
    else:
        dt = storage.dtype
        arr = np.frombuffer(storage.data, dtype=dt, offset=storage_offset * dt.itemsize)
    if not size:
        return arr[0].copy()
    itemsize = arr.dtype.itemsize
    byte_strides = tuple(s * itemsize for s in stride)
    view = np.lib.stride_tricks.as_strided(arr, shape=tuple(size), strides=byte_strides)
    return np.ascontiguousarray(view)


class _Storage:
    def __init__(self, dtype, data):
        self.dtype = dtype
        self.data = data


class _PtUnpickler(pickle.Unpickler):
    def __init__(self, file, zf, prefix):
        super().__init__(file)
        self._zf = zf
        self._prefix = prefix
        self._cache = {}

    def find_class(self, module, name):
        if module == "collections" and name == "OrderedDict":
            return collections.OrderedDict
        if module == "torch._utils" and name == "_rebuild_tensor_v2":
            return _rebuild_tensor_v2
        if module == "torch" and name in _STORAGE_DTYPES:
            return _StorageType(_STORAGE_DTYPES[name])
        if module == "torch" and name == "BFloat16Storage":
            return _StorageType("bfloat16")
        raise pickle.UnpicklingError(f"unsupported global {module}.{name}")

    def persistent_load(self, pid):
        tag, cls, key, _location, _numel = pid
        assert tag == "storage", f"unexpected persistent_load tag {tag!r}"
        if key not in self._cache:
            self._cache[key] = _Storage(cls.dtype, self._zf.read(f"{self._prefix}data/{key}"))
        return self._cache[key]


def load_pt(path):
    """Read a PyTorch zip `.pt` checkpoint into plain Python dicts and numpy arrays."""
    with zipfile.ZipFile(path, "r") as zf:
        pkl_name = next(n for n in zf.namelist() if n.endswith("data.pkl"))
        prefix = pkl_name[: -len("data.pkl")]
        with zf.open(pkl_name) as f:
            return _PtUnpickler(io.BytesIO(f.read()), zf, prefix).load()


def _to_json_safe(obj):
    if isinstance(obj, dict):
        return {str(k): _to_json_safe(v) for k, v in obj.items()}
    if isinstance(obj, (list, tuple)):
        return [_to_json_safe(v) for v in obj]
    if isinstance(obj, np.generic):
        return obj.item()
    return obj


_TENSOR_SECTIONS = ("model", "critic", "exploiter", "value")
_SKIP_SECTIONS = ("optimizer", "critic_optimizer", "exploiter_optimizer")


def convert_pt(src, dst):
    """Convert a legacy `.pt` checkpoint (`model`/`critic`/`exploiter`/`value`
    plus metadata) to MLX `.safetensors`."""
    saved = load_pt(src)
    if all(isinstance(v, np.ndarray) for v in saved.values()):
        sections = {"model": {k: mx.array(v.astype(np.float32)) for k, v in saved.items()}}
        save_checkpoint(dst, sections, {})
        return sections, {}

    sections = {}
    meta = {}
    for k, v in saved.items():
        if k in _SKIP_SECTIONS:
            continue
        if k in _TENSOR_SECTIONS and isinstance(v, dict):
            sections[k] = {tk: mx.array(tv.astype(np.float32)) for tk, tv in v.items()}
        else:
            meta[k] = _to_json_safe(v)
    save_checkpoint(dst, sections, meta)
    return sections, meta


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sections, meta = convert_pt(sys.argv[1], sys.argv[2])
    counts = {k: len(v) for k, v in sections.items()}
    print(f"{sys.argv[2]}: sections={counts} iteration={meta.get('iteration')}")


if __name__ == "__main__":
    main()
