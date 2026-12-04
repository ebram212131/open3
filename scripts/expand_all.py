#!/usr/bin/env python3
"""Expand all Windows 3.11 setup files (KWAJ `_*` files) from the floppy
extraction into research/bin/ using the pure-Python kwaj_expand.py.

Usage: python3 expand_all.py
"""
import os
import subprocess
import sys

ROOT = "/home/z/my-project/research"
SRC = os.path.join(ROOT, "iso_root")
DST = os.path.join(ROOT, "bin")
KWAJ = os.path.join(ROOT, "..", "scripts", "kwaj_expand.py")

os.makedirs(DST, exist_ok=True)

ok = fail = plain = 0
failed = []
for disk in sorted(os.listdir(SRC)):
    dpath = os.path.join(SRC, disk)
    if not os.path.isdir(dpath):
        continue
    for name in sorted(os.listdir(dpath)):
        src = os.path.join(dpath, name)
        if not os.path.isfile(src):
            continue
        if name.upper().endswith("_"):
            # KWAJ header holds the real name; use it when present
            dst = os.path.join(DST, name[:-1] + ".EXP")
            r = subprocess.run([sys.executable, KWAJ, src, dst],
                               capture_output=True, text=True)
            if r.returncode == 0:
                ok += 1
                # rename to the real stored filename if readable
                with open(dst, "rb") as f:
                    hdr = f.read(20)
                real = dst
                if hdr[:4] == b"KWAJ":
                    extlen = 0
                    # KWAJ: 'KWAJ' ver ext ext_len name_len
                    try:
                        import struct
                        name_len = struct.unpack("<H", hdr[10:12])[0]
                        ext, name = struct.unpack(
                            "<H", hdr[8:10]), hdr[12:12 + name_len]
                        nm = name.decode("latin1").rstrip("\0")
                        if nm:
                            real = os.path.join(DST, nm)
                        else:
                            # ext code -> suffix map
                            emap = {0: "", 1: ".EXE", 2: ".COM", 3: ".DLL",
                                    4: ".SYS", 5: ".OVL", 6: ".HLP", 7: ".FON",
                                    8: ".BMP", 9: ".WAV", 10: ".INF", 11: ".TXT",
                                    12: ".CPL", 13: ".TTF", 14: ".ICO", 15: ".DRZ"}
                            suf = emap.get(ext, "")
                            base = name[:-1] if name[:-1].upper().endswith("_") else name[:-1]
                            real = os.path.join(DST, base + suf)
                    except Exception:
                        pass
                os.replace(dst, real)
            else:
                fail += 1
                failed.append((name, r.stderr.strip().splitlines()[-1] if r.stderr else ""))
        else:
            import shutil
            shutil.copy2(src, os.path.join(DST, name))
            plain += 1

print(f"expanded={ok} plain={plain} failed={fail}")
for n, e in failed[:15]:
    print("  FAIL", n, e)
