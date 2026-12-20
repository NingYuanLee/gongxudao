"""Bake the unified hand-painted announcement speech bubble into 9-slice runtime pieces.

Input:  art/derived/announcement-bubble/announcement-bubble-cutout.png
Output: assets/announcement-bubble/ (nine body slices + layout.json)

The single bubble silhouette already contains its bottom-left pointed tail and
the top-right ribbon-and-bell charm. Cuts are placed inside the flat cream
body: vertically 34% of the body height from top/bottom and horizontally 42%
from left/right, so both decorations stay entirely inside their fixed corner
tiles while the top/bottom/left/right edges and the center stretch at runtime.
Master pieces are stored at half resolution.
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from paths import ASSETS, ROOT

import cv2
import numpy as np
from PIL import Image

SOURCE = ROOT / "art" / "derived" / "announcement-bubble" / "announcement-bubble-cutout.png"
OUT = ASSETS / "announcement-bubble"
MASTER_SCALE = 0.5
ALPHA_FLOOR = 16
V_FRACTION = 0.34
H_FRACTION = 0.42


def decontaminate(rgba: np.ndarray) -> np.ndarray:
    """Replace matte-contaminated edge RGB with nearby opaque outline colour."""
    alpha = rgba[:, :, 3].astype(np.float32)
    rgb = rgba[:, :, :3].astype(np.float32)
    solid = (alpha >= 250).astype(np.float32)
    weight = cv2.GaussianBlur(solid, (0, 0), 6.0)
    colour = np.empty_like(rgb)
    for channel in range(3):
        colour[:, :, channel] = cv2.GaussianBlur(rgb[:, :, channel] * solid, (0, 0), 6.0) / np.maximum(
            weight, 1e-4
        )
    out = rgba.copy()
    semi = (alpha > 0) & (alpha < 250)
    out[:, :, :3][semi] = np.clip(colour[semi], 0, 255).round().astype(np.uint8)
    out[:, :, :3][alpha == 0] = 0
    return out


def resize_premultiplied(rgba: np.ndarray, scale: float) -> np.ndarray:
    height, width = rgba.shape[:2]
    new_size = (max(1, round(width * scale)), max(1, round(height * scale)))
    alpha = rgba[:, :, 3].astype(np.float32) / 255.0
    channels = []
    for channel in range(3):
        premultiplied = Image.fromarray(rgba[:, :, channel].astype(np.float32) * alpha)
        channels.append(np.asarray(premultiplied.resize(new_size, Image.Resampling.LANCZOS)))
    resized_alpha = np.asarray(
        Image.fromarray(rgba[:, :, 3].astype(np.float32)).resize(new_size, Image.Resampling.LANCZOS)
    )
    resized_alpha = np.clip(resized_alpha, 0, 255)
    divider = np.maximum(resized_alpha / 255.0, 1e-6)
    out = np.zeros((new_size[1], new_size[0], 4), np.uint8)
    for channel in range(3):
        out[:, :, channel] = np.clip(channels[channel] / divider, 0, 255).round().astype(np.uint8)
    out[:, :, 3] = resized_alpha.round().astype(np.uint8)
    out[:, :, :3][out[:, :, 3] == 0] = 0
    return out


def locate_cuts(mask: np.ndarray):
    ys, xs = np.where(mask)
    x0, x1, y0, y1 = int(xs.min()), int(xs.max()), int(ys.min()), int(ys.max())
    width, height = x1 - x0 + 1, y1 - y0 + 1
    top_band = mask[:, x0 + int(width * 0.35) : x0 + int(width * 0.65)]
    rows = np.where(top_band.any(axis=1))[0]
    top, bottom = int(rows.min()), int(rows.max())
    side_band = mask[y0 + int(height * 0.25) : y0 + int(height * 0.75), :]
    cols = np.where(side_band.any(axis=0))[0]
    left, right = int(cols.min()), int(cols.max())
    body_height = bottom - top + 1
    v = round(body_height * V_FRACTION)
    h = round(body_height * H_FRACTION)
    cut_l, cut_r, cut_t, cut_b = left + h, right - h, top + v, bottom - v
    for _ in range(4):
        rows = np.where(mask[:, cut_l : cut_r + 1].any(axis=1))[0]
        top, bottom = int(rows.min()), int(rows.max())
        cols = np.where(mask[cut_t : cut_b + 1, :].any(axis=0))[0]
        left, right = int(cols.min()), int(cols.max())
        body_height = bottom - top + 1
        v = round(body_height * V_FRACTION)
        h = round(body_height * H_FRACTION)
        cut_l, cut_r, cut_t, cut_b = left + h, right - h, top + v, bottom - v
    return (x0, y0, x1, y1), (left, top, right, bottom), (cut_l, cut_r, cut_t, cut_b)


def save(rgba: np.ndarray, name: str) -> tuple[int, int]:
    Image.fromarray(rgba, "RGBA").save(OUT / name, optimize=True)
    return rgba.shape[1], rgba.shape[0]


def main() -> None:
    source = np.array(Image.open(SOURCE).convert("RGBA"))
    clean = decontaminate(source)
    mask = clean[:, :, 3] > ALPHA_FLOOR
    (x0, y0, x1, y1), (left, top, right, bottom), (cut_l, cut_r, cut_t, cut_b) = locate_cuts(mask)
    cols = [x0, cut_l + 1, cut_r + 1, x1 + 1]
    rows = [y0, cut_t + 1, cut_b + 1, y1 + 1]
    if not all(0 < c < clean.shape[1] for c in cols) or not all(0 < r < clean.shape[0] for r in rows):
        raise SystemExit(f"invalid cut lines: cols={cols} rows={rows}")

    # Fixed decorations must stay in their corner tiles.
    rgb = clean[:, :, :3].astype(np.int16)
    red, green, blue = rgb[:, :, 0], rgb[:, :, 1], rgb[:, :, 2]
    charm = (clean[:, :, 3] > 64) & (red > 140) & ((red - blue) > 110) & ((red - green) > 30)
    names = [["body-top-left.png", "body-top.png", "body-top-right.png"],
             ["body-left.png", "body-center.png", "body-right.png"],
             ["body-bottom-left.png", "body-bottom.png", "body-bottom-right.png"]]
    OUT.mkdir(parents=True, exist_ok=True)
    pieces = {}
    for row in range(3):
        for col in range(3):
            cell = clean[rows[row] : rows[row + 1], cols[col] : cols[col + 1]]
            if row == 0 and col == 2:
                charm_count = int(charm[rows[row] : rows[row + 1], cols[col] : cols[col + 1]].sum())
                if charm_count < 500:
                    raise SystemExit(f"ribbon/bell charm missing from top-right tile: {charm_count}")
            elif charm[rows[row] : rows[row + 1], cols[col] : cols[col + 1]].any():
                raise SystemExit(f"ribbon/bell charm leaks into tile {row},{col}")
            pieces[names[row][col]] = save(resize_premultiplied(cell, MASTER_SCALE), names[row][col])
    if mask[bottom + 1 :, cut_l + 1 :].any():
        raise SystemExit("tail leaks beyond the bottom-left corner tile")
    tail_pixels = int(mask[bottom + 1 :, :].sum())
    if tail_pixels < 500:
        raise SystemExit("pointed tail missing below the body")

    stale = OUT / "tail.png"
    if stale.exists():
        stale.unlink()
    body_height = round((bottom - top + 1) * MASTER_SCALE)
    top_margin = round((top - y0) * MASTER_SCALE)
    layout = {"body_height": body_height, "top_margin": top_margin}
    (OUT / "layout.json").write_text(json.dumps(layout, indent=2) + "\n", encoding="utf-8")
    print(f"cutout {source.shape[1]}x{source.shape[0]} body {left},{top}-{right},{bottom} height {bottom - top + 1}")
    print(f"cuts cols={cols} rows={rows} cells:")
    for name, (w, h) in pieces.items():
        print(f"  {name}: {w}x{h}")
    print(f"layout: {layout}; charm pixels in top-right tile, tail pixels below body {tail_pixels}")


if __name__ == "__main__":
    main()
