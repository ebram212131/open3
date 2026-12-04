#!/usr/bin/env python3
"""Expand Windows 3.x KWAJ-compressed `_` files using the real
libmspack C library (LGPL) loaded through ctypes.

Usage: mspack_expand.py <in1> <out1> [in2 out2 ...]
"""
import ctypes
import os
import sys

LIB = os.path.expanduser("~/opt/libmspack/lib/libmspack.so")


class KwajDecompressor(ctypes.Structure):
    # struct mskwaj_decompressor member order from mspack.h
    _fields_ = [(n, ctypes.c_void_p)
                for n in ("open", "close", "extract", "decompress", "last_error")]


lib = ctypes.CDLL(LIB)
lib.mspack_create_kwaj_decompressor.restype = ctypes.POINTER(KwajDecompressor)
lib.mspack_create_kwaj_decompressor.argtypes = [ctypes.c_void_p]
lib.mspack_destroy_kwaj_decompressor.argtypes = [ctypes.POINTER(KwajDecompressor)]

kd = lib.mspack_create_kwaj_decompressor(None)
if not kd:
    raise SystemExit("failed to create mskwaj_decompressor")

DECOMP = ctypes.CFUNCTYPE(
    ctypes.c_int, ctypes.POINTER(KwajDecompressor),
    ctypes.c_char_p, ctypes.c_char_p)(kd.contents.decompress)
LASTERR = ctypes.CFUNCTYPE(
    ctypes.c_int, ctypes.POINTER(KwajDecompressor))(kd.contents.last_error)


def expand(src, dst):
    err = DECOMP(kd, os.fsencode(src), os.fsencode(dst))
    if err != 0:
        raise SystemExit(f"FAIL {src}: MSPACK_ERR={err} last_error={LASTERR(kd)}")
    print(f"OK {src} -> {dst} ({os.path.getsize(dst)} bytes)")


def main():
    args = sys.argv[1:]
    if len(args) % 2:
        raise SystemExit("need <in> <out> pairs")
    for i in range(0, len(args), 2):
        expand(args[i], args[i + 1])
    lib.mspack_destroy_kwaj_decompressor(kd)


if __name__ == "__main__":
    main()
