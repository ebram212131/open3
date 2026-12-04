#!/bin/bash
# build_appimage.sh — build Open31 AppImage (root-less, no FUSE required at build time).
#
# This script:
#   1. Assembles the AppDir from the freshly built open31 binary + assets + GTK4/VTE/ALSA .so libs
#      (collected via apt download + dpkg-deb -x into build/prefix — see scripts/env.sh).
#   2. Runs appimagetool with the official Type 2 runtime.
#   3. The resulting AppImage works on every x86_64 Linux via the launcher's
#      --appimage-extract-and-run fallback (no FUSE needed at runtime).
#
# Usage:  scripts/build_appimage.sh [version]
#   version defaults to "v0.2.2"
#
# Output: download/Open31-<version>-x86_64.AppImage

set -euo pipefail

# ---------- setup ----------
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
BUILD_ROOT="${BUILD_ROOT:-$ROOT/../build}"
PREFIX="$BUILD_ROOT/prefix"
TOOLS="$BUILD_ROOT/tools"
OPEN31_DIR="$ROOT/open31"

VERSION="${1:-v0.2.2}"
OUT_DIR="$ROOT/download"
APPDIR="$BUILD_ROOT/Open31.AppDir"
APPIMAGE_NAME="Open31-${VERSION}-x86_64.AppImage"
APPIMAGE_OUT="$OUT_DIR/$APPIMAGE_NAME"

# Source the env (sets PKG_CONFIG_PATH, LD_LIBRARY_PATH, etc.)
. "$HERE/env.sh"

mkdir -p "$OUT_DIR" "$BUILD_ROOT"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/lib/x86_64-linux-gnu" \
         "$APPDIR/usr/share/open31/assets" \
         "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
         "$APPDIR/usr/share/applications"

log() { printf 'build_appimage: %s\n' "$*"; }

# ---------- 1. binary ----------
log "Copying open31 release binary..."
BUILT_BIN="$OPEN31_DIR/target/release/open31"
if [ ! -x "$BUILT_BIN" ]; then
    log "ERROR: $BUILT_BIN not found. Run 'cargo build --release' first."
    exit 1
fi
cp -a "$BUILT_BIN" "$APPDIR/usr/bin/open31"
strip --strip-all "$APPDIR/usr/bin/open31" 2>/dev/null || true

# Also include the open31-session wrapper
cp -a "$OPEN31_DIR/open31-session" "$APPDIR/usr/bin/open31-session"
chmod +x "$APPDIR/usr/bin/open31-session"

# ---------- 2. assets ----------
log "Copying assets (icons, sounds)..."
cp -a "$OPEN31_DIR/assets/." "$APPDIR/usr/share/open31/assets/"

# ---------- 3. runtime libraries ----------
log "Collecting runtime .so files from build prefix..."
LIBDST="$APPDIR/usr/lib/x86_64-linux-gnu"

# First, find all the libraries the open31 binary actually needs (transitively).
# We use LD_LIBRARY_PATH + ldd to resolve every dependency, then copy each one
# plus its symlinks from the prefix. This guarantees portability on every
# x86_64 Linux (Fedora, Arch, openSUSE, etc.) — host libs are NOT relied on.
NEEDED_LIBS=$( (LD_LIBRARY_PATH="$PREFIX/usr/lib/x86_64-linux-gnu" \
                ldd "$BUILT_BIN" 2>/dev/null || true) \
              | awk '/=> \// {print $3}' \
              | sort -u)

copy_lib_resolved() {
    local src="$1"
    [ -e "$src" ] || return 0
    local real
    real=$(readlink -f "$src")
    [ -e "$real" ] || return 0
    # Copy the real file (resolved) to its basename
    local real_bn
    real_bn=$(basename "$real")
    cp -aL "$real" "$LIBDST/$real_bn" 2>/dev/null || true
    # Now recreate every symlink that points to this real file
    local real_dir
    real_dir=$(dirname "$real")
    for lnk in "$real_dir"/*; do
        [ -L "$lnk" ] || continue
        local tgt
        tgt=$(readlink -f "$lnk" 2>/dev/null) || continue
        [ "$tgt" = "$real" ] || continue
        local lnk_bn
        lnk_bn=$(basename "$lnk")
        ln -sf "$real_bn" "$LIBDST/$lnk_bn" 2>/dev/null || true
    done
}

log "Resolving transitive deps via ldd..."
for lib in $NEEDED_LIBS; do
    copy_lib_resolved "$lib"
done

# Also bundle the well-known loaders / module .so files that GTK needs at runtime
# (these are dlopened, so ldd doesn't catch them).
log "Copying GTK4 / gdk-pixbuf / gio modules..."
mkdir -p "$APPDIR/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0/media-modules" \
         "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders" \
         "$APPDIR/usr/lib/x86_64-linux-gnu/gio/modules"

for d in "$PREFIX"/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0/*; do
    [ -e "$d" ] || continue
    bn=$(basename "$d")
    cp -arL "$d" "$APPDIR/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0/$bn" 2>/dev/null || true
done
for d in "$PREFIX"/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders/*; do
    [ -e "$d" ] || continue
    bn=$(basename "$d")
    cp -aL "$d" "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders/$bn" 2>/dev/null || true
done
for d in "$PREFIX"/usr/lib/x86_64-linux-gnu/gio/modules/*; do
    [ -e "$d" ] || continue
    bn=$(basename "$d")
    cp -aL "$d" "$APPDIR/usr/lib/x86_64-linux-gnu/gio/modules/$bn" 2>/dev/null || true
done

# Copy the loaders cache (it lists the bundled loaders)
if [ -f "$PREFIX/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache" ]; then
    cp -a "$PREFIX/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache" \
          "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache"
fi

log "Library count: $(ls "$LIBDST"/*.so* 2>/dev/null | wc -l)"

# ---------- 4. GTK data files ----------
log "Copying GTK4 data (schemas, pixbuf loaders, icons)..."
cp -a "$PREFIX/usr/share/glib-2.0" "$APPDIR/usr/share/" 2>/dev/null || true
cp -a "$PREFIX/usr/share/icons" "$APPDIR/usr/share/" 2>/dev/null || true
# Compile gsettings schemas
if [ -d "$APPDIR/usr/share/glib-2.0/schemas" ]; then
    glib-compile-schemas "$APPDIR/usr/share/glib-2.0/schemas" 2>/dev/null || true
fi

# gdk-pixbuf loaders
mkdir -p "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0"
cp -a "$PREFIX/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders" \
      "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/" 2>/dev/null || true
cp -a "$PREFIX/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache" \
      "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/" 2>/dev/null || true

# GTK4 modules
mkdir -p "$APPDIR/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0"
cp -ar "$PREFIX/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0/." \
       "$APPDIR/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0/" 2>/dev/null || true

# ---------- 5. desktop entry + icon ----------
log "Writing desktop entry + icon..."
cat > "$APPDIR/open31.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Open31
GenericName=Windows 3.1-style desktop
Comment=A Windows 3.1 desktop for Linux (Rust + GTK4)
Exec=open31
Icon=open31
Categories=Utility;System;Accessibility;
Keywords=windows 3.1;program manager;file manager;orca;accessibility;
StartupNotify=true
DESKTOP

# Find an icon for open31
ICON_SRC=""
for p in "$OPEN31_DIR/assets/icons/progman.png" \
         "$OPEN31_DIR/assets/icons/control.png" \
         "$OPEN31_DIR/open31.png" \
         "$ROOT/assets/open31.png"; do
    if [ -f "$p" ]; then ICON_SRC="$p"; break; fi
done
if [ -n "$ICON_SRC" ]; then
    cp -a "$ICON_SRC" "$APPDIR/open31.png"
    cp -a "$ICON_SRC" "$APPDIR/usr/share/icons/hicolor/256x256/apps/open31.png" 2>/dev/null || true
fi
ln -sf open31.png "$APPDIR/.DirIcon" 2>/dev/null || true

# ---------- 6. AppRun ----------
log "Writing AppRun..."
cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/bash
# AppRun for the Open31 AppImage.
# Sets up the library path, GTK theme, pixbuf loaders cache, and runs
# the bundled open31 binary.
set -e

HERE="$(dirname "$(readlink -f "$0")")"

export OPEN31_ASSETS="$HERE/usr/share/open31/assets"

# Bundle lib paths FIRST so AppImage's libs win over the host's.
export LD_LIBRARY_PATH="$HERE/usr/lib/x86_64-linux-gnu:$HERE/usr/lib:$LD_LIBRARY_PATH"

# Tell GTK where to find its modules, settings, pixbuf loaders, etc.
export XDG_DATA_DIRS="$HERE/usr/share:$XDG_DATA_DIRS"
export GDK_PIXBUF_MODULE_FILE="$HERE/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache"
export GTK_PATH="$HERE/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0"
export GTK_EXE_PREFIX="$HERE/usr"
export GDK_DEBUG=""

# Make sure setxkbmap / nmcli / xset / xdg-open / orca are findable.
export PATH="$HERE/usr/bin:$PATH"

# Set a baseline XKB layout if none is configured.
: "${XKB_DEFAULT_LAYOUT:=us}"
export XKB_DEFAULT_LAYOUT

# Force X11 — Open31 is an X11 desktop (its built-in WM uses x11rb).
export GDK_BACKEND=x11
export QT_QPA_PLATFORM=xcb 2>/dev/null || true

exec "$HERE/usr/bin/open31" "$@"
APPRUN
chmod +x "$APPDIR/AppRun"

# ---------- 7. AppStream metadata (optional but nice) ----------
mkdir -p "$APPDIR/usr/share/metainfo"
cat > "$APPDIR/usr/share/metainfo/open31.appdata.xml" <<'APPDATA'
<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>open31</id>
  <metadata_license>MIT</metadata_license>
  <project_license>MIT</project_license>
  <name>Open31</name>
  <summary>A Windows 3.1-style desktop for Linux</summary>
  <description>
    <p>Open31 is a Windows 3.1-style desktop shell for Linux, written in
       Rust + GTK4 (gtk4-rs), based on real reverse engineering of the
       Windows 3.11 retail binaries. It bundles its own EWMH window
       manager so it works as a real session from GDM/LightDM/SDDM/LXDM
       or startx.</p>
  </description>
  <launchable type="desktop-id">open31.desktop</launchable>
  <url type="homepage">https://github.com/ebram212131/open3</url>
  <provides>
    <binary>open31</binary>
  </provides>
</component>
APPDATA

# ---------- 8. Build the AppImage ----------
log "Building AppImage with appimagetool..."
APPIMAGETOOL="$TOOLS/squashfs-root/usr/bin/appimagetool"
RUNTIME="$TOOLS/runtime-x86_64"

if [ ! -x "$APPIMAGETOOL" ]; then
    log "ERROR: appimagetool not found at $APPIMAGETOOL"
    log "Run: cd $TOOLS && ./appimagetool-x86_64.AppImage --appimage-extract"
    exit 1
fi
if [ ! -f "$RUNTIME" ]; then
    log "ERROR: runtime not found at $RUNTIME"
    log "Run: cd $TOOLS && curl -L -o runtime-x86_64 https://github.com/AppImage/AppImageKit/releases/download/continuous/runtime-x86_64"
    exit 1
fi

# Use ARCHITECTURE env to make appimagetool happy
export ARCHITECTURE=x86_64
export APPIMAGETOOL_FORCE_NO_SIGN=1
# desktop-file-validate is in build/prefix/usr/bin (downloaded root-less)
export PATH="$PREFIX/usr/bin:$PATH"

# Run appimagetool (it needs to be invoked from its extracted dir for its libs)
cd "$TOOLS/squashfs-root"
"$APPIMAGETOOL" \
    --runtime-file "$RUNTIME" \
    --no-appstream \
    "$APPDIR" "$APPIMAGE_OUT" 2>&1 | tail -20 || {
    log "appimagetool failed"
    exit 1
}

log "AppImage built: $APPIMAGE_OUT ($(du -h "$APPIMAGE_OUT" | cut -f1))"
chmod +x "$APPIMAGE_OUT"
