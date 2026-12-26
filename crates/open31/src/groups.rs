//! Program groups: the Program Manager MDI group windows, their items and
//! the full .desktop scan with the LINUX-prefixed category groups.
//!
//! Authentic facts: the Win 3.1 Program Manager menu recovered from
//! PROGMAN.EXE (see `ne_resources/PROGMAN.menus.txt`) and the retail Main /
//! Accessories groups. Every built-in item launches its own open31-*
//! binary (separate process, separate window) — the retail model.

use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::MdiWindow;
use open31_common::icon_path;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

/// How a program item launches.
pub enum ItemKind {
    /// One of the open31-* sibling binaries (a real separate process).
    Spawn { bin: &'static str, args: &'static [&'static str] },
    /// An external Linux command (from a .desktop launcher).
    Linux(String),
}

pub struct ItemDef {
    pub title: &'static str,
    pub icon: &'static str,
    pub kind: ItemKind,
}

pub struct GroupDef {
    pub title: &'static str,
    pub icon: &'static str,
    pub items: Vec<ItemDef>,
}

thread_local! {
    static GLOBAL_PM: RefCell<Option<Rc<ProgramManager>>> = RefCell::new(None);
    /// Command line of the currently selected launchable (ItemKind::Linux)
    /// icon; drives the enabled state of File→Run Application with NVIDIA GPU.
    static FOCUSED_CMD: RefCell<Option<String>> = RefCell::new(None);
    static RUN_NV_ACTION: RefCell<Option<gio::SimpleAction>> = RefCell::new(None);
}

pub fn set_run_nvidia_action(a: &gio::SimpleAction) {
    RUN_NV_ACTION.with(|s| *s.borrow_mut() = Some(a.clone()));
}

fn update_focused_cmd(cmd: Option<String>) {
    FOCUSED_CMD.with(|c| *c.borrow_mut() = cmd.clone());
    RUN_NV_ACTION.with(|s| {
        if let Some(a) = s.borrow().as_ref() {
            a.set_enabled(cmd.is_some());
        }
    });
}

/// Activate File→Run Application with NVIDIA GPU.
pub fn run_focused_with_nvidia() {
    let cmd = FOCUSED_CMD.with(|c| c.borrow().clone());
    match cmd {
        Some(cmd) => open31_common::launch_external(&open31_common::wrap_command(&cmd)),
        None => {
            open31_common::play_sound(open31_common::DING);
            shell_message("No program item is selected.\nSelect an icon first, then choose File→Run Application with NVIDIA GPU.");
        }
    }
}

pub fn shell_message(text: &str) {
    if let Some(mw) = crate::main_window() {
        open31_common::chrome::message(Some(&mw), "Program Manager", text);
    }
}

// ---------------------------------------------------------------------------
// The group definitions
// ---------------------------------------------------------------------------

/// The built-in groups: Main and Accessories, like the retail Win 3.1
/// setup. Each item spawns its own binary — the retail EXEs were separate
/// processes too.
fn builtin_groups() -> Vec<GroupDef> {
    vec![
        GroupDef {
            title: "Main",
            icon: "cabinet",
            items: vec![
                ItemDef {
                    title: "File Manager",
                    icon: "winfile",
                    kind: ItemKind::Spawn { bin: "open31-winfile", args: &[] },
                },
                ItemDef {
                    title: "Control Panel",
                    icon: "control",
                    kind: ItemKind::Spawn { bin: "open31-control", args: &[] },
                },
                ItemDef {
                    title: "MS-DOS Prompt",
                    icon: "msdos",
                    kind: ItemKind::Spawn { bin: "open31-dos", args: &[] },
                },
            ],
        },
        GroupDef {
            title: "Accessories",
            icon: "doc",
            items: vec![
                ItemDef {
                    title: "Notepad",
                    icon: "notepad",
                    kind: ItemKind::Spawn { bin: "open31-notepad", args: &[] },
                },
                ItemDef {
                    title: "Clock",
                    icon: "clock",
                    kind: ItemKind::Spawn { bin: "open31-clock", args: &[] },
                },
                ItemDef {
                    title: "Calculator",
                    icon: "calc",
                    kind: ItemKind::Spawn { bin: "open31-calc", args: &[] },
                },
                ItemDef {
                    title: "Cardfile",
                    icon: "doc",
                    kind: ItemKind::Spawn { bin: "open31-cardfile", args: &[] },
                },
                ItemDef {
                    title: "Write",
                    icon: "doc",
                    kind: ItemKind::Spawn { bin: "open31-write", args: &[] },
                },
            ],
        },
    ]
}

// ---------------------------------------------------------------------------
// v1.0: every Linux desktop category becomes a LINUX-prefixed group, read
// from the Categories= field of the installed .desktop launchers.
// ---------------------------------------------------------------------------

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

/// Built-in curated candidates per bucket (title, command) — kept so the
/// groups still fill on systems without .desktop files.
const LINUX_STATIC: &[&[(&str, &str)]] = &[
    &[
        ("Firefox", "firefox"), ("Chromium", "chromium"),
        ("Epiphany (GNOME Web)", "epiphany"), ("Thunderbird", "thunderbird"),
        ("Transmission (BT)", "transmission-gtk"), ("FileZilla (FTP)", "filezilla"),
        ("Pidgin (IM)", "pidgin"), ("HexChat (IRC)", "hexchat"),
        ("Liferea (RSS)", "liferea"), ("Discord", "discord"),
        ("Telegram", "telegram-desktop"), ("Signal", "signal-desktop"),
    ],
    &[
        ("Mines (gnome-mines)", "gnome-mines"), ("Solitaire (AisleRiot)", "sol"),
        ("Mahjongg", "gnome-mahjongg"), ("Tetravex", "gnome-tetravex"),
        ("Sudoku", "gnome-sudoku"), ("Nibbles", "gnome-nibbles"),
        ("Robots", "gnome-robots"), ("Tali", "gnome-tali"),
        ("Steam", "steam"), ("0 A.D.", "0ad"),
        ("SuperTuxKart", "supertuxkart"), ("Minecraft", "minecraft-launcher"),
    ],
    &[
        ("VS Code", "code"), ("VSCodium", "codium"), ("Geany", "geany"),
        ("Eclipse", "eclipse"), ("IntelliJ IDEA", "idea"), ("PyCharm", "pycharm"),
        ("Godot Engine", "godot"), ("Qt Creator", "qtcreator"),
        ("Glade (UI designer)", "glade"), ("DBeaver (SQL)", "dbeaver"),
        ("GDB Frontend", "gdb"), ("Git GUI (gitg)", "gitg"),
    ],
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
    &[
        ("VLC", "vlc"), ("mpv", "mpv"), ("Totem", "totem"),
        ("Audacity", "audacity"), ("Brasero (CD/DVD)", "brasero"),
        ("Cheese (Webcam)", "cheese"), ("OBS Studio", "obs"),
        ("Kdenlive", "kdenlive"), ("Rhythmbox", "rhythmbox"),
        ("Spotify", "spotify"),
    ],
    &[
        ("GCompris", "gcompris-qt"), ("KStars", "kstars"),
        ("Kanagram", "kanagram"), ("Celestia", "celestia"),
    ],
    &[
        ("Stellarium", "stellarium"), ("Kalzium", "kalzium"),
        ("Qalculate!", "qalculate-gtk"),
    ],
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
    &[
        ("GNOME Disks", "gnome-disks"), ("System Monitor", "gnome-system-monitor"),
        ("GNOME Software", "gnome-software"), ("Synaptic", "synaptic"),
        ("Disk Usage (Baobab)", "baobab"), ("Info Center", "kinfocenter"),
        ("Partition Manager", "partitionmanager"), ("GParted", "gparted"),
    ],
    &[
        ("Firefox", "firefox"), ("Chromium", "chromium"), ("GIMP", "gimp"),
        ("Files (Nautilus)", "nautilus"), ("Text Editor (gedit)", "gedit"),
        ("Terminal (xterm)", "xterm"), ("Terminal (GNOME)", "gnome-terminal"),
        ("LibreOffice Writer", "libreoffice --writer"), ("VLC", "vlc"),
        ("VS Code", "code"),
    ],
];

fn first_token(cmd: &str) -> &str {
    cmd.split_whitespace().next().unwrap_or("")
}

fn bucket_of(cats: &[String]) -> usize {
    for (i, (_, wanted)) in LINUX_BUCKETS.iter().enumerate() {
        if wanted.iter().any(|w| cats.iter().any(|c| c == w)) {
            return i;
        }
    }
    LINUX_BUCKETS.len() - 1
}

fn command_exists(bin: &str) -> bool {
    open31_common::command_exists(bin)
}

/// Build the LINUX-prefixed groups: scan every installed .desktop launcher
/// into its category bucket, merge in the curated candidates, return ONLY
/// the non-empty groups.
fn linux_category_groups() -> Vec<GroupDef> {
    let entries = open31_common::collect_entries();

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

/// The Desktop Shortcuts group = every visible .desktop launcher, plus
/// shortcuts created inside Open31 (open31-*.desktop), plus the legacy
/// shortcuts.ini entries.
fn desktop_shortcut_items() -> Vec<ItemDef> {
    let mut v: Vec<ItemDef> = Vec::new();
    let user_dir = open31_common::user_applications_dir();
    for entry in open31_common::collect_entries() {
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
    let path = open31_common::settings::config_dir().join("shortcuts.ini");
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

/// All group definitions in desktop order. The System Tray group window is
/// appended by the shell itself (see crate::traygroup).
pub fn group_defs() -> Vec<GroupDef> {
    let mut v = builtin_groups();
    v.extend(linux_category_groups());
    v.push(GroupDef {
        title: "Desktop Shortcuts",
        icon: "windows",
        items: desktop_shortcut_items(),
    });
    v
}

// ---------------------------------------------------------------------------
// The MDI group windows
// ---------------------------------------------------------------------------

pub struct ProgramManager {
    pub desktop: gtk4::Fixed,
    pub groups_ui: RefCell<Vec<Rc<MdiWindow>>>,
}

pub fn pm() -> Option<Rc<ProgramManager>> {
    GLOBAL_PM.with(|pm| pm.borrow().clone())
}

impl ProgramManager {
    pub fn build() -> (gtk4::Box, Rc<ProgramManager>) {
        let root = gtk4::Box::new(Orientation::Vertical, 0);
        root.append(&build_menubar());

        let desktop = gtk4::Fixed::new();
        desktop.add_css_class("mdi31");
        desktop.set_vexpand(true);
        desktop.set_hexpand(true);
        desktop.set_accessible_role(AccessibleRole::Group);
        desktop.update_property(&[gtk4::accessible::Property::Label("Desktop")]);
        root.append(&desktop);

        let mgr = Rc::new(ProgramManager {
            desktop: desktop.clone(),
            groups_ui: RefCell::new(Vec::new()),
        });
        GLOBAL_PM.with(|s| *s.borrow_mut() = Some(mgr.clone()));

        let mut x = 24i32;
        let mut y = 12i32;
        for g in group_defs() {
            let win = mgr.create_group(&g);
            win.move_to(x as f64, y as f64);
            mgr.groups_ui.borrow_mut().push(win);
            x += 212;
            if x > 700 {
                x = 24;
                y += 170;
            }
        }
        (root, mgr)
    }

    fn create_group(&self, g: &GroupDef) -> Rc<MdiWindow> {
        let win = MdiWindow::new(g.title, g.icon, &self.desktop, 24, 12);
        win.resize(200, 168);
        let flow = build_group_flowbox(g);
        {
            let flow2 = flow.clone();
            let title = g.title;
            flow.connect_child_activated(move |_fb, child| {
                let idx = child.index();
                activate_group_item(&flow2, idx, title);
            });
        }
        let content = wrap_group_scroll(&flow);
        win.set_content(&content);
        win
    }
}

fn build_menubar() -> gtk4::Widget {
    let file = gio::Menu::new();
    file.append(Some("New..."), Some("app.new-item"));
    file.append(Some("Run..."), Some("app.run-dialog"));
    if open31_common::available() {
        file.append(Some(open31_common::FILE_MENU_LABEL), Some("app.run-nvidia"));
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

fn build_group_flowbox(g: &GroupDef) -> FlowBox {
    let flow = FlowBox::new();
    flow.set_orientation(Orientation::Horizontal);
    flow.set_min_children_per_line(2);
    flow.set_max_children_per_line(3);
    flow.set_selection_mode(SelectionMode::Single);
    flow.set_valign(Align::Start);
    flow.set_hexpand(true);
    flow.update_property(&[gtk4::accessible::Property::Label(g.title)]);
    for item in &g.items {
        let child = make_group_item(item);
        flow.insert(&child, -1);
    }

    // Selection tracking for File→Run Application with NVIDIA GPU.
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

fn wrap_group_scroll(flow: &FlowBox) -> ScrolledWindow {
    let sc = ScrolledWindow::new();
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
    let img = Image::from_file(icon_path(item.icon));
    img.set_pixel_size(32);
    let lbl = Label::new(Some(item.title));
    lbl.add_css_class("iconlabel31");
    lbl.set_justify(Justification::Center);
    lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    // The icon and the visible label are decoration; the FlowBoxChild
    // carries the name — Orca reads the program name exactly once.
    img.set_accessible_role(AccessibleRole::Presentation);
    lbl.set_accessible_role(AccessibleRole::Presentation);
    b.append(&img);
    b.append(&lbl);
    child.update_property(&[gtk4::accessible::Property::Label(item.title)]);
    child.set_child(Some(&b));
    child
}

/// Rebuild the Desktop Shortcuts group in place (after File→New…).
pub fn refresh_desktop_shortcuts_group() {
    let Some(mgr) = pm() else { return };
    let gdef = GroupDef {
        title: "Desktop Shortcuts",
        icon: "windows",
        items: desktop_shortcut_items(),
    };
    for win in mgr.groups_ui.borrow().iter() {
        if win.title.text() == "Desktop Shortcuts" {
            while let Some(c) = win.content.first_child() {
                win.content.remove(&c);
            }
            let flow = build_group_flowbox(&gdef);
            {
                let flow2 = flow.clone();
                flow.connect_child_activated(move |_fb, child| {
                    let idx = child.index();
                    activate_group_item(&flow2, idx, "Desktop Shortcuts");
                });
            }
            let content = wrap_group_scroll(&flow);
            win.set_content(&content);
        }
    }
}

/// Resolve a FlowBox index back to its ItemDef and launch it.
fn activate_group_item(_flow: &FlowBox, idx: i32, group_title: &str) {
    let defs = collect_defs();
    let Some(g) = defs.iter().find(|g| g.title == group_title) else {
        return;
    };
    let Some(item) = g.items.get(idx.max(0) as usize) else {
        return;
    };
    match &item.kind {
        ItemKind::Spawn { bin, args } => {
            if let Err(e) = open31_common::launch_app(bin, args, item.title) {
                open31_common::play_sound(open31_common::DING);
                shell_message(&e);
            }
        }
        ItemKind::Linux(cmd) => open31_common::launch_external(cmd),
    }
}

fn collect_defs() -> Vec<GroupDef> {
    group_defs()
}

// ---------------------------------------------------------------------------
// Group switching — THE keyboard model of v1.0.0
// ---------------------------------------------------------------------------

/// **Ctrl+Tab / Ctrl+Shift+Tab and Page Down / Page Up** switch between
/// the Program Manager group windows — these are the ONLY group-switch
/// keys, and they only exist inside Program Manager. Plain Tab never
/// leaves the current group (see main.rs).
pub fn cycle_groups(backward: bool) {
    let Some(mgr) = pm() else { return };
    let groups = mgr.groups_ui.borrow().clone();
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
    let t = groups[next].title.text().to_string();
    open31_common::announce(&format!("{t} activated"));
}

/// The root widgets of the group windows.
#[allow(dead_code)]
pub fn group_roots() -> Vec<gtk4::Box> {
    pm().map(|p| {
        p.groups_ui
            .borrow()
            .iter()
            .map(|w| w.root.clone())
            .collect()
    })
    .unwrap_or_default()
}

/// The group window that currently contains the keyboard focus, if any.
pub fn focused_group() -> Option<Rc<MdiWindow>> {
    let mgr = pm()?;
    let mw = crate::main_window()?;
    let focus = gtk4::prelude::GtkWindowExt::focus(&mw)?;
    let groups = mgr.groups_ui.borrow().clone();
    groups.into_iter().find(|w| {
        let mut cur: Option<gtk4::Widget> = Some(focus.clone());
        while let Some(c) = cur {
            if &c == w.root.upcast_ref::<gtk4::Widget>() {
                return true;
            }
            cur = c.parent();
        }
        false
    })
}

/// Every focusable widget inside one group window, in layout order.
pub fn group_focusables(w: &MdiWindow) -> Vec<gtk4::Widget> {
    fn walk(w: &gtk4::Widget, out: &mut Vec<gtk4::Widget>) {
        if w.can_focus() && w.is_focusable() {
            out.push(w.clone());
        }
        let mut it = w.first_child();
        while let Some(c) = it {
            it = c.next_sibling();
            walk(&c, out);
        }
    }
    let mut v = Vec::new();
    walk(w.content.upcast_ref::<gtk4::Widget>(), &mut v);
    v
}
