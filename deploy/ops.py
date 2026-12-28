"""Operational helpers for frankfurt (`mise run server-status`, `server-logs`, `release`)."""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

DEPLOY_DIR = Path(__file__).resolve().parent
REPO_ROOT = DEPLOY_DIR.parent
if str(DEPLOY_DIR) not in sys.path:
    sys.path.insert(0, str(DEPLOY_DIR))

from group_data import all as group_data  # noqa: E402
from inventory import prod  # noqa: E402

TAG_RE = re.compile(r"^v[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?$")
SLOTS = ("a", "b")


def host_target() -> tuple[str, str, str, str]:
    """Return `(hostname, ssh_user, ssh_key, known_hosts)` from deploy inventory."""
    _, host_vars = prod[0]
    return (
        host_vars["ssh_hostname"],
        group_data.ssh_user,
        os.path.expanduser(group_data.ssh_key),
        group_data.ssh_known_hosts_file,
    )


def ssh_command(remote_cmd: str) -> list[str]:
    hostname, user, key, known_hosts = host_target()
    return [
        "ssh",
        "-i",
        key,
        "-o",
        f"UserKnownHostsFile={known_hosts}",
        "-o",
        "StrictHostKeyChecking=yes",
        f"{user}@{hostname}",
        remote_cmd,
    ]


def validate_tag(tag: str) -> str:
    if not TAG_RE.match(tag):
        raise ValueError(f"tag must match vX.Y.Z: {tag!r}")
    return tag


def validate_slot(slot: str | None) -> str | None:
    if slot is None or slot == "":
        return None
    if slot not in SLOTS:
        raise ValueError(f"slot must be 'a' or 'b', got {slot!r}")
    return slot


def validate_lines(lines: int) -> int:
    if not 1 <= lines <= 1000:
        raise ValueError(f"lines must be between 1 and 1000, got {lines}")
    return lines


def status_remote_command(name: str = group_data.name) -> str:
    return (
        f"printf 'active_slot=%s\\n' \"$(sudo cat /etc/{name}/active-slot 2>/dev/null || echo unset)\"; "
        f"for s in a b; do "
        f"printf 'slot_%s=%s (%s)\\n' \"$s\" "
        f"\"$(sudo systemctl is-active {name}-$s.service 2>/dev/null || true)\" "
        f"\"$(sudo systemctl is-enabled {name}-$s.service 2>/dev/null || true)\"; "
        f"done; "
        f"printf 'latest_weights=%s\\n' \"$(readlink /opt/{name}/weights/latest.zvp 2>/dev/null || echo unset)\""
    )


def logs_remote_command(
    slot: str | None,
    lines: int,
    name: str = group_data.name,
) -> str:
    slot = validate_slot(slot)
    lines = validate_lines(lines)
    if slot is not None:
        return f"sudo journalctl -u {name}-{slot}.service -n {lines} --no-pager"
    return (
        f"slot=$(sudo cat /etc/{name}/active-slot 2>/dev/null || true); "
        f'case "$slot" in a|b) ;; *) slot=a ;; esac; '
        f"echo \"=== {name}-$slot.service ===\"; "
        f"sudo journalctl -u {name}-$slot.service -n {lines} --no-pager"
    )


def _run(cmd: list[str], *, capture: bool = False) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        cmd,
        cwd=REPO_ROOT,
        check=True,
        text=True,
        capture_output=capture,
    )


def cmd_status() -> int:
    url = f"https://{group_data.domain}/version"
    try:
        with urllib.request.urlopen(url, timeout=10) as resp:
            info = json.load(resp)
        print(
            f"live={url} engine={info.get('engine', '?')} "
            f"protocol={info.get('protocol', '?')}"
        )
    except Exception as exc:
        print(f"live={url} error={exc}", file=sys.stderr)
    _run(ssh_command(status_remote_command()))
    return 0


def cmd_logs(slot: str | None, lines: int) -> int:
    _run(ssh_command(logs_remote_command(slot, lines)))
    return 0


def _find_release_run(tag: str, head: str, timeout_s: int = 90) -> dict[str, object]:
    deadline = time.monotonic() + timeout_s
    while True:
        proc = _run(
            [
                "gh",
                "run",
                "list",
                "--workflow",
                "release.yml",
                "--branch",
                tag,
                "--limit",
                "5",
                "--json",
                "databaseId,status,conclusion,headBranch,headSha",
            ],
            capture=True,
        )
        runs = json.loads(proc.stdout or "[]")
        for run in runs:
            if run.get("headSha") == head:
                return run
        if time.monotonic() >= deadline:
            raise RuntimeError(f"timed out waiting for release.yml run on tag {tag} ({head[:12]})")
        time.sleep(3)


def cmd_release(tag: str, weights: str | None, message: str | None) -> int:
    validate_tag(tag)
    weights_path: Path | None = None
    if weights:
        weights_path = Path(weights).resolve()
        if not weights_path.is_file():
            raise FileNotFoundError(f"weights file not found: {weights_path}")

    branch = _run(["git", "rev-parse", "--abbrev-ref", "HEAD"], capture=True).stdout.strip()
    if branch != "main":
        raise RuntimeError(f"release must run on branch 'main', currently on {branch!r}")
    dirty = _run(["git", "status", "--porcelain"], capture=True).stdout.strip()
    if dirty:
        raise RuntimeError("working tree is dirty; commit or clean changes before releasing")

    head = _run(["git", "rev-parse", "HEAD"], capture=True).stdout.strip()
    existing = subprocess.run(
        ["git", "rev-parse", "--verify", f"refs/tags/{tag}^{{commit}}"],
        cwd=REPO_ROOT,
        text=True,
        capture_output=True,
    )
    if existing.returncode == 0:
        if existing.stdout.strip() != head:
            raise RuntimeError(f"tag {tag} already exists on {existing.stdout.strip()}, not HEAD ({head})")
    else:
        _run(["git", "tag", "-a", tag, "-m", message or f"Release {tag}"])

    _run(["git", "push", "origin", "main", tag])

    run = _find_release_run(tag, head)
    run_id = str(run["databaseId"])
    if run.get("status") != "completed":
        _run(["gh", "run", "watch", run_id, "--exit-status"])
    elif run.get("conclusion") != "success":
        raise RuntimeError(f"release workflow {run_id} for {tag} failed ({run.get('conclusion')})")

    deploy_cmd = ["mise", "run", "deploy-server", tag]
    if weights_path is not None:
        deploy_cmd.append(str(weights_path))
    _run(deploy_cmd)
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Frankfurt server operations")
    sub = parser.add_subparsers(dest="cmd", required=True)

    sub.add_parser("status", help="Show active slot, systemd states, weights, and live /version")

    p_logs = sub.add_parser("logs", help="Tail journal logs for a zvtes slot")
    p_logs.add_argument("--slot", default=None, help="Slot name (a or b; defaults to active)")
    p_logs.add_argument("--lines", type=int, default=50, help="Number of journal lines")

    p_rel = sub.add_parser("release", help="Tag main, push, wait for release binary, and deploy")
    p_rel.add_argument("tag", help="Release tag (vX.Y.Z)")
    p_rel.add_argument("weights", nargs="?", default=None, help="Optional .zvp weights path")
    p_rel.add_argument("-m", "--message", default=None, help="Annotated tag message")

    args = parser.parse_args(argv)
    if args.cmd == "status":
        return cmd_status()
    if args.cmd == "logs":
        return cmd_logs(args.slot, args.lines)
    if args.cmd == "release":
        return cmd_release(args.tag, args.weights, args.message)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
