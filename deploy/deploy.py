"""The engine served on frankfurt (docs/operations.md), blue-green draining:
two systemd slots (`zvtes-a` on :8040, `zvtes-b` on :8041), shared Postgres
and content-addressed policy weights, nginx prefix routing on `a-`/`b-` game
IDs so deploys never drop live games or break in-flight replays.

    cd deploy && uv run --group deploy pyinfra inventory.py deploy.py --diff

Environment: ZVTES_WEIGHTS (optional .zvp to serve; when unset, preserves
the host's active /opt/zvtes/weights/latest.zvp; sibling `<name>.decks.json`
and `<name>.safetensors`/`.pt` upload alongside it when present), BUILD_DIR or
ZVTES_REPO (+ RELEASE_TAG) for the binary.
"""

import os
from io import StringIO
from pathlib import Path

import jinja2
from blue_green import (
    Slot,
    blue_green_locations,
    health_check_command,
    is_slot_busy,
    parse_weights_digest,
    resolve_weights_source,
    select_slots,
)
from pyinfra import host
from pyinfra.facts.files import File
from pyinfra.facts.server import Command
from pyinfra.operations import files, server, systemd
from pyinfra.operations.util import any_changed
from release import binary
from server_setup import nginx_site, postgres_db

HERE = Path(__file__).resolve().parent
d = host.data
name = d.name
opt = f"/opt/{name}"
env_dir = f"/etc/{name}"
lib_dir = f"/var/lib/{name}"
PORTS: dict[Slot, int] = {"a": d.port, "b": d.port + 1}

active_now = (host.get_fact(Command, f"cat {env_dir}/active-slot 2>/dev/null || true") or "").strip()
legacy_active = is_slot_busy(
    host.get_fact(Command, f"systemctl is-active {name}.service 2>/dev/null || true") or ""
)
slot_active: dict[Slot, bool] = {
    s: is_slot_busy(
        host.get_fact(Command, f"systemctl is-active {name}-{s}.service 2>/dev/null || true") or ""
    )
    for s in ("a", "b")
}

target_slot, old_slot = select_slots(active_now, slot_active, legacy_active)
target_port = PORTS[target_slot]
target_unit = f"{name}-{target_slot}"
slot_dir = f"{opt}/slot-{target_slot}"

values = dict(
    name=name,
    slot=target_slot,
    opt=opt,
    env_dir=env_dir,
    lib_dir=lib_dir,
    cpu_quota=d.cpu_quota,
    memory_max=d.memory_max,
    backup_repo=f"{name}_weights",
)


def render(template: str) -> StringIO:
    env = jinja2.Environment(
        loader=jinja2.FileSystemLoader(HERE / "templates"),
        keep_trailing_newline=True,
        undefined=jinja2.StrictUndefined,
    )
    return StringIO(env.get_template(template).render(**values))


server.group(name="App group", group=name, system=True)
server.user(
    name="App user",
    user=name,
    group=name,
    home=opt,
    shell="/usr/sbin/nologin",
    system=True,
)
files.directory(name="App root", path=opt, user="root", group=name, mode="755")
files.directory(name=f"Slot {target_slot} dir", path=slot_dir, user="root", group=name, mode="755")
files.directory(name="Weights", path=f"{opt}/weights", user="root", group=name, mode="755")
files.directory(name="Env dir", path=env_dir, user="root", group=name, mode="750")
files.directory(name="App lib dir", path=lib_dir, user=name, group=name, mode="750")

# Retiring legacy single-unit `zvtes.service` (:8040) before reusing slot `a`:
# refuse if any unprefixed legacy game is still open in Postgres.
if target_slot == "a" and legacy_active:
    server.shell(
        name="Ensure legacy zvtes.service has no live games before reusing slot a",
        commands=[
            "set -eu; "
            f"n=$(su -s /bin/sh {name} -c \"psql -v ON_ERROR_STOP=1 -tAc \\\"select count(*) from games where ended is null and id !~ '^[ab]-'\\\" {name}\"); "
            "n=$(printf '%s' \"$n\" | tr -d '[:space:]'); "
            "case \"$n\" in ''|*[!0-9]*) echo \"failed to read legacy live game count: '$n'\" >&2; exit 1 ;; esac; "
            "if [ \"$n\" -gt 0 ]; then echo \"legacy zvtes.service still has $n live games\" >&2; exit 1; fi"
        ],
    )
    systemd.service(
        name="Stop and disable legacy unit",
        service=f"{name}.service",
        running=False,
        enabled=False,
    )

# Staged beside the running one, then renamed over it.
files.put(
    name=f"Server binary ({target_slot})",
    src=str(binary(os.environ.get("RELEASE_TAG", ""))),
    dest=f"{slot_dir}/zvtes-server.new",
    user="root",
    group=name,
    mode="755",
)
server.shell(
    name=f"Server binary in place ({target_slot})",
    commands=[
        f"cmp -s {slot_dir}/zvtes-server.new {slot_dir}/zvtes-server"
        f" || (cp -p {slot_dir}/zvtes-server.new {slot_dir}/zvtes-server.tmp"
        f" && mv -f {slot_dir}/zvtes-server.tmp {slot_dir}/zvtes-server)"
    ],
)

# Every weights file served is kept by its hash: a record names the hash,
# and replays on it. Omitting ZVTES_WEIGHTS preserves the host's active weights.
env_weights = os.environ.get("ZVTES_WEIGHTS", "").strip()
remote_latest = ""
remote_has_decks = False
if not env_weights:
    remote_latest = (
        host.get_fact(Command, f"readlink -e {opt}/weights/latest.zvp 2>/dev/null || true") or ""
    ).strip()
    remote_digest = parse_weights_digest(remote_latest)
    if remote_digest is not None:
        remote_has_decks = bool(
            host.get_fact(File, path=f"{opt}/weights/{remote_digest}.decks.json")
        )

digest, weights, has_decks = resolve_weights_source(env_weights, remote_latest, remote_has_decks)

if weights is not None:
    files.put(
        name="Policy weights",
        src=str(weights),
        dest=f"{opt}/weights/{digest}.zvp",
        user="root",
        group=name,
        mode="644",
    )
    # The training line's measure of these weights by deck, beside them
    # (`runs/<run>/<export>.decks.json`): `GET /catalog/taught`.
    if has_decks:
        decks = weights.with_name(weights.stem + ".decks.json")
        files.put(
            name="Weights' measure by deck",
            src=str(decks),
            dest=f"{opt}/weights/{digest}.decks.json",
            user="root",
            group=name,
            mode="644",
        )
    for ext in (".safetensors", ".pt"):
        checkpoint = weights.with_suffix(ext)
        if checkpoint.exists():
            files.put(
                name="Run checkpoint",
                src=str(checkpoint),
                dest=f"{opt}/weights/{digest}{ext}",
                user="root",
                group=name,
                mode="644",
            )
            break

# The host's orphan scan skips a restic repo declared in repos.d
# (server-setup OPERATIONS.md "Backup layout").
files.file(
    name="Declare the weights' backup repo",
    path=f"/etc/postgres-backup/repos.d/{values['backup_repo']}",
)
backup_units = [
    files.put(
        name=f"Weights backup {kind}",
        src=render(f"weights-backup.{kind}.j2"),
        dest=f"/etc/systemd/system/{name}-weights-backup.{kind}",
        mode="644",
    )
    for kind in ("service", "timer")
]
systemd.daemon_reload(name="Reload units for the backup", _if=any_changed(*backup_units))
systemd.service(
    name="Weights backup timer running",
    service=f"{name}-weights-backup.timer",
    running=True,
    enabled=True,
)

postgres_db(database=name, owner=name)

files.put(
    name=f"Environment ({target_slot})",
    src=StringIO(
        "".join(
            f"{k}={v}\n"
            for k, v in {
                "ZVTES_LISTEN": f"127.0.0.1:{target_port}",
                "ZVTES_ID_PREFIX": f"{target_slot}-",
                # peer authentication over the unix socket, as the OS user
                "ZVTES_DATABASE_URL": f"postgres:///{name}?host=/var/run/postgresql",
                "ZVTES_POLICY": f"{opt}/weights/{digest}.zvp",
                **({"ZVTES_DECKS": f"{opt}/weights/{digest}.decks.json"} if has_decks else {}),
                "ZVTES_ORIGINS": d.origins,
                "ZVTES_ADMIN_SHA256": d.admin_sha256,
            }.items()
        )
    ),
    dest=f"{env_dir}/{target_unit}.env",
    user="root",
    group=name,
    mode="640",
)

unit = files.put(
    name=f"Unit ({target_slot})",
    src=render("zvtes.service.j2"),
    dest=f"/etc/systemd/system/{target_unit}.service",
    mode="644",
)
systemd.daemon_reload(name=f"Reload units ({target_slot})", _if=unit.did_change)
systemd.service(
    name=f"Start {target_unit}",
    service=f"{target_unit}.service",
    running=True,
    enabled=True,
)
server.shell(
    name=f"Wait for {target_unit} health",
    commands=[health_check_command(target_unit, target_port)],
)

files.link(
    name="Latest policy weights",
    path=f"{opt}/weights/latest.zvp",
    target=f"{digest}.zvp",
    user="root",
    group=name,
)

nginx_site(
    site=name,
    domain=d.domain,
    type="proxy",
    upstream=f"http://127.0.0.1:{target_port}",
    client_max_body_size="256k",
    extra_locations=blue_green_locations(
        target_slot,
        PORTS,
        legacy_active=(legacy_active and target_slot == "b"),
        weights_dir=f"{opt}/weights",
    ),
)

files.put(
    name="Record active slot",
    src=StringIO(f"{target_slot}\n"),
    dest=f"{env_dir}/active-slot",
    user="root",
    group=name,
    mode="644",
)

if old_slot is not None:
    old_unit = f"{name}-{old_slot}.service"
    systemd.service(
        name=f"Disable old slot {old_unit}",
        service=old_unit,
        enabled=False,
    )
    server.shell(
        name=f"Drain old slot {old_unit}",
        commands=[
            f"if systemctl is-active --quiet {old_unit}; then "
            f"systemctl kill -s USR1 --kill-who=main {old_unit}; fi"
        ],
    )
elif legacy_active:
    # Disable legacy unit so it never boots again, while letting its ongoing
    # games finish naturally on :8040.
    systemd.service(
        name="Disable legacy unit after cutover",
        service=f"{name}.service",
        enabled=False,
    )
