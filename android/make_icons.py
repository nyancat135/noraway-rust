#!/usr/bin/env python3
"""Make the Noraway Android launcher icons from the PC icon artwork.

The artwork is `android/icon.svg` (a copy of `assets/icon.svg` from the
Noraway PC edition): a white "N" on a dark rounded square with a thin grey
border. This script needs only the Python standard library. It draws the same
shapes with the same colours and gradients as that SVG, with 4x4 super
sampling for smooth edges, and writes:

  res/mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher.png            (48..192 px)
  res/mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher_foreground.png (108..432 px, "N" only)
  assets/icon.png                                                         (192 px, in-app logo)

The adaptive icon XML, the gradient background, the monochrome "N" and the
notification "N" are plain text files in res/ and are kept in the repository.

Usage: python3 android/make_icons.py <res-dir> <assets-icon-png>
"""
import os
import struct
import sys
import zlib

N = 4  # super sampling per axis


def hex_rgb(h):
    h = h.lstrip('#')
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16))


def lerp(a, b, t):
    return a + (b - a) * t


def grad(stops, t):
    """stops: list of (offset, (r,g,b)). t in 0..1."""
    if t <= stops[0][0]:
        return stops[0][1]
    for i in range(1, len(stops)):
        if t <= stops[i][0]:
            t0, c0 = stops[i - 1]
            t1, c1 = stops[i]
            k = (t - t0) / (t1 - t0) if t1 > t0 else 0.0
            return (lerp(c0[0], c1[0], k), lerp(c0[1], c1[1], k), lerp(c0[2], c1[2], k))
    return stops[-1][1]


BG = [(0.0, hex_rgb('#1e1f25')), (0.55, hex_rgb('#111216')), (1.0, hex_rgb('#08080a'))]
BORDER = hex_rgb('#34353c')
N_TOP = hex_rgb('#ffffff')
N_BOTTOM = hex_rgb('#d9dae0')

# The "N" path from icon.svg: translate(-8, 8) scale(2) on the 100-unit path.
N_POLY = [(152.0, 128.0), (220.0, 128.0), (320.0, 276.0), (320.0, 128.0), (360.0, 128.0),
          (360.0, 384.0), (292.0, 384.0), (192.0, 236.0), (192.0, 384.0), (152.0, 384.0)]


def rrect_sdf(x, y, cx, cy, hx, hy, r):
    qx = abs(x - cx) - (hx - r)
    qy = abs(y - cy) - (hy - r)
    ox = qx if qx > 0 else 0.0
    oy = qy if qy > 0 else 0.0
    return (ox * ox + oy * oy) ** 0.5 + min(max(qx, qy), 0.0) - r


def in_poly(x, y, poly):
    inside = False
    n = len(poly)
    j = n - 1
    for i in range(n):
        xi, yi = poly[i]
        xj, yj = poly[j]
        if (yi > y) != (yj > y) and x < (xj - xi) * (y - yi) / (yj - yi) + xi:
            inside = not inside
        j = i
    return inside


def n_color(x, y):
    t = (y - 128.0) / 256.0
    t = 0.0 if t < 0 else (1.0 if t > 1 else t)
    return (lerp(N_TOP[0], N_BOTTOM[0], t), lerp(N_TOP[1], N_BOTTOM[1], t), lerp(N_TOP[2], N_BOTTOM[2], t))


def sample_full(x, y):
    """Colour of the full icon at SVG point (x, y), or None when transparent."""
    if rrect_sdf(x, y, 256.0, 256.0, 256.0, 256.0, 116.0) > 0.0:
        return None
    t = (x + y) / 1024.0
    r, g, b = grad(BG, t)
    # soft shine from the top (white, 0.14 at y=0, 0 at y=204.8)
    if y < 204.8:
        a = 0.14 * (1.0 - y / 204.8)
        r, g, b = lerp(r, 255.0, a), lerp(g, 255.0, a), lerp(b, 255.0, a)
    # thin border: rounded rect 6..506, rx 111, stroke 3
    if abs(rrect_sdf(x, y, 256.0, 256.0, 250.0, 250.0, 111.0)) <= 1.5:
        r, g, b = BORDER
    if in_poly(x, y, N_POLY):
        r, g, b = n_color(x, y)
    return (r, g, b)


def sample_fg(x, y):
    """Colour of the adaptive foreground (the "N" only) at SVG point (x, y), or None."""
    # N is centred at (256, 256) in the 512 canvas and spans y 128..384.
    # For the adaptive icon it is scaled so its height is 46% of the canvas
    # (235.52 px), which keeps it inside the 66 dp safe zone of the 108 dp canvas.
    k = 0.46 * 512.0 / 256.0
    sx = 256.0 + (x - 256.0) / k
    sy = 256.0 + (y - 256.0) / k
    if not in_poly(sx, sy, N_POLY):
        return None
    return _n_grad(sy)


def _n_grad(sy):
    t = (sy - 128.0) / 256.0
    t = 0.0 if t < 0 else (1.0 if t > 1 else t)
    return (lerp(N_TOP[0], N_BOTTOM[0], t), lerp(N_TOP[1], N_BOTTOM[1], t), lerp(N_TOP[2], N_BOTTOM[2], t))


def render(size, mode):
    scale = 512.0 / size
    step = 1.0 / N
    rows = []
    for py in range(size):
        row = bytearray()
        for px in range(size):
            ar = ag = ab = aa = 0.0
            for sy in range(N):
                y = (py + (sy + 0.5) * step) * scale
                for sx in range(N):
                    x = (px + (sx + 0.5) * step) * scale
                    c = sample_full(x, y) if mode == 'full' else sample_fg(x, y)
                    if c is not None:
                        ar += c[0]
                        ag += c[1]
                        ab += c[2]
                        aa += 1.0
            if aa <= 0.0:
                row += b'\x00\x00\x00\x00'
            else:
                cov = aa / (N * N)
                row += bytes((int(round(ar / aa)), int(round(ag / aa)), int(round(ab / aa)),
                              int(round(cov * 255.0))))
        rows.append(bytes(row))
    return rows


def write_png(path, size, rows):
    def chunk(tag, data):
        c = struct.pack('>I', len(data)) + tag + data
        return c + struct.pack('>I', zlib.crc32(tag + data) & 0xffffffff)
    raw = b''.join(b'\x00' + r for r in rows)
    png = b'\x89PNG\r\n\x1a\n'
    png += chunk(b'IHDR', struct.pack('>IIBBBBB', size, size, 8, 6, 0, 0, 0))
    png += chunk(b'IDAT', zlib.compress(raw, 9))
    png += chunk(b'IEND', b'')
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'wb') as f:
        f.write(png)
    print('  %s (%dx%d)' % (path, size, size))


def main():
    res = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), 'app/src/main/res')
    logo = sys.argv[2] if len(sys.argv) > 2 else os.path.join(os.path.dirname(__file__), 'app/src/main/assets/icon.png')
    legacy = [('mdpi', 48), ('hdpi', 72), ('xhdpi', 96), ('xxhdpi', 144), ('xxxhdpi', 192)]
    fg = [('mdpi', 108), ('hdpi', 162), ('xhdpi', 216), ('xxhdpi', 324), ('xxxhdpi', 432)]
    for d, px in legacy:
        write_png(os.path.join(res, 'mipmap-' + d, 'ic_launcher.png'), px, render(px, 'full'))
    for d, px in fg:
        write_png(os.path.join(res, 'mipmap-' + d, 'ic_launcher_foreground.png'), px, render(px, 'fg'))
    write_png(logo, 192, render(192, 'full'))


if __name__ == '__main__':
    main()
