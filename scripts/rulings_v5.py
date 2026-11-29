#!/usr/bin/env python3
"""Extract the rulings backlog for the V5 pool from vtes-rulings.

Every ruling in ../vtes-advanced-rules/vtes-rulings/rulings/rulings.yaml that
is keyed to a V5 card, or that mentions one in braces ({id|name}), becomes a
row: the P1 "rulings as tests" backlog (DESIGN §7). Rulings are prose with
provenance, so each row is hand-translated into a scenario test; `status`
tracks that (empty = not yet):

  test:<fn>        backed by `#[test] fn <fn>` under crates/engine/tests/,
                   whose doc comment cites the row's references
  n/a:<reason>     not engine-observable, or the V5 card is incidental

No `blocked:` status: a gap a ruling names is built with its card (six
rulings sat unapplied behind `blocked:untested` rows until Batch 94).

Regeneration keeps the statuses of unchanged rows (keyed on the full row
text); a reworded ruling loses its status and is printed as stale, since it
needs re-verification.

Usage: python3 scripts/rulings_v5.py [path/to/vtes.json] > data/rulings-v5.csv
       python3 scripts/rulings_v5.py --check data/rulings-v5.csv

`--check` (offline) verifies the ledger against the engine: every row on an
implemented card (crates/engine/src/cards/defs/ `DEFS`) has a status, and
no `blocked:` one; an `n/a:` row saying its mentioning card is "not in" the
pool fails once that card is implemented; every `test:` name is exactly one
test function whose doc comment cites the references; every test in
tests/rulings.rs backs at least one row; every line ends CRLF.
"""
import csv
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import krcg  # noqa: E402
from window_matrix import in_pool  # noqa: E402

RULINGS_DIR = os.path.join(os.path.dirname(__file__), "..", "..", "vtes-advanced-rules",
                           "vtes-rulings", "rulings")
RULINGS = os.path.join(RULINGS_DIR, "rulings.yaml")
GROUPS = os.path.join(RULINGS_DIR, "groups.yaml")


# A card or group key line; keys holding a colon or an apostrophe are quoted.
KEY_RE = r"^(['\"]?)(G?\d+)\|(.+?)\1:$"
REF_RE = r"\[(?:TOM|SFC|JON|LSJ|PIB|ANK|RTR|RBK) [0-9-]+\]"


def parse_groups(path):
    """{group_key: [(card_id, card_name)]} from the hand-formatted YAML."""
    groups, cur = {}, None
    for line in open(path, encoding="utf-8"):
        m = re.match(KEY_RE, line)
        if m:
            cur = m.group(2)
            groups[cur] = []
            continue
        m = re.match(r"^\s+(['\"]?)(\d+)\|(.+?)\1:", line)
        if m and cur:
            groups[cur].append((int(m.group(2)), m.group(3)))
    return groups


def parse(path):
    """Yield ((key_id, key_name), ruling_text) from the hand-formatted YAML.

    A group ruling may be a mapping, `overrides:` (card key: its own text)
    then `text:` (the others'); it is yielded raw, for `split_overrides`.
    """
    key = None
    buf = None
    for line in open(path, encoding="utf-8"):
        line = line.rstrip("\n")
        if line.startswith("#") or not line.strip():
            continue
        m = re.match(KEY_RE, line)
        if m:
            if buf is not None:
                yield key, buf
            key, buf = (m.group(2), m.group(3)), None
            continue
        if re.match(r"^\s*- ", line):
            if buf is not None:
                yield key, buf
            buf = line.strip()[2:]
        elif buf is not None:
            # A double-quoted scalar's escaped line break joins with no
            # space, and "\ " is an escaped space (YAML 1.2 §7.3.1).
            nxt = line.strip()
            if buf.endswith("\\"):
                buf = buf[:-1] + (" " + nxt[2:] if nxt.startswith("\\ ") else nxt)
            elif buf.startswith("overrides:"):
                buf += "\n" + line
            else:
                buf += " " + nxt
    if buf is not None:
        yield key, buf


def unquote(text):
    """A single-quoted scalar's text (doubled quotes undone), else as is."""
    if len(text) > 1 and text[0] == text[-1] == "'":
        return text[1:-1].replace("''", "'")
    return text


def split_overrides(raw):
    """(text, {card_id: text}) of a ruling: per-card texts take the default
    text's references (the overrides print none)."""
    if not raw.startswith("overrides:"):
        return raw, {}
    entries, cur = [], None
    for line in raw.split("\n")[1:]:
        m = re.match(r"^ {6}(['\"]?)(\d+)\|(.+?)\1: (.*)$", line)
        t = re.match(r"^ {4}text: (.*)$", line)
        if m:
            cur = [int(m.group(2)), m.group(4)]
            entries.append(cur)
        elif t:
            cur = [None, t.group(1)]
            entries.append(cur)
        else:
            cur[1] += " " + line.strip()
    text = next(unquote(v) for k, v in entries if k is None)
    refs = " ".join(re.findall(REF_RE, text))
    return text, {k: f"{unquote(v)} {refs}" for k, v in entries if k is not None}


ENGINE = os.path.join(os.path.dirname(__file__), "..", "crates", "engine")
CSV_PATH = os.path.join(os.path.dirname(__file__), "..", "data", "rulings-v5.csv")
KEY = ("card_id", "via", "references", "ruling")


def read_rs_dir(path):
    """Concatenate every `.rs` file in a sharded source directory."""
    return "\n".join(
        open(os.path.join(path, fn), encoding="utf-8").read()
        for fn in sorted(os.listdir(path))
        if fn.endswith(".rs")
    )


def implemented():
    """Printed names of the cards in `DEFS`, from the defs source."""
    src = read_rs_dir(os.path.join(ENGINE, "src", "cards", "defs"))
    # A name may hold escaped quotes ("Felix \"Fix\" Hessian").
    names = {k: v.replace('\\"', '"') for k, v in re.findall(
        r'pub static ([A-Z_0-9]+): CardDef = CardDef \{\s*name: "((?:[^"\\]|\\.)*)"', src)}
    for m in re.finditer(r"(?:political|hunting_ground|stealth_location|vote_location|discipline_master|influence_location|any_stealth_location|fee_stake|crusade)!\(\s*([A-Z_0-9]+)\s*,\s*\"([^\"]+)\"", src):
        names[m.group(1)] = m.group(2)
    m = re.search(r"DEFS: \[&CardDef; (\d+)\] = \[(.*?)\];", src, re.S)
    idents = re.findall(r"&([A-Z_0-9]+)", m.group(2))
    assert len(idents) == int(m.group(1)), "DEFS length literal out of sync"
    missing = [i for i in idents if i not in names]
    assert not missing, f"cannot read the printed name of {missing}"
    found = {names[i] for i in idents}
    # Vampires with printed text (crates/engine/src/cards/vampires/ `VAMPIRES`).
    src = read_rs_dir(os.path.join(ENGINE, "src", "cards", "vampires"))
    # A name may hold escaped quotes ("\"Mother\" Anja Giovanni").
    vnames = {k: v.replace('\\"', '"') for k, v in re.findall(
        r'pub static ([A-Z_0-9]+): VampireDef = VampireDef \{\s*name: "((?:[^"\\]|\\.)*)"', src)}
    # A merged definition implements a text-only vampire too (Louis Fortier).
    idents = []
    for table in ("VAMPIRES", "MERGED"):
        m = re.search(table + r": \[&VampireDef; (\d+)\] = \[(.*?)\];", src, re.S)
        found_here = re.findall(r"&([A-Z_0-9]+)", m.group(2))
        assert len(found_here) == int(m.group(1)), f"{table} length literal out of sync"
        idents += found_here
    missing = [i for i in idents if i not in vnames]
    assert not missing, f"cannot read the printed name of {missing}"
    return found | {vnames[i] for i in idents}


def tests():
    """{fn_name: (file, doc)} for every #[test] under crates/engine/tests."""
    found = {}
    tdir = os.path.join(ENGINE, "tests")
    for fn in sorted(os.listdir(tdir)):
        if not fn.endswith(".rs"):
            continue
        lines = open(os.path.join(tdir, fn), encoding="utf-8").read().split("\n")
        for i, line in enumerate(lines):
            if line.strip() != "#[test]":
                continue
            j = i + 1
            while not lines[j].startswith("fn "):
                j += 1
            name = re.match(r"fn (\w+)", lines[j]).group(1)
            k, doc = i - 1, []
            while k >= 0 and lines[k].startswith(("///", "//")):
                doc.append(lines[k])
                k -= 1
            # The comment as one line, so a citation may wrap.
            text = " ".join(l.lstrip("/ ") for l in reversed(doc))
            text = re.sub(r"\s+", " ", text)
            if name in found:
                print(f"test {name} defined in both {found[name][0]} and {fn}")
                found[name] = (None, "")
            else:
                found[name] = (fn, text)
    return found


def check(path):
    rows = list(csv.DictReader(open(path, encoding="utf-8", newline="")))
    cards = implemented()
    found = tests()
    bad, used = 0, set()
    # CRLF, as regeneration writes it.
    raw = open(path, "rb").read()
    lf = raw.count(b"\n") - raw.count(b"\r\n")
    if lf:
        print(f"{path}: {lf} lines end LF, not CRLF")
        bad += 1
    for r in rows:
        st = r["status"]
        # A status with a comma must be quoted: unquoted, its tail is a
        # seventh field and regeneration drops it.
        if None in r:
            print(f"{r['card']!r} {r['references']}: unquoted comma in status {st!r}")
            bad += 1
        if r["card"] not in cards:
            if st:
                print(f"{r['card']!r}: status {st!r} on a card not in DEFS")
                bad += 1
            continue
        if not st:
            print(f"{r['card']!r} {r['references']}: no status")
            bad += 1
        elif st.startswith("test:"):
            name = st[5:]
            used.add(name)
            if name not in found or found[name][0] is None:
                print(f"{r['card']!r} {r['references']}: no unique test fn {name}")
                bad += 1
                continue
            tag = re.search(r"\[RBK [^\]]+\]", r["ruling"])
            refs = r["references"] or (tag.group(0) if tag else None)
            if refs is None:
                print(f"{r['card']!r}: no references and no [RBK] tag to cite")
                bad += 1
            elif refs not in found[name][1]:
                print(f"{r['card']!r}: {name} ({found[name][0]}) does not cite {refs}")
                bad += 1
        elif st.startswith("blocked:"):
            print(f"{r['card']!r} {r['references']}: {st!r}: a ruling of an "
                  "implemented card is a test, or n/a")
            bad += 1
        elif not st.startswith("n/a:"):
            print(f"{r['card']!r} {r['references']}: unknown status {st!r}")
            bad += 1
        elif (r["via"].startswith("mention in ") and "not in" in st
              and r["via"][len("mention in "):] in cards):
            print(f"{r['card']!r} {r['references']}: {st!r}, but "
                  f"{r['via'][len('mention in '):]} is implemented now: test it")
            bad += 1
    for name, (fn, _) in found.items():
        if fn == "rulings.rs" and name not in used:
            print(f"tests/rulings.rs: {name} backs no ruling row")
            bad += 1
    n = sum(r["card"] in cards for r in rows)
    print(f"# {len(rows)} rows, {n} on {len(cards)} implemented cards, "
          f"{len(used)} tests referenced, {bad} problems", file=sys.stderr)
    return bad


def main():
    args = sys.argv[1:]
    if "--check" in args:
        i = args.index("--check")
        sys.exit(1 if check(args[i + 1]) else 0)
    previous = {}
    if os.path.exists(CSV_PATH):
        for r in csv.DictReader(open(CSV_PATH, encoding="utf-8", newline="")):
            previous[tuple(r[k] for k in KEY)] = r["status"]
    cards = krcg.load_cards(args[0] if args else None)
    v5 = {c["id"]: krcg.name(c) for c in cards if in_pool(c)}
    groups = parse_groups(GROUPS)
    out = csv.writer(sys.stdout)
    out.writerow(["card_id", "card", "via", "references", "ruling", "status"])
    n = 0
    for (kid, kname), raw in parse(RULINGS):
        text, overrides = split_overrides(raw)
        text = text.strip().strip("'\"")
        targets = {}
        if not kid.startswith("G") and int(kid) in v5:
            targets[int(kid)] = "key"
        if kid.startswith("G"):
            for gid, _ in groups.get(kid, []):
                if gid in v5:
                    targets[gid] = f"group {kname}"
        for t in [text, *overrides.values()]:
            for mid, mname in re.findall(r"\{(\d+)\|([^}]+)\}", t):
                if int(mid) in v5:
                    targets.setdefault(int(mid), "mention")
        for cid, via in sorted(targets.items()):
            via = via if via != "mention" else f"mention in {kname}"
            own = overrides.get(cid, text)
            refs = " ".join(re.findall(REF_RE, own))
            body = re.sub(r"\s*" + REF_RE, "", own).strip()
            key = (str(cid), via, refs, body)
            out.writerow([cid, v5[cid], via, refs, body, previous.pop(key, "")])
            n += 1
    for key, st in previous.items():
        if st:
            print(f"# stale status dropped: {key[:3]} {st}", file=sys.stderr)
    print(f"# {n} rulings rows on V5 cards", file=sys.stderr)


if __name__ == "__main__":
    main()
