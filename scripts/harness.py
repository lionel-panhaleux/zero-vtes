#!/usr/bin/env python3
"""Harness checks and board metrics read from git.

A board line is a list item opening with a bold ask (`- **ask**: …`) in
`BOARD.md` (with historical fallback across the single-board migration). A
cycle is one line deleted. The last upkeep is the latest commit carrying an
`Upkeep:` trailer.

    python3 scripts/harness.py size      active lines in BOARD.md
    python3 scripts/harness.py age       each line's cycles since touched
    python3 scripts/harness.py due       whether an upkeep pass is due
    python3 scripts/harness.py orphans   docs pages docs/index.md does not reach
    python3 scripts/harness.py fmt-check parallel rustfmt --check across crates/
    python3 scripts/harness.py rust-test build and run Rust test binaries in parallel
    python3 scripts/harness.py friction  Friction: trailers since last upkeep
    python3 scripts/harness.py stale <base>|<a>..<b>
        names a change removes (code identifiers, headings, paths) that pages
        or code comments still cite, added lines past width, reflow stubs, and
        what to re-read (changed fns/variants and modified rules-qa items)
"""

import datetime
import difflib
import io
import re
import subprocess
import sys
import tokenize
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BOARD = "BOARD.md"
LEGACY_BOARDS = "docs/boards"
KEY = re.compile(r"^- \*\*(.+?)\*\*")
CYCLES_DUE = 20
DAYS_DUE = 30


def git(*args):
    return subprocess.run(
        ["git", *args], cwd=ROOT, check=True, capture_output=True, text=True
    ).stdout


def keys(text):
    return {m.group(1) for line in text.splitlines() if (m := KEY.match(line))}


def board_keys(rev):
    """Every board line's key at `rev` (reads BOARD.md and legacy docs/boards)."""
    if not rev:
        return set()
    out = set()
    if git("ls-tree", "--name-only", rev, "--", BOARD).strip():
        out |= keys(git("show", f"{rev}:{BOARD}"))
    listing = git("ls-tree", "--name-only", rev, "--", f"{LEGACY_BOARDS}/")
    for path in listing.split():
        if path.endswith(".md"):
            out |= keys(git("show", f"{rev}:{path}"))
    return out


def deleted(before, after):
    """Keys gone from `before`, less those reworded into a new key."""
    added = list(after - before)
    gone = 0
    for key in before - after:
        close = difflib.get_close_matches(key, added, n=1, cutoff=0.6)
        if close:
            added.remove(close[0])
        else:
            gone += 1
    return gone


def board_commits():
    """(sha, date, cycles, upkeep) of each commit touching the board or
    marking an upkeep pass, oldest first."""
    kept = set(git("log", "--format=%H", "--", BOARD, LEGACY_BOARDS).split())
    kept |= set(git("log", "--format=%H", "-E", "--grep=^Upkeep:").split())
    log = git("log", "--reverse", "--format=%H %cs").split("\n")
    out = []
    for entry in filter(None, log):
        sha, date = entry.split()
        if sha not in kept:
            continue
        parents = git("rev-list", "--parents", "-n1", sha).split()[1:]
        before = board_keys(parents[0]) if parents else set()
        cycles = deleted(before, board_keys(sha))
        body = git("show", "-s", "--format=%B", sha)
        upkeep = any(line.startswith("Upkeep:") for line in body.splitlines())
        out.append((sha, date, cycles, upkeep))
    return out


def last_upkeep(commits):
    """Index of the last upkeep commit; first non-empty board commit if none."""
    for i in range(len(commits) - 1, -1, -1):
        if commits[i][3]:
            return i
    for i, (sha, *_rest) in enumerate(commits):
        if board_keys(sha):
            return i
    return len(commits) - 1


def size():
    path = ROOT / BOARD
    n = len(keys(path.read_text())) if path.is_file() else 0
    print(f"board      {n}")


def age():
    path = ROOT / BOARD
    if not path.is_file() or not keys(path.read_text()):
        print("board empty")
        return
    commits = board_commits()
    index = {sha: i for i, (sha, *_rest) in enumerate(commits)}
    after = [0] * (len(commits) + 1)
    for i in range(len(commits) - 1, -1, -1):
        after[i] = after[i + 1] + commits[i][2]
    rows = []
    blame = git("blame", "--line-porcelain", "HEAD", "--", BOARD)
    sha = None
    for line in blame.splitlines():
        if re.match(r"^[0-9a-f]{40} ", line):
            sha = line.split()[0]
        elif line.startswith("\t") and (m := KEY.match(line[1:])):
            i = index.get(sha)
            untouched = after[i + 1] if i is not None else 0
            rows.append((untouched, m.group(1)))
    for untouched, key in sorted(rows, key=lambda r: (-r[0], r[1])):
        flag = "  on trial" if untouched >= CYCLES_DUE else ""
        print(f"{untouched:>3}  {key}{flag}")


def due():
    commits = board_commits()
    if not commits:
        print("no board history")
        return
    i = last_upkeep(commits)
    cycles = sum(c[2] for c in commits[i + 1 :])
    since = datetime.date.fromisoformat(commits[i][1])
    days = (datetime.date.today() - since).days
    reasons = []
    if cycles >= CYCLES_DUE:
        reasons.append(f"{cycles} cycles")
    if days >= DAYS_DUE:
        reasons.append(f"{days} days")
    word = "due" if reasons else "not due"
    print(
        f"upkeep {word}: {cycles} cycles and {days} days since"
        f" {commits[i][0][:7]} ({since})"
        + (f" — {', '.join(reasons)}" if reasons else "")
    )


def orphans():
    index = (ROOT / "docs/index.md").read_text()
    links = re.findall(r"\]\(([^)#:]+\.md)\)", index)
    linked = {(ROOT / "docs" / link).resolve() for link in links}
    pages = [p for p in git("ls-files", "docs").split() if p.endswith(".md")]
    missing = [
        p
        for p in pages
        if p != "docs/index.md" and (ROOT / p).resolve() not in linked
    ]
    dangling = [link for link in links if not (ROOT / "docs" / link).exists()]
    for p in missing:
        print(f"not in docs/index.md: {p}")
    for link in dangling:
        print(f"docs/index.md links a missing page: {link}")
    if not missing and not dangling:
        print("every docs page reachable from docs/index.md")
    return 1 if missing or dangling else 0


# History: it names what was, by design.
HISTORY = {"CHANGELOG.md"}
# One line an item, never wrapped.
ONE_LINE = ("docs/rules-qa.md", "BOARD.md")
WIDTH = 80
SLASHES = (".rs", ".ts", ".js", ".mjs", ".svelte", ".css")
HASHES = (".py", ".sh", ".toml")
WORD = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
TICKS = re.compile(r"`([^`]*)`")
PATHED = re.compile(r"::([A-Za-z_]\w*)|([A-Za-z_]\w*)::")
STRING = re.compile(r'"(?:[^"\\]|\\.)*"')
HEADING = re.compile(r"^#{1,6}\s+(.+?)\s*#*\s*$")


def is_page(path):
    """Every tracked markdown file is a page: docs, AGENTS.md, skills."""
    return path.endswith(".md")


def is_code(path):
    return path.endswith(SLASHES + HASHES)


class Tree:
    """The files at a revision, or in the working tree (`rev` None)."""

    def __init__(self, rev):
        self.rev = rev
        if rev:
            self.paths = git("ls-tree", "-r", "--name-only", rev).split("\n")
        else:
            self.paths = git(
                "ls-files", "--cached", "--others", "--exclude-standard"
            ).split("\n")
        self.paths = [p for p in self.paths if p and (is_page(p) or is_code(p))]
        self.text = {}

    def read(self, path):
        if path not in self.text:
            if self.rev:
                self.text[path] = git("show", f"{self.rev}:{path}")
            else:
                f = ROOT / path
                self.text[path] = f.read_text(errors="replace") if f.is_file() else ""
        return self.text[path]

    def read_all(self, paths):
        """Read `paths` at a revision in one `git cat-file` call."""
        todo = [p for p in paths if p not in self.text]
        if not self.rev or not todo:
            return
        out = subprocess.run(
            ["git", "cat-file", "--batch"],
            cwd=ROOT,
            check=True,
            capture_output=True,
            input="".join(f"{self.rev}:{p}\n" for p in todo).encode(),
        ).stdout
        at = 0
        for p in todo:
            end = out.index(b"\n", at)
            header = out[at:end].split()
            if header[-1] == b"missing":
                self.text[p] = ""
                at = end + 1
                continue
            size = int(header[2])
            self.text[p] = out[end + 1 : end + 1 + size].decode(errors="replace")
            at = end + 1 + size + 1


def split_comments(path, text):
    """(code, comment) of each line of a code file."""
    lines = text.split("\n")
    if path.endswith(SLASHES):
        out = []
        in_block = False
        for line in lines:
            code, comment = "", ""
            rest = line
            while rest:
                if in_block:
                    end_idx = rest.find("*/")
                    if end_idx < 0:
                        comment += rest
                        rest = ""
                    else:
                        comment += rest[: end_idx + 2]
                        rest = rest[end_idx + 2 :]
                        in_block = False
                else:
                    s_idx = rest.find("//")
                    b_idx = rest.find("/*")
                    if b_idx >= 0 and (s_idx < 0 or b_idx < s_idx):
                        code += rest[:b_idx]
                        rest = rest[b_idx:]
                        end_idx = rest.find("*/", 2)
                        if end_idx < 0:
                            comment += rest
                            rest = ""
                            in_block = True
                        else:
                            comment += rest[: end_idx + 2]
                            rest = rest[end_idx + 2 :]
                    elif s_idx >= 0:
                        code += rest[:s_idx]
                        comment += rest[s_idx + 2 :]
                        rest = ""
                    else:
                        code += rest
                        rest = ""
            out.append((code, comment))
        return out
    if not path.endswith(".py"):
        return [(c, m) for c, _s, m in (line.partition("#") for line in lines)]
    out = [[line, ""] for line in lines]
    try:
        toks = list(tokenize.generate_tokens(io.StringIO(text).readline))
    except (tokenize.TokenError, SyntaxError, IndentationError):
        return [(c, m) for c, _s, m in (line.partition("#") for line in lines)]
    prev = None
    for tok in toks:
        if tok.type == tokenize.COMMENT:
            row = tok.start[0] - 1
            out[row][1] += tok.string
            out[row][0] = out[row][0].replace(tok.string, "")
        elif tok.type == tokenize.STRING and prev in (
            None,
            tokenize.INDENT,
            tokenize.DEDENT,
            tokenize.NEWLINE,
            tokenize.NL,
        ):
            for row in range(tok.start[0] - 1, tok.end[0]):
                out[row][1] += out[row][0]
                out[row][0] = ""
        if tok.type not in (tokenize.COMMENT, tokenize.NL):
            prev = tok.type
    return [tuple(pair) for pair in out]


def endpoints(spec):
    """(start revision, end revision or None for the working tree)."""
    a, dots, b = spec.partition("..")
    if dots:
        b = b or "HEAD"
        return git("merge-base", a, b).strip(), b
    return git("merge-base", a, "HEAD").strip(), None


def diff_lines(start, end):
    """(removed, added): (path, old line number, line) removed, (path, line
    number, line) added."""
    args = ["diff", "-U0", "--no-color", "--no-ext-diff", "-M", start]
    args += [end] if end else []
    removed, added = [], []
    old = new = None
    row = orow = 0
    for line in git(*args).split("\n"):
        if line.startswith("--- "):
            old = line[6:] if line.startswith("--- a/") else None
        elif line.startswith("+++ "):
            new = line[6:] if line.startswith("+++ b/") else None
        elif line.startswith("@@"):
            row = int(re.search(r"\+(\d+)", line).group(1))
            orow = int(re.search(r"-(\d+)", line).group(1))
        elif line.startswith("-") and old:
            removed.append((old, orow, line[1:]))
            orow += 1
        elif line.startswith("+") and new:
            added.append((new, row, line[1:]))
            row += 1
    if not end:
        for path in git("ls-files", "--others", "--exclude-standard").split("\n"):
            if path and is_page(path):
                text = (ROOT / path).read_text(errors="replace")
                added += [(path, i, t) for i, t in enumerate(text.split("\n"), 1)]
    return removed, added


def shaped(name):
    """A name that reads as code even outside backticks and paths."""
    return "_" in name or any(c.isupper() for c in name[1:])


def slug(text):
    return re.sub(r"[^\w\- ]", "", text.lower()).replace(" ", "-")


def heading_texts(text):
    out = set()
    for line in text.split("\n"):
        if m := HEADING.match(line):
            out.add(m.group(1))
            out.add(re.sub(r"^§?[\d.]+\s+", "", m.group(1)))
    return out


def removed_names(start, end, tree, removed):
    """{name: why} of what the change removes."""
    names = {}
    corpus = set()
    code_files = [p for p in tree.paths if is_code(p)]
    tree.read_all(code_files)
    for path in code_files:
        for code, _comment in split_comments(path, tree.read(path)):
            corpus.update(WORD.findall(code))
    old = Tree(start)
    old.read_all({p for p, _row, _line in removed if is_code(p)})
    olds = {}
    for path, row, _line in removed:
        if is_code(path):
            if path not in olds:
                olds[path] = split_comments(path, old.read(path))
            code = STRING.sub("", olds[path][row - 1][0])
            for name in WORD.findall(code):
                if len(name) >= 4 and name not in corpus:
                    names[("word", name)] = "gone from the code"
    renames = {}
    status = ["diff", "--name-status", "-M", start] + ([end] if end else [])
    gone_paths = []
    for entry in git(*status).split("\n"):
        parts = entry.split("\t")
        if parts[0].startswith("R"):
            renames[parts[1]] = parts[2]
            gone_paths.append(parts[1])
        elif parts[0] == "D":
            gone_paths.append(parts[1])
    for path, _row, line in removed:
        if path.endswith(".md") and (m := HEADING.match(line)):
            now = heading_texts(tree.read(renames.get(path, path)))
            bare = re.sub(r"^§?[\d.]+\s+", "", m.group(1))
            if m.group(1) not in now and bare not in now:
                for text in {m.group(1), bare}:
                    names[("heading", text)] = f"a heading gone from {path}"
    after = set(
        git("ls-tree", "-r", "--name-only", end).split("\n")
        if end
        else git("ls-files", "--cached", "--others", "--exclude-standard").split(
            "\n"
        )
    )
    after_dirs = {str(d) for p in after for d in Path(p).parents}
    for path in gone_paths:
        names[("path", path)] = "a path gone"
        if not any(p.endswith("/" + path.split("/", 2)[-1]) for p in after):
            names[("path", path.split("/", 2)[-1])] = f"a path gone ({path})"
        for d in Path(path).parents:
            d = str(d)
            if d != "." and d not in after_dirs and "/" in d:
                names[("path", d + "/")] = "a directory gone"
    return names


def citations(names, tree):
    """(name, why, path, line number) of each citation left."""
    words = {n: why for (kind, n), why in names.items() if kind == "word"}
    quoted = {n: why for (kind, n), why in names.items() if kind == "heading"}
    paths = {n: why for (kind, n), why in names.items() if kind == "path"}
    anchors = {"#" + slug(n): (n, why) for n, why in quoted.items()}
    found = []
    pages = [p for p in tree.paths if is_page(p) and p not in HISTORY]
    code = [p for p in tree.paths if is_code(p)]
    tree.read_all(pages + code)
    for path in pages + code:
        text = tree.read(path)
        if path in pages:
            lines = text.split("\n")
        else:
            lines = [comment for _code, comment in split_comments(path, text)]
        for i, line in enumerate(lines, 1):
            if not line:
                continue
            ticked = " ".join(TICKS.findall(line))
            here = set(WORD.findall(line))
            ticked_words = set(WORD.findall(ticked))
            ticked_words.update(w for pair in PATHED.findall(line) for w in pair)
            for n in here & words.keys():
                if shaped(n) or n in ticked_words:
                    found.append((f"`{n}`", words[n], path, i))
            for n, why in quoted.items():
                if f'"{n}"' in line:
                    found.append((f'"{n}"', why, path, i))
            for a, (n, why) in anchors.items():
                if a + ")" in line:
                    found.append((f'"{n}"', why, path, i))
            for n, why in paths.items():
                if re.search(r"(?<![\w/.-])" + re.escape(n) + r"(?![\w/-])", line):
                    found.append((n, why, path, i))
    return found


def too_wide(added, tree):
    """(path, line number, columns) of each added line of a wrapped page past
    the width; frontmatter, code blocks, tables, headings and URLs aside."""
    out = []
    for path in sorted({p for p, _i, _t in added}):
        if not is_page(path) or path.startswith(ONE_LINE):
            continue
        rows = {i for p, i, _t in added if p == path}
        fence = False
        front = False
        for i, line in enumerate(tree.read(path).split("\n"), 1):
            if i == 1 and line == "---":
                front = True
                continue
            if front:
                front = line != "---"
                continue
            if line.lstrip().startswith(("```", "~~~")):
                fence = not fence
                continue
            if (
                i in rows
                and not fence
                and len(line) > WIDTH
                and not line.lstrip().startswith(("|", "#"))
                and "://" not in line
            ):
                out.append((path, i, len(line)))
    return out


LINE_COMMENT = re.compile(r"^\s*(///|//!|//)(?: |$)")
HASH_COMMENT = re.compile(r"^\s*(#)(?: |$)")
LIST_START = re.compile(r"^\s*(?:[-*+]|\d+[.)])\s")


def comment_prefix(path, line):
    pattern = LINE_COMMENT if path.endswith(SLASHES) else HASH_COMMENT
    m = pattern.match(line) if is_code(path) else None
    return m.group(1) if m else None


def paragraphs(path, lines):
    runs, run, fence, front = [], [], False, False
    marker = None
    for i, line in enumerate(lines, 1):
        if is_page(path):
            if i == 1 and line == "---":
                front = True
                continue
            if front:
                front = line != "---"
                continue
            quote = re.match(r"^\s*(>+) ?", line)
            mark = quote.group(1) if quote else None
            text = line[quote.end() :] if quote else line
        else:
            mark = comment_prefix(path, line)
            text = line.split(mark, 1)[1] if mark else ""
        if text.lstrip().startswith(("```", "~~~")):
            fence = not fence
        breaks = (
            fence
            or not text.strip()
            or text.lstrip().startswith(("```", "~~~", "|", "#", "<"))
            or mark != marker
        )
        if breaks or LIST_START.match(text):
            if run:
                runs.append(run)
            run = []
        marker = mark
        if not breaks:
            run.append((i, line, text))
        if line.endswith(("  ", "\\")) and run:
            runs.append(run)
            run = []
    if run:
        runs.append(run)
    return runs


def stubs(added, tree):
    out = []
    for path in sorted({p for p, _i, _t in added}):
        if path in HISTORY or path.startswith(ONE_LINE) or not (
            is_page(path) or is_code(path)
        ):
            continue
        rows = {i for p, i, _t in added if p == path}
        for run in paragraphs(path, tree.read(path).split("\n")):
            if len(run) < 3:
                continue
            widths = sorted((len(t) for _i, t, _x in run), reverse=True)
            for (i, line, _x), (j, _after, text) in zip(run, run[1:]):
                if i not in rows and j not in rows:
                    continue
                if line.count("`") % 2:
                    continue
                rest = text.lstrip()
                word = rest.split()[0]
                if word.count("`") % 2:
                    close = rest.find("`", word.find("`") + 1)
                    word = rest if close < 0 else rest[: close + 1]
                if "://" in line + word or line.rstrip().endswith(tuple(".:;?!")):
                    continue
                if len(line) < widths[1] * 3 / 4 and len(line) + 1 + len(
                    word
                ) <= min(widths[0], WIDTH):
                    out.append((path, i))
    return out


def wide_comments(added):
    return [
        (p, i, len(t))
        for p, i, t in added
        if len(t) > WIDTH and comment_prefix(p, t) and "://" not in t
    ]


RUST_FN = re.compile(
    r"^(\s*)(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+(\w+)"
)
PY_DEF = re.compile(r"^(\s*)(?:async\s+)?def\s+(\w+)")
RUST_ENUM = re.compile(r"^(\s*)(?:pub(?:\([^)]*\))?\s+)?enum\s+\w+")
VARIANT = re.compile(r"^(\s+)([A-Z][A-Za-z0-9]+)\b\s*(?:[,({=]|$)")


def functions(path, text):
    lines = text.split("\n")
    pattern = RUST_FN if path.endswith(".rs") else PY_DEF
    out = []
    for n, line in enumerate(lines, 1):
        m = pattern.match(line)
        if not m:
            continue
        indent = len(m.group(1))
        end = n
        one = path.endswith(".rs") and line.rstrip().endswith(("}", ";"))
        for k in range(n + 1, 0 if one else len(lines) + 1):
            row = lines[k - 1]
            if not row.strip():
                continue
            if len(row) - len(row.lstrip()) <= indent and (
                path.endswith(".py") or row.strip().startswith("}")
            ):
                end = k if path.endswith(".rs") else k - 1
                break
            end = k
        doc = set()
        if path.endswith(".rs"):
            k = n - 1
            while k >= 1 and lines[k - 1].strip().startswith(("///", "#[")):
                if lines[k - 1].strip().startswith("///"):
                    doc.add(k)
                k -= 1
        else:
            k = n
            while k <= end and not lines[k - 1].rstrip().endswith(":"):
                k += 1
            first = k + 1
            if first <= end and lines[first - 1].strip().startswith(('"""', "'''")):
                quote = lines[first - 1].strip()[:3]
                last = first
                while last <= end and not (
                    lines[last - 1].rstrip().endswith(quote)
                    and (last > first or lines[first - 1].strip().count(quote) > 1)
                ):
                    last += 1
                doc = set(range(first, min(last, end) + 1))
        out.append((m.group(2), doc, set(range(n, end + 1)) - doc))
    return out


def keyed(entries):
    seen, out = {}, {}
    for name, doc, body in entries:
        seen[name] = seen.get(name, -1) + 1
        out[(name, seen[name])] = (doc, body)
    return out


def variants(path, text, rows):
    lines = text.split("\n")
    out = set()
    for r in rows:
        m = VARIANT.match(lines[r - 1]) if r <= len(lines) else None
        if not m:
            continue
        for k in range(r - 1, 0, -1):
            above = lines[k - 1]
            if above.strip() and len(above) - len(above.lstrip()) < len(m.group(1)):
                if RUST_ENUM.match(above):
                    out.add(m.group(2))
                break
    return out


def reread(start, end, tree, removed, added):
    changed = {}
    names = set()
    old = Tree(start)
    for _side, lines, at in (("old", removed, old), ("new", added, tree)):
        by_path = {}
        for path, row, _t in lines:
            if path.endswith((".rs", ".py")):
                by_path.setdefault(path, set()).add(row)
        for path, rows in by_path.items():
            text = at.read(path)
            for key, (doc, body) in keyed(functions(path, text)).items():
                hit = changed.setdefault((path, key), [False, False])
                hit[0] |= bool(rows & body)
                hit[1] |= bool(rows & doc)
            if path.endswith(".rs"):
                names |= variants(path, text, rows)
    defined = {}
    code = [p for p in tree.paths if p.endswith((".rs", ".py"))]
    tree.read_all(code)
    for path in code:
        pattern = RUST_FN if path.endswith(".rs") else PY_DEF
        for line in tree.read(path).split("\n"):
            if m := pattern.match(line):
                defined[m.group(2)] = defined.get(m.group(2), 0) + 1
    out = []
    docs = {}
    for (path, (name, nth)), (body, doc) in sorted(changed.items()):
        if not body:
            continue
        if len(name) >= 4 and defined.get(name, 0) <= 1:
            names.add(name)
        if path not in docs:
            docs[path] = (
                keyed(functions(path, tree.read(path))) if path in tree.paths else {}
            )
        here = docs[path].get((name, nth))
        if here and here[0] and not doc:
            out.append((path, min(here[1]), f"fn {name}: body changed, doc unchanged"))
    touched = {(p, i) for p, i, _t in added}
    pages = [p for p in tree.paths if is_page(p) and p not in HISTORY]
    tree.read_all(pages)
    for path in pages:
        for i, line in enumerate(tree.read(path).split("\n"), 1):
            if (path, i) in touched or "`" not in line:
                continue
            ticked = {
                re.sub(r"\(.*$", "", t).replace("::", ".").split(".")[-1]
                for t in TICKS.findall(line)
                if re.fullmatch(r"[\w:.]+(?:\(.*\))?", t)
            }
            for n in sorted(ticked & names):
                out.append((path, i, f"cites `{n}`, changed"))
    return out


RULES_QA = "docs/rules-qa.md"
DIGEST = "docs/rules-digest.md"
LEDGER = "data/rulings-v5.csv"
ITEM = re.compile(r"^\*\*(\d+\.\d+)\*\*")
CITED = re.compile(r"rules-qa ((?:\d+\.\d+(?:, |/|,? and )?)+)")
NUMBER = re.compile(r"(?<![\d.§])(\d+\.\d+)(?![\d]|\.\d)")


def items_cited(tree, removed, added):
    changed = {
        m.group(1)
        for path, _r, t in removed
        if path == RULES_QA and (m := ITEM.match(t))
    }
    if not changed:
        return []
    touched = {(p, i) for p, i, _t in added}
    paths = [p for p in tree.paths if p not in HISTORY] + [LEDGER]
    tree.read_all(paths)
    out = []
    for path in paths:
        bare = path in (RULES_QA, DIGEST, "DESIGN.md")
        for i, line in enumerate(tree.read(path).split("\n"), 1):
            if (path, i) in touched or ("rules-qa" not in line and not bare):
                continue
            if bare:
                cited = set(NUMBER.findall(ITEM.sub("", line)))
            else:
                cited = {n for g in CITED.findall(line) for n in NUMBER.findall(g)}
            for n in sorted(cited & changed):
                out.append((path, i, f"cites rules-qa {n}, changed"))
    return out


def stale():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    start, end = endpoints(sys.argv[2])
    tree = Tree(end)
    removed, added = diff_lines(start, end)
    found = citations(removed_names(start, end, tree, removed), tree)
    for name, why, path, i in sorted(set(found), key=lambda f: (f[2], f[3])):
        print(f"{path}:{i}: {name} ({why})")
    wide = too_wide(added, tree) + wide_comments(added)
    for path, i, columns in wide:
        print(f"{path}:{i}: {columns} columns, past {WIDTH}")
    short = stubs(added, tree)
    for path, i in short:
        print(f"{path}:{i}: a stub line (the next line's first word fits on it)")
    if not found and not wide and not short:
        print("no removed name cited, no added line past the width, no stub")
    notes = reread(start, end, tree, removed, added)
    notes += items_cited(tree, removed, added)
    if notes:
        print(f"to re-read ({len(notes)}, not failing): still true after the change?")
        for path, i, note in notes:
            print(f"  {path}:{i}: {note}")
    return 1 if found or wide or short else 0


SHIP = ".agents/skills/ship/SKILL.md"
OLDER = {"Advisory": "review", "Grading-missed": "reading"}


def kinds():
    part = (ROOT / SHIP).read_text().split("### Friction kinds", 1)[1]
    return re.findall(r"^- `([a-z-]+)`", part, re.M)


def friction():
    commits = board_commits()
    since = commits[last_upkeep(commits)][0] if commits else None
    log = git("log", "--format=%B", f"{since}..HEAD" if since else "HEAD")
    known = kinds()
    found = {}
    for line in log.splitlines():
        if line.strip() == "Friction: none":
            continue
        if m := re.match(r"^Friction: ([a-z-]+)\s*(?:—|--|:)\s*(.+)", line):
            kind, text = m.groups()
        elif m := re.match(r"^(Advisory|Grading-missed): (.+)", line):
            kind, text = OLDER[m.group(1)], m.group(2)
        else:
            continue
        found.setdefault(kind, []).append(text)
    print(f"friction since {since[:7] if since else 'the start'}:")
    order = known + sorted(set(found) - set(known))
    for kind in order:
        rows = found.get(kind, [])
        mark = "" if kind in known else "  (no such kind)"
        print(f"\n{kind}: {len(rows)}{mark}")
        for text in rows:
            print(f"  {text}")


def fmt_check():
    import concurrent.futures
    import json
    import os

    meta = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--no-deps", "--format-version", "1"],
            cwd=ROOT,
            text=True,
        )
    )
    by_path = {}
    for p in meta["packages"]:
        pkg_edition = p.get("edition", "2021")
        for t in p["targets"]:
            src = t["src_path"]
            if Path(src).is_file():
                by_path.setdefault(src, t.get("edition") or pkg_edition)
    roots = sorted(
        by_path.items(),
        key=lambda item: Path(item[0]).stat().st_size,
        reverse=True,
    )
    if not roots:
        return 0
    workers = min(os.cpu_count() or 4, len(roots))

    def run(item):
        path, edition = item
        return subprocess.run(
            ["rustfmt", "--edition", edition, "--check", path],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )

    rc = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as ex:
        for res in ex.map(run, roots):
            if res.stdout:
                sys.stdout.write(res.stdout)
            if res.stderr:
                sys.stderr.write(res.stderr)
            if res.returncode != 0:
                rc = res.returncode
    return rc


def rust_test():
    import concurrent.futures
    import json
    import os
    import threading

    args = sys.argv[2:]
    env = os.environ.copy()
    if "--full" in args:
        args = [a for a in args if a != "--full"]
        env.pop("ZVTEST_QUICK", None)
    build = subprocess.run(
        [
            "cargo",
            "test",
            "--profile",
            "ci",
            "--workspace",
            "--exclude",
            "zvtes-py",
            "--lib",
            "--bins",
            "--tests",
            "--no-run",
            "--message-format=json-render-diagnostics",
        ],
        cwd=ROOT,
        stdout=subprocess.PIPE,
        text=True,
        env=env,
    )
    if build.returncode != 0:
        return build.returncode
    bins = []
    for line in build.stdout.splitlines():
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if (
            msg.get("reason") == "compiler-artifact"
            and msg.get("executable")
            and msg.get("profile", {}).get("test")
        ):
            cwd = Path(msg["manifest_path"]).parent if msg.get("manifest_path") else ROOT
            bins.append((msg["target"]["name"], msg["executable"], cwd))
    if not bins:
        sys.stderr.write("error: cargo test --no-run produced no test binaries\n")
        return 1
    heavy = {"events", "game", "elision", "obs", "records", "keys", "contract", "bots"}
    bins.sort(key=lambda item: (0 if item[0] in heavy else 1, item[0]))
    slots = os.cpu_count() or 4
    free = slots
    cond = threading.Condition()

    def run(item):
        nonlocal free
        name, exe, cwd = item
        cost = min(4, slots) if name in heavy else 1
        with cond:
            cond.wait_for(lambda: free >= cost)
            free -= cost
        try:
            res = subprocess.run(
                [exe, "-q", *args],
                cwd=cwd,
                capture_output=True,
                text=True,
                env=env,
            )
        finally:
            with cond:
                free += cost
                cond.notify_all()
        return name, res

    rc = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=slots) as ex:
        for name, res in ex.map(run, bins):
            if res.returncode != 0:
                rc = res.returncode
                sys.stderr.write(f"\n=== FAIL {name} ===\n")
                if res.stdout:
                    sys.stderr.write(res.stdout)
                if res.stderr:
                    sys.stderr.write(res.stderr)
    if rc == 0:
        print(f"ok: {len(bins)} Rust test binaries passed")
    return rc


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    commands = {
        "size": size,
        "age": age,
        "due": due,
        "orphans": orphans,
        "fmt-check": fmt_check,
        "rust-test": rust_test,
        "friction": friction,
        "stale": stale,
    }
    if cmd not in commands:
        sys.exit(__doc__)
    sys.exit(commands[cmd]() or 0)
