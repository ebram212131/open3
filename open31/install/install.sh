#!/bin/bash
# install.sh — installer for Open31 v0.3.
#
# WHAT IT DOES (all from real files — NO extract-and-run, NO smart launcher)
#   1. Copies the AppImage to the install prefix and makes it executable.
#      The AppImage embeds the official FUSE 3 runtime, so it runs DIRECTLY
#      on modern distros (fusermount3 or fusermount, whichever is present).
#   2. Installs the session script (open31-session) — the display-manager
#      entry point required by xsessions/*.desktop and startx.
#   3. Registers an XSession entry (xsessions/open31-session.desktop) so
#      Open31 appears in GDM/LightDM/SDDM/LXDM login pickers.
#   4. Registers an Application entry (applications/open31.desktop) so
#      Open31 appears in the regular app menu of GNOME/KDE/MATE/XFCE.
#   5. Installs the icon into hicolor and refreshes the desktop/icon caches.
#
# NO ROOT? NO PROBLEM — if you run this without root, it automatically
# switches to a user install in ~/.local (project-owner requirement v0.3).
#
# USAGE
#   ./install.sh                    # auto: system if root, else user
#   sudo ./install.sh --system      # force system-wide (/opt/open31)
#   ./install.sh --user             # force user (~/.local/share/open31)
#   ./install.sh update             # refresh an existing install
#   ./install.sh uninstall          # remove everything
#   ./install.sh --appimage=PATH    # use this AppImage file
#
# After install:
#   * launch as a normal app:  the "Open31" menu entry, or `open31`
#   * full desktop session:    log out, pick "Open31" in your login manager
#   * startx:                  add `exec open31-session` to ~/.xinitrc

set -eu

# ---------- args ----------
ACTION="install"
MODE="auto"          # auto | system | user
APPIMAGE_OVERRIDE=""
for arg in "$@"; do
    case "$arg" in
        install|uninstall|update) ACTION="$arg" ;;
        --user)         MODE="user" ;;
        --system)       MODE="system" ;;
        --appimage=*)   APPIMAGE_OVERRIDE="${arg#--appimage=}" ;;
        -h|--help)
            sed -n '2,40p' "$0" | sed 's/^# \{0,1\}//'
            exit 0 ;;
        *)
            echo "install.sh: unknown argument: $arg (try --help)" >&2
            exit 1 ;;
    esac
done

# ---------- root detection → automatic user fallback ----------
IS_ROOT=0
[ "$(id -u)" = "0" ] && IS_ROOT=1
if [ "$MODE" = "auto" ]; then
    if [ "$IS_ROOT" = "1" ]; then
        MODE="system"
    else
        MODE="user"
        echo "install: not running as root — installing for this user only (~/.local)."
    fi
fi
if [ "$MODE" = "system" ] && [ "$IS_ROOT" != "1" ]; then
    echo "install: --system needs root. Falling back to a user install (~/.local)." >&2
    MODE="user"
fi

# ---------- paths ----------
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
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

find_appimage() {
    if [ -n "$APPIMAGE_OVERRIDE" ]; then
        [ -f "$APPIMAGE_OVERRIDE" ] && { echo "$APPIMAGE_OVERRIDE"; return 0; }
        return 1
    fi
    local f
    for f in "$HERE/Open31-x86_64.AppImage" "$HERE/Open31.AppImage"; do
        [ -f "$f" ] && { echo "$f"; return 0; }
    done
    ls "$HERE"/Open31-*.AppImage 2>/dev/null | head -1
    return 0
}

refresh_caches() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$APPS_DIR" 2>/dev/null || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "$(dirname "$ICON_DIR")" 2>/dev/null || true
    fi
}

# ================================ INSTALL =====================================
do_install() {
    local APPIMAGE
    APPIMAGE="$(find_appimage)" || {
        echo "install: AppImage not found next to install.sh" >&2
        echo "  Place Open31-x86_64.AppImage in: $HERE" >&2
        echo "  Or use: $0 --appimage=/path/to/Open31.AppImage" >&2
        exit 1
    }
    [ -n "$APPIMAGE" ] && [ -f "$APPIMAGE" ] || {
        echo "install: AppImage not found next to install.sh" >&2
        echo "  Place Open31-x86_64.AppImage in: $HERE" >&2
        echo "  Or use: $0 --appimage=/path/to/Open31.AppImage" >&2
        exit 1
    }
    echo "install: Using AppImage: $APPIMAGE"
    echo "install: Mode: $MODE  Prefix: $PREFIX"

    mkdir -p "$PREFIX/bin" "$BINDIR" "$XSESSIONS_DIR" "$APPS_DIR" "$ICON_DIR"

    # ---- 1. AppImage (the one true binary) ----
    echo "install: Installing AppImage to $PREFIX/Open31-x86_64.AppImage"
    cp -f "$APPIMAGE" "$PREFIX/Open31-x86_64.AppImage"
    chmod +x "$PREFIX/Open31-x86_64.AppImage"

    # ---- 2. session script (display-manager entry point) ----
    echo "install: Installing session script to $PREFIX/bin/open31-session"
    if [ -f "$HERE/open31-session" ]; then
        cp -f "$HERE/open31-session" "$PREFIX/bin/open31-session"
    else
        # generate an equivalent minimal session script (same behaviour)
        cat > "$PREFIX/bin/open31-session" <<SESSION
#!/bin/bash
# open31-session — display-manager entry point (generated by install.sh).
export OPEN31_APPIMAGE="$PREFIX/Open31-x86_64.AppImage"
export XDG_DATA_HOME="\${XDG_DATA_HOME:-\$HOME/.local/share}"
export XDG_CONFIG_HOME="\${XDG_CONFIG_HOME:-\$HOME/.config}"
mkdir -p "\$XDG_DATA_HOME" "\$XDG_CONFIG_HOME"
export XDG_DATA_DIRS="/usr/local/share:/usr/share:\${XDG_DATA_DIRS:-}"
: "\${XKB_DEFAULT_LAYOUT:=us}"; export XKB_DEFAULT_LAYOUT
export GDK_BACKEND=x11
export QT_QPA_PLATFORM=xcb 2>/dev/null || true
exec "\$OPEN31_APPIMAGE" "\$@"
SESSION
    fi
    chmod +x "$PREFIX/bin/open31-session"
    mkdir -p "$BINDIR"
    ln -sf "$PREFIX/bin/open31-session" "$BINDIR/open31-session"

    # ---- 3. `open31` command points DIRECTLY at the FUSE3 AppImage ----
    ln -sf "$PREFIX/Open31-x86_64.AppImage" "$BINDIR/open31"

    # ---- 4. XSession entry (display managers) ----
    echo "install: Writing XSession entry to $XSESSIONS_DIR/open31-session.desktop"
    cat > "$XSESSIONS_DIR/open31-session.desktop" <<XSESS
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
    chmod 0644 "$XSESSIONS_DIR/open31-session.desktop"

    # ---- 5. Application entry (regular app menu) ----
    echo "install: Writing Application entry to $APPS_DIR/open31.desktop"
    cat > "$APPS_DIR/open31.desktop" <<APP
[Desktop Entry]
Type=Application
Name=Open31
GenericName=Windows 3.1-style desktop
Comment=A Windows 3.1 desktop for Linux (Rust + GTK4)
Exec=$PREFIX/Open31-x86_64.AppImage
TryExec=$PREFIX/Open31-x86_64.AppImage
Icon=open31
Categories=Utility;System;Accessibility;
Keywords=windows 3.1;program manager;file manager;orca;accessibility;
StartupNotify=true
Terminal=false
APP
    chmod 0644 "$APPS_DIR/open31.desktop"

    # ---- 6. icon (shipped with the bundle — no extraction tricks) ----
    if [ -f "$HERE/open31.png" ]; then
        echo "install: Installing icon to $ICON_DIR/open31.png"
        cp -f "$HERE/open31.png" "$ICON_DIR/open31.png"
    fi

    # ---- 7. refresh caches ----
    echo "install: Refreshing desktop database + icon cache"
    refresh_caches

    # ---- 8. FUSE 3 availability note (informational, NO fallbacks) ----
    if ! command -v fusermount3 >/dev/null 2>&1 && \
       ! command -v fusermount  >/dev/null 2>&1; then
        cat >&2 <<'FUSENOTE'
install: NOTE — no fusermount3/fusermount helper found on $PATH.
  The AppImage embeds the FUSE 3 runtime and needs the fuse3 helper to mount.
  Install it with your package manager:
    Debian/Ubuntu:  sudo apt install fuse3
    Fedora:         sudo dnf install fuse3
    Arch:           sudo pacman -S fuse3
    openSUSE:       sudo zypper install fuse3
FUSENOTE
    fi

    echo ""
    echo "install: Done ($MODE install)."
    echo ""
    echo "  Launch as a normal app:   open31   (or the 'Open31' menu entry)"
    echo "  Full desktop session:     log out, pick 'Open31' in your login manager"
    echo "  Via startx:               add 'exec open31-session' to ~/.xinitrc"
    echo "  Update later:             $HERE/update.sh"
    echo "  Uninstall:                $HERE/uninstall.sh"
}

# =============================== UNINSTALL ====================================
do_uninstall() {
    echo "uninstall: Removing Open31 ($MODE, prefix $PREFIX)"
    rm -f  "$APPS_DIR/open31.desktop"
    rm -f  "$XSESSIONS_DIR/open31-session.desktop"
    rm -f  "$ICON_DIR/open31.png"
    rm -f  "$BINDIR/open31" "$BINDIR/open31-session"
    rm -rf "$PREFIX"
    refresh_caches
    echo "uninstall: Done. Your settings (~/.config/open31) were kept;"
    echo "  remove them manually if you want a full wipe."
}

# ================================= UPDATE =====================================
do_update() {
    # update = the same install steps (overwrites the AppImage + entries)
    do_install
    echo "update: Open31 refreshed in place."
}

case "$ACTION" in
    install)   do_install ;;
    uninstall) do_uninstall ;;
    update)    do_update ;;
esac
