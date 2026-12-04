//! MS-DOS Prompt / Terminal Emulator: a real Linux terminal (VTE widget)
//! running the user's shell — the "DOS prompt" of the Linux port.

use gtk4::prelude::*;
use gtk4::*;
use std::rc::Rc;
use vte4::prelude::*;

pub fn open(fixed: &gtk4::Fixed, title: &str, icon: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, icon, fixed, 140, 70);
    win.resize(480, 300);

    let term = vte4::Terminal::new();
    term.add_css_class("terminal31");
    crate::a11y::set_label(&term, "Terminal running the Linux shell");

    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&term));
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);
    win.set_content(&scroll);

    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into());
    let argv = [shell.as_str(), "--login"];
    let title_owned = title.to_string();
    let shell_err = shell.clone();
    term.spawn_async(
        vte4::PtyFlags::DEFAULT,
        None::<&str>,
        &argv,
        &["TERM=xterm-256color", "COLORTERM=truecolor", "PS1=C:\\OPEN31> "],
        glib::SpawnFlags::DEFAULT,
        || {},
        -1,
        None::<&gio::Cancellable>,
        move |res| {
            if let Err(e) = res {
                crate::shell::message(
                    crate::main_window().as_ref(),
                    &title_owned,
                    &format!("Cannot start shell {}: {}", shell_err, e),
                );
            }
        },
    );
    win
}
