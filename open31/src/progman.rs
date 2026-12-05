//! Program Manager: the MDI desktop shell with program groups and items.
//! The ApplicationWindow hosts a menu bar (Program Manager's own menus) above
//! a teal GtkFixed (the MDI desktop); group windows are Win31Window children.

use gtk4::prelude::*;
use gtk4::*;
use gtk4::glib;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::shell::{icon_path, Win31Window};

// ---------------------------------------------------------------------------
// File→Run with NVIDIA GPU (v0.3, project-owner requirement)
// ---------------------------------------------------------------------------
// The project owner runs apps from **desktop icons**: select an icon in a
// Program Manager group, then File→"Run Application with NVIDIA GPU" — the
// icon's command is launched through NVIDIA PRIME render offload (see
// `nvidia.rs`). The File Manager (winfile.rs) and the Run dialog (main.rs)
// have the same feature; this state tracks the focused group item so the
// Program Manager File menu can act on it.
thread_local! {
    /// Command line of the currently selected launchable (ItemKind::Linux)
    /// icon in any group window; `None` when nothing external is selected.
    static FOCUSED_CMD: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Handle to the `app.run-nvidia` action (registered in main.rs when
    /// `nvidia::available()`); used to enable/disable it on selection change.
    static RUN_NV_ACTION: RefCell<Option<gio::SimpleAction>> = RefCell::new(None);
}

/// Store the `app.run-nvidia` action so selection handlers can enable/disable
/// it. Called from main.rs during action setup (only when nvidia-smi exists).
pub fn set_run_nvidia_action(a: &gio::SimpleAction) {
    RUN_NV_ACTION.with(|s| *s.borrow_mut() = Some(a.clone()));
}

/// Update the focused launchable command and the enabled state of
/// File→Run Application with NVIDIA GPU.
fn update_focused_cmd(cmd: Option<String>) {
    FOCUSED_CMD.with(|c| *c.borrow_mut() = cmd.clone());
    RUN_NV_ACTION.with(|s| {
        if let Some(a) = s.borrow().as_ref() {
            a.set_enabled(cmd.is_some());
        }
    });
}

/// Activate File→Run Application with NVIDIA GPU: launch the focused icon's
/// command wrapped in the PRIME render offload environment.
pub fn run_focused_with_nvidia() {
    let cmd = FOCUSED_CMD.with(|c| c.borrow().clone());
    match cmd {
        Some(cmd) => launch_external(&crate::nvidia::wrap_command(&cmd)),
        None => {
            crate::audio::play(crate::audio::DING);
            shell_message("No program item is selected.\nSelect an icon first, then choose File→Run Application with NVIDIA GPU.");
        }
    }
}

pub struct ItemDef {
    pub title: &'static str,
    pub icon: &'static str,
    pub kind: ItemKind,
}

pub enum ItemKind {
    /// Open31 built-in application
    App(crate::apps::App),
    /// external Linux program (command line)
    Linux(String),
    /// not implemented in this build
    Placeholder(&'static str),
}

pub struct GroupDef {
    pub title: &'static str,
    pub icon: &'static str,
    pub items: Vec<ItemDef>,
}

thread_local! {
    static GLOBAL_PM: RefCell<Option<Rc<ProgramManager>>> = RefCell::new(None);
}

pub fn groups() -> Vec<GroupDef> {
    let mut v = vec![
        GroupDef {
            title: "Main",
            icon: "cabinet",
            items: vec![
                ItemDef { title: "File Manager", icon: "winfile", kind: ItemKind::App(crate::apps::App::FileManager) },
                ItemDef { title: "Control Panel", icon: "control", kind: ItemKind::App(crate::apps::App::ControlPanel) },
                ItemDef { title: "MS-DOS Prompt", icon: "msdos", kind: ItemKind::App(crate::apps::App::DosPrompt) },
                ItemDef { title: "Windows Setup", icon: "cabinet", kind: ItemKind::Placeholder("Windows Setup is not required on the Linux port of Open31.") },
                ItemDef { title: "PIF Editor", icon: "doc", kind: ItemKind::Placeholder("PIF Editor is not included in this build.") },
                ItemDef { title: "Read Me", icon: "doc", kind: ItemKind::Placeholder("Read Me is not included in this build.") },
            ],
        },
        GroupDef {
            title: "Accessories",
            icon: "doc",
            items: vec![
                ItemDef { title: "Notepad", icon: "notepad", kind: ItemKind::App(crate::apps::App::Notepad) },
                ItemDef { title: "Clock", icon: "clock", kind: ItemKind::App(crate::apps::App::Clock) },
                ItemDef { title: "Calculator", icon: "calc", kind: ItemKind::App(crate::apps::App::Calculator) },
                ItemDef { title: "Cardfile", icon: "doc", kind: ItemKind::App(crate::apps::App::Cardfile) },
                ItemDef { title: "Write", icon: "doc", kind: ItemKind::App(crate::apps::App::Write) },
                ItemDef { title: "Terminal Emulator", icon: "terminal", kind: ItemKind::App(crate::apps::App::TerminalApp) },
            ],
        },
        GroupDef {
            title: "Games",
            icon: "sol",
            items: vec![
                ItemDef { title: "Solitaire", icon: "sol", kind: ItemKind::Placeholder("Solitaire is not included in this build.") },
                ItemDef { title: "Minesweeper", icon: "sol", kind: ItemKind::Placeholder("Minesweeper is not included in this build.") },
            ],
        },
    ];
    // v0.4.3 (project-owner request): ALL Linux desktop categories become
    // Program Manager groups named with the LINUX prefix (Linux Games,
    // Linux Office, …). Groups whose item list came out EMPTY are NOT
    // created at all — no more empty group windows.
    v.extend(linux_category_groups());
    v.push(GroupDef {
        title: "Desktop Shortcuts",
        icon: "windows",
        items: desktop_shortcut_items(),
    });
    v.push(GroupDef { title: "StartUp", icon: "windows", items: vec![] });
    v
}

// ---------------------------------------------------------------------------
// v0.4.3: every Linux desktop category as its own "Linux …" group
// ---------------------------------------------------------------------------
// The freedesktop.org main categories (Network, Game, Development, Office,
// AudioVideo, Education, Science, Settings, System, Utility…) are mapped to
// Program Manager groups. Items come from two sources:
//   1. the built-in curated candidates below (kept so the groups still fill
//      on systems without .desktop files), and
//   2. a FULL scan of the machine's `.desktop` launchers — this is what
//      "add ALL of them" means: every installed Linux application lands in
//      the right group.
// Empty groups are dropped entirely (owner request: only keep them if they
// are not empty).
const LINUX_BUCKETS: &[(&str, &[&str])] = &[
    (
        "LINUX INTERNET",
        &[
            "network", "webbrowser", "email", "instantmessaging", "chat",
            "ircclient", "filetransfer", "p2p", "news", "hamradio",
            "x-remote-access",
        ],
    ),
    ("LINUX GAMES", &["game"]),
    (
        "LINUX PROGRAMMING",
        &[
            "development", "programming", "ide", "debugger",
            "revisioncontrol", "webdevelopment", "guidesigner",
        ],
    ),
    (
        "LINUX OFFICE",
        &[
            "office", "wordprocessor", "wordprocessing", "spreadsheet",
            "presentation", "projectmanagement", "database", "finance",
            "calendar", "chart", "flowchart", "pim", "texteditor",
        ],
    ),
    (
        "LINUX MULTIMEDIA",
        &[
            "audiovideo", "audio", "video", "music", "graphics", "scanning",
            "tv", "audiovideoediting", "player", "recorder", "discburning",
            "midi", "mixer", "sequencer", "tuner", "videocapture",
        ],
    ),
    ("LINUX EDUCATION", &["education"]),
    ("LINUX SCIENCE", &["science"]),
    ("LINUX PREFERENCES", &["settings", "hardwaresettings"]),
    (
        "LINUX SYSTEM",
        &[
            "system", "filesystem", "monitor", "packagemanager", "security",
            "emulator",
        ],
    ),
    // catch-all: Utility and every unrecognised category
    ("LINUX APPS", &[]),
];

/// Built-in curated candidates per bucket. Each tuple is (title, command).
/// A candidate is only added when its first binary is installed AND the
/// .desktop scan did not already bring the same application in.
const LINUX_STATIC: &[&[(&str, &str)]] = &[
    // Linux Internet
    &[
        ("Firefox", "firefox"), ("Chromium", "chromium"),
        ("Epiphany (GNOME Web)", "epiphany"), ("Thunderbird", "thunderbird"),
        ("Transmission (BT)", "transmission-gtk"), ("FileZilla (FTP)", "filezilla"),
        ("Pidgin (IM)", "pidgin"), ("HexChat (IRC)", "hexchat"),
        ("Liferea (RSS)", "liferea"), ("Discord", "discord"),
        ("Telegram", "telegram-desktop"), ("Signal", "signal-desktop"),
    ],
    // Linux Games
    &[
        ("Mines (gnome-mines)", "gnome-mines"), ("Solitaire (AisleRiot)", "sol"),
        ("Mahjongg", "gnome-mahjongg"), ("Tetravex", "gnome-tetravex"),
        ("Sudoku", "gnome-sudoku"), ("Nibbles", "gnome-nibbles"),
        ("Robots", "gnome-robots"), ("Tali", "gnome-tali"),
        ("Steam", "steam"), ("0 A.D.", "0ad"),
        ("SuperTuxKart", "supertuxkart"), ("Minecraft", "minecraft-launcher"),
    ],
    // Linux Programming
    &[
        ("VS Code", "code"), ("VSCodium", "codium"), ("Geany", "geany"),
        ("Eclipse", "eclipse"), ("IntelliJ IDEA", "idea"), ("PyCharm", "pycharm"),
        ("Godot Engine", "godot"), ("Qt Creator", "qtcreator"),
        ("Glade (UI designer)", "glade"), ("DBeaver (SQL)", "dbeaver"),
        ("GDB Frontend", "gdb"), ("Git GUI (gitg)", "gitg"),
    ],
    // Linux Office
    &[
        ("LibreOffice Writer", "libreoffice --writer"),
        ("LibreOffice Calc", "libreoffice --calc"),
        ("LibreOffice Impress", "libreoffice --impress"),
        ("LibreOffice Draw", "libreoffice --draw"),
        ("LibreOffice Base", "libreoffice --base"),
        ("LibreOffice Math", "libreoffice --math"),
        ("AbiWord", "abiword"), ("Gnumeric", "gnumeric"),
        ("Evince (PDF)", "evince"), ("Okular (PDF)", "okular"),
        ("GIMP", "gimp"), ("Inkscape", "inkscape"), ("Blender", "blender"),
    ],
    // Linux Multimedia
    &[
        ("VLC", "vlc"), ("mpv", "mpv"), ("Totem", "totem"),
        ("Audacity", "audacity"), ("Brasero (CD/DVD)", "brasero"),
        ("Cheese (Webcam)", "cheese"), ("OBS Studio", "obs"),
        ("Kdenlive", "kdenlive"), ("Rhythmbox", "rhythmbox"),
        ("Spotify", "spotify"),
    ],
    // Linux Education
    &[
        ("GCompris", "gcompris-qt"), ("KStars", "kstars"),
        ("Kanagram", "kanagram"), ("Celestia", "celestia"),
    ],
    // Linux Science
    &[
        ("Stellarium", "stellarium"), ("Kalzium", "kalzium"),
        ("Qalculate!", "qalculate-gtk"),
    ],
    // Linux Preferences
    &[
        ("GNOME Settings", "gnome-control-center"), ("Tweaks", "gnome-tweaks"),
        ("KDE System Settings", "systemsettings"),
        ("XFCE Settings", "xfce4-settings-manager"),
        ("LXQt Configuration Center", "lxqt-config"),
        ("MATE Control Center", "mate-control-center"),
        ("Display (arandr)", "arandr"), ("Network Connections", "nm-connection-editor"),
        ("Bluetooth", "blueman-manager"), ("Sound (pavucontrol)", "pavucontrol"),
        ("Users (gnome-users)", "gnome-user-accounts-panel"),
        ("Power Statistics", "gnome-power-statistics"),
    ],
    // Linux System
    &[
        ("GNOME Disks", "gnome-disks"), ("System Monitor", "gnome-system-monitor"),
        ("GNOME Software", "gnome-software"), ("Synaptic", "synaptic"),
        ("Disk Usage (Baobab)", "baobab"), ("Info Center", "kinfocenter"),
        ("Partition Manager", "partitionmanager"), ("GParted", "gparted"),
    ],
    // Linux Apps (catch-all)
    &[
        ("Firefox", "firefox"), ("Chromium", "chromium"), ("GIMP", "gimp"),
        ("Files (Nautilus)", "nautilus"), ("Text Editor (gedit)", "gedit"),
        ("Terminal (xterm)", "xterm"), ("Terminal (GNOME)", "gnome-terminal"),
        ("LibreOffice Writer", "libreoffice --writer"), ("VLC", "vlc"),
        ("VS Code", "code"),
    ],
];

/// First whitespace-separated token of a command line (the binary name).
fn first_token(cmd: &str) -> &str {
    cmd.split_whitespace().next().unwrap_or("")
}

/// Index into LINUX_BUCKETS for a parsed Categories list; last bucket is
/// the catch-all (Linux Apps) when nothing matches.
fn bucket_of(cats: &[String]) -> usize {
    for (i, (_, wanted)) in LINUX_BUCKETS.iter().enumerate() {
        if wanted.iter().any(|w| cats.iter().any(|c| c == w)) {
            return i;
        }
    }
    LINUX_BUCKETS.len() - 1
}

/// Build the "Linux …" groups: scan every installed .desktop launcher into
/// its category bucket, merge in the curated candidates, and return ONLY
/// the non-empty groups.
fn linux_category_groups() -> Vec<GroupDef> {
    let entries = crate::shortcuts::collect_entries();

    // scanned[bucket] = (name, exec) pairs
    let mut scanned: Vec<Vec<(String, String)>> = vec![Vec::new(); LINUX_BUCKETS.len()];
    let mut scanned_tokens: HashSet<String> = HashSet::new();
    let mut seen_exec: HashSet<String> = HashSet::new();
    let mut seen_name: HashSet<String> = HashSet::new();
    for e in &entries {
        let key_exec = e.exec.to_lowercase();
        let key_name = e.name.to_lowercase();
        if seen_exec.contains(&key_exec) || seen_name.contains(&key_name) {
            continue;
        }
        seen_exec.insert(key_exec);
        seen_name.insert(key_name);
        scanned_tokens.insert(first_token(&e.exec).to_string());
        let b = bucket_of(&e.categories);
        scanned[b].push((e.name.clone(), e.exec.clone()));
    }

    let mut groups = Vec::new();
    for (i, (title, _)) in LINUX_BUCKETS.iter().enumerate() {
        let mut items: Vec<ItemDef> = Vec::new();
        let mut have: HashSet<String> = HashSet::new();

        // 1. curated candidates — only when the scan did not already bring
        //    the same binary in (avoids duplicate Firefox entries)
        for (title_c, cmd) in LINUX_STATIC[i] {
            let tok = first_token(cmd).to_string();
            if scanned_tokens.contains(&tok) {
                continue;
            }
            if !command_exists(first_token(cmd)) {
                continue;
            }
            if have.insert(title_c.to_lowercase()) {
                items.push(ItemDef {
                    title: title_c,
                    icon: "linux",
                    kind: ItemKind::Linux(cmd.to_string()),
                });
            }
        }

        // 2. everything the .desktop scan found for this bucket
        for (name, exec) in &scanned[i] {
            if have.insert(name.to_lowercase()) {
                let title: &'static str =
                    std::boxed::Box::leak(name.clone().into_boxed_str());
                let cmd: &'static str =
                    std::boxed::Box::leak(exec.clone().into_boxed_str());
                items.push(ItemDef {
                    title,
                    icon: "linux",
                    kind: ItemKind::Linux(cmd.to_string()),
                });
            }
        }

        if !items.is_empty() {
            groups.push(GroupDef { title, icon: "linux", items });
        }
    }
    groups
}

/// The v0.3 "Desktop Shortcuts" group = **real `.desktop` files**:
///
/// 1. every launcher the other desktop environments (GNOME / KDE / MATE /
///    XFCE / Flatpak) installed on this machine — see `shortcuts::collect_entries()`;
/// 2. shortcuts created inside Open31, which are written as `open31-*.desktop`
///    files into `~/.local/share/applications` (so GNOME/KDE/MATE see them too);
/// 3. the legacy `~/.config/open31/shortcuts.ini` entries from v0.2, still
///    honoured for backwards compatibility.
fn desktop_shortcut_items() -> Vec<ItemDef> {
    let mut v: Vec<ItemDef> = Vec::new();

    // --- 1 + 2: all visible .desktop launchers, deduplicated ---
    let user_dir = crate::shortcuts::user_applications_dir();
    for entry in crate::shortcuts::collect_entries() {
        // Open31-created shortcuts (open31-*.desktop) get the classic Win3.1
        // icon; system launchers get the Linux icon.
        let is_ours = entry
            .path
            .file_name()
            .map(|n| n.to_string_lossy().starts_with("open31-"))
            .unwrap_or(false)
            && entry.path.parent().map(|p| p == user_dir).unwrap_or(false);
        let icon = if is_ours { "windows" } else { "linux" };
        let title: &'static str =
            std::boxed::Box::leak(entry.name.clone().into_boxed_str());
        let cmd: &'static str = std::boxed::Box::leak(entry.exec.into_boxed_str());
        v.push(ItemDef {
            title,
            icon,
            kind: ItemKind::Linux(cmd.to_string()),
        });
    }

    // --- 3: legacy shortcuts.ini (read-only, backwards compatible) ---
    let path = crate::settings::config_dir().join("shortcuts.ini");
    if let Ok(s) = std::fs::read_to_string(&path) {
        for line in s.lines() {
            let line = line.trim();
            if let Some((k, val)) = line.split_once('=') {
                let k = k.trim();
                let val = val.trim();
                if !k.is_empty() && !val.is_empty() {
                    let title: &'static str =
                        std::boxed::Box::leak(k.to_string().into_boxed_str());
                    let cmd: &'static str =
                        std::boxed::Box::leak(val.to_string().into_boxed_str());
                    v.push(ItemDef {
                        title,
                        icon: "windows",
                        kind: ItemKind::Linux(cmd.to_string()),
                    });
                }
            }
        }
    }
    v
}

// The old hard-coded linux_items()/linux_apps_in_category() helpers were
// replaced by LINUX_BUCKETS + linux_category_groups() (v0.4.3) — every
// installed .desktop launcher is scanned and sorted into its group.

fn command_exists(bin: &str) -> bool {
    std::process::Command::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn launch_external(cmd: &str) {
    crate::a11y::announce(&format!("Starting {}", cmd));
    if let Err(e) = glib::spawn_command_line_async(cmd) {
        crate::audio::play(crate::audio::DING);
        crate::a11y::announce(&format!("Failed to start {}: {}", cmd, e));
        shell_message(&format!("Cannot run {}.\n{}", cmd, e));
    }
}

/// v0.4.3 (project-owner request): **Ctrl+Tab / Ctrl+Shift+Tab** cycle the
/// Program Manager GROUP windows — exactly the Windows 3.1 MDI behaviour.
/// Orca reads the newly focused group's contents on arrival (no extra
/// announcement — verbosity fix).
pub fn cycle_groups(backward: bool) {
    GLOBAL_PM.with(|pm| {
        let pm = match pm.borrow().as_ref() {
            Some(pm) => pm.clone(),
            None => return,
        };
        let groups = pm.groups_ui.borrow().clone();
        if groups.is_empty() {
            return;
        }
        let cur = groups.iter().position(|w| w.focused.get());
        let n = groups.len();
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
        groups[next].focus_window();
        // v0.4.3 (Window-Eyes REA evidence, "Window Activated" verbosity
        // model): announce which group the user just landed on.
        let t = groups[next].title.text().to_string();
        crate::a11y::announce(&format!("{} activated", t));
    });
}

fn shell_message(text: &str) {
    if let Some(win) = crate::main_window() {
        crate::shell::message(Some(&win), "Program Manager", text);
    }
}

/// v0.4.4 (project-owner request: "the ONLY way to move between groups
/// must be Ctrl+Tab"): the root widgets of the group windows. Alt+Tab
/// (shell::Win31Window::cycle_windows) filters these OUT — group windows
/// are no longer part of the window cycle, so the two navigation systems
/// can never fight each other: **Ctrl+Tab = groups, Alt+Tab = windows**.
pub fn group_roots() -> Vec<gtk4::Box> {
    GLOBAL_PM.with(|pm| {
        pm.borrow()
            .as_ref()
            .map(|p| {
                p.groups_ui
                    .borrow()
                    .iter()
                    .map(|w| w.root.clone())
                    .collect()
            })
            .unwrap_or_default()
    })
}

pub struct ProgramManager {
    pub desktop: gtk4::Fixed,
    pub groups_ui: RefCell<Vec<Rc<Win31Window>>>,
}

impl ProgramManager {
    pub fn build() -> (gtk4::Box, Rc<ProgramManager>) {
        let root = gtk4::Box::new(Orientation::Vertical, 0);
        root.append(&ProgramManager::menubar());

        let desktop = gtk4::Fixed::new();
        desktop.add_css_class("mdi31");
        desktop.set_vexpand(true);
        desktop.set_hexpand(true);
        desktop.set_accessible_role(AccessibleRole::Group);
        crate::a11y::set_label(
            &desktop,
            "Program Manager desktop area containing program group windows",
        );
        root.append(&desktop);

        let pm = Rc::new(ProgramManager {
            desktop: desktop.clone(),
            groups_ui: RefCell::new(Vec::new()),
        });

        // remember the shell globally so dialogs (File→New…) can refresh
        // the Desktop Shortcuts group after creating a .desktop file
        GLOBAL_PM.with(|s| *s.borrow_mut() = Some(pm.clone()));

        // create the group windows
        let mut x = 24i32;
        let mut y = 12i32;
        for g in groups() {
            let win = pm.create_group(&g);
            win.move_to(x as f64, y as f64);
            pm.groups_ui.borrow_mut().push(win);
            x += 212;
            if x > 700 {
                x = 24;
                y += 170;
            }
        }
        (root, pm)
    }

    fn menubar() -> gtk4::Widget {
        let file = gio::Menu::new();
        // v0.3: File→New… (classic first item of the Win 3.1 File menu) —
        // creates a REAL .desktop file (shortcuts.rs) shown in Desktop
        // Shortcuts + GNOME/KDE/MATE application menus.
        file.append(Some("New..."), Some("app.new-item"));
        file.append_section(None, &gio::Menu::new());
        file.append(Some("Run..."), Some("app.run-dialog"));
        // v0.3: File→Run Application with NVIDIA GPU — acts on the icon
        // currently selected in a group window (PRIME render offload). The
        // entry is only present when nvidia-smi is installed; the action
        // stays disabled until a launchable icon is selected.
        if crate::nvidia::available() {
            file.append(Some(crate::nvidia::FILE_MENU_LABEL), Some("app.run-nvidia"));
        }
        file.append(Some("Log Off..."), Some("app.logoff"));
        file.append(Some("Exit Windows..."), Some("app.exit-windows"));

        let options = gio::Menu::new();
        options.append(Some("Auto Arrange"), Some("app.auto-arrange"));
        options.append(Some("Minimize on Use"), Some("app.minimize-on-use"));
        options.append(Some("Save Settings on Exit"), Some("app.save-on-exit"));

        let window_menu = gio::Menu::new();
        window_menu.append(Some("Cascade"), Some("app.cascade"));
        window_menu.append(Some("Tile"), Some("app.tile"));
        window_menu.append(Some("Arrange Icons"), Some("app.arrange-icons"));

        let help = gio::Menu::new();
        help.append(Some("About Open31..."), Some("app.about"));

        let bar = gio::Menu::new();
        bar.append_submenu(Some("File"), &file);
        bar.append_submenu(Some("Options"), &options);
        bar.append_submenu(Some("Window"), &window_menu);
        bar.append_submenu(Some("Help"), &help);

        let menubar = PopoverMenuBar::from_model(Some(&bar));
        menubar.set_hexpand(true);
        menubar.upcast::<gtk4::Widget>()
    }

    fn create_group(&self, g: &GroupDef) -> Rc<Win31Window> {
        let win = Win31Window::new(g.title, g.icon, &self.desktop, 24, 12);
        win.resize(200, 168);

        let flow = build_group_flowbox(g);
        {
            let flow2 = flow.clone();
            flow.connect_child_activated(move |_fb, child| {
                let idx = child.index();
                activate_group_item(&flow2, idx);
            });
        }
        let content = wrap_group_scroll(&flow);
        win.set_content(&content);
        win
    }
}

/// Build the FlowBox of program items for a group window.
/// Shared by `ProgramManager::create_group` and
/// `refresh_desktop_shortcuts_group` (v0.3).
fn build_group_flowbox(g: &GroupDef) -> gtk4::FlowBox {
    let flow = FlowBox::new();
    flow.set_orientation(Orientation::Horizontal);
    flow.set_min_children_per_line(2);
    flow.set_max_children_per_line(3);
    flow.set_selection_mode(SelectionMode::Single);
    flow.set_valign(Align::Start);
    flow.set_hexpand(true);
    crate::a11y::set_label(&flow, &format!("Group {}", g.title));
    for item in &g.items {
        let child = make_group_item(item);
        flow.insert(&child, -1);
    }

    // ---- v0.3: selection tracking for File→Run Application with NVIDIA GPU
    // Children are inserted in `g.items` order, so FlowBoxChild::index maps
    // 1:1 onto the items. Only external commands (ItemKind::Linux — .desktop
    // shortcuts, Linux apps) can be NVIDIA-offloaded: built-in apps are
    // windows of this very process, placeholders cannot run at all.
    {
        let cmds: Rc<Vec<Option<String>>> = Rc::new(
            g.items
                .iter()
                .map(|i| match &i.kind {
                    ItemKind::Linux(c) => Some(c.clone()),
                    _ => None,
                })
                .collect(),
        );
        let flow2 = flow.clone();
        let cmds2 = cmds.clone();
        flow.connect_selected_children_changed(move |_fb| {
            let picked = flow2
                .selected_children()
                .first()
                .map(|c| c.index())
                .and_then(|idx| usize::try_from(idx).ok())
                .and_then(|idx| cmds2.get(idx).cloned())
                .flatten();
            update_focused_cmd(picked);
        });
    }

    flow
}

/// v0.4.3: group content scrolls. The "Linux Apps" / "Linux System" /
/// "Linux Office" groups can hold dozens of items now (the full .desktop
/// scan); without scrolling the extras were clipped away.
fn wrap_group_scroll(flow: &gtk4::FlowBox) -> gtk4::ScrolledWindow {
    let sc = gtk4::ScrolledWindow::new();
    sc.set_child(Some(flow));
    sc.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    sc.set_hexpand(true);
    sc.set_vexpand(true);
    sc
}

fn make_group_item(item: &ItemDef) -> FlowBoxChild {
    let child = FlowBoxChild::new();
    child.add_css_class("item31");
    let b = gtk4::Box::new(Orientation::Vertical, 2);
    let img = gtk4::Image::from_file(icon_path(item.icon));
    img.set_pixel_size(32);
    let lbl = gtk4::Label::new(Some(item.title));
    lbl.add_css_class("iconlabel31");
    lbl.set_justify(Justification::Center);
    lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    // v0.4.4 (project-owner request, "accessibility better"): the icon
    // is sighted-only decoration and the visible label repeats the name
    // the child already carries — both were READABLE, so Orca said the
    // program name twice ("Firefox, Firefox"). Presentation role makes
    // them invisible to AT: the FlowBoxChild below announces the name
    // EXACTLY ONCE. Icons for the sighted, the name for Orca.
    img.set_accessible_role(AccessibleRole::Presentation);
    lbl.set_accessible_role(AccessibleRole::Presentation);
    b.append(&img);
    b.append(&lbl);
    // v0.4.3 (project-owner request): Orca says ONLY the program name —
    // the old "press Enter or double-click to start" tail was noise the
    // user already knows how to act on. The icon stays sighted-only
    // decoration; the name is carried by the label text itself.
    crate::a11y::set_label(&child, item.title);
    child.set_child(Some(&b));
    child
}

/// Rebuild the **Desktop Shortcuts** group window in place (v0.3).
/// Called after File→New… writes a new `open31-*.desktop` file so the new
/// shortcut appears immediately without a restart.
pub fn refresh_desktop_shortcuts_group() {
    GLOBAL_PM.with(|pm| {
        let pm = match pm.borrow().as_ref() {
            Some(pm) => pm.clone(),
            None => return,
        };
        let gdef = match groups().iter().find(|g| g.title == "Desktop Shortcuts") {
            Some(g) => GroupDef { title: g.title, icon: g.icon, items: desktop_shortcut_items() },
            None => return,
        };
        for win in pm.groups_ui.borrow().iter() {
            if win.title.text() == "Desktop Shortcuts" {
                // clear the old FlowBox, then rebuild from the fresh scan
                while let Some(c) = win.content.first_child() {
                    win.content.remove(&c);
                }
                let flow = build_group_flowbox(&gdef);
                {
                    let flow2 = flow.clone();
                    flow.connect_child_activated(move |_fb, child| {
                        let idx = child.index();
                        activate_group_item(&flow2, idx);
                    });
                }
                let content = wrap_group_scroll(&flow);
                win.set_content(&content);
            }
        }
    });
}

/// File→New… — the classic "New Program Object" dialog (v0.3).
/// Creates a real `.desktop` file via `shortcuts::create_desktop_file` and
/// refreshes the Desktop Shortcuts group. Group creation is a placeholder
/// (program groups are built into the shell, like Windows Setup placeholders).
pub fn new_item_dialog() {
    let win = crate::main_window();
    crate::audio::play(crate::audio::DING);
    let dlg = gtk4::Dialog::builder().title("New Program Object").modal(true);
    let dlg = if let Some(w) = &win { dlg.transient_for(w) } else { dlg };
    let dlg = dlg.build();
    dlg.add_button("Cancel", ResponseType::Cancel);
    dlg.add_button("OK", ResponseType::Ok);

    let content = dlg.content_area();
    let boxv = gtk4::Box::new(Orientation::Vertical, 6);

    let lbl = Label::new(Some("Create a new program item. The shortcut is saved\nas a .desktop file in your Applications folder."));
    lbl.set_xalign(0.0);
    boxv.append(&lbl);

    let radio_item = CheckButton::with_label("Program Item");
    radio_item.set_active(true);
    crate::a11y::set_label(&radio_item, "Create a new program item shortcut as a .desktop file");
    let radio_group = CheckButton::with_label("Group");
    radio_group.set_group(Some(&radio_item));
    crate::a11y::set_label(&radio_group, "Create a new program group (not available in this build)");
    boxv.append(&radio_item);
    boxv.append(&radio_group);

    let name_lbl = Label::new(Some("Description:"));
    name_lbl.set_xalign(0.0);
    let name = Entry::new();
    crate::a11y::set_label(&name, "Shortcut description shown in the Desktop Shortcuts group");
    let cmd_lbl = Label::new(Some("Command line:"));
    cmd_lbl.set_xalign(0.0);
    let cmd = Entry::new();
    crate::a11y::set_label(&cmd, "Linux command line this shortcut launches");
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
    let d2 = dlg.clone();
    name.connect_activate(move |_| {
        c2.grab_focus();
        let _ = &d2;
    });

    let n3 = name.clone();
    let c3 = cmd.clone();
    let r3 = radio_group.clone();
    dlg.connect_response(move |d, r| {
        if r == ResponseType::Ok {
            if r3.is_active() {
                crate::audio::play(crate::audio::DING);
                shell_message("Program groups are built into this build of Open31.\nOnly Program Items can be created.");
            } else {
                match crate::shortcuts::create_desktop_file(&n3.text(), &c3.text()) {
                    Ok(path) => {
                        println!("[open31] shortcut written: {}", path.display());
                        crate::a11y::announce(&format!("Shortcut {} created", n3.text()));
                        refresh_desktop_shortcuts_group();
                    }
                    Err(e) => {
                        crate::audio::play(crate::audio::DING);
                        shell_message(&format!("Cannot create shortcut.\n{e}"));
                    }
                }
            }
        }
        d.destroy();
    });
    dlg.show();
}

fn activate_group_item(flow: &FlowBox, idx: i32) {
    if let Some(child) = flow.child_at_index(idx) {
        if let Some(boxb) = child.child().and_then(|c| c.downcast::<gtk4::Box>().ok()) {
            let mut it = boxb.first_child();
            while let Some(w) = it {
                it = w.next_sibling();
                if let Some(lbl) = w.downcast_ref::<gtk4::Label>() {
                    let t = lbl.text().to_string();
                    // no announce here: built-in apps open a window and move
                    // focus into it; Orca reads the new window directly
                    for g in groups() {
                        for item in g.items {
                            if item.title == t {
                                match item.kind {
                                    ItemKind::App(app) => {
                                        crate::apps::launch(app, &t);
                                    }
                                    ItemKind::Linux(cmd) => launch_external(&cmd),
                                    ItemKind::Placeholder(msg) => {
                                        crate::audio::play(crate::audio::DING);
                                        shell_message(msg);
                                    }
                                }
                                return;
                            }
                        }
                    }
                }
            }
        }
    }
}
