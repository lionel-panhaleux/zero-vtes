"""The engine served on frankfurt (docs/online-plan.md "Deploy"), the
server-setup way: a system user, the binary from a release (release.py),
the policy weights archived by hash and backed up daily with restic,
Postgres by peer auth (no secret), a systemd unit, nginx + TLS for
engine.krcg.org.

    cd deploy && uv run --group deploy pyinfra inventory.py deploy.py --diff

Environment: ZVTES_WEIGHTS (the .zvp to serve; default ../target/policy.zvp;
its measure by deck, `<name>.decks.json` beside it, served too when there;
its run's checkpoint, `<name>.pt` beside it, kept too when there),
BUILD_DIR or ZVTES_REPO (+ RELEASE_TAG) for the binary.
"""

import hashlib
import os
from io import StringIO
from pathlib import Path

import jinja2
from pyinfra import host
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
values = dict(
    name=name,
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
files.directory(name="Weights", path=f"{opt}/weights", user="root", group=name, mode="755")
files.directory(name="Env dir", path=env_dir, user="root", group=name, mode="750")
files.directory(name="App lib dir", path=lib_dir, user=name, group=name, mode="750")

# Staged beside the running one, then renamed over it: a running binary
# cannot be written ("Text file busy"), only replaced.
server_binary = files.put(
    name="Server binary",
    src=str(binary(os.environ.get("RELEASE_TAG", ""))),
    dest=f"{opt}/zvtes-server.new",
    user="root",
    group=name,
    mode="755",
)
server.shell(
    name="Server binary in place",
    commands=[
        f"cmp -s {opt}/zvtes-server.new {opt}/zvtes-server"
        f" || (cp -p {opt}/zvtes-server.new {opt}/zvtes-server.tmp"
        f" && mv -f {opt}/zvtes-server.tmp {opt}/zvtes-server)"
    ],
    _if=server_binary.did_change,
)

# Every weights file served is kept by its hash: a record names the hash,
# and replays on it.
weights = Path(os.environ.get("ZVTES_WEIGHTS", HERE.parent / "target/policy.zvp"))
digest = hashlib.sha256(weights.read_bytes()).hexdigest()
weights_file = files.put(
    name="Policy weights",
    src=str(weights),
    dest=f"{opt}/weights/{digest}.zvp",
    user="root",
    group=name,
    mode="644",
)

# The training line's measure of these weights by deck, beside them
# (`runs/<run>/<export>.decks.json`): `GET /catalog/taught`.
decks = weights.with_name(weights.stem + ".decks.json")
decks_file = (
    files.put(
        name="Weights' measure by deck",
        src=str(decks),
        dest=f"{opt}/weights/{digest}.decks.json",
        user="root",
        group=name,
        mode="644",
    )
    if decks.exists()
    else None
)

# The run's checkpoint (`<name>.safetensors` or legacy `<name>.pt` beside the
# weights: policy, critic, optimizer), kept by the weights' hash: the only
# copy off the training machine a next run can resume from; unread by server.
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

env = files.put(
    name="Environment",
    src=StringIO(
        "".join(
            f"{k}={v}\n"
            for k, v in {
                "ZVTES_LISTEN": f"127.0.0.1:{d.port}",
                # peer authentication over the unix socket, as the OS user
                "ZVTES_DATABASE_URL": f"postgres:///{name}?host=/var/run/postgresql",
                "ZVTES_POLICY": f"{opt}/weights/{digest}.zvp",
                **({"ZVTES_DECKS": f"{opt}/weights/{digest}.decks.json"} if decks_file else {}),
                "ZVTES_ORIGINS": d.origins,
                "ZVTES_ADMIN_SHA256": d.admin_sha256,
            }.items()
        )
    ),
    dest=f"{env_dir}/{name}.env",
    user="root",
    group=name,
    mode="640",
)

unit = files.put(
    name="Unit",
    src=render("zvtes.service.j2"),
    dest=f"/etc/systemd/system/{name}.service",
    mode="644",
)
systemd.daemon_reload(name="Reload units", _if=unit.did_change)
systemd.service(name=f"{name} running", service=f"{name}.service", running=True, enabled=True)
systemd.service(
    name=f"Restart {name}",
    service=f"{name}.service",
    restarted=True,
    _if=any_changed(server_binary, weights_file, env, unit, *([decks_file] if decks_file else [])),
)

nginx_site(
    site=name,
    domain=d.domain,
    type="proxy",
    upstream=f"http://127.0.0.1:{d.port}",
    client_max_body_size="256k",
)
