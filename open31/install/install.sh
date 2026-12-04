#!/bin/bash
# install.sh — system-wide (or user-local) installer for Open31.
#
# WHAT IT DOES
#   1. Copies the AppImage to /opt/open31 (system) or ~/.local/share/open31 (user).
#   2. Installs the smart launcher (open31-launch) that fixes the Fedora segfault.
#   3. Installs the session wrapper (open31-session) for display managers.
#   4. Registers XSession (/usr/share/xsessions/open31.desktop) so Open31
#      appears in GDM/LightDM/SDDM/LXDM login pickers.
#   5. Registers Application (/usr/share/applications/open31.desktop) so Open31
#      appears in the regular app menu — under "System" / "Accessories".
#   6. Installs the icon to /usr/share/icons/hicolor/256x256/apps/open31.png.
#   7. Updates the desktop database + icon cache so the new shortcuts appear.
#   8. Optionally installs libfuse2 via apt-get download (root-less) when missing.
#
# USAGE
#   sudo ./install.sh              # system-wide (recommended)
#   ./install.sh --user            # user-local (no sudo needed)
#   ./install.sh --user --with-nodejs   # also install Node.js + npx (for React)
#
# After install: log out, pick "Open31" from your login manager's session menu.

set -eu

# ---------- args ----------
INSTALL_MODE="system"
INSTALL_NODEJS="no"
APPIMAGE_OVERRIDE=""
for arg in "$@"; do
    case "$arg" in
        --user)         INSTALL_MODE="user" ;;
        --system)       INSTALL_MODE="system" ;;
        --with-nodejs)  INSTALL_NODEJS="yes" ;;
        --appimage=*)   APPIMAGE_OVERRIDE="${arg#--appimage=}" ;;
        -h|--help)
            cat <<EOF
Usage: $0 [--user|--system] [--with-nodejs] [--appimage=PATH]
  --user         Install to ~/.local/share/open31 (no sudo needed)
  --system       Install to /opt/open31 (default, needs sudo)
  --with-nodejs  Also install Node.js + npx (for React development)
  --appimage=PATH  Use this AppImage instead of looking for one next to this script
EOF
            exit 0 ;;
    esac
done

# ---------- paths ----------
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Find the AppImage
APPIMAGE=""
if [ -n "$APPIMAGE_OVERRIDE" ]; then
    APPIMAGE="$APPIMAGE_OVERRIDE"
elif [ -f "$HERE/Open31-x86_64.AppImage" ]; then
    APPIMAGE="$HERE/Open31-x86_64.AppImage"
elif [ -f "$HERE/Open31.AppImage" ]; then
    APPIMAGE="$HERE/Open31.AppImage"
else
    # Find any AppImage next to the script
    APPIMAGE=$(ls "$HERE"/Open31-*.AppImage 2>/dev/null | head -1 || true)
    [ -z "$APPIMAGE" ] && APPIMAGE=$(ls "$HERE"/Open31*.AppImage 2>/dev/null | head -1 || true)
fi

if [ -z "$APPIMAGE" ] || [ ! -f "$APPIMAGE" ]; then
    echo "install: AppImage not found next to install.sh" >&2
    echo "  Place Open31-x86_64.AppImage in: $HERE" >&2
    echo "  Or use: $0 --appimage=/path/to/Open31.AppImage" >&2
    exit 1
fi
echo "install: Using AppImage: $APPIMAGE"

# ---------- root check ----------
if [ "$INSTALL_MODE" = "system" ] && [ "$(id -u)" != "0" ]; then
    echo "install: System install needs root. Re-run with sudo, or use --user." >&2
    exit 1
fi

if [ "$INSTALL_MODE" = "system" ]; then
    PREFIX="/opt/open31"
    BINDIR="/usr/local/bin"
    XSESSIONS_DIR="/usr/share/xsessions"
    APPS_DIR="/usr/share/applications"
    ICON_DIR="/usr/share/icons/hicolor/256x256/apps"
    SUDO=""
else
    PREFIX="$HOME/.local/share/open31"
    BINDIR="$HOME/.local/bin"
    XSESSIONS_DIR="$HOME/.local/share/xsessions"
    APPS_DIR="$HOME/.local/share/applications"
    ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
    SUDO=""
fi
mkdir -p "$PREFIX/bin" "$BINDIR" "$XSESSIONS_DIR" "$APPS_DIR" "$ICON_DIR"

# ---------- 1. AppImage ----------
echo "install: Copying AppImage to $PREFIX/Open31-x86_64.AppImage"
cp -f "$APPIMAGE" "$PREFIX/Open31-x86_64.AppImage"
chmod +x "$PREFIX/Open31-x86_64.AppImage"

# ---------- 2. launcher ----------
echo "install: Installing smart launcher to $PREFIX/bin/open31-launch"
cp -f "$HERE/open31-launch" "$PREFIX/bin/open31-launch"
chmod +x "$PREFIX/bin/open31-launch"

# Symlink the launcher into BINDIR so users can just type "open31"
ln -sf "$PREFIX/bin/open31-launch" "$BINDIR/open31"

# ---------- 3. session wrapper ----------
# open31-session is what the display manager runs. It just calls open31-launch
# with the right env (X only, no host WM needed because Open31 bundles its own).
cat > "$PREFIX/bin/open31-session" <<SESSION
#!/bin/bash
# open31-session — display-manager entry point.
# Just calls open31-launch with the right env.
export OPEN31_APPIMAGE="$PREFIX/Open31-x86_64.AppImage"
export GDK_BACKEND=x11
export QT_QPA_PLATFORM=xcb 2>/dev/null || true
exec "$PREFIX/bin/open31-launch" "\$@"
SESSION
chmod +x "$PREFIX/bin/open31-session"
ln -sf "$PREFIX/bin/open31-session" "$BINDIR/open31-session"

# ---------- 4. XSession entry (display manager) ----------
echo "install: Writing XSession entry to $XSESSIONS_DIR/open31.desktop"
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

# ---------- 5. Application entry (app menu) ----------
echo "install: Writing Application entry to $APPS_DIR/open31.desktop"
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

# ---------- 6. icon ----------
# Extract the open31.png from the AppImage if we don't have one in HERE
ICON_SRC=""
for p in "$HERE/open31.png" "$HERE/icons/open31.png" "$PREFIX/Open31-x86_64.AppImage"; do
    if [ -f "$p" ]; then ICON_SRC="$p"; break; fi
done
if [ -f "$PREFIX/Open31-x86_64.AppImage" ] && [ -z "$ICON_SRC" -o "$ICON_SRC" = "$PREFIX/Open31-x86_64.AppImage" ]; then
    # Extract icon from AppImage (one-shot)
    ICON_EXTRACT_DIR="$(mktemp -d)"
    ( cd "$ICON_EXTRACT_DIR" && \
      "$PREFIX/Open31-x86_64.AppImage" --appimage-extract >/dev/null 2>&1 )
    if [ -f "$ICON_EXTRACT_DIR/squashfs-root/open31.png" ]; then
        ICON_SRC="$ICON_EXTRACT_DIR/squashfs-root/open31.png"
    elif [ -f "$ICON_EXTRACT_DIR/squashfs-root/usr/share/icons/hicolor/256x256/apps/open31.png" ]; then
        ICON_SRC="$ICON_EXTRACT_DIR/squashfs-root/usr/share/icons/hicolor/256x256/apps/open31.png"
    fi
fi
if [ -n "$ICON_SRC" ] && [ -f "$ICON_SRC" ]; then
    echo "install: Installing icon to $ICON_DIR/open31.png"
    cp -f "$ICON_SRC" "$ICON_DIR/open31.png"
    # Clean up temp
    [ -d "$ICON_EXTRACT_DIR" ] && rm -rf "$ICON_EXTRACT_DIR"
fi

# ---------- 7. update desktop + icon caches ----------
echo "install: Refreshing desktop database + icon cache"
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPS_DIR" 2>/dev/null || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    ICON_PARENT="$(dirname "$ICON_DIR")"
    gtk-update-icon-cache -f -t "$ICON_PARENT" 2>/dev/null || true
fi

# ---------- 8. optional: install libfuse2 via apt-get download ----------
if ! ldconfig -p 2>/dev/null | grep -q 'libfuse\.so\.2'; then
    echo "install: libfuse2 not detected on this system."
    if command -v apt-get >/dev/null 2>&1; then
        echo "install: Trying to install libfuse2 via 'apt-get download' (root-less)..."
        TMP_DEB="$(mktemp -d)"
        if ( cd "$TMP_DEB" && apt-get download libfuse2t64 2>/dev/null ); then
            DEB_FILE="$(ls "$TMP_DEB"/*.deb 2>/dev/null | head -1)"
            if [ -n "$DEB_FILE" ]; then
                if [ "$INSTALL_MODE" = "system" ]; then
                    dpkg -i "$DEB_FILE" 2>&1 | tail -3 || \
                        echo "install: dpkg -i failed — extract-only fallback" >&2
                else
                    # Root-less: extract into a user lib dir and add to ldconfig
                    mkdir -p "$HOME/.local/lib/open31"
                    dpkg-deb -x "$DEB_FILE" "$HOME/.local/lib/open31"
                    echo "install: libfuse2 extracted to $HOME/.local/lib/open31"
                    echo "  Add to your ~/.bashrc:"
                    echo "    export LD_LIBRARY_PATH=\"\$HOME/.local/lib/open31/usr/lib/x86_64-linux-gnu:\$LD_LIBRARY_PATH\""
                fi
            fi
        else
            echo "install: apt-get download libfuse2 failed (not in this distro)." >&2
            echo "  The launcher will fall back to --appimage-extract-and-run automatically." >&2
        fi
        rm -rf "$TMP_DEB"
    else
        echo "install: This is not a Debian/Ubuntu system. Install libfuse2 manually if you want FUSE mounting." >&2
        echo "  Fedora:     sudo dnf install fuse-libs" >&2
        echo "  Arch:       sudo pacman -S fuse2" >&2
        echo "  openSUSE:   sudo zypper install libfuse2" >&2
        echo "  (Without it, the launcher auto-falls back to extract-and-run — Open31 still works.)" >&2
    fi
fi

# ---------- 9. optional: install Node.js + npx for React ----------
if [ "$INSTALL_NODEJS" = "yes" ]; then
    echo "install: Installing Node.js + npx (for React development)"
    if command -v node >/dev/null 2>&1 && command -v npx >/dev/null 2>&1; then
        echo "install: Node.js already installed: $(node --version)"
    else
        if [ "$INSTALL_MODE" = "system" ] && command -v apt-get >/dev/null 2>&1; then
            apt-get install -y nodejs npm 2>&1 | tail -5 || \
                echo "install: apt install nodejs npm failed — try nvm or fnm manually." >&2
        else
            # Root-less via nvm
            echo "install: Installing nvm (root-less)..."
            curl -fsSL https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.1/install.sh | bash 2>&1 | tail -5
            # shellcheck disable=SC1090
            . "$HOME/.nvm/nvm.sh" 2>/dev/null
            nvm install --lts 2>&1 | tail -3
            nvm use --lts 2>&1 | tail -1
        fi
        if command -v npx >/dev/null 2>&1; then
            echo "install: npx ready: $(npx --version)"
            # Pre-fetch the React create-app template so the first run is fast
            echo "install: Pre-fetching create-react-app + react templates..."
            npx -y create-react-app --version 2>&1 | tail -1 || true
        fi
    fi
fi

# ---------- done ----------
echo ""
echo "install: Done."
echo ""
echo "  To launch Open31 as a normal app:    open31"
echo "  To use it as your login session:     log out, pick 'Open31' in your"
echo "                                        display manager's session menu."
echo "  Or via startx:                       add 'exec open31-session' to ~/.xinitrc"
echo ""
echo "  To update shortcuts later:           $PREFIX/bin/open31-update"
echo "  To uninstall:                        $HERE/uninstall.sh"
