#!/usr/bin/env python3
"""PreToolUse(write_file|edit_file|...): enforce core Rust comment parsimony.

Guards crates/engine/src (excluding cards/defs/, cards/vampires/, and generated
tables), crates/host/src, crates/env/src, and crates/policy/src against overlong
comment blocks (>3 lines for // or ///, >4 lines for //!), discipline-tag card
citations ([DOM], [obf]), and multi-word VTES card names in production comments
(docs/engine.md §5).
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SKIP_ENGINE_DIRS = ("cards/defs/", "cards/vampires/")
SKIP_ENGINE_FILES = ("crypt.rs", "library.rs", "twda.rs", "decks.rs")
SKIP_HOST_FILES = ("passes_told.rs", "targets_told.rs", "terms_told.rs")

MAX_COMMENT_LINES = 3
MAX_MODULE_DOC_LINES = 4

DISCIPLINES = (
    "abo|ani|aus|cel|chi|dai|def|dem|dom|fli|for|inn|jud|mal|mar|mel|myt|"
    "nec|obe|obf|obl|obt|pot|pre|pro|qui|red|san|ser|spi|str|tem|tha|thn|"
    "val|ven|vic|vis|viz"
)
DISC_TAG_RE = re.compile(
    rf"\[(?:{DISCIPLINES}|(?:{DISCIPLINES.upper()})|FLIGHT)\]"
)
TEST_MOD_RE = re.compile(
    r"(?m)^#\[cfg\(test\)\]\s*\n(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{"
)
CARD_NAME_RE = re.compile(r'^\s+name: "((?:[^"\\]|\\.)*)",', re.M)
WORD_RE = re.compile(r"[A-Za-z0-9_]+")

# VTES rules terms or CARD_NAMES_ALLOWED literals that happen to be multi-word
# card names (kept in sync with crates/engine/tests/lint.rs).
ALLOWED_MULTI_WORD_NAMES = {
    "Red List",
    "Blood Hunt",
    "Blood Bond",
    "Anarch Convert",
    "Life Boon",
    "Mithraic Cultist",
    "Mithraeum, London, The",
}


def is_core_rust(path: str) -> bool:
    norm = path.replace("\\", "/")
    if not norm.endswith(".rs"):
        return False
    for marker in ("crates/env/src/", "crates/policy/src/"):
        if marker in norm:
            return True
    host_marker = "crates/host/src/"
    host_idx = norm.find(host_marker)
    if host_idx >= 0:
        rel = norm[host_idx + len(host_marker) :]
        return rel not in SKIP_HOST_FILES
    marker = "crates/engine/src/"
    idx = norm.find(marker)
    if idx < 0:
        return False
    rel = norm[idx + len(marker) :]
    if any(rel.startswith(d) for d in SKIP_ENGINE_DIRS):
        return False
    return rel not in SKIP_ENGINE_FILES


def strip_test_mod(text: str) -> str:
    m = TEST_MOD_RE.search(text)
    return text[: m.start()] if m else text


def target_is_only_in_test_mod(path: str, targets: list[str]) -> bool:
    if not targets:
        return False
    p = Path(path)
    if not p.is_absolute():
        p = ROOT / p
    if not p.is_file():
        return False
    try:
        src = p.read_text(encoding="utf-8")
    except OSError:
        return False
    m = TEST_MOD_RE.search(src)
    if not m:
        return False
    prod = src[: m.start()]
    return all(t and t not in prod for t in targets)


def extract_written_chunks(args: dict) -> tuple[list[str], list[str]]:
    chunks: list[str] = []
    targets: list[str] = []
    for key in ("Content", "Replacement", "CodeContent", "ReplacementContent"):
        val = args.get(key)
        if val:
            chunks.append(val)
    for key in ("Target", "TargetContent"):
        val = args.get(key)
        if val:
            targets.append(val)
    for chunk in args.get("Edits") or []:
        if isinstance(chunk, dict):
            if chunk.get("Replacement"):
                chunks.append(chunk["Replacement"])
            if chunk.get("Target"):
                targets.append(chunk["Target"])
    for chunk in args.get("ReplacementChunks") or []:
        if isinstance(chunk, dict):
            if chunk.get("ReplacementContent"):
                chunks.append(chunk["ReplacementContent"])
            if chunk.get("TargetContent"):
                targets.append(chunk["TargetContent"])
    return chunks, targets


def load_multi_word_card_index() -> dict[str, list[tuple[int, str]]]:
    names: set[str] = set()
    for rel in ("crates/engine/src/library.rs", "crates/engine/src/crypt.rs"):
        p = ROOT / rel
        if not p.is_file():
            continue
        for raw in CARD_NAME_RE.findall(p.read_text(encoding="utf-8")):
            name = raw.replace('\\"', '"')
            if " " in name and len(name) >= 6:
                names.add(name)
            if name.endswith(", The"):
                the_name = "The " + name[:-5]
                if len(the_name) >= 6:
                    names.add(the_name)
    names -= ALLOWED_MULTI_WORD_NAMES
    index: dict[str, list[tuple[int, str]]] = {}
    for name in sorted(names):
        m = WORD_RE.search(name)
        if m:
            index.setdefault(m.group(0), []).append((m.start(), name))
    return index


def trailing_comment(line: str) -> str | None:
    in_str = False
    in_char = False
    esc = False
    i = 0
    n = len(line)
    while i < n:
        ch = line[i]
        if not in_str and not in_char and ch == "/" and i + 1 < n and line[i + 1] == "/":
            return line[i:]
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
        elif in_char:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == "'":
                in_char = False
        else:
            if ch == '"':
                in_str = True
            elif ch == "'" and i + 1 < n and (
                line[i + 1] == "\\" or (i + 2 < n and line[i + 2] == "'")
            ):
                in_char = True
        i += 1
    return None


def comment_blocks(text: str) -> list[tuple[str, list[str]]]:
    blocks: list[tuple[str, list[str]]] = []
    cur_kind: str | None = None
    cur_lines: list[str] = []
    for line in text.splitlines():
        s = line.lstrip()
        if s.startswith("//!"):
            kind = "//!"
        elif s.startswith("///"):
            kind = "///"
        elif s.startswith("//"):
            kind = "//"
        else:
            if cur_lines:
                blocks.append((cur_kind or "//", cur_lines))
                cur_lines = []
                cur_kind = None
            inline = trailing_comment(line)
            if inline is not None:
                blocks.append(("//", [inline]))
            continue
        if cur_kind is not None and kind != cur_kind:
            blocks.append((cur_kind, cur_lines))
            cur_lines = []
        cur_kind = kind
        cur_lines.append(s)
    if cur_lines:
        blocks.append((cur_kind or "//", cur_lines))
    return blocks


def find_card_names(joined: str, index: dict[str, list[tuple[int, str]]]) -> list[str]:
    hits: list[str] = []
    seen: set[str] = set()
    for m in WORD_RE.finditer(joined):
        cands = index.get(m.group(0))
        if not cands:
            continue
        pos = m.start()
        for prefix_len, name in cands:
            if name in seen:
                continue
            start = pos - prefix_len
            if start < 0:
                continue
            if start > 0 and (joined[start - 1].isalnum() or joined[start - 1] == "_"):
                continue
            if joined.startswith(name, start):
                end = start + len(name)
                if end == len(joined) or not (joined[end].isalnum() or joined[end] == "_"):
                    seen.add(name)
                    hits.append(name)
    return hits


def check_text(text: str, index: dict[str, list[tuple[int, str]]] | None = None) -> list[str]:
    prod = strip_test_mod(text)
    blocks = comment_blocks(prod)
    if not blocks:
        return []
    if index is None:
        index = load_multi_word_card_index()
    violations: list[str] = []
    for kind, lines in blocks:
        limit = MAX_MODULE_DOC_LINES if kind == "//!" else MAX_COMMENT_LINES
        if len(lines) > limit:
            preview = lines[0][:70]
            violations.append(
                f"comment block has {len(lines)} lines (max {limit} for {kind}): {preview}"
            )
        joined = " ".join(l[len(kind) :].strip() for l in lines)
        tag = DISC_TAG_RE.search(joined)
        if tag:
            violations.append(
                f"discipline-tag card citation {tag.group(0)} in core comment: {lines[0][:70]}"
            )
        card_hits = find_card_names(joined, index)
        if card_hits:
            violations.append(
                f"card name(s) {', '.join(card_hits[:3])} in core comment: {lines[0][:70]}"
            )
    return violations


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
    if not is_core_rust(path):
        return allow()

    chunks, targets = extract_written_chunks(args)
    if not chunks or target_is_only_in_test_mod(path, targets):
        return allow()

    if not any("//" in c for c in chunks):
        return allow()

    index = load_multi_word_card_index()
    violations: list[str] = []
    for chunk in chunks:
        violations.extend(check_text(chunk, index))

    if not violations:
        return allow()

    reason = (
        f"{path} violates core Rust comment parsimony (AGENTS.md, docs/engine.md §5):\n  "
        + "\n  ".join(violations[:6])
        + "\n\nKeep comments in core engine/host code to <=3 lines (<=4 for //!), "
        "cite RD rulings or vtes-advanced-rules § before rules-qa, and do not list "
        "card names or card-by-card narration outside cards/defs/ and cards/vampires/."
    )
    print(json.dumps({"decision": "deny", "reason": reason}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
