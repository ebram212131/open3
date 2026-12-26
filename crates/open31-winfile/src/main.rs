//! File Manager (WINFILE) — its own binary.
//!
//! Authentic menu facts recovered from the retail WINFILE.EXE resources
//! (`ne_resources/WINFILE.menus.txt`): File / Disk / Tree / View /
//! Options / Window / Help. The working subset of the File menu (Open,
//! Run, Open With…, Associate…), View (Refresh) and Help (About) is
//! implemented; the disk-formatting and printing items of 1992 have no
//! Linux equivalent.
//!
//! Run and Run with NVIDIA GPU act on the focused executable file
//! (execute bit or .AppImage); "Run with NVIDIA GPU" is only present when
//! `nvidia-smi` exists.

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::AppWindow;
use std::cell::RefCell;
use std::rc::Rc;

fn main() {
    let app = Application::builder()
        .application_id("org.open31.Winfile")
        .build();
    app.connect_startup(|_| {
        open31_common::load_css();
        open31_common::apply_scheme_at_startup();
    });
    app.connect_activate(|app| {
        let aw = AppWindow::new(app, "File Manager", 580, 360);
        let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
        let current: Rc<RefCell<String>> = Rc::new(RefCell::new(home.clone()));

        let tree_store = TreeStore::new(&[glib::Type::STRING, glib::Type::STRING]);
        let list_store = ListStore::new(&[glib::Type::STRING, glib::Type::STRING, glib::Type::STRING]);

        // focused-file state: (full path, is-executable)
        let sel: Rc<RefCell<Option<(String, bool)>>> = Rc::new(RefCell::new(None));

        // ---- fm.* actions (menu bar + right-click share them) ----
        let actions = gio::SimpleActionGroup::new();
        let act_open = gio::SimpleAction::new("open", None);
        let act_openwith = gio::SimpleAction::new("openwith", None);
        let act_associate = gio::SimpleAction::new("associate", None);
        let act_refresh = gio::SimpleAction::new("refresh", None);
        let act_run = gio::SimpleAction::new("run", None);
        let nvidia_ok = open31_common::available();
        let act_run_nv = gio::SimpleAction::new("run-nvidia", None);
        let act_exit = gio::SimpleAction::new("exit", None);
        act_run.set_enabled(false);
        act_run_nv.set_enabled(false);

        {
            let sel_c = sel.clone();
            let cur_c = current.clone();
            let win = aw.window.clone();
            act_open.connect_activate(glib::clone!(#[weak] win, move |_, _| {
                let picked = sel_c.borrow().clone();
                let Some((full, _)) = picked else { return };
                if std::path::Path::new(&full).is_dir() {
                    *cur_c.borrow_mut() = full;
                    // refresh happens via the fm.refresh action
                    let _ = gtk4::prelude::WidgetExt::activate_action(&win, "fm.refresh", None);
                } else {
                    open_file(&win, &full);
                }
            }));
        }
        {
            let sel_c = sel.clone();
            let win = aw.window.clone();
            act_openwith.connect_activate(move |_, _| {
                if let Some((full, _)) = sel_c.borrow().clone() {
                    open31_common::show_open_with(Some(&win), &full);
                }
            });
        }
        {
            let win = aw.window.clone();
            act_associate.connect_activate(move |_, _| {
                open31_common::show_associations(Some(&win));
            });
        }
        {
            let cur_c = current.clone();
            let store_t = tree_store.clone();
            let store_l = list_store.clone();
            let sel_c = sel.clone();
            act_refresh.connect_activate(move |_, _| {
                refresh_views(&cur_c, &store_t, &store_l);
                *sel_c.borrow_mut() = None;
            });
        }
        {
            let sel_c = sel.clone();
            act_run.connect_activate(move |_, _| {
                if let Some((full, _)) = sel_c.borrow().clone() {
                    open31_common::launch_external(&format!("\"{full}\""));
                }
            });
        }
        {
            let sel_c = sel.clone();
            act_run_nv.connect_activate(move |_, _| {
                if let Some((full, _)) = sel_c.borrow().clone() {
                    let quoted = format!("\"{full}\"");
                    open31_common::launch_external(&open31_common::wrap_command(&quoted));
                }
            });
        }
        {
            let win = aw.window.clone();
            act_exit.connect_activate(move |_, _| win.close());
        }
        actions.add_action(&act_open);
        actions.add_action(&act_openwith);
        actions.add_action(&act_associate);
        actions.add_action(&act_refresh);
        actions.add_action(&act_run);
        actions.add_action(&act_run_nv);
        actions.add_action(&act_exit);

        // ---- menu bar ----
        let mb = PopoverMenuBar::from_model(Some(&build_menu_model(nvidia_ok)));
        mb.set_hexpand(true);

        // ---- drive bar ----
        let drives = Box::new(Orientation::Horizontal, 4);
        drives.add_css_class("drivebar31");
        for (label, path) in
            [("/  (Linux root)", "/".to_string()), ("C:  (Home)", home.clone())]
        {
            let b = Button::with_label(label);
            b.add_css_class("btn31");
            let cur = current.clone();
            let p = path.clone();
            let win = aw.window.clone();
            b.connect_clicked(glib::clone!(#[weak] win, move |_| {
                *cur.borrow_mut() = p.clone();
                let _ = gtk4::prelude::WidgetExt::activate_action(&win, "fm.refresh", None);
            }));
            drives.append(&b);
        }

        // ---- layout ----
        let root_box = Box::new(Orientation::Vertical, 0);
        root_box.insert_action_group("fm", Some(&actions));
        root_box.append(&mb);
        root_box.append(&drives);

        let paned = Paned::new(Orientation::Horizontal);

        let tree = TreeView::with_model(&tree_store);
        tree.add_css_class("list31");
        append_col(&tree, "Directories", 0);
        let tree_scroll = ScrolledWindow::new();
        tree_scroll.set_child(Some(&tree));
        tree_scroll.set_vexpand(true);

        let list = TreeView::with_model(&list_store);
        list.add_css_class("list31");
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

        aw.content.append(&root_box);

        // initial fill
        {
            let store_t = tree_store.clone();
            let store_l = list_store.clone();
            refresh_views(&current, &store_t, &store_l);
        }

        // selecting a file updates the Run / Run-with-NVIDIA state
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
            let store_t = tree_store.clone();
            let store_l = list_store.clone();
            tree.selection().connect_changed(move |sel| {
                if let Some((model, it)) = sel.selected() {
                    let full: String = model.get_value(&it, 1).get().unwrap_or_default();
                    if !full.is_empty() {
                        *cur.borrow_mut() = full;
                        refresh_views(&cur, &store_t, &store_l);
                    }
                }
            });
        }

        // double-click in the file list: navigate or open via association
        {
            let store = list_store.clone();
            let cur = current.clone();
            let store_t = tree_store.clone();
            let win = aw.window.clone();
            list.connect_row_activated(move |_tv, path, _col| {
                if let Some(it) = store.iter(path) {
                    let name: String = store.get_value(&it, 0).get().unwrap_or_default();
                    let kind: String = store.get_value(&it, 2).get().unwrap_or_default();
                    let full = format!("{}/{}", cur.borrow().trim_end_matches('/'), name);
                    if kind == "DIR" {
                        *cur.borrow_mut() = full;
                        refresh_views(&cur, &store_t, &store);
                    } else {
                        open_file(&win, &full);
                    }
                }
            });
        }

        // right-click context menu on the file list
        {
            let menu_model = gio::Menu::new();
            menu_model.append(Some("Open"), Some("fm.open"));
            menu_model.append(Some("Run"), Some("fm.run"));
            if nvidia_ok {
                menu_model.append(Some(open31_common::MENU_LABEL), Some("fm.run-nvidia"));
            }
            menu_model.append(Some("Open With…"), Some("fm.openwith"));
            menu_model.append(Some("Associate…"), Some("fm.associate"));
            let pop = PopoverMenu::from_model(Some(&menu_model));
            pop.set_has_arrow(false);
            let pop_rc = Rc::new(RefCell::new(pop));

            let click = GestureClick::new();
            click.set_button(0);
            let list_c = list.clone();
            let pop_rc2 = pop_rc.clone();
            click.connect_released(move |g, _n, x, y| {
                if g.current_button() != 3 {
                    return;
                }
                let path: TreePath = match list_c
                    .path_at_pos(x as i32, y as i32)
                    .and_then(|(p, _, _, _)| p)
                {
                    Some(p) => p,
                    None => return,
                };
                list_c.selection().select_path(&path);
                let pop = pop_rc2.borrow().clone();
                let rect = gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1);
                pop.set_pointing_to(Some(&rect));
                if pop.parent().is_none() {
                    pop.set_parent(&list_c);
                }
                pop.popup();
            });
            list.add_controller(click);
        }

        aw.show();
    });
    app.run();
}

fn refresh_views(
    current: &Rc<RefCell<String>>,
    tree_store: &TreeStore,
    list_store: &ListStore,
) {
    let dir = current.borrow().clone();
    // tree: root node = current dir, children = immediate subdirs
    tree_store.clear();
    let root = tree_store.append(None);
    tree_store.set_value(&root, 0, &dir.to_value());
    tree_store.set_value(&root, 1, &dir.to_value());
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut dirs: Vec<String> = rd
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.path().to_string_lossy().into_owned())
            .collect();
        dirs.sort();
        for p in dirs {
            let name = p.rsplit('/').next().unwrap_or("").to_string();
            let child = tree_store.append(Some(&root));
            tree_store.set_value(&child, 0, &name.to_value());
            tree_store.set_value(&child, 1, &p.to_value());
        }
    }
    // file list
    list_store.clear();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            let (size, kind) = if e.path().is_dir() {
                ("<DIR>".to_string(), "DIR".to_string())
            } else if is_executable_file(&e.path()) {
                (
                    e.metadata().map(|m| m.len().to_string()).unwrap_or_default(),
                    "EXEC".to_string(),
                )
            } else {
                (
                    e.metadata().map(|m| m.len().to_string()).unwrap_or_default(),
                    "FILE".to_string(),
                )
            };
            list_store.set(&list_store.append(), &[(0, &name), (1, &size), (2, &kind)]);
        }
    }
}

/// True when `p` is a regular file the user can execute directly.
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
fn open_file(win: &ApplicationWindow, full: &str) {
    if let Some(cmd) = open31_common::for_path(full) {
        if let Err(e) = open31_common::open_with(&cmd, full) {
            open31_common::play_sound(open31_common::DING);
            open31_common::chrome::message(Some(win), "File Manager", &format!("Cannot run: {e}"));
        }
        return;
    }
    open31_common::launch_external(&format!("xdg-open \"{full}\""));
}

fn build_menu_model(nvidia_ok: bool) -> gio::Menu {
    let m = gio::Menu::new();
    let file = gio::Menu::new();
    file.append(Some("Open"), Some("fm.open"));
    file.append(Some("Run"), Some("fm.run"));
    if nvidia_ok {
        file.append(Some(open31_common::MENU_LABEL), Some("fm.run-nvidia"));
    }
    file.append(Some("Open With…"), Some("fm.openwith"));
    file.append(Some("Associate…"), Some("fm.associate"));
    file.append(Some("Exit"), Some("fm.exit"));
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
