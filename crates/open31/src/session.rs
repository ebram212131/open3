//! Session management for Open31 v1.1: **open31 starts the marco session
//! itself** (project-owner request: "خود سشن مرکو رو استارت کنه").
//!
//! Rules:
//!   * Open31 is its own desktop session. When no window manager is
//!     running yet (launched from a display manager, `startx` or `xinit`)
//!     it STARTS marco itself, waits until marco manages the screen and
//!     keeps track of the child so it is terminated when the shell exits.
//!   * When Open31 is started INSIDE an existing desktop session — a
//!     foreign window manager is already running, or a foreign
//!     XDG_CURRENT_DESKTOP wraps us — it refuses to run with an error
//!     dialog and exit code 1. Two desktop shells must never fight over
//!     one screen.
//!   * When marco is already running (our own session, re-start of the
//!     shell) everything just works.
//!   * No X display at all (e.g. a Wayland-only session) is also a fatal
//!     error — Open31 is an X11 desktop.

use gtk4::prelude::*;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The WM we start and expect (marco, MATE).
const WM_BIN: &str = "marco";
/// How long we wait for marco to take over the screen.
const WM_STARTUP_TIMEOUT: Duration = Duration::from_secs(15);
/// Poll interval while waiting for the WM.
const WM_POLL: Duration = Duration::from_millis(150);

static MARCO_CHILD: Mutex<Option<Child>> = Mutex::new(None);
static FATAL: AtomicBool = AtomicBool::new(false);

/// Did the shell abort with a fatal session error? (exit code 1)
pub fn was_fatal() -> bool {
    FATAL.load(Ordering::Relaxed)
}

/// The outcome of the startup session check.
#[derive(Debug)]
pub enum SessionState {
    /// marco was already running (or was just started by us) — proceed.
    Ok,
    /// A fatal problem: `show_fatal` already queued the dialog; the
    /// caller must stop building the shell.
    Fatal,
}

/// Is `name` our own window manager? marco identifies as "Marco".
fn is_marco(name: &str) -> bool {
    name.to_ascii_lowercase().contains("marco")
}

/// What does $XDG_CURRENT_DESKTOP say — None inside our own / no session,
/// Some("GNOME") / Some("MATE") / … inside a foreign desktop.
fn foreign_desktop() -> Option<String> {
    let xcd = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let xcd = xcd.trim().to_ascii_lowercase();
    if xcd.is_empty() || xcd == "open31" {
        return None;
    }
    Some(xcd)
}

/// The one call from main(): start marco when needed, refuse to run
/// inside another desktop. Returns `SessionState::Fatal` after queuing
/// the classic error dialog (sound included — CHORD is the critical stop
/// sound of Win 3.1).
pub fn ensure(app: &gtk4::Application) -> SessionState {
    // ---- 1. an X display must exist -------------------------------------
    if x11rb::rust_connection::RustConnection::connect(None).is_err() {
        show_fatal(
            app,
            "Open31 — Session Error",
            "Open31 could not open an X display.\n\n\
             Open31 is an X11 desktop. Log out and select the Open31\n\
             session in your display manager, or start it from a text\n\
             console with:\n     startx /usr/bin/open31-session\n\n\
             (Running Open31 inside a Wayland session is not supported.)",
        );
        return SessionState::Fatal;
    }

    // ---- 2. a foreign desktop must never be hijacked --------------------
    if let Some(desktop) = foreign_desktop() {
        let wm = crate::net::wm_name().unwrap_or_default();
        show_fatal(
            app,
            "Open31 — Session Error",
            &format!(
                "Open31 must run as its own desktop session.\n\n\
                 It was started inside the {desktop} desktop{}.\
                 Close this window, log out and pick the Open31\n\
                 session in your display manager instead.",
                if wm.is_empty() {
                    String::new()
                } else {
                    format!(" (window manager: {})", wm)
                }
            ),
        );
        return SessionState::Fatal;
    }

    // ---- 3. window-manager state ----------------------------------------
    match crate::net::wm_name() {
        Some(name) if is_marco(&name) => SessionState::Ok,
        Some(name) => {
            let name = if name.is_empty() {
                "an unnamed window manager".to_string()
            } else {
                name
            };
            show_fatal(
                app,
                "Open31 — Session Error",
                &format!(
                    "Open31 must run as its own desktop session.\n\n\
                     Another window manager ({name}) is already managing\n\
                     your display, so Open31 was started inside an\n\
                     existing desktop. Close this window, log out and pick\n\
                     the Open31 session in your display manager instead."
                ),
            );
            SessionState::Fatal
        }
        None => start_marco(app),
    }
}

/// No WM is running — this is our session to own: start marco and wait
/// until it manages the screen. `marco` is found through $PATH.
fn start_marco(app: &gtk4::Application) -> SessionState {
    if !open31_common::command_exists(WM_BIN) {
        show_fatal(
            app,
            "Open31 — Session Error",
            "The marco window manager is required, but it is not\n\
             installed on this computer.\n\n\
             Install it with your package manager:\n\
               Debian / Ubuntu:  sudo apt install marco\n\
               Fedora:           sudo dnf install marco\n\
               Arch:             sudo pacman -S marco\n\n\
             Then start the Open31 session again.",
        );
        return SessionState::Fatal;
    }

    println!("[open31-session] no window manager running — starting marco…");
    let mut cmd = Command::new(WM_BIN);
    cmd.arg("--replace");
    // Spawned from the AppImage, marco must use the SYSTEM libraries —
    // not the GTK runtime bundled for our own binaries. AppRun marks
    // the bundle with OPEN31_APPIMAGE=1.
    if std::env::var_os("OPEN31_APPIMAGE").is_some() {
        for var in [
            "LD_LIBRARY_PATH",
            "GIO_MODULE_DIR",
            "GTK_PATH",
            "GTK_EXE_PREFIX",
            "GDK_PIXBUF_MODULE_FILE",
        ] {
            cmd.env_remove(var);
        }
    }
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            show_fatal(
                app,
                "Open31 — Session Error",
                &format!("Could not start the marco window manager.\n\n{e}"),
            );
            return SessionState::Fatal;
        }
    };
    let pid = child.id();
    *MARCO_CHILD.lock().unwrap() = Some(child);

    // Wait until a WM appears on screen (and it really is marco).
    let deadline = Instant::now() + WM_STARTUP_TIMEOUT;
    while Instant::now() < deadline {
        // marco died while starting up?
        if let Some(c) = MARCO_CHILD.lock().unwrap().as_mut() {
            if matches!(c.try_wait(), Ok(Some(_))) {
                *MARCO_CHILD.lock().unwrap() = None;
                show_fatal(
                    app,
                    "Open31 — Session Error",
                    "The marco window manager exited while starting.\n\n\
                     Check the session log for details (running marco by\n\
                     hand usually shows the reason).",
                );
                return SessionState::Fatal;
            }
        }
        match crate::net::wm_name() {
            Some(name) if is_marco(&name) => {
                println!("[open31-session] marco is managing the screen (pid {pid})");
                return SessionState::Ok;
            }
            Some(_) => {
                // Someone else took over the screen before marco did.
                show_fatal(
                    app,
                    "Open31 — Session Error",
                    "Another window manager took over the display while\n\
                     Open31 was starting marco. Close this window and log\n\
                     out, then pick the Open31 session again.",
                );
                return SessionState::Fatal;
            }
            None => std::thread::sleep(WM_POLL),
        }
    }

    show_fatal(
        app,
        "Open31 — Session Error",
        "marco did not take over the screen in time.\n\n\
         Close this window and try to start the Open31 session again.",
    );
    SessionState::Fatal
}

/// Terminate a marco child we started. Called from the application
/// shutdown handler — never when marco was already running before us.
pub fn shutdown() {
    if let Some(mut c) = MARCO_CHILD.lock().unwrap().take() {
        let pid = c.id();
        println!("[open31-session] stopping marco (pid {pid})");
        let _ = Command::new("kill").arg(pid.to_string()).status();
        let _ = c.wait();
    }
}

/// The fatal-error path: the Win 3.1 critical stop sound and a real
/// Win 3.1-styled Open31 window with the error (Orca reads the focused
/// window); OK ends the shell with exit code 1.
fn show_fatal(app: &gtk4::Application, title: &str, text: &str) {
    FATAL.store(true, Ordering::Relaxed);
    open31_common::play_sound(open31_common::CHORD);

    let aw = open31_common::chrome::AppWindow::new(app, title, 420, 190);
    aw.window.set_resizable(false);
    aw.window.set_size_request(420, 170);

    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
    vbox.set_margin_top(12);
    vbox.set_margin_bottom(10);
    vbox.set_margin_start(12);
    vbox.set_margin_end(12);
    let lbl = gtk4::Label::new(Some(text));
    lbl.set_xalign(0.0);
    lbl.set_valign(gtk4::Align::Start);
    lbl.set_wrap(true);
    lbl.set_width_chars(46);
    vbox.append(&lbl);
    let btnrow = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    btnrow.set_halign(gtk4::Align::End);
    let ok = gtk4::Button::with_label("OK");
    ok.add_css_class("btn31");
    ok.set_margin_top(4);
    btnrow.append(&ok);
    vbox.append(&btnrow);
    aw.content.append(&vbox);

    {
        let app2 = app.clone();
        ok.connect_clicked(move |_| {
            app2.quit();
        });
    }
    aw.window.connect_close_request(|w| {
        w.destroy();
        gtk4::glib::Propagation::Proceed
    });

    // Orca reads the focused window — this window IS the whole story.
    aw.show();
    println!("[open31-session] fatal session error: {title}");
}
