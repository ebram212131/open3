//! Display settings applet for the Open31 Control Panel.
//!
//! Mirrors the Windows 3.1 "Desktop" Control Panel applet (recovered from
//! `re_out/USER.exports.txt` — `ChangeDisplaySettings`, plus the original
//! `DESK.CPL` Desktop dialog). On Linux we expose:
//!   - resolution list (from GDK monitors)
//!   - UI scaling (100% / 125% / 150% / 200%) — applied via the GTK
//!     `settings` `gtk-xft-dpi` property, like GNOME Tweaks
//!   - colour scheme (Light / Dark / High-contrast) — applied by toggling
//!     the `dark31` / `hc31` CSS class on the root window
//!
//! Persisted via `~/.config/open31/settings.ini` (Display section).

use gtk4::prelude::*;
use gtk4::*;
use gtk4::gio;
use std::rc::Rc;

pub fn open(fixed: &gtk4::Fixed, title: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, "control", fixed, 80, 90);
    win.resize(360, 280);

    let s = crate::settings::get();

    let outer = gtk4::Box::new(Orientation::Vertical, 8);
    outer.add_css_class("panel31");
    outer.set_margin_start(8);
    outer.set_margin_end(8);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);

    let g = Label::new(Some("Desktop Area"));
    g.add_css_class("panelgroup31");
    g.set_xalign(0.0);
    outer.append(&g);

    // --- resolution list from connected monitors ---
    let mut modes: Vec<String> = vec![];
    if let Some(dpy) = gtk4::gdk::Display::default() {
        let mons = dpy.monitors();
        for i in 0..mons.n_items() {
            if let Some(mon) = mons.item(i).and_then(|m| m.downcast::<gtk4::gdk::Monitor>().ok()) {
                let geom = mon.geometry();
                let mname = mon.manufacturer();
                let name = mname.as_deref().unwrap_or("");
                modes.push(format!("{} — {}×{}", name, geom.width(), geom.height()));
            }
        }
    }
    if modes.is_empty() {
        modes.push("(no monitor detected)".into());
    }
    let res_combo = gtk4::DropDown::from_strings(&modes.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    crate::a11y::set_label(&res_combo, "Detected monitor resolutions");
    let res_note = Label::new(Some(
        "Open31 runs in a window — resolution is set by your display\nmanager. Use scaling below for in-app sizing.",
    ));
    res_note.add_css_class("panelnote31");
    outer.append(&res_combo);
    outer.append(&res_note);

    let g2 = Label::new(Some("UI Scaling"));
    g2.add_css_class("panelgroup31");
    g2.set_xalign(0.0);
    g2.set_margin_top(6);
    outer.append(&g2);

    let scales = ["100%", "125%", "150%", "200%"];
    let scale_combo = gtk4::DropDown::from_strings(&scales);
    let cur = match s.scale {
        100 => 0, 125 => 1, 150 => 2, 200 => 3, _ => 0,
    };
    scale_combo.set_selected(cur as u32);
    crate::a11y::set_label(&scale_combo, "User interface scaling factor");
    outer.append(&scale_combo);

    let g3 = Label::new(Some("Colour Scheme"));
    g3.add_css_class("panelgroup31");
    g3.set_xalign(0.0);
    g3.set_margin_top(6);
    outer.append(&g3);

    let schemes = ["Classic (light)", "Dark", "High contrast"];
    let scheme_combo = gtk4::DropDown::from_strings(&schemes);
    scheme_combo.set_selected(match s.scheme {
        crate::settings::Scheme::Light => 0,
        crate::settings::Scheme::Dark => 1,
        crate::settings::Scheme::HighContrast => 2,
    });
    crate::a11y::set_label(&scheme_combo, "Colour scheme for Open31 windows");
    outer.append(&scheme_combo);

    let apply = Button::with_label("Apply");
    apply.add_css_class("btn31");
    outer.append(&apply);

    win.set_content(&outer);

    apply.connect_clicked(move |_| {
        let scale = match scale_combo.selected() {
            0 => 100, 1 => 125, 2 => 150, 3 => 200, _ => 100,
        };
        let scheme = match scheme_combo.selected() {
            0 => crate::settings::Scheme::Light,
            1 => crate::settings::Scheme::Dark,
            2 => crate::settings::Scheme::HighContrast,
            _ => crate::settings::Scheme::Light,
        };
        crate::settings::with_mut(|st| {
            st.scale = scale;
            st.scheme = scheme;
        });
        let scheme2 = scheme.clone();
        apply_scale(scale);
        apply_scheme(scheme);
        crate::audio::play(crate::audio::DING);
        crate::a11y::announce(&format!("Display settings applied: {}%, {:?}", scale, scheme2));
    });

    win
}

/// Apply GTK-wide DPI scaling. GTK4 reads `gtk-xft-dpi` (in pico-dpi; 96dpi
/// = 1024 × 96). A `0` value means "let the toolkit decide".
pub fn apply_scale(scale: i32) {
    if let Some(dpy) = gtk4::gdk::Display::default() {
        let settings = gtk4::Settings::for_display(&dpy);
        // 100% => unset (auto), else scale the baseline 96 dpi.
        let dpi = if scale == 100 { 0 } else { (96 * scale / 100) * 1024 };
        settings.set_gtk_xft_dpi(dpi);
    }
}

/// Toggle CSS classes on every open Win31 window root.
pub fn apply_scheme(scheme: crate::settings::Scheme) {
    if let Some(list) = crate::shell::window_list() {
        for w in list {
            for c in ["dark31", "hc31"] {
                w.root.remove_css_class(c);
            }
            match scheme {
                crate::settings::Scheme::Dark => w.root.add_css_class("dark31"),
                crate::settings::Scheme::HighContrast => w.root.add_css_class("hc31"),
                _ => {}
            }
        }
    }
    if let Some(mw) = crate::main_window() {
        for c in ["dark31", "hc31"] {
            mw.remove_css_class(c);
        }
        match scheme {
            crate::settings::Scheme::Dark => mw.add_css_class("dark31"),
            crate::settings::Scheme::HighContrast => mw.add_css_class("hc31"),
            _ => {}
        }
    }
}
