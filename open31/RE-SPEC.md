# Open31 — Reverse Engineering Specification (RE-SPEC)

**Target:** Microsoft Windows 3.11 (Retail Full, 3.5" 1.44MB, 6 disks)
**Source:** WinWorld mirror `dl-alt1.winworldpc.com` — `Microsoft Windows 3.11 (Retail Full) (3.5).7z`
SHA-256 of the archive: `4fadab322aa3e41fa02cb0bc01d572762653f3bf62876efaeed7cac9e6775f2f`
**Toolchain:** REA (`rea-agents@7.0.0`, free version, CLI + rizin backend) — Ghidra 12.2 (JDK 25) — rizin 0.9.1 — libmspack (ctypes) — PIL
**Date:** 2026-12-04
**Purpose:** documentation of the facts recovered from the shipped binaries that
informed the Open31 clone (a personal study project). No Microsoft code is included
in Open31; all facts below were re-derived from observation.

## 1. Container format facts

- All Windows 3.11 system files on the floppies are `NE` ("New Executable",
  version 5) images, 16-bit x86, for MS Windows 3.10. Verified with `file`:
  - `PROGMAN.EXE` — NE version 5 (EXE) (GUI)
  - `KRNL386.EXE` — NE version 5 (DLL)
  - `WINFILE.EXE` — NE version 5 (EXE) (GUI)
- Setup files on the disks are KWAJ-compressed (`*_` names). Header layout
  (read through libmspack, confirmed against bytes):
  - `0x00` magic `KWAJ`, `0x04` magic `0xD127F088`
  - `0x08` comp method (0 stored / 1 XOR / 3 LZH used by this set)
  - `0x0A` data offset, `0x0C` flags bitmask
  - flags `0x19` (HASLENGTH|HASFILENAME|HASFILEEXT) is typical for this set
- 462 files were expanded from DISK1..DISK6 into `research/bin/` with libmspack
  (0 failures).

## 2. Resource inventory (via REA → rizin `iR`)

rizin's `bin_ne` plugin lists NE resources with names. REA's
`execute-rizin-command <path> iR` produced the inventory below
(see `re_out/*.txt` for full dumps):

| File | GROUP_ICON | ICON | MENU | DIALOG | STRING | ACCEL | VERSION |
|------|-----------|------|------|--------|--------|-------|---------|
| PROGMAN.EXE  | 46  | 92  | 1 | 7 | 9  | 1 | 1 |
| MORICONS.DLL | 106 | 210 | – | – | –  | – | – |
| WINFILE.EXE  | 8   | 8   | ✓ | ✓ | ✓  | ✓ | ✓ |
| NOTEPAD.EXE  | 1   | 2   | ✓ | ✓ | ✓  | ✓ | ✓ |
| CLOCK.EXE    | 1   | 2   | ✓ | ✓ | ✓  | ✓ | ✓ |
| CALC.EXE     | 1   | 2   | ✓ | ✓ | ✓  | ✓ | ✓ |

- NE resource table: at NE header offset `+0x24` (resource table offset),
  first word of the table is the alignment shift (4 → 16-byte sectors here).
- `RT_GROUP_ICON = type 14 (0x800e raw)`, `RT_ICON = type 3 (0x8003 raw)`.
- GRPICONDIR layout verified against PROGMAN.EXE bytes:
  `WORD reserved, WORD type, WORD count` then 10-byte entries
  `BYTE w, BYTE h, BYTE colors, BYTE reserved, WORD planes, WORD bits, WORD id`.
- PROGMAN.EXE groups reference icon ids like 304 (1bpp mono 32×32) and
  744 (4bpp 16-color 32×32).
- 112 icon PNGs were rendered (DIB: BITMAPINFOHEADER + palette + XOR rows
  bottom-up + 1bpp AND mask) — see `open31/assets/icons/`.

## 3. Program Manager (PROGMAN.EXE) behaviour facts used by the clone

Evidence: `re_out/PROGMAN.*.txt`, `rea/ne/PROGMAN.*.txt` (menus/dialogs/strings),
`PROGMAN.entry.asm`.

- Program Manager is the 16-bit shell: it hosts an MDI desktop (teal) where
  program-group windows float; minimized groups become desktop icons.
- Menus recovered from the NE MENU resource: **File / Options / Window / Help**
  (Open31 reproduces this exact set: Run…, Exit Windows…, Auto Arrange,
  Minimize on Use, Save Settings on Exit, Cascade, Tile, Arrange Icons, About).
- Program items live in `.GRP` group files; icons come from PROGMAN.EXE
  itself or MORICONS.DLL.
- The MS-DOS Prompt icon ("MS-DOS" black window) is embedded in PROGMAN.EXE's
  icon resources (extracted as `msdos.png`).

## 4. Kernel facts (KRNL386.EXE)

- rizin identifies `bits=16, os=Windows` and a 0x1c270-byte image.
- Exports list dumped via REA (`re_out/KRNL386.exports.txt`): the Win16 kernel
  API surface (GlobalAlloc/Free, LocalAlloc/Free, LoadModule, GetPrivateProfileInt,
  …) that the shell and apps import. USER.EXE and GDI.EXE dumps also included.
- Ghidra 12.2 (with JDK 25 fixed: `conf/security/java.security` symlink repair)
  can open the project but ships no NE loader; rizin remains the correct engine
  for 16-bit NE — recorded as a tool limitation, not a target fact.

## 5. Sound facts

- KWAJ-expanded `CHIMES.WAV`, `CHORD.WAV`, `DING.WAV` (RIFF/WAVE, PCM) shipped
  on the floppies; `RINGIN.WAV`, `RINGOUT.WAV` recovered earlier from the set.
- Windows 3.1 multimedia events map: Start Windows → CHIMES, Exit Windows →
  CHORD, error ding → DING. Open31 uses the same event → file mapping.
- `SND.CPL` resource strings (see `rea/ne/SND.*.txt`) document the sound
  Control Panel applet of the original.

## 6. What Open31 re-derives (not copied)

| Original fact | Open31 implementation |
|---|---|
| MDI shell with group windows | GTK4 GtkFixed-based MDI (`src/shell.rs`) |
| Title bar: sysmenu, min, max | Custom bevelled titlebar, same controls |
| Menus File/Options/Window/Help | Same labels/behaviour via gio::Menu |
| Program groups + items | FlowBox grids with extracted 32×32 icons |
| MS-DOS Prompt | vte4 terminal running the Linux shell |
| Sound events | hound + cpal playback of extracted WAVs |
| Win+Alt+S (this port) | Orca screen-reader toggle, persisted |
| Shut Down / Log Off | Exit Windows dialog with both options |

## 7. Reproducing the analysis

```bash
# resources + strings + disassembly through REA (free CLI)
bunx rea-agents@latest execute-rizin-command research/bin/PROGMAN.EXE iR --json
bunx rea-agents@latest execute-rizin-command research/bin/KRNL386.EXE iE --json
bunx rea-agents@latest execute-rizin-command research/bin/PROGMAN.EXE "pd 60 @ entry0" --json
# bulk dumps (whole script)
scripts/rea_analysis.sh
# icon extraction (REA-driven, one p8 $s dump per file)
python3 scripts/extract_icons_rea.py
```
