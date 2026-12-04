//! Notepad: multi-line text editor with File Open/Save.

use gtk4::prelude::*;
use gtk4::*;
use std::rc::Rc;
use std::cell::RefCell;

pub fn open(fixed: &gtk4::Fixed, title: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, "notepad", fixed, 90, 60);
    win.resize(420, 300);

    let menu = gio::Menu::new();
    let file = gio::Menu::new();
    file.append(Some("New"), Some("notepad.new"));
    file.append(Some("Open..."), Some("notepad.open"));
    file.append(Some("Save As..."), Some("notepad.save"));
    file.append(Some("Exit"), Some("notepad.exit"));
    menu.append_submenu(Some("File"), &file);
    let bar = PopoverMenuBar::from_model(Some(&menu));

    let text = TextView::new();
    text.add_css_class("editor31");
    crate::a11y::set_label(&text, "Notepad text editor area");
    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&text));
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);

    win.set_content(&bar);
    win.set_content(&scroll);

    let group = gio::SimpleActionGroup::new();
    win.root.insert_action_group("notepad", Some(&group));

    let tv = text.clone();
    let act_new = gio::SimpleAction::new("new", None);
    act_new.connect_activate(move |_, _| tv.buffer().set_text(""));
    group.add_action(&act_new);

    let tv = text.clone();
    let winw = crate::main_window();
    let act_open = gio::SimpleAction::new("open", None);
    act_open.connect_activate(move |_, _| {
        let chooser = FileChooserNative::builder()
            .title("Open File")
            .action(FileChooserAction::Open)
            .build();
        if let Some(p) = &winw {
            chooser.set_transient_for(Some(p));
        }
        let tv = tv.clone();
        chooser.connect_response(move |c, r| {
            if r == ResponseType::Accept {
                if let Some(f) = c.file() {
                    if let Some(path) = f.path() {
                        match std::fs::read_to_string(&path) {
                            Ok(txt) => tv.buffer().set_text(&txt),
                            Err(e) => crate::shell::message(
                                crate::main_window().as_ref(),
                                "Notepad",
                                &format!("Cannot open {}: {}", path.display(), e),
                            ),
                        }
                    }
                }
            }
            c.destroy();
        });
        chooser.show();
    });
    group.add_action(&act_open);

    let tv = text.clone();
    let winw = crate::main_window();
    let act_save = gio::SimpleAction::new("save", None);
    act_save.connect_activate(move |_, _| {
        let chooser = FileChooserNative::builder()
            .title("Save As")
            .action(FileChooserAction::Save)
            .build();
        if let Some(p) = &winw {
            chooser.set_transient_for(Some(p));
        }
        let tv = tv.clone();
        chooser.connect_response(move |c, r| {
            if r == ResponseType::Accept {
                if let Some(f) = c.file() {
                    if let Some(path) = f.path() {
                        let (s, e) = tv.buffer().bounds();
                        let txt = buffer_text(&tv.buffer(), &s, &e);
                        match std::fs::write(&path, txt) {
                            Ok(_) => crate::a11y::announce("File saved"),
                            Err(err) => crate::shell::message(
                                crate::main_window().as_ref(),
                                "Notepad",
                                &format!("Cannot save {}: {}", path.display(), err),
                            ),
                        }
                    }
                }
            }
            c.destroy();
        });
        chooser.show();
    });
    group.add_action(&act_save);

    let w = win.clone();
    let act_exit = gio::SimpleAction::new("exit", None);
    act_exit.connect_activate(move |_, _| w.close());
    group.add_action(&act_exit);

    // keep the buffer alive
    BUFFER.with(|b| *b.borrow_mut() = Some(text.buffer()));
    win
}

thread_local! {
    static BUFFER: RefCell<Option<TextBuffer>> = RefCell::new(None);
}

fn buffer_text(buf: &TextBuffer, s: &TextIter, e: &TextIter) -> String {
    buf.text(s, e, false).to_string()
}
