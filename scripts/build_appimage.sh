#!/bin/bash
# build_appimage.sh — build the Open31 v1.1.0 AppImage with the FUSE 3
# runtime embedded, bundling ALL NINE open31-* binaries plus the GTK4
# runtime libraries.
#
# Usage:  scripts/build_appimage.sh [version]     (default v1.1.0)
# Output: download/Open31-<version>-x86_64.AppImage
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
BUILD_ROOT="${BUILD_ROOT:-$HOME/build}"
PREFIX="${PREFIX:-$BUILD_ROOT/prefix}"
TOOLS="${APPIMAGETOOL_DIR:-$BUILD_ROOT/tools}"

VERSION="${1:-v1.1.0}"
OUT_DIR="${OUT_DIR:-$ROOT/download}"
APPDIR="$BUILD_ROOT/Open31.AppDir"
APPIMAGE_NAME="Open31-${VERSION}-x86_64.AppImage"
APPIMAGE_OUT="$OUT_DIR/$APPIMAGE_NAME"

. "$HERE/env.sh"

log() { printf 'build_appimage: %s\n' "$*"; }

# ---------- 0. appimagetool + FUSE3 runtime ----------
mkdir -p "$TOOLS" "$OUT_DIR"
APPIMAGETOOL_AI="$TOOLS/appimagetool-x86_64.AppImage"
RUNTIME="$TOOLS/runtime-x86_64"
if [ ! -f "$APPIMAGETOOL_AI" ]; then
    log "Downloading appimagetool (continuous) from GitHub..."
    curl -sL -o "$APPIMAGETOOL_AI" \
        "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
fi
if [ ! -f "$RUNTIME" ]; then
    log "Downloading type2-runtime (continuous = FUSE 3)..."
    curl -sL -o "$RUNTIME" \
        "https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64"
fi
chmod +x "$APPIMAGETOOL_AI" "$RUNTIME"

if strings "$RUNTIME" 2>/dev/null | grep 'FUSERMOUNT_PROG' >/dev/null; then
    log "Runtime check: FUSE 3 runtime confirmed"
else
    log "ERROR: runtime does not look like the FUSE3 patched runtime"
    exit 1
fi

if [ ! -x "$TOOLS/squashfs-root/usr/bin/appimagetool" ]; then
    log "Extracting appimagetool (one-time, build tooling)..."
    ( cd "$TOOLS" && "$APPIMAGETOOL_AI" --appimage-extract >/dev/null 2>&1 )
fi
APPIMAGETOOL="$TOOLS/squashfs-root/usr/bin/appimagetool"

# ---------- 1. build the workspace ----------
log "Building the workspace (release)..."
( cd "$ROOT" && cargo build --release )

TARGET="$ROOT/target/release"
BINS=(open31 open31-winfile open31-notepad open31-cardfile open31-control
      open31-calc open31-clock open31-write open31-dos)
for b in "${BINS[@]}"; do
    if [ ! -x "$TARGET/$b" ]; then
        log "ERROR: $TARGET/$b not found."
        exit 1
    fi
done

# ---------- 2. AppDir skeleton ----------
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/lib/x86_64-linux-gnu" \
         "$APPDIR/usr/share/open31/assets" \
         "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
         "$APPDIR/usr/share/applications"

log "Copying the 9 open31 binaries..."
for b in "${BINS[@]}"; do
    cp -a "$TARGET/$b" "$APPDIR/usr/bin/$b"
    strip --strip-all "$APPDIR/usr/bin/$b" 2>/dev/null || true
done
cp -a "$ROOT/install/open31-session" "$APPDIR/usr/bin/open31-session"
chmod +x "$APPDIR/usr/bin/open31-session"

log "Copying assets (icons, sounds)..."
cp -a "$ROOT/assets/." "$APPDIR/usr/share/open31/assets/"

# ---------- 3. runtime libraries ----------
log "Collecting runtime .so files from the prefix..."
LIBDST="$APPDIR/usr/lib/x86_64-linux-gnu"

ALL_NEEDED=""
for b in "${BINS[@]}"; do
    ALL_NEEDED="$ALL_NEEDED $(
        (LD_LIBRARY_PATH="$PREFIX/usr/lib/x86_64-linux-gnu" \
         ldd "$TARGET/$b" 2>/dev/null || true) \
        | awk '/=> \// {print $3}'
    )"
done
NEEDED_LIBS=$(echo "$ALL_NEEDED" | tr ' ' '\n' \
    | grep -vE '/(ld-linux|libc\.so|libm\.so|libpthread\.so|libdl\.so|librt\.so|libresolv\.so|libanl\.so|libutil\.so|libnsl\.so|libnss_[a-z0-9]+\.so|libstdc\+\+\.so|libgcc_s\.so)' \
    | sort -u)

copy_lib_resolved() {
    local src="$1"
    [ -e "$src" ] || return 0
    local real
    real=$(readlink -f "$src")
    [ -e "$real" ] || return 0
    local real_bn
    real_bn=$(basename "$real")
    cp -aL "$real" "$LIBDST/$real_bn" 2>/dev/null || true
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

# GTK4 / gdk-pixbuf / gio modules GTK dlopens at runtime
log "Copying GTK4 / gdk-pixbuf / gio modules..."
mkdir -p "$APPDIR/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0" \
         "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders" \
         "$APPDIR/usr/lib/x86_64-linux-gnu/gio/modules"
for d in "$PREFIX"/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0/*; do
    [ -e "$d" ] || continue
    cp -arL "$d" "$APPDIR/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0/$(basename "$d")" 2>/dev/null || true
done
for d in "$PREFIX"/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders/*; do
    [ -e "$d" ] || continue
    cp -aL "$d" "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders/$(basename "$d")" 2>/dev/null || true
done
for d in "$PREFIX"/usr/lib/x86_64-linux-gnu/gio/modules/*; do
    [ -e "$d" ] || continue
    # skip modules whose own dependencies are not bundled (they would fail
    # to load at runtime and print warnings, e.g. xfconf's gsettings
    # backend without libxfconf). NOTE: ldd exits 0 even for missing
    # libraries — the output must be checked for "not found".
    if LD_LIBRARY_PATH="$LIBDST" ldd "$d" 2>&1 | grep -q "not found"; then
        log "skipping gio module $(basename "$d") (unresolved deps)"
        continue
    fi
    cp -aL "$d" "$APPDIR/usr/lib/x86_64-linux-gnu/gio/modules/$(basename "$d")" 2>/dev/null || true
done

QL="$PREFIX/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders"
if [ -x "$QL" ]; then
    ( LD_LIBRARY_PATH="$LIBDST:${LD_LIBRARY_PATH:-}" "$QL" \
        "$APPDIR"/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders/*.so \
        2>/dev/null || true ) \
      | sed "s|$APPDIR|@APPDIR@|g" \
      > "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache.tpl"
fi

for m in gtk-4.0 gdk-pixbuf-2.0 gio; do
    ln -sfn "x86_64-linux-gnu/$m" "$APPDIR/usr/lib/$m"
done
log "Library count: $(ls "$LIBDST"/*.so* 2>/dev/null | wc -l)"

# ---------- 4. GTK data files ----------
log "Copying GTK4 data (schemas, icons)..."
cp -a "$PREFIX/usr/share/glib-2.0" "$APPDIR/usr/share/" 2>/dev/null || true
cp -a "$PREFIX/usr/share/icons" "$APPDIR/usr/share/" 2>/dev/null || true
if [ -d "$APPDIR/usr/share/glib-2.0/schemas" ]; then
    glib-compile-schemas "$APPDIR/usr/share/glib-2.0/schemas" 2>/dev/null || true
fi

# ---------- 5. desktop entry + icon ----------
log "Writing desktop entry + icon..."
cat > "$APPDIR/open31.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Open31
GenericName=Windows 3.1-style desktop
Comment=A Windows 3.1 desktop for Linux (Rust + GTK4, marco is the window manager)
Exec=open31
Icon=open31
Categories=Utility;System;Accessibility;
Keywords=windows 3.1;program manager;file manager;orca;accessibility;
StartupNotify=true
DESKTOP

ICON_SRC="$ROOT/assets/icons/progman.png"
if [ -n "$ICON_SRC" ] && [ -f "$ICON_SRC" ]; then
    cp -a "$ICON_SRC" "$APPDIR/open31.png"
    cp -a "$ICON_SRC" "$APPDIR/usr/share/icons/hicolor/256x256/apps/open31.png" 2>/dev/null || true
fi
ln -sf open31.png "$APPDIR/.DirIcon" 2>/dev/null || true

# ---------- 6. AppRun ----------
log "Writing AppRun..."
cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/bash
# AppRun for the Open31 AppImage (v1.1.0).
# Runs the bundled open31 (Program Manager) binary; it finds its sibling
# open31-* binaries in the same directory.
set -e

HERE="$(dirname "$(readlink -f "$0")")"

# mark the bundle so open31 can hand spawned system programs (marco) a
# clean environment instead of the bundled library paths
export OPEN31_APPIMAGE=1

export OPEN31_ASSETS="$HERE/usr/share/open31/assets"

export LD_LIBRARY_PATH="$HERE/usr/lib/x86_64-linux-gnu:$HERE/usr/lib:$LD_LIBRARY_PATH"
export XDG_DATA_DIRS="$HERE/usr/share:$XDG_DATA_DIRS"

_TPL="$HERE/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache.tpl"
if [ -f "$_TPL" ]; then
    _CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/open31"
    mkdir -p "$_CACHE_DIR"
    sed "s|@APPDIR@|$HERE|g" "$_TPL" > "$_CACHE_DIR/loaders.cache"
    export GDK_PIXBUF_MODULE_FILE="$_CACHE_DIR/loaders.cache"
fi

export GIO_MODULE_DIR="$HERE/usr/lib/x86_64-linux-gnu/gio/modules"
export GTK_PATH="$HERE/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0"
export GTK_EXE_PREFIX="$HERE/usr"

export PATH="$HERE/usr/bin:$PATH"

: "${XKB_DEFAULT_LAYOUT:=us}"
export XKB_DEFAULT_LAYOUT

# Open31 is an X11 desktop; open31 starts marco (the window manager)
# itself when none is running — no manual start needed.
export GDK_BACKEND=x11
export QT_QPA_PLATFORM=xcb 2>/dev/null || true

exec "$HERE/usr/bin/open31" "$@"
APPRUN
chmod +x "$APPDIR/AppRun"

# ---------- 7. AppStream metadata ----------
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
    <p>Open31 is a Windows 3.1-style desktop for Linux, written in Rust +
       GTK4 and rewritten from scratch in v1.0.0: every built-in program
       is its own binary (Program Manager, File Manager, Notepad,
       Cardfile, Control Panel, Calculator, Clock, Write, MS-DOS
       Prompt), the marco window manager is used as the external window
       manager, and the groups of the Program Manager are filled from
       the Categories field of the installed .desktop launchers with
       the LINUX prefix. Since v1.1.0 open31 owns its session — it
       starts marco itself and refuses to run inside another desktop —
       and serves org.freedesktop.Notifications: every notification
       lands in the Notifications group, pops up as a Win 3.1-style
       toast and is read aloud by Orca unless Do Not Disturb is on.</p>
  </description>
  <launchable type="desktop-id">open31.desktop</launchable>
  <url type="homepage">https://github.com/ebram212131/open3</url>
  <provides>
    <binary>open31</binary>
    <binary>open31-winfile</binary>
    <binary>open31-notepad</binary>
    <binary>open31-cardfile</binary>
    <binary>open31-control</binary>
    <binary>open31-calc</binary>
    <binary>open31-clock</binary>
    <binary>open31-write</binary>
    <binary>open31-dos</binary>
  </provides>
  <releases>
    <release version="1.1.0" date="2026-12-26">
      <description>
        <p>open31 owns its session: it starts marco itself and refuses
           to run inside another desktop. It now serves
           org.freedesktop.Notifications — every notification lands in
           the Notifications group of the Program Manager, pops up as a
           toast bottom-right and is read aloud by Orca, with Do Not
           Disturb (critical notifications still pass) and a tray
           indicator with the unread count.</p>
      </description>
    </release>
    <release version="1.0.0" date="2026-12-26">
      <description>
        <p>Complete from-scratch rewrite. Separate binaries per program,
           marco as the window manager, Ctrl+Tab and Page Up / Page Down
           as the only group-switch keys (plain Tab never leaves the
           current group), default accessibility labels only, the
           system tray as its own Program Manager group, LINUX-prefixed
           groups from the full .desktop scan and Run with NVIDIA GPU
           (PRIME render offload) wherever nvidia-smi is present.</p>
      </description>
    </release>
  </releases>
</component>
APPDATA

# ---------- 8. build the AppImage ----------
chmod -R a+rX "$APPDIR"

log "Building AppImage with appimagetool + FUSE3 runtime..."
export ARCHITECTURE=x86_64
export APPIMAGETOOL_FORCE_NO_SIGN=1
export PATH="$TOOLS/squashfs-root/usr/bin:$PATH"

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

RUNTIME_SIZE=$(stat -c%s "$RUNTIME")
if head -c "$((RUNTIME_SIZE + 4096))" "$APPIMAGE_OUT" | strings | grep 'FUSERMOUNT_PROG' >/dev/null; then
    log "VERIFIED: embedded runtime is the FUSE 3 runtime"
else
    log "ERROR: final AppImage does NOT contain the FUSE3 runtime!"
    exit 1
fi

# ---------- 9. the offline bundle ----------
log "Assembling the offline bundle..."
BUNDLE_DIR="$OUT_DIR/Open31-${VERSION}-bundle-x86_64"
rm -rf "$BUNDLE_DIR"
mkdir -p "$BUNDLE_DIR"
cp -a "$APPIMAGE_OUT" "$BUNDLE_DIR/"
cp -a "$ROOT/install/install.sh" "$ROOT/install/uninstall.sh" \
      "$ROOT/install/update.sh" "$ROOT/install/open31-session" \
      "$ROOT/install/README.fa.md" "$ROOT/assets/icons/progman.png" \
      "$BUNDLE_DIR/" 2>/dev/null || true
cp -a "$BUNDLE_DIR/progman.png" "$BUNDLE_DIR/open31.png" 2>/dev/null || true
( cd "$OUT_DIR" && zip -qr "Open31-${VERSION}-bundle-x86_64.zip" "Open31-${VERSION}-bundle-x86_64" )
log "Bundle: $OUT_DIR/Open31-${VERSION}-bundle-x86_64.zip"
