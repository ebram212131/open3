#!/bin/bash
# uninstall.sh — remove an Open31 install made by install.sh (v0.3).
#
# USAGE
#   sudo ./uninstall.sh    # remove the system install (/opt/open31)
#   ./uninstall.sh         # remove the user install (~/.local/share/open31)
#   ./uninstall.sh --user  # force user install removal
#
# The user's own data (~/.config/open31, ~/.local/share/applications/open31-*.desktop
# shortcuts) is intentionally preserved.

set -eu

MODE="auto"
for arg in "$@"; do
    case "$arg" in
        --user)   MODE="user" ;;
        --system) MODE="system" ;;
        -h|--help) sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    esac
done

IS_ROOT=0
[ "$(id -u)" = "0" ] && IS_ROOT=1
if [ "$MODE" = "auto" ]; then
    # remove whichever install actually exists
    if [ -d /opt/open31 ]; then
        MODE="system"
    else
        MODE="user"
    fi
fi
if [ "$MODE" = "system" ] && [ "$IS_ROOT" != "1" ]; then
    echo "uninstall: --system needs root; falling back to user paths." >&2
    MODE="user"
fi

if [ "$MODE" = "system" ]; then
    PREFIX="/opt/open31"
    BINDIR="/usr/local/bin"
    XSESSIONS_DIR="/usr/share/xsessions"
    APPS_DIR="/usr/share/applications"
    ICON_DIR="/usr/share/icons/hicolor/256x256/apps"
else
    PREFIX="$HOME/.local/share/open31"
    BINDIR="$HOME/.local/bin"
    XSESSIONS_DIR="$HOME/.local/share/xsessions"
    APPS_DIR="$HOME/.local/share/applications"
    ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
fi

echo "uninstall: Removing Open31 ($MODE, prefix $PREFIX)"
rm -f  "$APPS_DIR/open31.desktop"
rm -f  "$XSESSIONS_DIR/open31-session.desktop"
rm -f  "$ICON_DIR/open31.png"
rm -f  "$BINDIR/open31" "$BINDIR/open31-session"
rm -rf "$PREFIX"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPS_DIR" 2>/dev/null || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$(dirname "$ICON_DIR")" 2>/dev/null || true
fi

echo "uninstall: Done. Settings (~/.config/open31) were kept; remove manually if wanted."
