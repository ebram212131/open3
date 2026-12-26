//! Mouse applet — button swap, double-click speed (with test area),
//! pointer speed. Mirrors the Win 3.1 MOUSE.CPL.

use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::AppWindow;
use std::process::Command;
use std::rc::Rc;

pub fn open(app: &Application) {
    let aw = AppWindow::new(app, "Mouse", 380, 280);
    let s = open31_common::settings::get();

    let outer = Box::new(Orientation::Vertical, 8);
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
    outer.append(&left);
    outer.append(&right);

    let g2 = Label::new(Some("Double-Click Speed"));
    g2.add_css_class("panelgroup31");
    g2.set_xalign(0.0);
    g2.set_margin_top(6);
    outer.append(&g2);

    let dbl = Scale::builder()
        .orientation(Orientation::Horizontal)
        .adjustment(&Adjustment::new(
            s.dbl_click_ms as f64,
            100.0,
            900.0,
            20.0,
            100.0,
            0.0,
        ))
        .build();
    dbl.set_draw_value(true);
    outer.append(&dbl);

    // test box
    let test_box = Box::new(Orientation::Horizontal, 6);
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
        .adjustment(&Adjustment::new(
            s.pointer_speed as f64,
            1.0,
            10.0,
            0.5,
            1.0,
            0.0,
        ))
        .build();
    speed.set_draw_value(true);
    outer.append(&speed);

    let apply = Button::with_label("Apply");
    apply.add_css_class("btn31");
    outer.append(&apply);

    aw.content.append(&outer);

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
                    open31_common::announce("Double-click registered");
                } else {
                    lbl_c.set_text(&format!("Too slow: {dt} ms"));
                }
            } else {
                lbl.set_text("Click again…");
            }
        });
    }

    apply.connect_clicked(glib::clone!(#[weak] right, #[weak] dbl, #[weak] speed, move |_| {
        let swapped = right.is_active();
        let dbl_ms = dbl.value() as i32;
        let ps = speed.value() as f32;
        open31_common::settings::with_mut(|s| {
            s.mouse_swapped = swapped;
            s.dbl_click_ms = dbl_ms;
            s.pointer_speed = ps;
        });
        // X11 acceleration; Wayland compositor owns these (persisted only).
        let _ = Command::new("xset")
            .args(["m", &(ps as i32).to_string(), "10"])
            .status();
        open31_common::play_sound(open31_common::DING);
        open31_common::announce(&format!(
            "Mouse settings applied: {}-handed, double-click {} ms, speed {}",
            if swapped { "left" } else { "right" },
            dbl_ms,
            ps
        ));
    }));

    aw.show();
}
