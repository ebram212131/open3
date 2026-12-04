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
//!
//! v0.3 additions:
//!   - File menu (and right-click) gains **Run** and — only when `nvidia-smi`
//!     is found on the system — **Run with NVIDIA GPU** for the focused
//!     executable file (PRIME render offload, see `nvidia.rs`).
//!   - The `fm.*` actions are now registered once on the window content, so
//!     the menu bar entries actually work (in 0.2 they were only attached to
//!     the right-click popover — the menu bar items were dead).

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
                    } else if is_executable_file(&e.path()) {
                        (e.metadata().map(|m| m.len().to_string()).unwrap_or_default(), "EXEC".to_string())
                    } else {
                        (e.metadata().map(|m| m.len().to_string()).unwrap_or_default(), "FILE".to_string())
                    };
                    list.set(&list.append(), &[(0, &name), (1, &size), (2, &kind)]);
                }
            }
        }
    };
    let refresh2 = refresh.clone();
    refresh2();

    // ---- focused-file state (v0.3: Run / Run with NVIDIA) ----------------
    // Holds (full path, is-executable) of the file currently selected in the
    // file list. Drives the enabled state of fm.run / fm.run-nvidia.
    let sel: Rc<RefCell<Option<(String, bool)>>> = Rc::new(RefCell::new(None));

    // ---- fm.* actions: registered once on the content box so that BOTH the
    //      menu bar and the right-click popover resolve them ----------------
    let actions = gio::SimpleActionGroup::new();
    let act_open = gio::SimpleAction::new("open", None);
    let act_openwith = gio::SimpleAction::new("openwith", None);
    let act_associate = gio::SimpleAction::new("associate", None);
    let act_refresh = gio::SimpleAction::new("refresh", None);
    let act_run = gio::SimpleAction::new("run", None);
    let nvidia_ok = crate::nvidia::available();
    let act_run_nv = gio::SimpleAction::new("run-nvidia", None);
    // Run actions start disabled (no selection yet):
    act_run.set_enabled(false);
    act_run_nv.set_enabled(false);

    {
        // Open: navigate when a dir is selected, open via association otherwise
        let sel_c = sel.clone();
        let cur_c = current.clone();
        let rf = refresh.clone();
        act_open.connect_activate(move |_, _| {
            let picked = sel_c.borrow().clone();
            let Some((full, _)) = picked else { return };
            if std::path::Path::new(&full).is_dir() {
                *cur_c.borrow_mut() = full;
                rf();
            } else {
                open_file(&full);
            }
        });
    }
    {
        let sel_c = sel.clone();
        act_openwith.connect_activate(move |_, _| {
            if let Some((full, _)) = sel_c.borrow().clone() {
                crate::file_assoc::show_open_with(crate::main_window().as_ref(), &full);
            }
        });
    }
    {
        act_associate.connect_activate(move |_, _| {
            crate::file_assoc::show_associations(crate::main_window().as_ref());
        });
    }
    {
        let rf = refresh.clone();
        act_refresh.connect_activate(move |_, _| rf());
    }
    {
        // Run: execute the focused file directly ("Run" in the File menu)
        let sel_c = sel.clone();
        act_run.connect_activate(move |_, _| {
            if let Some((full, _)) = sel_c.borrow().clone() {
                crate::progman::launch_external(&format!("\"{}\"", full));
            }
        });
    }
    {
        // Run with NVIDIA GPU: same, wrapped in the PRIME offload environment
        let sel_c = sel.clone();
        act_run_nv.connect_activate(move |_, _| {
            if let Some((full, _)) = sel_c.borrow().clone() {
                let quoted = format!("\"{}\"", full);
                crate::progman::launch_external(&crate::nvidia::wrap_command(&quoted));
            }
        });
    }
    actions.add_action(&act_open);
    actions.add_action(&act_openwith);
    actions.add_action(&act_associate);
    actions.add_action(&act_refresh);
    actions.add_action(&act_run);
    actions.add_action(&act_run_nv);

    // --- menu bar ---
    let mb = PopoverMenuBar::from_model(Some(&build_menu_model(nvidia_ok)));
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
    // fm.* actions live on this box → menu bar + popover both resolve them
    root_box.insert_action_group("fm", Some(&actions));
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

    // selecting a file in the list updates the focused-file state and the
    // enabled state of Run / Run with NVIDIA (v0.3)
    {
        let sel_c = sel.clone();
        let cur2 = current.clone();
        let run_a = act_run.clone();
        let run_nv_a = act_run_nv.clone();
        list.selection().connect_changed(move |s| {
            let picked = s.selected().map(|(model, it)| {
                let name: String = model.get_value(&it, 0).get().unwrap_or_default();
                let kind: String = model.get_value(&it, 2).get().unwrap_or_default();
                (name, kind == "EXEC")
            });
            match picked {
                Some((name, is_exec)) => {
                    let full = format!(
                        "{}/{}",
                        cur2.borrow().trim_end_matches('/'),
                        name
                    );
                    *sel_c.borrow_mut() = Some((full, is_exec));
                    run_a.set_enabled(is_exec);
                    run_nv_a.set_enabled(is_exec && nvidia_ok);
                }
                None => {
                    *sel_c.borrow_mut() = None;
                    run_a.set_enabled(false);
                    run_nv_a.set_enabled(false);
                }
            }
        });
    }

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
    // v0.3: shares the fm.* action group registered on root_box (so the menu
    // bar and this popover behave identically) and gains Run /
    // Run with NVIDIA GPU. Right-clicking also SELECTS the row under the
    // pointer first, so "Run" always targets the clicked file.
    {
        let list_c = list.clone();
        let menu_model = gio::Menu::new();
        menu_model.append(Some("Open"), Some("fm.open"));
        menu_model.append(Some("Run"), Some("fm.run"));
        if crate::nvidia::available() {
            menu_model.append(Some(crate::nvidia::MENU_LABEL), Some("fm.run-nvidia"));
        }
        menu_model.append(Some("Open With…"), Some("fm.openwith"));
        menu_model.append(Some("Associate…"), Some("fm.associate"));
        let pop = PopoverMenu::from_model(Some(&menu_model));
        pop.set_has_arrow(false);
        // hold the popover parented to the list widget so we can re-use it
        let pop_rc = Rc::new(RefCell::new(pop));

        let click = GestureClick::new();
        click.set_button(0);
        let list_c2 = list_c.clone();
        let pop_rc2 = pop_rc.clone();
        click.connect_released(move |g, _n, x, y| {
            if g.current_button() != 3 {
                return;
            }
            // find the row under (x, y) — path_at_pos returns (Option<TreePath>, …)
            let path: gtk4::TreePath = match list_c2
                .path_at_pos(x as i32, y as i32)
                .and_then(|(p, _, _, _)| p)
            {
                Some(p) => p,
                None => return,
            };
            // select the clicked row so the shared fm.* actions target it
            list_c2.selection().select_path(&path);
            let pop = pop_rc2.borrow().clone();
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

/// True when `p` is a regular file the user can execute directly: any of the
/// owner/group/other execute bits is set, or it is an AppImage (often run
/// without the +x bit set by download managers).
fn is_executable_file(p: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    if !p.is_file() {
        return false;
    }
    if let Ok(md) = std::fs::metadata(p) {
        if md.permissions().mode() & 0o111 != 0 {
            return true;
        }
    }
    p.extension().map(|e| e == "AppImage").unwrap_or(false)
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

/// Menu model of the File Manager window. `nvidia_ok` is `crate::nvidia::available()`
/// — the "Run with NVIDIA GPU" entry is only added when `nvidia-smi` exists
/// on the system (v0.3 project-owner requirement).
fn build_menu_model(nvidia_ok: bool) -> gio::Menu {
    let m = gio::Menu::new();
    let file = gio::Menu::new();
    file.append(Some("Open"), Some("fm.open"));
    // v0.3: Run (focused executable) + Run with NVIDIA GPU (nvidia-smi found)
    file.append(Some("Run"), Some("fm.run"));
    if nvidia_ok {
        file.append(Some(crate::nvidia::MENU_LABEL), Some("fm.run-nvidia"));
    }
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
