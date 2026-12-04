# Open31 0.1.0

A **Windows 3.1-style desktop for Linux**, written in **Rust + GTK4 (gtk4-rs)**,
based on **real reverse engineering** of the Windows 3.11 (Retail Full) binaries.
See `RE-SPEC.md` for the full RE documentation (in English) and `README.fa.md`
for the Persian readme.

**Personal study project.** No Microsoft code is included or distributed; only
observable facts and extracted UI assets (icons/sounds) from the retail disks
are shipped, as permitted by the project owner for personal use.

## Features

- Program Manager MDI desktop (teal) with group windows: Main, Accessories,
  Games, StartUp, Linux Apps — authentic File/Options/Window/Help menus
- File Manager: drive bar, directory tree, real file list
- MS-DOS Prompt = a real Linux terminal (VTE + bash)
- Notepad, Clock, Calculator, Terminal Emulator
- Control Panel with persisted Screen Reader + Sound toggles
- **Win+Alt+S**: toggle the Orca screen reader (persisted across sessions)
- Startup (CHIMES) / shutdown (CHORD) / error (DING) sounds via hound + cpal
- Shut Down / Log Off dialog
- Full AT-SPI accessibility labels and live announcements

## Build

Requires GTK4 dev, libvte-2.91-gtk4-dev, libasound2-dev, rustup:

```bash
cargo build --release
./target/release/open31
```

Root-less environment: `scripts/fetch_gtk4.py` + `scripts/env.sh`.

## Keyboard

| Shortcut | Action |
|---|---|
| Win+Alt+S | Toggle Orca / accessibility mode |
| Ctrl+R | Run dialog |
| Double-click titlebar | Maximize |
| ≡ (titlebar left) | System menu (Restore/Minimize/Maximize/Close) |

## Package contents

- `open31/` — full Rust source + assets
- `re_out/` — REA/rizin analysis outputs (info, segments, exports, strings, asm)
- `rea/ne/` — menus/dialogs/strings recovered from NE resources
- `bin/` — NE binaries expanded from the retail floppies (for study)
- `floppies/` — original 6 disk images (WinWorld, Retail Full 3.5)
- `scripts/` — extraction & analysis scripts (REA-driven)
- `RE-SPEC.md` — reverse engineering specification
- `NOTICE` — legal note
