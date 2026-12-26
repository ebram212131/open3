# Open31

**A Windows 3.1-style desktop for Linux** — Rust + GTK4, clean-room, rewritten
from scratch in v1.0.0; v1.1.0 adds the self-managed marco session and the
notification center.

![Open31](docs/smoke-test.png)

## What is this?

Open31 recreates the Windows 3.1 desktop experience on Linux: the Program
Manager with its program groups, the File Manager, Notepad, Cardfile, the
Control Panel, the Calculator, Clock, Write and an MS-DOS Prompt (a real
Linux terminal) — all with the authentic 1992 look, sounds and keyboard
model, and all fully usable with the Orca screen reader.

## Architecture (v1.1.0 — from-scratch rewrite)

Every Windows 3.1 program is **its own binary**, exactly like the retail
Win 3.1 EXEs (PROGMAN.EXE launched separate processes):

| Binary | Windows 3.1 equivalent |
| --- | --- |
| `open31` | Program Manager (the shell: MDI program groups, Run dialog, Task List, system-tray group, notifications) |
| `open31-winfile` | File Manager |
| `open31-notepad` | Notepad |
| `open31-cardfile` | Cardfile (reads/writes the classic `.CRD` format) |
| `open31-control` | Control Panel (Sound / Display / Keyboard / Mouse / Network applets) |
| `open31-calc` | Calculator |
| `open31-clock` | Clock |
| `open31-write` | Write (`.WRI` format) |
| `open31-dos` | MS-DOS Prompt (VTE terminal running your shell) |

**marco (MATE) is the window manager — and Open31 owns the session.**
When no window manager is running yet (display manager, `startx`),
Open31 **starts marco itself** and stops it again on log off. Started
inside an existing desktop (GNOME, KDE, XFCE, MATE, Wayland…) it refuses
to run with a classic *Session Error* dialog, because two desktops must
never fight over one screen:

```bash
open31            # the whole session: starts marco itself
```

### Notifications (v1.1.0)

Open31 **is the notification server of its session**: it serves
`org.freedesktop.Notifications` on the session bus (zbus). Every
notification — `notify-send`, GNOME apps, anything speaking the desktop
notification spec — lands in the **Notifications group** of the Program
Manager, pops up as a Win 3.1-style toast in the bottom-right corner, plays
RINGIN and **is read aloud by Orca** through the live region. The System
Tray has a notification indicator with the unread count; its right-click
menu offers **Open Notifications**, **Do Not Disturb** (silent — the group
still collects everything) and **Clear All Notifications**. Critical
(urgency-2) notifications bypass Do Not Disturb, the standard behaviour.

### The keyboard model (screen-reader driven)

| Keys | Action |
| --- | --- |
| **Ctrl+Tab / Ctrl+Shift+Tab** | next / previous Program Manager group |
| **Page Down / Page Up** | next / previous group |
| **Tab** | cycles **within the current group only** — it can never walk into the next group |
| Ctrl+Esc | the Windows 3.1 Task List (every top-level window) |
| Ctrl | cuts off screen-reader speech |
| Win+Space | cycle the keyboard layout (announced) |
| Win+Alt+S | toggle the Orca screen reader |
| Alt+Space | the classic system menu (letters R / N / X / C) |
| Enter / double-click | start the selected program |

The group-switch keys exist **only inside Program Manager** — no other
Open31 window interprets Page Up / Page Down as group switching.

### Accessibility

Orca is never confused by extra AT-SPI noise: **default labels only.**
Widgets are exposed exactly as GTK builds them, with their visible text;
the frame buttons are visual-only; the program groups announce each program
name exactly once. The live region speaks only what has no focus feedback
(network change, layout switch, screen reader on/off, file saved, …).

### The Linux program groups

Every freedesktop `Categories=` value of the installed `.desktop` launchers
becomes its own **LINUX-prefixed group** (LINUX INTERNET, LINUX GAMES,
LINUX OFFICE, …) — filled from a full scan of the machine, merged with a
curated candidate list, and empty groups are never created.

### Run with NVIDIA GPU

Whenever `nvidia-smi` is present, the Run dialog gains a *Run with NVIDIA
GPU* checkbox and the File Manager + Program Manager gain the corresponding
menu entries — launching through PRIME render offload
(`__NV_PRIME_RENDER_OFFLOAD=1 …`).

## Building

Root-less (the project-owner mandated path — dependencies come from
`apt download`):

```bash
scripts/apt-download-deps.sh     # apt download the GTK4/VTE/ALSA closure
source scripts/env.sh            # PKG_CONFIG_PATH / LD_LIBRARY_PATH / …
cargo build --release            # builds all nine binaries
./target/release/open31          # starts marco itself
```

Or natively: `libgtk-4-dev libvte-2.91-gtk4-dev libasound2-dev` and a plain
`cargo build --release`.

### AppImage

```bash
scripts/build_appimage.sh        # → download/Open31-1.1.0-x86_64.AppImage
```

The AppImage embeds the official FUSE 3 runtime and bundles all nine
binaries, the icons/sounds and the GTK4 runtime libraries. See
[docs/INSTALL.md](docs/INSTALL.md) for display-manager integration
(GDM / LightDM / SDDM / startx).

## Releases

`scripts/make_release.py` (PyGithub) creates the GitHub release and uploads
the AppImage + the offline install bundle.

## License

MIT — see [LICENSE](LICENSE). The Open31 source is a clean-room
re-implementation; no Microsoft code is included. The icons and sounds are
extracted from the retail Windows 3.1 floppy images for personal study —
see [NOTICE](NOTICE).
