#!/usr/bin/env python3
"""rules-digest §25, the index of rules-qa items, derived from the digest's
citations: a bare `N.M` naming a rules-qa item cites it in the section it
appears in (`## N.` or `### N.M`). Every kept rules-qa item must be cited
somewhere in the digest, and no tracked file may cite a removed `rules-qa N.M`.

Usage: python3 scripts/digest_index.py            rewrite §25 in place
       python3 scripts/digest_index.py --check    exit 1 if §25 is stale,
                                                  an item is uncited, or any
                                                  dangling rules-qa cite exists
"""

import re
import subprocess
import sys
import textwrap
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIGEST = ROOT / "docs" / "rules-digest.md"
QA = ROOT / "docs" / "rules-qa.md"
HEADING = "\n## 25. Index of rules-qa items\n"
# A bare N.M: not part of a §-reference, a longer number, a word or a path.
CITE = re.compile(r"(?<![\w.§/-])(\d{1,3})\.(\d{1,3})(?![\w]|\.\d)")
HEAD = re.compile(r"^#{2,3} (\d+)(?:\.(\d+))?[. ]")
COUNT = re.compile(r"\d+ items, Batches \d+[–-]\d+")
ENTRY_START = re.compile(r"\n- \*\*\d+\*\* — ")
ML_CITE = re.compile(
    r"rules-qa(?:[ \t]*\r?\n[ \t]*(?:///|//!|//|#|\*)?[ \t]*|[ \t]+)"
    r"((?:(?:batch(?:es)?|round)[ \t]+\d+(?:[–-]\d+)?)|"
    r"(?:(?:\d+\.\d+(?:[–-]\d+\.\d+)?)(?:(?:[ \t]*,[ \t]*(?:\r?\n[ \t]*(?:///|//!|//|#|\*)?[ \t]*)?|[ \t]*/[ \t]*|[ \t]+and[ \t]+)\d+\.\d+(?:[–-]\d+\.\d+)?)*)|"
    r"(?:\d+(?!\.\d)))",
    re.I,
)
REVISING_CITE = re.compile(r"\brevising[ \t]+(\d+\.\d+)\b", re.I)
SKIP_DANGLING = {
    "CHANGELOG.md",
    "BOARD.md",
    "scripts/tests/test_harness.py",
}


def items():
    found = re.findall(r"^\*\*(\d+)\.(\d+)\*\*", QA.read_text(), re.M)
    return sorted({(int(a), int(b)) for a, b in found})


def citations(body, known):
    cites = {}
    section = None
    for line in body.split("\n"):
        m = HEAD.match(line)
        if m:
            section = "§" + m.group(1) + ("." + m.group(2) if m.group(2) else "")
            continue
        if section is None:
            continue
        for a, b in CITE.findall(line):
            k = (int(a), int(b))
            if k in known:
                cites.setdefault(k, set()).add(section)
    return cites


def order(section):
    return tuple(int(x) for x in section[1:].split("."))


def index(all_items, cites):
    out = []
    for batch in sorted({a for a, _ in all_items}):
        parts = [
            f"{a}.{b} " + ",".join(sorted(cites[(a, b)], key=order))
            for a, b in all_items
            if a == batch and (a, b) in cites
        ]
        if not parts:
            continue
        text = f"- **{batch}** — " + "; ".join(parts)
        out.append(
            textwrap.fill(
                text,
                width=76,
                subsequent_indent="  ",
                break_long_words=False,
                break_on_hyphens=False,
            )
        )
    return "\n".join(out) + "\n"


def dangling_citations(known):
    known_str = {f"{a}.{b}" for a, b in known}
    files = subprocess.check_output(
        ["git", "ls-files"], cwd=ROOT, text=True
    ).splitlines()
    found = []
    for rel in files:
        if rel in SKIP_DANGLING or (
            rel.startswith(("data/records/", "data/server-records/"))
            and not rel.endswith(".md")
        ):
            continue
        path = ROOT / rel
        if not path.is_file():
            continue
        text = path.read_text(errors="ignore")
        low = text.lower()
        if "rules-qa" in low:
            for m in ML_CITE.finditer(text):
                grp = m.group(1)
                if re.match(r"(?:batch|round|\d+$)", grp, re.I):
                    line_no = text[: m.start()].count("\n") + 1
                    found.append((rel, line_no, grp))
                    continue
                for n in re.findall(r"\d+\.\d+", grp):
                    if n not in known_str:
                        line_no = text[: m.start()].count("\n") + 1
                        found.append((rel, line_no, n))
        if "revising " in low:
            for m in REVISING_CITE.finditer(text):
                n = m.group(1)
                if n not in known_str:
                    line_no = text[: m.start()].count("\n") + 1
                    found.append((rel, line_no, f"revising {n}"))
    return found


def main():
    check = "--check" in sys.argv[1:]
    text = DIGEST.read_text()
    body, tail = text.split(HEADING)
    all_items = items()
    known = set(all_items)
    cites = citations(body, known)
    m = ENTRY_START.search(tail)
    if m:
        intro = tail[: m.start()]
        entries = tail[m.start() :]
        _, heading, after = entries.partition("\n## ")
    else:
        intro, heading, after = tail.rstrip("\n"), "", ""
    count = (
        f"{len(all_items)} items, Batches {all_items[0][0]}–{all_items[-1][0]}"
        if all_items
        else "0 items"
    )
    new = (
        body
        + HEADING
        + COUNT.sub(count, intro)
        + "\n\n"
        + index(all_items, cites)
    )
    new = re.sub(r"\n{3,}(- \*\*\d+\*\* — )", r"\n\n\1", new)
    if heading:
        new += "\n" + heading.lstrip("\n") + after
    uncited = [f"{a}.{b}" for a, b in all_items if (a, b) not in cites]
    dangling = dangling_citations(known)
    if not check:
        DIGEST.write_text(new)
    elif new != text:
        print("# rules-digest §25 is stale: run python3 scripts/digest_index.py")
    if uncited:
        print(f"# {len(uncited)} rules-qa items cited nowhere in the digest:")
        print(textwrap.fill(" ".join(uncited), width=76))
    if dangling:
        print(f"# {len(dangling)} dangling rules-qa citations:")
        for rel, line_no, n in dangling[:30]:
            print(f"  {rel}:{line_no}: rules-qa {n}")
    if check and (new != text or uncited or dangling):
        sys.exit(1)
    print(f"# {len(all_items)} items, {len(all_items) - len(uncited)} indexed")


if __name__ == "__main__":
    main()
