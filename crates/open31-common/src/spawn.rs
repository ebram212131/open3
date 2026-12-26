//! Locate and launch the sibling `open31-*` binaries + generic external
//! commands.
//!
//! Every Windows 3.1 program is its own binary (the retail model:
//! PROGMAN.EXE launched WINFILE.EXE, NOTEPAD.EXE…). Program Manager finds
//! a sibling next to its own executable (workspace `target/release`,
//! AppDir `usr/bin`, `$PREFIX/bin`) and falls back to `$PATH`.

use std::path::PathBuf;
use std::process::Command;

/// Directory of the running executable.
pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

/// Find one of the open31 sibling binaries by name (e.g. "open31-winfile").
pub fn find_binary(name: &str) -> Option<PathBuf> {
    // 1) next to our own executable (dev build + AppImage + install dir)
    if let Some(dir) = exe_dir() {
        let cand = dir.join(name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    // 2) $PATH
    if Command::new("which")
        .arg(name)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Some(PathBuf::from(name));
    }
    None
}

/// Launch one of the sibling open31 binaries (e.g. "open31-winfile").
/// Extra args are passed through (used by the Control Panel deep links).
pub fn launch_app(name: &str, args: &[&str], display_name: &str) -> Result<(), String> {
    let bin = find_binary(name).ok_or_else(|| {
        format!(
            "Cannot find {name} next to the Open31 executable.\n\
             It should be in the same directory as open31 (or in $PATH)."
        )
    })?;
    Command::new(bin)
        .args(args)
        .spawn()
        .map(|_| {
            crate::announce(&format!("Starting {display_name}"));
        })
        .map_err(|e| format!("Cannot start {name}: {e}"))
}

/// Launch an arbitrary command line (external Linux program).
pub fn launch_external(cmd: &str) {
    if let Err(e) = gtk4::glib::spawn_command_line_async(cmd) {
        crate::play_sound(crate::DING);
        crate::announce(&format!("Failed to start {cmd}: {e}"));
        eprintln!("[open31] cannot run {cmd}: {e}");
    }
}

/// True when a binary exists in $PATH.
pub fn command_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
