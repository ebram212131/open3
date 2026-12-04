//! Mouse settings applet for the Open31 Control Panel.
//!
//! Mirrors the Windows 3.1 "Mouse" Control Panel applet (`MOUSE.CPL`):
//!   - double-click speed (test area)
//!   - pointer speed (acceleration curve applied via X11/XInput through
//!     `xset m` if available, otherwise XSETTINGS)
//!   - swap left/right buttons (for left-handed users)
//!
//! Persisted via `~/.config/open31/settings.ini` (Mouse section).

use gtk4::prelude::*;
use gtk4::*;
use std::process::Command;
use std::rc::Rc;

pub fn open(fixed: &gtk4::Fixed, title: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, "control", fixed, 220, 150);
    win.resize(360, 260);

    let s = crate::settings::get();

    let outer = gtk4::Box::new(Orientation::Vertical, 8);
    outer.add_css_class("panel31");
    outer.set_margin_start(8);
    outer.set_margin_end(8);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);

    let g1 = Label::new(Some("Button Configuration"));
    g1.add_css_class("panelgroup31");
    g1.set_xalign(0.0);
    outer.append(&g1);

    let left = CheckButton::with_label("Right-handed (left button = primary)");
    left.set_active(!s.mouse_swapped);
    let right = CheckButton::with_label("Left-handed (swap buttons)");
    right.set_group(Some(&left));
    crate::a11y::set_label(&right, "Swap left and right mouse buttons");
    outer.append(&left);
    outer.append(&right);

    let g2 = Label::new(Some("Double-Click Speed"));
    g2.add_css_class("panelgroup31");
    g2.set_xalign(0.0);
    g2.set_margin_top(6);
    outer.append(&g2);

    let dbl = Scale::builder()
        .orientation(Orientation::Horizontal)
        .adjustment(&gtk4::Adjustment::new(s.dbl_click_ms as f64, 100.0, 900.0, 20.0, 100.0, 0.0))
        .build();
    dbl.set_draw_value(true);
    crate::a11y::set_label(&dbl, "Double-click speed in milliseconds between clicks");
    outer.append(&dbl);

    // test box
    let test_box = gtk4::Box::new(Orientation::Horizontal, 6);
    let test_btn = Button::with_label("Double-click here to test");
    test_btn.add_css_class("btn31");
    let test_label = Label::new(Some("(double-click)"));
    test_box.append(&test_btn);
    test_box.append(&test_label);
    outer.append(&test_box);

    let g3 = Label::new(Some("Pointer Speed"));
    g3.add_css_class("panelgroup31");
    g3.set_xalign(0.0);
    g3.set_margin_top(6);
    outer.append(&g3);

    let speed = Scale::builder()
        .orientation(Orientation::Horizontal)
        .adjustment(&gtk4::Adjustment::new(s.pointer_speed as f64, 1.0, 10.0, 0.5, 1.0, 0.0))
        .build();
    speed.set_draw_value(true);
    crate::a11y::set_label(&speed, "Pointer speed multiplier 1 to 10");
    outer.append(&speed);

    let apply = Button::with_label("Apply");
    apply.add_css_class("btn31");
    outer.append(&apply);

    win.set_content(&outer);

    // double-click test
    {
        let lbl = test_label.clone();
        let ms = dbl.clone();
        let last: Rc<std::cell::Cell<Option<std::time::Instant>>> =
            Rc::new(std::cell::Cell::new(None));
        let last_c = last.clone();
        let lbl_c = lbl.clone();
        let ms_c = ms.clone();
        test_btn.connect_clicked(move |_| {
            let now = std::time::Instant::now();
            let prev = last_c.replace(Some(now));
            if let Some(p) = prev {
                let dt = now.duration_since(p).as_millis() as i32;
                if dt <= ms_c.value() as i32 {
                    lbl_c.set_text("OK — double-click registered");
                    crate::a11y::announce("Double-click registered");
                } else {
                    lbl_c.set_text(&format!("Too slow: {} ms", dt));
                }
            } else {
                lbl.set_text("Click again…");
            }
        });
    }

    apply.connect_clicked(move |_| {
        let swapped = right.is_active();
        let dbl_ms = dbl.value() as i32;
        let ps = speed.value() as f32;
        crate::settings::with_mut(|s| {
            s.mouse_swapped = swapped;
            s.dbl_click_ms = dbl_ms;
            s.pointer_speed = ps;
        });
        apply_mouse(swapped, dbl_ms, ps);
        crate::audio::play(crate::audio::DING);
        crate::a11y::announce(&format!(
            "Mouse settings applied: {}-handed, double-click {} ms, speed {}",
            if swapped { "left" } else { "right" },
            dbl_ms,
            ps
        ));
    });

    win
}

/// Apply mouse settings to the system. `xset` works on X11; on Wayland
/// these settings are owned by the compositor and we just persist them
/// for Open31's own use.
pub fn apply_mouse(swapped: bool, dbl_ms: i32, speed: f32) {
    // X11 acceleration: `xset m threshold numerator denominator`
    let _ = Command::new("xset")
        .args(["m", &(speed as i32).to_string(), "10"])
        .status();
    // Swap left/right via libinput via X11 mapping is compositor-specific;
    // we just record the setting for Open31's own click handler.
    let _ = (swapped, dbl_ms);
}
