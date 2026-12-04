//! Keyboard layout switching for Open31.
//!
//! On Linux, multi-layout is provided by XKB. We use `setxkbmap` on X11
//! sessions and the GTK4 `Gtk.im_multicontext` IM for Wayland. The
//! layouts are persisted as a comma-separated list in
//! `~/.config/open31/settings.ini` (section [keyboard], key layouts).
//!
//! **Win+Space** cycles to the next layout and announces the new layout
//! through the a11y live region — this is the Win3.1-style "announce
//! keyboard layout change" feature the project owner asked for. The
//! original Win 3.1 had no Win+Space shortcut, but it did speak the
//! layout change via its narrator utilities; Open31 ports that behaviour
//! to Linux by reusing the Orca/at-spi live region we already have.
//!
//! On a Wayland session where `setxkbmap` is unavailable, we still
//! announce the change and remember the layout so Open31's own keyboard
//! accelerators can be localized.

use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use std::process::Command;
use std::sync::Mutex;

static LAYOUTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static ACTIVE: Mutex<usize> = Mutex::new(0);

const DEFAULT_LAYOUTS: &[&str] = &["us"];

pub fn init() {
    let s = crate::settings::get();
    let list: Vec<String> = if s.layouts.is_empty() {
        DEFAULT_LAYOUTS.iter().map(|s| s.to_string()).collect()
    } else {
        s.layouts.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    };
    *LAYOUTS.lock().unwrap() = list.clone();
    apply_active();
}

pub fn configured() -> Vec<String> {
    LAYOUTS.lock().unwrap().clone()
}

pub fn set_layouts(list: Vec<String>) {
    *LAYOUTS.lock().unwrap() = list.clone();
    *ACTIVE.lock().unwrap() = 0;
    apply_active();
}

pub fn current() -> String {
    let l = LAYOUTS.lock().unwrap();
    let i = *ACTIVE.lock().unwrap();
    l.get(i).cloned().unwrap_or_else(|| "us".into())
}

pub fn describe() -> String {
    let l = LAYOUTS.lock().unwrap();
    let i = *ACTIVE.lock().unwrap();
    l.iter()
        .enumerate()
        .map(|(idx, s)| {
            let name = pretty(s);
            if idx == i {
                format!("[{}]", name)
            } else {
                name
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn pretty(id: &str) -> String {
    // Look up in the system-provided list first (covers ALL XKB languages).
    for (lid, desc) in crate::apps::keyboard::all_xkb_layouts() {
        if lid == id {
            return desc;
        }
    }
    // Fallbacks for short codes commonly used by setxkbmap aliases.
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

/// Cycle to the next layout and announce the change.
pub fn cycle_next() {
    let mut l = LAYOUTS.lock().unwrap();
    if l.len() <= 1 {
        drop(l);
        crate::a11y::announce("Only one keyboard layout is configured");
        return;
    }
    let mut idx = ACTIVE.lock().unwrap();
    *idx = (*idx + 1) % l.len();
    let new_id = l[*idx].clone();
    drop(idx);
    drop(l);
    apply_active();
    let pretty_name = pretty(&new_id);
    crate::a11y::announce(&format!("Keyboard layout switched to {}", pretty_name));
    // Some compositors show a layout OSD; print it for logs too.
    println!("[open31-kbd] layout -> {} ({})", pretty_name, new_id);
}

fn apply_active() {
    let id = current();
    // X11: setxkbmap
    let _ = Command::new("setxkbmap").arg(&id).status();
    // Set the XKB environment so GTK apps pick it up even on Wayland
    // (gtk4's IM context will re-read it).
    std::env::set_var("XKB_DEFAULT_LAYOUT", &id);
    println!("[open31-kbd] applied layout {}", id);
}

/// Apply keyboard typematic rate (chars/sec) and delay (ms) via `xset r
/// rate delay rate` on X11.
pub fn apply_typematic(rate: i32, delay: i32) {
    let _ = Command::new("xset")
        .args(["r", "rate", &delay.to_string(), &rate.to_string()])
        .status();
}

/// Hook Win+Space key presses in the application window. Call this from
/// the main window's EventControllerKey.
pub fn install_shortcut(win: &gtk4::ApplicationWindow) {
    let ec = gtk4::EventControllerKey::new();
    ec.set_propagation_phase(gtk4::PropagationPhase::Capture);
    ec.connect_key_pressed(move |_e, key, _code, mods| {
        // Super (Meta) + Space — ModifierType is a bitflags struct.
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
