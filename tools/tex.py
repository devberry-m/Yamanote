#!/usr/bin/env python3
"""Decodes 3DS textures: tex.untile(data, width, height, format) gives an RGBA picture. Formats 0 to 5, 7, 8 as in the PICA200."""
from PIL import Image

BITS = {0: 32, 1: 24, 2: 16, 3: 16, 4: 16, 5: 16, 7: 8, 8: 8, 9: 8, 10: 4, 11: 4}


def texel(f, d, i):
    if f == 0: return d[i * 4 + 3], d[i * 4 + 2], d[i * 4 + 1], d[i * 4]
    if f == 1: return d[i * 3 + 2], d[i * 3 + 1], d[i * 3], 255
    if f in (2, 3, 4, 5):
        v = d[i * 2] | d[i * 2 + 1] << 8
        if f == 2: return (v >> 11) * 255 // 31, (v >> 6 & 31) * 255 // 31, (v >> 1 & 31) * 255 // 31, (v & 1) * 255
        if f == 3: return (v >> 11) * 255 // 31, (v >> 5 & 63) * 255 // 63, (v & 31) * 255 // 31, 255
        if f == 4: return tuple((v >> s & 15) * 17 for s in (12, 8, 4, 0))
        return v >> 8, v >> 8, v >> 8, v & 255
    if f == 7: return d[i], d[i], d[i], 255
    if f == 8: return 255, 255, 255, d[i]
    if f == 9: return (d[i] >> 4) * 17, (d[i] >> 4) * 17, (d[i] >> 4) * 17, (d[i] & 15) * 17
    n = (d[i // 2] >> (i % 2 * 4) & 15) * 17
    return (n, n, n, 255) if f == 10 else (255, 255, 255, n)


def untile(d, w, h, f):
    im = Image.new('RGBA', (w, h)); put = im.load(); i = 0
    for ty in range(0, h, 8):
        for tx in range(0, w, 8):
            for n in range(64):
                x = (n & 1) | (n >> 1 & 2) | (n >> 2 & 4); y = (n >> 1 & 1) | (n >> 2 & 2) | (n >> 3 & 4)
                put[tx + x, ty + y] = texel(f, d, i); i += 1
    return im
