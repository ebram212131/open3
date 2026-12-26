//! Network applet — NetworkManager (nmcli) backed: status, Wi-Fi scan +
//! connect with password, DHCP/Static IPv4 + DNS on the active
//! connection.

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::AppWindow;
use std::process::Command;

fn nmcli_ok() -> bool {
    open31_common::command_exists("nmcli")
}

fn wifi_list() -> Vec<(String, bool)> {
    let o = match Command::new("nmcli")
        .args(["-t", "-f", "SSID,SECURITY,SIGNAL", "dev", "wifi", "list"])
        .output()
    {
        Ok(o) if o.status.success() => o,
        _ => return vec![],
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut out = vec![];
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

fn active_connection() -> Option<String> {
    let o = Command::new("nmcli")
        .args(["-t", "-f", "NAME,TYPE,DEVICE,STATE", "con", "show", "--active"])
        .output()
        .ok()?;
    for line in String::from_utf8_lossy(&o.stdout).lines() {
        let f: Vec<&str> = line.split(':').collect();
        if f.len() >= 4 && f[3] == "activated" {
            return Some(f[0].to_string());
        }
    }
    None
}

pub fn open(app: &Application) {
    let aw = AppWindow::new(app, "Network", 440, 340);

    let outer = Box::new(Orientation::Vertical, 8);
    outer.add_css_class("panel31");
    outer.set_margin_start(8);
    outer.set_margin_end(8);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);

    let nm_ok = nmcli_ok();

    // ---- status ----
    let grp = Label::new(Some("Network Status"));
    grp.add_css_class("panelgroup31");
    grp.set_xalign(0.0);
    outer.append(&grp);

    let status_label = Label::new(Some("Refreshing…"));
    status_label.set_xalign(0.0);
    status_label.set_wrap(true);
    outer.append(&status_label);

    // ---- Wi-Fi ----
    let wifi_grp = Label::new(Some("Wi-Fi"));
    wifi_grp.add_css_class("panelgroup31");
    wifi_grp.set_xalign(0.0);
    wifi_grp.set_margin_top(6);
    outer.append(&wifi_grp);

    let wifi_row = Box::new(Orientation::Horizontal, 6);
    let ssid_combo = DropDown::from_strings(&["(scan…)"]);
    ssid_combo.set_hexpand(true);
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

    // ---- IPv4 ----
    let ip_grp = Label::new(Some("IPv4 Configuration"));
    ip_grp.add_css_class("panelgroup31");
    ip_grp.set_xalign(0.0);
    ip_grp.set_margin_top(6);
    outer.append(&ip_grp);

    let ip_row = Box::new(Orientation::Horizontal, 6);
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

    aw.content.append(&outer);

    // ---- initial status refresh in a worker thread ----
    {
        let sl = status_label.clone();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            let (t, _) = open31_common::refresh_status();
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
            let sm = StringList::new(&strs.iter().map(|s| s.as_str()).collect::<Vec<_>>());
            combo.set_model(Some(&sm));
            sl.set_text(&format!("Found {} networks.", list.len()));
        });
    }

    // ---- Connect… ----
    {
        let sl = status_label.clone();
        let combo = ssid_combo.clone();
        let win = aw.window.clone();
        connect_btn.connect_clicked(glib::clone!(#[weak] sl, #[weak] combo, #[weak] win, move |_| {
            let ssid = combo
                .selected_item()
                .and_then(|it| it.downcast::<StringObject>().ok())
                .map(|s| s.string().to_string())
                .unwrap_or_default();
            if ssid.is_empty() || ssid == "(scan…)" {
                open31_common::play_sound(open31_common::DING);
                open31_common::chrome::message(
                    Some(&win),
                    "Network",
                    "Pick a network from the list first, or click Scan.",
                );
                return;
            }
            let dlg = Dialog::builder()
                .title("Connect to Wi-Fi")
                .modal(true)
                .transient_for(&win)
                .build();
            dlg.add_button("Cancel", ResponseType::Cancel);
            dlg.add_button("Connect", ResponseType::Ok);
            let area = dlg.content_area();
            let b = Box::new(Orientation::Vertical, 6);
            b.set_margin_start(8);
            b.set_margin_end(8);
            b.set_margin_top(8);
            b.set_margin_bottom(8);
            let l = Label::new(Some(&format!("Password for {ssid}:")));
            l.set_xalign(0.0);
            let pw = Entry::new();
            pw.set_visibility(false);
            b.append(&l);
            b.append(&pw);
            area.append(&b);
            pw.grab_focus();
            dlg.connect_response(glib::clone!(#[weak] sl, move |d, r| {
                if r == ResponseType::Ok {
                    let pwd = pw.text().to_string();
                    sl.set_text(&format!("Connecting to {ssid}…"));
                    let ssid2 = ssid.clone();
                    std::thread::spawn(move || {
                        let mut args = vec![
                            "dev", "wifi", "connect", &ssid2,
                        ];
                        if !pwd.is_empty() {
                            args.push("password");
                            args.push(&pwd);
                        }
                        let o = Command::new("nmcli").args(&args).output();
                        let msg = match o {
                            Ok(out) if out.status.success() => format!("Connected to {ssid2}"),
                            Ok(out) => format!(
                                "Failed: {}",
                                String::from_utf8_lossy(&out.stderr).trim()
                            ),
                            Err(e) => format!("Failed to run nmcli: {e}"),
                        };
                        println!("[open31-net] {msg}");
                    });
                }
                d.destroy();
            }));
            dlg.show();
        }));
    }

    // ---- Disconnect ----
    {
        let sl = status_label.clone();
        disconnect_btn.connect_clicked(move |_| {
            sl.set_text("Disconnecting…");
            std::thread::spawn(|| {
                if let Some(ssid) = open31_common::active_wifi() {
                    let _ = Command::new("nmcli")
                        .args(["dev", "wifi", "disconnect", &ssid])
                        .status();
                }
            });
        });
    }

    // ---- Apply IPv4 ----
    {
        let win = aw.window.clone();
        let sl = status_label.clone();
        apply_btn.connect_clicked(
            glib::clone!(#[weak] sl, #[weak] win, #[weak] dhcp, #[weak] addr_e, #[weak] gw_e, #[weak] dns_e, move |_| {
                let Some(conn) = active_connection() else {
                    open31_common::play_sound(open31_common::DING);
                    open31_common::chrome::message(
                        Some(&win),
                        "Network",
                        "No active NetworkManager connection found.",
                    );
                    return;
                };
                let mode = if dhcp.is_active() { "auto" } else { "manual" };
                let addr = addr_e.text().to_string();
                let gw = gw_e.text().to_string();
                let dns = dns_e.text().to_string();
                let conn_t = conn.clone();
                std::thread::spawn(move || {
                    let conn = conn_t;
                    let mut out = Vec::new();
                    let r = Command::new("nmcli")
                        .args(["con", "mod", &conn, "ipv4.method", mode])
                        .output();
                    out.push(format!("ipv4.method {mode}: {}", r.map(|o| o.status.success()).unwrap_or(false)));
                    if mode == "manual" && !addr.is_empty() {
                        let _ = Command::new("nmcli")
                            .args(["con", "mod", &conn, "ipv4.addresses", &addr])
                            .output();
                    }
                    if mode == "manual" && !gw.is_empty() {
                        let _ = Command::new("nmcli")
                            .args(["con", "mod", &conn, "ipv4.gateway", &gw])
                            .output();
                    }
                    if !dns.is_empty() {
                        let _ = Command::new("nmcli")
                            .args(["con", "mod", &conn, "ipv4.dns", &dns])
                            .output();
                    }
                    let _ = Command::new("nmcli")
                        .args(["con", "up", &conn])
                        .output();
                    println!("[open31-net] {out:?}");
                });
                sl.set_text(&format!("Applying IPv4 settings to {conn}…"));
                open31_common::announce("Network settings applied");
            }),
        );
    }

    aw.show();
}
