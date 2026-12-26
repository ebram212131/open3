//! Control Panel — its own binary, like the retail CONTROL.EXE.
//!
//! The window shows the applet icons; opening an applet (Enter or
//! double-click) opens it in a SEPARATE top-level window of this process
//! — exactly how CONTROL.EXE hosted each .CPL applet's dialog window.
//! Applets: Sound, Display, Keyboard, Mouse, Network.
//!
//! A deep-link argument is supported so the Program Manager tray can
//! jump straight to one applet: `open31-control network`.

mod display;
mod keyboard;
mod mouse;
mod network;
mod sound;

use gtk4::gio;
use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::AppWindow;
use open31_common::icon_path;

const APPLETS: &[(&str, &str)] = &[
    ("Sound", "control"),
    ("Display", "control"),
    ("Keyboard", "control"),
    ("Mouse", "control"),
    ("Network", "control"),
];

fn main() {
    let app = Application::builder()
        .application_id("org.open31.Control")
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    app.connect_startup(|_| {
        open31_common::load_css();
        open31_common::apply_scheme_at_startup();
    });
    // deep link: `open31-control network` — GApplication hands the argument
    // over as a "file"; we take its basename as the applet id.
    app.connect_open(|app, files, _hint| {
        let id = files
            .first()
            .and_then(|f| f.basename())
            .map(|b| b.to_string_lossy().into_owned())
            .unwrap_or_default()
            .to_lowercase();
        open_applet(app, &id);
    });
    app.connect_activate(|app| {
        // argument-less launch → the applet grid window
        let aw = AppWindow::new(app, "Control Panel", 430, 260);

        let flow = FlowBox::new();
        flow.set_orientation(Orientation::Horizontal);
        flow.set_min_children_per_line(4);
        flow.set_max_children_per_line(6);
        flow.set_selection_mode(SelectionMode::Single);
        flow.set_vexpand(true);
        flow.set_margin_top(6);
        flow.set_margin_bottom(6);
        flow.set_margin_start(6);
        flow.set_margin_end(6);

        for (title, icon) in APPLETS {
            let child = make_applet(title, icon);
            flow.insert(&child, -1);
        }

        // Enter or double-click opens the applet (announced by Orca when
        // the new window gets focus — no extra labels).
        {
            let app_c = app.clone();
            flow.connect_child_activated(move |_fb, child| {
                if let Some(b) = child.child().and_then(|c| c.downcast::<Box>().ok()) {
                    if let Some(lbl) = b
                        .last_child()
                        .and_then(|w| w.downcast::<Label>().ok())
                    {
                        let t = lbl.text().to_string();
                        let id = t.to_lowercase();
                        open_applet(&app_c, &id);
                    }
                }
            });
        }

        aw.content.append(&flow);
        aw.show();
    });
    let _ = app.run();
}

fn open_applet(app: &Application, id: &str) {
    match id {
        "sound" => sound::open(app),
        "display" => display::open(app),
        "keyboard" => keyboard::open(app),
        "mouse" => mouse::open(app),
        "network" => network::open(app),
        _ => {}
    }
}

fn make_applet(title: &str, icon: &str) -> FlowBoxChild {
    let c = FlowBoxChild::new();
    c.add_css_class("item31");
    let b = Box::new(Orientation::Vertical, 2);
    let img = Image::from_file(icon_path(icon));
    img.set_pixel_size(32);
    let lbl = Label::new(Some(title));
    lbl.add_css_class("iconlabel31");
    lbl.set_justify(Justification::Center);
    b.append(&img);
    b.append(&lbl);
    img.set_accessible_role(AccessibleRole::Presentation);
    c.update_property(&[gtk4::accessible::Property::Label(title)]);
    c.set_child(Some(&b));
    c
}
