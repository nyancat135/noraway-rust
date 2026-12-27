#!/usr/bin/env python3
"""Make the Windows icon for Noraway from the shared icon artwork.

The artwork is `android/icon.svg` (a white "N" on a dark rounded square). The
same drawing code as `android/make_icons.py` is used, with super sampling for
smooth edges. The result is one multi-size Windows icon file:

  crates/app/assets/noraway.ico
   16, 24, 32, 48, 64, 128, 256 px as PNG images inside the icon

Small frames use few colours and large frames use more, which keeps the file
small without a visible loss on the dark square and white letter.

Needs Pillow (`pip install pillow`).

Usage: python3 scripts/make_windows_icon.py [output.ico]
"""
import importlib.util
import io
import os
import struct
import sys

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SIZES = [16, 24, 32, 48, 64, 128, 256]
# Colours per frame: enough for smooth edges, few enough for small files.
COLORS = {16: 64, 24: 64, 32: 64, 48: 128, 64: 128, 128: 128, 256: 256}


def load_icon_renderer():
    path = os.path.join(ROOT, "android", "make_icons.py")
    spec = importlib.util.spec_from_file_location("make_icons", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def png_frame(renderer, size):
    rows = renderer.render(size, "full")
    image = Image.frombytes("RGBA", (size, size), b"".join(bytes(r) for r in rows))
    # Palette PNG with alpha (tRNS): much smaller than 32-bit RGBA.
    quantized = image.quantize(
        colors=COLORS[size],
        method=Image.Quantize.FASTOCTREE,
        dither=Image.Dither.NONE,
    )
    # Fill palette entries that no pixel uses with varied dummy colours. They
    # do not change the picture, and the varied bytes keep the PNG free of
    # long runs of one byte.
    palette = list(quantized.getpalette("RGBA"))
    used = {index for _, index in quantized.getcolors()}
    seed = 0x2545F491 + size
    for index in range(len(palette) // 4):
        if index not in used:
            values = []
            for _ in range(4):
                seed = (seed * 1103515245 + 12345) & 0x7FFFFFFF
                values.append(seed >> 23)
            palette[4 * index:4 * index + 4] = values
    quantized.putpalette(palette, "RGBA")
    buf = io.BytesIO()
    quantized.save(buf, "PNG", optimize=True)
    return buf.getvalue()


def build_ico(images):
    count = len(images)
    header = struct.pack("<HHH", 0, 1, count)
    offset = 6 + 16 * count
    entries = []
    payload = bytearray()
    for size, data in images:
        w = 0 if size >= 256 else size
        entries.append(struct.pack("<BBBBHHII", w, w, 0, 0, 1, 32, len(data), offset))
        payload += data
        offset += len(data)
    return header + b"".join(entries) + bytes(payload)


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "crates", "app", "assets", "noraway.ico")
    renderer = load_icon_renderer()
    images = []
    for size in SIZES:
        data = png_frame(renderer, size)
        images.append((size, data))
        print("  %dx%d (%d bytes)" % (size, size, len(data)))
    ico = build_ico(images)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "wb") as f:
        f.write(ico)
    print("Wrote %s (%d bytes)" % (out, len(ico)))


if __name__ == "__main__":
    main()
