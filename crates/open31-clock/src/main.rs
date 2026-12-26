//! Clock — the Windows 3.1 Accessories clock, its own binary.
//! A digital clock window updating every second (Settings→Analog Clock in
//! a later version).

use gtk4::glib;
use gtk4::prelude::*;
use open31_common::chrome::AppWindow;

fn main() {
    let app = gtk4::Application::builder()
        .application_id("org.open31.Clock")
        .build();
    app.connect_startup(|_| {
        open31_common::load_css();
        open31_common::apply_scheme_at_startup();
    });
    app.connect_activate(|app| {
        let aw = AppWindow::new(app, "Clock", 180, 90);

        let label = gtk4::Label::new(None);
        label.add_css_class("clock31");
        aw.content.append(&label);

        let l = label.clone();
        tick(&l);
        glib::timeout_add_seconds_local(1, glib::clone!(#[weak] l, #[upgrade_or] glib::ControlFlow::Continue, move || {
            tick(&l);
            glib::ControlFlow::Continue
        }));

        aw.show();
    });
    app.run();
}

fn tick(l: &gtk4::Label) {
    if let Ok(now) = glib::DateTime::now_local() {
        if let Ok(time) = now.format("%H:%M:%S") {
            l.set_text(&time);
        }
    }
}
