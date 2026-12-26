//! Sound applet — the system sounds toggle + the Orca screen-reader
//! toggle (the classic MAIN.CPL Sound page, extended for Linux).

use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::AppWindow;

pub fn open(app: &Application) {
    let aw = AppWindow::new(app, "Sound", 360, 240);
    let s = open31_common::settings::get();

    let outer = Box::new(Orientation::Vertical, 8);
    outer.add_css_class("panel31");
    outer.set_margin_start(8);
    outer.set_margin_end(8);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);

    let g1 = Label::new(Some("System Sounds"));
    g1.add_css_class("panelgroup31");
    g1.set_xalign(0.0);
    outer.append(&g1);

    let snd = CheckButton::with_label("Play Windows 3.1 system sounds");
    snd.set_active(s.sounds);
    outer.append(&snd);

    let test = Button::with_label("Test (DING)");
    test.add_css_class("btn31");
    outer.append(&test);

    let g2 = Label::new(Some("Screen Reader"));
    g2.add_css_class("panelgroup31");
    g2.set_xalign(0.0);
    g2.set_margin_top(6);
    outer.append(&g2);

    let orca = CheckButton::with_label("Orca screen reader (Win+Alt+S)");
    orca.set_active(s.screen_reader);
    outer.append(&orca);

    let note = Label::new(Some(
        "The screen-reader setting applies system-wide (settings.ini)\nand starts Orca detached ('orca --replace &').",
    ));
    note.add_css_class("panelnote31");
    outer.append(&note);

    aw.content.append(&outer);

    snd.connect_toggled(move |b| {
        open31_common::settings::with_mut(|st| st.sounds = b.is_active());
        if b.is_active() {
            open31_common::play_sound(open31_common::DING);
        }
    });
    test.connect_clicked(|_| {
        open31_common::play_sound(open31_common::DING);
    });
    orca.connect_toggled(move |b| {
        open31_common::set_enabled(b.is_active());
    });

    aw.show();
}
