"""scripts/harness.py, run on a scratch repository."""

import shutil
import subprocess
from pathlib import Path

HARNESS = Path(__file__).resolve().parent.parent / "harness.py"


def git(root, *args):
    subprocess.run(["git", *args], cwd=root, check=True, capture_output=True)


def write(root, path, text):
    f = root / path
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_text(text)


def test_stale_lists_the_citations_of_a_changed_rules_qa_item(tmp_path):
    root = tmp_path
    (root / "scripts").mkdir()
    shutil.copy(HARNESS, root / "scripts" / "harness.py")
    write(root, "docs/rules-qa.md", "**5.1** A reading.\n\n**5.2** Another, as 5.1.\n")
    write(root, "docs/rules-digest.md", "- A mechanism (5.1, 5.2).\n- Else (5.1).\n")
    write(root, "DESIGN.md", "Settled (5.2).\nAs DESIGN §5.2.\n")
    write(root, "docs/engine.md", "As rules-qa 5.2 says.\nAnd 5.2 bare.\n")
    write(root, "src/a.rs", "// Its timing (rules-qa 4.9, 5.2).\nfn a() {}\n")
    write(root, "data/rulings-v5.csv", "card,status\nX,test:x (rules-qa 5.2)\nY,n/a\n")
    git(root, "init", "-q", "-b", "main")
    git(root, "-c", "user.name=t", "-c", "user.email=t@t", "add", ".")
    git(root, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base")
    # 5.2 narrowed, 5.3 added: only 5.2 is a change.
    write(
        root,
        "docs/rules-qa.md",
        "**5.1** A reading.\n\n**5.2** Another, narrowed.\n\n**5.3** New (5.1).\n",
    )
    out = subprocess.run(
        ["python3", "scripts/harness.py", "stale", "main"],
        cwd=root,
        capture_output=True,
        text=True,
    ).stdout
    cited = {
        line.split(": ")[0].strip()
        for line in out.splitlines()
        if "cites rules-qa 5.2" in line
    }
    assert cited == {
        "docs/rules-digest.md:1",
        "DESIGN.md:1",
        "docs/engine.md:1",
        "src/a.rs:1",
        "data/rulings-v5.csv:2",
    }, out
    assert "rules-qa 5.1" not in out and "rules-qa 5.3" not in out, out
