"""Tests for deploy/blue_green.py and deploy/ops.py helpers."""

import hashlib
import sys
from pathlib import Path

import pytest

DEPLOY_DIR = Path(__file__).resolve().parents[2] / "deploy"
if str(DEPLOY_DIR) not in sys.path:
    sys.path.insert(0, str(DEPLOY_DIR))

from blue_green import (  # noqa: E402
    blue_green_locations,
    health_check_command,
    is_slot_busy,
    parse_weights_digest,
    resolve_weights_source,
    select_slots,
)
import ops  # noqa: E402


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


def test_parse_weights_digest_handles_relative_and_absolute_targets():
    h = "a" * 64
    assert parse_weights_digest(f"{h}.zvp\n") == h
    assert parse_weights_digest(f"/opt/zvtes/weights/{h}.zvp") == h
    assert parse_weights_digest("") is None
    assert parse_weights_digest("short.zvp") is None
    assert parse_weights_digest(f"{h}.safetensors") is None
    assert parse_weights_digest(f"{'A' * 64}.zvp") is None


def test_resolve_weights_source_preserves_remote_when_unset(tmp_path):
    h = "b" * 64
    assert resolve_weights_source("", f"/opt/zvtes/weights/{h}.zvp", True) == (h, None, True)
    assert resolve_weights_source(None, f"{h}.zvp", False) == (h, None, False)

    with pytest.raises(RuntimeError, match="no served weights found"):
        resolve_weights_source("", "", False)

    zvp = tmp_path / "served-p23.zvp"
    payload = b"dummy-zvp"
    zvp.write_bytes(payload)
    want = hashlib.sha256(payload).hexdigest()
    assert resolve_weights_source(str(zvp), "", False) == (want, zvp, False)

    decks = tmp_path / "served-p23.decks.json"
    decks.write_text("{}")
    assert resolve_weights_source(str(zvp), "", False) == (want, zvp, True)

    with pytest.raises(FileNotFoundError, match="weights file not found"):
        resolve_weights_source(str(tmp_path / "missing.zvp"), "", False)


def test_health_check_command_dumps_logs_and_stops_failed_unit():
    cmd = health_check_command("zvtes-b", 8041, attempts=20)
    assert "http://127.0.0.1:8041/health" in cmd
    assert "seq 1 20" in cmd
    assert "systemctl status --no-pager zvtes-b.service >&2" in cmd
    assert "journalctl -u zvtes-b.service -n 40 --no-pager >&2" in cmd
    assert "systemctl stop zvtes-b.service" in cmd
    assert "systemctl disable zvtes-b.service" in cmd
    assert cmd.endswith("exit 1")

    with pytest.raises(ValueError, match="invalid systemd unit name"):
        health_check_command("zvtes-b; rm -rf /", 8041)
    with pytest.raises(ValueError, match="positive"):
        health_check_command("zvtes-b", 0)


def test_ops_validation_and_remote_commands():
    assert ops.validate_tag("v3.18.1") == "v3.18.1"
    assert ops.validate_tag("v4.0.0-rc.1") == "v4.0.0-rc.1"
    for bad in ("3.18.1", "v3.18", "v3.18.1;rm", ""):
        with pytest.raises(ValueError, match="vX.Y.Z"):
            ops.validate_tag(bad)

    assert ops.validate_slot(None) is None
    assert ops.validate_slot("") is None
    assert ops.validate_slot("a") == "a"
    assert ops.validate_slot("b") == "b"
    with pytest.raises(ValueError, match="slot"):
        ops.validate_slot("c")

    with pytest.raises(ValueError, match="lines"):
        ops.validate_lines(0)
    with pytest.raises(ValueError, match="lines"):
        ops.validate_lines(5000)

    status_cmd = ops.status_remote_command()
    assert "sudo cat /etc/zvtes/active-slot" in status_cmd
    assert "/opt/zvtes/weights/latest.zvp" in status_cmd
    assert ".env" not in status_cmd

    explicit_logs = ops.logs_remote_command("b", 25)
    assert explicit_logs == "sudo journalctl -u zvtes-b.service -n 25 --no-pager"

    default_logs = ops.logs_remote_command(None, 50)
    assert "sudo cat /etc/zvtes/active-slot" in default_logs
    assert "journalctl -u zvtes-$slot.service -n 50 --no-pager" in default_logs

    ssh_cmd = ops.ssh_command("true")
    assert ssh_cmd[0] == "ssh"
    assert "StrictHostKeyChecking=yes" in ssh_cmd
    assert any(a.startswith("UserKnownHostsFile=") for a in ssh_cmd)
