#!/usr/bin/env python3
"""Put the last one-screen picture of several runs on one sheet: tools/ones.py OUT.png COLUMNS RUN..."""
import re, sys
from pathlib import Path
from PIL import Image

out, columns, runs = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
number = lambda p: int(re.search(r'(\d+)\.', p.name)[1])
shots = [max((Path('work/runs') / r / 'captures').glob('one-*.bmp'), key=number) for r in runs]
w, h = 960, 540
sheet = Image.new('RGB', (w * columns, h * -(-len(shots) // columns)))
for i, shot in enumerate(shots):
    sheet.paste(Image.open(shot).convert('RGB').resize((w, h)), (i % columns * w, i // columns * h))
sheet.save(out)
print(out, sheet.size)
