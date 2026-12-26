# Installing Open31 — display-manager integration

## Quick start (its own session)

```bash
open31                # from the AppImage or target/release — starts marco itself
```

Since v1.1.0 Open31 owns its session: when no window manager is running
yet it **starts marco itself** (and stops it again on log off). Started
inside an existing desktop (GNOME, KDE, XFCE, MATE, Wayland…) it refuses
to run with a *Session Error* dialog instead of fighting over the screen.

## GDM / LightDM / SDDM / LXDM (a real login session)

Run `install.sh` from the release bundle; it installs:

- `/opt/open31/Open31-x86_64.AppImage` (system) or
  `~/.local/share/open31/Open31-x86_64.AppImage` (user, no root)
- `$PREFIX/bin/open31-session` — the session script
- `xsessions/open31-session.desktop` — the "Open31" entry of your login
  manager
- `applications/open31.desktop` — a regular menu entry

**marco must be installed** (`apt install marco` / `dnf install marco` /
`pacman -S marco`) — open31 starts it itself. Typical `~/.xinitrc` for
startx users is now simply:

```bash
exec open31-session
```

## startx

```bash
echo 'exec open31-session' > ~/.xinitrc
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
