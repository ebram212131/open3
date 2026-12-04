#!/bin/bash
# update.sh — refresh the Open31 desktop shortcuts / .desktop files.
#
# Use this after:
#   - upgrading the AppImage (cp new AppImage over /opt/open31/Open31-x86_64.AppImage)
#   - changing the icon
#   - moving the install to a different prefix
#   - the menu entry disappeared from your app launcher
#
# It re-writes the .desktop files, re-installs the icon, and refreshes the
# desktop database + icon cache. It does NOT touch user settings
# (~/.config/open31/*).

set -eu

# Detect install mode from existing install
if [ -f /opt/open31/bin/open31-launch ]; then
    PREFIX="/opt/open31"
    XSESSIONS_DIR="/usr/share/xsessions"
    APPS_DIR="/usr/share/applications"
    ICON_DIR="/usr/share/icons/hicolor/256x256/apps"
elif [ -f "$HOME/.local/share/open31/bin/open31-launch" ]; then
    PREFIX="$HOME/.local/share/open31"
    XSESSIONS_DIR="$HOME/.local/share/xsessions"
    APPS_DIR="$HOME/.local/share/applications"
    ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
else
    echo "update: Open31 is not installed. Run install.sh first." >&2
    exit 1
fi

mkdir -p "$XSESSIONS_DIR" "$APPS_DIR" "$ICON_DIR"

echo "update: Refreshing shortcuts in $PREFIX"

# Re-write the XSession entry
cat > "$XSESSIONS_DIR/open31.desktop" <<XSESS
[Desktop Entry]
Type=XSession
Name=Open31
GenericName=Windows 3.1-style desktop
Comment=A Windows 3.1 desktop for Linux (Rust + GTK4), bundles its own EWMH window manager
Exec=$PREFIX/bin/open31-session
TryExec=$PREFIX/bin/open31-session
Icon=open31
Keywords=windows 3.1;program manager;file manager;orca;accessibility;
XSESS
chmod 0644 "$XSESSIONS_DIR/open31.desktop"

# Re-write the Application entry
cat > "$APPS_DIR/open31.desktop" <<APP
[Desktop Entry]
Type=Application
Name=Open31
GenericName=Windows 3.1-style desktop
Comment=A Windows 3.1 desktop for Linux (Rust + GTK4)
Exec=$PREFIX/bin/open31-launch
TryExec=$PREFIX/bin/open31-launch
Icon=open31
Categories=Utility;System;Accessibility;
Keywords=windows 3.1;program manager;file manager;orca;accessibility;
StartupNotify=true
Terminal=false
APP
chmod 0644 "$APPS_DIR/open31.desktop"

# Refresh icon from current AppImage
if [ -f "$PREFIX/Open31-x86_64.AppImage" ]; then
    EXTRACT_DIR="$(mktemp -d)"
    ( cd "$EXTRACT_DIR" && \
      "$PREFIX/Open31-x86_64.AppImage" --appimage-extract >/dev/null 2>&1 )
    for p in "$EXTRACT_DIR/squashfs-root/open31.png" \
             "$EXTRACT_DIR/squashfs-root/usr/share/icons/hicolor/256x256/apps/open31.png"; do
        if [ -f "$p" ]; then
            cp -f "$p" "$ICON_DIR/open31.png"
            break
        fi
    done
    rm -rf "$EXTRACT_DIR"
fi

# Refresh desktop database + icon cache
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPS_DIR" 2>/dev/null || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$(dirname "$ICON_DIR")" 2>/dev/null || true
fi

# Also clear the extracted AppImage cache so the next launch re-extracts the
# latest version (only relevant when running in fallback mode without FUSE).
if [ -d "${XDG_CACHE_HOME:-$HOME/.cache}/open31/extracted" ]; then
    rm -rf "${XDG_CACHE_HOME:-$HOME/.cache}/open31/extracted"
    echo "update: Cleared extract cache (next launch will re-extract)."
fi

echo "update: Done. The Open31 shortcuts are now refreshed."
echo "  - Session picker entry:  $XSESSIONS_DIR/open31.desktop"
echo "  - App menu entry:        $APPS_DIR/open31.desktop"
echo "  - Icon:                  $ICON_DIR/open31.png"
echo ""
echo "  Log out + back in for the display-manager session list to refresh."
