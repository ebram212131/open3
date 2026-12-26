//! Accessibility: the Orca live region + speech interrupt + Orca toggle.
//!
//! v1.0.0 policy (project-owner decision, "لیبلای دیفالت — اورکا را گیجش
//! نکن"): **default labels only**. This module carries no labelling API
//! any more — widgets are exposed to AT-SPI exactly as GTK builds them,
//! with their visible text. The only two things kept here:
//!
//!   1. the live region (`init` / `announce` / `interrupt`) for events
//!      that have no focus feedback (network change, layout switch,
//!      screen reader on/off, external command failure, file saved, …);
//!   2. the Orca toggle (started detached as `orca --replace &`).

use gtk4::prelude::*;
use gtk4::AccessibleRole;
use std::cell::{Cell, RefCell};
use std::sync::Mutex;

thread_local! {
    static ANNOUNCE: RefCell<Option<gtk4::Label>> = RefCell::new(None);
    /// Set by the Ctrl key (speech interrupt): the next announce() — the
    /// tail of a queue that was already speaking — is dropped.
    static INTERRUPTED: Cell<bool> = Cell::new(false);
}

/// Whether the screen reader is enabled in this process (persisted).
static ENABLED: Mutex<bool> = Mutex::new(false);

/// Register the live-region label used for spoken announcements. Called
/// automatically by the chrome when a window is created.
pub fn init_live_region(announce_label: &gtk4::Label) {
    announce_label.set_accessible_role(AccessibleRole::Alert);
    ANNOUNCE.with(|s| *s.borrow_mut() = Some(announce_label.clone()));
}

/// Is a live region attached in this process?
pub fn live_region_ready() -> bool {
    ANNOUNCE.with(|s| s.borrow().is_some())
}

pub fn is_enabled() -> bool {
    *ENABLED.lock().unwrap()
}

fn find_orca() -> bool {
    // `command -v` via sh — `which` is missing on some systems.
    std::process::Command::new("sh")
        .arg("-c")
        .arg("command -v orca >/dev/null 2>&1")
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Start Orca exactly like the shell command `orca --replace &` — detached
/// through sh, stdio to /dev/null, NOT a tracked child process.
fn start_orca() -> bool {
    use std::process::Stdio;
    std::process::Command::new("sh")
        .arg("-c")
        .arg("orca --replace >/dev/null 2>&1 &")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

/// Stop a running Orca: `orca --quit`, pkill fallback.
fn stop_orca() {
    use std::process::Stdio;
    let _ = std::process::Command::new("sh")
        .arg("-c")
        .arg("orca --quit >/dev/null 2>&1; pkill -f /usr/bin/orca >/dev/null 2>&1; true")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Toggle screen-reader mode (persisted).
pub fn set_enabled(on: bool) {
    crate::settings::with_mut(|s| s.screen_reader = on);
    *ENABLED.lock().unwrap() = on;
    let mut orca_started = false;
    if on {
        std::env::remove_var("NO_AT_BRIDGE");
        orca_started = find_orca() && start_orca();
    } else {
        stop_orca();
    }
    if on {
        announce(if orca_started {
            "Screen reader mode enabled. Orca started."
        } else {
            "Screen reader mode enabled. Orca is not installed."
        });
    } else {
        announce("Screen reader mode disabled.");
    }
}

pub fn toggle() {
    set_enabled(!is_enabled());
}

/// Apply the persisted screen-reader setting at startup (auto-enable).
pub fn apply_saved() {
    let on = crate::settings::get().screen_reader;
    *ENABLED.lock().unwrap() = on;
    if on {
        std::env::remove_var("NO_AT_BRIDGE");
        if find_orca() {
            start_orca();
        }
    }
}

/// The Ctrl key cuts off speech (project-owner request): clears the live
/// region and drops the one stale follow-up announcement. Bound to every
/// Ctrl-modified key press at the window capture phase; the key itself is
/// never consumed.
pub fn interrupt() {
    INTERRUPTED.with(|c| c.set(true));
    ANNOUNCE.with(|s| {
        if let Some(l) = &*s.borrow() {
            l.set_text("");
        }
    });
    println!("[open31-a11y] speech interrupted (Ctrl)");
}

pub fn announce(text: &str) {
    // Ctrl was just pressed: drop the stale follow-up announcement.
    if INTERRUPTED.with(|c| c.replace(false)) {
        println!("[open31-a11y] dropped after Ctrl interrupt: {text}");
        return;
    }
    ANNOUNCE.with(|s| {
        if let Some(l) = &*s.borrow() {
            l.set_text(text);
        }
    });
    println!("[open31-a11y] {text}");
}

/// Key-label announcements (the real Win 3.1 screen reader's Key Label
/// Dictionary): re-arm the live region after the Ctrl interrupt instead
/// of being dropped by it.
pub fn announce_after_interrupt(text: &str) {
    INTERRUPTED.with(|c| c.set(false));
    announce(text);
}
