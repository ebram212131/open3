//! XDG `.desktop` shortcut integration.
//!
//!   1. The **Desktop Shortcuts** program group shows every visible
//!      `.desktop` launcher on the machine (user + GNOME / KDE / MATE /
//!      XFCE / Flatpak system dirs), deduplicated by desktop-file id with
//!      user dirs winning.
//!   2. Shortcuts **created inside Open31 are themselves `.desktop`
//!      files** (`~/.local/share/applications/open31-*.desktop`) so every
//!      desktop environment sees them too.
//!   3. `Categories=` powers the LINUX-prefixed Program Manager groups
//!      (see `open31/src/groups.rs`).
//!
//! Exec field codes (`%f %F %u %U %i %c %k …`) are stripped on launch.

use std::collections::HashSet;
use std::path::PathBuf;

/// One parsed launcher from a `.desktop` file.
#[derive(Clone, Debug)]
pub struct DesktopEntry {
    /// Display name (`Name=`), falls back to the file stem.
    pub name: String,
    /// Command line (`Exec=`) with field codes stripped.
    pub exec: String,
    /// `Icon=` as written (may be empty).
    pub icon: String,
    /// Absolute path of the `.desktop` file.
    pub path: PathBuf,
    /// Desktop-file id (file name), used for de-duplication.
    pub id: String,
    /// `Categories=` values (lowercased, split on `;`).
    pub categories: Vec<String>,
}

/// `$XDG_DATA_HOME` (default `~/.local/share`).
fn xdg_data_home() -> PathBuf {
    match std::env::var("XDG_DATA_HOME") {
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => PathBuf::from(format!(
            "{}/.local/share",
            std::env::var("HOME").unwrap_or_default()
        )),
    }
}

/// Where Open31 writes shortcuts created by its "New Program Item" dialog.
pub fn user_applications_dir() -> PathBuf {
    xdg_data_home().join("applications")
}

/// All `.desktop` source directories, highest priority first.
pub fn application_dirs() -> Vec<PathBuf> {
    let home_share = xdg_data_home();
    let mut v = vec![
        home_share.join("applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/share/applications/kde4"),
        PathBuf::from("/usr/share/mate/applications"),
        PathBuf::from("/usr/share/gnome/applications"),
        PathBuf::from("/usr/share/applnk"),
        home_share.join("flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
    ];
    if let Ok(extra) = std::env::var("XDG_DATA_DIRS") {
        for d in extra.split(':') {
            if !d.is_empty() {
                v.push(PathBuf::from(d).join("applications"));
            }
        }
    }
    v
}

/// Parse one `.desktop` file. Returns `None` for non-launcher entries
/// (`Type != Application`, `NoDisplay=true`, `Hidden=true`, missing
/// `TryExec` binary) — the same hiding rule the other desktops apply.
fn parse_desktop_file(path: &std::path::Path) -> Option<DesktopEntry> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut name = String::new();
    let mut exec = String::new();
    let mut icon = String::new();
    let mut try_exec = String::new();
    let mut categories: Vec<String> = Vec::new();
    let mut in_entry = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            match k.trim() {
                "Name" => {
                    if name.is_empty() {
                        name = v.to_string();
                    }
                }
                "Exec" => exec = v.to_string(),
                "Icon" => icon = v.to_string(),
                "TryExec" => try_exec = v.to_string(),
                "Categories" => {
                    categories = v
                        .split(';')
                        .map(|c| c.trim().to_ascii_lowercase())
                        .filter(|c| !c.is_empty())
                        .collect();
                }
                "Type" => {
                    if !v.eq_ignore_ascii_case("application") {
                        return None;
                    }
                }
                "NoDisplay" | "Hidden" => {
                    if v.eq_ignore_ascii_case("true") || v == "1" {
                        return None;
                    }
                }
                _ => {}
            }
        }
    }
    if exec.is_empty() {
        return None;
    }
    if !try_exec.is_empty() && !command_exists(&try_exec) {
        return None;
    }
    let id = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if name.is_empty() {
        name = id
            .strip_suffix(".desktop")
            .unwrap_or(&id)
            .replace('-', " ");
    }
    Some(DesktopEntry {
        name,
        exec: strip_field_codes(&exec),
        icon,
        path: path.to_path_buf(),
        id,
        categories,
    })
}

/// Remove freedesktop Exec field codes; `%%` becomes a literal `%`.
pub fn strip_field_codes(exec: &str) -> String {
    let mut out = String::with_capacity(exec.len());
    let chars: Vec<char> = exec.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' && i + 1 < chars.len() {
            let c = chars[i + 1];
            if c == '%' {
                out.push('%');
            }
            i += 2;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out.trim().to_string()
}

/// Collect every visible launcher, deduplicated by desktop-file id, sorted
/// by name.
pub fn collect_entries() -> Vec<DesktopEntry> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut v: Vec<DesktopEntry> = Vec::new();
    for dir in application_dirs() {
        let rd = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => continue,
        };
        let mut files: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().map(|e| e == "desktop").unwrap_or(false))
            .collect();
        files.sort();
        for p in files {
            let id = p
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if id.is_empty() || !seen.insert(id) {
                continue;
            }
            if let Some(entry) = parse_desktop_file(&p) {
                v.push(entry);
            }
        }
    }
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    v
}

/// Create a new shortcut as a real `.desktop` file in
/// `~/.local/share/applications/open31-<slug>.desktop`.
pub fn create_desktop_file(name: &str, command: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    let command = command.trim();
    if name.is_empty() || command.is_empty() {
        return Err("Name and command must not be empty.".to_string());
    }
    let slug: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "shortcut" } else { slug };
    let mut path = user_applications_dir().join(format!("open31-{slug}.desktop"));
    let mut n = 1;
    while path.exists() {
        n += 1;
        path = user_applications_dir().join(format!("open31-{slug}-{n}.desktop"));
    }
    let body = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={}\n\
         Exec={}\n\
         Icon=application-x-executable\n\
         Categories=Utility;\n\
         X-Open31-Created=true\n\
         Terminal=false\n",
        name, command
    );
    std::fs::create_dir_all(user_applications_dir())
        .map_err(|e| format!("cannot create {}: {e}", user_applications_dir().display()))?;
    std::fs::write(&path, body).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(path)
}

fn command_exists(bin: &str) -> bool {
    std::process::Command::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
