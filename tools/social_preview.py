#!/usr/bin/env python3
"""Render the 1280x640 GitHub social preview card in Pascal / Millennium / Apocrypha's layout.

Usage: python3 tools/social_preview.py [font-directory] [output-png]
The font directory must contain BarlowSemiCondensed-Medium.ttf and BarlowSemiCondensed-SemiBold.ttf.
"""
import argparse
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
from make_icons import DEFAULT_VARIANT, badge

DEFAULT_FONTS = ROOT / "assets/fonts"


def render(fonts: Path, variant: str = DEFAULT_VARIANT) -> Image.Image:
    def font(size: int, weight: str = "Medium") -> ImageFont.FreeTypeFont:
        fam = fonts / f"BarlowSemiCondensed-{weight}.ttf"
        if fam.is_file():
            return ImageFont.truetype(str(fam), size)
        return ImageFont.truetype(str(ROOT / "assets/fonts" / f"BarlowCondensed-{weight}.ttf"), size)

    width, height = 1280, 640
    card = Image.new("RGB", (width, height), "#12080C")
    draw = ImageDraw.Draw(card)
    for x in range(0, width, 32):
        draw.line((x, 0, x, height), fill="#29111A")
    for y in range(0, height, 32):
        draw.line((0, y, width, y), fill="#29111A")
    draw.rounded_rectangle((28, 28, width - 29, height - 29), radius=24, outline="#6B1E2E", width=2)

    # 352x352 = 22 pixels per cell, framed by a thin steel rim over the dark grid.
    icon = badge(variant, 352)
    draw.rounded_rectangle((106, 142, 461, 497), radius=79, fill="#6C7585")
    card.paste(icon, (108, 144), icon)

    draw.text((520, 134), "Yamanote", font=font(146, "SemiBold"), fill="#FFFFFF")
    draw.rectangle((528, 314, 632, 320), fill="#82D13E")
    draw.multiline_text(
        (528, 346),
        "Native port of Devil Survivor Overclocked (3DS)\nWindows · Linux · Single-Screen 16:9",
        font=font(36, "Medium"),
        fill="#ECEFF6",
        spacing=12,
    )
    draw.text((528, 468), "github.com/devberry-m/Yamanote", font=font(26, "Medium"), fill="#9BE063")
    return card


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fonts", nargs="?", type=Path, default=DEFAULT_FONTS)
    parser.add_argument("out", nargs="?", type=Path, default=ROOT / "work/store/github-social-preview.png")
    parser.add_argument("--variant", default=DEFAULT_VARIANT)
    args = parser.parse_args()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    render(args.fonts, args.variant).save(args.out, optimize=True)
    print(f"Wrote {args.out}")


if __name__ == "__main__":
    main()
