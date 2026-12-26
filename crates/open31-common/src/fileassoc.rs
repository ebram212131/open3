//! File associations + "Open With…" dialog for the Open31 File Manager.
//!
//! Associations map a file extension to a Linux program, persisted at
//! `~/.config/open31/fileassoc.ini`. Clean-room port of the Win 3.1 File
//! Manager association feature (see the WINFILE strings inventory).

use gtk4::prelude::*;
use gtk4::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

pub fn config_path() -> PathBuf {
    crate::settings::config_dir().join("fileassoc.ini")
}

pub fn load() -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    if let Ok(s) = fs::read_to_string(config_path()) {
        for line in s.lines() {
            let line = line.trim();
            if let Some((k, v)) = line.split_once('=') {
                m.insert(k.trim().to_lowercase(), v.trim().to_string());
            }
        }
    }
    m
}

pub fn save(m: &BTreeMap<String, String>) {
    let mut text = String::from("[assoc]\n");
    for (k, v) in m {
        text.push_str(&format!("{}={}\n", k, v));
    }
    let _ = fs::write(config_path(), text);
}

/// Look up the program for a file (by extension).
pub fn for_path(path: &str) -> Option<String> {
    let ext = path.rsplit('.').next()?.to_lowercase();
    if ext == path {
        return None;
    }
    let m = load();
    m.get(&ext).cloned()
}

/// Detect Linux applications suitable for "Open With…". Returns
/// (title, command) pairs.
pub fn candidate_apps() -> Vec<(String, String)> {
    let list = [
        ("Text Editor (gedit)", "gedit"),
        ("Text Editor (mousepad)", "mousepad"),
        ("Text Editor (xterm + nano)", "xterm -e nano"),
        ("Geany", "geany"),
        ("VS Code", "code"),
        ("LibreOffice Writer", "libreoffice --writer"),
        ("LibreOffice Calc", "libreoffice --calc"),
        ("Image Viewer (eog)", "eog"),
        ("Image Viewer (xdg-open)", "xdg-open"),
        ("GIMP", "gimp"),
        ("PDF Viewer (evince)", "evince"),
        ("PDF Viewer (okular)", "okular"),
        ("Browser (firefox)", "firefox"),
        ("Browser (chromium)", "chromium"),
        ("Audio (vlc)", "vlc"),
        ("Video (mpv)", "mpv"),
        ("Terminal (xterm)", "xterm"),
        ("Terminal (gnome-terminal)", "gnome-terminal"),
        ("File Manager (nautilus)", "nautilus"),
        ("Hex editor (ghex)", "ghex"),
    ];
    list.iter()
        .filter(|(_, cmd)| {
            let bin = cmd.split_whitespace().next().unwrap();
            Command::new("which")
                .arg(bin)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        })
        .map(|(t, c)| (t.to_string(), c.to_string()))
        .collect()
}

/// Open a file using the chosen command, properly escaping the path.
pub fn open_with(cmd: &str, path: &str) -> Result<(), String> {
    let mut full = cmd.to_string();
    if !full.contains("%f") && !full.contains("%u") && !full.contains('"') {
        full.push_str(" \"%f\"");
    }
    let final_cmd = full
        .replace("%f", &path.replace('"', "\\\""))
        .replace("%u", &path.replace('"', "\\\""));
    glib::spawn_command_line_async(&final_cmd).map_err(|e| e.to_string())
}

/// Show the "Open With…" dialog and run the chosen app on the file.
pub fn show_open_with<W: IsA<gtk4::Window>>(parent: Option<&W>, path: &str) {
    let dlg = Dialog::builder()
        .title("Open With")
        .modal(true)
        .width_request(380);
    let dlg = if let Some(p) = parent {
        dlg.transient_for(p)
    } else {
        dlg
    };
    let dlg = dlg.build();
    dlg.add_button("Cancel", ResponseType::Cancel);
    dlg.add_button("Open", ResponseType::Ok);

    let content = dlg.content_area();
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(8);
    content.set_margin_end(8);

    let boxv = Box::new(Orientation::Vertical, 6);

    let lbl = Label::new(Some(&format!("Open file:\n{path}")));
    lbl.set_xalign(0.0);
    lbl.set_wrap(true);
    boxv.append(&lbl);

    let apps = candidate_apps();
    let listbox = ListBox::new();
    listbox.set_selection_mode(SelectionMode::Single);
    let custom_radio = CheckButton::with_label("Custom command:");
    let custom_entry = Entry::new();
    custom_entry.set_placeholder_text(Some("e.g. gedit \"%f\""));
    custom_entry.set_sensitive(false);
    {
        let ce = custom_entry.clone();
        custom_radio.connect_toggled(move |t| {
            ce.set_sensitive(t.is_active());
        });
    }
    for (title, cmd) in &apps {
        let row = Box::new(Orientation::Horizontal, 6);
        row.set_margin_start(4);
        row.set_margin_end(4);
        row.set_margin_top(2);
        row.set_margin_bottom(2);
        let rb = CheckButton::with_label(title);
        rb.set_group(Some(&custom_radio));
        row.append(&rb);
        let lbl2 = Label::new(Some(cmd));
        lbl2.add_css_class("panelnote31");
        lbl2.set_xalign(1.0);
        lbl2.set_hexpand(true);
        row.append(&lbl2);
        listbox.append(
            &ListBoxRow::builder()
                .child(&row)
                .activatable(true)
                .selectable(true)
                .build(),
        );
    }
    let scroll = ScrolledWindow::new();
    scroll.set_min_content_height(180);
    scroll.set_child(Some(&listbox));
    scroll.set_vexpand(true);
    boxv.append(&scroll);

    let cb = custom_radio.clone();
    let ce_clone = custom_entry.clone();
    boxv.append(&cb);
    boxv.append(&ce_clone);

    let save_check = CheckButton::with_label("Always use this program for files of this type");
    save_check.set_active(true);
    boxv.append(&save_check);

    content.append(&boxv);

    let path_c = path.to_string();
    let dlg_c = dlg.clone();
    let save_c = save_check.clone();
    let ce_c = custom_entry.clone();
    let cb_c = custom_radio.clone();
    let listbox_c = listbox.clone();
    dlg.connect_response(move |d, r| {
        if r != ResponseType::Ok {
            d.destroy();
            return;
        }
        let mut chosen: Option<String> = None;
        if cb_c.is_active() {
            let t = ce_c.text().trim().to_string();
            if !t.is_empty() {
                chosen = Some(t);
            }
        } else {
            let mut row_idx = 0;
            while let Some(row) = listbox_c.row_at_index(row_idx) {
                if let Some(child) = row.child() {
                    if let Some(b) = child.downcast_ref::<Box>() {
                        if let Some(rb) = b
                            .first_child()
                            .and_then(|w| w.downcast::<CheckButton>().ok())
                        {
                            if rb.is_active() {
                                if let Some(lbl) = b
                                    .last_child()
                                    .and_then(|w| w.downcast::<Label>().ok())
                                {
                                    chosen = Some(lbl.text().to_string());
                                    break;
                                }
                            }
                        }
                    }
                }
                row_idx += 1;
            }
        }
        if let Some(cmd) = chosen {
            if let Err(e) = open_with(&cmd, &path_c) {
                crate::play_sound(crate::DING);
                crate::chrome::message(
                    dlg_c.transient_for().as_ref(),
                    "Open With",
                    &format!("Cannot run: {e}"),
                );
            } else {
                crate::announce(&format!("Opened {} with {}", path_c, cmd));
                if save_c.is_active() {
                    if let Some(ext) = path_c.rsplit('.').next() {
                        if ext != path_c {
                            let mut m = load();
                            m.insert(ext.to_lowercase(), cmd);
                            save(&m);
                        }
                    }
                }
            }
        } else {
            crate::play_sound(crate::DING);
            crate::chrome::message(
                dlg_c.transient_for().as_ref(),
                "Open With",
                "Pick an application or type a custom command.",
            );
        }
        d.destroy();
    });
    dlg.show();
}

/// Show the "Associate…" dialog (manage file associations).
pub fn show_associations<W: IsA<gtk4::Window>>(parent: Option<&W>) {
    let dlg = Dialog::builder()
        .title("Associate File Types")
        .modal(true)
        .default_width(420)
        .default_height(340);
    let dlg = if let Some(p) = parent {
        dlg.transient_for(p)
    } else {
        dlg
    };
    let dlg = dlg.build();
    dlg.add_button("Close", ResponseType::Close);
    dlg.add_button("Remove", ResponseType::Reject);
    dlg.add_button("Add…", ResponseType::Apply);

    let content = dlg.content_area();
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(8);
    content.set_margin_end(8);

    let boxv = Box::new(Orientation::Vertical, 6);
    let lbl = Label::new(Some("File associations (extension → command):"));
    lbl.set_xalign(0.0);
    boxv.append(&lbl);

    let store = ListStore::new(&[glib::Type::STRING, glib::Type::STRING]);
    let map = RefCell::new(load());
    {
        let m = map.borrow();
        for (k, v) in m.iter() {
            let it = store.append();
            store.set(&it, &[(0, &k), (1, &v)]);
        }
    }
    let view = TreeView::with_model(&store);
    for (title, id) in [("Extension", 0), ("Open with", 1)] {
        let cell = CellRendererText::new();
        let col = TreeViewColumn::new();
        col.set_title(title);
        col.pack_start(&cell, true);
        col.add_attribute(&cell, "text", id);
        view.append_column(&col);
    }
    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&view));
    scroll.set_vexpand(true);
    boxv.append(&scroll);
    content.append(&boxv);

    let store_c = store.clone();
    let map_c = map.clone();
    dlg.connect_response(move |d, r| match r {
        ResponseType::Apply => {
            let sub = Dialog::builder()
                .title("Add association")
                .modal(true)
                .transient_for(d)
                .build();
            sub.add_button("Cancel", ResponseType::Cancel);
            sub.add_button("OK", ResponseType::Ok);
            let area = sub.content_area();
            area.set_margin_start(8);
            area.set_margin_end(8);
            area.set_margin_top(8);
            area.set_margin_bottom(8);
            let b = Box::new(Orientation::Vertical, 4);
            let ext_e = Entry::new();
            ext_e.set_placeholder_text(Some("Extension (without dot, e.g. txt)"));
            let cmd_e = Entry::new();
            cmd_e.set_placeholder_text(Some("Command (e.g. gedit \"%f\")"));
            b.append(&Label::new(Some("Extension:")));
            b.append(&ext_e);
            b.append(&Label::new(Some("Command:")));
            b.append(&cmd_e);
            area.append(&b);
            let ext2 = ext_e.clone();
            let cmd2 = cmd_e.clone();
            let store_c2 = store_c.clone();
            let map_c2 = map_c.clone();
            sub.connect_response(move |s, rr| {
                if rr == ResponseType::Ok {
                    let ext = ext2.text().trim().to_lowercase();
                    let cmd = cmd2.text().trim().to_string();
                    if !ext.is_empty() && !cmd.is_empty() {
                        map_c2.borrow_mut().insert(ext.clone(), cmd.clone());
                        save(&map_c2.borrow());
                        let it = store_c2.append();
                        store_c2.set(&it, &[(0, &ext), (1, &cmd)]);
                    }
                }
                s.destroy();
            });
            sub.show();
        }
        ResponseType::Reject => {
            if let Some((model, it)) = view.selection().selected() {
                let ext: String = model.get_value(&it, 0).get().unwrap_or_default();
                store_c.remove(&it);
                map_c.borrow_mut().remove(&ext);
                save(&map_c.borrow());
            }
        }
        _ => d.destroy(),
    });
    dlg.show();
}
