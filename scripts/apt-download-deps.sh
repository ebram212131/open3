#!/bin/bash
# apt-download-deps.sh — fetch every build/runtime dependency as .deb
# files WITHOUT root (the project-owner mandated build path:
# "وابستگی هر چیخواستی با apt download").
#
# Downloads the full recursive dependency closure of the GTK4 / VTE / ALSA
# dev packages and extracts everything into ~/build/prefix, which
# scripts/env.sh then points PKG_CONFIG_PATH / LD_LIBRARY_PATH at.

set -u

PREFIX="${PREFIX:-$HOME/build/prefix}"
DEBS="${DEBS:-$HOME/build/debs}"

mkdir -p "$DEBS" "$PREFIX"
cd "$DEBS"

echo "Computing the dependency closure (GTK4 + VTE4 + ALSA dev)..."
PKGS="$(apt-cache depends --recurse --no-recommends --no-suggests \
        --no-conflicts --no-breaks --no-replaces --no-enhances \
        libgtk-4-dev libvte-2.91-gtk4-dev libasound2-dev \
        | grep -E '^[a-zA-Z0-9]' | grep -v '^Depends' | sort -u)"
echo "closure size: $(echo "$PKGS" | wc -l) packages"

for p in $PKGS; do
    # already downloaded?
    ls ./"${p}"_*.deb >/dev/null 2>&1 && continue
    apt download "$p" >> "$HOME/build/download.log" 2>&1 \
        || echo "SKIP $p" >> "$HOME/build/skipped.log"
done
echo "debs downloaded: $(ls ./*.deb 2>/dev/null | wc -l)"

for d in ./*.deb; do
    [ -f "$d" ] || continue
    dpkg-deb -x "$d" "$PREFIX"
done

echo "Prefix ready: $PREFIX"
echo "Now: source scripts/env.sh && cargo build --release"
