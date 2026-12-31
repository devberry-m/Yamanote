#!/usr/bin/env python3
"""Lists or reads the files of the game image: tools/romfs.py GAME.3ds [TEXT]; from Python: RomFS(path).read(name)."""
import os, struct, sys


class RomFS:
    def __init__(self, path):
        f = open(path, 'rb')
        self.fd = f
        at = lambda o, n: os.pread(f.fileno(), n, o)
        u32 = lambda o: struct.unpack('<I', at(o, 4))[0]
        ncch = u32(0x120) * 0x200
        ivfc = ncch + u32(ncch + 0x1B0) * 0x200
        head = at(ivfc, 0x60)
        assert head[:4] == b'IVFC', 'not a decrypted image'
        master, = struct.unpack_from('<I', head, 8)
        block = 1 << struct.unpack_from('<I', head, 0x4C)[0]
        self.base = ivfc + -(-(0x60 + master) // block) * block
        h = struct.unpack('<10I', at(self.base, 40))
        dirs, files = at(self.base + h[3], h[4]), at(self.base + h[7], h[8])
        self.data, self.files = self.base + h[9], {}
        todo = [(0, '')]
        while todo:
            d, path = todo.pop()
            _, sibling, child, file, _, n = struct.unpack_from('<6I', dirs, d)
            here = path + dirs[d + 24:d + 24 + n].decode('utf-16le') + ('/' if n else '')
            while file != 0xFFFFFFFF:
                _, after, offset, size, _, n = struct.unpack_from('<IIQQII', files, file)
                self.files[here + files[file + 32:file + 32 + n].decode('utf-16le')] = offset, size
                file = after
            if child != 0xFFFFFFFF: todo.append((child, here))
            if sibling != 0xFFFFFFFF: todo.append((sibling, path))

    def read(self, name):
        offset, size = self.files[name]
        return os.pread(self.fd.fileno(), size, self.data + offset)


if __name__ == '__main__':
    r = RomFS(sys.argv[1])
    for name, (_, size) in sorted(r.files.items()):
        if len(sys.argv) < 3 or sys.argv[2].lower() in name.lower(): print(size, name)
