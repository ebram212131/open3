#!/usr/bin/env python3
"""NE (16-bit Windows) resource directory parser for Open31 clean-room RE.

Original implementation written from the documented NE resource file
format (public spec / wine-like knowledge); no Microsoft code is copied.

Decodes: MENU (type 4), DIALOG (5), STRING (6) tables and lists all
resources; extracts icons (type 3 + group 14) as .ico and .png.

Usage:
  ne_res.py list   FILE...
  ne_res.py dump   FILE [OUTDIR]
  ne_res.py icons  FILE OUTDIR
"""
import os
import struct
import sys

TYPE_NAMES = {1: "CURSOR", 2: "BITMAP", 3: "ICON", 4: "MENU", 5: "DIALOG",
              6: "STRING", 7: "FONTDIR", 8: "FONT", 9: "ACCELERATOR",
              10: "RCDATA", 11: "MESSAGE", 12: "GROUP_CURSOR",
              14: "GROUP_ICON", 16: "VERSION"}

# control classes for 16-bit dialog items
CTRL_CLASSES = {0x80: "BUTTON", 0x81: "EDIT", 0x82: "STATIC",
                0x83: "LISTBOX", 0x84: "SCROLLBAR", 0x85: "COMBOBOX"}


def load_ne(path):
    data = open(path, "rb").read()
    if data[:2] != b"MZ":
        raise ValueError("not MZ")
    ne_off = struct.unpack_from("<I", data, 0x3C)[0]
    if data[ne_off:ne_off + 2] != b"NE":
        raise ValueError("not NE")
    # NE header layout (CRC is dword at 0x08):
    #   0x22 segment table, 0x24 resource table, 0x32 file alignment shift
    res_off = struct.unpack_from("<H", data, ne_off + 0x24)[0]
    shift = struct.unpack_from("<H", data, ne_off + 0x32)[0]
    pos = ne_off + res_off
    type_count = struct.unpack_from("<H", data, pos)[0]
    pos += 2
    res = []
    for _ in range(type_count):
        tid, cnt, _res = struct.unpack_from("<HHI", data, pos)
        pos += 8
        for _ in range(cnt):
            # Windows 3.11 RC emits 12-byte NAMEINFO: off,len,flags,id,pad
            off, ln, flags, name_id = struct.unpack_from("<HHHH", data, pos)
            pos += 12
            res.append({
                "type": tid & 0x7FFF,
                "off": off << shift,
                "len": ln << shift,
                "flags": flags,
                "id": name_id & 0x7FFF,
                "named": bool(name_id & 0x8000),
            })
    return data, res


def read_sz(data, pos):
    end = data.index(b"\x00", pos)
    s = data[pos:end].decode("latin-1")
    return s, end + 1


def decode_menu(blob):
    """16-bit MENUTEMPLATE -> nested list."""
    pos = 4  # skip version + offset words
    def walk(pos, depth, out):
        while True:
            flags = struct.unpack_from("<H", blob, pos)[0]
            pos += 2
            end = bool(flags & 0x80)
            popup = bool(flags & 0x10)
            if popup:
                text, pos = read_sz(blob, pos)
                out.append(("popup", depth, text))
                pos = walk(pos, depth + 1, out)
            else:
                mid = struct.unpack_from("<H", blob, pos)[0]
                pos += 2
                text, pos = read_sz(blob, pos)
                out.append(("item", depth, mid, text))
            if end:
                return pos
    walk(pos, 0, (out := []))
    return out


STYLE_FLAGS = [(0x10, "POPUP"), (0x04, "GRAYED"), (0x02, "DISABLED"),
               (0x08, "CHECKED"), (0x20, "MENUBARBREAK"), (0x40, "MENUBREAK"),
               (0x4000, "HELP")]


def menu_text(items):
    lines = []
    for it in items:
        kind, depth = it[0], it[1]
        pad = "  " * depth
        if kind == "popup":
            fl = [n for b, n in STYLE_FLAGS if it[2].startswith("|") or False]
            lines.append(f"{pad}POPUP  \"{it[2]}\"")
        else:
            mid, text = it[2], it[3]
            lines.append(f"{pad}ITEM   id={mid:<4} \"{text}\"")
    return "\n".join(lines)


def decode_dialog(blob):
    pos = 0
    style, dit = struct.unpack_from("<II", blob, pos)
    pos += 8
    citems = struct.unpack_from("<H", blob, pos)[0]
    pos += 2
    x, y, cx, cy = struct.unpack_from("<hhhh", blob, pos)
    pos += 8
    b = blob[pos]; pos += 1
    menu = ""
    if b == 0xFF:
        menu, pos = read_sz(blob, pos)
    cls = ""
    b = blob[pos]; pos += 1
    if b == 0xFF:
        cls, pos = read_sz(blob, pos)
    caption, pos = read_sz(blob, pos)
    font = None
    if style & 0x40:  # DS_SETFONT
        fh = struct.unpack_from("<H", blob, pos)[0]
        pos += 2
        fname, pos = read_sz(blob, pos)
        font = (fh, fname)
    items = []
    for _ in range(citems):
        ix, iy, icx, icy, iid = struct.unpack_from("<hhhhH", blob, pos)
        pos += 10
        istyle = struct.unpack_from("<I", blob, pos)[0]
        pos += 4
        b = blob[pos]; pos += 1
        if b == 0xFF:
            icls, pos = read_sz(blob, pos)
        else:
            icls = CTRL_CLASSES.get(b, f"cls:{b:02x}")
        title, pos = read_sz(blob, pos)
        extra = None
        # Win16 rule: trailing creation-data word when style bits 0..1 set
        if istyle & 0x03 and pos + 2 <= len(blob):
            extra = struct.unpack_from("<H", blob, pos)[0]
            pos += 2
        items.append({"x": ix, "y": iy, "w": icx, "h": icy, "id": iid,
                      "style": istyle, "class": icls, "text": title,
                      "extra": extra})
    return {"style": style, "rect": (x, y, cx, cy), "menu": menu,
            "class": cls, "caption": caption, "font": font, "items": items}


def dlg_text(d):
    out = [f"DIALOG \"{d['caption']}\"  rect={d['rect']}  style=0x{d['style']:08x}"
           + (f"  font={d['font']}" if d['font'] else "")
           + (f"  menu={d['menu']}" if d['menu'] else "")]
    for it in d["items"]:
        out.append(f"  ctrl class={it['class']:<8} id={it['id']:<5} "
                   f"rect=({it['x']},{it['y']},{it['w']},{it['h']}) "
                   f"style=0x{it['style']:08x} text=\"{it['text']}\""
                   + (f" extra={it['extra']}" if it['extra'] is not None else ""))
    return "\n".join(out)


def decode_strings(blob):
    """STRINGTABLE block: id word, then 16 (len,utf16) entries."""
    base_id = struct.unpack_from("<H", blob, 0)[0]
    pos, out = 2, []
    for i in range(16):
        if pos + 2 > len(blob):
            break
        ln = struct.unpack_from("<H", blob, pos)[0]
        pos += 2
        if ln:
            s = blob[pos:pos + ln * 2].decode("utf-16-le", errors="replace")
            out.append((base_id + i, s))
        pos += ln * 2
    return out


def extract_icons(path, outdir, prefix):
    data, res = load_ne(path)
    os.makedirs(outdir, exist_ok=True)
    # find group icons
    groups = {}
    for r in res:
        if r["type"] == 14:
            groups[r["id"]] = r
    written = []
    for gid, g in sorted(groups.items()):
        blob = data[g["off"]:g["off"] + g["len"]]
        cnt = struct.unpack_from("<H", blob, 0)[0]
        ico_name = f"{prefix}_grp{gid}.ico"
        png_name = f"{prefix}_grp{gid}.png"
        ico_path = os.path.join(outdir, ico_name)
        entries = []
        for i in range(cnt):
            e = blob[6 + i * 14: 6 + (i + 1) * 14]
            w, h, cc, _r, planes, bc, size, rid = struct.unpack_from("<BBBBHHIH", e, 0)
            # locate RT_ICON rid
            for r in res:
                if r["type"] == 3 and r["id"] == rid:
                    entries.append((w or 256, h or 256, cc, planes, bc, size,
                                    data[r["off"]:r["off"] + r["len"]]))
                    break
        with open(ico_path, "wb") as f:
            f.write(struct.pack("<HHH", 0, 1, len(entries)))
            body_off = 6 + 16 * len(entries)
            for w, h, cc, planes, bc, size, d in entries:
                f.write(struct.pack("<BBBBHHII", w & 0xFF, h & 0xFF, cc, 0,
                                    planes, bc, len(d), body_off))
                body_off += len(d)
            for _, _, _, _, _, _, d in entries:
                f.write(d)
        written.append(ico_path)
        # PNG via pillow (ico reader)
        try:
            from PIL import Image
            im = Image.open(ico_path)
            im.save(os.path.join(outdir, png_name))
        except Exception as e:
            print("  png-fail", ico_name, e)
    return written


def main():
    cmd, *args = sys.argv[1:]
    if cmd == "icons":
        path, outdir = args[0], args[1]
        prefix = os.path.splitext(os.path.basename(path))[0].lower()
        for w in extract_icons(path, outdir, prefix):
            print("wrote", w)
    elif cmd == "list":
        for path in args:
            data, res = load_ne(path)
            print(f"== {os.path.basename(path)} ==")
            for r in res:
                tn = TYPE_NAMES.get(r["type"], f"type{r['type']}")
                print(f"  {tn:<12} id={r['id']:<4} off=0x{r['off']:05x} len=0x{r['len']:05x} flags=0x{r['flags']:04x}")
    elif cmd == "dump":
        path = args[0]
        outdir = args[1] if len(args) > 1 else "."
        os.makedirs(outdir, exist_ok=True)
        base = os.path.splitext(os.path.basename(path))[0]
        data, res = load_ne(path)
        menus, dialogs, strings, other = [], [], [], []
        for r in res:
            blob = data[r["off"]:r["off"] + r["len"]]
            tn = TYPE_NAMES.get(r["type"], f"type{r['type']}")
            try:
                if r["type"] == 4:
                    menus.append((r["id"], menu_text(decode_menu(blob))))
                elif r["type"] == 5:
                    dialogs.append((r["id"], dlg_text(decode_dialog(blob))))
                elif r["type"] == 6:
                    for sid, s in decode_strings(blob):
                        if s.strip():
                            strings.append((sid, s))
                else:
                    other.append(f"{tn} id={r['id']} len=0x{r['len']:x}")
            except Exception as e:
                other.append(f"{tn} id={r['id']} PARSE-FAIL {e}")
        with open(os.path.join(outdir, f"{base}.menus.txt"), "w") as f:
            for rid, t in menus:
                f.write(f"===== MENU id={rid} =====\n{t}\n\n")
        with open(os.path.join(outdir, f"{base}.dialogs.txt"), "w") as f:
            for rid, t in dialogs:
                f.write(f"===== DIALOG id={rid} =====\n{t}\n\n")
        with open(os.path.join(outdir, f"{base}.strings.txt"), "w") as f:
            for sid, s in strings:
                f.write(f"{sid}: {s}\n")
        with open(os.path.join(outdir, f"{base}.resources.txt"), "w") as f:
            f.write("\n".join(other))
        print(f"{base}: {len(menus)} menus, {len(dialogs)} dialogs, "
              f"{len(strings)} strings, {len(other)} other resources")
    else:
        print(__doc__)
        sys.exit(1)


if __name__ == "__main__":
    main()
