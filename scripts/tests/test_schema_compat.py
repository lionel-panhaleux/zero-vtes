"""scripts/schema_compat.py, run on a scratch repository."""

import json
import shutil
import subprocess
from pathlib import Path

COMPAT = Path(__file__).resolve().parent.parent / "schema_compat.py"


def git(root, *args):
    subprocess.run(["git", *args], cwd=root, check=True, capture_output=True)


def write(root, path, text):
    f = root / path
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_text(text)


def init_repo(root, version="3.13.0", props=None):
    (root / "scripts").mkdir()
    shutil.copy(COMPAT, root / "scripts" / "schema_compat.py")
    schema = {"$defs": {"Thing": {"type": "object", "properties": props or {"a": {"type": "string"}}}}}
    write(root, "crates/api/schema.json", json.dumps(schema))
    write(root, "crates/api/src/lib.rs", f'pub const PROTOCOL_VERSION: &str = "{version}";\n')
    git(root, "init", "-q", "-b", "main")
    git(root, "-c", "user.name=t", "-c", "user.email=t@t", "add", ".")
    git(root, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base")


def test_removal_in_beta_3x_requires_major_bump(tmp_path):
    init_repo(tmp_path, "3.13.0", {"a": {"type": "string"}, "b": {"type": "string"}})
    # Removing `b` with only a minor 3.14.0 bump must fail in beta 3.x.
    write(
        tmp_path,
        "crates/api/schema.json",
        json.dumps({"$defs": {"Thing": {"type": "object", "properties": {"a": {"type": "string"}}}}}),
    )
    write(tmp_path, "crates/api/src/lib.rs", 'pub const PROTOCOL_VERSION: &str = "3.14.0";\n')
    res = subprocess.run(
        ["python3", "scripts/schema_compat.py", "--check"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
    )
    assert res.returncode == 1
    assert "major version bump" in res.stderr

    # A major 4.0.0 bump passes.
    write(tmp_path, "crates/api/src/lib.rs", 'pub const PROTOCOL_VERSION: &str = "4.0.0";\n')
    res = subprocess.run(
        ["python3", "scripts/schema_compat.py", "--check"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
    )
    assert res.returncode == 0
