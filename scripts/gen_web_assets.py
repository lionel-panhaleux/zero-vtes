#!/usr/bin/env python3
"""Generate WebP card frames, V5 cost icons, and optional cropped card art for
zvtes-web (`docs/web-ui.md` §3, §7).

Usage:
    uv run --no-project --with pillow python3 scripts/gen_web_assets.py --frames
    uv run --no-project --with pillow python3 scripts/gen_web_assets.py --check
    uv run --no-project --with pillow python3 scripts/gen_web_assets.py --art --out-dir /tmp/krcg-art
"""
from __future__ import annotations

import argparse
import concurrent.futures
import io
import json
import sys
import urllib.parse
import urllib.request
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_PUBLIC_DIR = REPO_ROOT / "web" / "public"

PYVTES_RAW = "https://gitlab.com/vandal1/pyvtesmaker/-/raw/main/"
MSE_RAW = "https://raw.githubusercontent.com/Linnefer/VTES-MSE/main/VTES-fullart.mse-style/"
KRCG_VTES_JSON = "https://static.krcg.org/data/v5/vtes.json"

FRAME_SIZE = (692, 990)
# VTES-MSE 2020_Crypt_*.png templates are 819x1114 with print bleed around the
# 692x990 card face; cropping at (64, 62) aligns their art window with pyvtesmaker.
MSE_CROP_BOX = (64, 62, 64 + FRAME_SIZE[0], 62 + FRAME_SIZE[1])

# Layer 0 art-box crops on standard 358x500 static.krcg.org/card/*.jpg scans.
CRYPT_ART_BOX = (73, 57, 73 + 258, 57 + 324)
LIBRARY_ART_BOX = (74, 57, 74 + 258, 57 + 224)

PYVTES_CRYPT_FRAMES: dict[str, str] = {
    "crypt_banu_haqim": "Template/Classic Vampire/AltBanuHaquimFrame.png",
    "crypt_brujah": "Template/Classic Vampire/AltBrujahFrame.png",
    "crypt_generic": "Template/Classic Vampire/AltClanFrame.png",
    "crypt_gangrel": "Template/Classic Vampire/AltGangrelFrame.png",
    "crypt_hecata": "Template/Classic Vampire/AltHecataFrame.png",
    "crypt_lasombra": "Template/Classic Vampire/AltLasombraFrame.png",
    "crypt_malkavian": "Template/Classic Vampire/AltMalkavianFrame.png",
    "crypt_ministry": "Template/Classic Vampire/AltMinistryFrame.png",
    "crypt_nosferatu": "Template/Classic Vampire/AltNosferatuFrame.png",
    "crypt_ravnos": "Template/Classic Vampire/AltRavnosFrame.png",
    "crypt_salubri": "Template/Classic Vampire/AltSalubriFrame.png",
    "crypt_toreador": "Template/Classic Vampire/AltToreadorFrame.png",
    "crypt_tremere": "Template/Classic Vampire/AltTremereFrame.png",
    "crypt_tzimisce": "Template/Classic Vampire/AltTzimisceFrame.png",
    "crypt_ventrue": "Template/Classic Vampire/AltVentrueFrame.png",
}

MSE_CRYPT_FRAMES: dict[str, str] = {
    "crypt_abomination": "2020_Crypt_Abomination.png",
    "crypt_ahrimane": "2020_Crypt_Ahrimane.png",
    "crypt_akunanse": "2020_Crypt_Akunanse.png",
    "crypt_baali": "2020_Crypt_Baali.png",
    "crypt_blood_brother": "2020_Crypt_Blood Brother.png",
    "crypt_brujah_antitribu": "2020_Crypt_BrujahAntitribu.png",
    "crypt_caitiff": "2020_Crypt_Caitiff.png",
    "crypt_daughter_of_cacophony": "2020_Crypt_DaughterofCacophony.png",
    "crypt_gangrel_antitribu": "2020_Crypt_GangrelAntitribu.png",
    "crypt_gargoyle": "2020_Crypt_Gargoyle.png",
    "crypt_giovanni": "2020_Crypt_Giovanni.png",
    "crypt_guruhi": "2020_Crypt_Guruhi.png",
    "crypt_harbinger_of_skulls": "2020_Crypt_HarbingerofSkulls.png",
    "crypt_ishtarri": "2020_Crypt_Ishtarri.png",
    "crypt_kiasyd": "2020_Crypt_Kiasyd.png",
    "crypt_malkavian_antitribu": "2020_Crypt_MalkavianAntitribu.png",
    "crypt_nagaraja": "2020_Crypt_Nagaraja.png",
    "crypt_nosferatu_antitribu": "2020_Crypt_NosferatuAntitribu.png",
    "crypt_osebo": "2020_Crypt_Osebo.png",
    "crypt_pander": "2020_Crypt_Pander.png",
    "crypt_salubri_antitribu": "2020_Crypt_SalubriAntitribu.png",
    "crypt_samedi": "2020_Crypt_Samedi.png",
    "crypt_toreador_antitribu": "2020_Crypt_ToreadorAntitribu.png",
    "crypt_tremere_antitribu": "2020_Crypt_TremereAntitribu.png",
    "crypt_true_brujah": "2020_Crypt_TrueBrujah.png",
    "crypt_ventrue_antitribu": "2020_Crypt_VentrueAntitribu.png",
}

PYVTES_LIBRARY_FRAMES: dict[str, str] = {
    "lib_action": "Template/Classic Minion/AltActionFrame.png",
    "lib_action_ally": "Template/Classic Minion/AltActionAllyFrame.png",
    "lib_action_combat": "Template/Classic Minion/AltActionCombatFrame.png",
    "lib_action_modifier": "Template/Classic Minion/AltModifierFrame.png",
    "lib_action_modifier_ally": "Template/Classic Minion/AltModifierAllyFrame.png",
    "lib_action_modifier_combat": "Template/Classic Minion/AltModifierCombatFrame.png",
    "lib_action_modifier_reaction": "Template/Classic Minion/AltModifierReactionFrame.png",
    "lib_action_reaction": "Template/Classic Minion/AltActionReactionFrame.png",
    "lib_action_retainer": "Template/Classic Minion/AltActionRetainerFrame.png",
    "lib_ally": "Template/Classic Minion/AltAllyFrame.png",
    "lib_combat": "Template/Classic Minion/AltCombatFrame.png",
    "lib_combat_equipment": "Template/Classic Minion/AltCombatEquipmentFrame.png",
    "lib_combat_reaction": "Template/Classic Minion/AltCombatReactionFrame.png",
    "lib_combat_retainer": "Template/Classic Minion/AltCombatRetainerFrame.png",
    "lib_equipment": "Template/Classic Minion/AltEquipmentFrame.png",
    "lib_event": "Template/Classic Minion/AltEventFrame.png",
    "lib_master": "Template/Classic Minion/AltMasterFrame.png",
    "lib_political_action": "Template/Classic Minion/AltPoliticalFrame.png",
    "lib_reaction": "Template/Classic Minion/AltReactionFrame.png",
    "lib_reaction_retainer": "Template/Classic Minion/AltReactionRetainerFrame.png",
    "lib_retainer": "Template/Classic Minion/AltRetainerFrame.png",
}

PYVTES_ICONS: dict[str, str] = {
    "blood": "Template/Minion/Blood.png",
    "pool": "Template/Minion/Pool.png",
}


def fetch_bytes(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "zero-vtes-asset-gen/1.0"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        return resp.read()


def encode_frame(
    key: str,
    url: str,
    dest: Path,
    crop_box: tuple[int, int, int, int] | None = None,
) -> tuple[str, int]:
    from PIL import Image

    raw = fetch_bytes(url)
    im = Image.open(io.BytesIO(raw)).convert("RGBA")
    if crop_box is not None:
        im = im.crop(crop_box)
    if im.size != FRAME_SIZE:
        im = im.resize(FRAME_SIZE, Image.Resampling.LANCZOS)
    dest.parent.mkdir(parents=True, exist_ok=True)
    im.save(dest, format="WEBP", quality=86, method=6)
    return key, dest.stat().st_size


def encode_icon(key: str, url: str, dest: Path) -> tuple[str, int]:
    from PIL import Image

    raw = fetch_bytes(url)
    im = Image.open(io.BytesIO(raw)).convert("RGBA")
    bbox = im.getbbox()
    if bbox:
        im = im.crop(bbox)
    dest.parent.mkdir(parents=True, exist_ok=True)
    im.save(dest, format="WEBP", quality=92, method=6)
    return key, dest.stat().st_size


def generate_frames(public_dir: Path, force: bool = False) -> None:
    frames_dir = public_dir / "frames"
    icons_dir = public_dir / "icons"
    jobs: list[tuple[str, str, Path, tuple[int, int, int, int] | None, bool]] = []

    for key, rel in PYVTES_CRYPT_FRAMES.items():
        dest = frames_dir / f"{key}.webp"
        if force or not dest.exists():
            url = PYVTES_RAW + urllib.parse.quote(rel, safe="/")
            jobs.append((key, url, dest, None, False))

    for key, rel in MSE_CRYPT_FRAMES.items():
        dest = frames_dir / f"{key}.webp"
        if force or not dest.exists():
            url = MSE_RAW + urllib.parse.quote(rel, safe="/")
            jobs.append((key, url, dest, MSE_CROP_BOX, False))

    for key, rel in PYVTES_LIBRARY_FRAMES.items():
        dest = frames_dir / f"{key}.webp"
        if force or not dest.exists():
            url = PYVTES_RAW + urllib.parse.quote(rel, safe="/")
            jobs.append((key, url, dest, None, False))

    for key, rel in PYVTES_ICONS.items():
        dest = icons_dir / f"{key}.webp"
        if force or not dest.exists():
            url = PYVTES_RAW + urllib.parse.quote(rel, safe="/")
            jobs.append((key, url, dest, None, True))

    if not jobs:
        print("All frames and icons already present.")
        return

    total_bytes = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        futs = [
            pool.submit(encode_icon, key, url, dest)
            if is_icon
            else pool.submit(encode_frame, key, url, dest, crop)
            for key, url, dest, crop, is_icon in jobs
        ]
        for fut in concurrent.futures.as_completed(futs):
            key, size = fut.result()
            total_bytes += size
            print(f"  wrote {key}.webp ({size / 1024:.1f} KB)")

    print(f"Generated {len(jobs)} assets ({total_bytes / 1024:.1f} KB total).")


def generate_art(out_dir: Path, limit: int | None = None, force: bool = False) -> None:
    from PIL import Image

    cards = json.loads(fetch_bytes(KRCG_VTES_JSON))
    if limit is not None:
        cards = cards[:limit]
    out_dir.mkdir(parents=True, exist_ok=True)

    def crop_one(card: dict) -> tuple[int, int] | None:
        url = card.get("url")
        if not url:
            return None
        dest = out_dir / f"{card['id']}.webp"
        if dest.exists() and not force:
            return None
        im = Image.open(io.BytesIO(fetch_bytes(url))).convert("RGB")
        box = CRYPT_ART_BOX if card["kind"] == "Crypt" else LIBRARY_ART_BOX
        if im.size != (358, 500):
            sx, sy = im.size[0] / 358.0, im.size[1] / 500.0
            box = (
                int(round(box[0] * sx)),
                int(round(box[1] * sy)),
                int(round(box[2] * sx)),
                int(round(box[3] * sy)),
            )
        cropped = im.crop(box)
        cropped.save(dest, format="WEBP", quality=82, method=6)
        return card["id"], dest.stat().st_size

    count = 0
    total_bytes = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=12) as pool:
        for res in pool.map(crop_one, cards):
            if res is not None:
                count += 1
                total_bytes += res[1]
    print(f"Generated {count} cropped art files ({total_bytes / 1024:.1f} KB).")


def check_frames(public_dir: Path) -> int:
    missing: list[str] = []
    for key in (
        list(PYVTES_CRYPT_FRAMES)
        + list(MSE_CRYPT_FRAMES)
        + list(PYVTES_LIBRARY_FRAMES)
    ):
        if not (public_dir / "frames" / f"{key}.webp").is_file():
            missing.append(f"frames/{key}.webp")
    for key in PYVTES_ICONS:
        if not (public_dir / "icons" / f"{key}.webp").is_file():
            missing.append(f"icons/{key}.webp")
    if missing:
        print(f"Missing {len(missing)} web assets: {', '.join(missing[:10])}", file=sys.stderr)
        return 1
    total = len(PYVTES_CRYPT_FRAMES) + len(MSE_CRYPT_FRAMES) + len(PYVTES_LIBRARY_FRAMES) + len(PYVTES_ICONS)
    print(f"OK: all {total} frame and cost-icon WebP assets present in {public_dir}.")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--frames", action="store_true", help="Download and build frame/icon WebP assets")
    parser.add_argument("--art", action="store_true", help="Download and build cropped card art WebP dataset")
    parser.add_argument("--check", action="store_true", help="Verify all required frame/icon assets exist")
    parser.add_argument("--force", action="store_true", help="Overwrite existing files")
    parser.add_argument("--limit", type=int, default=None, help="Limit number of art cards (for testing)")
    parser.add_argument("--out-dir", type=Path, default=DEFAULT_PUBLIC_DIR, help="Output directory")
    args = parser.parse_args()

    if args.frames:
        generate_frames(args.out_dir, force=args.force)
    if args.art:
        generate_art(args.out_dir / "art", limit=args.limit, force=args.force)
    if args.check or (not args.frames and not args.art):
        return check_frames(args.out_dir)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
