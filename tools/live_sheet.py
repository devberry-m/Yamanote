#!/usr/bin/env python3
"""Puts the pictures of a window test on one sheet: tools/live_sheet.py NAME [WIDTH_EACH] writes work/live/NAME/sheet.png"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw

d = Path(__file__).resolve().parent.parent / 'work/live' / sys.argv[1]; w = int(sys.argv[2]) if len(sys.argv) > 2 else 480
fs = sorted((d / 'captures').glob('window-*.bmp'), key=lambda f: int(f.stem[7:])); cols = 4; ims = []
for f in fs:
    im = Image.open(f).convert('RGB'); im = im.resize((w, im.height * w // im.width)); ImageDraw.Draw(im).text((4, 4), f.stem[7:], fill=(0, 255, 0)); ims.append(im)
h = ims[0].height; s = Image.new('RGB', (cols * (w + 4), -(-len(ims) // cols) * (h + 4)))
for i, im in enumerate(ims): s.paste(im, (i % cols * (w + 4), i // cols * (h + 4)))
s.save(d / 'sheet.png'); print(d / 'sheet.png', s.size)
