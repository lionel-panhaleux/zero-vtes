"""Boundary tests for scripts/two_player.py update folding."""

import datetime
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import two_player as tp  # noqa: E402


def test_parse_updates_handles_formats_and_ignores_non_card_sections():
    raw = """
    <div itemprop="articleBody">
      <h1>2026-12-07 Update</h1>
      <h3>Added cards to the format</h3>
      <ul><li>Backroom Deal</li><li>Aisling Sturbridge</li></ul>
      <h3>Decklist updates</h3>
      <ul><li>Brujah: +1 Backroom Deal</li></ul>
      <h1>14/06/2025 Update</h1>
      <h3>Removed cards from the format</h3>
      <ul><li>Bear's Skin</li></ul>
      <h3>&nbsp;Suggested time limit</h3>
      <ul><li>30 minutes</li></ul>
    </div>
    """
    entries = tp.parse_updates(raw)
    assert entries == [
        (datetime.date(2025, 6, 14), [], ["Bear's Skin"]),
        (datetime.date(2026, 12, 7), ["Backroom Deal", "Aisling Sturbridge"], []),
    ]


def test_fold_updates_newer_than_list_in_chronological_order(tmp_path):
    (tmp_path / "index.html").write_text('<div itemprop="articleBody"></div>', encoding="utf-8")
    (tmp_path / "657.html").write_text(
        """
        <div itemprop="articleBody">
          <p>Last updated on October 3, 2026</p>
          <table>
          <tr>
            <td>Card name</td>
            <td>Type</td>
          </tr>
          <tr>
            <td>Ambush</td>
            <td>Library</td>
          </tr>
          <tr>
            <td>Bonding</td>
            <td>Library</td>
          </tr>
          </table>
        </div>
        """,
        encoding="utf-8",
    )
    (tmp_path / "675.html").write_text(
        """
        <div itemprop="articleBody">
          <h1>2026-12-10 Update</h1>
          <h3>Removed cards from the format</h3>
          <ul><li>Backroom Deal</li><li>Bonding</li></ul>
          <h1>2026-12-07 Update</h1>
          <h3>Added cards to the format</h3>
          <ul><li>Backroom Deal</li><li>Aisling Sturbridge</li><li>Deadly Secrets</li></ul>
          <h1>2026-10-03 Update</h1>
          <h3>Removed cards from the format</h3>
          <ul><li>Ambush</li></ul>
        </div>
        """,
        encoding="utf-8",
    )
    res = subprocess.run(
        [sys.executable, str(ROOT / "scripts/two_player.py"), str(tmp_path)],
        capture_output=True,
        text=True,
        check=True,
    )
    out = json.loads(res.stdout)
    assert out["updated"] == "December 10, 2026"
    allowed = {c["id"]: c["name"] for c in out["allowed"]}
    # 2026-10-03 removal is not newer than list date (Ambush stays).
    # 2026-12-07 adds Backroom Deal, Aisling Sturbridge (V5 G6 = 201788), Deadly Secrets (102376).
    # 2026-12-10 removes Backroom Deal and Bonding.
    assert allowed == {
        100046: "Ambush",
        102376: "Deadly Secrets",
        201788: "Aisling Sturbridge",
    }
