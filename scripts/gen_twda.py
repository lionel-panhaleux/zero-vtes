#!/usr/bin/env python3
"""Generate the TWDA decklist module for the engine: the recent
tournament-winning decks of the KRCG TWDA whose cards are all in the engine
pool (DESIGN §3).

The pool and its indices are read from the generated tables themselves
(`crypt.rs`, `library.rs`: one `id:` line per card, in table order), so this
runs after gen_crypt.py and gen_library.py; adding cards to the pool and
regenerating picks up the decks they complete.

Only the decks dated within `WINDOW_MONTHS` of the archive's newest deck are
read (owner, 2026-11-28; measured from the archive, not today, so `--check`
is deterministic). Versions of one deck are capped (owner, 2026-09-28), so
training does not face some archetypes far more than others: two decks
sharing more than `SAME_CRYPT` of their crypt (copies, over the smaller
crypt; generic vampires such as Anarch Convert ignored) are versions of the
same deck. The precons, the anniversary and the Sabbat V5 decks come first,
each the first version of its own; then TWDA decks by event size (players),
then the newest, each kept if its deck has fewer than `VERSIONS` versions so
far and its library shares at most `SAME_LIBRARY` (copies, over the larger
library) with every version kept. Decks are
written in TWDA order (as the archive lists them). Output:
`crates/engine/src/twda.rs`.

Usage: python3 scripts/gen_twda.py [path/to/twda.json] > crates/engine/src/twda.rs
       python3 scripts/gen_twda.py [path/to/twda.json] --check crates/engine/src/twda.rs
Downloads https://static.krcg.org/data/twda.json if no path is given (KRCG's
v5 schema, read through scripts/krcg.py `load_twda`).
"""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import krcg  # noqa: E402

SAME_CRYPT = 0.25
VERSIONS = 3
SAME_LIBRARY = 0.3
WINDOW_MONTHS = 18
# Generic vampires any deck may run: not counted in crypt similarity.
GENERIC_CRYPT = {200076}  # Anarch Convert

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
SRC = os.path.join(ROOT, "crates", "engine", "src")


def table_ids(path, table):
    """KRCG ids of a generated table, in index order."""
    text = open(path).read()
    start = text.index(f"pub static {table}:")
    end = text.index("\n];", start)
    return [int(i) for i in re.findall(r"^        id: (\d+),", text[start:end], re.M)]


def rust_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def entries(cards, index):
    """(index, copies) sorted by index, or None if a card is not in the pool."""
    out = {}
    for c in cards:
        if c["id"] not in index:
            return None
        out[index[c["id"]]] = out.get(index[c["id"]], 0) + c["count"]
    return sorted(out.items())


def shared(x, y):
    y = dict(y)
    return sum(min(n, y.get(i, 0)) for i, n in x)


def size(x):
    return sum(n for _, n in x)


def precons():
    """The precons', anniversary and Sabbat V5 decks' (crypt, library) from
    the generated tables."""
    def table(path, name):
        text = open(path).read()
        start = text.index(f"pub static {name}:")
        body = text[start:text.index("\n];", start)]
        return [[(int(i), int(n)) for i, n in re.findall(r"\((\d+), (\d+)\)", line)]
                for line in body.splitlines() if line.startswith("    (")]
    return [deck for crypt, library in [("PRECONS", "PRECON_LIBRARIES"),
                                        ("ANNIVERSARY_PRECONS", "ANNIVERSARY_LIBRARIES"),
                                        ("SABBAT_PRECONS", "SABBAT_LIBRARIES")]
            for deck in zip(table(os.path.join(SRC, "crypt.rs"), crypt),
                            table(os.path.join(SRC, "library.rs"), library))]


def window_start(twda):
    """The earliest date read: `WINDOW_MONTHS` before the newest deck's
    (`YYYY-MM-DD`, the day clamped to 28 so every month has it)."""
    y, m, d = map(int, max(d["date"] for d in twda).split("-"))
    m -= WINDOW_MONTHS
    y, m = y + (m - 1) // 12, (m - 1) % 12 + 1
    return f"{y:04}-{m:02}-{min(d, 28):02}"


def _same_deck_fn():
    crypt_ids = table_ids(os.path.join(SRC, "crypt.rs"), "CRYPT")
    generic = {k for k, i in enumerate(crypt_ids) if i in GENERIC_CRYPT}

    def same_deck(a, b):
        a = [(i, n) for i, n in a if i not in generic]
        b = [(i, n) for i, n in b if i not in generic]
        return shared(a, b) > SAME_CRYPT * max(1, min(size(a), size(b)))

    return crypt_ids, same_deck


def select(twda):
    """The window's TWDA decks whose every card is in the pool, at
    tournament sizes, as (name, TWDA id, crypt, library, players, date,
    title, event); and the ids kept under the versions cap."""
    crypt_ids, same_deck = _same_deck_fn()
    crypt = {i: k for k, i in enumerate(crypt_ids)}

    library = {i: k for k, i in enumerate(table_ids(os.path.join(SRC, "library.rs"), "LIBRARY"))}
    start = window_start(twda)
    decks = []
    for d in twda:
        if d["date"] < start:
            continue
        c = entries(d["crypt"], crypt)
        li = entries(d["library"], library)
        if c is None or li is None:
            continue
        # Tournament-legal sizes only (tournament rules: crypt 12+, library 60–90).
        if sum(n for _, n in c) < 12 or not 60 <= sum(n for _, n in li) <= 90:
            continue
        title = d.get("name") or "Unnamed"
        name = f"{title} ({d['event']}, {d['date']})"
        decks.append((name, d["id"], c, li, d.get("players_count") or 0, d["date"], title, d["event"]))
    kept = precons()  # (crypt, library)
    keep = set()
    for deck in sorted(decks, key=lambda x: (x[4], x[5]), reverse=True):
        versions = [k for k in kept if same_deck(deck[2], k[0])]
        if len(versions) >= VERSIONS:
            continue
        if any(shared(deck[3], k[1]) > SAME_LIBRARY * max(size(deck[3]), size(k[1])) for k in versions):
            continue
        kept.append((deck[2], deck[3]))
        keep.add(deck[1])
    return decks, keep


def generate(twda):
    decks, keep = select(twda)
    _, same_deck = _same_deck_fn()
    all_crypts = [d[2] for d in decks]
    kept = [deck for deck in decks if deck[1] in keep]
    out = [
        "//! Recent TWDA decklists fully in the engine pool — GENERATED by",
        "//! scripts/gen_twda.py from KRCG twda.json and the generated crypt/library",
        "//! tables. Do not edit by hand; regenerate and check with `--check`.",
        "",
        "/// A tournament-winning deck: its catalog `name` (`title (event, date)`),",
        "/// the archive's own fields, its 18-month archetype win count, and its",
        "/// cards as (CRYPT / LIBRARY index, copies).",
        "#[derive(Debug)]",
        "pub struct Decklist {",
        "    pub name: &'static str,",
        "    /// The deck's own name (`Unnamed` when the archive gives none).",
        "    pub title: &'static str,",
        "    pub event: &'static str,",
        "    /// `YYYY-MM-DD`.",
        "    pub date: &'static str,",
        "    /// The TWDA id.",
        "    pub id: &'static str,",
        "    /// 18-month TWDA wins sharing this deck's crypt archetype.",
        "    pub wins: u16,",
        "    pub crypt: &'static [(u16, u8)],",
        "    pub library: &'static [(u16, u8)],",
        "}",
        "",
        "/// The decks, in TWDA order.",
        "#[rustfmt::skip]",
        f"pub static TWDA: [Decklist; {len(kept)}] = [",
    ]
    for name, tid, c, li, _, date, title, event in kept:
        wins = sum(1 for oc in all_crypts if same_deck(c, oc))
        body_c = ", ".join(f"({i}, {n})" for i, n in c)
        body_l = ", ".join(f"({i}, {n})" for i, n in li)
        out.append(
            f"    Decklist {{ name: {rust_str(name)}, title: {rust_str(title)}, "
            f"event: {rust_str(event)}, date: {rust_str(date)}, id: {rust_str(tid)}, "
            f"wins: {wins}, crypt: &[{body_c}], library: &[{body_l}] }},"
        )
    out.append("];")
    return "\n".join(out) + "\n"


def main():
    args = sys.argv[1:]
    check = None
    if "--check" in args:
        i = args.index("--check")
        check = args[i + 1]
        del args[i:i + 2]
    twda = krcg.load_twda(args[0] if args else None)
    text = generate(twda)
    if check:
        if open(check).read() != text:
            print(f"{check} differs from generated output", file=sys.stderr)
            sys.exit(1)
        print(f"# {check} is up to date", file=sys.stderr)
        return
    sys.stdout.write(text)


if __name__ == "__main__":
    main()
