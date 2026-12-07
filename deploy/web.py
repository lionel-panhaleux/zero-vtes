"""Zero VTES (`zvtes-web`) static SPA served on frankfurt at zero.krcg.org:
packs locally built web/dist/ into a deterministic tarball, syncs it into
/var/www/zero when the digest changes, and configures an nginx SPA site with
TLS (server-setup's `nginx_site`).

    mise run deploy-web

The domain must resolve to the box first: the certificate is HTTP-01.
"""

import gzip
import hashlib
import tarfile
from io import BytesIO, StringIO
from pathlib import Path

from pyinfra import host
from pyinfra.context import ctx_host
from pyinfra.facts.files import File
from pyinfra.facts.server import Command
from pyinfra.operations import apt, files, server
from server_setup import nginx_site

HERE = Path(__file__).resolve().parent
DIST = HERE.parent / "web" / "dist"
SITE = "zero"
DOMAIN = "zero.krcg.org"
ROOT = f"/var/www/{SITE}"
STATE_DIR = f"/opt/{SITE}"


def build_bundle(dist: Path = DIST) -> tuple[bytes, str]:
    if not (dist / "index.html").is_file():
        raise FileNotFoundError(
            f"{dist} is missing index.html — run `mise run web-build` first"
        )
    entries = sorted(
        p
        for p in dist.rglob("*")
        if p.is_file() and not p.is_symlink() and p.name != ".DS_Store"
    )
    buf = BytesIO()
    with gzip.GzipFile(filename="", mode="wb", fileobj=buf, mtime=0) as gz:
        with tarfile.open(fileobj=gz, mode="w") as tar:
            for path in entries:
                rel = path.relative_to(dist).as_posix()
                data = path.read_bytes()
                info = tarfile.TarInfo(name=rel)
                info.size = len(data)
                info.mode = 0o644
                info.mtime = 0
                info.uid = 0
                info.gid = 0
                info.uname = ""
                info.gname = ""
                tar.addfile(info, BytesIO(data))
    bundle = buf.getvalue()
    return bundle, hashlib.sha256(bundle).hexdigest()


def deploy_web(dist: Path = DIST) -> None:
    bundle, digest = build_bundle(dist)

    # No package-list refresh: server-setup keeps the lists, and a third-party
    # repository mid-sync (Grafana's) fails an update.
    apt.packages(name="rsync", packages=["rsync"])
    files.directory(
        name="State dir", path=STATE_DIR, user="root", group="root", mode="755"
    )
    files.directory(
        name="Site root", path=ROOT, user="root", group="www-data", mode="755"
    )

    built = (
        host.get_fact(Command, f"cat {STATE_DIR}/built 2>/dev/null || true") or ""
    ).strip()
    has_index = bool(host.get_fact(File, path=f"{ROOT}/index.html"))

    if built != digest or not has_index:
        # Content-addressed archive path avoids pyinfra's --diff UTF-8 decode on existing binaries.
        archive = f"/tmp/{SITE}-{digest}.tar.gz"
        files.put(
            name="Upload site bundle",
            src=BytesIO(bundle),
            dest=archive,
            user="root",
            group="root",
            mode="600",
        )
        # Deterministic mtime=0 tar entries need --checksum and --no-times so
        # same-size index.html rebuilds update and rotate nginx's ETag.
        server.shell(
            name="Sync site root",
            commands=[
                f"stage=$(mktemp -d /tmp/{SITE}-stage.XXXXXX)"
                f" && trap 'rm -rf \"$stage\" {archive}' EXIT"
                f" && tar -xzmf {archive} -C \"$stage\""
                f" && rsync -a --no-times --checksum --delete --chown=root:www-data --chmod=D755,F644 \"$stage/\" {ROOT}/",
            ],
        )
        files.put(
            name="Record deployed build digest",
            src=StringIO(f"{digest}\n"),
            dest=f"{STATE_DIR}/built",
            user="root",
            group="root",
            mode="644",
        )

    nginx_site(site=SITE, domain=DOMAIN, type="spa", root=ROOT)


if ctx_host.isset():
    deploy_web()
