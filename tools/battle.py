#!/usr/bin/env python3
"""Who is in a battle: tools/battle.py [NUMBER...], from Data/Event/s_NUMBER.dat in work/event."""
import struct, sys, unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CODE = (ROOT / 'work/code/code.bin').read_bytes()


def name(n):
    if n in (0, 0xffff): return ''
    if 0xfff7 <= n <= 0xfffe: return f'pool {0xffff - n}'
    if n >= 0xe9: return f'?{n}'
    a = 0x3568b8 + struct.unpack_from('<H', CODE, 0x252ec8 + n * 0x3c + 4)[0] - 0x100000
    return unicodedata.normalize('NFKC', CODE[a:CODE.index(b'\0', a)].decode('cp932', 'replace')).strip()


def records(d, at, count):
    if at + count * 0x94 > len(d):
        raise ValueError('Truncated battle lineup')
    for n in range(count):
        start = at + n * 0x94
        who = [struct.unpack_from('<HH', d, start + m * 0x30) for m in range(3)]
        yield n, d[start + 0x90:start + 0x94], who


def teams(number):
    d = (ROOT / f'work/event/s_{number}.dat').read_bytes()
    at, = struct.unpack_from('<I', d, 4)
    count, = struct.unpack_from('<I', d, at)
    yield from records(d, at + 4, count)


def pools(number):
    """Random alternatives have their own count and cumulative percentages."""
    d = (ROOT / f'work/event/s_{number}.dat').read_bytes()
    for pool, at in enumerate(struct.unpack_from('<8I', d, 12), 1):
        if at == 0xffffffff:
            continue
        count, = struct.unpack_from('<I', d, at)
        if count > 8:
            raise ValueError('Too many battle alternatives')
        previous = 0
        for n, _, who in records(d, at + 12, count):
            limit = d[at + 4 + n]
            yield pool, limit - previous, who
            previous = limit


def describe(who):
    return '+'.join(filter(None, (name(unit) for _, unit in who)))


if __name__ == '__main__':
    for number in sys.argv[1:] or sorted(p.stem[2:] for p in (ROOT / 'work/event').glob('s_*.dat')):
        print(number, '; '.join(f'{n}[{h.hex()}] {describe(w)}' for n, h, w in teams(number)))
        for pool, chance, who in pools(number):
            print(f'  pool {pool} {chance}% {describe(who)}')
