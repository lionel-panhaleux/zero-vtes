"""Pure blue-green slot selection, weights resolution, and nginx helpers for deploy.py."""

import hashlib
import re
from pathlib import Path
from typing import Literal

Slot = Literal["a", "b"]

_HEX64_ZVP = re.compile(r"^[0-9a-f]{64}\.zvp$")
_UNIT_NAME = re.compile(r"^[a-z0-9-]+$")


def select_slots(
    active_now: str,
    slot_active: dict[Slot, bool],
    legacy_active: bool,
) -> tuple[Slot, Slot | None]:
    """Return `(target_slot, old_slot)` for a zero-downtime cutover.

    Raises `RuntimeError` if the inactive target slot is still active/draining
    from a previous deploy.
    """
    if active_now in ("a", "b"):
        old_slot: Slot | None = active_now  # type: ignore[assignment]
        target_slot: Slot = "b" if active_now == "a" else "a"
    elif legacy_active:
        # First-time cutover off legacy single-unit `zvtes.service` (:8040):
        # deploy onto slot `b` (:8041) while legacy finishes on :8040.
        old_slot = None
        target_slot = "b"
    else:
        old_slot = None
        target_slot = "a"

    if slot_active.get(target_slot, False):
        raise RuntimeError(
            f"target slot zvtes-{target_slot} is still active/draining; "
            "wait for its games to finish before redeploying"
        )
    return target_slot, old_slot


ACTIVE_STATES = frozenset({"active", "activating", "deactivating", "reloading"})


def is_slot_busy(systemd_state: str) -> bool:
    """True when a systemd unit is running or transitioning."""
    return systemd_state.strip() in ACTIVE_STATES


def parse_weights_digest(symlink_target: str) -> str | None:
    """Extract a 64-hex SHA-256 digest from a `latest.zvp` symlink target."""
    name = Path(symlink_target.strip()).name
    if not _HEX64_ZVP.match(name):
        return None
    return name[:-4]


def resolve_weights_source(
    env_weights: str | None,
    remote_latest: str,
    remote_has_decks: bool,
) -> tuple[str, Path | None, bool]:
    """Return `(digest, local_zvp_or_none, has_decks)` for `deploy.py`.

    When `env_weights` is unset, preserves the host's currently active
    `latest.zvp` instead of reading a stale local path; fails clearly on a
    fresh host with no served weights yet.
    """
    explicit = (env_weights or "").strip()
    if explicit:
        path = Path(explicit)
        if not path.is_file():
            raise FileNotFoundError(f"weights file not found: {path}")
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        has_decks = path.with_name(path.stem + ".decks.json").is_file()
        return digest, path, has_decks

    digest = parse_weights_digest(remote_latest)
    if digest is None:
        raise RuntimeError(
            "no served weights found at /opt/zvtes/weights/latest.zvp; "
            "pass a .zvp path or set ZVTES_WEIGHTS"
        )
    return digest, None, remote_has_decks


def health_check_command(unit: str, port: int, attempts: int = 30) -> str:
    """Shell command polling `/health`, dumping logs and stopping the unit on failure."""
    if not _UNIT_NAME.match(unit):
        raise ValueError(f"invalid systemd unit name: {unit!r}")
    if port <= 0 or attempts <= 0:
        raise ValueError(f"port and attempts must be positive: port={port}, attempts={attempts}")
    return (
        f"for i in $(seq 1 {attempts}); do "
        f"curl -sf http://127.0.0.1:{port}/health >/dev/null && exit 0; "
        "sleep 0.5; "
        "done; "
        f"echo '=== {unit} health check failed ===' >&2; "
        f"systemctl status --no-pager {unit}.service >&2 || true; "
        f"journalctl -u {unit}.service -n 40 --no-pager >&2 || true; "
        f"systemctl stop {unit}.service || true; "
        f"systemctl disable {unit}.service || true; "
        "exit 1"
    )


def _proxy_directives(port: int, *, fallback: tuple[str, str] | None = None) -> str:
    lines = [
        f"        proxy_pass http://127.0.0.1:{port};",
        "        proxy_http_version 1.1;",
        "        proxy_set_header Host              $host;",
        "        proxy_set_header X-Real-IP         $remote_addr;",
        "        proxy_set_header X-Forwarded-For   $remote_addr;",
        "        proxy_set_header X-Forwarded-Proto $scheme;",
        "        proxy_set_header Upgrade           $http_upgrade;",
        "        proxy_set_header Connection        $connection_upgrade;",
        "        proxy_read_timeout 60s;",
    ]
    if fallback is not None:
        codes, target = fallback
        lines.extend(
            [
                "        proxy_intercept_errors on;",
                f"        error_page {codes} = {target};",
            ]
        )
    return "\n".join(lines)


def _weights_directives(alias_path: str, cache_control: str) -> str:
    # Repeating HSTS and nosniff preserves the server-level headers dropped by
    # nginx whenever a location defines its own `add_header`.
    return "\n".join(
        [
            f"        alias {alias_path};",
            "        types { }",
            "        default_type application/octet-stream;",
            "        gzip off;",
            '        add_header Strict-Transport-Security "max-age=31536000" always;',
            '        add_header X-Content-Type-Options    "nosniff" always;',
            '        add_header Access-Control-Allow-Origin "*" always;',
            f'        add_header Cache-Control             "{cache_control}";',
        ]
    )


def blue_green_locations(
    active_slot: Slot,
    ports: dict[Slot, int],
    *,
    legacy_active: bool = False,
    weights_dir: str = "/opt/zvtes/weights",
) -> str:
    """Render nginx `extra_locations` pinning `a-`/`b-` game WS & claim routes
    and serving `.zvp` policy weights statically.

    All other routes (`POST /games`, `/games/{id}/record`, `/version`,
    `/catalog`, `/docs`, `/admin/*`) — both unprefixed and under `/v<major>/` —
    use `nginx_site`'s root `location /` pointing at `active_slot`. Inactive-slot
    game routes fail over to `@zvtes_active` on 502 (drained/exited) or 503
    (draining paused game); active-slot game routes fail over to `@zvtes_other`
    on 503 when a paused game with that prefix was previously resumed on and is
    still live on the draining sibling slot. Neither named location carries
    `error_page`, so internal redirection is strictly single-hop.

    Policy weights (`.zvp` only, never `.safetensors` or directory listings) are
    served straight from `weights_dir` at `/weights/latest.zvp` (revalidated)
    and `/weights/<sha256>.zvp` (immutable).

    Multi-major routing: when a future breaking major (`v4`) ships, mount the
    frozen previous major (`zvtes-v3` on its own port, e.g. `:8042`) with a
    `location ^~ /v3/` block (preceding the `^(?:/v4)?/games/...` regexes) so
    `/v3/...` hits the frozen binary while `/v4/...` and unprefixed `/...`
    route to the active `v4` blue-green slots.
    """
    other_slot: Slot = "b" if active_slot == "a" else "a"
    active_port = ports[active_slot]
    other_port = ports[other_slot]
    wdir = weights_dir.rstrip("/")
    blocks = [
        f"    location @zvtes_active {{\n{_proxy_directives(active_port)}\n    }}",
        f"    location @zvtes_other {{\n{_proxy_directives(other_port)}\n    }}",
        f"    location = /weights/latest.zvp {{\n"
        f"{_weights_directives(f'{wdir}/latest.zvp', 'no-cache')}\n"
        "    }",
        # Quote regexes with `{n}`: unquoted `{` starts an nginx block.
        f'    location ~ "^/weights/([0-9a-f]{{64}})\\.zvp$" {{\n'
        f"{_weights_directives(f'{wdir}/$1.zvp', 'public, max-age=31536000, immutable')}\n"
        "    }",
    ]
    for slot in ("a", "b"):
        port = ports[slot]
        fb = ("503", "@zvtes_other") if slot == active_slot else ("502 503", "@zvtes_active")
        blocks.append(
            f"    location ~ ^(?:/v[0-9]+)?/games/{slot}-[^/]+/(?:ws|claim)$ {{\n"
            f"{_proxy_directives(port, fallback=fb)}\n"
            "    }"
        )
    if legacy_active and active_slot == "b":
        # Keep unprefixed legacy hex game IDs on :8040 during first cutover.
        blocks.append(
            "    location ~ ^(?:/v[0-9]+)?/games/[0-9a-f]+/(?:ws|claim)$ {\n"
            f"{_proxy_directives(ports['a'], fallback=('502 503', '@zvtes_active'))}\n"
            "    }"
        )
    return "\n\n".join(blocks)
