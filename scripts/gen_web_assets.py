#!/usr/bin/env python3
"""Generate WebP card frames, V5 cost icons, and optional cropped card art for
zvtes-web (`docs/web-ui.md` §3, §7).

Usage:
    uv run --no-project --with pillow --with numpy python3 scripts/gen_web_assets.py --frames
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
    "event": "Template/Minion/Event.png",
}

KRCG_CARD_BACKS: dict[str, str] = {
    "back_crypt": "https://static.krcg.org/card/cardbackcrypt.jpg",
    "back_library": "https://static.krcg.org/card/cardbacklibrary.jpg",
}

IMBUED_FRAMES = ("crypt_imbued", "lib_conviction", "lib_power")
V5_CREST_CLEANUP_FRAMES = (
    "crypt_brujah",
    "crypt_gangrel",
    "crypt_toreador",
    "crypt_tremere",
)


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
    """Extract authentic Imbued crypt, Conviction, and Power frames (plus the
    official Conviction starburst icon) from KRCG scans, and scrub faint old
    crest ghosts on V5 frames that receive live KRCG SVG clan overlays."""
    import numpy as np
    from PIL import Image

    frames_dir = public_dir / "frames"
    icons_dir = public_dir / "icons"

    def feather_paste(
        dst: np.ndarray,
        src_patch: np.ndarray,
        y0: int,
        x0: int,
        fy: int = 8,
        fx: int = 8,
    ) -> None:
        h, w = src_patch.shape[:2]
        wy = np.ones(h, dtype=float)
        wx = np.ones(w, dtype=float)
        if fy > 0 and h > 2 * fy:
            wy[:fy] = np.linspace(0.0, 1.0, fy)
            wy[-fy:] = np.linspace(1.0, 0.0, fy)
        if fx > 0 and w > 2 * fx:
            wx[:fx] = np.linspace(0.0, 1.0, fx)
            wx[-fx:] = np.linspace(1.0, 0.0, fx)
        alpha = (wy[:, None] * wx[None, :])[:, :, None]
        region = dst[y0 : y0 + h, x0 : x0 + w].astype(float)
        blended = region * (1.0 - alpha) + src_patch.astype(float) * alpha
        dst[y0 : y0 + h, x0 : x0 + w] = np.clip(blended, 0, 255).astype(np.uint8)

    # Scrub faint old crest outlines on V5 frames that get V5 KRCG SVG crests.
    for key in V5_CREST_CLEANUP_FRAMES:
        fp = frames_dir / f"{key}.webp"
        if fp.exists():
            im = Image.open(fp).convert("RGBA")
            arr = np.asarray(im).copy()
            patch = arr[245:375, 0:101, :3].copy()
            feather_paste(arr[:, :, :3], patch, 96, 0, fy=16, fx=0)
            Image.fromarray(arr).save(fp, format="WEBP", quality=86, method=6)

    targets = [
        frames_dir / "crypt_imbued.webp",
        frames_dir / "lib_power.webp",
        frames_dir / "lib_conviction.webp",
        icons_dir / "conviction.webp",
    ]
    if not force and all(t.exists() for t in targets):
        return

    print("  fetching official KRCG Imbued/Power/Conviction scans for authentic frames...")
    vtes = json.loads(fetch_bytes(KRCG_VTES_JSON))
    krcg_crop = (16, 17, 342, 483)

    def fetch_stack(cards: list[dict]) -> np.ndarray:
        urls = [c["url"] for c in cards if c.get("url")]
        arrs: list[np.ndarray] = []
        with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
            for raw in pool.map(fetch_bytes, urls):
                im = Image.open(io.BytesIO(raw)).convert("RGB")
                if im.size == (358, 500):
                    arrs.append(np.asarray(im, dtype=np.uint8))
        return np.stack(arrs, axis=0)

    def finalize(rgb_358: np.ndarray, ref_alpha_name: str) -> Image.Image:
        im = Image.fromarray(rgb_358).crop(krcg_crop).resize(
            FRAME_SIZE, Image.Resampling.LANCZOS
        ).convert("RGBA")
        arr = np.asarray(im).copy()
        ref_alpha = np.asarray(Image.open(frames_dir / ref_alpha_name).convert("RGBA"))[:, :, 3]
        arr[:, :, 3] = ref_alpha
        return Image.fromarray(arr)

    crypt_dest = frames_dir / "crypt_imbued.webp"
    if force or not crypt_dest.exists():
        imb_s = fetch_stack([c for c in vtes if "Imbued" in c.get("types", [])])
        med = np.median(imb_s, axis=0).astype(np.uint8)
        orig_med = med.copy()
        # Clean title strokes (y=19..52) via smoothed vertical flame gradient.
        top_edge = np.percentile(imb_s[:, 17:20, 18:328], 25, axis=(0, 1))
        bot_edge = np.median(imb_s[:, 52:56, 18:328], axis=(0, 1))
        k = np.ones(15) / 15.0
        for ch in range(3):
            top_edge[:, ch] = np.convolve(np.pad(top_edge[:, ch], 7, mode="edge"), k, mode="valid")
            bot_edge[:, ch] = np.convolve(np.pad(bot_edge[:, ch], 7, mode="edge"), k, mode="valid")
        title_fill = np.zeros((34, 310, 3), dtype=float)
        for i in range(34):
            t = i / 33.0
            title_fill[i] = top_edge * (1.0 - t) + bot_edge * t
        feather_paste(med, title_fill, 19, 18, fy=4, fx=10)
        # Clean creed/virtue spots while keeping the dark bottom fade.
        marble_mid = med[122:266, 16:61].copy()
        feather_paste(med, marble_mid[:70], 48, 16, fy=10, fx=0)
        bot_marble = marble_mid[:138].astype(float)
        for i in range(138):
            fade = max(0.08, 1.0 - max(0.0, (i - 35) / 102.0) ** 1.35)
            bot_marble[i] *= fade
        feather_paste(med, bot_marble, 328, 16, fy=14, fx=0)
        feather_paste(med, med[44:112, 64:128][:, ::-1], 44, 278, fy=10, fx=14)
        feather_paste(med, med[60:74, 324:342], 74, 324, fy=3, fx=3)
        med[368:394, 66:90] = med[368:394, 92:116]
        p92 = np.percentile(imb_s, 92, axis=0).astype(np.uint8)
        for y in range(397, 462):
            med[y, 72:334] = np.percentile(p92[y, 74:300], 65, axis=0).astype(np.uint8)
        med[394:397, 69:335] = p92[394:397, 69:335]
        med[462:466, 69:305] = np.percentile(imb_s[:, 462:466, 69:305], 25, axis=0).astype(np.uint8)
        med[466:484, 64:343] = (8, 7, 8)
        orb_cx, orb_cy = 322, 455
        for y in range(436, 475):
            for x in range(303, 342):
                dx, dy = x - orb_cx, y - orb_cy
                r = (dx * dx + dy * dy) ** 0.5
                if r <= 18.0:
                    if r <= 15.5:
                        hx, hy = (dx + 4.5) / 16.0, (dy + 5.5) / 16.0
                        hr = min(1.0, (hx * hx + hy * hy) ** 0.5)
                        if hr < 0.45:
                            k = hr / 0.45
                            col = (70 * (1 - k) + 20 * k, 212 * (1 - k) + 158 * k, 134 * (1 - k) + 86 * k)
                        else:
                            k = (hr - 0.45) / 0.55
                            col = (20 * (1 - k) + 6 * k, 158 * (1 - k) + 82 * k, 86 * (1 - k) + 42 * k)
                        if r > 13.0:
                            blend = (r - 13.0) / 2.5
                            orig = orig_med[y, x].astype(float)
                            col = tuple(col[i] * (1 - blend) + orig[i] * blend for i in range(3))
                        med[y, x] = np.clip(col, 0, 255).astype(np.uint8)
                    else:
                        med[y, x] = orig_med[y, x]
        finalize(med, "crypt_generic.webp").save(crypt_dest, format="WEBP", quality=86, method=6)
        print(f"  wrote crypt_imbued.webp ({crypt_dest.stat().st_size / 1024:.1f} KB)")

    power_dest = frames_dir / "lib_power.webp"
    if force or not power_dest.exists():
        pow_s = fetch_stack([c for c in vtes if "Power" in c.get("types", [])])
        pmed = np.median(pow_s, axis=0).astype(np.uint8)
        pp92 = np.percentile(pow_s, 92, axis=0).astype(np.uint8)
        feather_paste(pmed, pmed[17:54, 152:312], 17, 18, fy=4, fx=10)
        feather_paste(pmed, pmed[17:56, 238:290][:, ::-1], 17, 290, fy=4, fx=10)
        pmarble = pmed[286:430, 16:61].copy()
        feather_paste(pmed, pmarble[:112], 66, 16, fy=10, fx=0)
        feather_paste(pmed, pmarble[:74], 204, 16, fy=10, fx=0)
        tb = pp92[310:464, 76:334].astype(float)
        for x in range(tb.shape[1]):
            top_p = np.percentile(tb[:45, x], 72, axis=0)
            mid_p = np.percentile(tb[45:110, x], 72, axis=0)
            bot_p = np.percentile(tb[110:, x], 72, axis=0)
            for y in range(tb.shape[0]):
                t = y / (tb.shape[0] - 1)
                tb[y, x] = (
                    (top_p * (1 - 2 * t) + mid_p * (2 * t))
                    if t < 0.5
                    else (mid_p * (2 - 2 * t) + bot_p * (2 * t - 1))
                )
        pmed[310:464, 76:334] = np.clip(tb, 0, 255).astype(np.uint8)
        for y in range(465, 483):
            t = (y - 465) / 18.0
            pmed[y, 64:342] = np.clip(
                pmed[463, 64:342] * (0.45 * (1 - t) + 0.15 * t), 0, 255
            ).astype(np.uint8)
        finalize(pmed, "lib_action.webp").save(power_dest, format="WEBP", quality=86, method=6)
        print(f"  wrote lib_power.webp ({power_dest.stat().st_size / 1024:.1f} KB)")

    conv_dest = frames_dir / "lib_conviction.webp"
    conv_icon_dest = icons_dir / "conviction.webp"
    if force or not conv_dest.exists() or not conv_icon_dest.exists():
        conv_s = fetch_stack([c for c in vtes if "Conviction" in c.get("types", [])])
        cmed = np.median(conv_s, axis=0).astype(np.uint8)
        cmax = np.max(conv_s, axis=0).astype(np.uint8)
        if force or not conv_icon_dest.exists():
            # Extract official white Conviction starburst from scan (y=78..111).
            sb = cmed[78:111, 22:60]
            lum = 0.30 * sb[:, :, 0] + 0.59 * sb[:, :, 1] + 0.11 * sb[:, :, 2]
            alpha = np.clip((lum - 155.0) / 75.0 * 255.0, 0, 255).astype(np.uint8)
            ys, xs = np.where(alpha > 40)
            y0, y1 = max(0, int(ys.min()) - 2), min(alpha.shape[0], int(ys.max()) + 3)
            x0, x1 = max(0, int(xs.min()) - 2), min(alpha.shape[1], int(xs.max()) + 3)
            crop = alpha[y0:y1, x0:x1]
            side = max(crop.shape[0], crop.shape[1])
            rgba = np.zeros((side, side, 4), dtype=np.uint8)
            oy = (side - crop.shape[0]) // 2
            ox = (side - crop.shape[1]) // 2
            rgba[:, :, :3] = 255
            rgba[oy : oy + crop.shape[0], ox : ox + crop.shape[1], 3] = crop
            icons_dir.mkdir(parents=True, exist_ok=True)
            Image.fromarray(rgba).resize(
                (side * 3, side * 3), Image.Resampling.LANCZOS
            ).save(conv_icon_dest, format="WEBP", quality=92, method=6)
            print(f"  wrote conviction.webp ({conv_icon_dest.stat().st_size / 1024:.1f} KB)")
        if force or not conv_dest.exists():
            rust = cmed[287:309, 68:338].copy()
            rust_band = np.concatenate([rust, rust[::-1][:14]], axis=0)
            feather_paste(cmed, rust_band[:36, :252], 17, 18, fy=4, fx=10)
            feather_paste(cmed, rust_band[:36, 170:224], 17, 288, fy=4, fx=10)
            cmarble = cmed[162:250, 16:63].copy()
            feather_paste(cmed, cmarble[:76], 70, 16, fy=10, fx=0)
            ctb = cmax[310:464, 76:334].astype(float)
            for x in range(ctb.shape[1]):
                top_p = np.percentile(ctb[:45, x], 78, axis=0)
                mid_p = np.percentile(ctb[45:110, x], 78, axis=0)
                bot_p = np.percentile(ctb[110:, x], 78, axis=0)
                for y in range(ctb.shape[0]):
                    t = y / (ctb.shape[0] - 1)
                    ctb[y, x] = (
                        (top_p * (1 - 2 * t) + mid_p * (2 * t))
                        if t < 0.5
                        else (mid_p * (2 - 2 * t) + bot_p * (2 * t - 1))
                    )
            cmed[310:464, 76:334] = np.clip(ctb, 0, 255).astype(np.uint8)
            for y in range(465, 483):
                t = (y - 465) / 18.0
                cmed[y, 64:342] = np.clip(
                    cmed[463, 64:342] * (0.45 * (1 - t) + 0.15 * t), 0, 255
                ).astype(np.uint8)
            finalize(cmed, "lib_event.webp").save(conv_dest, format="WEBP", quality=86, method=6)
            print(f"  wrote lib_conviction.webp ({conv_dest.stat().st_size / 1024:.1f} KB)")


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
        + list(IMBUED_FRAMES)
    )
    for key in all_frames:
        if not (public_dir / "frames" / f"{key}.webp").is_file():
            missing.append(f"frames/{key}.webp")
    for key in [*PYVTES_ICONS, "conviction"]:
        if not (public_dir / "icons" / f"{key}.webp").is_file():
            missing.append(f"icons/{key}.webp")
    for key in KRCG_CARD_BACKS:
        if not (public_dir / "cards" / f"{key}.webp").is_file():
            missing.append(f"cards/{key}.webp")
    if missing:
        print(f"Missing {len(missing)} web assets: {', '.join(missing[:10])}", file=sys.stderr)
        return 1
    total = len(all_frames) + len(PYVTES_ICONS) + 1 + len(KRCG_CARD_BACKS)
    print(f"OK: all {total} frame, icon, and card-back WebP assets present in {public_dir}.")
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
