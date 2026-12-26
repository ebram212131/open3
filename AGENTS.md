# AGENTS.md — Open31 Developer & AI-Agent Guide (v1.0.0)

This file is the contract for any human developer or AI agent who wants
to **build, extend or debug** Open31. Read it before you touch the source.

Open31 is a Windows 3.1-style desktop for Linux, written in Rust + GTK4
(gtk4-rs) and built **clean-room** from observable Windows 3.11 behaviour
and recovered UI assets. **No Microsoft code is included or distributed.**

**Current version: v1.0.0 — the complete from-scratch rewrite.** The v0.x
line (single binary + built-in EWMH window manager) is gone.

---

## 1. The v1.0.0 architecture (project-owner decisions)

1. **Every built-in program is its own binary** (like the retail EXEs):
   `open31` (Program Manager), `open31-winfile`, `open31-notepad`,
   `open31-cardfile`, `open31-control`, `open31-calc`, `open31-clock`,
   `open31-write`, `open31-dos`. Program Manager finds its siblings next
   to its own executable (workspace `target/release`, AppDir `usr/bin`,
   install prefix) and spawns them — each opens a real separate window.
2. **marco (MATE) is the window manager.** The built-in EWMH WM of v0.x is
   **deleted**. Open31 only *checks* (via x11rb: `_NET_SUPPORTING_WM_CHECK`
   / `WM_S0`) and warns when no WM is running; it never starts one.
3. **The keyboard model** (owner request, screen-reader driven):
   - Ctrl+Tab / Ctrl+Shift+Tab **and** Page Down / Page Up switch between
     the Program Manager groups — these keys exist ONLY inside Program
     Manager;
   - plain Tab cycles within the current group only and can never escape
     into the next group;
   - Ctrl+Esc opens the Task List (real EWMH `_NET_CLIENT_LIST` via x11rb:
     Switch To activates `_NET_ACTIVE_WINDOW`, End Task sends
     `_NET_CLOSE_WINDOW`);
   - Ctrl cuts speech; Win+Alt+S toggles Orca; Win+Space cycles layouts.
4. **The system tray is its own Program Manager group** ("System Tray"):
   network status button, keyboard-layout button, clock; right-click
   opens the Wi-Fi / session menus (app.* actions).
5. **Accessibility: default labels ONLY.** No custom AT-SPI labels on
   widgets that carry their own text; widgets with no text get exactly
   their visible text; nothing verbose anywhere. Orca reads the program
   names exactly once. The live region announces only what has no focus
   feedback.
6. **LINUX groups from the Categories field**: the full `.desktop` scan
   sorts every launcher into LINUX-prefixed groups (LINUX INTERNET,
   LINUX GAMES, …); empty groups are never created.
7. **Run with NVIDIA GPU** stays, gated on `nvidia-smi` (PRIME render
   offload env vars).

## 2. Repository layout

```
open3/
├── Cargo.toml                  ← workspace (resolver 2), release profile
├── crates/
│   ├── open31-common/          ← shared lib: chrome (Win31 frame + MDI
│   │                             child), style.css, settings, a11y live
│   │                             region + Orca toggle, audio (rodio),
│   │                             nvidia, desktop (.desktop engine),
│   │                             fileassoc, netstatus, xkb, spawn
│   ├── open31/                 ← Program Manager (groups, tray group,
│   │                             Run dialog, Task List, x11rb helpers)
│   ├── open31-winfile/         ← File Manager
│   ├── open31-notepad/         ← Notepad (File/Edit/Search/Help menus)
│   ├── open31-cardfile/         ← Cardfile (.CRD clean-room)
│   ├── open31-control/         ← Control Panel (+ display/keyboard/
│   │                             mouse/network/sound applets; deep-link
│   │                             arg `open31-control network`)
│   ├── open31-calc/            ← Calculator
│   ├── open31-clock/           ← Clock
│   ├── open31-write/           ← Write (.WRI clean-room)
│   └── open31-dos/             ← MS-DOS Prompt (VTE + user's shell)
├── assets/                     ← icons (128 PNGs) + sounds (5 WAVs)
├── scripts/
│   ├── apt-download-deps.sh     ← root-less dependency fetch (apt download)
│   ├── env.sh                   ← PKG_CONFIG_PATH/LD_LIBRARY_PATH for build
│   ├── build_appimage.sh       ← AppImage with FUSE3 runtime (all 9 bins)
│   └── make_release.py         ← PyGithub release creation
├── install/                    ← install.sh / uninstall.sh / update.sh /
│                                 open31-session / README.fa.md / icon
├── docs/INSTALL.md             ← display-manager integration guide
├── README.md / README.fa.md
└── LICENSE / NOTICE
```

## 3. Build

Root-less (owner-mandated path — dependencies via `apt download`):

```bash
scripts/apt-download-deps.sh    # fills ~/build/prefix with the GTK4/VTE/
                                # ALSA closure extracted from .debs
source scripts/env.sh           # exports PKG_CONFIG_PATH, LD_LIBRARY_PATH…
cargo build --release           # all nine binaries
```

Native alternative: install `libgtk-4-dev libvte-2.91-gtk4-dev
libasound2-dev` and run `cargo build --release`.

`scripts/build_appimage.sh` builds the FUSE3-runtime AppImage with all
nine binaries, assets and GTK runtime libraries, then zips the offline
bundle (AppImage + install.sh + session + Persian README).

## 4. Coding conventions

- Every module starts with a `//!` doc comment. Clean-room evidence (menu
  facts, file formats, behaviours) is cited there, never Microsoft code.
- Settings go through `open31_common::settings::with_mut(|s| …)` — they
  persist to `~/.config/open31/settings.ini` and every process re-reads
  them as needed (the Control Panel applets are separate processes!).
- Long shell work (nmcli, xrandr, setxkbmap) runs in `std::thread::spawn`
  and reports back through a channel polled by `glib::timeout_add_local`.
  Never block the GTK main loop.
- Audio is always `open31_common::play_sound(open31_common::DING)` so the
  user's "sounds off" setting is respected.
- **No emoji / no unicode symbols** in the UI — window glyphs are PNGs
  (`assets/icons/sysmenu.png`, `minbtn.png`, `maxbtn.png`).
- gtk4-rs 0.10 specifics used here: `glib::clone!` uses the **attribute
  syntax** (`#[weak] x, #[upgrade_or] expr, move || …`), `set_title`
  takes `Option<&str>`, `DateTime::format` returns `Result`.

## 5. Testing

Xvfb smoke test (no WM — open31 shows its "no window manager" warning
dialog, which is expected in this environment):

```bash
Xvfb :99 -screen 0 1280x800x24 &
source scripts/env.sh
export OPEN31_ASSETS=$PWD/assets
DISPLAY=:99 ./target/release/open31 &          # Program Manager
DISPLAY=:99 ./target/release/open31-winfile &   # etc.
# screenshot: xwd -root -display :99 | xwdtopnm | pnmtopng
```

Note: inside bare Xvfb (no GLX) the NGL renderer may leave TreeView-heavy
windows black — run with `GSK_RENDERER=cairo` for headless testing. On a
real X server with marco this does not happen.

## 6. Accessibility policy (keep it!)

1. Default labels only. A widget is labelled ONLY when it carries no text
   of its own, and then with exactly its visible text.
2. Orca reads focus — never duplicate it. No `announce()` on focus change,
   list-box selection, check-box toggles or window opens.
3. Announce only what has no focus feedback: network state change (on
   change only), keyboard layout switch, screen-reader on/off, external
   command failure, file saved, card added/deleted, settings applied,
   "<group> activated" on group switch, "Ending task <x>".
4. The Ctrl key cuts speech (`a11y::interrupt`); the Ctrl+C/X/V key-label
   announcements go through `announce_after_interrupt`.
5. The Alt+Space system menu items are non-focusable; the blind path is
   the letters R / N / X / C with the menu announced once on open.
6. Minimize/Maximize/Close title-bar buttons are presentation-only.

## 7. Legal

Personal-study project. The Open31 source (Rust) is MIT. No Microsoft
code is included; icons and sounds are extracted from the retail floppy
images as data, for the project owner's personal use — see NOTICE.
