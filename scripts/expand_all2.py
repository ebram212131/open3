#!/usr/bin/env python3
"""Expand every KWAJ `_*` setup file from research/iso_root with the real
libmspack C library, writing results into research/bin/ under their stored
real names (from the KWAJ header, or extension-code fallback).

Usage: python3 expand_all2.py
"""
import ctypes
import os
import shutil
import struct

ROOT = "/home/z/my-project/research"
SRC = os.path.join(ROOT, "iso_root")
DST = os.path.join(ROOT, "bin")
LIB = os.path.expanduser("~/opt/libmspack/lib/libmspack.so")


class KwajDecompressor(ctypes.Structure):
    _fields_ = [(n, ctypes.c_void_p)
                for n in ("open", "close", "extract", "decompress", "last_error")]


lib = ctypes.CDLL(LIB)
lib.mspack_create_kwaj_decompressor.restype = ctypes.POINTER(KwajDecompressor)
lib.mspack_destroy_kwaj_decompressor.argtypes = [ctypes.POINTER(KwajDecompressor)]

kd = lib.mspack_create_kwaj_decompressor(None)
DECOMP = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.POINTER(KwajDecompressor),
                          ctypes.c_char_p, ctypes.c_char_p)(kd.contents.decompress)

EXT = {0: "", 1: ".EXE", 2: ".COM", 3: ".DLL", 4: ".SYS", 5: ".OVL", 6: ".HLP",
       7: ".FON", 8: ".BMP", 9: ".WAV", 10: ".INF", 11: ".TXT", 12: ".CPL",
       13: ".TTF", 14: ".ICO", 15: ".DRZ"}

# flag bits from libmspack kwaj.h / kwajd.c
F_LENGTH, F_UNK1, F_UNK2, F_NAME, F_EXT, F_XTEXT = 1, 2, 4, 8, 16, 32


def stored_name(path, fallback):
    with open(path, "rb") as f:
        d = f.read(14 + 64)
    if d[:4] != b"KWAJ" or struct.unpack("<I", d[4:8])[0] != 0xD127F088:
        return fallback
    flags = struct.unpack("<H", d[12:14])[0]
    pos = 14
    try:
        if flags & F_LENGTH:
            pos += 4
        if flags & F_UNK1:
            pos += 2
        if flags & F_UNK2:
            n = struct.unpack("<H", d[pos:pos + 2])[0]
            pos += 2 + n
        name = ext = None
        if flags & F_NAME:
            end = d.index(0, pos)
            name = d[pos:end].decode("latin1")
            pos = end + 1
        if flags & F_EXT:
            end = d.index(0, pos)
            ext = d[pos:end].decode("latin1")
        if name:
            return name + ("." + ext if ext else "")
        return fallback[:-1] + EXT.get(struct.unpack("<H", d[8:10])[0], "")
    except Exception:
        return fallback


os.makedirs(DST, exist_ok=True)
ok = fail = plain = 0
fails = []
tmp = "/tmp/kwaj_out.bin"
for disk in sorted(os.listdir(SRC)):
    dpath = os.path.join(SRC, disk)
    if not os.path.isdir(dpath):
        continue
    for name in sorted(os.listdir(dpath)):
        src = os.path.join(dpath, name)
        if not os.path.isfile(src):
            continue
        if name.upper().endswith("_"):
            err = DECOMP(kd, os.fsencode(src), os.fsencode(tmp))
            if err == 0:
                real = stored_name(src, name[:-1] + ".EXP")
                shutil.move(tmp, os.path.join(DST, real))
                ok += 1
            else:
                fail += 1
                fails.append((name, err))
        else:
            shutil.copy2(src, os.path.join(DST, name))
            plain += 1

print(f"expanded={ok} plain={plain} failed={fail}")
for n, e in fails[:12]:
    print("  FAIL", n, "MSPACK_ERR", e)
