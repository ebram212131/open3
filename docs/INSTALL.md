# Installing Open31 — display-manager integration

## Quick start (any desktop)

```bash
marco --replace &     # the window manager Open31 expects
open31                # from the AppImage or target/release
```

If no window manager is running, open31 starts anyway and shows a warning
dialog telling you to start marco.

## GDM / LightDM / SDDM / LXDM (a real login session)

Run `install.sh` from the release bundle; it installs:

- `/opt/open31/Open31-x86_64.AppImage` (system) or
  `~/.local/share/open31/Open31-x86_64.AppImage` (user, no root)
- `$PREFIX/bin/open31-session` — the session script
- `xsessions/open31-session.desktop` — the "Open31" entry of your login
  manager
- `applications/open31.desktop` — a regular menu entry

**marco must be running before open31.** For display-manager setups add it
to the session start (the session script prints a hint when marco is
missing). Typical `~/.xinitrc` for startx users:

```bash
marco --replace &
exec open31-session
```

## startx

```bash
echo 'marco --replace &
exec open31-session' > ~/.xinitrc
startx
```

## Verifying the keyboard model

Inside Program Manager:

- `Ctrl+Tab` / `Page Down` → next group, `Ctrl+Shift+Tab` / `Page Up` →
  previous group
- `Tab` cycles inside the current group and never leaves it
- `Ctrl+Esc` → the Task List
- Alt+Tab / Alt+F4 are marco's, as on any desktop

## Uninstall / update

```bash
./install.sh update      # refresh with a newer AppImage next to it
./install.sh uninstall    # removes everything except ~/.config/open31
```
