# REA report — Window-Eyes 3.1 (we31.iso) and Open31 accessibility

Task: the project owner supplied the retail **Window-Eyes 3.1** screen reader
CD (`https://datajake.braillescreen.net/ScreenReaders/WindowEyes/we31.iso`)
and asked that it be reverse engineered with REA and used to make Open31's
accessibility behave like a real Windows 3.1 screen reader.

Everything below is evidence read out of the shipped binary/images, not
documentation folklore.

## 1. Provenance and extraction

| Step | Evidence |
| --- | --- |
| ISO image | `we31.iso`, 12,795,904 bytes, ISO 9660 volume id `RIMAGE CDR` |
| Extraction | pycdlib (the image has **no Rock Ridge / Joliet** extensions) |
| Release identity | `README.TXT`: "June 2, 1999 — Window-Eyes version 3.1 — GW Micro, Inc." |
| About dialog resource (DIALOG #143) | "Copyright (c) 1995-99 by GW Micro, Inc." — "Written by: Douglas Geoffray, Michael Lawler, Ronald Parker, William Smith" |
| Version resource | `VS_VERSION_INFO`: VEWIN 1.0.001 |

Key binaries on the disc:

| File | Format | Role |
| --- | --- | --- |
| `WINDOWS/TEMPWE/WINEYES.EXE` | **NE (16-bit)** | the Windows 3.1 screen reader core |
| `WINDOWS/TEMPWE/GWMVET.DLL` | **NE (16-bit)** | "VET" hook engine — exports `VETGETWINDOW`, `VETTESTFOCUS`, `VETMENULEVELDEEP`, `VETTOOLTIPENABLE`, `VETFAKEACTIVE`, `VETGETSPECIALWINDOW`, `VETALLOWTOOLKITSPEECH`, `VETREGISTRYQUERY`, `VETSET/GETSPECIALWINDOW`, `VETGETWINDOWPOSITION`, `VETGETCLIENTPOINTS`, `VETREMOVEOSHOOKS` (resident name table evidence) |
| `WINDOWS/TEMPWE/GWM32.EXE`, `SPEECH32.EXE`, `GWM32DLL.DLL` | PE | 32-bit speech/session side for Windows 9x |
| `WINDOWS/TEMPWE/*.WE`, `*.000` | "WinEyes Set File" containers | per-application verbosity/hotkey sets (`SETS.INI` lists 45 groups incl. **Windows 3.1x Program Manager**, **Windows 3.1x Control Panel**, **File Manager**, **Card File**, **Calculator**, **NotePad**, **Write**) |

## 2. NE resource reverse engineering of WINEYES.EXE

`WINEYES.EXE` is a Watcom-built 16-bit NE image (NE header at file offset
`0x80`). The resource table was decoded by hand against the hex dump
(scripts/rea_ne_extract.py reproduces it):

* resource table offset `NE+0x24` (`0x2e8`), alignment shift `4` (16-byte units)
* `TYPEINFO` = WORD type, WORD count, DWORD reserved (8 bytes)
* `NAMEINFO` = WORD offset, WORD length, WORD flags, WORD id, DWORD reserved
  (**12 bytes** in this image); offset *and* length are in alignment units
* `0x8000` on ids marks numeric ids in this image (inverse of the usual
  "named" convention); resource types are the standard NE numbers:
  6 = STRINGTABLE, 5 = DIALOG, 4 = MENU, 9 = ACCELERATOR

Recovered inventory: **93 string tables** (~1,400 strings — the actual spoken
vocabulary), 41 dialogs, 1 menu (3,232 bytes — the whole verbosity menu tree),
1 accelerator table, 12 cursors, 1 icon.

## 3. Accessibility model recovered from the binary (evidence)

### 3.1 Window activation announcements

STRINGTABLE #1: ids [7] `Activated`, [8] `Deactivated`, [10] `Foe cussed`
(spoken form of "Focused"), [11] `Un foe cussed`. Verbosity dialogs offer
`Window &Activated = %s` / `Window &Deactivated = %s` / `Window &Focused =
%s` / `Window &Unfocused = %s` (ids [264]-[267]) — i.e. the real screen
reader **speaks "<title> Activated" on every task switch**.

**Applied to Open31:** Alt+Tab / Alt+Shift+Tab (and Ctrl+Tab group cycling)
now announce `<title> activated` on keyboard cycling only — mouse clicks stay
silent (verbosity fix of v0.4.2 preserved).

### 3.2 Key Label Dictionary (announced clipboard keys)

`KEYLAB.KEY` (shipped set file, plain text):

```
[controlc]=copied to clipboard
[controlv]=pasted from clipboard
[controlx]=cut to clipboard
```

corroborated by STRINGTABLE #73 id [1162] `copy to clipboard`.

**Applied to Open31:** Ctrl+C / Ctrl+X / Ctrl+V announce exactly these labels
(`a11y::announce_after_interrupt` re-arms the live region because the same
presses pass through the Ctrl speech-interrupt).

### 3.3 Exit confirmation dialog

Dialog evidence: "Window-Eyes Exit — This will shut down Window-Eyes."
(ids [724]/[725]). Windows 3.1 itself asks "This will end your Windows
session" when Program Manager closes.

**Applied to Open31:** Alt+F4 — WM grabs F4 (XK_F4 `0xFFBE`) and routes it:
active window = Open31 main shell → close the focused MDI child, or open the
classic **Exit Windows** dialog ("This will end your Windows session.") when
Program Manager itself is active; dialogs/external programs get a graceful
`WM_DELETE_WINDOW`.

### 3.4 Program-item naming (verbosity: no noise)

Window-Eyes verbosity model separates **Field Name** / **Field Data** and
reads menu/list options by name; the owner asked for the same behaviour:
Orca says ONLY the program name.

**Applied to Open31:** group item accessible labels are now exactly the
program name (`Program item X: press Enter or double-click to start` tail
removed); container label reduced to `Group <name>`; the control-menu button
is presentation-role (invisible to AT-SPI) with the menu reachable through
Alt+Space.

### 3.5 Control classes and states (spoken vocabulary)

STRINGTABLE #4/#5: `button`, `checkbox`, `combo box`, `edit box`, `group box`,
`list box`, `menu`, `radio button`, `scroll bar`, `static box`, `tab control`,
`m d i frame`, `multi document window`; states `checked`/`unchecked`
([80]/[81]), `disabled` [78], `selected`/`unselected`, `minimized`/`maximized`
([61192]/[61193]), `check box checked` [237]/`check box unchecked` [608],
`radio button checked` [1181]/`radio button unchecked` [1182].

GTK/Orca already speaks widget type+state through AT-SPI; Open31 keeps this
native path and does not duplicate it — matching the Window-Eyes MSAA mode
("M S A A mode on", id [1104]) which delegates to the accessibility bridge.

### 3.6 Taskbar/status indicators

STRINGTABLE #3697: `EXT`, `CAP`, `NUM`, `SCRL`, `OVR`, `REC` — Window-Eyes
announces keyboard toggles. Open31's tray exposes layout/clock/network state
via real AT-SPI buttons (v0.4.2), so no duplicate is added.

### 3.7 Context-sensitive control help

`USER.WE` `[Context Sensitive Help]` ships per-class explanations, e.g.
"This is a Listview. Use the arrow keys to navigate, or hit the first letter
of the item you wish to move to." — Open31 implements the same concept through
Orca's native descriptions and the startup orientation message ("Tab
navigates, Enter opens, Ctrl stops speech, Ctrl+Esc lists windows").

### 3.8 Verbosity menu tree (MENU #2, 3,232 bytes)

The full configuration menu (Screen / Keyboard / Mouse / General each with
Voice, Rate, Pitch, Tone, Volume, punctuation modes Textual / Math /
Miscellaneous / Space / Control / Enhanced, plus Status, Position,
Characters, Repeat Filter, Blank Lines, Attribute Changes …) documents the
depth a Win 3.1 screen reader offers. Open31 keeps the AT-SPI/Orca path for
speech parameters (Orca's own preferences) and concentrates on faithful
*events* and *names*, which is what the owner prioritised.

## 4. Hotkeys implemented under this evidence

| Key | Behaviour | Evidence |
| --- | --- | --- |
| Alt+Space | classic system menu of the active window (Restore/Minimize/Maximize/Close) | Win 3.1 control menu; owner request |
| Alt+F4 | close active window; Exit Windows dialog on Program Manager | §3.3 |
| Alt+Tab / Alt+Shift+Tab | cycle MDI children + announce "<title> activated" | §3.1 |
| Ctrl+Tab / Ctrl+Shift+Tab | cycle Program Manager group windows | Win 3.1 MDI behaviour; owner request |
| Ctrl+Esc | Task List (Switch To / End Task / Cascade / Tile) | Win 3.1; Window-Eyes "Activate Task List" [61204] |
| Ctrl | stop speech | owner request (v0.4.2) |
| Ctrl+C/X/V | "copied/cut/pasted to/from clipboard" labels | §3.2 |
| Win+Alt+S | toggle Orca | project setting |

## 5. Artifacts

* `scripts/rea_ne_extract.py` — NE resource decoder (this report's data)
* `decompile_we31/WINEYES.resources.txt` — full resource dump (menus, dialogs,
  all 93 string tables with ids)
* `decompile_we31/` — the shipped set/config evidence: `KEYLAB.KEY`,
  `USER.WE`, `WINEYES.WE`, `EXPLORER.WE`, `SETS.INI`, `WINEYES.INI`,
  `SYNTH.INI`, `README.TXT`

— End of Window-Eyes REA report —
