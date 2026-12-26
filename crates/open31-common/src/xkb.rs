//! Enumerate every XKB layout known to the system.
//!
//! Used by the Keyboard Control Panel applet and by the tray layout
//! indicator. Sources, in order: `localectl list-x11-keymap-layouts`
//! (systemd), `/usr/share/X11/xkb/rules/base.lst` (`! layout` section),
//! then a built-in baseline so the list is never empty.

use std::process::Command;

pub fn all_xkb_layouts() -> Vec<(String, String)> {
    // 1) localectl
    if let Ok(o) = Command::new("localectl")
        .arg("list-x11-keymap-layouts")
        .output()
    {
        if o.status.success() {
            let s = String::from_utf8_lossy(&o.stdout);
            let mut v: Vec<(String, String)> = s
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| {
                    let id = l.split_whitespace().next().unwrap_or("").to_string();
                    let pretty = id.clone();
                    (id, pretty)
                })
                .filter(|(id, _)| !id.is_empty())
                .collect();
            v.sort();
            v.dedup();
            if !v.is_empty() {
                return v;
            }
        }
    }
    // 2) base.lst
    if let Ok(s) = std::fs::read_to_string("/usr/share/X11/xkb/rules/base.lst") {
        let mut in_layout = false;
        let mut v: Vec<(String, String)> = vec![];
        for line in s.lines() {
            let t = line.trim();
            if t.starts_with('!') {
                in_layout = t == "! layout";
                continue;
            }
            if in_layout {
                let mut it = t.split_whitespace();
                if let Some(id) = it.next() {
                    let desc = it.collect::<Vec<_>>().join(" ");
                    v.push((
                        id.to_string(),
                        if desc.is_empty() { id.to_string() } else { desc },
                    ));
                }
            }
        }
        v.sort();
        v.dedup();
        if !v.is_empty() {
            return v;
        }
    }
    // 3) baseline
    vec![
        ("us".into(), "English (US)".into()),
        ("ir".into(), "Persian".into()),
        ("de".into(), "German".into()),
        ("fr".into(), "French".into()),
        ("es".into(), "Spanish".into()),
        ("ru".into(), "Russian".into()),
        ("tr".into(), "Turkish".into()),
        ("ara".into(), "Arabic".into()),
        ("jp".into(), "Japanese".into()),
        ("cn".into(), "Chinese".into()),
        ("kr".into(), "Korean".into()),
        ("it".into(), "Italian".into()),
        ("pt".into(), "Portuguese".into()),
        ("br".into(), "Brazilian ABNT2".into()),
        ("se".into(), "Swedish".into()),
        ("ch".into(), "Swiss German".into()),
        ("ua".into(), "Ukrainian".into()),
        ("cz".into(), "Czech".into()),
        ("pl".into(), "Polish".into()),
        ("hu".into(), "Hungarian".into()),
        ("gr".into(), "Greek".into()),
        ("he".into(), "Hebrew".into()),
        ("in".into(), "Hindi".into()),
        ("th".into(), "Thai".into()),
        ("vn".into(), "Vietnamese".into()),
    ]
}

/// Pretty name of one layout id (system list first, short aliases after).
pub fn pretty_layout(id: &str) -> String {
    for (lid, desc) in all_xkb_layouts() {
        if lid == id {
            return desc;
        }
    }
    match id {
        "us" => "English (US)",
        "ir" | "fa" => "Persian",
        "de" => "German",
        "fr" => "French",
        "es" => "Spanish",
        "ru" => "Russian",
        "tr" => "Turkish",
        "ara" => "Arabic",
        "jp" => "Japanese",
        other => other,
    }
    .to_string()
}
