# AGENTS.md — Open31 Developer & AI-Agent Guide

This file is the contract for any human developer or AI agent (REA,
Copilot, Cursor, Claude, GPT, etc.) who wants to **build, extend, debug,
or re-derive facts** for Open31. Read it before you touch the source.

Open31 is a Windows 3.1-style desktop shell for Linux, written in
Rust + GTK4 (gtk4-rs) and built **clean-room** from real reverse
engineering of the Windows 3.11 retail binaries. **No Microsoft code is
included or distributed** — only observable facts and extracted UI
assets (icons, sounds) from the retail disks, used as permitted by the
project owner for personal study.

**Current version: v0.4.4** — Accessibility round two + real display
settings: Minimize / Maximize / Close are **not focusable** any more
(title-bar buttons AND the Alt+Space system-menu items are visual-only;
blind users drive the system menu with the Win 3.1 letters R / N / X / C
and Orca announces the menu and every result), **Alt+Tab is fixed** with
a 180 ms repeat gate + minimized windows skipped, and the group windows
are out of the window cycle — **Ctrl+Tab / Ctrl+Shift+Tab is the ONLY
way to move between groups**. Orca reads each program name exactly once
and focus moves to a remaining window after minimize. The Display panel
now **really changes the screen resolution** (`xrandr --output … --mode
…`). Still ships everything from v0.4.3 (Alt+F4 → Exit Windows,
`orca --replace &` start, LINUX-prefixed groups from a full `.desktop`
scan, no empty groups, no emoji), v0.3 (Desktop Shortcuts group, File→New…,
Run with NVIDIA GPU), the FUSE 3 AppImage runtime and the offline bundle
(current release: `Open31-v0.4.4-bundle-x86_64.zip`: AppImage +
install.sh + uninstall.sh + update.sh + session entry + icon + Persian
README).
---

## 1. Repository layout

```
open3/
├── open31/                     ← Rust + GTK4 desktop shell (the binary)
│   ├── Cargo.toml              ← open31 v0.4.3 (gtk4, vte4, rodio, x11rb)
│   ├── src/
│   │   ├── main.rs             ← Application entry, actions, Run dialog (+NVIDIA checkbox), spawns WM
│   │   ├── wm.rs               ← Built-in EWMH window manager (pure Rust x11rb) — MapRequest/ConfigureRequest/_NET_*
│   │   ├── progman.rs          ← Program Manager shell + groups + File menu (New/Run/Log Off/Exit) + new_item_dialog
│   │   ├── shell.rs            ← Win31Window (titlebar/sysmenu/min/max), MDI on GtkFixed
│   │   ├── winfile.rs          ← File Manager: tree+list, Open With, associations, right-click, Run/Run-with-NVIDIA
│   │   ├── nvidia.rs           ← NEW in 0.3: PRIME render-offload launcher (nvidia-smi gate)
│   │   ├── shortcuts.rs        ← NEW in 0.3: XDG .desktop engine (scan/parse/create)
│   │   ├── a11y.rs             ← AT-SPI labels + Orca toggle (Win+Alt+S) + live region
│   │   ├── audio.rs            ← rodio WAV playback; STARTUP/SHUTDOWN/DING mapping
│   │   ├── kbdlayout.rs        ← XKB layout list + Win+Space cycle + announce
│   │   ├── systray.rs          ← bottom-right status strip: net+kbd+clock, right-click menu
│   │   ├── file_assoc.rs       ← ~/.config/open31/fileassoc.ini + Open With dialog
│   │   ├── settings.rs         ← ~/.config/open31/settings.ini (INI loader/saver)
│   │   ├── style.css           ← Win 3.1 look + dark31/hc31 schemes + systray CSS
│   │   └── apps/
│   │       ├── mod.rs          ← App enum + launcher dispatch
│   │       ├── notepad.rs      ← Notepad
│   │       ├── clock.rs        ← Clock (analog/digital)
│   │       ├── calc.rs         ← Calculator
│   │       ├── control.rs      ← Control Panel shell with applet icons
│   │       ├── display.rs      ← Display applet: scaling + light/dark/high-contrast
│   │       ├── keyboard.rs     ← Keyboard applet: all XKB layouts + typematic
│   │       ├── mouse.rs        ← Mouse applet: swap, dbl-click, speed
│   │       ├── network.rs      ← Network applet: WiFi, DHCP/Static, DNS (nmcli)
│   │       ├── cardfile.rs     ← Cardfile: .CRD classic Win 3.1 format (clean-room)
│   │       ├── write.rs        ← Write: .WRI classic Win 3.1 format (clean-room)
│   │       └── dos.rs          ← MS-DOS Prompt = VTE terminal + bash
│   ├── assets/
│   │   ├── icons/              ← 32×32 PNG icons rendered from PROGMAN.EXE / MORICONS.DLL
│   │   └── sounds/             ← CHIMES/CHORD/DING/RINGIN/RINGOUT.WAV (KWAJ-expanded)
│   ├── open31.desktop          ← XDG desktop entry template (for Application menu)
│   ├── open31-session          ← session wrapper: locates the FUSE3 AppImage, sets env, EXECs it directly
│   ├── open31-session.desktop  ← XSession entry template: shows up in GDM/LightDM/SDDM/LXDM login pickers
│   └── bin/open31              ← Prebuilt x86_64 ELF (fallback when cargo is unavailable)
│
├── open31/install/             ← Installer bundle (v0.3: install/uninstall/update)
│   ├── install.sh              ← auto system/user (no root → user), .desktop + xsessions + icon, NO extract-and-run
│   ├── uninstall.sh            ← remove everything (keeps ~/.config/open31)
│   ├── update.sh               ← refresh an existing install with a newer AppImage
│   ├── open31-session          ← copy shipped into the bundle
│   ├── open31.png              ← icon for the installer
│   └── README.fa.md            ← Persian install guide
│
├── re_out/                     ← REA + rizin analysis outputs (v0.1 decompiled artifacts)
│   ├── PROGMAN.{info,segments,exports,imports,strings,code.asm,entry.asm}.txt
│   ├── CARDFILE.{info,segments,exports,imports,strings}.txt
│   ├── WRITE.{info,segments,exports,imports,strings}.txt
│   ├── WINFILE.{info,segments,exports,imports,strings,entry.asm}.txt
│   ├── KRNL386.{info,segments,exports,imports}.txt
│   ├── USER.{info,segments,exports,imports}.txt
│   ├── GDI.{info,segments,exports,imports}.txt
│   ├── MMSYSTEM.{info,segments,exports,imports}.txt
│   ├── SND.{info,segments,exports,imports}.txt
│   ├── CALC.{…}.txt            ← Calculator
│   ├── CLOCK.{…}.txt           ← Clock
│   ├── NOTEPAD.{…}.txt         ← Notepad
│   └── MORICONS.{…}.txt        ← Icon library
│
├── decompile_v02/              ← Fresh REA + rizin 0.9.1 run for the v0.2 release
│   └── *.strings.txt / *.resources.txt / *.exports.txt   (re-derived)
│
├── decompile_v03/              ← Fresh REA fact dump made BEFORE the
│   │                             0.3 feature work ("اول دیکامپایل بعد اد کن")
│   └── <NAME>.{info,strings,resources,exports,segments,entry.asm}.txt
│
├── decompile_v04/              ← NEW in 0.4: fresh REA fact dump made BEFORE
│                                 the accessibility work (rea v7.0.0 from
│                                 npm + static rizin 0.9.1)
│   └── <NAME>.{info,strings,resources,exports,segments,entry.asm}.txt
│
├── ne_resources/               ← NE-format resources recovered (menus/dialogs/strings)
│   ├── PROGMAN.{menus,dialogs,strings,resources}.txt
│   ├── WINFILE.{menus,dialogs,strings,resources}.txt
│   └── SND.{menus,dialogs,strings,resources}.txt
│
├── windows_bin/                ← KWAJ-expanded NE binaries from the retail floppies
│   ├── PROGMAN.EXE             ← 16-bit NE (study only — NOT shipped in the AppImage)
│   ├── WINFILE.EXE
│   ├── CARDFILE.EXE
│   ├── WRITE.EXE
│   ├── CONTROL.EXE
│   ├── KRNL386.EXE / USER.EXE / GDI.EXE
│   ├── SND.CPL / MAIN.CPL / DRIVERS.CPL
│   └── *.WAV / *.DLL
│
├── floppies/                   ← Original 6 floppy disk images (WinWorld Retail Full 3.5)
│
├── scripts/                    ← RE + build scripts (Python, REA-driven)
│   ├── rea_analysis.sh         ← Bulk REA → rizin command dump
│   ├── extract_icons_rea.py    ← REA-driven icon extraction (DIB → PNG)
│   ├── expand_all.py           ← KWAJ/SZDD expand via libmspack
│   ├── ne_res.py               ← NE resource table parser
│   ├── fetch_gtk4.py/.sh       ← Fetch GTK4 dev for root-less build
│   └── env.sh                  ← LD_LIBRARY_PATH/PKG_CONFIG_PATH setup for cargo
│
├── docs/
│   ├── INSTALL.md              ← Display manager (GDM/LightDM/SDDM/LXDM/startx) install guide
│   ├── RE-SPEC.md              ← Reverse-engineering specification
│   └── NOTICE                  ← Legal note
│
├── AGENTS.md                   ← THIS FILE
├── README.md / README.fa.md
└── RE-SPEC.md
```

---

## 2. Build environment

**Required:** `rustc` ≥ 1.75 (stable), GTK4 dev, libvte-2.91-gtk4 dev,
libasound2 dev, pkg-config, gcc.

**Root-less (sandboxed) build** — useful when you cannot `apt install`
system-wide:

```bash
# 1. install rustup in user-space
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
source "$HOME/.cargo/env"

# 2. apt download (no root) all GTK4/VTE/ALSA dev + runtime .deb files
mkdir -p ~/build/debs ~/build/prefix
cd ~/build/debs
apt download libgtk-4-dev libgtk-4-1 libgtk-4-bin libgtk-4-common \
              libvte-2.91-gtk4-dev libvte-2.91-gtk4-0 libvte-2.91-common \
              libasound2-dev libasound2t64 libasound2-data \
              libgraphene-1.0-dev libglib2.0-dev libpango1.0-dev libcairo2-dev \
              libgdk-pixbuf-2.0-dev libharfbuzz-dev libfreetype-dev libfontconfig1-dev \
              libffi-dev libpcre2-dev libmount-dev libxml2-dev libx11-dev libxext-dev \
              libxi-dev libxfixes-dev libxdamage-dev libxrandr-dev libxcomposite-dev \
              libxcursor-dev libxinerama-dev libwayland-dev libxkbcommon-dev \
              libegl-dev libepoxy-dev libcloudproviders-dev libcups2-dev libfribidi-dev \
              libthai-dev libdatrie-dev libcolord-dev libjson-glib-dev liblcms2-dev \
              libvulkan-dev libvulkan1 libgl-dev libegl-dev libgbm-dev libdrm-dev \
              libshaderc-dev glslang-dev libxcb-dri3-dev libxcb-present-dev \
              libxcb-randr0-dev libxcb-sync-dev libxcb-glx0-dev libxcb-dri2-0-dev \
              libxshmfence-dev libxxf86vm-dev libglx-dev libgles-dev

# 3. extract them into a local prefix
for d in *.deb; do dpkg-deb -x "$d" ~/build/prefix; done

# 4. build with PKG_CONFIG_PATH + LD_LIBRARY_PATH pointed at the prefix
export PKG_CONFIG_PATH="$HOME/build/prefix/usr/lib/x86_64-linux-gnu/pkgconfig:$HOME/build/prefix/usr/share/pkgconfig"
export LD_LIBRARY_PATH="$HOME/build/prefix/usr/lib/x86_64-linux-gnu"
export LIBRARY_PATH="$HOME/build/prefix/usr/lib/x86_64-linux-gnu"
export C_INCLUDE_PATH="$HOME/build/prefix/usr/include"
export XDG_DATA_DIRS="$HOME/build/prefix/usr/share:/usr/local/share:/usr/share"
cd /path/to/open31/
cargo build --release
./target/release/open31
```

Or just source `scripts/env.sh` which exports all of the above.

---

## 3. The RE pipeline (REA + rizin)

The project ships with pre-extracted artifacts in `re_out/`,
`ne_resources/`, `decompile_v03/` and `decompile_v04/`, but you can
refresh them at any time. The decompile tool is installed from **npm**
(`rea-agents`), as the project owner requested:

```bash
# rea CLI (v7.x) — installed from npm per the project owner
# ("rea را از npx نصب کن"); rizin is the official static build:
npm install --global rea-agents      # -> `rea` on PATH (v7.0.0)
REA="$(npm prefix -g)/bin/rea"
export REA_RIZIN_COMMAND=/home/z/my-project/tools/rizin/bin/rizin
# rizin static (no root needed):
#   curl -L -o rizin.tar.xz https://github.com/rizinorg/rizin/releases/download/v0.9.1/rizin-v0.9.1-static-x86_64.tar.xz
#   tar xf rizin.tar.xz && export PATH="$PWD/bin:$PATH"

# Refresh all .EXE/.CPL facts (the v0.4 run lives in decompile_v04/;
# the full script that produced it is scripts/decompile_v04.sh — run it
# BEFORE feature work, per the project owner: "first decompile, then add")
for f in PROGMAN WINFILE CARDFILE WRITE CALC CLOCK NOTEPAD SND MAIN; do
  B="windows_bin/$f.EXE"; [ -f "$B" ] || B="windows_bin/$f.CPL"
  [ -f "$B" ] || continue
  rea execute-rizin-command "$(pwd)/$B" "iI" --json   > re_out/$f.info.json
  rea execute-rizin-command "$(pwd)/$B" "iz" --json   > re_out/$f.strings.json
  rea execute-rizin-command "$(pwd)/$B" "iR" --json   > re_out/$f.resources.json
  rea execute-rizin-command "$(pwd)/$B" "iE" --json   > re_out/$f.exports.json
  rea execute-rizin-command "$(pwd)/$B" "iS" --json   > re_out/$f.segments.json
  rea execute-rizin-command "$(pwd)/$B" "pd 80 @ entry0" --json > re_out/$f.entry.asm
done
```

`scripts/rea_analysis.sh` and `scripts/decompile_v04.sh` run the whole
batch (the v0.4 dump added `CONTROL.CPL` to the list).

**Important constraints (from `RE-SPEC.md`):**

- All Windows 3.11 binaries on the floppies are **NE 16-bit x86** for
  MS Windows 3.10. Use rizin's `bin_ne` plugin. Ghidra 12.2 has no NE
  loader — rizin is the correct engine.
- Setup files on the floppies are **KWAJ-compressed** (`*_` names):
  magic `KWAJ` at 0x00, second magic `0xD127F088` at 0x04, comp method
  at 0x08 (3 = LZH for this set), data offset at 0x0A, flags at 0x0C.
  Use `libmspack` (ctypes) to expand — see `scripts/kwaj_expand.py`.
- NE resource table is at NE header offset `+0x24`; first word is the
  alignment shift (4 → 16-byte sectors here).
- `RT_GROUP_ICON = type 14 (0x800e raw)`, `RT_ICON = type 3 (0x8003 raw)`.
- 112 icons were rendered from DIBs (BITMAPINFOHEADER + palette + XOR
  rows bottom-up + 1bpp AND mask) into `assets/icons/*.png`.

---

## 4. The 3.1 sound-event map (decompiled from `SND.CPL`)

| Event name (Win 3.1)        | Asset shipped  | When Open31 plays it |
|-----------------------------|----------------|----------------------|
| `SystemStart`               | `CHIMES.WAV`   | application startup (400 ms after activate) |
| `SystemExit`                | `CHORD.WAV`    | Shut Down / Log Off confirmation |
| `SystemDefault` / `SystemHand` | `DING.WAV`  | modal dialogs, error launch, critical warnings |
| `SystemRingIn`              | `RINGIN.WAV`   | (recovered, mapped for future use) |
| `SystemRingOut`             | `RINGOUT.WAV`  | (recovered, mapped for future use) |

Source: `ne_resources/SND.strings.txt`, `re_out/SND.exports.txt`.

In Open31 source, the mapping lives in `src/audio.rs` as
`STARTUP / SHUTDOWN / DING / RINGIN / RINGOUT`. Audio is now played via
**rodio** (cpal + symphonia under the hood), the better library requested
for v0.2 — it handles resampling and channel up-mix automatically,
replacing the hand-rolled nearest-neighbour resampler from 0.1.

---

## 5. File formats

### `.CRD` (Cardfile) — clean-room re-implementation

Documented in `src/apps/cardfile.rs` module doc. Header layout:

```
0x00..0x02 : magic "MGC"  (v2; v1 uses "RRG")
0x03       : last card index used (1-based)
0x04..0x05 : card count (BE u16 for v2, LE u16 for v1)
0x06..     : card list — 53-byte header per card:
               0x00 : flags (bit 0 = has picture)
               0x01..0x02 : card index (BE u16)
               0x03..0x2A : title (40 bytes, zero-padded ASCII)
               0x2B..0x34 : reserved / body offset (LE u32 at +0x2A..+0x2E)
After the card list: concatenated NULL-terminated body texts.
```

Open31 writes v2 (`MGC`). Reading v1 (`RRG`) is supported as a courtesy.
Verified against `re_out/CARDFILE.exports.txt` and the strings dump
confirming "Cardfile", "Card", "Windows", "Device".

### `.WRI` (Write) — clean-room re-implementation

Documented in `src/apps/write.rs` module doc. Layout (Open31 v0.2 variant,
the simplest documented form):

```
0x00..0x04 : magic "WRITE"
0x05       : version byte (0x02 for Write 3.1)
0x06..0x07 : flags (LE u16, 0 in Open31)
0x08..0x0B : body length (LE u32)
0x0C..     : body text (ASCII, CRLF line endings — Write convention)
```

Verified against `re_out/WRITE.exports.txt` and the strings dump
confirming "KERNEL", "iMeasure", "iDigits", "RegisterPenApp" (Win 3.1
Pen Services hooks). Complex OLE-embedded `.WRI` files from third parties
are out of scope for v0.2; the body text is always recovered.

### `~/.config/open31/settings.ini`

```ini
screen_reader=false
sounds=true
auto_arrange=true
save_on_exit=true
scale=100
scheme=light
mouse_swapped=false
dbl_click_ms=400
pointer_speed=5
layouts=us,ir
kb_rate=20
kb_delay=250
```

### `~/.config/open31/fileassoc.ini`

```ini
[assoc]
txt=gedit "%f"
crd=open31-cardfile "%f"
wri=open31-write "%f"
png=eog "%f"
pdf=evince "%f"
```

### `~/.config/open31/shortcuts.ini`  (LEGACY — still read, not written)

```ini
[shortcut]
Firefox=firefox
My Folder=nautilus /home/user/Documents
```

Items appear in the **Desktop Shortcuts** program group.

### Desktop Shortcuts group — real `.desktop` files (NEW in 0.3)

The group is powered by `src/shortcuts.rs`:

1. It lists **every visible `.desktop` launcher** found in the standard XDG
   application directories — the user dir
   (`$XDG_DATA_HOME/applications`, i.e. `~/.local/share/applications`),
   `/usr/local/share/applications`, `/usr/share/applications` and the
   environment-specific dirs of **GNOME / KDE / MATE**
   (`/usr/share/applications/kde4`, `/usr/share/mate/applications`,
   `/usr/share/gnome/applications`, `/usr/share/applnk`) plus Flatpak
   exports and anything on `$XDG_DATA_DIRS`. Entries are deduplicated by
   desktop-file id, user dirs win (same merge order XDG menus use).
   Hidden entries (`NoDisplay=`, `Hidden=`, `Type≠Application`, missing
   `TryExec`) are skipped.
2. Shortcuts **created inside Open31 are themselves `.desktop` files**:
   File→New… (“New Program Object”) writes
   `~/.local/share/applications/open31-<slug>.desktop` (Description →
   `Name=`, Command line → `Exec=`) — so GNOME/KDE/MATE menus see them
   too. After creating, `progman::refresh_desktop_shortcuts_group()`
   rebuilds the group window in place.
3. The v0.2 `shortcuts.ini` entries above are still shown (read-only
   backwards compatibility).

Exec field codes (`%f %F %u %U %i %c %k …`) are stripped on launch;
Open31 starts shortcuts without file arguments.

### Run with NVIDIA GPU (NEW in 0.3)

`src/nvidia.rs` gates everything on **`nvidia-smi` found in $PATH**
(project-owner requirement: show the entry only when NVIDIA is really
installed). When present:

- The **Run dialog** (File→Run… / Ctrl+R) gains a
  `Run with NVIDIA GPU` checkbox.
- The **File Manager** File menu and right-click menu gain **Run** and
  **Run with NVIDIA GPU** for the focused executable (execute bits or
  `.AppImage` extension; the list shows those files with type `EXEC`).
- The **Program Manager** File menu gains **Run Application with NVIDIA
  GPU** (added after v0.3.0 tag on the project-owner's request): select a
  program icon in any group window — a `.desktop` shortcut or a Linux app —
  then File→Run Application with NVIDIA GPU launches that icon's command
  through PRIME offload. The entry is only rendered when `nvidia-smi`
  exists; the `app.run-nvidia` action starts **disabled** and is enabled by
  the group FlowBox `selected-children-changed` handler
  (`progman::update_focused_cmd`) only while the focused item is an
  external command (`ItemKind::Linux`) — built-in apps are windows of the
  shell process itself and placeholders cannot run.
- Launching wraps the command with `env __NV_PRIME_RENDER_OFFLOAD=1
  __GLX_VENDOR_LIBRARY_NAME=nvidia __VK_LAYER_NV_optimus=NVIDIA_only`
  — exactly what `prime-run` sets (NVIDIA PRIME render offload).
  `env` is used because `glib::spawn_command_line_async` splits argv
  itself and never invokes a shell.
- The `fm.*` actions are registered once on the File Manager content box,
  so the menu bar and the right-click popover share the same enabled
  state (this also fixed the dead menu-bar entries from 0.2).

---

## 6. Program Manager groups (decompiled from `PROGMAN.MENU`)

The Win 3.1 Program Manager menu (recovered from `ne_resources/PROGMAN.menus.txt`)
is:

```
&File        New… / Open / Move… / Copy… / Delete / Properties… / Run… / E&xit Windows…
&Options     Auto Arrange / Minimize on Use / Save Settings on Exit
&Window      Cascade / Tile / Arrange Icons
&Help        Contents / Search / How to Use / Tutorial / About…
```

Open31 reproduces this and **adds**:

- **File → Log Off…** (separate from Exit Windows, as the project owner
  requested; also available via right-click desktop → "Log Off…")
- Right-click desktop → context menu (Open Control Panel / Network
  Settings / Cycle Keyboard Layout / About / Log Off / Shut Down)
- System tray → right-click → same menu + Wi-Fi submenu

Program groups in v0.2 (in desktop order):

| Group                | Items                                                                 |
|----------------------|-----------------------------------------------------------------------|
| Main                 | File Manager, Control Panel, MS-DOS Prompt, (Windows Setup, PIF Editor — placeholders) |
| Accessories          | Notepad, Clock, Calculator, Cardfile, Write, Terminal Emulator         |
| Games                | Solitaire, Minesweeper (placeholders — use Linux Games instead)       |
| **Linux Internet**   | Firefox, Chromium, Epiphany, Thunderbird, Transmission, FileZilla, Pidgin, HexChat, Liferea, Discord, Telegram, Signal (installed-only) |
| **Linux Games**      | gnome-mines, AisleRiot Solitaire, Mahjongg, Tetravex, Sudoku, Nibbles, Robots, Tali, Steam, 0 A.D., SuperTuxKart, Minecraft (installed-only) |
| **Linux Programming**| VS Code, VSCodium, Geany, Eclipse, IntelliJ, PyCharm, Godot, Qt Creator, Glade, DBeaver, GDB, gitg (installed-only) |
| **Linux Preferences**| GNOME Settings, Tweaks, KDE System Settings, XFCE Settings, LXQt Config, MATE CC, arandr, nm-connection-editor, blueman, pavucontrol, gnome-users, power-stat (installed-only) |
| **Linux Office**     | LibreOffice Writer/Calc/Impress/Draw/Base/Math, AbiWord, Gnumeric, Evince, Okular, GIMP, Inkscape, Blender (installed-only) |
| **Linux Multimedia** | VLC, mpv, Totem, Audacity, Brasero, Cheese, OBS, Kdenlive, Rhythmbox, Spotify (installed-only) |
| Linux Apps           | catch-all detected Linux apps (Firefox, GIMP, Nautilus, etc.)         |
| **Desktop Shortcuts**| all visible `.desktop` launchers of the machine (GNOME/KDE/MATE/system + Flatpak), shortcuts created via File→New… (`open31-*.desktop`), plus legacy `shortcuts.ini` |
| StartUp              | (empty by default; user can populate)                                |

Detection: `which <first token of cmd>` succeeds → item shown.

---

## 7. Keyboard layout switching (Win+Space, all XKB languages)

- `src/apps/keyboard.rs::all_xkb_layouts()` enumerates **every** XKB
  layout known to the system via `localectl list-x11-keymap-layouts`
  (preferred) or by parsing `/usr/share/X11/xkb/rules/base.lst`
  (fallback). A built-in baseline of 26 layouts is always available.
- The user ticks one or more layouts in the Keyboard applet; the choice
  is persisted as `layouts=us,ir,…` in `settings.ini`.
- `src/kbdlayout.rs::install_shortcut()` registers a window-level
  `EventControllerKey` that captures **Super+Space** (Win+Space) and
  calls `cycle_next()`, which:
  1. sets `XKB_DEFAULT_LAYOUT=<next>` env var,
  2. runs `setxkbmap <next>` on X11,
  3. calls `a11y::announce("Keyboard layout switched to <Pretty Name>")`
     so Orca / at-spi speaks the change through the live region.
- The system tray shows the current layout's pretty name (looked up from
  the system XKB list, so any language works).

---

## 8. Network settings + system tray status (NetworkManager)

- `src/apps/network.rs` shells out to **`nmcli`** (NetworkManager CLI)
  for every operation:
  - status: `nmcli -t -f NAME,TYPE,DEVICE,STATE con show --active`
  - WiFi scan: `nmcli -t -f SSID,SECURITY,SIGNAL dev wifi list`
  - WiFi connect: `nmcli dev wifi connect <ssid> [password <pwd>]`
  - WiFi disconnect: `nmcli dev wifi disconnect <ssid>`
  - DHCP/static: `nmcli con mod <active> ipv4.method auto|manual`
    + `ipv4.addresses / ipv4.gateway / ipv4.dns`
- The cached status string is published through
  `apps::network::cached_status()` for the system tray to read.
- The tray indicator (bottom-right) shows Online/Offline and refreshes
  every 5 s via `apps::network::refresh_status()`; right-click opens the
  Wi-Fi submenu (Connect… / Disconnect / Open Network Settings…).

---

## 9. Accessibility (Orca) — the v0.4 overhaul

v0.4 exists because the project owner (a screen-reader user) reported
that desktop accessibility for the blind was effectively **zero** in
v0.3: clicking a program did not announce or focus the new window and
there was no way to reach it. What changed (all verified in the source):

- `src/a11y.rs` toggles Orca via `Win+Alt+S` (persisted as
  `screen_reader=true` in `settings.ini`). Orca is started with
  `--replace`, and `NO_AT_BRIDGE` is cleared from the environment so
  GTK4's AT-SPI backend can never be silently disabled.
- **Every MDI child is a real AT-SPI window**: `Win31Window` (shell.rs)
  sets `AccessibleRole::Dialog` and its title as the accessible `Label`
  property — Orca announces "<title> dialog" and lists it in the
  window hierarchy.
- **Focus follows windows**: `apps::launch` calls
  `Win31Window::focus_window()` after filling the content — restore if
  minimized, raise, move keyboard focus to the first focusable widget
  (DFS helper `first_focusable`), announce the switch. The same happens
  at startup: focus lands on the first program-group icon 300 ms after
  launch, so arrow keys immediately navigate programs.
- **Alt+Tab works everywhere**:
  - in the Open31 session, `wm.rs` (after verifying it really owns the
    `WM_S<n>` selection — it never steals keys from a host WM) grabs
    Alt+Tab / Shift+Alt+Tab on the root (Tab keycode located via
    `get_keyboard_mapping`, NumLock/CapsLock-safe grab combos) and
    cycles `_NET_CLIENT_LIST` order, raising + focusing each top-level
    window and updating `_NET_ACTIVE_WINDOW`;
  - when a host WM owns Alt+Tab, a window-level `EventControllerKey`
    in main.rs cycles the MDI children instead
    (`Win31Window::cycle_windows`).
- **Ctrl+Esc opens the authentic Windows 3.1 Task List**
  (`Win31Window::task_list`): a modal dialog listing every open window
  with Switch To / End Task / Cascade / Tile / Cancel. Rows announce
  themselves as they are selected; Enter or double-click switches to
  the chosen window; End Task closes it and reopens the list.
- Every interactive widget still gets an AT-SPI label via
  `a11y::set_label(widget, "…")` (`gtk4::accessible::Property::Label`)
  — program icons announce "Program item <name>: press Enter or
  double-click to start", minimized windows announce "click to
  restore", and so on.
- A hidden `Label` with role `Alert` is the live region for spoken
  announcements (`a11y::announce(text)`).

### 9.1 v0.4.1 — the verbosity fix (project-owner decision)

After using v0.4 the owner reported **"پرگوییش زیاده"** — the screen
reader talked far too much. Root cause: v0.4 forced an announcement for
every event, including ones Orca already speaks itself (focus changes,
check-box toggles, list-box row selection), so the user heard everything
twice. The v0.4.1 policy, which agents MUST keep:

1. **Orca reads focus — never duplicate it.** No `announce()` in
   `focus_window()`, in the Task List row selection, in menu check-box
   toggles, or right before opening a built-in app window. If a focus
   change follows an action, say nothing; Orca reads the focused widget
   and the `Dialog` label of its ancestor MDI child.
2. **Announce only what has no focus feedback**: network state change
   (Online ↔ Offline, only on change — never on the 5 s poll), window
   minimized/restored, "Ending task <x>", keyboard layout switch
   (Win+Space), screen-reader on/off, external-command start/failure,
   file saved, card added/deleted, settings applied, "Shortcut <x>
   created". The startup orientation message is one short sentence.
3. **No speech-dispatcher / spd-say** — the owner explicitly removed
   this dependency; speech output goes through Orca + the AT-SPI live
   region only.
4. **The built-in EWMH window manager (`wm.rs`) stays.** Do not swap it
   for marco/mutter/openbox — it is what makes Open31 a self-contained
   session (MapRequest/ConfigureRequest granting, `_NET_ACTIVE_WINDOW`,
   Alt+Tab grab) with zero external WM dependencies.
5. **Focus never goes silent**: closing the focused MDI child moves
   keyboard focus to the last remaining window (`Win31Window::close`).
6. Tray items (`systray.rs`) are real `Button`s (keyboard-reachable),
   and each AT-SPI label always reflects the live state, e.g.
   "Network status: connected. Enter opens Network settings…".

### 9.2 v0.4.2 — Ctrl cuts speech; deb-free a11y; appimagetool continuous

Project-owner decisions for 0.4.2 (agents MUST keep these):

1. **The Ctrl key cuts off speech.** Any Ctrl-modified key press (or a
   bare Ctrl press) calls `a11y::interrupt()` at the window capture
   phase: the live region is cleared and the one stale follow-up
   announcement is dropped. The key is never consumed — Ctrl+C,
   Ctrl+X, Ctrl+Esc keep working. Orca stops the current utterance on
   the key press itself.
2. **Accessibility is fixed WITHOUT deb packages** — no at-spi2-core,
   no python3-gi test harness. Everything ships inside the app: GTK4's
   own AT-SPI backend (standard on every desktop session), AT-SPI
   labels on every widget, real `Button`s for tray items, keyboard
   focus management, and the Ctrl interrupt. Verification is the
   Xvfb smoke test (app + built-in WM run, screenshot) plus the
   user's real Orca session.
3. **AppImage packaging uses the appimagetool `continuous` release**
   from GitHub (AppImage/appimagetool) with the type2-runtime
   `continuous` (static libfuse 3) — see `scripts/build_appimage.sh`.

### 9.3 v0.4.3 — `orca --replace &` detached + Alt+Space system menu + Win 3.1 keyboard model (Window-Eyes REA evidence)

Project-owner decisions for 0.4.3 (agents MUST keep these):

1. **Orca is started exactly like the shell command `orca --replace &`.**
   `a11y.rs` runs `sh -c "orca --replace >/dev/null 2>&1 &"` with stdio
   to /dev/null — Orca is fully detached from open31 and is NOT a tracked
   Child process any more (the old direct spawn with an inherited Child
   handle is why Orca never started on the owner's machine). Orca is
   detected via `sh -c "command -v orca"` (not `which`, which is missing
   on some systems) and stopped with `orca --quit` + pkill fallback.
2. **Alt+Space opens the classic Windows 3.1 system menu of the active
   window.** A per-window capture-phase `EventControllerKey` on each
   `Win31Window::root` pops the Restore / Minimize / Maximize / Close
   `PopoverMenu` — with full keyboard navigation, Orca reads every item.
   The on-titlebar control-menu button is now a REAL PNG icon drawn in the
   authentic Win 3.1 style and is **presentational**: presentation role +
   never focusable + invisible to Orca (the old unicode "≡" glyph was read
   aloud as "identical to" — owner: "the icon is only for sighted users,
   for the blind it is ONLY the Alt+Space shortcut"). Minimize/Maximize
   title-bar buttons also use real PNG triangles and keep their labels.
3. **Alt+F4 closes the active window; on Program Manager it opens the
   classic Exit Windows dialog** ("This will end your Windows session.",
   Shut down / Log off / Cancel). wm.rs grabs F4 (XK_F4) next to Alt+Tab;
   when the active X window is Open31's main shell window (identified by
   `_NET_WM_PID` == our pid and NOT `_NET_WM_WINDOW_TYPE_DIALOG`) the key
   is forwarded into the GTK shell (`Win31Window::alt_f4`): focused MDI
   child → close it, else → Exit Windows dialog. Our dialogs and external
   programs get a graceful `WM_DELETE_WINDOW` instead.
4. **Ctrl+Tab / Ctrl+Shift+Tab cycle the Program Manager group windows**
   (real Win 3.1 MDI behaviour) and **Alt+Tab / Alt+Shift+Tab cycle the
   shell windows and announce "<title> activated"** — the WM forwards
   Alt+Tab into `Win31Window::cycle_windows` when the shell is active and
   cycles X top-levels when a dialog/external program is active.
5. **Every freedesktop.org Linux category becomes a LINUX-prefixed group**
   (Linux Internet / Games / Programming / Office / Multimedia / Education /
   Science / Preferences / System / Apps) filled from a FULL scan of the
   installed `.desktop` files (Categories= parsed in shortcuts.rs) merged
   with the built-in candidates. **Empty groups are not created.** Group
   content scrolls (ScrolledWindow) because Linux Apps can hold dozens of
   items.
6. **Orca reads ONLY the program names in Program Manager** — item a11y
   labels are exactly the program name (no "press Enter or double-click"
   tails). Enter AND double-click both launch (FlowBox child-activated).
7. **No unicode emoji/symbols anywhere on the desktop** — all title-bar
   glyphs are generated PNGs (`assets/icons/sysmenu.png`, `minbtn.png`,
   `maxbtn.png`).
8. **Window-Eyes 3.1 REA evidence applied** (`docs/windoweyes-rea-report.md`,
   `decompile_we31/` — the owner-supplied retail WE 3.1 CD was reverse
   engineered, NE resources decoded):
   - clipboard key labels from the real Key Label Dictionary: Ctrl+C
     "Copied to clipboard", Ctrl+X "Cut to clipboard", Ctrl+V "Pasted from
     clipboard" (`a11y::announce_after_interrupt` re-arms the live region);
   - "<title> activated" announcements (WE verbosity "Window Activated");
   - name-only program items (WE Field Name/Data model);
   - Alt+F4 Exit Windows dialog (WE "This will shut down Window-Eyes." +
     Win 3.1 "This will end your Windows session.").

Keyboard cheat sheet (v0.4):

| Keys                       | Action                                        |
|----------------------------|-----------------------------------------------|
| Arrows / Tab               | move between program icons and group windows  |
| Enter (on a program icon)  | open the program (double-click too)           |
| Ctrl                       | cut off screen-reader speech (v0.4.2)         |
| Ctrl+C / X / V             | "copied / cut / pasted from clipboard" labels (v0.4.3, Window-Eyes Key Label Dictionary) |
| Alt+Space                  | system menu of the active window (v0.4.3; since v0.4.4 non-focusable — blind users press the letters R / N / X / C) |
| Alt+F4                     | close active window; Exit Windows dialog on Program Manager (v0.4.3) |
| Alt+Tab (± Shift)          | cycle PROGRAM windows, announces "<title> activated" (v0.4.4: repeat gate + groups excluded + minimized skipped) |
| Ctrl+Tab (± Shift)         | cycle Program Manager group windows — since v0.4.4 the ONLY way to move between groups |
| Ctrl+Esc                   | Windows 3.1 Task List                         |
| Win+Space                  | cycle keyboard layouts (announced)            |
| Win+Alt+S                  | toggle Orca screen reader                     |

### 9.4 v0.4.4 — non-focusable window controls, Alt+Tab fixed, Ctrl+Tab is the only group path, real resolution change

Project-owner requests (translated from the Persian message):

* **"Make Minimize / Maximize / Close NOT focusable."** The title-bar
  Minimize/Maximize buttons and every item of the Alt+Space system menu
  now have the `presentation` AT-SPI role and `can_focus == false`: they
  are clickable by mouse, but Tab never lands on them and Orca never
  announces them. The blind user's path is the keyboard menu — Alt+Space
  opens it, the Win 3.1 Control-menu letters act:
  **R** = Restore, **N** = Minimize, **X** = Maximize, **C** = Close,
  Escape closes the menu. On open Orca says the menu once ("System menu:
  Restore R, Minimize N, Maximize X, Close C…") and every action is
  announced by its RESULT ("X minimized", "X restored", …) — the
  Window-Eyes Menu-Mode model (read the menu, wait for the letter) with
  no focusable widgets to trap the focus chain.
* **Alt+Tab bug fixed.** The WM thread used to fire a full window switch
  on EVERY Alt+Tab KeyPress — with XKB detectable auto-repeat that meant
  ~30 switches/second while held, so one tap landed on a random window.
  The WM now gates Alt+Tab and Alt+F4 at **180 ms** (a hold cycles ~5
  windows/s like the real Win 3.1 switcher, a tap switches exactly once),
  minimized windows are skipped (they silently swallowed switches), and
  Alt+Tab with nothing else open announces WHY ("No other windows…")
  instead of staying silent.
* **Ctrl+Tab is the ONLY way to move between groups.** The group windows
  are removed from the Alt+Tab window cycle (`progman::group_roots()`
  filter in `Win31Window::cycle_windows`): Alt+Tab = program windows,
  **Ctrl+Tab / Ctrl+Shift+Tab = group windows** (announced per group).
  The two cycles can no longer fight each other.
* **Orca reads each program name EXACTLY ONCE.** The FlowBox item's
  icon and visible label are `presentation` widgets now — the
  FlowBoxChild's accessible label (the program name) is the only thing
  AT-SPI sees. Same treatment for the window title text (the window
  root already carries the title as its accessible name).
* **Focus never dies after Minimize.** The minimized window hands
  keyboard focus to the most recently opened remaining window before it
  hides, so Orca keeps talking and Tab keeps working.
* **Display Settings really changes the resolution** (owner: "یک کاری
  کن رزولوشن را بتونیم تغییر بدیم"). The Desktop Area list is parsed
  from `xrandr --query` (per-output mode list, current mode
  preselected, deduplicated per size with the highest refresh rate)
  and Apply runs `xrandr --output <name> --mode <WxH> [--rate <rr>]`,
  announcing success or the xrandr error. UI scaling + colour scheme
  unchanged. On Wayland / without xrandr the panel degrades to the
  read-only info note.
* The LINUX-prefixed group titles are now UPPERCASE
  (LINUX INTERNET, LINUX GAMES, LINUX PROGRAMMING, LINUX OFFICE,
  LINUX MULTIMEDIA, LINUX EDUCATION, LINUX SCIENCE, LINUX PREFERENCES,
  LINUX SYSTEM, LINUX APPS) — matching the owner's "LINUX GAMES"
  example; empty groups still are not created.

---

## 10. AppImage packaging (FUSE 3) + installer

The release ships a single **AppImage** that embeds the official
**FUSE 3 runtime** so it mounts on modern distros where only libfuse3
exists (Fedora 36+, Ubuntu 23.04+, Arch…). There is **no smart launcher
and no --appimage-extract-and-run fallback** anywhere — removed in v0.3
by project decision.

Toolchain (fetched automatically by `scripts/build_appimage.sh`):

- **appimagetool** — latest `continuous` build from
  `github.com/AppImage/appimagetool` (FUSE3-compatible).
- **runtime** — `type2-runtime` `continuous` `runtime-x86_64`, compiled
  against static libfuse 3.15.0 with the `mount.c` patch that searches
  `$PATH` for `fusermount3` OR `fusermount`. `build_appimage.sh` passes
  it via `--runtime-file` and VERIFIES the embedded runtime by grepping
  for the `$FUSERMOUNT_PROG` marker in the final AppImage.

The AppImage bundles:

- the `open31` release binary,
- `assets/icons/*.png` + `assets/sounds/*.WAV`,
- the GTK4 + VTE + ALSA + glib + pango + cairo + … runtime `.so`s
  (collected via `apt download` + `dpkg-deb -x` — see `scripts/build_appimage.sh`),
- `AppRun` (a tiny shell that sets `LD_LIBRARY_PATH`, `GDK_PIXBUF_MODULE_FILE`,
  `XDG_DATA_DIRS`, then execs the binary),
- `open31.desktop` + `open31.png` for the icon.

Build it:

```bash
scripts/build_appimage.sh
# → download/Open31-v0.4.2-x86_64.AppImage (embeds the FUSE 3 runtime)
```

Run it on any x86_64 Linux with the fuse3 helper (present by default on
current distros):

```bash
chmod +x Open31-v0.4.3-x86_64.AppImage
./Open31-v0.4.3-x86_64.AppImage
```

### install/ — install / uninstall / update (v0.3; offline bundle since v0.4.2)

**Offline bundle:** the GitHub release ships
`Open31-v0.4.3-bundle-x86_64.zip` — unzip it and you get the
`Open31-v0.4.3-x86_64.AppImage` plus `install.sh`, `uninstall.sh`,
`update.sh`, the `open31-session` entry script, `open31.png` and the
Persian `README.fa.md` in one folder; `./install.sh` does everything
(system install if root, otherwise automatic `~/.local` user install).

`open31/install/install.sh` (with `uninstall.sh` + `update.sh`) installs
real files — **never extract-and-run**:

1. AppImage → `$PREFIX/Open31-x86_64.AppImage`
   (system `$PREFIX=/opt/open31`, user `$PREFIX=~/.local/share/open31`).
2. Session script → `$PREFIX/bin/open31-session` (execs the AppImage
directly; no launcher).
3. XSession entry → `xsessions/open31-session.desktop` (GDM/LightDM/SDDM/LXDM).
4. Application entry → `applications/open31.desktop` (`Exec=` points at
the AppImage itself).
5. Icon → hicolor + desktop/icon cache refresh.
6. **No root → automatic user install** (`~/.local/...`) — the owner
requirement "if install runs without root it must install for the user".

For display-manager / startx integration, see `docs/INSTALL.md`.

---

## 11. Coding conventions

- Every new module starts with a `//!` doc comment that cites the RE
  evidence (which `re_out/*.txt` file or which string offset backs the
  behaviour). This is the **clean-room paper trail**.
- No Microsoft code is ever imported or compiled in. Only:
  - observable binary facts (offsets, magic numbers, resource counts),
  - extracted UI assets (icons, sounds) — treated as data.
- New settings go through `settings::with_mut(|s| …)` so they persist
  to `~/.config/open31/settings.ini`.
- New actions go through `gio::SimpleAction` + `app.add_action(…)` and
  are referenced from `gio::Menu` entries (this is how Win 3.1 menus
  map onto GTK4).
- All long-running shell work (nmcli, setxkbmap, xset) runs in a
  `std::thread::spawn` and communicates back via a
  `std::sync::mpsc::channel` polled from `glib::timeout_add_local`.
  Never block the GTK main loop, and never send GTK widgets across
  threads.
- Audio is always called via `audio::play(audio::DING)` etc., so the
  user's "sounds off" setting is respected.

---

## 12. Testing notes (xdotool)

The project owner asked us to use `xdotool` for black-box UI tests.
A basic smoke test (must be run inside an X or Xvfb session with the
AppImage mounted):

```bash
Xvfb :99 -screen 0 1024x768x24 &
export DISPLAY=:99
./Open31-v0.4.3-x86_64.AppImage &
OPEN31_PID=$!
sleep 2

# 1. startup chime + window appeared?
xdotool search --name "Program Manager" windowactivate

# 2. right-click the desktop → expect "Log Off…" to appear
xdotool click 3
sleep 1

# 3. Win+Space → expect the a11y live region to announce layout change
xdotool key super+space

# 4. open the File Manager via Ctrl+R "nautilus" Run dialog
xdotool key ctrl+r
xdotool type "xterm"
xdotool key Return

kill $OPEN31_PID
```

`xdotool` is available as a Debian package (`apt install xdotool`) or
downloadable via `apt download xdotool` for root-less setups.

---

## 13. Legal

- **Personal study project.** No Microsoft code is included or
  distributed. Only observable facts and extracted UI assets (icons,
  sounds) from the retail disks are shipped, as permitted by the project
  owner for personal use.
- The extracted icons and sounds are property of their respective rights
  holders; redistribution may require permission. The Open31 source code
  itself (Rust) is MIT-licensed.
- See `NOTICE` for the full legal text.

— End of `AGENTS.md` —
