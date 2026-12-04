# Open31 v0.2.1 — a Windows 3.1 desktop for Linux

A **Windows 3.1-style desktop for Linux**, written in **Rust + GTK4 (gtk4-rs)**,
based on **real reverse engineering** of the Windows 3.11 (Retail Full) binaries
using REA + rizin. See `RE-SPEC.md` for the full RE documentation and
`README.fa.md` for the Persian readme.

**Personal study project.** No Microsoft code is included or distributed; only
observable facts and extracted UI assets (icons/sounds) from the retail disks
are shipped, as permitted by the project owner for personal use.

## What's new in v0.2.1

- **Built-in EWMH window manager** (`src/wm.rs`). Open31 now spawns a tiny
  pure-Rust WM (using `x11rb`) in a background thread at startup, so the
  desktop works as a **real session** from GDM / LightDM / SDDM / LXDM or
  `startx` — without needing mutter / openbox / kwin on the host.
  - Advertises `_NET_SUPPORTED`, `_NET_ACTIVE_WINDOW`, `_NET_CLIENT_LIST`
    so `xdotool`, AT-SPI (Orca), GNOME Shell and automation tools work.
  - Grants every `MapRequest` / `ConfigureRequest` as-is — no decorations,
    because Open31 draws its own Windows 3.1 titlebars.
  - Guards against the GTK4 "shrink to 1×1 on first map" bug under a
    non-reparenting WM.
- **`open31-session` wrapper script** + **`open31-session.desktop`** so the
  desktop shows up in the login manager's session picker.

## Features

- Program Manager MDI desktop (teal) with group windows: Main, Accessories,
  Games, StartUp, Linux Internet / Games / Programming / Preferences / Office
  / Multimedia — authentic File/Options/Window/Help menus
- File Manager: drive bar, directory tree, real file list, right-click
  Open With… + file associations in `~/.config/open31/fileassoc.ini`
- MS-DOS Prompt = a real Linux terminal (VTE + bash)
- Cardfile (.CRD classic Win 3.1 format) + Write (.WRI classic format)
- Notepad, Clock, Calculator, Terminal Emulator
- Control Panel: Display (light/dark/high-contrast + scaling), Keyboard
  (all XKB layouts via localectl / base.lst), Mouse, Network (WiFi/DHCP/
  static/DNS via nmcli)
- System tray with network status, layout indicator, clock; right-click
  menu (Connect to Wi-Fi, Disconnect, Network Settings, Control Panel,
  Cycle Keyboard Layout, About, Log Off, Shut Down)
- **Win+Space** keyboard layout switch with AT-SPI announcement
- **Win+Alt+S**: toggle the Orca screen reader (persisted across sessions)
- Startup (CHIMES) / shutdown (CHORD) / error (DING) sounds via rodio
- Shut Down / Log Off dialog
- Full AT-SPI accessibility labels and live announcements

## Quick start (no install)

Download `Open31-v0.2.1-x86_64.AppImage` from the
[Releases page](https://github.com/ebram212131/open3/releases), make it
executable, and run it:

```bash
chmod +x Open31-v0.2.1-x86_64.AppImage
./Open31-v0.2.1-x86_64.AppImage
```

This launches Open31 as a normal GTK application inside your current session
— useful for trying it out. The AppImage bundles GTK4 + VTE + ALSA runtime
libraries, so it will run on any modern x86_64 Linux with FUSE 2 installed.
No `apt install` required on the host (other than optionally `xdotool` for
UI testing and `network-manager` for the Network panel).

## Install as a real desktop (login manager or startx)

### 1. Install the AppImage system-wide

```bash
sudo mkdir -p /opt/open31
sudo cp Open31-v0.2.1-x86_64.AppImage /opt/open31/Open31-x86_64.AppImage
sudo chmod +x /opt/open31/Open31-x86_64.AppImage
sudo cp open31-session /opt/open31/bin/open31-session
sudo chmod +x /opt/open31/bin/open31-session
```

### 2. Register the session with your display manager

Copy the provided `open31-session.desktop` into `/usr/share/xsessions/`:

```bash
sudo cp open31-session.desktop /usr/share/xsessions/open31.desktop
```

After this, **Open31** will appear as a session choice in the login screen
of:

| Display manager | Distro examples |
|---|---|
| **GDM** | Ubuntu, Fedora, GNOME |
| **LightDM** | Linux Mint, Xubuntu, elementary |
| **SDDM** | KDE Plasma, Lubuntu |
| **LXDM** | LXDE, Manjaro LXDE |
| **Ly** | TUI display manager |
| **greetd / ReGreet** | Sway / Hyprland setups |
| **Entrance** | Enlightenment |

Log out, pick **Open31** from the session menu (usually a gear icon in the
bottom-right of the login screen), enter your password, and you are in.

### 3. Or: use `startx` from a TTY

If you do not use a display manager at all, add this line to your
`~/.xinitrc`:

```bash
exec /opt/open31/bin/open31-session
```

Then log in on a text console (Ctrl+Alt+F2) and run:

```bash
startx
```

### 4. FUSE not available? (LXC, some containers)

If FUSE is not available on your host, the AppImage will not mount. The
`open31-session` wrapper detects this and falls back to extracting the
AppImage to a temp directory and running `AppRun` directly — no extra
setup needed.

## Build from source

Requires GTK4 dev, libvte-2.91-gtk4-dev, libasound2-dev, rustup:

```bash
cargo build --release
./target/release/open31
```

For a sandboxed, root-less build environment, see
`scripts/fetch_gtk4.py` + `scripts/env.sh` (used by the project maintainer).

## Keyboard

| Shortcut | Action |
|---|---|
| Win+Alt+S | Toggle Orca / accessibility mode |
| Ctrl+R | Run dialog |
| Win+Space | Cycle keyboard layout (announced via Orca) |
| Double-click titlebar | Maximize |
| ≡ (titlebar left) | System menu (Restore/Minimize/Maximize/Close) |
| Right-click tray | Tray menu (Wi-Fi, Network, Control Panel, Log Off, Shut Down) |
| Right-click desktop | Desktop menu (Control Panel, Cycle Layout, Log Off, Shut Down) |

## Architecture

- `src/main.rs` — application entry, GTK Application, spawns the WM thread
- `src/wm.rs` — built-in EWMH window manager (pure Rust, `x11rb`)
- `src/progman.rs` — Program Manager shell (groups, MDI children)
- `src/winfile.rs` — File Manager
- `src/systray.rs` — system tray (network status, clock, layout indicator)
- `src/apps/` — all the bundled apps (cardfile, write, display, keyboard,
  mouse, network, control, file_assoc)
- `src/audio.rs` — rodio-based audio playback (CHIMES/CHORD/DING)
- `src/a11y.rs` — AT-SPI announcements + Orca bridging
- `src/kbdlayout.rs` — XKB layout enumeration (localectl / base.lst) +
  setxkbmap runner
- `src/file_assoc.rs` — file associations persistence
- `src/settings.rs` — persisted settings (scale, scheme, layouts, etc.)
- `assets/icons/` — extracted Win 3.1 icons
- `assets/sounds/` — extracted Win 3.1 WAV files

## Package contents

- `open31/` — full Rust source + assets
- `re_out/` — REA/rizin analysis outputs (info, segments, exports, strings, asm)
- `rea/ne/` — menus/dialogs/strings recovered from NE resources
- `bin/` — NE binaries expanded from the retail floppies (for study)
- `floppies/` — original 6 disk images (WinWorld, Retail Full 3.5)
- `scripts/` — extraction & analysis scripts (REA-driven)
- `RE-SPEC.md` — reverse engineering specification
- `NOTICE` — legal note
- `agents.md` — developer / AI-agent guide for building, extending, debugging
- `docs/INSTALL.md` — full install guide (display managers + startx)

## License

MIT. See `NOTICE` for the legal note about the reverse-engineered assets.
