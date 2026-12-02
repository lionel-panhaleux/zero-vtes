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

KRCG_CARD_BACKS: dict[str, str] = {
    "back_crypt": "https://static.krcg.org/card/cardbackcrypt.jpg",
    "back_library": "https://static.krcg.org/card/cardbacklibrary.jpg",
}

IMBUED_DERIVED_FRAMES = ("crypt_imbued", "lib_conviction", "lib_power")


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


def encode_card_back(key: str, url: str, dest: Path) -> tuple[str, int]:
    from PIL import Image

    raw = fetch_bytes(url)
    im = Image.open(io.BytesIO(raw)).convert("RGB")
    dest.parent.mkdir(parents=True, exist_ok=True)
    im.save(dest, format="WEBP", quality=86, method=6)
    return key, dest.stat().st_size


def generate_imbued_frames(public_dir: Path, force: bool = False) -> None:
    """Derive Imbued crypt (fiery amber + green life orb) and Imbued library
    (Conviction/Power) frames on the exact 692x990 transparent-window geometry."""
    from PIL import Image

    frames_dir = public_dir / "frames"

    crypt_dest = frames_dir / "crypt_imbued.webp"
    if force or not crypt_dest.exists():
        base = Image.open(frames_dir / "crypt_generic.webp").convert("RGBA")
        # Patch Caitiff ankh out of left marble strip using clean marble below.
        marble_patch = base.crop((0, 230, 98, 360))
        base.paste(marble_patch, (0, 95))
        w, h = base.size
        px = base.load()
        orb_cx, orb_cy, orb_r2 = 640, 936, 44 * 44
        for y in range(h):
            for x in range(w):
                r, g, b, a = px[x, y]
                if a == 0:
                    continue
                dx, dy = x - orb_cx, y - orb_cy
                if dx * dx + dy * dy <= orb_r2 and r > g + 25 and r > b + 25:
                    px[x, y] = (int(g * 0.65), min(255, int(r * 0.90)), int(b * 0.78 + 20), a)
                elif x >= 108 and not (y >= 780 and r > 135 and g > 125 and b > 120):
                    lum = (r * 0.30 + g * 0.59 + b * 0.11) / 255.0
                    nr = min(255, int(42 + lum * 215))
                    ng = min(255, int(18 + (lum ** 1.25) * 142))
                    nb = min(255, int(4 + (lum ** 1.8) * 40))
                    px[x, y] = (nr, ng, nb, a)
        base.save(crypt_dest, format="WEBP", quality=86, method=6)
        print(f"  wrote crypt_imbued.webp ({crypt_dest.stat().st_size / 1024:.1f} KB)")

    for key, src_name, tint in [
        ("lib_conviction", "lib_event.webp", (1.28, 0.78, 0.42)),
        ("lib_power", "lib_action.webp", (1.22, 0.72, 0.46)),
    ]:
        dest = frames_dir / f"{key}.webp"
        if force or not dest.exists():
            base = Image.open(frames_dir / src_name).convert("RGBA")
            w, h = base.size
            px = base.load()
            tr, tg, tb = tint
            for y in range(h):
                for x in range(w):
                    r, g, b, a = px[x, y]
                    if a == 0:
                        continue
                    # Keep left marble strip, silver bar, and light textbox.
                    if x >= 108 and not (y >= 605 and r > 170 and g > 170 and b > 170):
                        lum = (r * 0.30 + g * 0.59 + b * 0.11) / 255.0
                        nr = min(255, int((36 + lum * 195) * tr))
                        ng = min(255, int((20 + lum * 150) * tg))
                        nb = min(255, int((10 + lum * 95) * tb))
                        px[x, y] = (nr, ng, nb, a)
            base.save(dest, format="WEBP", quality=86, method=6)
            print(f"  wrote {key}.webp ({dest.stat().st_size / 1024:.1f} KB)")


def generate_frames(public_dir: Path, force: bool = False) -> None:
    frames_dir = public_dir / "frames"
    icons_dir = public_dir / "icons"
    cards_dir = public_dir / "cards"
    jobs: list[tuple[str, str, Path, tuple[int, int, int, int] | None, str]] = []

    for key, rel in PYVTES_CRYPT_FRAMES.items():
        dest = frames_dir / f"{key}.webp"
        if force or not dest.exists():
            url = PYVTES_RAW + urllib.parse.quote(rel, safe="/")
            jobs.append((key, url, dest, None, "frame"))

    for key, rel in MSE_CRYPT_FRAMES.items():
        dest = frames_dir / f"{key}.webp"
        if force or not dest.exists():
            url = MSE_RAW + urllib.parse.quote(rel, safe="/")
            jobs.append((key, url, dest, MSE_CROP_BOX, "frame"))

    for key, rel in PYVTES_LIBRARY_FRAMES.items():
        dest = frames_dir / f"{key}.webp"
        if force or not dest.exists():
            url = PYVTES_RAW + urllib.parse.quote(rel, safe="/")
            jobs.append((key, url, dest, None, "frame"))

    for key, rel in PYVTES_ICONS.items():
        dest = icons_dir / f"{key}.webp"
        if force or not dest.exists():
            url = PYVTES_RAW + urllib.parse.quote(rel, safe="/")
            jobs.append((key, url, dest, None, "icon"))

    for key, url in KRCG_CARD_BACKS.items():
        dest = cards_dir / f"{key}.webp"
        if force or not dest.exists():
            jobs.append((key, url, dest, None, "back"))

    if jobs:
        total_bytes = 0
        with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
            futs = [
                pool.submit(encode_icon, key, url, dest)
                if kind == "icon"
                else pool.submit(encode_card_back, key, url, dest)
                if kind == "back"
                else pool.submit(encode_frame, key, url, dest, crop)
                for key, url, dest, crop, kind in jobs
            ]
            for fut in concurrent.futures.as_completed(futs):
                key, size = fut.result()
                total_bytes += size
                print(f"  wrote {key}.webp ({size / 1024:.1f} KB)")
        print(f"Generated {len(jobs)} downloaded assets ({total_bytes / 1024:.1f} KB total).")

    generate_imbued_frames(public_dir, force=force)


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
    all_frames = (
        list(PYVTES_CRYPT_FRAMES)
        + list(MSE_CRYPT_FRAMES)
        + list(PYVTES_LIBRARY_FRAMES)
        + list(IMBUED_DERIVED_FRAMES)
    )
    for key in all_frames:
        if not (public_dir / "frames" / f"{key}.webp").is_file():
            missing.append(f"frames/{key}.webp")
    for key in PYVTES_ICONS:
        if not (public_dir / "icons" / f"{key}.webp").is_file():
            missing.append(f"icons/{key}.webp")
    for key in KRCG_CARD_BACKS:
        if not (public_dir / "cards" / f"{key}.webp").is_file():
            missing.append(f"cards/{key}.webp")
    if missing:
        print(f"Missing {len(missing)} web assets: {', '.join(missing[:10])}", file=sys.stderr)
        return 1
    total = len(all_frames) + len(PYVTES_ICONS) + len(KRCG_CARD_BACKS)
    print(f"OK: all {total} frame, cost-icon, and card-back WebP assets present in {public_dir}.")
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
