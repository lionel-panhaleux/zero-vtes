"""Pure blue-green slot selection and nginx location helpers for deploy.py."""

from typing import Literal

Slot = Literal["a", "b"]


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
