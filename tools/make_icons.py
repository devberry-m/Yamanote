#!/usr/bin/env python3
"""make_icons.py: generates Yamanote's app icons (SVG, PNG, ICO, ICNS, desktop entry, and src/icon.rs)
from a crisp 16x16 pixel-art rounded-square badge, matching Pascal, Millennium, and Apocrypha.

Usage:
  python3 tools/make_icons.py                     # build production icons using DEFAULT_VARIANT
  python3 tools/make_icons.py --variant death-clock
  python3 tools/make_icons.py --all-variants OUT  # render all 5 options for side-by-side review
"""
import argparse
import io
import struct
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
ICONS = ROOT / "assets/icons"
NAME = "yamanote"
CELLS = 16
DEFAULT_VARIANT = "yamanote-train"

VARIANTS = {
    "yamanote-ring": {
        "title": "Yamanote Ring & Chains",
        "desc": "Glowing crimson Yamanote loop crossed by silver chains — echoes the Overclocked title emblem.",
        "colors": {
            "K": "#090407", "d": "#1E060C", "r": "#6E0B1A", "R": "#D61630", "H": "#FF4D63",
            "s": "#6B6F7A", "S": "#B8C0CC", "W": "#F4F6FA",
        },
        "grid": (
            "KKKddddddddddKKK",
            "KKddddrrrrddddKK",
            "KdddrrRRRRrrdddK",
            "dddrRRHrrHRRrdSd",
            "ddrRRrddddrRRSWd",
            "ddRRSWdddddrSWrd",
            "drRSWRddddrSWRRd",
            "drRWRddddddWRRRd",
            "drRRWddddddRWRrd",
            "drRRSrddddRWSRrd",
            "ddrWSrddddWSRRdd",
            "ddWSRRddddrRRrdd",
            "ddSdrRRHRRRrdddd",
            "KdddrrRRRRrrdddK",
            "KKddddrrrrddddKK",
            "KKKddddddddddKKK",
        ),
    },
    "death-clock": {
        "title": "Death Clock '7'",
        "desc": "Glowing crimson digital '7' survival countdown framed inside a dark COMP steel bezel.",
        "colors": {
            "K": "#0E0B10", "A": "#4C4F5C", "B": "#2B2C36", "D": "#15050A", "g": "#2E0811",
            "r": "#8A0E22", "R": "#E01B38", "H": "#FF6B7D", "W": "#FFE4E8",
        },
        "grid": (
            "KAAAAAAAAAAAAAAK",
            "ABBBBBBBBBBBBBBA",
            "ABDDDDDDDDDDDDBA",
            "ABDgrRRRRRRrgDBA",
            "ABDrRHHHHHHRrDBA",
            "ABDrRWWWWWWRrDBA",
            "ABDrRrggggHRrDBA",
            "ABDggDDDDgHRrDBA",
            "ABDDDDDDgrHRgDBA",
            "ABDDDDDDgRWRgDBA",
            "ABDDDDDgrHRgDDBA",
            "ABDDDDDgRWRgDDBA",
            "ABDDDDDgRHRgDDBA",
            "ABDDDDDDgrgDDDBA",
            "ABBBBBBBBBBBBBBA",
            "KAAAAAAAAAAAAAAK",
        ),
    },
    "crimson-comp": {
        "title": "Crimson COMP",
        "desc": "Open red-and-black handheld COMP with a glowing demon-summoning screen and lit controls.",
        "colors": {
            "K": "#0B0609", "d": "#24070E", "B": "#38353D", "S": "#6A6572",
            "r": "#7E0C1D", "R": "#D91B36", "H": "#FF5C70", "W": "#FFF0F2",
            "G": "#46E88A", "Y": "#F5C242",
        },
        "grid": (
            "KKKKKKKKKKKKKKKK",
            "KRRRRRRRRRRRRRRK",
            "KRKKKKKKKKKKKKRK",
            "KRKddddrrddddKRK",
            "KRKdddrHHrdddKRK",
            "KRKddrHWWWrddKRK",
            "KRKdddrHHrdddKRK",
            "KRKddddrrddddKRK",
            "KRKKKKKKKKKKKKRK",
            "KBBBBBBBBBBBBBBK",
            "KSSKKKKKKKKKKSSK",
            "KRKBKddddddKBKRK",
            "KRBBBKdrrddKGYRK",
            "KRKBKddddddKBKRK",
            "KRRRRRRRRRRRRRRK",
            "KKKKKKKKKKKKKKKK",
        ),
    },
    "headphones": {
        "title": "Protagonist's Headphones",
        "desc": "Iconic white-and-black headphones with glowing crimson wire coil over a deep red backdrop.",
        "colors": {
            "K": "#0D0408", "d": "#260710", "r": "#6A0C1C", "R": "#DA1B36", "H": "#FF5268",
            "b": "#1C1F2B", "B": "#3B4258", "S": "#9AA4B8", "W": "#F2F5FA",
        },
        "grid": (
            "ddddrrrrrrrrdddd",
            "ddrrrbbbbbburrdd".replace("u", "r"),
            "drrbbBBBBBBbbrrd",
            "drbbBddddddBbbdr",
            "drbBddddddddBbdr",
            "drbBddddddddBbdr",
            "dWWSbddddddbbSWd",
            "dWWSbddddddbbSWd",
            "dWWSbddddddbbSWd",
            "dWWbbddddddbbWWd",
            "dSSbbddddddbbSSd",
            "ddbbddddddddRbbd",
            "dddddddddddHRddd",
            "ddrrRRRRRRHrrddd",
            "drrddddddddddrrd",
            "dddddddddddddddd",
        ),
    },
    "lockdown-radar": {
        "title": "Tokyo Lockdown Radar",
        "desc": "Dark Tokyo Yamanote map grid with the signature yellow targeting crosshair and blue/red pin.",
        "colors": {
            "K": "#0C0D10", "G": "#1D2026", "M": "#353B45", "Y": "#E8D23B", "y": "#948422",
            "B": "#3278F2", "L": "#8EC0FF", "R": "#E5223B", "r": "#6E0C1B",
        },
        "grid": (
            "KKGMKKKyyKKKMGKK",
            "KGGMKKKYYKKKMGGK",
            "GGMKKKKYYKKKKMGG",
            "GMKKKyyYYyyKKKMG",
            "MKKKyGGYYGGyKKKM",
            "KKKyGKKLLKKGyKKK",
            "KKKyGKLLLLKGyKKK",
            "YYYYYYLBBLLYYYYY",
            "YYYYYYBRRBBYYYYY",
            "KKKyGKRRRRKGyKKK",
            "KKKyGKKrrKKGyKKK",
            "MKKKyGGYYGGyKKKM",
            "GMKKKyyYYyyKKKMG",
            "GGMKKKKYYKKKKMGG",
            "KGGMKKKYYKKKMGGK",
            "KKGMKKKyyKKKMGKK",
        ),
    },
    "yamanote-train": {
        "title": "Yamanote Line Train (Classic Green)",
        "desc": "Front-view silver Tokyo commuter train with the iconic Yamanote Line green stripe, lit headlights, and crimson LED sign.",
        "colors": {
            "K": "#090609", "d": "#1A070D", "r": "#5E0E1E", "R": "#E0223C",
            "s": "#767E8C", "S": "#BAC3D0", "W": "#F2F5FA",
            "b": "#181E2B", "B": "#293347", "c": "#4B688A", "C": "#7FA4C8",
            "g": "#4F8F24", "G": "#82D13E", "Y": "#FFE670",
        },
        "grid": (
            "dddddddddddddddd",
            "dddrrrrrrrrrrddd",
            "ddrsSSSSSSSSsrdd",
            "ddSWWWWWWWWWWSdd",
            "ddSBBbRRRRbBBSdd",
            "ddSbbCCCCCCbbSdd",
            "ddSbCcBBBBcCbSdd",
            "ddSbBBBBBBBBbSdd",
            "ddGGGGGGGGGGGGdd",
            "ddgGGGGGGGGGGgdd",
            "ddSSYWSSSSWYSSdd",
            "ddSSWWSSSSWWSSdd",
            "ddssSSSSSSSSssdd",
            "dddKKsKKKKsKKddd",
            "ddKsddddddddsKdd",
            "dKsddddddddddsKd",
        ),
    },
    "crimson-express": {
        "title": "Crimson Lockdown Express",
        "desc": "Front-view gunmetal commuter train with Overclocked crimson stripe, tinted cab glass, and blazing warm headlights.",
        "colors": {
            "K": "#070407", "d": "#19050B", "r": "#7C0D20", "R": "#DF1A37", "H": "#FF566B",
            "b": "#151720", "A": "#323644", "M": "#5A6074", "S": "#9AA2B8",
            "c": "#3A4E68", "C": "#6482A6", "Y": "#FFE46B", "W": "#FFF9E2",
        },
        "grid": (
            "KKKKKKKKKKKKKKKK",
            "KKKddddddddddKKK",
            "KKdAMSSSSSSMAdKK",
            "KKMSSSSSSSSSSMKK",
            "KKMbbbRRRRbbbMKK",
            "KKMbCCCCCCCCbMKK",
            "KKMbCccbbccCbMKK",
            "KKMbbbbbbbbbbMKK",
            "KKrRRRRRRRRRRrKK",
            "KKRHHHHHHHHHHRKK",
            "KKAAAMMMMMMAAAKK",
            "KKAAYWAAAAWYAAKK",
            "KKAAWWAAAAWWAAKK",
            "KKKbbMbbbbMbbKKK",
            "KKbSddddddddSbKK",
            "KbSddddddddddSbK",
        ),
    },
    "yamanote-profile": {
        "title": "Yamanote Viaduct & Blood Moon",
        "desc": "Side-profile Yamanote Line train with glowing windows and green stripe crossing a viaduct before a crimson moon.",
        "colors": {
            "K": "#090407", "d": "#19050B", "r": "#7A0D1E", "R": "#D91A36", "H": "#FF4F66",
            "B": "#2B2D38", "b": "#161B26", "s": "#7D8798", "S": "#C2CBD8", "W": "#F4F7FC",
            "Y": "#FFE26A", "G": "#82D13E",
        },
        "grid": (
            "KKKddddddddddKKK",
            "KKddddrrrrddddKK",
            "KdddrrRRRRrrdddK",
            "dddrRRHHHHRRrddd",
            "ddrRRHHRRHHRRrdd",
            "ddSSSSSSSSSSsddd",
            "SWWWWWWWWWWWWSdd",
            "SbbYYbbYYbbYYbSd",
            "SbbWWbbWWbbWWbSd",
            "GGGGGGGGGGGGGGWd",
            "SSSSSSSSSSSSSSYd",
            "KKKKKKKKKKKKKKKK",
            "ddBBddddddddBBdd",
            "ddBBddddddddBBdd",
            "ddBBddddddddBBdd",
            "KKBBddddddddBBKK",
        ),
    },
}


def rgba(color: str):
    return tuple(int(color[i : i + 2], 16) for i in (1, 3, 5)) + (255,)


def runs(grid):
    for y, row in enumerate(grid):
        x = 0
        while x < len(row):
            end = x
            while end < len(row) and row[end] == row[x]:
                end += 1
            yield x, y, end - x, row[x]
            x = end


def badge(variant_key: str, size: int) -> Image.Image:
    v = VARIANTS[variant_key]
    grid, colors = v["grid"], v["colors"]
    assert len(grid) == CELLS and all(len(row) == CELLS for row in grid), variant_key
    base = size if size % CELLS == 0 else 256
    cell = base // CELLS
    out = Image.new("RGBA", (base, base))
    draw = ImageDraw.Draw(out)
    for x, y, width, letter in runs(grid):
        draw.rectangle(
            (x * cell, y * cell, (x + width) * cell - 1, (y + 1) * cell - 1),
            fill=rgba(colors[letter]),
        )
    fine = base * 4
    mask = Image.new("L", (fine, fine), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, fine - 1, fine - 1), round(fine * 0.22), fill=255
    )
    out.putalpha(mask.resize((base, base), Image.Resampling.LANCZOS))
    if base != size:
        out = out.resize((size, size), Image.Resampling.LANCZOS)
    return out


def write_svg(variant_key: str, path: Path):
    v = VARIANTS[variant_key]
    shapes = [
        f'    <rect x="{x}" y="{y}" width="{w}" height="1" fill="{v["colors"][c]}"/>'
        for x, y, w, c in runs(v["grid"])
    ]
    path.write_text(
        "\n".join(
            [
                '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">',
                '  <clipPath id="round"><rect width="16" height="16" rx="3.5"/></clipPath>',
                '  <g clip-path="url(#round)" shape-rendering="crispEdges">',
                *shapes,
                "  </g>",
                "</svg>",
                "",
            ]
        ),
        "utf-8",
    )


def write_ico_exact(frames: list[Image.Image], path: Path):
    """Write a standard Windows .ico preserving exact pixel frames (32-bit BGRA DIB <256px, PNG at 256px)."""
    entries, blobs = [], []
    for im in frames:
        im_rgba = im.convert("RGBA")
        w, h = im_rgba.size
        if w >= 256:
            buf = io.BytesIO()
            im_rgba.save(buf, format="PNG", optimize=True)
            payload = buf.getvalue()
        else:
            bih = struct.pack("<IIIHHIIIIII", 40, w, h * 2, 1, 32, 0, w * h * 4, 0, 0, 0, 0)
            xor_rows, and_rows = [], []
            stride_and = ((w + 31) // 32) * 4
            px = im_rgba.load()
            for y in range(h - 1, -1, -1):
                row_bgra = bytearray()
                row_and = bytearray(stride_and)
                for x in range(w):
                    r, g, b, a = px[x, y]
                    row_bgra.extend((b, g, r, a))
                    if a == 0:
                        row_and[x >> 3] |= 0x80 >> (x & 7)
                xor_rows.append(bytes(row_bgra))
                and_rows.append(bytes(row_and))
            payload = bih + b"".join(xor_rows) + b"".join(and_rows)
        entries.append((0 if w >= 256 else w, 0 if h >= 256 else h, len(payload)))
        blobs.append(payload)

    offset = 6 + 16 * len(entries)
    out = bytearray(struct.pack("<HHH", 0, 1, len(entries)))
    for w_b, h_b, size in entries:
        out.extend(struct.pack("<BBBBHHII", w_b, h_b, 0, 0, 1, 32, size, offset))
        offset += size
    for blob in blobs:
        out.extend(blob)
    path.write_bytes(bytes(out))


def write_rust_icon(variant_key: str, path: Path):
    """Writes src/icon.rs with a 64x64 RGBA window icon built from the active 16x16 pixel grid."""
    im = badge(variant_key, 64).convert("RGBA")
    raw = im.tobytes()
    rows = []
    for i in range(0, len(raw), 16):
        chunk = ", ".join(str(b) for b in raw[i : i + 16])
        rows.append(f"    {chunk},")
    path.write_text(
        "\n".join(
            [
                "// Generated by tools/make_icons.py. Do not edit by hand.",
                "pub const SIZE: u32 = 64;",
                "#[rustfmt::skip]",
                "pub const RGBA: &[u8] = &[",
                *rows,
                "];",
                "",
            ]
        ),
        "utf-8",
    )


def build_production(variant_key: str):
    ICONS.mkdir(parents=True, exist_ok=True)
    sizes = {s: badge(variant_key, s) for s in (16, 24, 32, 48, 64, 128, 256, 512, 1024)}
    write_svg(variant_key, ICONS / f"{NAME}.svg")
    for s in (16, 32, 48, 256):
        sizes[s].save(ICONS / f"{NAME}-{s}.png", optimize=True)
    sizes[512].save(ICONS / f"{NAME}.png", optimize=True)
    write_ico_exact([sizes[s] for s in (16, 24, 32, 48, 64, 256)], ICONS / f"{NAME}.ico")
    sizes[1024].save(
        ICONS / f"{NAME}.icns",
        format="ICNS",
        append_images=[sizes[s] for s in (16, 32, 64, 128, 256, 512)],
    )
    (ICONS / f"io.github.devberry_m.{NAME}.desktop").write_text(
        "[Desktop Entry]\n"
        "Type=Application\n"
        "Name=Yamanote\n"
        "Comment=Native single-screen PC port of Shin Megami Tensei: Devil Survivor Overclocked\n"
        f"Exec={NAME}\n"
        f"Icon={NAME}\n"
        "Categories=Game;RolePlaying;\n"
        "Terminal=false\n",
        "utf-8",
    )
    write_rust_icon(variant_key, ROOT / "src/icon.rs")
    print(f"Built production icons in {ICONS} and src/icon.rs from variant '{variant_key}'")


def export_all_variants(out_dir: Path):
    out_dir.mkdir(parents=True, exist_ok=True)
    for key in VARIANTS:
        badge(key, 512).save(out_dir / f"{key}.png", optimize=True)
        # Also make a preview card showing 256px + 64px + 32px + 16px on dark & light strips
        card = Image.new("RGB", (600, 320), (18, 12, 16))
        d = ImageDraw.Draw(card)
        d.rectangle((320, 0, 600, 160), fill=(24, 24, 28))
        d.rectangle((320, 160, 600, 320), fill=(232, 232, 236))
        b256 = badge(key, 256)
        card.paste(b256, (32, 32), b256)
        for y_off in (48, 208):
            x = 352
            for sz in (64, 48, 32, 16):
                b = badge(key, sz)
                card.paste(b, (x, y_off + (64 - sz) // 2), b)
                x += sz + 18
        card.save(out_dir / f"{key}-preview.png", optimize=True)
    print(f"Exported all {len(VARIANTS)} icon variants to {out_dir}")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--variant", default=DEFAULT_VARIANT, choices=list(VARIANTS))
    p.add_argument("--all-variants", type=Path, help="Export all 5 variant PNGs and size-preview cards to DIR")
    args = p.parse_args()
    build_production(args.variant)
    if args.all_variants:
        export_all_variants(args.all_variants)


if __name__ == "__main__":
    main()
