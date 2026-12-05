#!/usr/bin/env bash
# Fetch GTK4 dev+runtime packages without root: full closure -> dpkg -x into ~/opt/root
set -uo pipefail
# PREFIX can override the extraction target (must match scripts/env.sh)
ROOT="${PREFIX:-$HOME/opt/root}"
DEBS="${DEBS_DIR:-$HOME/opt/debs}"
mkdir -p "$ROOT" "$DEBS"
cd "$DEBS" || exit 1

# libvte-2.91-gtk4-dev: vte4 crate (terminal widget)
# libasound2-dev: rodio/cpal ALSA backend (audio)
SEEDS="libgtk-4-dev libgraphene-1.0-dev libglib2.0-dev libcairo2-dev libpango1.0-dev libgdk-pixbuf-2.0-dev libharfbuzz-dev libepoxy-dev libvte-2.91-gtk4-dev libasound2-dev"

echo "== resolving closure =="
CANDS=""
for s in $SEEDS; do
  C="$CANDS $(apt-cache depends --recurse --no-recommends --no-suggests --no-conflicts --no-breaks --no-replaces --no-enhances "$s" \
      | awk '/^[A-Za-z0-9]/ {print $1} /^ {2}Depends:/ {print $2}' | grep -v '[<>]' | sort -u)"
done
CANDS=$(echo $CANDS | tr ' ' '\n' | sort -u | grep -v '^$' || true)
echo "candidates: $(echo $CANDS | wc -w) packages"

echo "== downloading =="
for p in $CANDS; do
  if apt-get download "$p" >/dev/null 2>&1; then :; else echo "  skip (virtual/na): $p"; fi
done
echo "downloaded debs: $(ls ./*.deb 2>/dev/null | wc -l)"

echo "== extracting =="
for f in ./*.deb; do
  dpkg -x "$f" "$ROOT/" 2>/dev/null || echo "  x-fail: $f"
done

echo "== disk =="
df -h "$HOME" | tail -1
du -sh "$ROOT" 2>/dev/null

echo "== pkg-config check =="
export PKG_CONFIG_SYSROOT_DIR="$ROOT"
export PKG_CONFIG_PATH="$ROOT/usr/lib/x86_64-linux-gnu/pkgconfig"
for m in gtk4 graphene-1.0 glib-2.0 cairo pango gdk-pixbuf-2.0; do
  printf "%s: %s\n" "$m" "$(pkg-config --modversion $m 2>/dev/null || echo MISSING)"
done
ls "$ROOT/usr/lib/x86_64-linux-gnu/libgtk-4.so"* 2>/dev/null | head -2
