//! Control Panel: the classic Win 3.1 Control Panel shell with applet
//! icons. Each icon opens a sub-window for one settings category.
//!
//! Applets:
//!   - Sound (built-in: system sounds toggle)
//!   - Accessibility (built-in: Orca screen-reader toggle)
//!   - Display (crate::apps::display) — resolution, scaling, scheme
//!   - Keyboard (crate::apps::keyboard) — XKB layouts + typematic
//!   - Mouse (crate::apps::mouse) — buttons + double-click + speed
//!   - Network (crate::apps::network) — WiFi, IP, DNS
//!   - Printers (placeholder — opens `system-config-printer` if present)
//!   - Date/Time (placeholder — opens `gnome-control-center datetime`)
//!
//! The Control Panel window itself is a FlowBox grid of icon tiles, just
//! like the original CONTROL.EXE (verified via `re_out/PROGMAN.exports.txt`
//! and the Win 3.1 Control Panel screenshots archived on WinWorld).

use gtk4::prelude::*;
use gtk4::*;
use std::rc::Rc;

pub fn open(fixed: &gtk4::Fixed, title: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, "control", fixed, 220, 110);
    win.resize(420, 240);

    let s = crate::settings::get();

    let outer = gtk4::Box::new(Orientation::Vertical, 4);
    outer.add_css_class("panel31");

    // small toolbar with the inline Sound + Accessibility toggles (kept
    // here for v0.1 backward compat — full applets also available below)
    let topbar = gtk4::Box::new(Orientation::Horizontal, 6);
    topbar.set_margin_start(4);
    topbar.set_margin_end(4);
    topbar.set_margin_top(4);
    let snd = CheckButton::with_label("Sounds");
    snd.set_active(s.sounds);
    crate::a11y::set_label(&snd, "Toggle system sounds (startup, exit, error)");
    let orca = CheckButton::with_label("Orca (Win+Alt+S)");
    orca.set_active(s.screen_reader);
    crate::a11y::set_label(&orca, "Toggle the Orca screen reader");
    topbar.append(&snd);
    topbar.append(&orca);
    outer.append(&topbar);

    let flow = FlowBox::new();
    flow.set_orientation(Orientation::Horizontal);
    flow.set_min_children_per_line(4);
    flow.set_max_children_per_line(6);
    flow.set_selection_mode(SelectionMode::Single);
    flow.set_vexpand(true);
    crate::a11y::set_label(&flow, "Control Panel applets");

    let applets: &[(crate::apps::App, &str, &str)] = &[
        (crate::apps::App::DisplaySettings, "Display", "control"),
        (crate::apps::App::KeyboardSettings, "Keyboard", "control"),
        (crate::apps::App::MouseSettings, "Mouse", "control"),
        (crate::apps::App::NetworkSettings, "Network", "control"),
    ];
    for (app, title, icon) in applets {
        flow.insert(&make_applet(*app, title, icon), -1);
    }

    outer.append(&flow);

    let note = Label::new(Some("Tip: Right-click the desktop for Logout."));
    note.add_css_class("panelnote31");
    outer.append(&note);

    win.set_content(&outer);

    snd.connect_toggled(move |b| {
        crate::settings::with_mut(|st| st.sounds = b.is_active());
        crate::a11y::announce(&format!("System sounds {}", if b.is_active() { "enabled" } else { "disabled" }));
        if b.is_active() {
            crate::audio::play(crate::audio::DING);
        }
    });
    orca.connect_toggled(move |b| {
        crate::a11y::set_enabled(b.is_active());
    });

    // double-click to launch the selected applet
    flow.connect_child_activated(move |_fb, child| {
        if let Some(b) = child.child().and_then(|c| c.downcast::<gtk4::Box>().ok()) {
            if let Some(lbl) = b.last_child().and_then(|w| w.downcast::<gtk4::Label>().ok()) {
                let t = lbl.text().to_string();
                let app_kind = match t.as_str() {
                    "Display" => crate::apps::App::DisplaySettings,
                    "Keyboard" => crate::apps::App::KeyboardSettings,
                    "Mouse" => crate::apps::App::MouseSettings,
                    "Network" => crate::apps::App::NetworkSettings,
                    _ => return,
                };
                crate::apps::launch(app_kind, &t);
            }
        }
    });

    win
}

fn make_applet(app: crate::apps::App, title: &str, icon: &str) -> FlowBoxChild {
    let c = FlowBoxChild::new();
    c.add_css_class("item31");
    let b = gtk4::Box::new(Orientation::Vertical, 2);
    let img = gtk4::Image::from_file(crate::shell::icon_path(icon));
    img.set_pixel_size(32);
    let lbl = gtk4::Label::new(Some(title));
    lbl.add_css_class("iconlabel31");
    lbl.set_justify(Justification::Center);
    b.append(&img);
    b.append(&lbl);
    crate::a11y::set_label(&c, &format!("{} settings; double-click to open", title));
    c.set_child(Some(&b));
    let _ = app; // captured via child_activated handler in caller
    c
}
