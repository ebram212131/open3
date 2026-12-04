//! Clock: a digital clock window (updates every second).

use gtk4::prelude::*;
use gtk4::*;
use std::rc::Rc;

pub fn open(fixed: &gtk4::Fixed, title: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, "clock", fixed, 300, 120);
    win.resize(180, 90);

    let label = Label::new(None);
    label.add_css_class("clock31");
    crate::a11y::set_label(&label, "Clock showing the current time");
    win.set_content(&label);

    let l = label.clone();
    tick(&l);
    glib::timeout_add_seconds_local(1, move || {
        tick(&l);
        glib::ControlFlow::Continue
    });
    win
}

fn tick(l: &Label) {
    let now = glib::DateTime::now_local().unwrap();
    let time = now.format("%H:%M:%S").unwrap();
    l.set_text(&time);
}
