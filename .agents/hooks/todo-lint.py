#!/usr/bin/env python3
"""PreToolUse(write_file|edit_file|...): refuse parked-work markers in code.

Skips KRCG-generated tables.
"""

import json
import re
import sys

CODE_SUFFIXES = {"py", "ts", "js", "mjs", "svelte", "vue", "rs", "sh", "yml", "yaml", "toml"}
GENERATED_TABLES = ("engine/src/crypt.rs", "engine/src/library.rs", "engine/src/twda.rs")
WORDS = ("TO" + "DO", "FIX" + "ME", "X" + "XX", "HA" + "CK")
MARKER = re.compile(r"\b(" + "|".join(WORDS) + r")\b")


def extract_written(args: dict) -> str:
    parts = [
        args.get("Content") or "",
        args.get("Replacement") or "",
        args.get("CodeContent") or "",
        args.get("ReplacementContent") or "",
    ]
    for chunk in args.get("Edits") or []:
        if isinstance(chunk, dict):
            parts.append(chunk.get("Replacement") or "")
    for chunk in args.get("ReplacementChunks") or []:
        if isinstance(chunk, dict):
            parts.append(chunk.get("ReplacementContent") or "")
    return "\n".join(parts)


def allow() -> int:
    print(json.dumps({"decision": "allow"}))
    return 0


def main() -> int:
    try:
        payload = json.load(sys.stdin)
    except Exception:
        return allow()

    args = (payload.get("toolCall") or {}).get("args") or {}
    path = args.get("Path") or args.get("TargetFile") or args.get("AbsolutePath") or ""
    if "." not in path or path.rsplit(".", 1)[-1] not in CODE_SUFFIXES:
        return allow()
    if any(path.endswith(gen) for gen in GENERATED_TABLES):
        return allow()

    written = extract_written(args)
    hits = [line.strip() for line in written.splitlines() if MARKER.search(line)]
    if not hits:
        return allow()

    reason = (
        f"{path} introduces a parked-work marker:\n  "
        + "\n  ".join(hits[:5])
        + "\n\nThis repo forbids parked-work markers (AGENTS.md, docs/principles.md). "
        "Either do the work now, or run /intake so it becomes a board line."
    )
    print(json.dumps({"decision": "deny", "reason": reason}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
