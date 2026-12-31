#!/usr/bin/env python3
"""Names the textures a captured frame draws: tools/names.py RUN... (runs made with --draws --snapshot 1f000000:600000)

tools/names.py --marks NAME... prints the fingerprints src/screens.rs knows pictures by, for names that contain NAME.

The archive keeps its pictures the way the GPU reads them, so the bytes in memory match a file. The table of
hashes is made once, into work/textures.txt."""
import hashlib, multiprocessing, pathlib, re, sys
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import target

ROOT = pathlib.Path(__file__).resolve().parent.parent
TABLE = ROOT / 'work/textures.txt'
BITS = {0: 32, 1: 24, 2: 16, 3: 16, 4: 16, 5: 16, 6: 16, 7: 8, 8: 8, 9: 8, 10: 4, 11: 4, 12: 4, 13: 8}


def key(data): return hashlib.md5(data).hexdigest()


def one(n):
    try: d = target.Target(ROOT / 'dump/dso-usa.decrypted.3ds').read(n) if not hasattr(one, 'a') else one.a.read(n)
    except Exception: return None
    if d[:5] != b'DMPBM': return None
    return f"{key(d[14:])} {d[5]} {int.from_bytes(d[6:10], 'little')}x{int.from_bytes(d[10:14], 'little')} {n}"


def mark(data):
    """The same as `mark` in src/screens.rs."""
    h = len(data)
    for i in range(0, len(data) // 8 * 8, 8):
        h = (h ^ int.from_bytes(data[i:i + 8], 'little')) * 0x9e3779b97f4a7c15 % 2**64
        h = (h << 29 | h >> 35) % 2**64
    return h


def open_archive(): one.a = target.Target(ROOT / 'dump/dso-usa.decrypted.3ds')


def table():
    if not TABLE.exists():
        names = [n for n in target.Target(ROOT / 'dump/dso-usa.decrypted.3ds').names if n.lower().endswith('.cmp')]
        with multiprocessing.Pool(initializer=open_archive) as pool: rows = [r for r in pool.imap(one, names, 16) if r]
        TABLE.write_text('\n'.join(rows))
    names = {}
    for l in TABLE.read_text().splitlines(): h, _, _, n = l.split(' ', 3); names.setdefault(h, n)
    return names


if __name__ == '__main__':
    names = table()
    if sys.argv[1] == '--marks':
        open_archive()
        for n in sorted(names.values()):
            if any(w in n for w in sys.argv[2:]): h = f'{mark(one.a.read(n)[14:]):016x}'; print(f'0x{h[:4]}_{h[4:8]}_{h[8:12]}_{h[12:]}  {n}')
        sys.exit()
    for run in [r for r in sys.argv[1:] if r != '-a']:
        c = ROOT / 'work/runs' / run / 'captures'
        vram = max(c.glob('mem-*-1f000000.bin'), key=lambda f: int(f.name.split('-')[1])).read_bytes()
        listing = max(c.glob('draws-*.txt'), key=lambda f: (f.stat().st_size > 0, int(f.stem[6:]))).read_text()
        print(f'== {run}'); seen = {}
        for m in re.finditer(r'dim=(\w+) n=(\d+) tex=\d+:(\w+):(\d+)x(\d+):f(\d+)', listing):
            screen = {'118f0f0': 'top', '113f0f0': 'bottom'}.get(m[1], m[1]); a, w, h, f = int(m[3], 16) - 0x18000000, int(m[4]), int(m[5]), int(m[6])
            size = w * h * BITS[f] // 8; n = names.get(key(vram[a:a + size]), '?') if 0 <= a < len(vram) else 'main memory'
            k = (screen, n if n != '?' else f'? {m[3]} {w}x{h} f{f}'); seen[k] = seen.get(k, 0) + int(m[2])
        for (screen, n), v in seen.items():
            if screen == 'top' or '-a' in sys.argv: print(f'  {screen:6} {v:5} {n}')
