#!/usr/bin/env python3
"""Fetch Debian trixie GTK4 dev closure without root into ~/opt/root (dpkg -x)."""
import lzma, os, subprocess, sys, urllib.request, re

DEBS = os.path.expanduser("~/opt/debs")
ROOT = os.path.expanduser("~/opt/root")
URL_INDEX = "https://deb.debian.org/debian/dists/trixie/main/binary-amd64/Packages.xz"
BASE = "https://deb.debian.org/debian/"
SEEDS = ["libgtk-4-dev", "libgraphene-1.0-dev", "libglib2.0-dev", "libcairo2-dev",
         "libpango1.0-dev", "libgdk-pixbuf-2.0-dev", "libharfbuzz-dev", "libepoxy-dev",
         "rizin", "cabextract", "libarchive-tools", "file",
         "openjdk-25-jdk-headless", "xvfb", "mtools", "p7zip-full",
         "netpbm", "x11-apps"]

os.makedirs(DEBS, exist_ok=True)
os.makedirs(ROOT, exist_ok=True)

def fetch(url, dest):
    if os.path.exists(dest) and os.path.getsize(dest) > 0:
        return
    print("GET", url, flush=True)
    req = urllib.request.Request(url, headers={"User-Agent": "Open31-build/1.0"})
    with urllib.request.urlopen(req, timeout=180) as r, open(dest + ".part", "wb") as f:
        while True:
            b = r.read(1 << 20)
            if not b: break
            f.write(b)
    os.replace(dest + ".part", dest)

def parse_index(path):
    pkgs, provides = {}, {}
    cur = {}
    with lzma.open(path, "rt", encoding="utf-8", errors="replace") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line:
                if cur.get("Package"):
                    pkgs[cur["Package"]] = cur
                    for p in re.split(r",", cur.get("Provides", "")):
                        p = p.split("(")[0].strip()
                        if p and p not in provides:
                            provides[p] = cur["Package"]
                    cur = {}
                continue
            if line[0] in " \t" and cur:
                k = next(iter(cur))
                cur[k] += "\n" + line.strip()
                continue
            if ":" in line:
                k, v = line.split(":", 1)
                cur[k.strip()] = v.strip()
    if cur.get("Package"):
        pkgs[cur["Package"]] = cur
    return pkgs, provides

def dep_names(field):
    out = []
    for chunk in re.split(r",", field or ""):
        chunk = chunk.strip()
        if not chunk: continue
        first = chunk.split("|")[0].strip()
        name = re.sub(r"\s*\(.*$", "", first).strip()
        name = name.split(":")[0].strip()
        if name: out.append(name)
    return out

def resolve(seeds, pkgs, provides):
    todo, seen, order = list(seeds), set(), []
    while todo:
        n = todo.pop(0)
        if n in seen: continue
        seen.add(n)
        real = n if n in pkgs else provides.get(n)
        if not real or real not in pkgs:
            continue
        if real not in order:
            order.append(real)
        st = pkgs[real]
        for d in dep_names(st.get("Depends", "")) + dep_names(st.get("Pre-Depends", "")):
            if d not in seen:
                todo.append(d)
    return order

idx_xz = os.path.join(DEBS, "Packages.xz")
fetch(URL_INDEX, idx_xz)
pkgs, provides = parse_index(idx_xz)
print(f"index: {len(pkgs)} packages")

order = resolve(SEEDS, pkgs, provides)
print(f"closure: {len(order)} packages")

n = 0
for name in order:
    fn = pkgs[name]["Filename"]
    dest = os.path.join(DEBS, os.path.basename(fn))
    try:
        fetch(BASE + fn, dest)
        n += 1
    except Exception as e:
        print("  DL-FAIL", name, e)
print(f"downloaded {n} debs")

debs = sorted(f for f in os.listdir(DEBS) if f.endswith(".deb"))
for i, f in enumerate(debs):
    subprocess.run(["dpkg", "-x", os.path.join(DEBS, f), ROOT],
                   check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
print(f"extracted {len(debs)} debs -> {ROOT}")

env = dict(os.environ,
           PKG_CONFIG_SYSROOT_DIR=ROOT,
           PKG_CONFIG_PATH=f"{ROOT}/usr/lib/x86_64-linux-gnu/pkgconfig")
for m in ["gtk4", "graphene-1.0", "glib-2.0", "cairo", "pango", "gdk-pixbuf-2.0", "cairo-gobject"]:
    r = subprocess.run(["pkg-config", "--modversion", m], env=env,
                       capture_output=True, text=True)
    print(f"{m}: {r.stdout.strip() or 'MISSING'}")
