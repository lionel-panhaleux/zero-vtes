#!/usr/bin/env python3
"""PostToolUse(Write|Edit): flag a touched test file for reviewer attention."""

import json
import sys


def is_test(path: str) -> bool:
    name = path.rsplit("/", 1)[-1]
    return (
        "/tests/" in path
        or name.startswith("test_")
        or ".spec." in name
        or "conftest" in name
    )


def main() -> int:
    try:
        payload = json.load(sys.stdin)
    except Exception:
        return 0

    path = (payload.get("tool_input") or {}).get("file_path") or ""
    if not path or not is_test(path):
        return 0

    print(
        json.dumps(
            {
                "hookSpecificOutput": {
                    "hookEventName": "PostToolUse",
                    "additionalContext": (
                        f"Test file touched: {path}. Before shipping, be able to name "
                        "the ruling, rules-qa item, protocol clause, or docs claim this "
                        "test traces to. Weakening or deleting an assertion is blocking "
                        "unless the declared behavior changed in the same diff."
                    ),
                }
            }
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
