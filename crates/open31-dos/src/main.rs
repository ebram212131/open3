//! MS-DOS Prompt — a real Linux terminal (VTE) running the user's shell,
//! as its own binary. The "DOS prompt" of the Linux port.

use gtk4::prelude::*;
use open31_common::chrome::AppWindow;
use vte4::prelude::*;

fn main() {
    let app = gtk4::Application::builder()
        .application_id("org.open31.DosPrompt")
        .build();
    app.connect_startup(|_| {
        open31_common::load_css();
        open31_common::apply_scheme_at_startup();
    });
    app.connect_activate(|app| {
        let aw = AppWindow::new(app, "MS-DOS Prompt", 480, 320);

        let term = vte4::Terminal::new();
        term.add_css_class("terminal31");

        let scroll = gtk4::ScrolledWindow::new();
        scroll.set_child(Some(&term));
        scroll.set_vexpand(true);
        scroll.set_hexpand(true);
        aw.content.append(&scroll);

        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into());
        let argv = [shell.as_str(), "--login"];
        let shell_err = shell.clone();
        term.spawn_async(
            vte4::PtyFlags::DEFAULT,
            None::<&str>,
            &argv,
            &["TERM=xterm-256color", "COLORTERM=truecolor", "PS1=C:\\OPEN31> "],
            gtk4::glib::SpawnFlags::DEFAULT,
            || {},
            -1,
            None::<&gtk4::gio::Cancellable>,
            move |res| {
                if let Err(e) = res {
                    open31_common::play_sound(open31_common::DING);
                    eprintln!("Cannot start shell {shell_err}: {e}");
                }
            },
        );

        aw.show();
    });
    app.run();
}
