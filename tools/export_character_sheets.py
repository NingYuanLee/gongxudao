"""按现有角色图层顺序打包静态工作副本。仅写衍生目录，不改原图、图集或打包资源。"""
from pathlib import Path
import shutil
import subprocess
from xml.etree import ElementTree as ET
from zipfile import ZipFile, ZIP_STORED

import cv2
import numpy as np
from paths import ROOT, ASSETS
from rear_leg_rig import standing_world
from refined_grounded_limbs import RefinedGroundedLimbs

TEMP = ROOT / "target" / "character-sheets"
OUT = ROOT / "art" / "derived" / "character"
LAYERS = {"tail": "尾巴", "body": "身体与衣饰", "ear-left": "画面左耳",
          "ear-right": "画面右耳", "face": "脸与眼睛"}
MOODS = ["平静", "喜", "怒", "哀", "乐", "惊", "恐", "悲"]
SHEETS = ["expressions", "faces", "heads", "layers", "controls",
          *("regions-" + name for name in LAYERS)]


def pixels(file):
    img = cv2.imread(str(file), cv2.IMREAD_UNCHANGED)
    if img is None or img.shape != (448, 448, 4):
        raise ValueError(f"Invalid layer: {file}")
    img = img.astype(np.float32)
    img[:, :, :3] *= img[:, :, 3:] / 255
    return img


def archive():
    image = ET.Element("image", w="448", h="448", name="序仔", version="0.0.3")
    stack = ET.SubElement(image, "stack")
    worst = 0.
    dest = TEMP / "character.ora"
    with ZipFile(dest, "w", ZIP_STORED) as ora:
        ora.writestr("mimetype", "image/openraster")
        ora.write(TEMP / "mergedimage.png", "mergedimage.png")
        ora.write(TEMP / "thumbnail.png", "Thumbnails/thumbnail.png")
        for i in range(40):
            name = f"区域 {i:02}" if i <= 32 else f"正面 · {MOODS[i - 32]}"
            if i == 0:
                name += " · 平静"
            group = ET.SubElement(stack, "stack", name=name,
                                  visibility="visible" if i == 0 else "hidden")
            combined = np.zeros((448, 448, 4), np.float32)
            for key, label in LAYERS.items():
                file = TEMP / f"{i:02}-{key}.png"
                layer = pixels(file)
                combined = layer + combined * (1 - layer[:, :, 3:] / 255)
                src = f"data/{file.name}"
                ora.write(file, src)
                # OpenRaster lists the topmost layer first.
                group.insert(0, ET.Element("layer", name=label, src=src, x="0", y="0"))
            error = float(np.abs(combined - pixels(TEMP / f"{i:02}-full.png")).max())
            if error > 3:
                raise ValueError(f"Layer mismatch in {name}: {error}")
            worst = max(worst, error)
        ora.writestr("stack.xml", ET.tostring(image, encoding="utf-8", xml_declaration=True))
    with ZipFile(dest) as ora:
        if ora.testzip() or len(ET.fromstring(ora.read("stack.xml")).findall(".//layer")) != 200:
            raise ValueError("Invalid OpenRaster archive")
    print(f"40 poses, 200 layers, peak premultiplied channel error {worst:.3f}/255")


def rear_keys():
    # Reuse the bake-time rig at five static instants, without rebaking a strip.
    standing = standing_world(cv2.imread(str(ASSETS / "direct-down-body.png"), -1))
    rig = RefinedGroundedLimbs(standing)
    sheet = np.hstack([rig.support, *(rig.near_at(t) for t in (0., .30, .52, .78, 1.))])
    sheet[:, :, :3] *= 255 / np.maximum(sheet[:, :, 3:], 1)
    if not cv2.imwrite(str(TEMP / "hind-legs.png"), sheet.clip(0, 255).round().astype(np.uint8)):
        raise OSError("Unable to write hind-leg sheet")


def main():
    cargo = shutil.which("cargo") or str(Path.home() / ".cargo/bin/cargo.exe")
    subprocess.run([cargo, "test", "--locked", "export_character_sheets", "--", "--ignored"],
                   cwd=ROOT, check=True)
    archive()
    rear_keys()
    OUT.mkdir(parents=True, exist_ok=True)
    for name in ["character.ora", "hind-legs.png", *(f"{key}.png" for key in SHEETS)]:
        shutil.copyfile(TEMP / name, OUT / name)


if __name__ == "__main__":
    main()
