//! Accessibility support: Orca screen-reader toggle (Win+Alt+S), persistent
//! from the Control Panel, with AT-SPI labels and live announcements.

use gtk4::prelude::*;
use gtk4::prelude::AccessibleExtManual;
use gtk4::AccessibleRole;
use std::cell::{Cell, RefCell};

thread_local! {
    static STATE: RefCell<A11yState> = RefCell::new(A11yState::default());
    /// v0.4.2: set by the Ctrl key (speech interrupt). The next announce()
    /// — the tail of a queue that was already speaking — is dropped.
    static INTERRUPTED: Cell<bool> = Cell::new(false);
}

struct A11yState {
    enabled: bool,
    announce: Option<gtk4::Label>,
}

impl Default for A11yState {
    fn default() -> Self {
        Self {
            enabled: crate::settings::get().screen_reader,
            announce: None,
        }
    }
}

/// Register the live-region label used for spoken announcements.
pub fn init(announce_label: &gtk4::Label) {
    announce_label.set_accessible_role(AccessibleRole::Alert);
    STATE.with(|s| s.borrow_mut().announce = Some(announce_label.clone()));
}

pub fn is_enabled() -> bool {
    STATE.with(|s| s.borrow().enabled)
}

/// Set an AT-SPI accessible label on any widget.
pub fn set_label<W: IsA<gtk4::Accessible>>(w: &W, text: &str) {
    w.update_property(&[gtk4::accessible::Property::Label(text)]);
}

fn find_orca() -> bool {
    // v0.4.3: some systems ship without `which`; use sh + `command -v`.
    std::process::Command::new("sh")
        .arg("-c")
        .arg("command -v orca >/dev/null 2>&1")
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// v0.4.3 (project-owner request): start Orca exactly like the shell
/// command **`orca --replace &`** — detached through `sh`, stdio to
/// /dev/null, NOT a tracked child of open31. The old code spawned
/// `orca --replace` directly and kept the Child handle, which is what
/// broke Orca on the project owner's machine (Orca never came up).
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

/// Stop a running Orca: `orca --quit` asks the live instance to exit;
/// pkill is the fallback for builds without --quit.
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

/// Toggle screen-reader mode. Persisted; announces the new state.
pub fn set_enabled(on: bool) {
    crate::settings::with_mut(|s| s.screen_reader = on);
    let mut orca_started = false;
    if on {
        // v0.4: make sure GTK's AT-SPI backend is never disabled (some
        // environments export NO_AT_BRIDGE=1) before starting Orca.
        std::env::remove_var("NO_AT_BRIDGE");
        orca_started = find_orca() && start_orca();
    } else {
        stop_orca();
    }
    STATE.with(|s| s.borrow_mut().enabled = on);
    // restyle every open window
    if let Some(list) = crate::shell::window_list() {
        for w in list {
            if on {
                w.root.add_css_class("a11y-mode");
            } else {
                w.root.remove_css_class("a11y-mode");
            }
        }
    }
    if on {
        announce(if orca_started {
            "Screen reader mode enabled. Orca started."
        } else {
            "Screen reader mode enabled. Orca is not installed; in-app accessibility is active."
        });
    } else {
        announce("Screen reader mode disabled.");
    }
}

pub fn toggle() {
    let on = !is_enabled();
    set_enabled(on);
}

/// Apply the persisted screen-reader setting at startup (auto-enable).
pub fn apply_saved() {
    let on = crate::settings::get().screen_reader;
    STATE.with(|s| s.borrow_mut().enabled = on);
    if on {
        std::env::remove_var("NO_AT_BRIDGE");
        if find_orca() {
            start_orca();
        }
        if let Some(list) = crate::shell::window_list() {
            for w in list {
                w.root.add_css_class("a11y-mode");
            }
        }
    }
}

/// v0.4.2 (project-owner request): the Ctrl key cuts off speech.
///
/// Orca itself stops the current utterance on any key press; this clears
/// the live region text (so nothing queued at AT-SPI is left to read) and
/// arms a one-shot suppression so the stale follow-up announcement is
/// dropped as well. Bound to every Ctrl-modified key press at the window
/// level — the key is never consumed, Ctrl+C / Ctrl+X still work.
pub fn interrupt() {
    INTERRUPTED.with(|c| c.set(true));
    STATE.with(|s| {
        if let Some(l) = &s.borrow().announce {
            l.set_text("");
        }
    });
    println!("[open31-a11y] speech interrupted (Ctrl)");
}

pub fn announce(text: &str) {
    // Ctrl was just pressed: drop the stale follow-up announcement
    if INTERRUPTED.with(|c| c.replace(false)) {
        println!("[open31-a11y] dropped after Ctrl interrupt: {text}");
        return;
    }
    STATE.with(|s| {
        if let Some(l) = &s.borrow().announce {
            l.set_text(text);
        }
    });
    println!("[open31-a11y] {text}");
}

/// v0.4.3 (Window-Eyes REA evidence): key-label announcements — the real
/// Windows 3.1 screen reader's Key Label Dictionary (KEYLAB.KEY) speaks
/// "copied to clipboard" / "cut to clipboard" / "pasted from clipboard"
/// right after Ctrl+C / Ctrl+X / Ctrl+V. Those presses run through our
/// Ctrl interrupt first, so this path re-arms the live region instead of
/// being dropped by it.
pub fn announce_after_interrupt(text: &str) {
    INTERRUPTED.with(|c| c.set(false));
    announce(text);
}
