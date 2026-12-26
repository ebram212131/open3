//! Open31 Program Manager v1.1.0 — the Windows 3.1 shell, rewritten from
//! scratch.
//!
//! Architecture (project-owner decisions for the rewrite):
//!   * **marco is the window manager and open31 OWNS the session**
//!     (v1.1): when no WM is running open31 starts marco itself; started
//!     inside an existing desktop it refuses with an error. See
//!     `session.rs`.
//!   * **Open31 is the notification daemon of its session** (v1.1): it
//!     serves org.freedesktop.Notifications, lands every notification in
//!     the Notifications group, shows a toast bottom-right and lets
//!     Orca read it — unless Do Not Disturb is on. See
//!     `dbusdaemon.rs` / `notifications.rs`.
//!   * **Every built-in program is its own binary** (open31-winfile,
//!     open31-notepad, open31-cardfile, open31-control, open31-calc,
//!     open31-clock, open31-write, open31-dos) launched as a separate
//!     process with its own top-level window — like the retail EXEs.
//!   * **The keyboard model** (screen-reader driven):
//!       - Ctrl+Tab / Ctrl+Shift+Tab  → next / previous group
//!       - Page Down / Page Up        → next / previous group
//!       - plain Tab                   → cycles WITHIN the current group
//!         only — it can never leave the group, no matter how often it is
//!         pressed (the v0.4.x "Tab runs away into other groups" bug)
//!       - these keys exist ONLY here; no other Open31 window ever
//!         interprets Page Up / Page Down as group switching
//!       - Ctrl+Esc → the Windows 3.1 Task List (all top-level windows)
//!       - Ctrl cuts speech; Win+Alt+S toggles Orca; Win+Space cycles
//!         the keyboard layout
//!   * **Accessibility labels: default only.** Orca is never confused by
//!     extra AT-SPI noise.

mod dbusdaemon;
mod groups;
mod kbdlayout;
mod net;
mod notifications;
mod session;
mod traygroup;

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::AppWindow;
use std::cell::RefCell;

thread_local! {
    static MAIN_WINDOW: RefCell<Option<ApplicationWindow>> = RefCell::new(None);
}

pub fn main_window() -> Option<ApplicationWindow> {
    MAIN_WINDOW.with(|w| w.borrow().clone())
}

fn main() {
    let app = Application::builder()
        .application_id("org.open31.Desktop")
        .build();

    app.connect_startup(|app| {
        open31_common::load_css();
        open31_common::apply_scheme_at_startup();
        open31_common::apply_saved();
        app.set_accels_for_action("app.toggle-orca", &["<Super><Alt>s"]);
        app.set_accels_for_action("app.run-dialog", &["<Ctrl>r"]);
    });

    app.connect_activate(|app| {
        // v1.1: open31 owns its session — start marco when none is
        // running, refuse to run inside another desktop.
        if let session::SessionState::Fatal = session::ensure(app) {
            return;
        }
        build(app);
    });

    // stop a marco we started when the shell exits (log off / shutdown)
    app.connect_shutdown(|_| session::shutdown());

    app.run();
    if session::was_fatal() {
        std::process::exit(1);
    }
}

fn build(app: &Application) {
    let aw = AppWindow::new(app, "Program Manager", 800, 600);
    aw.window.set_size_request(640, 480);
    MAIN_WINDOW.with(|s| *s.borrow_mut() = Some(aw.window.clone()));

    // Program Manager body: menu bar + the MDI desktop with all groups
    let (root_box, mgr) = groups::ProgramManager::build();

    // The System Tray lives as its own group window in the MDI desktop,
    // the Notifications group sits next to it (v1.1).
    {
        let mut list = mgr.groups_ui.borrow_mut();
        traygroup::attach(&mgr.desktop, &mut list);
        let n = list.len();
        if let Some(last) = list.last() {
            let col = ((n - 1) % 4) as f64;
            let row = ((n - 1) / 4) as f64;
            last.move_to(24.0 + col * 212.0, 12.0 + row * 170.0);
        }
        notifications::attach(app, &mgr.desktop, &mut list);
    }

    // v1.1: serve org.freedesktop.Notifications — every desktop
    // notification lands in the Notifications group.
    dbusdaemon::spawn();

    aw.content.append(&root_box);

    // ---- actions ----
    let act_orca = gio::SimpleAction::new("toggle-orca", None);
    act_orca.connect_activate(|_, _| open31_common::toggle());
    app.add_action(&act_orca);

    let act_run = gio::SimpleAction::new("run-dialog", None);
    act_run.connect_activate(|_, _| run_dialog());
    app.add_action(&act_run);

    if open31_common::available() {
        let act_run_nv = gio::SimpleAction::new("run-nvidia", None);
        act_run_nv.set_enabled(false);
        act_run_nv.connect_activate(|_, _| groups::run_focused_with_nvidia());
        app.add_action(&act_run_nv);
        groups::set_run_nvidia_action(&act_run_nv);
    }

    let act_new = gio::SimpleAction::new("new-item", None);
    act_new.connect_activate(|_, _| new_item_dialog());
    app.add_action(&act_new);

    let act_exit = gio::SimpleAction::new("exit-windows", None);
    act_exit.connect_activate(|_, _| shutdown_dialog());
    app.add_action(&act_exit);

    let act_logoff = gio::SimpleAction::new("logoff", None);
    act_logoff.connect_activate(|_, _| logoff_dialog());
    app.add_action(&act_logoff);

    let act_cp = gio::SimpleAction::new("control-panel", None);
    act_cp.connect_activate(|_, _| {
        if let Err(e) = open31_common::launch_app("open31-control", &[], "Control Panel") {
            groups::shell_message(&e);
        }
    });
    app.add_action(&act_cp);

    let act_net = gio::SimpleAction::new("network-panel", None);
    act_net.connect_activate(|_, _| {
        if let Err(e) = open31_common::launch_app("open31-control", &["network"], "Network") {
            groups::shell_message(&e);
        }
    });
    app.add_action(&act_net);

    let act_wifi_c = gio::SimpleAction::new("wifi-connect", None);
    act_wifi_c.connect_activate(|_, _| {
        if let Err(e) = open31_common::launch_app("open31-control", &["network"], "Network") {
            groups::shell_message(&e);
        }
    });
    app.add_action(&act_wifi_c);

    let act_wifi_d = gio::SimpleAction::new("wifi-disconnect", None);
    act_wifi_d.connect_activate(|_, _| {
        std::thread::spawn(|| {
            use std::process::Command;
            if let Some(ssid) = open31_common::active_wifi() {
                let _ = Command::new("nmcli")
                    .args(["dev", "wifi", "disconnect", &ssid])
                    .status();
                println!("[open31] disconnected from {ssid}");
            } else {
                println!("[open31] not connected to Wi-Fi");
            }
        });
        open31_common::announce("Disconnecting from Wi-Fi");
    });
    app.add_action(&act_wifi_d);

    let act_kbd = gio::SimpleAction::new("kbd-cycle", None);
    act_kbd.connect_activate(|_, _| kbdlayout::cycle_next());
    app.add_action(&act_kbd);

    let act_cascade = gio::SimpleAction::new("cascade", None);
    act_cascade.connect_activate(|_, _| cascade());
    app.add_action(&act_cascade);

    let act_tile = gio::SimpleAction::new("tile", None);
    act_tile.connect_activate(|_, _| tile());
    app.add_action(&act_tile);

    let act_arrange = gio::SimpleAction::new("arrange-icons", None);
    act_arrange.connect_activate(|_, _| {});
    app.add_action(&act_arrange);

    let act_about = gio::SimpleAction::new("about", None);
    act_about.connect_activate(|_, _| about_dialog());
    app.add_action(&act_about);

    // stateful options
    let s = open31_common::settings::get();
    for (name, val) in [
        ("auto-arrange", s.auto_arrange),
        ("minimize-on-use", true),
        ("save-on-exit", s.save_on_exit),
    ] {
        let act = gio::SimpleAction::new_stateful(name, None, &val.to_variant());
        act.connect_change_state(|a, v| {
            if let Some(v) = v {
                a.set_state(v);
                let on = v.get::<bool>().unwrap_or(false);
                open31_common::settings::with_mut(|st| match a.name().as_str() {
                    "auto-arrange" => st.auto_arrange = on,
                    "save-on-exit" => st.save_on_exit = on,
                    _ => {}
                });
            }
        });
        app.add_action(&act);
    }

    // ---- right-click context menu on the desktop ----
    {
        let d: gtk4::Widget = mgr.desktop.clone().upcast();
        let click = GestureClick::new();
        click.set_button(3);
        click.connect_released(move |_g, _n, x, y| {
            open_desktop_menu(&d, x, y);
        });
        mgr.desktop.add_controller(click);
    }

    // ---- Win+Space keyboard layout switch ----
    kbdlayout::install_shortcut(&aw.window);

    // ---- THE keyboard model ----
    {
        let keys = EventControllerKey::new();
        keys.set_propagation_phase(PropagationPhase::Capture);
        keys.connect_key_pressed(move |_, key, _code, mod_| {
            let ctrl = mod_.contains(gtk4::gdk::ModifierType::CONTROL_MASK);
            let alt = mod_.contains(gtk4::gdk::ModifierType::ALT_MASK);
            let shift = mod_.contains(gtk4::gdk::ModifierType::SHIFT_MASK);
            let name = key.name().unwrap_or_default().to_string();

            // Ctrl cuts speech (never consumed).
            if ctrl || name.starts_with("Control") {
                open31_common::interrupt();
            }
            if ctrl {
                match name.as_str() {
                    "c" | "C" => open31_common::announce_after_interrupt("Copied to clipboard"),
                    "x" | "X" => open31_common::announce_after_interrupt("Cut to clipboard"),
                    "v" | "V" => {
                        open31_common::announce_after_interrupt("Pasted from clipboard")
                    }
                    _ => {}
                }
            }

            // Ctrl+Esc → Task List
            if ctrl && name == "Escape" {
                task_list();
                return glib::Propagation::Stop;
            }

            // Ctrl+Tab / Ctrl+Shift+Tab → group switching
            if ctrl && !alt && name == "Tab" {
                groups::cycle_groups(shift);
                return glib::Propagation::Stop;
            }

            // Page Down / Page Up → group switching (bare presses only —
            // modified Page keys belong to the focused widget).
            if !ctrl && !alt {
                match name.as_str() {
                    "Page_Down" | "KP_Page_Down" => {
                        groups::cycle_groups(false);
                        return glib::Propagation::Stop;
                    }
                    "Page_Up" | "KP_Page_Up" => {
                        groups::cycle_groups(true);
                        return glib::Propagation::Stop;
                    }
                    // Plain Tab cycles WITHIN the current group only —
                    // it must never walk into the next group.
                    "Tab" => {
                        if let Some(g) = groups::focused_group() {
                            cycle_focus_within(&g, shift);
                            return glib::Propagation::Stop;
                        }
                    }
                    _ => {}
                }
            }

            glib::Propagation::Proceed
        });
        aw.window.add_controller(keys);
    }

    // ---- session check result: marco is guaranteed running here ----
    // (v1.1: session::ensure started it or found it — the old
    // "no window manager" warning dialog is gone.)

    // ---- close → the classic Exit Windows dialog ----
    aw.window.connect_close_request(|w| {
        shutdown_dialog();
        w.present();
        glib::Propagation::Stop
    });

    // ---- startup sound + one short orientation message ----
    glib::timeout_add_local_once(std::time::Duration::from_millis(400), || {
        open31_common::play_sound(open31_common::STARTUP);
        open31_common::announce(
            "Open31 ready. Tab navigates, Enter opens, Ctrl stops speech, Ctrl+Esc lists windows.",
        );
    });

    // ---- initial focus on the first program-group icon ----
    glib::timeout_add_local_once(std::time::Duration::from_millis(300), || {
        if let Some(mgr) = groups::pm() {
            if let Some(first) = mgr.groups_ui.borrow().first() {
                first.focus_first();
            }
        }
    });

    aw.show();
}

/// Tab cycles between the focusable widgets of ONE group window and wraps
/// inside it — the focus can never escape into the next group.
fn cycle_focus_within(group: &std::rc::Rc<open31_common::chrome::MdiWindow>, backward: bool) {
    let focusables = groups::group_focusables(group);
    if focusables.is_empty() {
        return;
    }
    let n = focusables.len();
    let cur = focusables.iter().position(|w| w.is_focus());
    let next = match cur {
        None => 0,
        Some(i) => {
            if backward {
                (i + n - 1) % n
            } else {
                (i + 1) % n
            }
        }
    };
    focusables[next].grab_focus();
}

// ---------------------------------------------------------------------------
// The classic Windows 3.1 Task List (Ctrl+Esc) — every top-level window
// of the session (the separate open31-* binaries included).
// ---------------------------------------------------------------------------

fn task_list() {
    open31_common::play_sound(open31_common::DING);
    let tasks = net::client_list();
    let parent = main_window();

    let dlg = Dialog::builder().title("Task List").modal(true);
    let dlg = if let Some(p) = &parent {
        dlg.transient_for(p)
    } else {
        dlg
    };
    let dlg = dlg.build();
    dlg.add_button("Cancel", ResponseType::Cancel);
    dlg.add_button("Cascade", ResponseType::Apply);
    dlg.add_button("Tile", ResponseType::Help);
    dlg.add_button("End Task", ResponseType::No);
    dlg.add_button("Switch To", ResponseType::Ok);

    let lb = ListBox::new();
    lb.set_selection_mode(SelectionMode::Single);
    for t in &tasks {
        let row = ListBoxRow::new();
        let lbl = Label::new(Some(&t.title));
        lbl.set_xalign(0.0);
        lbl.set_margin_top(2);
        lbl.set_margin_bottom(2);
        lbl.set_margin_start(6);
        lbl.set_margin_end(6);
        row.set_child(Some(&lbl));
        lb.append(&row);
    }
    let sc = ScrolledWindow::new();
    sc.set_child(Some(&lb));
    sc.set_min_content_height(220);
    sc.set_min_content_width(320);
    sc.set_policy(PolicyType::Never, PolicyType::Automatic);
    let content = dlg.content_area();
    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.append(&sc);

    // Orca reads ListBox rows on selection change — no per-row announce.
    {
        let d2 = dlg.clone();
        let tasks2 = tasks.clone();
        lb.connect_row_activated(move |_lb, row| {
            let idx = row.index().max(0) as usize;
            if let Some(t) = tasks2.get(idx) {
                net::activate(t.window);
            }
            d2.destroy();
        });
    }

    {
        let l3 = lb.clone();
        let tasks3 = tasks.clone();
        dlg.connect_response(move |d, r| {
            let idx = l3.selected_row().map(|s| s.index().max(0) as usize);
            match r {
                ResponseType::Ok => {
                    if let Some(t) = idx.and_then(|i| tasks3.get(i)) {
                        net::activate(t.window);
                    }
                    d.destroy();
                }
                ResponseType::No => {
                    if let Some(t) = idx.and_then(|i| tasks3.get(i)) {
                        open31_common::announce(&format!("Ending task {}", t.title));
                        net::close_client(t.window);
                    }
                    d.destroy();
                    task_list();
                }
                ResponseType::Apply => {
                    d.destroy();
                    cascade();
                }
                ResponseType::Help => {
                    d.destroy();
                    tile();
                }
                _ => d.destroy(),
            }
        });
    }

    if let Some(row) = lb.row_at_index(0) {
        row.grab_focus();
    }
    dlg.show();
}

// ---------------------------------------------------------------------------
// Cascade / Tile (the Window menu — applied to the group windows)
// ---------------------------------------------------------------------------

fn cascade() {
    if let Some(mgr) = groups::pm() {
        let mut i = 0;
        for w in mgr.groups_ui.borrow().iter() {
            if !w.minimized.get() {
                let off = (i * 24) as f64;
                w.move_to(16.0 + off, 16.0 + off);
                i += 1;
            }
        }
        open31_common::announce("Windows cascaded");
    }
}

fn tile() {
    if let Some(mgr) = groups::pm() {
        let wins: Vec<_> = mgr
            .groups_ui
            .borrow()
            .iter()
            .filter(|w| !w.minimized.get())
            .cloned()
            .collect();
        let n = wins.len() as f64;
        if n == 0.0 {
            return;
        }
        let f = mgr.desktop.clone();
        let w = f.width() as f64;
        let h = f.height() as f64;
        let cols = n.sqrt().ceil() as usize;
        let cw = w / cols as f64;
        let rh = h / ((n / cols as f64).ceil());
        for (i, win) in wins.iter().enumerate() {
            let cx = (i % cols) as f64 * cw + 2.0;
            let cy = (i / cols) as f64 * rh + 2.0;
            win.move_to(cx, cy);
            win.resize((cw - 6.0).max(150.0) as i32, (rh - 6.0).max(100.0) as i32);
        }
        open31_common::announce("Windows tiled");
    }
}

// ---------------------------------------------------------------------------
// File → Run…
// ---------------------------------------------------------------------------

fn run_dialog() {
    let win = main_window();
    let dlg = Dialog::builder().title("Run").modal(true);
    let dlg = if let Some(w) = &win {
        dlg.transient_for(w)
    } else {
        dlg
    };
    let dlg = dlg.build();
    dlg.add_button("Cancel", ResponseType::Cancel);
    dlg.add_button("OK", ResponseType::Ok);
    let content = dlg.content_area();
    let boxv = Box::new(Orientation::Vertical, 6);
    let lbl = Label::new(Some("Type the name of a program, and Windows will run it for you."));
    lbl.set_xalign(0.0);
    boxv.append(&lbl);
    let entry = Entry::new();
    boxv.append(&entry);
    // Run with NVIDIA GPU checkbox — only when nvidia-smi exists.
    let nvidia_cb = CheckButton::with_label(open31_common::MENU_LABEL);
    if open31_common::available() {
        boxv.append(&nvidia_cb);
    }
    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.append(&boxv);
    entry.grab_focus();

    let dlg2 = dlg.clone();
    let e2 = entry.clone();
    let nv2 = nvidia_cb.clone();
    entry.connect_activate(move |_| {
        let cmd = e2.text().trim().to_string();
        if !cmd.is_empty() {
            let cmd = if nv2.is_active() {
                open31_common::wrap_command(&cmd)
            } else {
                cmd
            };
            open31_common::launch_external(&cmd);
        }
        dlg2.destroy();
    });
    let e3 = entry.clone();
    let nv3 = nvidia_cb.clone();
    dlg.connect_response(move |d, r| {
        if r == ResponseType::Ok {
            let cmd = e3.text().trim().to_string();
            if !cmd.is_empty() {
                let cmd = if nv3.is_active() {
                    open31_common::wrap_command(&cmd)
                } else {
                    cmd
                };
                open31_common::launch_external(&cmd);
            }
        }
        d.destroy();
    });
    dlg.show();
}

// ---------------------------------------------------------------------------
// Exit Windows / Log Off
// ---------------------------------------------------------------------------

fn shutdown_dialog() {
    let win = main_window();
    open31_common::play_sound(open31_common::DING);
    let dlg = Dialog::builder().title("Exit Windows").modal(true);
    let dlg = if let Some(w) = &win {
        dlg.transient_for(w)
    } else {
        dlg
    };
    let dlg = dlg.build();
    dlg.add_button("Cancel", ResponseType::Cancel);
    dlg.add_button("OK", ResponseType::Ok);
    let content = dlg.content_area();
    let boxv = Box::new(Orientation::Vertical, 6);
    let lbl = Label::new(Some("This will end your Windows session."));
    lbl.set_xalign(0.0);
    boxv.append(&lbl);
    let radio_shutdown = CheckButton::with_label("Shut down the computer");
    radio_shutdown.set_active(true);
    let radio_logoff = CheckButton::with_label("Log off");
    radio_logoff.set_group(Some(&radio_shutdown));
    boxv.append(&radio_shutdown);
    boxv.append(&radio_logoff);
    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.append(&boxv);
    dlg.connect_response(move |d, r| {
        if r == ResponseType::Ok {
            if radio_logoff.is_active() {
                do_logoff();
            } else {
                do_shutdown();
            }
        }
        d.destroy();
    });
    dlg.show();
}

fn logoff_dialog() {
    let win = main_window();
    open31_common::play_sound(open31_common::DING);
    let dlg = Dialog::builder().title("Log Off").modal(true);
    let dlg = if let Some(w) = &win {
        dlg.transient_for(w)
    } else {
        dlg
    };
    let dlg = dlg.build();
    dlg.add_button("Cancel", ResponseType::Cancel);
    dlg.add_button("Log Off", ResponseType::Ok);
    let content = dlg.content_area();
    let boxv = Box::new(Orientation::Vertical, 6);
    let lbl = Label::new(Some(
        "This will end your Open31 session and return you\nto the display manager.",
    ));
    lbl.set_xalign(0.0);
    boxv.append(&lbl);
    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.append(&boxv);
    dlg.connect_response(move |d, r| {
        if r == ResponseType::Ok {
            do_logoff();
        }
        d.destroy();
    });
    dlg.show();
}

fn do_shutdown() {
    open31_common::announce("Shutting down Open31");
    open31_common::play_sound(open31_common::SHUTDOWN);
    let app = Application::default();
    glib::timeout_add_local_once(std::time::Duration::from_millis(900), move || {
        app.quit();
    });
}

fn do_logoff() {
    open31_common::announce("Logging off");
    open31_common::play_sound(open31_common::SHUTDOWN);
    let app = Application::default();
    glib::timeout_add_local_once(std::time::Duration::from_millis(900), move || {
        app.quit();
    });
}

// ---------------------------------------------------------------------------
// Desktop right-click menu
// ---------------------------------------------------------------------------

fn open_desktop_menu(rel: &gtk4::Widget, x: f64, y: f64) {
    let menu = gio::Menu::new();
    menu.append(Some("Open Control Panel…"), Some("app.control-panel"));
    menu.append(Some("Network Settings…"), Some("app.network-panel"));
    let s = gio::Menu::new();
    s.append(Some("Cycle Keyboard Layout"), Some("app.kbd-cycle"));
    menu.append_section(None, &s);
    let t = gio::Menu::new();
    t.append(Some("About Open31…"), Some("app.about"));
    t.append(Some("Log Off…"), Some("app.logoff"));
    t.append(Some("Shut Down…"), Some("app.exit-windows"));
    menu.append_section(None, &t);
    let pop = PopoverMenu::from_model(Some(&menu));
    pop.set_has_arrow(false);
    let rect = gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1);
    pop.set_pointing_to(Some(&rect));
    pop.set_parent(rel);
    pop.popup();
    pop.connect_closed(move |p| p.unparent());
}

// ---------------------------------------------------------------------------
// File → New… (the classic "New Program Object" dialog)
// ---------------------------------------------------------------------------

fn new_item_dialog() {
    let win = main_window();
    open31_common::play_sound(open31_common::DING);
    let dlg = Dialog::builder().title("New Program Object").modal(true);
    let dlg = if let Some(w) = &win {
        dlg.transient_for(w)
    } else {
        dlg
    };
    let dlg = dlg.build();
    dlg.add_button("Cancel", ResponseType::Cancel);
    dlg.add_button("OK", ResponseType::Ok);

    let content = dlg.content_area();
    let boxv = Box::new(Orientation::Vertical, 6);

    let lbl = Label::new(Some(
        "Create a new program item. The shortcut is saved\nas a .desktop file in your Applications folder.",
    ));
    lbl.set_xalign(0.0);
    boxv.append(&lbl);

    let radio_item = CheckButton::with_label("Program Item");
    radio_item.set_active(true);
    let radio_group = CheckButton::with_label("Group");
    radio_group.set_group(Some(&radio_item));
    boxv.append(&radio_item);
    boxv.append(&radio_group);

    let name_lbl = Label::new(Some("Description:"));
    name_lbl.set_xalign(0.0);
    let name = Entry::new();
    let cmd_lbl = Label::new(Some("Command line:"));
    cmd_lbl.set_xalign(0.0);
    let cmd = Entry::new();
    boxv.append(&name_lbl);
    boxv.append(&name);
    boxv.append(&cmd_lbl);
    boxv.append(&cmd);

    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.append(&boxv);

    let n2 = name.clone();
    let c2 = cmd.clone();
    name.connect_activate(move |_| {
        c2.grab_focus();
        let _ = &n2;
    });

    let n3 = name.clone();
    let c3 = cmd.clone();
    let r3 = radio_group.clone();
    dlg.connect_response(move |d, r| {
        if r == ResponseType::Ok {
            if r3.is_active() {
                open31_common::play_sound(open31_common::DING);
                groups::shell_message(
                    "Program groups are built into this build of Open31.\nOnly Program Items can be created.",
                );
            } else {
                match open31_common::create_desktop_file(&n3.text(), &c3.text()) {
                    Ok(path) => {
                        println!("[open31] shortcut written: {}", path.display());
                        open31_common::announce(&format!("Shortcut {} created", n3.text()));
                        groups::refresh_desktop_shortcuts_group();
                    }
                    Err(e) => {
                        open31_common::play_sound(open31_common::DING);
                        groups::shell_message(&format!("Cannot create shortcut.\n{e}"));
                    }
                }
            }
        }
        d.destroy();
    });
    dlg.show();
}

// ---------------------------------------------------------------------------
// About
// ---------------------------------------------------------------------------

fn about_dialog() {
    if let Some(win) = main_window() {
        let dlg = MessageDialog::new(
            Some(&win),
            DialogFlags::MODAL,
            MessageType::Info,
            ButtonsType::Ok,
            "Open31 1.1.0\n\nA Windows 3.1-style desktop for Linux, rewritten from\nscratch as a clean-room project. Every built-in program\nis its own binary (File Manager, Control Panel, MS-DOS\nPrompt, Notepad, Clock, Calculator, Cardfile, Write);\nmarco (MATE) is the window manager — Open31 starts it\nitself and refuses to run inside another desktop.\n\nNotifications: Open31 serves org.freedesktop.Notifications.\nEvery notification lands in the Notifications group of the\nProgram Manager, pops up as a Win 3.1-style toast in the\nbottom-right corner, and Orca reads it aloud — unless Do\nNot Disturb is on (critical notifications still pass).\n\nKeyboard model: Ctrl+Tab and Page Down / Page Up switch\nbetween the Program Manager groups — plain Tab stays\ninside the current group. Ctrl+Esc opens the Task List,\nCtrl stops screen-reader speech, Win+Space cycles the\nkeyboard layout, Win+Alt+S toggles Orca.\n\nThe LINUX-prefixed groups are built from the Categories\nfield of every installed .desktop launcher. Run with\nNVIDIA GPU is available whenever nvidia-smi is present.",
        );
        dlg.set_title(Some("About Open31"));
        dlg.connect_response(|d, _r| d.destroy());
        dlg.show();
    }
}
