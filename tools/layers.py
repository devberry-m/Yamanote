#!/usr/bin/env python3
"""Sum up a draw listing by screen, depth and texture: tools/layers.py work/runs/NAME/captures/draws-N.txt"""
import collections, re, sys

for name in sys.argv[1:]:
    rows = collections.OrderedDict()
    for text in open(name):
        kind = text.split(' ', 1)[0]
        f = dict(re.findall(r'(\w+)=(\S+)', text))
        screen = {'118f0f0': 'top', '113f0f0': 'bottom'}.get(f['dim'], f['dim'])
        v = [[float(n) for n in re.findall(r'[-\d.e]+', p)] for p in text.split(' | ')[1:]]
        depth = f'{v[0][2] * 256:.0f}' if v else '-'
        key = (screen, kind, depth, f['tex'])
        r = rows.setdefault(key, [0, 9999, 9999, -9999, -9999])
        r[0] += 1
        for p in v:
            r[1], r[2], r[3], r[4] = min(r[1], p[0]), min(r[2], p[1]), max(r[3], p[0]), max(r[4], p[1])
    print(name)
    for (screen, kind, depth, tex), (n, *box) in rows.items():
        where = ' '.join(f'{b:.0f}' for b in box) if box[0] < 9999 else ''
        print(f'  {screen:8} {kind:5} depth {depth:>4} {tex:30} x{n:<4} {where}')
