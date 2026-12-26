//! open31-common — shared infrastructure for every Open31 binary.
//!
//! Open31 v1.0.0 is a from-scratch rewrite. Each Windows 3.1 program is its
//! own process and its own top-level window (managed by the external marco
//! window manager), exactly like the retail Win 3.1 binaries: PROGMAN.EXE,
//! WINFILE.EXE, NOTEPAD.EXE, CARDFILE.EXE, CONTROL.EXE, CALC.EXE,
//! CLOCK.EXE, WRITE.EXE, the MS-DOS Prompt.
//!
//! This crate holds what they all share:
//!   * `chrome`   — the Win 3.1 window frame (title bar, sysmenu glyph,
//!                  min/max buttons, Alt+Space menu) for top-level windows
//!                  and the MDI child used inside Program Manager
//!   * `style`    — the Win 3.1 CSS theme (light / dark / high contrast)
//!   * `settings` — `~/.config/open31/settings.ini`
//!   * `a11y`     — the Orca live region, speech interrupt, Orca toggle
//!   * `audio`    — the Win 3.1 sound events (CHIMES/CHORD/DING/…)
//!   * `nvidia`   — "Run with NVIDIA GPU" (PRIME render offload)
//!   * `desktop`  — XDG `.desktop` scanning / creation / Categories
//!   * `fileassoc`— `~/.config/open31/fileassoc.ini` + Open With
//!   * `xkb`      — enumerate the XKB layouts of the system
//!   * `spawn`    — locate and launch the sibling open31-* binaries
//!
//! Accessibility policy (project-owner decision, v1.0.0): **default labels
//! only.** Orca must never be confused by extra AT-SPI noise. Widgets are
//! labelled only when they carry no text of their own, and then the label
//! is exactly their visible text. No decorative, instructional or verbose
//! labels anywhere.

mod a11y;
mod audio;
pub mod chrome;
mod desktop;
mod fileassoc;
mod netstatus;
mod nvidia;
pub mod settings;
mod spawn;
mod xkb;

pub use a11y::*;
pub use audio::*;
pub use desktop::*;
pub use fileassoc::{candidate_apps, config_path, for_path, open_with, show_associations, show_open_with};
pub use netstatus::*;
pub use nvidia::*;
pub use settings::{Scheme, Settings};
pub use spawn::*;
pub use xkb::*;

use std::path::PathBuf;
use std::sync::OnceLock;

static ASSETS: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Locate the shared `assets/` directory (icons + sounds).
///
/// Search order:
///   1. `$OPEN31_ASSETS` (set by AppRun inside the AppImage and by
///      `scripts/env.sh` in a source tree)
///   2. `<exe_dir>/assets`, `<exe_dir>/../assets`, `<exe_dir>/../../assets`
///      — covers `target/release` in a workspace build and the AppDir
///   3. `/usr/share/open31/assets` (system install via install.sh)
///   4. the workspace source tree (dev fallback)
fn resolve_assets() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("OPEN31_ASSETS") {
        let p = PathBuf::from(dir);
        if p.join("icons").is_dir() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in ["assets", "../assets", "../../assets", "../../../assets"] {
                let p = dir.join(cand);
                if p.join("icons").is_dir() {
                    return Some(p);
                }
            }
        }
    }
    let sys = PathBuf::from("/usr/share/open31/assets");
    if sys.join("icons").is_dir() {
        return Some(sys);
    }
    // dev fallback: crates/open31-common/../../assets
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    if dev.join("icons").is_dir() {
        return Some(dev);
    }
    None
}

/// The shared assets directory (panics only when icons are actually
/// requested and nothing was found — the caller shows a plain window then).
pub fn assets_dir() -> PathBuf {
    ASSETS
        .get_or_init(resolve_assets)
        .clone()
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Path of one PNG icon inside `assets/icons`.
pub fn icon_path(name: &str) -> PathBuf {
    assets_dir().join("icons").join(format!("{name}.png"))
}

/// Path of one WAV sound inside `assets/sounds`.
pub fn sound_path(name: &str) -> PathBuf {
    assets_dir().join("sounds").join(name)
}

/// Load the Win 3.1 CSS theme for the current display. Idempotent per
/// process; every binary calls this from `startup`/`activate`.
pub fn load_css() {
    let css = include_str!("style.css");
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(css);
    gtk4::style_context_add_provider_for_display(
        &gtk4::gdk::Display::default().expect("no display — is $DISPLAY/XDG_SESSION_TYPE set?"),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// Apply the persisted colour scheme + text scaling. Call from every
/// binary at startup; the Control Panel Display applet applies live
/// changes to its own windows through `chrome::apply_scheme`.
pub fn apply_scheme_at_startup() {
    let s = settings::get();
    apply_text_scale(s.scale);
    // The dark31/hc31 CSS classes go on each window root; chrome.rs adds
    // them when a window is created (see chrome::apply_scheme_classes).
}

/// Apply UI text scaling (100..=200 %) through gtk-xft-dpi
/// (96 dpi baseline × 1024; 0 = let the toolkit decide).
pub fn apply_text_scale(scale: i32) {
    if let Some(dpy) = gtk4::gdk::Display::default() {
        let settings = gtk4::Settings::for_display(&dpy);
        let dpi = if scale == 100 { 0 } else { (96 * scale / 100) * 1024 };
        settings.set_gtk_xft_dpi(dpi);
    }
}
