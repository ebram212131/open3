#!/bin/bash
# uninstall.sh — remove Open31 from the system.
#
# Removes:
#   - /opt/open31/ (system install) or ~/.local/share/open31/ (user install)
#   - The XSession entry from /usr/share/xsessions/ or ~/.local/share/xsessions/
#   - The Application entry from /usr/share/applications/ or ~/.local/share/applications/
#   - The icon from /usr/share/icons/hicolor/256x256/apps/
#   - The /usr/local/bin/open31 + open31-session symlinks
#   - The cached extracted AppDir (~/.cache/open31/extracted)
#
# Does NOT remove:
#   - User settings: ~/.config/open31/  (kept in case you re-install)
#   - libfuse2 if install.sh installed it via apt-get download
#
# Usage: sudo ./uninstall.sh      # system install
#        ./uninstall.sh           # user install

set -eu

# ---------- detect install mode ----------
PREFIX=""
if [ -d /opt/open31 ]; then
    PREFIX="/opt/open31"
    XSESSIONS_DIR="/usr/share/xsessions"
    APPS_DIR="/usr/share/applications"
    ICON_DIR="/usr/share/icons/hicolor/256x256/apps"
    BINDIR="/usr/local/bin"
    if [ "$(id -u)" != "0" ]; then
        echo "uninstall: System uninstall needs root. Re-run with sudo." >&2
        exit 1
    fi
elif [ -d "$HOME/.local/share/open31" ]; then
    PREFIX="$HOME/.local/share/open31"
    XSESSIONS_DIR="$HOME/.local/share/xsessions"
    APPS_DIR="$HOME/.local/share/applications"
    ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
    BINDIR="$HOME/.local/bin"
else
    echo "uninstall: Open31 not found (no /opt/open31 or ~/.local/share/open31)." >&2
    echo "  Nothing to do." >&2
    exit 0
fi

echo "uninstall: Removing Open31 from $PREFIX"

# ---------- remove files ----------
rm -rf "$PREFIX"
rm -f "$XSESSIONS_DIR/open31.desktop"
rm -f "$APPS_DIR/open31.desktop"
rm -f "$ICON_DIR/open31.png"
rm -f "$BINDIR/open31" "$BINDIR/open31-session"

# Refresh desktop + icon caches
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPS_DIR" 2>/dev/null || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$(dirname "$ICON_DIR")" 2>/dev/null || true
fi

# Remove extract cache
rm -rf "${XDG_CACHE_HOME:-$HOME/.cache}/open31/extracted" 2>/dev/null || true

echo "uninstall: Done."
echo ""
echo "  User settings kept at ~/.config/open31/  (remove manually if desired:)"
echo "    rm -rf ~/.config/open31"
