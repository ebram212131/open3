//! Network settings applet for the Open31 Control Panel.
//!
//! Backed by NetworkManager's `nmcli` CLI (present on virtually every
//! modern Linux desktop). All operations are read-only friendly: if the
//! user is not in `plugdev`/`netdev` or `nmcli` is missing, the UI still
//! shows the current state and reports the error via the classic
//! DING sound + message dialog (matches the Win3.1 Control Panel flow).
//!
//! Features (mirrors the Win3.1 "Network" Control Panel applet, extended
//! for Linux):
//!   - Connect to WiFi (scan, pick SSID, enter password)
//!   - Disconnect from WiFi
//!   - Network status: connected SSID / IP / "Disconnected"
//!   - IPv4 mode: DHCP or Static (address / netmask / gateway)
//!   - DNS servers (apply system-wide via the active connection)
//!
//! The current status is also published for the system-tray indicator
//! (see `crate::systray`).

use gtk4::prelude::*;
use gtk4::*;
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};

static STATUS: OnceLock<Mutex<String>> = OnceLock::new();

fn status_cell() -> &'static Mutex<String> {
    STATUS.get_or_init(|| Mutex::new("Unknown".to_string()))
}

/// Snapshot the active connection status. Returns a human string plus a
/// bool (true = online). Updates the cached status used by the tray.
pub fn refresh_status() -> (String, bool) {
    let out = Command::new("nmcli")
        .args(["-t", "-f", "NAME,TYPE,DEVICE,STATE", "con", "show", "--active"])
        .output();
    let (text, online) = match out {
        Ok(o) if o.status.success() => {
            let s = String::from_utf8_lossy(&o.stdout);
            let mut name = String::new();
            let mut dev = String::new();
            for line in s.lines() {
                let f: Vec<&str> = line.split(':').collect();
                if f.len() >= 4 && (f[3] == "activated") {
                    name = f[0].to_string();
                    dev = f[2].to_string();
                    break;
                }
            }
            if name.is_empty() {
                ("Disconnected".to_string(), false)
            } else {
                let ip = ip_of(&dev).unwrap_or_else(|| "?".into());
                (format!("Connected: {} ({})", name, ip), true)
            }
        }
        _ => ("NetworkManager not available".to_string(), false),
    };
    *status_cell().lock().unwrap() = text.clone();
    (text, online)
}

/// Cached status string for the system tray to read without spawning
/// nmcli on every render.
pub fn cached_status() -> String {
    status_cell().lock().unwrap().clone()
}

fn ip_of(dev: &str) -> Option<String> {
    let o = Command::new("nmcli")
        .args(["-t", "-f", "IP4.ADDRESS", "dev", "show", dev])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&o.stdout);
    s.lines()
        .find(|l| l.contains('/'))
        .map(|l| l.split('=').nth(1).unwrap_or(l).to_string())
}

fn wifi_list() -> Vec<(String, bool)> {
    let o = match Command::new("nmcli")
        .args(["-t", "-f", "SSID,SECURITY,SIGNAL", "dev", "wifi", "list"])
        .output()
    {
        Ok(o) if o.status.success() => o,
        _ => return vec![],
    };
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut out: Vec<(String, bool)> = vec![];
    for line in String::from_utf8_lossy(&o.stdout).lines() {
        let mut it = line.split(':');
        let ssid = it.next().unwrap_or("").to_string();
        let sec = it.next().unwrap_or("");
        if ssid.is_empty() || !seen.insert(ssid.clone()) {
            continue;
        }
        out.push((ssid, !sec.is_empty()));
    }
    out
}

fn active_wifi() -> Option<String> {
    let o = Command::new("nmcli")
        .args(["-t", "-f", "ACTIVE,SSID", "dev", "wifi", "list"])
        .output()
        .ok()?;
    for line in String::from_utf8_lossy(&o.stdout).lines() {
        let mut it = line.split(':');
        if it.next() == Some("yes") {
            return it.next().map(|s| s.to_string());
        }
    }
    None
}

fn nmcli_ok() -> bool {
    Command::new("which")
        .arg("nmcli")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn open(fixed: &gtk4::Fixed, title: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, "control", fixed, 280, 60);
    win.resize(420, 320);

    let outer = gtk4::Box::new(Orientation::Vertical, 8);
    outer.add_css_class("panel31");
    outer.set_margin_start(8);
    outer.set_margin_end(8);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);

    let nm_ok = nmcli_ok();

    // ---- status row ----
    let grp = Label::new(Some("Network Status"));
    grp.add_css_class("panelgroup31");
    grp.set_xalign(0.0);
    outer.append(&grp);

    let status_label = Label::new(Some("Refreshing…"));
    status_label.set_xalign(0.0);
    status_label.set_wrap(true);
    outer.append(&status_label);

    // ---- WiFi section ----
    let wifi_grp = Label::new(Some("Wi-Fi"));
    wifi_grp.add_css_class("panelgroup31");
    wifi_grp.set_xalign(0.0);
    wifi_grp.set_margin_top(6);
    outer.append(&wifi_grp);

    let wifi_row = gtk4::Box::new(Orientation::Horizontal, 6);
    let ssid_combo = gtk4::DropDown::from_strings(&["(scan…)"]);
    ssid_combo.set_hexpand(true);
    crate::a11y::set_label(&ssid_combo, "Available Wi-Fi networks");
    let refresh_btn = Button::with_label("Scan");
    refresh_btn.add_css_class("btn31");
    let connect_btn = Button::with_label("Connect…");
    connect_btn.add_css_class("btn31");
    let disconnect_btn = Button::with_label("Disconnect");
    disconnect_btn.add_css_class("btn31");
    wifi_row.append(&refresh_btn);
    wifi_row.append(&ssid_combo);
    wifi_row.append(&connect_btn);
    wifi_row.append(&disconnect_btn);
    outer.append(&wifi_row);

    // ---- IPv4 mode section ----
    let ip_grp = Label::new(Some("IPv4 Configuration"));
    ip_grp.add_css_class("panelgroup31");
    ip_grp.set_xalign(0.0);
    ip_grp.set_margin_top(6);
    outer.append(&ip_grp);

    let ip_row = gtk4::Box::new(Orientation::Horizontal, 6);
    let dhcp = CheckButton::with_label("DHCP (automatic)");
    dhcp.set_active(true);
    let staticc = CheckButton::with_label("Static");
    staticc.set_group(Some(&dhcp));
    ip_row.append(&dhcp);
    ip_row.append(&staticc);
    outer.append(&ip_row);

    let grid = Grid::new();
    grid.set_row_spacing(4);
    grid.set_column_spacing(6);
    let addr_e = Entry::new();
    addr_e.set_placeholder_text(Some("e.g. 192.168.1.50/24"));
    let mask_e = Entry::new();
    mask_e.set_placeholder_text(Some("Netmask (auto from /)"));
    let gw_e = Entry::new();
    gw_e.set_placeholder_text(Some("e.g. 192.168.1.1"));
    let dns_e = Entry::new();
    dns_e.set_placeholder_text(Some("DNS servers, space-separated"));
    let mkrow = |r: i32, label: &str, e: &Entry| {
        let l = Label::new(Some(label));
        l.set_xalign(0.0);
        grid.attach(&l, 0, r, 1, 1);
        grid.attach(e, 1, r, 1, 1);
    };
    mkrow(0, "Address:", &addr_e);
    mkrow(1, "Netmask:", &mask_e);
    mkrow(2, "Gateway:", &gw_e);
    mkrow(3, "DNS:", &dns_e);
    outer.append(&grid);

    let apply_btn = Button::with_label("Apply to active connection");
    apply_btn.add_css_class("btn31");
    outer.append(&apply_btn);

    let note = Label::new(Some(if nm_ok {
        "Changes use NetworkManager (nmcli). You may need to be in the\n'netdev' group or authorize via polkit."
    } else {
        "nmcli not found — install 'network-manager' to enable this panel."
    }));
    note.add_css_class("panelnote31");
    outer.append(&note);

    win.set_content(&outer);

    // ---- initial status refresh in a worker thread ----
    {
        let sl = status_label.clone();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            let (t, _) = refresh_status();
            let _ = tx.send(t);
        });
        glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
            match rx.try_recv() {
                Ok(t) => {
                    sl.set_text(&t);
                    glib::ControlFlow::Break
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
            }
        });
    }

    // ---- Scan ----
    {
        let sl = status_label.clone();
        let combo = ssid_combo.clone();
        refresh_btn.connect_clicked(move |_| {
            sl.set_text("Scanning Wi-Fi…");
            let list = wifi_list();
            if list.is_empty() {
                sl.set_text("No Wi-Fi networks found (or nmcli missing).");
                return;
            }
            let strs: Vec<String> = list.iter().map(|(s, _)| s.clone()).collect();
            // DropDown in gtk4 0.10 has no set_list; rebuild by removing
            // and re-adding items via the string list model.
            let sm = gtk4::StringList::new(&strs.iter().map(|s| s.as_str()).collect::<Vec<_>>());
            combo.set_model(Some(&sm));
            sl.set_text(&format!("Found {} networks.", list.len()));
        });
    }

    // ---- Connect… ----
    {
        let sl = status_label.clone();
        let combo = ssid_combo.clone();
        connect_btn.connect_clicked(move |_| {
            let ssid = combo
                .selected_item()
                .and_then(|it| it.downcast::<gtk4::StringObject>().ok())
                .map(|s| s.string().to_string())
                .unwrap_or_default();
            if ssid.is_empty() || ssid == "(scan…)" {
                crate::audio::play(crate::audio::DING);
                crate::shell::message(
                    crate::main_window().as_ref(),
                    "Network",
                    "Pick a network from the list first, or click Scan.",
                );
                return;
            }
            // password dialog
            let dlg = gtk4::Dialog::builder()
                .title("Connect to Wi-Fi")
                .modal(true);
            let dlg = if let Some(w) = crate::main_window() {
                dlg.transient_for(&w)
            } else {
                dlg
            };
            let dlg = dlg.build();
            dlg.add_button("Cancel", ResponseType::Cancel);
            dlg.add_button("Connect", ResponseType::Ok);
            let area = dlg.content_area();
            let b = gtk4::Box::new(Orientation::Vertical, 6);
            b.set_margin_start(8);
            b.set_margin_end(8);
            b.set_margin_top(8);
            b.set_margin_bottom(8);
            let lab = Label::new(Some(&format!("Password for {}:", ssid)));
            lab.set_xalign(0.0);
            let pwd = Entry::new();
            pwd.set_visibility(false);
            pwd.set_placeholder_text(Some("WPA/WPA2 passphrase"));
            b.append(&lab);
            b.append(&pwd);
            area.append(&b);
            pwd.grab_focus();
            let ssid_c = ssid.clone();
            let sl_c = sl.clone();
            let dlg_c = dlg.clone();
            let pwd_for_activate = pwd.clone();
            pwd.connect_activate(move |_| {
                trigger_connect(&ssid_c, pwd_for_activate.text().as_str(), &sl_c);
                dlg_c.destroy();
            });
            let ssid_c = ssid.clone();
            let pwd_c = pwd.clone();
            let sl_c = sl.clone();
            dlg.connect_response(move |d, r| {
                if r == ResponseType::Ok {
                    trigger_connect(&ssid_c, pwd_c.text().as_str(), &sl_c);
                }
                d.destroy();
            });
            dlg.show();
        });
    }

    // ---- Disconnect ----
    {
        let sl = status_label.clone();
        disconnect_btn.connect_clicked(move |_| {
            if let Some(ssid) = active_wifi() {
                let _ = Command::new("nmcli").args(["dev", "wifi", "disconnect", &ssid]).output();
                crate::a11y::announce(&format!("Disconnected from Wi-Fi {}", ssid));
            } else {
                crate::audio::play(crate::audio::DING);
                crate::a11y::announce("Not connected to any Wi-Fi network");
            }
            let (t, _) = refresh_status();
            sl.set_text(&t);
        });
    }

    // ---- Apply static IP / DNS ----
    {
        let sl = status_label.clone();
        let addr_e2 = addr_e.clone();
        let gw_e2 = gw_e.clone();
        let dns_e2 = dns_e.clone();
        let dhcp2 = dhcp.clone();
        apply_btn.connect_clicked(move |_| {
            let active = match active_con_name() {
                Some(n) => n,
                None => {
                    crate::audio::play(crate::audio::DING);
                    crate::shell::message(
                        crate::main_window().as_ref(),
                        "Network",
                        "No active NetworkManager connection to configure.",
                    );
                    return;
                }
            };
            if dhcp2.is_active() {
                let _ = Command::new("nmcli")
                    .args(["con", "mod", &active, "ipv4.method", "auto"])
                    .output();
                let _ = Command::new("nmcli")
                    .args(["con", "mod", &active, "ipv4.dns", ""])
                    .output();
            } else {
                let addr = addr_e2.text().trim().to_string();
                let gw = gw_e2.text().trim().to_string();
                let dns = dns_e2.text().trim().to_string();
                if addr.is_empty() {
                    crate::audio::play(crate::audio::DING);
                    crate::shell::message(
                        crate::main_window().as_ref(),
                        "Network",
                        "Static mode requires an address.",
                    );
                    return;
                }
                let _ = Command::new("nmcli")
                    .args(["con", "mod", &active, "ipv4.method", "manual"])
                    .output();
                let _ = Command::new("nmcli")
                    .args(["con", "mod", &active, "ipv4.addresses", &addr])
                    .output();
                if !gw.is_empty() {
                    let _ = Command::new("nmcli")
                        .args(["con", "mod", &active, "ipv4.gateway", &gw])
                        .output();
                }
                if !dns.is_empty() {
                    let _ = Command::new("nmcli")
                        .args(["con", "mod", &active, "ipv4.dns", &dns])
                        .output();
                }
            }
            let _ = Command::new("nmcli").args(["con", "up", &active]).output();
            // refresh status label after a short delay (on main thread)
            let sl_c = sl.clone();
            let (tx, rx) = std::sync::mpsc::channel::<String>();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(800));
                let (t, _) = refresh_status();
                let _ = tx.send(t);
            });
            glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
                match rx.try_recv() {
                    Ok(t) => {
                        sl_c.set_text(&t);
                        glib::ControlFlow::Break
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
                }
            });
            crate::a11y::announce("Network configuration applied");
        });
    }

    win
}

fn active_con_name() -> Option<String> {
    let o = Command::new("nmcli")
        .args(["-t", "-f", "NAME,TYPE,DEVICE,STATE", "con", "show", "--active"])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&o.stdout);
    for line in s.lines() {
        let f: Vec<&str> = line.split(':').collect();
        if f.len() >= 4 && f[3] == "activated" {
            return Some(f[0].to_string());
        }
    }
    None
}

fn trigger_connect(ssid: &str, pwd: &str, status: &gtk4::Label) {
    // no "Connecting…" announce: the result below is what matters; the
    // status label text is read by Orca when focused (verbosity fix)
    status.set_text(&format!("Connecting to {}…", ssid));
    let ssid_c = ssid.to_string();
    let pwd_c = pwd.to_string();
    let (tx, rx) = std::sync::mpsc::channel::<(String, bool)>();
    std::thread::spawn(move || {
        let mut cmd = Command::new("nmcli");
        cmd.args(["dev", "wifi", "connect", &ssid_c]);
        if !pwd_c.is_empty() {
            cmd.args(["password", &pwd_c]);
        }
        let r = cmd.output();
        let (ok, err) = match r {
            Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stderr).to_string()),
            Err(e) => (false, e.to_string()),
        };
        let (t, _) = refresh_status();
        let final_t = if ok { t } else { format!("Failed to connect: {}", err.lines().next().unwrap_or(&err)) };
        let _ = tx.send((final_t, ok));
    });
    let status_c = status.clone();
    let ssid_for_announce = ssid.to_string();
    glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
        match rx.try_recv() {
            Ok((final_t, ok)) => {
                status_c.set_text(&final_t);
                if ok {
                    crate::a11y::announce(&format!("Connected to {}", ssid_for_announce));
                } else {
                    crate::audio::play(crate::audio::DING);
                    crate::a11y::announce(&format!("Could not connect to {}", ssid_for_announce));
                }
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
        }
    });
}
