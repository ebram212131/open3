#!/usr/bin/env python3
"""Expand Microsoft KWAJ-compressed setup files (Windows 3.x `_` files).

Faithful re-implementation of libmspack's kwajd.c (LGPL) logic for
methods: 0 = stored, 1 = XOR 0xFF, 3 = LZH. Method 2 (SZDD-in-KWAJ)
and 4 (MSZIP) are intentionally rejected with a clear message.

This is an original Python implementation written by reading the
algorithm; it is NOT a copy of Microsoft code.

Usage: kwaj_expand.py <input> <output>
"""
import struct
import sys


class BitReader:
    """MSB-first bit reader with end-of-stream fake-bit guard."""

    def __init__(self, data, start):
        self.data = data
        self.pos = start
        self.bit_buffer = 0
        self.bits_left = 0
        self.input_end = 0  # fake padding bits introduced so far

    def _read_input(self):
        if self.pos >= len(self.data):
            self.input_end += 8
            self.bit_buffer = (self.bit_buffer << 8) | 0
            self.bits_left += 8
            return
        self.bit_buffer = (self.bit_buffer << 8) | self.data[self.pos]
        self.pos += 1
        self.bits_left += 8

    def read_bits(self, n):
        while self.bits_left < n:
            self._read_input()
        val = (self.bit_buffer >> (self.bits_left - n)) & ((1 << n) - 1)
        self.bits_left -= n
        return val

    def ended(self):
        return self.input_end > 0 and self.bits_left < self.input_end


def canonical_codes(lens):
    """Standard canonical Huffman assignment (increasing length, then
    increasing symbol index) - same ordering as libmspack's
    make_decode_table()."""
    max_len = max(lens) if lens else 0
    blcount = [0] * (max_len + 1)
    for l in lens:
        blcount[l] += 1
    code = 0
    next_code = [0] * (max_len + 2)
    for bits in range(1, max_len + 1):
        code = (code + blcount[bits - 1]) << 1
        next_code[bits] = code
    out = []
    for sym, l in enumerate(lens):
        out.append((l, next_code[l]))
        next_code[l] += 1
    return out


def build_decode_map(lens):
    m = {}
    for sym, (l, c) in enumerate(canonical_codes(lens)):
        if l:
            m[(l, c)] = sym
    return m


def read_huffsym(br, decmap):
    """Bit-at-a-time canonical decode; returns None at clean stream end."""
    code = 0
    length = 0
    while True:
        if br.ended():
            return None
        code = (code << 1) | br.read_bits(1)
        length += 1
        if length > 16:
            raise ValueError("bad huffman code")
        sym = decmap.get((length, code))
        if sym is not None:
            return sym


def read_lens(br, typ, numsyms):
    """Symbol length table encodings (kwajd.c lzh_read_lens)."""
    lens = [0] * numsyms
    if typ == 0:
        c = {16: 4, 32: 5, 64: 6, 256: 8}[numsyms]
        lens = [c] * numsyms
    elif typ == 1:
        c = br.read_bits(4)
        lens[0] = c
        for i in range(1, numsyms):
            sel = br.read_bits(1)
            if sel == 0:
                lens[i] = c
            else:
                sel = br.read_bits(1)
                if sel == 0:
                    c += 1
                    lens[i] = c
                else:
                    c = br.read_bits(4)
                    lens[i] = c
    elif typ == 2:
        c = br.read_bits(4)
        lens[0] = c
        for i in range(1, numsyms):
            sel = br.read_bits(2)
            if sel == 3:
                c = br.read_bits(4)
            else:
                c = c + sel - 1
            lens[i] = c
    elif typ == 3:
        for i in range(numsyms):
            lens[i] = br.read_bits(4)
    else:
        raise ValueError(f"unsupported length encoding type {typ}")
    return lens


def lzh_decompress(data, start):
    br = BitReader(data, start)
    window = bytearray(b"\x20" * 4096)
    pos = 0
    out = bytearray()
    lit_run = 0

    # 6 four-bit encoding types; 24 bits = byte alignment; only 5 used
    types = [br.read_bits(4) for _ in range(6)]

    # length tables are read CONTINUOUSLY in the bitstream (the
    # STORE_BITS/RESTORE_BITS in kwajd.c is register plumbing, not
    # byte alignment)
    m_matchlen1 = build_decode_map(read_lens(br, types[0], 16))
    m_matchlen2 = build_decode_map(read_lens(br, types[1], 16))
    m_litlen = build_decode_map(read_lens(br, types[2], 32))
    m_offset = build_decode_map(read_lens(br, types[3], 64))
    m_literal = build_decode_map(read_lens(br, types[4], 256))

    while True:
        decmap = m_matchlen2 if lit_run else m_matchlen1
        ln = read_huffsym(br, decmap)
        if ln is None:
            break
        if ln > 0:
            length = ln + 2
            lit_run = 0
            j = read_huffsym(br, m_offset)
            if j is None:
                break
            offset = (j << 6) | br.read_bits(6)
            if br.ended():
                break
            for _ in range(length):
                window[pos] = window[(pos + 4096 - offset) & 4095]
                out.append(window[pos])
                pos = (pos + 1) & 4095
        else:
            length = read_huffsym(br, m_litlen)
            if length is None:
                break
            length += 1
            lit_run = 0 if length == 32 else 1
            done = False
            for _ in range(length):
                j = read_huffsym(br, m_literal)
                if j is None:
                    done = True
                    break
                window[pos] = j
                out.append(j)
                pos = (pos + 1) & 4095
            if done or br.ended():
                break
    return bytes(out)


MSKWAJ_HDR_HASLENGTH = 0x01
MSKWAJ_HDR_HASUNKNOWN1 = 0x02
MSKWAJ_HDR_HASUNKNOWN2 = 0x04
MSKWAJ_HDR_HASFILENAME = 0x08
MSKWAJ_HDR_HASFILEEXT = 0x10
MSKWAJ_HDR_HASEXTRATEXT = 0x20


def read_header(data):
    if data[:4] != b"KWAJ" or struct.unpack("<I", data[4:8])[0] != 0xD127F088:
        raise ValueError("not a KWAJ file")
    comp_type, data_offset, headers = struct.unpack("<HHH", data[8:14])
    off = 14
    length = 0
    filename = ""
    if headers & MSKWAJ_HDR_HASLENGTH:
        length = struct.unpack("<I", data[off:off + 4])[0]
        off += 4
    if headers & MSKWAJ_HDR_HASUNKNOWN1:
        off += 2
    if headers & MSKWAJ_HDR_HASUNKNOWN2:
        n = struct.unpack("<H", data[off:off + 2])[0]
        off += 2 + n
    if headers & (MSKWAJ_HDR_HASFILENAME | MSKWAJ_HDR_HASFILEEXT):
        parts = []
        if headers & MSKWAJ_HDR_HASFILENAME:
            end = data.index(b"\x00", off, off + 9)
            parts.append(data[off:end].decode("ascii", "replace"))
            off = end + 1
        if headers & MSKWAJ_HDR_HASFILEEXT:
            end = data.index(b"\x00", off, off + 4)
            parts.append(data[off:end].decode("ascii", "replace"))
            off = end + 1
        filename = ".".join(parts)
    if headers & MSKWAJ_HDR_HASEXTRATEXT:
        n = struct.unpack("<H", data[off:off + 2])[0]
        off += 2 + n
    return comp_type, data_offset, length, filename


def expand(src, dst):
    data = open(src, "rb").read()
    comp_type, start, length, filename = read_header(data)
    if comp_type == 0:
        out = data[start:]
    elif comp_type == 1:
        out = bytes(b ^ 0xFF for b in data[start:])
    elif comp_type == 3:
        out = lzh_decompress(data, start)
    else:
        raise SystemExit(f"FAIL {src}: unsupported comp_type {comp_type}")
    if length and len(out) != length:
        raise SystemExit(f"FAIL {src}: size mismatch got {len(out)} want {length}")
    with open(dst, "wb") as f:
        f.write(out)
    print(f"OK {src} -> {dst} ({len(out)} bytes) method={comp_type} origname={filename!r}")


if __name__ == "__main__":
    expand(sys.argv[1], sys.argv[2])
