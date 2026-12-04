#!/usr/bin/env python3
"""Extract Windows 3.1 icons from NE executables (RT_GROUP_ICON = type 14,
RT_ICON = type 3) and convert them to PNG with PIL.

NE GRPICONDIR layout (verified against PROGMAN.EXE retail 3.11):
  WORD idReserved; WORD idType; WORD idCount;
  GRPICONENTRY[idCount]: BYTE w, BYTE h, BYTE colors, BYTE reserved,
                         WORD planes, WORD bitcount, WORD id   (10 bytes)
RT_ICON image: BITMAPINFOHEADER + palette + XOR rows (bottom-up) + AND mask.
"""
import os
import struct
from PIL import Image

BIN = "/home/z/my-project/research/bin"
OUT = "/home/z/my-project/open31/assets/icons"
os.makedirs(OUT, exist_ok=True)


def ne_header(data):
    ne_off = struct.unpack_from("<I", data, 0x3C)[0]
    if data[ne_off:ne_off + 2] != b"NE":
        raise ValueError("not NE")
    return ne_off


def ne_resources(data, ne_off):
    res_off = struct.unpack_from("<H", data, ne_off + 0x24)[0]
    shift = 1 << struct.unpack_from("<H", data, ne_off + res_off)[0]
    pos = ne_off + res_off + 2
    types = {}
    while True:
        if pos + 8 > len(data):
            break
        type_id, count, _reserved = struct.unpack_from("<HHI", data, pos)
        if type_id == 0:
            break
        pos += 8
        entries = []
        for _ in range(count):
            f_off, f_len, flags, rid = struct.unpack_from("<HHHH", data, pos)
            entries.append((rid, f_off * shift, f_len * shift))
            pos += 12
        types[type_id & 0x7FFF] = entries
    return types


def decode_icon(img_data):
    if len(img_data) < 40:
        return None
    (bisize, width, height, planes, bpp, _comp, _isize,
     _xr, _yr, clrused, _cr) = struct.unpack_from("<IiiHHIIiiII", img_data, 0)
    if bisize < 40 or width <= 0 or height <= 0:
        return None
    h = height // 2
    ncolors = clrused or (1 << bpp)
    pos = bisize
    palette = []
    for i in range(min(ncolors, 256)):
        b, g, r, _ = struct.unpack_from("<BBBB", img_data, pos + i * 4)
        palette.append((r, g, b))
    pos += ncolors * 4
    row_bytes = ((width * bpp + 31) // 32) * 4
    xor = img_data[pos:pos + row_bytes * h]
    pos += row_bytes * h
    and_row = ((width + 31) // 32) * 4
    andd = img_data[pos:pos + and_row * h]
    img = Image.new("RGBA", (width, h))
    px = img.load()
    for y in range(h):
        sy = h - 1 - y
        for x in range(width):
            if bpp == 8:
                idx = xor[sy * row_bytes + x]
                r, g, b = palette[idx] if idx < len(palette) else (0, 0, 0)
            elif bpp == 4:
                byte = xor[sy * row_bytes + x // 2]
                idx = (byte >> 4) if x % 2 == 0 else (byte & 0xF)
                r, g, b = palette[idx] if idx < len(palette) else (0, 0, 0)
            elif bpp == 1:
                byte = xor[sy * row_bytes + x // 8]
                idx = (byte >> (7 - x % 8)) & 1
                r, g, b = palette[idx] if idx < len(palette) else (0, 0, 0)
            else:
                r, g, b = 0, 0, 0
            mask_byte = andd[sy * and_row + x // 8] if len(andd) > sy * and_row + x // 8 else 0
            transparent = (mask_byte >> (7 - x % 8)) & 1
            px[x, y] = (r, g, b, 0 if transparent else 255)
    return img


def group_icons(data, goff):
    """Return list of dicts for entries in one GRPICONDIR, best-icon info."""
    _res, typ, count = struct.unpack_from("<HHH", data, goff)
    out = []
    for i in range(count):
        w, h, colors, _rsv, planes, bits, rid = struct.unpack_from("<BBBBHHH", data, goff + 6 + i * 10)
        out.append({"w": w, "h": h, "colors": colors, "bits": bits, "id": rid})
    return out


def extract(path, wanted_groups):
    """wanted_groups: dict tag -> group index (or 'best' for first)."""
    data = open(path, "rb").read()
    try:
        ne_off = ne_header(data)
        types = ne_resources(data, ne_off)
    except Exception as e:
        print(f"  skip {os.path.basename(path)}: {e}")
        return 0
    groups = types.get(14, [])
    icons = {rid: (off, ln) for rid, off, ln in types.get(3, [])}
    n = 0
    for tag, gi in wanted_groups.items():
        if gi >= len(groups):
            continue
        _rid, goff, glen = groups[gi]
        entries = group_icons(data, goff)
        if not entries:
            continue
        # prefer highest bit depth
        best = sorted(entries, key=lambda e: (e["bits"], e["colors"]))[-1]
        if best["id"] not in icons:
            continue
        ioff, ilen = icons[best["id"]]
        img = decode_icon(data[ioff:ioff + ilen])
        if img:
            img.save(os.path.join(OUT, tag + ".png"))
            n += 1
    return n


JOBS = {
    "PROGMAN.EXE": {"progman": 0},
    "WINFILE.EXE": {"winfile": 0},
    "NOTEPAD.EXE": {"notepad": 0},
    "CLOCK.EXE": {"clock": 0},
    "CALC.EXE": {"calc": 0},
    "SOL.EXE": {"sol": 0},
    "TERMINAL.EXE": {"terminal": 0},
    "CONTROL.EXE": {"control": 0},
    "WRITE.EXE": {"write": 0},
    "PAINT.EXE": {"paint": 0},
    "MORICONS.DLL": {"folder": 0, "info": 1, "warn": 2, "stop": 3,
                     "question": 4, "apps": 5, "doc": 6, "run": 7},
}

if __name__ == "__main__":
    for fname, wanted in JOBS.items():
        p = os.path.join(BIN, fname)
        if os.path.exists(p):
            got = extract(p, wanted)
            print(f"{fname}: {got} icon(s)")
        else:
            print(f"{fname}: absent")
    print("icons:", sorted(os.listdir(OUT)))
