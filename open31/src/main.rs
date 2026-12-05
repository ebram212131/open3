//! Open31 — a Windows 3.1-style desktop shell for Linux (Rust + GTK4).
//! Built from real reverse engineering of the Windows 3.11 retail binaries.

mod a11y;
mod apps;
mod audio;
mod file_assoc;
mod kbdlayout;
mod nvidia;
mod progman;
mod settings;
mod shell;
mod shortcuts;
mod systray;
mod winfile;
mod wm;

use gtk4::prelude::*;
use gtk4::*;
use gtk4::glib;
use std::cell::RefCell;

thread_local! {
    static MAIN_WINDOW: RefCell<Option<gtk4::ApplicationWindow>> = RefCell::new(None);
    static DESKTOP_FIXED: RefCell<Option<gtk4::Fixed>> = RefCell::new(None);
}

pub fn main_window() -> Option<gtk4::ApplicationWindow> {
    MAIN_WINDOW.with(|w| w.borrow().clone())
}

pub fn desktop_fixed() -> Option<gtk4::Fixed> {
    DESKTOP_FIXED.with(|f| f.borrow().clone())
}

fn main() {
    // Initialise the keyboard layout module early so the first Win+Space
    // press works without a round-trip to the settings panel.
    kbdlayout::init();

    // Spawn the built-in EWMH window manager in a background thread.
    // Open31 is its own WM: GTK4 needs MapRequest / ConfigureRequest to
    // be granted and the EWMH atoms (_NET_SUPPORTED, _NET_ACTIVE_WINDOW,
    // _NET_CLIENT_LIST) to be set, otherwise top-level windows never
    // appear and xdotool / AT-SPI can't find the focus. This makes the
    // AppImage usable as a real session from GDM/LightDM/SDDM/startx
    // without needing mutter / openbox on the host.
    wm::spawn();

    let app = gtk4::Application::builder()
        .application_id("org.open31.Desktop")
        .build();

    app.connect_startup(|app| {
        load_css();
        // warm the audio output stream so the very first startup chime
        // doesn't have the cold-init delay.
        audio::warm();
        // keyboard: Win+Alt+S toggles the Orca screen reader (persisted)
        app.set_accels_for_action("app.toggle-orca", &["<Super><Alt>s"]);
        app.set_accels_for_action("app.run-dialog", &["<Ctrl>r"]);
        // Win+Space is captured at the window level (see install_shortcut)
        // because GTK's accel parser doesn't like bare Super+Space.
    });

    app.connect_activate(|app| {
        let win = gtk4::ApplicationWindow::builder()
            .application(app)
            .title("Program Manager")
            .default_width(800)
            .default_height(600)
            .build();
        win.add_css_class("main31");
        // Force a minimum size so the WM cannot shrink us to 1x1 when it
        // grants our MapRequest without a ConfigureNotify back.
        win.set_default_size(800, 600);
        win.set_size_request(640, 480);

        // ---- Program Manager shell ----
        let (root_box, _pm) = progman::ProgramManager::build();
        win.set_child(Some(&root_box));

        // remember references for dialogs / launching apps
        let fixed = find_desktop_fixed(&root_box);
        if let Some(f) = &fixed {
            DESKTOP_FIXED.with(|s| *s.borrow_mut() = Some(f.clone()));
            // attach the system tray to the desktop
            systray::attach(f);
        }
        MAIN_WINDOW.with(|s| *s.borrow_mut() = Some(win.clone()));

        // ---- hidden live region for screen-reader announcements ----
        let announce = gtk4::Label::new(None);
        announce.add_css_class("sr-only");
        announce.set_size_request(0, 0);
        root_box.append(&announce);
        a11y::init(&announce);
        a11y::apply_saved();

        // ---- actions ----
        let act_orca = gio::SimpleAction::new("toggle-orca", None);
        act_orca.connect_activate(|_, _| {
            a11y::toggle();
        });
        app.add_action(&act_orca);

        let act_run = gio::SimpleAction::new("run-dialog", None);
        act_run.connect_activate(|_, _| run_dialog());
        app.add_action(&act_run);

        // ---- File→Run Application with NVIDIA GPU (v0.3) ----------------
        // Acts on the program-group icon selected in the Program Manager.
        // Registered ONLY when nvidia-smi is installed (project-owner
        // requirement); starts disabled until a launchable icon is focused
        // (progman::update_focused_cmd drives the enabled state).
        if nvidia::available() {
            let act_run_nv = gio::SimpleAction::new("run-nvidia", None);
            act_run_nv.set_enabled(false);
            act_run_nv.connect_activate(|_, _| progman::run_focused_with_nvidia());
            app.add_action(&act_run_nv);
            progman::set_run_nvidia_action(&act_run_nv);
        }

        // ---- File→New… (v0.3): create a shortcut as a real .desktop file ----
        let act_new = gio::SimpleAction::new("new-item", None);
        act_new.connect_activate(|_, _| progman::new_item_dialog());
        app.add_action(&act_new);

        let act_exit = gio::SimpleAction::new("exit-windows", None);
        act_exit.connect_activate(|_, _| shutdown_dialog());
        app.add_action(&act_exit);

        // ---- Log Off (new in 0.2) ----
        let act_logoff = gio::SimpleAction::new("logoff", None);
        act_logoff.connect_activate(|_, _| logoff_dialog());
        app.add_action(&act_logoff);

        // ---- Control Panel quick-open (tray + right-click) ----
        let act_cp = gio::SimpleAction::new("control-panel", None);
        act_cp.connect_activate(|_, _| {
            let _ = apps::launch(apps::App::ControlPanel, "Control Panel");
        });
        app.add_action(&act_cp);

        // ---- Network panels ----
        let act_net = gio::SimpleAction::new("network-panel", None);
        act_net.connect_activate(|_, _| {
            let _ = apps::launch(apps::App::NetworkSettings, "Network");
        });
        app.add_action(&act_net);
        let act_wifi_c = gio::SimpleAction::new("wifi-connect", None);
        act_wifi_c.connect_activate(|_, _| {
            // Reuse the Network panel as the Wi-Fi picker. No extra speech:
            // the panel opens, gets focus and Orca reads it (verbosity fix).
            let _ = apps::launch(apps::App::NetworkSettings, "Network");
        });
        app.add_action(&act_wifi_c);
        let act_wifi_d = gio::SimpleAction::new("wifi-disconnect", None);
        act_wifi_d.connect_activate(|_, _| {
            // Run the disconnect path: we just spawn nmcli in a worker.
            std::thread::spawn(|| {
                use std::process::Command;
                let o = Command::new("nmcli")
                    .args(["-t", "-f", "ACTIVE,SSID", "dev", "wifi", "list"])
                    .output();
                if let Ok(out) = o {
                    for line in String::from_utf8_lossy(&out.stdout).lines() {
                        let mut it = line.split(':');
                        if it.next() == Some("yes") {
                            if let Some(ssid) = it.next() {
                                let _ = Command::new("nmcli")
                                    .args(["dev", "wifi", "disconnect", ssid])
                                    .status();
                                println!("[open31] disconnected from {}", ssid);
                                return;
                            }
                        }
                    }
                }
                println!("[open31] not connected to Wi-Fi");
            });
            a11y::announce("Disconnecting from Wi-Fi");
        });
        app.add_action(&act_wifi_d);

        // ---- Keyboard layout cycle (Win+Space, also bound from the tray) ----
        let act_kbd = gio::SimpleAction::new("kbd-cycle", None);
        act_kbd.connect_activate(|_, _| {
            kbdlayout::cycle_next();
        });
        app.add_action(&act_kbd);

        let act_cascade = gio::SimpleAction::new("cascade", None);
        act_cascade.connect_activate(|_, _| cascade());
        app.add_action(&act_cascade);

        let act_tile = gio::SimpleAction::new("tile", None);
        act_tile.connect_activate(|_, _| tile());
        app.add_action(&act_tile);

        let act_arrange = gio::SimpleAction::new("arrange-icons", None);
        act_arrange.connect_activate(|_, _| {
            // icon arrangement is automatic; nothing to announce (verbosity fix)
        });
        app.add_action(&act_arrange);

        let act_about = gio::SimpleAction::new("about", None);
        act_about.connect_activate(|_, _| about_dialog());
        app.add_action(&act_about);

        // options (stateful)
        let s = settings::get();
        let mut add_state = |name: &str, val: bool| {
            let act = gio::SimpleAction::new_stateful(name, None, &val.to_variant());
            act.connect_change_state(|a, v| {
                if let Some(v) = v {
                    a.set_state(v);
                    let on = v.get::<bool>().unwrap_or(false);
                    settings::with_mut(|s| match a.name().as_str() {
                        "auto-arrange" => s.auto_arrange = on,
                        "minimize-on-use" => s.save_on_exit = s.save_on_exit && on || on,
                        "save-on-exit" => s.save_on_exit = on,
                        _ => {}
                    });
                    // no announce: Orca reads the check-box state of the
                    // menu item itself (verbosity fix)
                }
            });
            app.add_action(&act);
        };
        add_state("auto-arrange", s.auto_arrange);
        add_state("minimize-on-use", true);
        add_state("save-on-exit", s.save_on_exit);

        // ---- right-click context menu on the desktop (Logout / Shut Down) ----
        if let Some(f) = desktop_fixed() {
            let d: gtk4::Widget = f.clone().upcast();
            let click = GestureClick::new();
            click.set_button(3);
            click.connect_released(move |_g, _n, x, y| {
                open_desktop_menu(&d, x, y);
            });
            f.add_controller(click);
        }

        // ---- Win+Space keyboard layout switch (window-level capture) ----
        kbdlayout::install_shortcut(&win);

        // ---- v0.4 accessibility keys (window-level capture) ----
        // * Alt+Tab / Shift+Alt+Tab cycle the MDI child windows when a host
        //   WM owns the real grab; in the Open31 session wm.rs grabs real
        //   Alt+Tab and this path stays silent.
        // * Ctrl+Esc opens the authentic Windows 3.1 Task List (the blind-
        //   user friendly way to reach any window: arrows choose, Enter
        //   switches, Orca reads every entry).
        {
            let keys = EventControllerKey::new();
            keys.set_propagation_phase(PropagationPhase::Capture);
            keys.connect_key_pressed(move |_, key, _code, mod_| {
                // v0.4.2 (project-owner request): the Ctrl key cuts off
                // speech. Orca stops the current utterance on any key
                // press; here we also flush the live region and drop the
                // stale follow-up announcement. The key is NEVER consumed
                // so Ctrl+C / Ctrl+X / Ctrl+Esc keep working.
                let ctrl = mod_.contains(gtk4::gdk::ModifierType::CONTROL_MASK);
                if ctrl
                    || key.name().map(|n| n.starts_with("Control")).unwrap_or(false)
                {
                    a11y::interrupt();
                }
                // v0.4.3 (Window-Eyes 3.1 REA evidence): the Key Label
                // Dictionary of the real Windows 3.1 screen reader speaks
                // exactly these labels after the clipboard keys
                // (KEYLAB.KEY: "copied to clipboard", "cut to clipboard",
                // "pasted from clipboard").
                if ctrl {
                    match key.name().as_deref() {
                        Some("c") | Some("C") => {
                            a11y::announce_after_interrupt("Copied to clipboard")
                        }
                        Some("x") | Some("X") => {
                            a11y::announce_after_interrupt("Cut to clipboard")
                        }
                        Some("v") | Some("V") => {
                            a11y::announce_after_interrupt("Pasted from clipboard")
                        }
                        _ => {}
                    }
                }
                match key.name().as_deref() {
                    Some("Tab") if mod_.contains(gtk4::gdk::ModifierType::ALT_MASK) => {
                        let back = mod_.contains(gtk4::gdk::ModifierType::SHIFT_MASK);
                        shell::Win31Window::cycle_windows(back);
                        glib::Propagation::Stop
                    }
                    // v0.4.3 (project-owner request): Alt+F4 closes the
                    // ACTIVE window; on Program Manager itself it opens
                    // the classic Exit Windows dialog. Fallback for when
                    // a HOST WM owns the X grab — in the Open31 session
                    // wm.rs grabbed Alt+F4 first and calls the same code.
                    Some("F4") if mod_.contains(gtk4::gdk::ModifierType::ALT_MASK) => {
                        shell::Win31Window::alt_f4();
                        glib::Propagation::Stop
                    }
                    // v0.4.3 (project-owner request): Ctrl+Tab /
                    // Ctrl+Shift+Tab move between the Program Manager
                    // GROUP windows (the real Win 3.1 MDI behaviour).
                    Some("Tab") if mod_.contains(gtk4::gdk::ModifierType::CONTROL_MASK) => {
                        let back = mod_.contains(gtk4::gdk::ModifierType::SHIFT_MASK);
                        progman::cycle_groups(back);
                        glib::Propagation::Stop
                    }
                    Some("Escape") if mod_.contains(gtk4::gdk::ModifierType::CONTROL_MASK) => {
                        shell::Win31Window::task_list();
                        glib::Propagation::Stop
                    }
                    _ => glib::Propagation::Proceed,
                }
            });
            win.add_controller(keys);
        }

        // ---- apply persisted display scheme on startup ----
        apps::display::apply_scheme(s.scheme);
        apps::display::apply_scale(s.scale);

        // ---- window close -> shutdown dialog (authentic "Exit Windows") ----
        win.connect_close_request(|w| {
            shutdown_dialog();
            w.present();
            glib::Propagation::Stop
        });

        // ---- startup sound (CHIMES per Win 3.1 event map) ----
        glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
            audio::play(audio::STARTUP);
            // short one-time orientation message (verbosity fix)
            a11y::announce(
                "Open31 ready. Tab navigates, Enter opens, Ctrl stops speech, Ctrl+Esc lists windows.",
            );
        });

        // ---- v0.4: initial keyboard focus on the first program-group icon
        // so a blind user can start navigating immediately (Orca reads each
        // program item as the arrows move the FlowBox selection).
        glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || {
            if let Some(list) = shell::window_list() {
                if let Some(first) = list.first() {
                    first.focus_first();
                }
            }
        });

        win.present();
    });

    app.run();
}

fn find_desktop_fixed(boxv: &gtk4::Box) -> Option<gtk4::Fixed> {
    for o in boxv.observe_children().snapshot() {
        if let Ok(f) = o.downcast::<gtk4::Fixed>() {
            return Some(f);
        }
    }
    None
}

fn load_css() {
    let css = include_str!("style.css");
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(css);
    gtk4::StyleContext::add_provider_for_display(
        &gtk4::gdk::Display::default().unwrap(),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn run_dialog() {
    let win = main_window();
    let dlg = gtk4::Dialog::builder().title("Run").modal(true);
    let dlg = if let Some(w) = &win { dlg.transient_for(w) } else { dlg };
    let dlg = dlg.build();
    dlg.add_button("Cancel", ResponseType::Cancel);
    dlg.add_button("OK", ResponseType::Ok);
    let content = dlg.content_area();
    let boxv = gtk4::Box::new(Orientation::Vertical, 6);
    let lbl = Label::new(Some("Type the name of a program, and Windows will run it for you."));
    lbl.set_xalign(0.0);
    boxv.append(&lbl);
    let entry = Entry::new();
    a11y::set_label(&entry, "Program to run; type a Linux command");
    boxv.append(&entry);
    // ---- v0.3: "Run with NVIDIA GPU" checkbox, ONLY when nvidia-smi exists
    let nvidia_cb = CheckButton::with_label(crate::nvidia::MENU_LABEL);
    let nvidia_ok = nvidia::available();
    if nvidia_ok {
        a11y::set_label(
            &nvidia_cb,
            "Run with NVIDIA GPU using PRIME render offload",
        );
        // no announce: Orca reads the check-box when it gets focus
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
                nvidia::wrap_command(&cmd)
            } else {
                cmd
            };
            progman::launch_external(&cmd);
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
                    nvidia::wrap_command(&cmd)
                } else {
                    cmd
                };
                progman::launch_external(&cmd);
            }
        }
        d.destroy();
    });
    dlg.show();
}

/// Classic "Exit Windows" dialog — Shut Down / Cancel. Plays DING when
/// opened (matches the Win 3.1 critical-event sound mapping).
fn shutdown_dialog() {
    let win = main_window();
    audio::play(audio::DING);
    let dlg = gtk4::Dialog::builder().title("Exit Windows").modal(true);
    let dlg = if let Some(w) = &win { dlg.transient_for(w) } else { dlg };
    let dlg = dlg.build();
    dlg.add_button("Cancel", ResponseType::Cancel);
    dlg.add_button("OK", ResponseType::Ok);
    let content = dlg.content_area();
    let boxv = gtk4::Box::new(Orientation::Vertical, 6);
    let lbl = Label::new(Some("This will end your Windows session."));
    lbl.set_xalign(0.0);
    boxv.append(&lbl);
    let radio_shutdown = CheckButton::with_label("Shut down the computer");
    radio_shutdown.set_active(true);
    a11y::set_label(&radio_shutdown, "Shut down the computer and exit Open31");
    let radio_logoff = CheckButton::with_label("Log off");
    radio_logoff.set_group(Some(&radio_shutdown));
    a11y::set_label(&radio_logoff, "Log off and end this session");
    boxv.append(&radio_shutdown);
    boxv.append(&radio_logoff);
    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.append(&boxv);
    dlg.connect_response(move |d, r| {
        if r == ResponseType::Ok {
            let logoff = radio_logoff.is_active();
            if logoff {
                do_logoff();
            } else {
                do_shutdown();
            }
        }
        d.destroy();
    });
    dlg.show();
}

/// Log Off dialog — separate from Shut Down (matches the Win 3.1
/// File→Log Off menu item).
fn logoff_dialog() {
    let win = main_window();
    audio::play(audio::DING);
    let dlg = gtk4::Dialog::builder().title("Log Off").modal(true);
    let dlg = if let Some(w) = &win { dlg.transient_for(w) } else { dlg };
    let dlg = dlg.build();
    dlg.add_button("Cancel", ResponseType::Cancel);
    dlg.add_button("Log Off", ResponseType::Ok);
    let content = dlg.content_area();
    let boxv = gtk4::Box::new(Orientation::Vertical, 6);
    let lbl = Label::new(Some("This will end your Open31 session and return you\nto the display manager."));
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
    a11y::announce("Shutting down Open31");
    println!("[open31] SHUTDOWN");
    audio::play(audio::SHUTDOWN);
    let app = gtk4::Application::default().clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(900), move || {
        app.quit();
    });
}

fn do_logoff() {
    a11y::announce("Logging off");
    println!("[open31] LOGOFF");
    audio::play(audio::SHUTDOWN);
    let app = gtk4::Application::default().clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(900), move || {
        app.quit();
    });
}

/// Right-click context menu on the desktop (the MDI teal area).
/// Provides Logout, Shut Down, Control Panel, About — matching the
/// Win 3.1 program-manager right-click behaviour extended with Logout.
fn open_desktop_menu(rel: &gtk4::Widget, x: f64, y: f64) {
    let menu = gio::Menu::new();
    menu.append(Some("Open Control Panel…"), Some("app.control-panel"));
    menu.append(Some("Network Settings…"), Some("app.network-panel"));
    menu.append_section(None, &{
        let s = gio::Menu::new();
        s.append(Some("Cycle Keyboard Layout"), Some("app.kbd-cycle"));
        s
    });
    menu.append_section(None, &{
        let s = gio::Menu::new();
        s.append(Some("About Open31…"), Some("app.about"));
        s.append(Some("Log Off…"), Some("app.logoff"));
        s.append(Some("Shut Down…"), Some("app.exit-windows"));
        s
    });
    let pop = PopoverMenu::from_model(Some(&menu));
    pop.set_has_arrow(false);
    let rect = gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1);
    pop.set_pointing_to(Some(&rect));
    pop.set_parent(rel);
    pop.popup();
    pop.connect_closed(move |p| p.unparent());
}

fn cascade() {
    if let Some(list) = shell::window_list() {
        let mut i = 0;
        for w in list {
            if !w.minimized.get() {
                let off = (i * 24) as f64;
                w.move_to(16.0 + off, 16.0 + off);
                i += 1;
            }
        }
        a11y::announce("Windows cascaded");
    }
}

fn tile() {
    if let Some(list) = shell::window_list() {
        let wins: Vec<_> = list.iter().filter(|w| !w.minimized.get()).cloned().collect();
        let n = wins.len() as f64;
        if n == 0.0 {
            return;
        }
        if let Some(f) = desktop_fixed() {
            let w = f.width() as f64;
            let h = f.height() as f64;
            let cols = (n.sqrt().ceil()) as usize;
            let cw = w / cols as f64;
            let rh = h / ((n as f64 / cols as f64).ceil());
            for (i, win) in wins.iter().enumerate() {
                let cx = (i % cols) as f64 * cw + 2.0;
                let cy = (i / cols) as f64 * rh + 2.0;
                win.move_to(cx, cy);
                win.resize((cw - 6.0).max(150.0) as i32, (rh - 6.0).max(100.0) as i32);
            }
        }
        a11y::announce("Windows tiled");
    }
}

fn about_dialog() {
    if let Some(win) = main_window() {
        let dlg = gtk4::MessageDialog::new(
            Some(&win),
            DialogFlags::MODAL,
            MessageType::Info,
            ButtonsType::Ok,
            "Open31 0.4.4\n\nA Windows 3.1-style desktop for Linux, built from real\nreverse engineering of the Windows 3.11 retail binaries\n(PROGMAN.EXE, WINFILE.EXE, KRNL386.EXE, CARDFILE.EXE,\nWRITE.EXE) using REA, rizin and Ghidra.\n\nRust + GTK4 (gtk4-rs) - sounds and icons extracted\nfrom the original floppy images.\n\nNew in 0.4.4: accessibility round two plus real display\nsettings. Minimize / Maximize / Close are now NOT\nfocusable - the title-bar buttons and the Alt+Space\nsystem-menu items are visual-only, the blind user drives\nthe system menu with the Win 3.1 letters (R = Restore,\nN = Minimize, X = Maximize, C = Close) and Orca announces\nthe menu and the result of every action. Alt+Tab is fixed:\na 180 ms repeat gate stops the runaway cycling, minimized\nwindows are skipped and the groups are OUT of the window\ncycle - Ctrl+Tab / Ctrl+Shift+Tab is now the ONLY way to\nmove between the Program Manager groups (announced).\nOrca reads each program name exactly once. After\nminimizing, focus moves to a remaining window so the\nscreen reader never goes silent. Display settings can now\nREALLY change the screen resolution: the Desktop Area list\nis filled from xrandr and Apply runs\n'xrandr --output <name> --mode <size>' - with UI scaling\nand the colour scheme as before. The LINUX-prefixed\nprogram groups (LINUX GAMES, LINUX OFFICE, LINUX SYSTEM...)\nkeep the full .desktop scan and skip empty groups.\n\nNew in 0.4.3: Alt+F4 closes the active window and on\nProgram Manager it opens the classic Exit Windows\ndialog; Ctrl+Tab / Ctrl+Shift+Tab move between the\nProgram Manager group windows; Alt+Tab / Alt+Shift+Tab\nnow cycle ALL shell windows (groups + programs) in the\nsession; Orca starts exactly like 'orca --replace &' -\ndetached via sh, stdio to /dev/null, not a tracked\nchild process - which fixes Orca not starting on the\nproject owner's machine. Alt+Space opens the classic\nWindows 3.1 system menu of the active window (Restore,\nMinimize, Maximize, Close). The control-menu button is\nnow a real icon for sighted users only (the old equals\nsign glyph confused screen readers) - blind users press\nAlt+Space; no unicode emoji anywhere on the desktop.\nEvery Linux desktop category becomes a LINUX-prefixed\ngroup (Linux Games, Linux Office, Linux System...)\nfilled from a full scan of the installed .desktop\nfiles; empty groups are not created. Orca reads ONLY\nthe program names in the groups. The accessibility\nmodel was cross-checked against the decompiled\nWindow-Eyes 3.1 screen reader (GW Micro) with REA -\nsee docs/windoweyes-rea-report.md.\n\nNew in 0.4.2: the Ctrl key cuts off speech (project\nowner request) - press Ctrl any time to stop the\nscreen reader; screen-reader verbosity fix (Orca\nreads focused widgets, forced announcements cut to\nonly meaningful events); tray items are real buttons\nwith live AT-SPI state; focus moves to a remaining\nwindow when one closes; AppImage is built with the\nappimagetool continuous release. The built-in EWMH\nwindow manager stays - no external WM and no\nspeech-dispatcher dependency.\n\nNew in 0.4: accessibility for blind users - program\nwindows are real AT-SPI dialogs announced by Orca,\nopening a program moves focus into its window,\nnew Windows 3.1 Task List on Ctrl+Esc (Switch To /\nEnd Task / Cascade / Tile), startup focus on the first\nprogram icon, Orca --replace + NO_AT_BRIDGE fix.\n\nNew in 0.3: Desktop Shortcuts group shows the .desktop\nfiles of GNOME/KDE/MATE and friends, new shortcuts are\nsaved as real .desktop files (File - New...), Run dialog\nand File Manager gain Run with NVIDIA GPU (when nvidia-smi\nis present), FUSE 3 AppImage packaging, installer with\ninstall/uninstall/update and automatic user fallback.\n\nNew in 0.2: Display/Keyboard/Mouse/Network panels,\nCardfile (.CRD) + Write (.WRI) ports, system tray\nwith network status, Win+Space layout announcement,\nfile associations + Open With, Linux program groups\n(Internet / Games / Programming / Preferences / Office /\nMultimedia), Desktop Shortcuts group, Log Off menu.",
        );
        dlg.set_title(Some("About Open31"));
        dlg.connect_response(|d, _r| d.destroy());
        dlg.show();
        // no announce: Orca reads the About dialog text (verbosity fix)
    }
}
