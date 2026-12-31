#!/usr/bin/env python3
"""tools/sheet.py NAME [WIDTH]: a smaller copy of a run's picture, as work/runs/NAME/small.png"""
import pathlib, sys
from PIL import Image
d = pathlib.Path(__file__).resolve().parent.parent / 'work/runs' / sys.argv[1]; w = int(sys.argv[2]) if len(sys.argv) > 2 else 1800
s = Image.open(d / 'sheet.png'); s = s.resize((w, s.height * w // s.width)) if s.width > w else s; s.save(d / 'small.png'); print(d / 'small.png', s.size)
