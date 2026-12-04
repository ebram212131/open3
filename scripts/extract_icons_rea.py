#!/usr/bin/env python3
"""Extract every ICON resource from NE binaries THROUGH REA (rizin backend).

No custom NE table parsing: resource discovery = `rea execute-rizin-command iR`;
payload reads = `rea execute-rizin-command p8` (BITMAPINFOHEADER is
self-describing, so a generous 1024-byte dump suffices).

Usage: extract_icons_rea.py
"""
import json
import os
import re
import subprocess
import sys

BIN = "/home/z/my-project/research/bin"
OUT = "/home/z/my-project/open31/assets/icons"
os.makedirs(OUT, exist_ok=True)

ENV = dict(os.environ)
ENV["HOME"] = os.path.expanduser("~")
ENV["PATH"] = (ENV["HOME"] + "/opt/rizin/bin:" + ENV["HOME"] + "/.cargo/bin:"
               + ENV["HOME"] + "/opt/root/usr/bin:/usr/local/bin:/usr/bin:/bin")
ENV["REA_RIZIN_COMMAND"] = ENV["HOME"] + "/opt/rizin/bin/rizin"
ENV["JAVA_HOME"] = ENV["HOME"] + "/opt/root/usr/lib/jvm/java-25-openjdk-amd64"


def rea_rz(path, cmd):
    r = subprocess.run(["bunx", "rea-agents@latest", "execute-rizin-command",
                        path, cmd, "--json"],
                       capture_output=True, text=True, timeout=300, env=ENV)
    raw = r.stdout
    lines = raw.split("\n")
    obj = None
    for idx, line in enumerate(lines):
        if line.startswith("{"):
            try:
                obj = json.loads("\n".join(lines[idx:]))
                break
            except json.JSONDecodeError:
                continue
    if obj is None:
        raise RuntimeError(f"no envelope for {cmd}")
    nr = obj.get("normalized_result") or {}
    return nr.get("stdout", ""), nr.get("stderr", "")


def list_icons(path):
    out, _err = rea_rz(path, "iR")
    icons = []
    cur = None
    for line in out.split("\n"):
        m = re.match(r"Resource \d+", line.strip())
        if m:
            cur = {}
            continue
        if cur is not None:
            m2 = re.match(r"\s+name: (.+)", line)
            if m2:
                cur["name"] = m2.group(1).strip()
            m3 = re.match(r"\s+vaddr: (0x[0-9a-fA-F]+)", line)
            if m3:
                cur["paddr"] = int(m3.group(1), 16)
            m4 = re.match(r"\s+size: (\d+)", line)
            if m4:
                cur["size"] = int(m4.group(1))
                icons.append(cur)
                cur = None
    return icons


def read_bytes(path, paddr, n=1024):
    # one REA call per FILE: dump the whole image, slice locally
    if not hasattr(read_bytes, "_cache"):
        read_bytes._cache = {}
    if path not in read_bytes._cache:
        out, _err = rea_rz(path, "p8 $s @ 0x0")
        hexstr = "".join(out.split())
        if not re.fullmatch(r"[0-9a-fA-F]+", hexstr[:64]):
            runs = re.findall(r"[0-9a-fA-F]{256,}", out)
            hexstr = max(runs, key=len) if runs else ""
        read_bytes._cache[path] = bytes.fromhex(hexstr)
    buf = read_bytes._cache[path]
    return buf[paddr:paddr + n]


def decode_icon(img):
    if len(img) < 40:
        return None
    (bisize, width, height, _planes, bpp, _comp, _isize,
     _xr, _yr, clrused, _cr) = struct.unpack_from("<IiiHHIIiiII", img, 0)
    if bisize < 40 or width <= 0 or height <= 0 or bisize >= len(img):
        return None
    h = height // 2
    ncolors = clrused or (1 << bpp)
    pos = bisize
    if bpp not in (1, 4, 8):
        return None
    palette = []
    for i in range(min(ncolors, 256)):
        if pos + i * 4 + 4 > len(img):
            break
        b, g, r, _ = struct.unpack_from("<BBBB", img, pos + i * 4)
        palette.append((r, g, b))
    pos += ncolors * 4
    row_bytes = ((width * bpp + 31) // 32) * 4
    if pos + row_bytes * h + ((width + 31) // 32) * 4 * h > len(img):
        return None
    xor = img[pos:pos + row_bytes * h]
    pos += row_bytes * h
    and_row = ((width + 31) // 32) * 4
    andd = img[pos:pos + and_row * h]
    from PIL import Image
    im = Image.new("RGBA", (width, h))
    px = im.load()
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
            else:
                byte = xor[sy * row_bytes + x // 8]
                idx = (byte >> (7 - x % 8)) & 1
                r, g, b = palette[idx] if idx < len(palette) else (0, 0, 0)
            mb = andd[sy * and_row + x // 8] if len(andd) > sy * and_row + x // 8 else 0
            tr = (mb >> (7 - x % 8)) & 1
            px[x, y] = (r, g, b, 0 if tr else 255)
    return im


import struct

def extract_all(exe, prefix):
    p = os.path.join(BIN, exe)
    icons = [r for r in list_icons(p) if r["name"].startswith("ICON")]
    print(f"{exe}: {len(icons)} ICON resources")
    n = 0
    for i, r in enumerate(icons):
        try:
            data = read_bytes(p, r["paddr"], 1024)
        except Exception as e:
            print(f"  read fail {r['name']}: {e}")
            continue
        img = decode_icon(data)
        if img:
            img.save(os.path.join(OUT, f"{prefix}_{i:03d}.png"))
            n += 1
    print(f"  saved {n} -> {prefix}_NNN.png")
    return n


if __name__ == "__main__":
    total = 0
    for exe, prefix in [("PROGMAN.EXE", "progman"), ("WINFILE.EXE", "winfile"),
                        ("NOTEPAD.EXE", "notepad"), ("CLOCK.EXE", "clock"),
                        ("CALC.EXE", "calc"), ("SOL.EXE", "sol"),
                        ("TERMINAL.EXE", "terminal"), ("CONTROL.EXE", "control"),
                        ("MORICONS.DLL", "mori")]:
        if os.path.exists(os.path.join(BIN, exe)):
            total += extract_all(exe, prefix)
    print("TOTAL PNG:", total)
