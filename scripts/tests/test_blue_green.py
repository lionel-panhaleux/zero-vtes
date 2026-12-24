"""Tests for deploy/blue_green.py slot selection and nginx locations."""

import sys
from pathlib import Path

import pytest

DEPLOY_DIR = Path(__file__).resolve().parents[2] / "deploy"
if str(DEPLOY_DIR) not in sys.path:
    sys.path.insert(0, str(DEPLOY_DIR))

from blue_green import blue_green_locations, is_slot_busy, select_slots  # noqa: E402


def test_is_slot_busy_covers_transitioning_systemd_states():
    for state in ("active", "activating", "deactivating", "reloading"):
        assert is_slot_busy(state)
    for state in ("inactive", "failed", ""):
        assert not is_slot_busy(state)


def test_select_slots_first_cutover_and_flip():
    # Fresh box starts on slot `a`.
    assert select_slots("", {"a": False, "b": False}, False) == ("a", None)
    # First cutover off legacy `zvtes.service` (:8040) deploys to slot `b`.
    assert select_slots("", {"a": False, "b": False}, True) == ("b", None)
    # Normal blue-green flips between `a` and `b`.
    assert select_slots("b", {"a": False, "b": True}, False) == ("a", "b")
    assert select_slots("a", {"a": True, "b": False}, False) == ("b", "a")


def test_select_slots_refuses_when_target_is_still_draining():
    with pytest.raises(RuntimeError, match="still active/draining"):
        select_slots("b", {"a": True, "b": True}, False)


def test_blue_green_locations_routing_and_failover():
    ports = {"a": 8040, "b": 8041}
    # Active `b` during first cutover: `a-` and legacy hex fail over to
    # `@zvtes_active` (:8041) on 502/503; active `b-` fails over to
    # `@zvtes_other` (:8040) on 503 for cross-slot resumed games.
    cfg = blue_green_locations("b", ports, legacy_active=True)
    assert "location @zvtes_active {" in cfg
    assert "location @zvtes_other {" in cfg
    assert "proxy_pass http://127.0.0.1:8041;" in cfg
    assert "location ~ ^(?:/v[0-9]+)?/games/a-[^/]+/(?:ws|claim)$ {" in cfg
    assert "location ~ ^(?:/v[0-9]+)?/games/b-[^/]+/(?:ws|claim)$ {" in cfg
    assert "location ~ ^(?:/v[0-9]+)?/games/[0-9a-f]+/(?:ws|claim)$ {" in cfg
    assert cfg.count("error_page 502 503 = @zvtes_active;") == 2
    assert cfg.count("error_page 503 = @zvtes_other;") == 1

    # Normal active `a` (legacy retired): no legacy hex block, `b-` fails over
    # to `@zvtes_active`, `a-` fails over to `@zvtes_other` on 503.
    cfg_a = blue_green_locations("a", ports, legacy_active=False)
    assert "[0-9a-f]+" not in cfg_a
    assert cfg_a.count("error_page 502 503 = @zvtes_active;") == 1
    assert cfg_a.count("error_page 503 = @zvtes_other;") == 1


def test_blue_green_locations_serves_zvp_weights_only():
    cfg = blue_green_locations("a", {"a": 8040, "b": 8041}, weights_dir="/opt/zvtes/weights/")
    assert "location = /weights/latest.zvp {" in cfg
    assert "alias /opt/zvtes/weights/latest.zvp;" in cfg
    assert r'location ~ "^/weights/([0-9a-f]{64})\.zvp$" {' in cfg
    assert "alias /opt/zvtes/weights/$1.zvp;" in cfg
    assert 'add_header Cache-Control             "no-cache";' in cfg
    assert 'add_header Cache-Control             "public, max-age=31536000, immutable";' in cfg
    assert cfg.count('Strict-Transport-Security "max-age=31536000" always;') == 2
    assert cfg.count('X-Content-Type-Options    "nosniff" always;') == 2
    assert cfg.count('Access-Control-Allow-Origin "*" always;') == 2
    assert "safetensors" not in cfg
