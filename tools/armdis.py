#!/usr/bin/env python3
"""Disassembles the game's code: tools/armdis.py ADDRESS [COUNT], or tools/armdis.py refs VALUE... for words with these values.
Needs capstone and work/code/code.bin, the unpacked .code of the game."""
import struct, sys
from pathlib import Path

BASE = 0x100000
code = (Path(__file__).resolve().parent.parent / 'work/code/code.bin').read_bytes()
word = lambda a: struct.unpack_from('<I', code, a - BASE)[0]


def refs(value):
    want, at, out = struct.pack('<I', value), -1, []
    while (at := code.find(want, at + 1)) >= 0:
        if at % 4 == 0: out.append(BASE + at)
    return out


def main():
    if sys.argv[1] == 'refs':
        for v in sys.argv[2:]: print(v, *map(hex, refs(int(v, 16))))
        return
    from capstone import CS_ARCH_ARM, CS_MODE_ARM, Cs
    md, at = Cs(CS_ARCH_ARM, CS_MODE_ARM), int(sys.argv[1], 16)
    for a in range(at, at + 4 * int(sys.argv[2] if len(sys.argv) > 2 else 40), 4):
        i = next(md.disasm(code[a - BASE:a - BASE + 4], a), None)
        if not i: print(f'{a:08x}: {word(a):08x}'); continue
        note = ''
        if '[pc' in i.op_str and '#' in i.op_str:
            v = word(a + 8 + int(i.op_str.split('#')[1].split(']')[0], 0)); note = f'  ; {v:#x}'
        print(f'{a:08x}: {i.mnemonic:8} {i.op_str}{note}')


main()
