#!/usr/bin/env python3
"""Expand Microsoft SZDD/KWAJ compressed setup files (files ending in `_`).
Self-validates against the original-size header. Usage:
  szdd_expand.py <in._ext> <out.ext>
"""
import struct
import sys


def szdd(data: bytes) -> bytes:
    orig_size = struct.unpack(">I", data[9:13])[0]
    pos = 13
    window = bytearray(b"\x20" * 4096)
    wpos = 4096 - 16
    out = bytearray()
    while len(out) < orig_size and pos < len(data):
        ctrl = data[pos]
        pos += 1
        for bit in range(8):
            if len(out) >= orig_size or pos >= len(data):
                break
            if ctrl & (1 << bit):
                b = data[pos]
                pos += 1
                out.append(b)
                window[wpos] = b
                wpos = (wpos + 1) % 4096
            else:
                if pos + 2 > len(data):
                    break
                b1 = data[pos]
                b2 = data[pos + 1]
                pos += 2
                dist = (((b2 & 0xF0) << 4) | b1) + 1
                length = (b2 & 0x0F) + 3
                src = (wpos - dist) % 4096
                for _ in range(length):
                    c = window[src]
                    out.append(c)
                    window[wpos] = c
                    wpos = (wpos + 1) % 4096
                    src = (src + 1) % 4096
    if len(out) != orig_size:
        raise ValueError(f"SZDD size mismatch: got {len(out)}, header says {orig_size}")
    return bytes(out)


def kwaj(data: bytes) -> bytes:
    # KWAJ: magic(4) + u16 unknown + u8 type + u8 lastchar + u32 size? (variant)
    # Only type 0 (raw) and 1 (LZ with same scheme) supported.
    off = 4
    # header length varies; find by scanning for pattern is unreliable -> try common layout
    # KWAJ header: 'KWAJ' + u16 sz(?) ... Use empirical: many Win31-era files are SZDD; if KWAJ found, bail.
    raise ValueError("KWAJ variant not supported by this helper")


def main():
    src, dst = sys.argv[1], sys.argv[2]
    data = open(src, "rb").read()
    magic = data[:4]
    try:
        out = szdd(data)
    except Exception as e:
        raise SystemExit(f"FAIL {src}: {e}")
    with open(dst, "wb") as f:
        f.write(out)
    head = out[:8]
    print(f"OK {src} -> {dst} ({len(out)} bytes) magic={head!r}")


if __name__ == "__main__":
    main()
