#!/usr/bin/env python3
"""Reads the game's big archive, Target.bin.

  tools/target.py GAME.3ds list [TEXT]          names, offsets and stored sizes
  tools/target.py GAME.3ds get NAME [OUT]       one file, unpacked
  tools/target.py GAME.3ds raw NAME [OUT]       one file, exactly as stored
  tools/target.py GAME.3ds at OFFSET...         the names at these offsets (hex)

Target.ndx holds the names as a tree. Target.idx is a hash table of 7-byte buckets, looked up by path."""
import os, struct, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from romfs import RomFS


def names(tree):
    out, todo = [], [(0, '')]
    while todo:
        at, path = todo.pop(0)
        count, = struct.unpack_from('<H', tree, at)
        at += 2
        for _ in range(count):
            n, = struct.unpack_from('<H', tree, at)
            name, = [tree[at + 2:at + 2 + n].decode('cp932')]
            child, = struct.unpack_from('<I', tree, at + 2 + n)
            at += 6 + n
            if child: todo.append((child, path + name + '/'))
            # On USA rev 0 the six leaves without extensions are empty
            # directories. None has an index record of its own.
            elif Path(name).suffix: out.append(path + name)
    return out


def lz10(d):
    """Undo the LZ77 variant with the type byte 0x10. Other data comes back as it is."""
    if len(d) < 4 or d[0] != 0x10: return d
    size, at, out = int.from_bytes(d[1:4], 'little'), 4, bytearray()
    while len(out) < size:
        flags = d[at]; at += 1
        for bit in range(7, -1, -1):
            if len(out) >= size: break
            if flags >> bit & 1:
                n, back = (d[at] >> 4) + 3, ((d[at] & 15) << 8 | d[at + 1]) + 1
                at += 2
                for _ in range(n): out.append(out[-back])
            else:
                out.append(d[at]); at += 1
    return bytes(out[:size])


def normalize(name):
    return name.replace('\\', '/').lstrip('/').lower()


class Target:
    def __init__(self, game):
        self.rom = RomFS(game)
        self.index = self.rom.read('Target.idx')
        self.base = self.rom.data + self.rom.files['Target.bin'][0]
        self.names = names(self.rom.read('Target.ndx'))
        self.paths = {normalize(n): n for n in self.names}

    def find(self, name):
        """The offset in Target.bin and the stored size, or None."""
        # Direct buckets contain no path. Check membership before using one.
        name = self.paths.get(normalize(name))
        if name is None:
            return None
        x, key = self.index, [c + 32 if 65 <= c <= 90 else 47 if c == 92 else c for c in name.encode('cp932')]
        h = 0 if key[0] == 47 else key[0]
        for c in key[1:]: h = (h * 37 + (c - 256 if c > 127 else c)) & 0xFFFFFFFF
        buckets, = struct.unpack_from('<I', x)
        v = int.from_bytes(x[8 + (h & buckets - 1) * 7:][:7], 'little')
        first, size = v & 0xFFFFFFFF, v >> 31
        if not first & 1: return (first & 0x7FFFFFFE) * 2, size
        at = (first & 0x7FFFFFFF) >> 1
        count = x[at]
        for i in range(count):
            here = at
            at += 9 if i else 5
            fits = True
            while x[at]:
                if x[at + 1] >= len(key) or key[x[at + 1]] != x[at]: fits = False
                at += 2
            if fits:
                if i: size, = struct.unpack_from('<I', x, here + 5)
                return struct.unpack_from('<I', x, here + 1)[0] * 4, size
        return None

    def stored(self, name):
        where = self.find(name)
        if where is None:
            raise FileNotFoundError(f'No such archive file: {name}')
        offset, size = where
        return os.pread(self.rom.fd.fileno(), size, self.base + offset)

    def read(self, name):
        data = self.stored(name)
        # Raw lineups begin with a little-endian length, sometimes 0x10.
        if normalize(name).endswith('.cmp'):
            return lz10(data)
        return data


def main():
    t, what, args = Target(sys.argv[1]), sys.argv[2], sys.argv[3:]
    if what in ('get', 'raw'):
        try:
            data = t.read(args[0]) if what == 'get' else t.stored(args[0])
        except FileNotFoundError as error:
            sys.exit(str(error))
        if len(args) > 1: Path(args[1]).write_bytes(data)
        else: sys.stdout.buffer.write(data)
        return
    where = {n: t.find(n) for n in t.names}
    if what == 'list':
        for n, w in where.items():
            if not args or args[0].lower() in n.lower(): print(*(w or ('-', '-')), n)
    else:
        for a in args:
            print(a, [n for n, w in where.items() if w and w[0] == int(a, 16)])


if __name__ == '__main__': main()
