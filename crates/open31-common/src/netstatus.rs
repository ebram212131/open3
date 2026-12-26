//! Network status via NetworkManager's `nmcli` (cached for the tray).

use std::process::Command;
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
            for line in s.lines() {
                let f: Vec<&str> = line.split(':').collect();
                if f.len() >= 4 && f[3] == "activated" {
                    name = f[0].to_string();
                    break;
                }
            }
            if name.is_empty() {
                ("Disconnected".to_string(), false)
            } else {
                (format!("Connected: {name}"), true)
            }
        }
        _ => ("NetworkManager not available".to_string(), false),
    };
    *status_cell().lock().unwrap() = text.clone();
    (text, online)
}

/// Cached status string.
pub fn cached_status() -> String {
    status_cell().lock().unwrap().clone()
}

/// Active Wi-Fi SSID, if any.
pub fn active_wifi() -> Option<String> {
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
