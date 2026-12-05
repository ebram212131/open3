#!/bin/bash
# build_appimage.sh — build the Open31 AppImage with **FUSE 3** runtime.
#
# v0.3 changes (project-owner requirements):
#   * Uses the LATEST appimagetool from GitHub (AppImage/appimagetool,
#     `continuous` release) — verified FUSE3-compatible.
#   * Embeds the official type2-runtime `continuous` build, which is compiled
#     against libfuse 3.15.0 (static) and looks for fusermount3 OR fusermount
#     on $PATH — so the AppImage mounts on modern distros (Fedora 36+,
#     Ubuntu 23.04+, Arch…) where only libfuse3 is installed.
#     NO smart launcher and NO --appimage-extract-and-run fallback needed.
#   * The embedded runtime is VERIFIED after the build (looks for the
#     $FUSERMOUNT_PROG marker of the fuse3 mount.c patch).
#
# Usage:  scripts/build_appimage.sh [version]
# Output: download/Open31-<version>-x86_64.AppImage

set -euo pipefail

# ---------- setup ----------
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
BUILD_ROOT="${BUILD_ROOT:-$ROOT/../work/build}"
PREFIX="$BUILD_ROOT/prefix"
TOOLS="${APPIMAGETOOL_DIR:-$BUILD_ROOT/tools}"
OPEN31_DIR="$ROOT/open31"

VERSION="${1:-v0.4.3}"
OUT_DIR="$ROOT/download"
APPDIR="$BUILD_ROOT/Open31.AppDir"
APPIMAGE_NAME="Open31-${VERSION}-x86_64.AppImage"
APPIMAGE_OUT="$OUT_DIR/$APPIMAGE_NAME"

# Source the env (sets PKG_CONFIG_PATH, LD_LIBRARY_PATH, etc.)
. "$HERE/env.sh"

log() { printf 'build_appimage: %s\n' "$*"; }

# ---------- 0. fetch the latest appimagetool + FUSE3 runtime ----------
mkdir -p "$TOOLS"
APPIMAGETOOL_AI="$TOOLS/appimagetool-x86_64.AppImage"
RUNTIME="$TOOLS/runtime-x86_64"
if [ ! -f "$APPIMAGETOOL_AI" ]; then
    log "Downloading LATEST appimagetool (continuous) from GitHub..."
    curl -sL -o "$APPIMAGETOOL_AI" \
        "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
fi
if [ ! -f "$RUNTIME" ]; then
    log "Downloading type2-runtime (continuous = FUSE 3, static libfuse 3.15.0)..."
    curl -sL -o "$RUNTIME" \
        "https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64"
fi
chmod +x "$APPIMAGETOOL_AI" "$RUNTIME"

# Prove the runtime is the FUSE3 one (mount.c patch marker: $FUSERMOUNT_PROG)
# (no `grep -q`: with pipefail, SIGPIPE from strings would fake a failure)
if strings "$RUNTIME" 2>/dev/null | grep 'FUSERMOUNT_PROG' >/dev/null; then
    log "Runtime check: FUSE 3 runtime confirmed (mount.c \$FUSERMOUNT_PROG patch present)"
else
    log "ERROR: runtime does not look like the FUSE3 patched runtime"
    exit 1
fi

# appimagetool itself is an AppImage; the build sandbox may have no FUSE, so
# extract ONCE into $TOOLS/squashfs-root (build tooling only — the Open31
# AppImage we PRODUCE runs via its embedded FUSE3 runtime, not extracted).
if [ ! -x "$TOOLS/squashfs-root/usr/bin/appimagetool" ]; then
    log "Extracting appimagetool (one-time, build tooling)..."
    ( cd "$TOOLS" && "$APPIMAGETOOL_AI" --appimage-extract >/dev/null 2>&1 )
fi
APPIMAGETOOL="$TOOLS/squashfs-root/usr/bin/appimagetool"

mkdir -p "$OUT_DIR" "$BUILD_ROOT"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/lib/x86_64-linux-gnu" \
         "$APPDIR/usr/share/open31/assets" \
         "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
         "$APPDIR/usr/share/applications"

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

NEEDED_LIBS=$( (LD_LIBRARY_PATH="$PREFIX/usr/lib/x86_64-linux-gnu" \
                ldd "$BUILT_BIN" 2>/dev/null || true) \
              | awk '/=> \// {print $3}' \
              | grep -vE '/(ld-linux|libc\.so|libm\.so|libpthread\.so|libdl\.so|librt\.so|libresolv\.so|libanl\.so|libutil\.so|libnsl\.so|libnss_[a-z0-9]+\.so|libstdc\+\+\.so|libgcc_s\.so)' \
              | sort -u)
# ^ glibc core libs and the C++ runtime STAY on the host: they are tightly
#   coupled with the host's /lib/ld-linux loader and NSS modules; bundling a
#   mismatched copy is a classic AppImage crash source. Everything else
#   (GTK4 stack, X11/wayland clients, ALSA, pixman…) is bundled.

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

# Bundle the well-known loaders / module .so files GTK dlopens at runtime
log "Copying GTK4 / gdk-pixbuf / gio modules..."
mkdir -p "$APPDIR/usr/lib/x86_64-linux-gnu/gtk-4.0/4.0.0" \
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
if [ -f "$PREFIX/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache" ]; then
    cp -a "$PREFIX/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache" \
          "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache"
fi

# Generate a loaders.cache for the BUNDLED loaders (Debian does not ship one
# in the runtime package). query-loaders emits absolute paths — rewrite the
# staging prefix to an @APPDIR@ placeholder that the AppRun expands on first
# run (GDK_PIXBUF_MODULE_FILE → ~/.cache/open31/loaders.cache).
QL="$PREFIX/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders"
if [ -x "$QL" ]; then
    ( LD_LIBRARY_PATH="$LIBDST:${LD_LIBRARY_PATH:-}" "$QL" \
        "$APPDIR"/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders/*.so \
        2>/dev/null || true ) \
      | sed "s|$APPDIR|@APPDIR@|g" \
      > "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache.tpl"
    log "loaders.cache template: $(grep -c '^\"' "$APPDIR/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache.tpl" 2>/dev/null || echo 0) loaders"
fi

# GTK honors GTK_EXE_PREFIX by appending /lib (no multiarch) — provide the
# plain-lib layout as symlinks so every lookup path resolves:
#   $GTK_EXE_PREFIX/lib/gtk-4.0/4.0.0/{immodules,printbackends}
#   $GTK_EXE_PREFIX/lib/gdk-pixbuf-2.0/...
for m in gtk-4.0 gdk-pixbuf-2.0 gio; do
    ln -sfn "x86_64-linux-gnu/$m" "$APPDIR/usr/lib/$m"
done
log "Library count: $(ls "$LIBDST"/*.so* 2>/dev/null | wc -l)"

# ---------- 4. GTK data files ----------
log "Copying GTK4 data (schemas, pixbuf loaders, icons)..."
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
Comment=A Windows 3.1 desktop for Linux (Rust + GTK4)
Exec=open31
Icon=open31
Categories=Utility;System;Accessibility;
Keywords=windows 3.1;program manager;file manager;orca;accessibility;
StartupNotify=true
DESKTOP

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

# gdk-pixbuf loaders cache: expand the @APPDIR@ template once into the user
# cache dir, then point GDK_PIXBUF_MODULE_FILE at it (PNG/JPEG are built-in,
# the cache adds GIF/TIFF/BMP/… loaders from the bundle).
_TPL="$HERE/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache.tpl"
if [ -f "$_TPL" ]; then
    _CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/open31"
    mkdir -p "$_CACHE_DIR"
    sed "s|@APPDIR@|$HERE|g" "$_TPL" > "$_CACHE_DIR/loaders.cache"
    export GDK_PIXBUF_MODULE_FILE="$_CACHE_DIR/loaders.cache"
fi

# GIO modules bundled with the AppImage (gvfs/gsettings helpers).
export GIO_MODULE_DIR="$HERE/usr/lib/x86_64-linux-gnu/gio/modules"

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
  <releases>
    <release version="0.4.4" date="2026-12-05">
      <description>
        <p>Accessibility round two plus real display settings.
           Minimize / Maximize / Close are now NOT focusable - the
           title-bar buttons and the Alt+Space system-menu items are
           visual-only; the blind user drives the system menu with the
           Win 3.1 letters (R = Restore, N = Minimize, X = Maximize,
           C = Close) and Orca announces the menu and the result of
           every action. Alt+Tab is fixed with a 180 ms repeat gate,
           minimized windows are skipped, and the groups are out of the
           window cycle - Ctrl+Tab / Ctrl+Shift+Tab is now the ONLY way
           to move between the Program Manager groups. Orca reads each
           program name exactly once. Focus moves to a remaining window
           after minimize so the screen reader never goes silent.
           Display settings can now really change the screen
           resolution: the Desktop Area list is filled from xrandr and
           Apply runs "xrandr --output &lt;name&gt; --mode &lt;size&gt;".</p>
      </description>
    </release>
    <release version="0.4.3" date="2026-12-05">
      <description>
        <p>Orca is now started exactly like the shell command
           "orca --replace &amp;" - detached via sh with stdio to
           /dev/null, not a tracked child process - which fixes
           Orca not starting on the project owner's machine.
           Alt+Space opens the classic Windows 3.1 system menu of
           the active window (Restore / Minimize / Maximize /
           Close), fully keyboard driven and announced by Orca.</p>
      </description>
    </release>
    <release version="0.4.2" date="2026-12-05">
      <description>
        <p>The Ctrl key now cuts off screen-reader speech (press Ctrl
           any time to stop the announcement); screen-reader verbosity
           fix — Orca reads focused widgets directly and forced
           announcements are limited to meaningful events (network
           state change, window minimize/restore, layout switch,
           errors); tray items are real keyboard-reachable buttons
           whose AT-SPI names always show the live state; closing the
           focused window moves focus to a remaining window; the
           AppImage is built with the appimagetool continuous release
           and the FUSE 3 type2-runtime. Accessibility needs NO extra
           deb packages — everything is in the app itself. The built-in
           EWMH window manager stays.</p>
      </description>
    </release>
    <release version="0.4.0" date="2026-12-05">
      <description>
        <p>Accessibility release for blind users (Orca/AT-SPI): every
           program window is now a real AT-SPI dialog with its title as
           the accessible name; opening a program moves the keyboard
           focus into the new window and announces it; Alt+Tab cycles
           windows (WM-level grab in the Open31 session, in-shell
           fallback elsewhere); new authentic Windows 3.1 Task List on
           Ctrl+Esc (Switch To / End Task / Cascade / Tile); startup
           focus lands on the first program icon; Orca auto-start uses
           --replace and clears NO_AT_BRIDGE.</p>
      </description>
    </release>
    <release version="0.3.0" date="2026-12-05">
      <description>
        <p>Desktop Shortcuts group now lists the .desktop files of
           GNOME/KDE/MATE and friends; new shortcuts are real .desktop
           files (File→New…); Run dialog and File Manager gain
           "Run with NVIDIA GPU" (only when nvidia-smi is present);
           AppImage now embeds the FUSE 3 runtime — no smart launcher,
           no extract-and-run; installer with install/uninstall/update
           and automatic user fallback without root.</p>
      </description>
    </release>
  </releases>
</component>
APPDATA

# ---------- 8. Build the AppImage (FUSE 3 runtime embedded) ----------
# dpkg -x extraction can leave 0700 directories (glib schemas, print
# backends…) — AppImages are run by OTHER users, so everything must be
# world-readable/executable before packaging.
chmod -R a+rX "$APPDIR"

log "Building AppImage with the LATEST appimagetool + FUSE3 runtime..."
export ARCHITECTURE=x86_64
export APPIMAGETOOL_FORCE_NO_SIGN=1
export PATH="$PREFIX/usr/bin:$PATH"
# the bundled mksquashfs / desktop-file-validate / zsyncmake live next to
# appimagetool inside its extracted AppDir — put them on PATH too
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

# ---------- 9. verify the FUSE3 runtime is embedded in the final image ----------
# the runtime ELF is ~0.9 MB, inspect at least that much of the file head
RUNTIME_SIZE=$(stat -c%s "$RUNTIME")
if head -c "$((RUNTIME_SIZE + 4096))" "$APPIMAGE_OUT" | strings | grep 'FUSERMOUNT_PROG' >/dev/null; then
    log "VERIFIED: embedded runtime is the FUSE 3 runtime (fusermount3 supported)"
else
    log "ERROR: final AppImage does NOT contain the FUSE3 runtime!"
    exit 1
fi
