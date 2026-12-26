"""Boundary tests for .agents/hooks/comment-lint.py (docs/engine.md §5)."""

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HOOK = ROOT / ".agents/hooks/comment-lint.py"


def run_hook(path: str, replacement: str, target: str = "") -> dict:
    payload = {
        "toolCall": {
            "args": {
                "Path": path,
                "Target": target,
                "Replacement": replacement,
            }
        }
    }
    res = subprocess.run(
        [sys.executable, str(HOOK)],
        input=json.dumps(payload),
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(res.stdout)


def test_blocks_overlong_core_comment_block():
    out = run_hook(
        str(ROOT / "crates/engine/src/game.rs"),
        "// line 1\n// line 2\n// line 3\n// line 4\nfn f() {}\n",
    )
    assert out["decision"] == "deny"
    assert "4 lines" in out["reason"]


def test_blocks_multi_word_card_name_and_discipline_tag_in_core_comment():
    out = run_hook(
        str(ROOT / "crates/engine/src/actions/resolve.rs"),
        "// Spying Mission [OBF] resolves here.\nfn f() {}\n",
    )
    assert out["decision"] == "deny"
    assert "[OBF]" in out["reason"]
    assert "Spying Mission" in out["reason"]


def test_blocks_the_prefixed_card_name_in_host_comment():
    out = run_hook(
        str(ROOT / "crates/host/src/session.rs"),
        "// The Rack adds blood in the unlock phase.\nfn f() {}\n",
    )
    assert out["decision"] == "deny"
    assert "The Rack" in out["reason"]


def test_allows_concise_ruling_citation_and_dragonbound():
    out = run_hook(
        str(ROOT / "crates/host/src/session.rs"),
        "// Engine keeps 0-pool Dragonbound legal (ANK 20250121; spec §1.1.2; rules-qa 17.4).\n",
    )
    assert out["decision"] == "allow"


def test_allows_rules_terms_and_card_defs_and_test_mods():
    assert (
        run_hook(
            str(ROOT / "crates/engine/src/cards/defs/event.rs"),
            "// line 1\n// line 2\n// line 3\n// line 4\n// Spying Mission [OBF]\n",
        )["decision"]
        == "allow"
    )
    assert (
        run_hook(
            str(ROOT / "crates/engine/src/referendum.rs"),
            "// Blood Hunt referendum on Red List diablerie (LSJ 20050607).\n",
        )["decision"]
        == "allow"
    )
    assert (
        run_hook(
            str(ROOT / "crates/engine/src/game.rs"),
            "#[cfg(test)]\nmod tests {\n    // Spying Mission [OBF]\n    // 2\n    // 3\n    // 4\n}\n",
        )["decision"]
        == "allow"
    )


def test_external_cfg_test_mod_does_not_exempt_production_code():
    out = run_hook(
        str(ROOT / "crates/host/src/lib.rs"),
        "#[cfg(test)]\nmod passes_told;\n\n// Spying Mission [OBF]\npub fn f() {}\n",
    )
    assert out["decision"] == "deny"
    assert "Spying Mission" in out["reason"]


def test_relative_path_targeting_inline_test_mod_resolves_against_root():
    # Run hook from a non-root CWD to ensure repo-relative paths resolve via ROOT.
    payload = {
        "toolCall": {
            "args": {
                "Path": "crates/host/src/session.rs",
                "Target": "fn dragonbound_zero_torpor_auto_resolves_under_smart_pause()",
                "Replacement": "// Spying Mission [OBF] in unit test\nfn dragonbound_zero_torpor_auto_resolves_under_smart_pause()",
            }
        }
    }
    res = subprocess.run(
        [sys.executable, str(HOOK)],
        cwd=str(ROOT / ".agents"),
        input=json.dumps(payload),
        capture_output=True,
        text=True,
        check=True,
    )
    assert json.loads(res.stdout)["decision"] == "allow"


def test_blocks_escaped_quote_card_names_and_trailing_inline_comments():
    escaped = run_hook(
        str(ROOT / "crates/engine/src/game.rs"),
        '// Felix "Fix" Hessian triggers here.\nfn f() {}\n',
    )
    assert escaped["decision"] == "deny"
    assert 'Felix "Fix" Hessian' in escaped["reason"]

    leading_quote = run_hook(
        str(ROOT / "crates/engine/src/game.rs"),
        '// "Coach" Tyrone Soros triggers here.\nfn f() {}\n',
    )
    assert leading_quote["decision"] == "deny"
    assert '"Coach" Tyrone Soros' in leading_quote["reason"]

    inline = run_hook(
        str(ROOT / "crates/engine/src/game.rs"),
        "let x = 1; // Spying Mission [OBF]\n",
    )
    assert inline["decision"] == "deny"
    assert "Spying Mission" in inline["reason"]
    assert "[OBF]" in inline["reason"]

    # Double slashes inside string literals are not trailing comments.
    url_str = run_hook(
        str(ROOT / "crates/engine/src/game.rs"),
        'let u = "https://example.com/Spying Mission [OBF]";\n',
    )
    assert url_str["decision"] == "allow"

    # External #[cfg(test)] host test modules follow the same exemption as
    # inline #[cfg(test)] mod blocks.
    ext_test_mod = run_hook(
        str(ROOT / "crates/host/src/terms_told.rs"),
        "// Spying Mission [OBF]\n// line 2\n// line 3\n// line 4\n",
    )
    assert ext_test_mod["decision"] == "allow"


def test_blocks_multi_edit_edits_and_env_policy_crates():
    payload = {
        "toolCall": {
            "args": {
                "Path": str(ROOT / "crates/env/src/mech.rs"),
                "Edits": [
                    {"Target": "let a = 1;", "Replacement": "let a = 2;"},
                    {
                        "Target": "let b = 1;",
                        "Replacement": "// Spying Mission [OBF]\nlet b = 2;\n",
                    },
                ],
            }
        }
    }
    res = subprocess.run(
        [sys.executable, str(HOOK)],
        input=json.dumps(payload),
        capture_output=True,
        text=True,
        check=True,
    )
    out = json.loads(res.stdout)
    assert out["decision"] == "deny"
    assert "Spying Mission" in out["reason"]

    policy_out = run_hook(
        str(ROOT / "crates/policy/src/search.rs"),
        "// The Rack triggers here.\nfn f() {}\n",
    )
    assert policy_out["decision"] == "deny"
    assert "The Rack" in policy_out["reason"]

    todo_hook = ROOT / ".agents/hooks/todo-lint.py"
    todo_payload = {
        "toolCall": {
            "args": {
                "Path": str(ROOT / "crates/policy/src/search.rs"),
                "Edits": [
                    {
                        "Target": "fn f() {}",
                        "Replacement": "// " + "TO" + "DO: later\nfn f() {}",
                    }
                ],
            }
        }
    }
    todo_res = subprocess.run(
        [sys.executable, str(todo_hook)],
        input=json.dumps(todo_payload),
        capture_output=True,
        text=True,
        check=True,
    )
    assert json.loads(todo_res.stdout)["decision"] == "deny"
