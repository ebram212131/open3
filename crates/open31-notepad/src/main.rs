//! Notepad — the Windows 3.1 Notepad, its own binary.
//!
//! Authentic menu structure (recovered from the retail NOTEPAD.EXE
//! resources + NOTEPAD.C):
//!   File   New / Open… / Save / Save As… / Exit
//!   Edit   Cut / Copy / Paste / Delete / Select All / Time/Date / Word Wrap
//!   Search Find… / Find Next
//!   Help   About Notepad
//!
//! The window title follows the classic convention: "Untitled - Notepad",
//! "<file> - Notepad" after open/save. Text editing shortcuts are the GTK
//! TextView defaults — Orca reads the buffer natively, no extra labels.

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::AppWindow;
use std::cell::RefCell;
use std::rc::Rc;

struct State {
    path: RefCell<Option<String>>,
    needle: RefCell<String>,
    win: ApplicationWindow,
}

fn main() {
    let app = Application::builder()
        .application_id("org.open31.Notepad")
        .build();
    app.connect_startup(|_| {
        open31_common::load_css();
        open31_common::apply_scheme_at_startup();
    });
    app.connect_activate(|app| {
        let aw = AppWindow::new(app, "Untitled - Notepad", 460, 320);

        let text = TextView::new();
        text.add_css_class("editor31");
        text.set_wrap_mode(gtk4::WrapMode::Word);
        let scroll = ScrolledWindow::new();
        scroll.set_child(Some(&text));
        scroll.set_vexpand(true);
        scroll.set_hexpand(true);

        let group = gio::SimpleActionGroup::new();
        let st = Rc::new(State {
            path: RefCell::new(None),
            needle: RefCell::new(String::new()),
            win: aw.window.clone(),
        });

        // ---- File ----
        {
            let tv = text.clone();
            let t = st.clone();
            let a = gio::SimpleAction::new("new", None);
            a.connect_activate(move |_, _| {
                tv.buffer().set_text("");
                *t.path.borrow_mut() = None;
                t.win.set_title(Some("Untitled - Notepad"));
            });
            group.add_action(&a);
        }
        {
            let tv = text.clone();
            let t = st.clone();
            let a = gio::SimpleAction::new("open", None);
            a.connect_activate(glib::clone!(#[weak] t, move |_, _| {
                let chooser = FileChooserNative::builder()
                    .title("Open")
                    .action(FileChooserAction::Open)
                    .transient_for(&t.win)
                    .build();
                chooser.connect_response(glib::clone!(#[weak] tv, #[weak] t, move |c, r| {
                    if r == ResponseType::Accept {
                        if let Some(p) = c.file().and_then(|f| f.path()) {
                            match std::fs::read_to_string(&p) {
                                Ok(txt) => {
                                    tv.buffer().set_text(&txt);
                                    let name = p
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    *t.path.borrow_mut() =
                                        Some(p.to_string_lossy().into_owned());
                                    t.win.set_title(Some(&format!("{name} - Notepad")));
                                }
                                Err(e) => open31_common::chrome::message(
                                    Some(&t.win),
                                    "Notepad",
                                    &format!("Cannot open {}: {e}", p.display()),
                                ),
                            }
                        }
                    }
                    c.destroy();
                }));
                chooser.show();
            }));
            group.add_action(&a);
        }
        {
            let tv = text.clone();
            let t = st.clone();
            let a = gio::SimpleAction::new("save", None);
            a.connect_activate(glib::clone!(#[weak] tv, #[weak] t, move |_, _| {
                let saved_path: Option<String> = t.path.borrow().clone();
                match saved_path {
                    Some(p) => {
                        let (s, e) = tv.buffer().bounds();
                        let txt = tv.buffer().text(&s, &e, false).to_string();
                        match std::fs::write(&p, &txt) {
                            Ok(_) => open31_common::announce("File saved"),
                            Err(err) => open31_common::chrome::message(
                                Some(&t.win),
                                "Notepad",
                                &format!("Cannot save {p}: {err}"),
                            ),
                        }
                    }
                    None => {
                        let _ = gtk4::prelude::WidgetExt::activate_action(&t.win, "np.saveas", None);
                    }
                }
            }));
            group.add_action(&a);
        }
        {
            let tv = text.clone();
            let t = st.clone();
            let a = gio::SimpleAction::new("saveas", None);
            a.connect_activate(glib::clone!(#[weak] t, move |_, _| {
                let chooser = FileChooserNative::builder()
                    .title("Save As")
                    .action(FileChooserAction::Save)
                    .transient_for(&t.win)
                    .build();
                chooser.connect_response(glib::clone!(#[weak] tv, #[weak] t, move |c, r| {
                    if r == ResponseType::Accept {
                        if let Some(p) = c.file().and_then(|f| f.path()) {
                            let (s, e) = tv.buffer().bounds();
                            let txt = tv.buffer().text(&s, &e, false).to_string();
                            match std::fs::write(&p, &txt) {
                                Ok(_) => {
                                    let name = p
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    *t.path.borrow_mut() =
                                        Some(p.to_string_lossy().into_owned());
                                    t.win.set_title(Some(&format!("{name} - Notepad")));
                                    open31_common::announce("File saved");
                                }
                                Err(err) => open31_common::chrome::message(
                                    Some(&t.win),
                                    "Notepad",
                                    &format!("Cannot save {}: {err}", p.display()),
                                ),
                            }
                        }
                    }
                    c.destroy();
                }));
                chooser.show();
            }));
            group.add_action(&a);
        }
        {
            let t = st.clone();
            let a = gio::SimpleAction::new("exit", None);
            a.connect_activate(move |_, _| {
                t.win.close();
            });
            group.add_action(&a);
        }

        // ---- Edit ----
        for (name, mode) in [("cut", 0), ("copy", 1), ("paste", 2), ("delete", 3)] {
            let tv = text.clone();
            let a = gio::SimpleAction::new(name, None);
            a.connect_activate(move |_, _| match mode {
                0 => {
                    let clip = tv.clipboard();
                    tv.buffer().cut_clipboard(&clip, true);
                }
                1 => {
                    let clip = tv.clipboard();
                    tv.buffer().copy_clipboard(&clip);
                }
                2 => {
                    let clip = tv.clipboard();
                    tv.buffer().paste_clipboard(&clip, None, true);
                }
                _ => {
                    tv.buffer().delete_selection(true, true);
                }
            });
            group.add_action(&a);
        }
        {
            let tv = text.clone();
            let a = gio::SimpleAction::new("select-all", None);
            a.connect_activate(move |_, _| {
                let b = tv.buffer();
                let (s, e) = b.bounds();
                b.select_range(&s, &e);
            });
            group.add_action(&a);
        }
        {
            let tv = text.clone();
            let a = gio::SimpleAction::new("time-date", None);
            a.connect_activate(move |_, _| {
                if let Ok(now) = glib::DateTime::now_local() {
                    let stamp = format!(
                        "{} {}",
                        now.format("%H:%M").map(|s| s.to_string()).unwrap_or_default(),
                        now.format("%Y-%m-%d").map(|s| s.to_string()).unwrap_or_default()
                    );
                    tv.buffer().insert_at_cursor(&stamp);
                }
            });
            group.add_action(&a);
        }
        {
            let tv = text.clone();
            let a = gio::SimpleAction::new_stateful("word-wrap", None, &true.to_variant());
            a.connect_activate(glib::clone!(#[weak] tv, move |act, _| {
                let on = !act.state().unwrap_or(true.to_variant()).get::<bool>().unwrap_or(true);
                act.set_state(&on.to_variant());
                tv.set_wrap_mode(if on {
                    gtk4::WrapMode::Word
                } else {
                    gtk4::WrapMode::None
                });
            }));
            group.add_action(&a);
        }

        // ---- Search ----
        {
            let t = st.clone();
            let tv = text.clone();
            let a = gio::SimpleAction::new("find", None);
            a.connect_activate(glib::clone!(#[weak] t, #[weak] tv, move |_, _| {
                let dlg = Dialog::builder()
                    .title("Find")
                    .modal(true)
                    .transient_for(&t.win)
                    .build();
                dlg.add_button("Cancel", ResponseType::Cancel);
                dlg.add_button("Find Next", ResponseType::Ok);
                let content = dlg.content_area();
                let b = Box::new(Orientation::Vertical, 6);
                let lbl = Label::new(Some("Find what:"));
                lbl.set_xalign(0.0);
                let entry = Entry::new();
                entry.set_text(&t.needle.borrow());
                b.append(&lbl);
                b.append(&entry);
                content.set_margin_top(10);
                content.set_margin_bottom(10);
                content.set_margin_start(10);
                content.set_margin_end(10);
                content.append(&b);
                entry.grab_focus();
                dlg.connect_response(glib::clone!(#[weak] entry, #[weak] tv, #[weak] t, move |d, r| {
                    if r == ResponseType::Ok {
                        let needle = entry.text().to_string();
                        if !needle.is_empty() {
                            *t.needle.borrow_mut() = needle.clone();
                            find_next(&tv, &needle);
                        }
                    }
                    d.destroy();
                }));
                dlg.show();
            }));
            group.add_action(&a);
        }
        {
            let t = st.clone();
            let tv = text.clone();
            let a = gio::SimpleAction::new("find-next", None);
            a.connect_activate(glib::clone!(#[weak] t, #[weak] tv, move |_, _| {
                let needle = t.needle.borrow().clone();
                if needle.is_empty() {
                    open31_common::play_sound(open31_common::DING);
                } else {
                    find_next(&tv, &needle);
                }
            }));
            group.add_action(&a);
        }

        // ---- Help ----
        {
            let t = st.clone();
            let a = gio::SimpleAction::new("about", None);
            a.connect_activate(move |_, _| {
                let dlg = MessageDialog::new(
                    Some(&t.win),
                    DialogFlags::MODAL,
                    MessageType::Info,
                    ButtonsType::Ok,
                    "Open31 Notepad 1.0.0\n\nThe Windows 3.1 Notepad as its own\nLinux binary (Rust + GTK4), clean-room.",
                );
                dlg.set_title(Some("About Notepad"));
                dlg.connect_response(|d, _r| d.destroy());
                dlg.show();
            });
            group.add_action(&a);
        }

        // F5 = Time/Date, like the retail editor
        {
            let keys = EventControllerKey::new();
            keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
            keys.connect_key_pressed(glib::clone!(#[weak] text, #[upgrade_or] glib::Propagation::Proceed, move |_, key, _c, _m| {
                if key == gtk4::gdk::Key::F5 {
                    if let Ok(now) = glib::DateTime::now_local() {
                        let stamp = format!(
                            "{} {}",
                            now.format("%H:%M").map(|s| s.to_string()).unwrap_or_default(),
                            now.format("%Y-%m-%d").map(|s| s.to_string()).unwrap_or_default()
                        );
                        text.buffer().insert_at_cursor(&stamp);
                    }
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            }));
            text.add_controller(keys);
        }

        aw.content.insert_action_group("np", Some(&group));

        // ---- menu bar ----
        let menu = gio::Menu::new();
        let file = gio::Menu::new();
        file.append(Some("New"), Some("np.new"));
        file.append(Some("Open..."), Some("np.open"));
        file.append(Some("Save"), Some("np.save"));
        file.append(Some("Save As..."), Some("np.saveas"));
        file.append(Some("Exit"), Some("np.exit"));
        menu.append_submenu(Some("File"), &file);
        let edit = gio::Menu::new();
        edit.append(Some("Cut"), Some("np.cut"));
        edit.append(Some("Copy"), Some("np.copy"));
        edit.append(Some("Paste"), Some("np.paste"));
        edit.append(Some("Delete"), Some("np.delete"));
        edit.append(Some("Select All"), Some("np.select-all"));
        edit.append(Some("Time/Date"), Some("np.time-date"));
        edit.append(Some("Word Wrap"), Some("np.word-wrap"));
        menu.append_submenu(Some("Edit"), &edit);
        let search = gio::Menu::new();
        search.append(Some("Find..."), Some("np.find"));
        search.append(Some("Find Next"), Some("np.find-next"));
        menu.append_submenu(Some("Search"), &search);
        let help = gio::Menu::new();
        help.append(Some("About Notepad"), Some("np.about"));
        menu.append_submenu(Some("Help"), &help);
        let bar = PopoverMenuBar::from_model(Some(&menu));
        bar.set_hexpand(true);

        aw.content.append(&bar);
        aw.content.append(&scroll);
        text.grab_focus();
        aw.show();
    });
    app.run();
}

/// Convert a TextIter into a mutable one.
fn mut_iter(it: &TextIter) -> TextIter {
    let mut i = it.clone();
    i.assign(it);
    i
}

/// Forward search from the cursor (case-insensitive), selecting the match.
fn find_next(tv: &TextView, needle: &str) {
    let b = tv.buffer();
    let (start, end) = b.bounds();
    if let Some((ms, me)) =
        start.forward_search(needle, gtk4::TextSearchFlags::CASE_INSENSITIVE, Some(&end))
    {
        let mut ms = mut_iter(&ms);
        let me = mut_iter(&me);
        b.select_range(&ms, &me);
        b.place_cursor(&me);
        tv.scroll_to_iter(&mut ms, 0.0, false, 0.0, 0.0);
    } else {
        open31_common::play_sound(open31_common::DING);
        open31_common::announce("Cannot find");
    }
}
