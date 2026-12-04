# Open31 — Installation Guide (Display Managers + startx)

Open31 ships as a single **AppImage** (`Open31-v0.2.0-x86_64.AppImage`)
that runs the desktop. This guide covers all the common ways to start it
on Linux: from a display manager (GDM, LightDM, SDDM, LXDM) or with
`startx` from a TTY.

The AppImage bundles the GTK4 + VTE + ALSA runtime libraries, so it will
run on any modern x86_64 Linux with FUSE 2 installed. No `apt install`
required on the host (other than optionally `xdotool` for UI testing and
`network-manager` for the Network panel).

---

## 0. Quick start (no install)

```bash
chmod +x Open31-v0.2.0-x86_64.AppImage
./Open31-v0.2.0-x86_64.AppImage
```

This launches Open31 as a normal GTK application inside your current
session. It is the fastest way to try the desktop.

For a real "Open31 is my desktop" setup, pick one of the methods below
that matches how your machine boots.

---

## 1. startx (the classic way, no display manager)

Use this on a server, a minimal install, or anywhere you don't run a
graphical login manager.

1. Make sure you have a `~/.xinitrc` (or create one):

   ```bash
   cat > ~/.xinitrc <<'EOF'
   #!/bin/sh
   # Open31 session
   exec /path/to/Open31-v0.2.0-x86_64.AppImage
   EOF
   chmod +x ~/.xinitrc
   ```

2. From a TTY (Ctrl+Alt+F2), log in and run:

   ```bash
   startx
   ```

Open31 becomes your X session. When you choose **File → Exit Windows →
Shut Down**, the AppImage exits and `startx` returns you to the TTY.

---

## 2. A reusable session file (recommended for display managers)

Every display manager looks for `*.desktop` files in
`/usr/share/xsessions/`. Create one and every login manager below will
pick Open31 up automatically.

```bash
sudo tee /usr/share/xsessions/open31.desktop >/dev/null <<'EOF'
[Desktop Entry]
Type=XSession
Name=Open31
Comment=Windows 3.1-style desktop for Linux (Rust + GTK4)
Exec=/opt/open31/Open31-v0.2.0-x86_64.AppImage
TryExec=/opt/open31/Open31-v0.2.0-x86_64.AppImage
Icon=open31
EOF
```

Adjust the `Exec=` path to wherever you put the AppImage. The next
sections assume you put it in `/opt/open31/`:

```bash
sudo mkdir -p /opt/open31
sudo cp Open31-v0.2.0-x86_64.AppImage /opt/open31/
sudo chmod +x /opt/open31/Open31-v0.2.0-x86_64.AppImage
```

For the icon to show in the picker, also drop the bundled icon:

```bash
sudo cp open31.png /usr/share/icons/hicolor/256x256/apps/open31.png
sudo gtk-update-icon-cache /usr/share/icons/hicolor 2>/dev/null || true
```

---

## 3. GDM (GNOME Display Manager)

GDM is the default on Ubuntu, Fedora Workstation, and most GNOME spins.

- If you created `/usr/share/xsessions/open31.desktop` (section 2), GDM
  picks it up on next boot. No other config needed.
- On the login screen, click the gear icon (⚙) at the password prompt
  and choose **Open31** from the session list.

If you're on Wayland by default and Open31 misbehaves (it runs fine on
Wayland but Win+Space and `setxkbmap` are X11-only), force GDM to offer
an X session for Open31 by adding to
`/etc/gdm/custom.conf`:

```ini
[daemon]
WaylandEnable=false
```

(or just select "Open31 on Xorg" if it appears in the gear menu).

---

## 4. LightDM (Ubuntu MATE, XFCE, Linux Mint, elementary)

LightDM is the default on most GTK-based desktops that aren't GNOME.

- Create `/usr/share/xsessions/open31.desktop` as in section 2.
- Reboot; at the LightDM login screen click the session selector (top
  right of the password box, often a gear or a star icon) and pick
  **Open31**.

If you run the Slick Greeter (default on Mint) and the picker is hidden,
install `lightdm-gtk-greeter` and select it in
`/etc/lightdm/lightdm.conf`:

```ini
[Seat:*]
greeter-session=lightdm-gtk-greeter
user-session=open31
```

`user-session=open31` makes Open31 the default session (the user can
still override at login).

---

## 5. SDDM (KDE Plasma, LXQt)

SDDM uses both `xsessions` (for X11) and `wayland-sessions` (for
Wayland) directories. The X11 desktop file from section 2 is enough:

- Reboot; at the SDDM login screen click the session selector at the
  bottom-left of the screen and pick **Open31**.

If you want Open31 to be the system default:

```ini
# /etc/sddm.conf.d/99-open31.conf
[Autologin]
User=your-username
Session=open31.desktop
```

(Note: SDDM expects the session file's basename without the
`.desktop` suffix.)

---

## 6. LXDM (LXDE)

LXM is the default on some LXDE spins.

- Create `/usr/share/xsessions/open31.desktop` as in section 2.
- Edit `/etc/lxdm/lxdm.conf`:

  ```ini
  [base]
  session=/opt/open31/Open31-v0.2.0-x86_64.AppImage
  # or, to let the user pick at login:
  # session=/usr/bin/open31-session
  ```

- Reboot; at the LXDM login screen click the session selector (bottom
  left) and pick **Open31**.

---

## 7. Ly / emptty / greetd (TTY-based greeters)

If you use a TTY-based greeter like **Ly**, **emptty**, or **greetd**:

- **greetd**: in `/etc/greetd/config.toml`:

  ```toml
  [default_session]
  command = "agreety --cmd /opt/open31/Open31-v0.2.0-x86_64.AppImage"
  ```

- **Ly**: ensure `/usr/share/xsessions/open31.desktop` exists (section 2)
  and Ly will list it on the F1/F2 session switcher.

- **emptty**: set in `/etc/emptty/conf`:

  ```
  Session=open31
  ```

---

## 8. From systemd-user (no display manager at all)

If you boot straight to multi-user.target and want Open31 to start
automatically when your user logs in on tty1:

```bash
mkdir -p ~/.config/systemd/user
cat > ~/.config/systemd/user/open31.service <<'EOF'
[Unit]
Description=Open31 desktop
After=graphical.target

[Service]
Type=simple
ExecStart=/opt/open31/Open31-v0.2.0-x86_64.AppImage
Restart=on-failure

[Install]
WantedBy=default.target
EOF

systemctl --user daemon-reload
systemctl --user enable --now open31.service
```

---

## 9. Verifying it works

After installation, no matter which method you chose, you should be able
to:

1. **See the Open31 icon** in your display manager's session picker
   (or `startx` should boot straight into the teal Program Manager
   desktop).
2. **Hear CHIMES.WAV** play ~400 ms after the window appears (the
   SystemStart sound, mapped from the Win 3.1 `SND.CPL` resources).
3. **Press Win+Alt+S** to toggle Orca (announces "Screen reader mode
   enabled" via the live region).
4. **Press Win+Space** to cycle the keyboard layout (announces the new
   layout name; configure layouts in Control Panel → Keyboard).
5. **Right-click the desktop** → context menu with Log Off, Shut Down,
   Control Panel, Network Settings, Cycle Keyboard Layout, About.
6. **Open the Control Panel** → see applet icons for Display, Keyboard,
   Mouse, Network. Each opens its own sub-window.
7. **Open the File Manager** → right-click a file → "Open With…" picks
   a Linux app and (optionally) saves the association.
8. **Look at the bottom-right of the desktop** → system tray shows the
   network status (Online/Offline), the current keyboard layout, and
   the clock. Right-click → Wi-Fi submenu.

If any of those fails, check `~/.config/open31/settings.ini` for stale
values and remove the file to reset to defaults.

---

## 10. Uninstall

```bash
sudo rm /usr/share/xsessions/open31.desktop
sudo rm /opt/open31/Open31-v0.2.0-x86_64.AppImage
sudo rm /usr/share/icons/hicolor/256x256/apps/open31.png
rm -rf ~/.config/open31    # user settings + associations + shortcuts
```

Reboot; your previous display-manager sessions return.

---

## 11. Optional extras

- **Network panel needs `nmcli`**: install `network-manager` if your
  distro doesn't ship it (`apt install network-manager` on Debian/Ubuntu;
  `dnf install NetworkManager` on Fedora).
- **Sound needs an ALSA device**: install `alsa-utils` if you have no
  `/dev/snd/*`. The rodio library falls back silently when no device is
  present.
- **Orca screen reader**: install `orca` (`apt install orca`) for full
  spoken feedback. Without it, Open31 still exposes AT-SPI labels and
  uses its in-app live region.
- **xdotool for UI testing**: `apt install xdotool` (or
  `apt download xdotool` for root-less). See `agents.md` §12 for a
  smoke-test script.

— End of `docs/INSTALL.md` —
