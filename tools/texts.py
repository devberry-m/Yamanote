#!/usr/bin/env python3
"""Prints the texts in a file as plain letters: tools/texts.py FILE [REGEX]. Addresses are as in memory for code.bin."""
import re, sys, unicodedata


def texts(data, base=0):
    for m in re.finditer(rb'(?:[\x81-\x9f\xe0-\xef][\x40-\x7e\x80-\xfc]|[\x20-\x7e\x0a\xa1-\xdf]){3,}', data):
        try: s = m[0].decode('cp932')
        except UnicodeDecodeError: continue
        yield base + m.start(), unicodedata.normalize('NFKC', s)


if __name__ == '__main__':
    d = open(sys.argv[1], 'rb').read(); base = 0x100000 if sys.argv[1].endswith('code.bin') else 0
    for a, s in texts(d, base):
        if re.search(sys.argv[2] if len(sys.argv) > 2 else '', s, re.I): print(f'{a:x}', repr(s)[1:-1])
