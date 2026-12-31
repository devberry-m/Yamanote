#!/usr/bin/env python3
"""Draws known scenes as one screen: tools/shots.py LAYOUT [SCENE...] writes work/shots/LAYOUT/SCENE.png and work/shots/LAYOUT.png"""
import subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
SCENES = dict(story=('sib3', 'w90 A w60'), city=('load4', 'w8'), command=('bat9', 'w8'), menu=('k0', 'w8'), enemy=('ee', 'w8'), result=('end1', 'w8'),
              comp=('m_X', 'w8'), save=('save2', 'w8'), team=('team0', 'w8'), pair=('bb3', 'w8'), names=('pro2', 'w8'), title=('load1', 'w200'))


def one(layout, name):
    run, script = SCENES[name]; out = f'shot_{layout.replace(",", "_")}_{name}'
    subprocess.run([sys.executable, ROOT / 'tools/run.py', out, script, '--after', run, '--layout', layout, '--resolution', '3', '--replace'], check=True)
    shot = max((ROOT / 'work/runs' / out / 'captures').glob('one-*.bmp'), key=lambda f: int(f.stem[4:]))
    to = ROOT / 'work/shots' / layout.replace(',', '_') / f'{name}.png'; to.parent.mkdir(parents=True, exist_ok=True)
    im = Image.open(shot).convert('RGB'); im.save(to); return name, im


if __name__ == '__main__':
    layout, names = sys.argv[1], sys.argv[2:] or list(SCENES)
    with ThreadPoolExecutor(5) as pool: shots = list(pool.map(lambda n: one(layout, n), names))
    w, h = 640, 360; cols = 3; sheet = Image.new('RGB', (cols * (w + 6), -(-len(shots) // cols) * (h + 6)), (0, 90, 0))
    for i, (n, im) in enumerate(shots):
        im = im.resize((w, h)); ImageDraw.Draw(im).text((4, 2), n, fill=(0, 255, 0)); sheet.paste(im, (i % cols * (w + 6), i // cols * (h + 6)))
    sheet.save(ROOT / 'work/shots' / f'{layout.replace(",", "_")}.png')
