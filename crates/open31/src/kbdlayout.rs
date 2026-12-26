//! Keyboard layout switching for the Program Manager.
//!
//! Layouts are persisted as `layouts=us,ir,…` in `settings.ini`; the list
//! is re-read on every use so the Control Panel Keyboard applet (a
//! different process) can change it at any time.
//!
//! **Win+Space** cycles to the next layout and announces the change
//! through the live region.

use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use std::process::Command;

/// The configured layouts, freshly read from settings.ini.
pub fn configured() -> Vec<String> {
    let s = open31_common::settings::get();
    let v: Vec<String> = s
        .layouts
        .split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect();
    if v.is_empty() {
        vec!["us".to_string()]
    } else {
        v
    }
}

/// The active layout id — the XKB setting is global on X11, so we take the
/// first configured layout as the source of truth for "current".
pub fn current() -> String {
    configured().first().cloned().unwrap_or_else(|| "us".into())
}

#[allow(dead_code)]
pub fn describe() -> String {
    let l = configured();
    l.iter()
        .map(|s| open31_common::pretty_layout(s))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Cycle to the next layout and announce the change (the list rotates:
/// the head becomes the new active layout, exactly how Win 3.1's layout
/// hotkey cycled through the installed layouts).
pub fn cycle_next() {
    let mut l = configured();
    if l.len() <= 1 {
        open31_common::announce("Only one keyboard layout is configured");
        return;
    }
    l.rotate_left(1);
    let new_id = l[0].clone();
    open31_common::settings::with_mut(|s| s.layouts = l.join(","));
    apply_active(&new_id);
    let pretty_name = open31_common::pretty_layout(&new_id);
    open31_common::announce(&format!("Keyboard layout switched to {pretty_name}"));
    println!("[open31-kbd] layout -> {} ({})", pretty_name, new_id);
}

fn apply_active(id: &str) {
    let _ = Command::new("setxkbmap").arg(id).status();
    std::env::set_var("XKB_DEFAULT_LAYOUT", id);
    println!("[open31-kbd] applied layout {id}");
}

/// Apply keyboard typematic rate (chars/sec) and delay (ms) via
/// `xset r rate delay rate` on X11.
#[allow(dead_code)]
pub fn apply_typematic(rate: i32, delay: i32) {
    let _ = Command::new("xset")
        .args(["r", "rate", &delay.to_string(), &rate.to_string()])
        .status();
}

/// Hook Win+Space key presses in the Program Manager window.
pub fn install_shortcut(win: &gtk4::ApplicationWindow) {
    let ec = gtk4::EventControllerKey::new();
    ec.set_propagation_phase(gtk4::PropagationPhase::Capture);
    ec.connect_key_pressed(move |_e, key, _code, mods| {
        let is_super = mods.contains(gdk::ModifierType::SUPER_MASK)
            || mods.contains(gdk::ModifierType::META_MASK)
            || mods.contains(gdk::ModifierType::HYPER_MASK);
        if is_super && key == gdk::Key::space {
            cycle_next();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    win.add_controller(ec);
}
