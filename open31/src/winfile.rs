//! File Manager: drive bar + directory tree + file list (classic two-pane).
//!
//! v0.2 additions:
//!   - Right-click a file → context menu with "Open", "Open With…",
//!     "Associate…".
//!   - Double-click a file: if a file association exists in
//!     `~/.config/open31/fileassoc.ini`, use it; otherwise fall back to
//!     xdg-open.
//!   - File menu gains an "Associate…" entry that opens the association
//!     manager dialog.

use gtk4::prelude::*;
use gtk4::*;
use std::cell::RefCell;
use std::rc::Rc;

pub fn open(fixed: &gtk4::Fixed, title: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, "winfile", fixed, 60, 40);
    win.resize(560, 340);

    let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
    let current: Rc<RefCell<String>> = Rc::new(RefCell::new(home.clone()));

    let tree_store = TreeStore::new(&[glib::Type::STRING, glib::Type::STRING]);
    let list_store = ListStore::new(&[glib::Type::STRING, glib::Type::STRING, glib::Type::STRING]);

    // single refresh used everywhere
    let refresh = {
        let store = tree_store.clone();
        let list = list_store.clone();
        let cur = current.clone();
        move || {
            let dir = cur.borrow().clone();
            // tree: root node = current dir, children = immediate subdirs
            store.clear();
            let root = store.append(None);
            store.set_value(&root, 0, &dir.to_value());
            store.set_value(&root, 1, &dir.to_value());
            if let Ok(rd) = std::fs::read_dir(&dir) {
                let mut dirs: Vec<String> = rd
                    .flatten()
                    .filter(|e| e.path().is_dir())
                    .map(|e| e.path().to_string_lossy().into_owned())
                    .collect();
                dirs.sort();
                for p in dirs {
                    let name = p.rsplit('/').next().unwrap_or("").to_string();
                    let child = store.append(Some(&root));
                    store.set_value(&child, 0, &name.to_value());
                    store.set_value(&child, 1, &p.to_value());
                }
            }
            // file list
            list.clear();
            if let Ok(rd) = std::fs::read_dir(&dir) {
                let mut entries: Vec<_> = rd.flatten().collect();
                entries.sort_by_key(|e| e.file_name());
                for e in entries {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let (size, kind) = if e.path().is_dir() {
                        ("<DIR>".to_string(), "DIR".to_string())
                    } else {
                        (
                            e.metadata().map(|m| m.len().to_string()).unwrap_or_default(),
                            "FILE".to_string(),
                        )
                    };
                    list.set(&list.append(), &[(0, &name), (1, &size), (2, &kind)]);
                }
            }
        }
    };
    let refresh2 = refresh.clone();
    refresh2();

    // --- menu bar ---
    let mb = PopoverMenuBar::from_model(Some(&build_menu_model()));
    mb.set_hexpand(true);

    // --- drive bar ---
    let drives = gtk4::Box::new(Orientation::Horizontal, 4);
    drives.add_css_class("drivebar31");
    let drive_list: Vec<(&str, String)> = vec![
        ("/  (Linux root)", "/".to_string()),
        ("C:  (Home)", home.clone()),
    ];
    for (label, path) in drive_list {
        let b = Button::with_label(label);
        b.add_css_class("btn31");
        crate::a11y::set_label(&b, &format!("Change to directory {}", label));
        let cur = current.clone();
        let rf = refresh.clone();
        let p = path.clone();
        b.connect_clicked(move |_| {
            *cur.borrow_mut() = p.clone();
            rf();
        });
        drives.append(&b);
    }

    // --- layout: menu / drives / two panes ---
    let root_box = gtk4::Box::new(Orientation::Vertical, 0);
    root_box.append(&mb);
    root_box.append(&drives);

    // --- two panes ---
    let paned = Paned::new(Orientation::Horizontal);

    let tree = TreeView::with_model(&tree_store);
    tree.add_css_class("list31");
    crate::a11y::set_label(&tree, "Directory tree of the current drive");
    append_col(&tree, "Directories", 0);
    let tree_scroll = ScrolledWindow::new();
    tree_scroll.set_child(Some(&tree));
    tree_scroll.set_vexpand(true);

    let list = TreeView::with_model(&list_store);
    list.add_css_class("list31");
    crate::a11y::set_label(&list, "Files and folders of the selected directory");
    append_col(&list, "Name", 0);
    append_col(&list, "Size", 1);
    append_col(&list, "Type", 2);
    let list_scroll = ScrolledWindow::new();
    list_scroll.set_child(Some(&list));
    list_scroll.set_vexpand(true);

    paned.set_start_child(Some(&tree_scroll));
    paned.set_end_child(Some(&list_scroll));
    paned.set_position(200);
    paned.set_vexpand(true);
    root_box.append(&paned);

    win.set_content(&root_box);

    // selecting a directory in the tree navigates there
    {
        let cur = current.clone();
        let rf = refresh.clone();
        tree.selection().connect_changed(move |sel| {
            if let Some((model, it)) = sel.selected() {
                let full: String = model.get_value(&it, 1).get().unwrap_or_default();
                if !full.is_empty() {
                    *cur.borrow_mut() = full;
                    rf();
                }
            }
        });
    }

    // double-click in file list: open dir or open file via association/xdg-open
    {
        let store = list_store.clone();
        let cur = current.clone();
        let rf = refresh.clone();
        list.connect_row_activated(move |_tv, path, _col| {
            if let Some(it) = store.iter(path) {
                let name: String = store.get_value(&it, 0).get().unwrap_or_default();
                let is_dir: String = store.get_value(&it, 2).get().unwrap_or_default();
                if is_dir == "DIR" {
                    let full = format!(
                        "{}/{}",
                        cur.borrow().trim_end_matches('/'),
                        name
                    );
                    *cur.borrow_mut() = full;
                    rf();
                } else {
                    let full = format!(
                        "{}/{}",
                        cur.borrow().trim_end_matches('/'),
                        name
                    );
                    open_file(&full);
                }
            }
        });
    }

    // ---- right-click context menu on the file list ----
    {
        let store = list_store.clone();
        let cur = current.clone();
        let list_c = list.clone();
        let menu_model = gio::Menu::new();
        menu_model.append(Some("Open"), Some("fm.open"));
        menu_model.append(Some("Open With…"), Some("fm.openwith"));
        menu_model.append(Some("Associate…"), Some("fm.associate"));
        let pop = PopoverMenu::from_model(Some(&menu_model));
        pop.set_has_arrow(false);
        // hold the popover parented to the list widget so we can re-use it
        let pop_rc = Rc::new(RefCell::new(pop));

        let click = GestureClick::new();
        click.set_button(0);
        let cur_c = current.clone();
        let store_c = store.clone();
        let list_c2 = list_c.clone();
        let pop_rc2 = pop_rc.clone();
        click.connect_released(move |g, _n, x, y| {
            if g.current_button() != 3 {
                return;
            }
            // find the row under (x, y)
            // find the row under (x, y) — path_at_pos returns (Option<TreePath>, …)
            let path: gtk4::TreePath = match list_c2
                .path_at_pos(x as i32, y as i32)
                .and_then(|(p, _, _, _)| p)
            {
                Some(p) => p,
                None => return,
            };
            use gtk4::prelude::TreeModelExt;
            let model: gtk4::TreeModel = store_c.clone().upcast();
            let it = match model.iter(&path) {
                Some(it) => it,
                None => return,
            };
            let name: String = store_c.get_value(&it, 0).get().unwrap_or_default();
            let is_dir: String = store_c.get_value(&it, 2).get().unwrap_or_default();
            let full = format!("{}/{}", cur_c.borrow().trim_end_matches('/'), name);
            // Build a fresh action group for this popover invocation
            let group = gio::SimpleActionGroup::new();
            // Open
            {
                let full_c = full.clone();
                let is_dir_c = is_dir.clone();
                let name_c = name.clone();
                let cur_c2 = cur_c.clone();
                let rf = refresh.clone();
                let act = gio::SimpleAction::new("open", None);
                act.connect_activate(move |_, _| {
                    if is_dir_c == "DIR" {
                        *cur_c2.borrow_mut() = format!(
                            "{}/{}",
                            cur_c2.borrow().trim_end_matches('/'),
                            name_c
                        );
                        rf();
                    } else {
                        open_file(&full_c);
                    }
                });
                group.add_action(&act);
            }
            // Open With…
            {
                let full_c = full.clone();
                let act = gio::SimpleAction::new("openwith", None);
                act.connect_activate(move |_, _| {
                    crate::file_assoc::show_open_with(crate::main_window().as_ref(), &full_c);
                });
                group.add_action(&act);
            }
            // Associate…
            {
                let act = gio::SimpleAction::new("associate", None);
                act.connect_activate(move |_, _| {
                    crate::file_assoc::show_associations(crate::main_window().as_ref());
                });
                group.add_action(&act);
            }
            let pop = pop_rc2.borrow().clone();
            pop.insert_action_group("fm", Some(&group));
            let rect = gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1);
            pop.set_pointing_to(Some(&rect));
            // Re-parent to the list widget if needed
            if pop.parent().is_none() {
                pop.set_parent(&list_c2);
            }
            pop.popup();
        });
        list.add_controller(click);
        // Keep popover alive by stashing it on the win31window's content
        let _ = pop_rc;
    }

    win
}

/// Open a file using the configured association if any, else xdg-open.
fn open_file(full: &str) {
    if let Some(cmd) = crate::file_assoc::for_path(full) {
        if let Err(e) = crate::file_assoc::open_with(&cmd, full) {
            crate::audio::play(crate::audio::DING);
            crate::shell::message(
                crate::main_window().as_ref(),
                "File Manager",
                &format!("Cannot run: {}", e),
            );
        }
        return;
    }
    crate::progman::launch_external(&format!("xdg-open \"{}\"", full));
}

fn build_menu_model() -> gio::Menu {
    let m = gio::Menu::new();
    let file = gio::Menu::new();
    file.append(Some("Open"), Some("fm.open"));
    file.append(Some("Open With…"), Some("fm.openwith"));
    file.append(Some("Associate…"), Some("fm.associate"));
    m.append_submenu(Some("File"), &file);
    let view = gio::Menu::new();
    view.append(Some("Refresh"), Some("fm.refresh"));
    m.append_submenu(Some("View"), &view);
    m
}

fn append_col(tv: &TreeView, title: &str, id: i32) {
    let cell = CellRendererText::new();
    let col = TreeViewColumn::new();
    col.set_title(title);
    col.pack_start(&cell, true);
    col.add_attribute(&cell, "text", id);
    tv.append_column(&col);
}
