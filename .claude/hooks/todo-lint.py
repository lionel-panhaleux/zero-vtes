#!/usr/bin/env python3
"""PostToolUse(Write|Edit): refuse parked-work markers in code.

Skips KRCG-generated tables.
"""

import json
import re
import sys

CODE_SUFFIXES = {"py", "ts", "js", "mjs", "svelte", "vue", "rs", "sh", "yml", "yaml", "toml"}
GENERATED_TABLES = ("engine/src/crypt.rs", "engine/src/library.rs", "engine/src/twda.rs")
WORDS = ("TO" + "DO", "FIX" + "ME", "X" + "XX", "HA" + "CK")
MARKER = re.compile(r"\b(" + "|".join(WORDS) + r")\b")


def main() -> int:
    try:
        payload = json.load(sys.stdin)
    except Exception:
        return 0

    tool_input = payload.get("tool_input") or {}
    path = tool_input.get("file_path") or ""
    if "." not in path or path.rsplit(".", 1)[-1] not in CODE_SUFFIXES:
        return 0
    if any(path.endswith(gen) for gen in GENERATED_TABLES):
        return 0

    written = (tool_input.get("content") or "") + (tool_input.get("new_string") or "")
    hits = [line.strip() for line in written.splitlines() if MARKER.search(line)]
    if not hits:
        return 0

    print(
        f"{path} introduces a parked-work marker:\n  "
        + "\n  ".join(hits[:5])
        + "\n\nThis repo forbids parked-work markers (CLAUDE.md, docs/principles.md). "
        "Either do the work now, or run /intake so it becomes a board line.",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    sys.exit(main())
