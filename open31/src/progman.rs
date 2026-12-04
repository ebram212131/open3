//! Program Manager: the MDI desktop shell with program groups and items.
//! The ApplicationWindow hosts a menu bar (Program Manager's own menus) above
//! a teal GtkFixed (the MDI desktop); group windows are Win31Window children.

use gtk4::prelude::*;
use gtk4::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::shell::{icon_path, Win31Window};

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

pub fn groups() -> Vec<GroupDef> {
    vec![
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
        GroupDef {
            title: "Linux Internet",
            icon: "linux",
            items: linux_apps_in_category(&[
                ("Firefox", "firefox"),
                ("Chromium", "chromium"),
                ("Epiphany (GNOME Web)", "epiphany"),
                ("Thunderbird", "thunderbird"),
                ("Transmission (BT)", "transmission-gtk"),
                ("FileZilla (FTP)", "filezilla"),
                ("Pidgin (IM)", "pidgin"),
                ("HexChat (IRC)", "hexchat"),
                ("Liferea (RSS)", "liferea"),
                ("Discord", "discord"),
                ("Telegram", "telegram-desktop"),
                ("Signal", "signal-desktop"),
            ]),
        },
        GroupDef {
            title: "Linux Games",
            icon: "linux",
            items: linux_apps_in_category(&[
                ("Mines (gnome-mines)", "gnome-mines"),
                ("Solitaire (AisleRiot)", "sol"),
                ("Mahjongg", "gnome-mahjongg"),
                ("Tetravex", "gnome-tetravex"),
                ("Sudoku", "gnome-sudoku"),
                ("Nibbles", "gnome-nibbles"),
                ("Robots", "gnome-robots"),
                ("Tali", "gnome-tali"),
                ("Steam", "steam"),
                ("0 A.D.", "0ad"),
                ("SuperTuxKart", "supertuxkart"),
                ("Minecraft", "minecraft-launcher"),
            ]),
        },
        GroupDef {
            title: "Linux Programming",
            icon: "linux",
            items: linux_apps_in_category(&[
                ("VS Code", "code"),
                ("VSCodium", "codium"),
                ("Geany", "geany"),
                ("Eclipse", "eclipse"),
                ("IntelliJ IDEA", "idea"),
                ("PyCharm", "pycharm"),
                ("Godot Engine", "godot"),
                ("Qt Creator", "qtcreator"),
                ("Glade (UI designer)", "glade"),
                ("DBeaver (SQL)", "dbeaver"),
                ("GDB Frontend", "gdb"),
                ("Git GUI (gitg)", "gitg"),
            ]),
        },
        GroupDef {
            title: "Linux Preferences",
            icon: "linux",
            items: linux_apps_in_category(&[
                ("GNOME Settings", "gnome-control-center"),
                ("Tweaks", "gnome-tweaks"),
                ("KDE System Settings", "systemsettings"),
                ("XFCE Settings", "xfce4-settings-manager"),
                ("LXQt Configuration Center", "lxqt-config"),
                ("MATE Control Center", "mate-control-center"),
                ("Display (arandr)", "arandr"),
                ("Network Connections", "nm-connection-editor"),
                ("Bluetooth", "blueman-manager"),
                ("Sound (pavucontrol)", "pavucontrol"),
                ("Users (gnome-users)", "gnome-user-accounts-panel"),
                ("Power Statistics", "gnome-power-statistics"),
            ]),
        },
        GroupDef {
            title: "Linux Office",
            icon: "linux",
            items: linux_apps_in_category(&[
                ("LibreOffice Writer", "libreoffice --writer"),
                ("LibreOffice Calc", "libreoffice --calc"),
                ("LibreOffice Impress", "libreoffice --impress"),
                ("LibreOffice Draw", "libreoffice --draw"),
                ("LibreOffice Base", "libreoffice --base"),
                ("LibreOffice Math", "libreoffice --math"),
                ("AbiWord", "abiword"),
                ("Gnumeric", "gnumeric"),
                ("Evince (PDF)", "evince"),
                ("Okular (PDF)", "okular"),
                ("GIMP", "gimp"),
                ("Inkscape", "inkscape"),
                ("Blender", "blender"),
            ]),
        },
        GroupDef {
            title: "Linux Multimedia",
            icon: "linux",
            items: linux_apps_in_category(&[
                ("VLC", "vlc"),
                ("mpv", "mpv"),
                ("Totem", "totem"),
                ("Audacity", "audacity"),
                ("Brasero (CD/DVD)", "brasero"),
                ("Cheese (Webcam)", "cheese"),
                ("OBS Studio", "obs"),
                ("Kdenlive", "kdenlive"),
                ("Rhythmbox", "rhythmbox"),
                ("Spotify", "spotify"),
            ]),
        },
        GroupDef {
            title: "Linux Apps",
            icon: "linux",
            items: linux_items(),
        },
        GroupDef {
            title: "Desktop Shortcuts",
            icon: "windows",
            items: user_desktop_shortcuts(),
        },
        GroupDef { title: "StartUp", icon: "windows", items: vec![] },
    ]
}

/// Detected Linux applications brought into a Program Manager group, for
/// the small "Linux Apps" catch-all bucket.
fn linux_items() -> Vec<ItemDef> {
    const CANDIDATES: &[(&str, &str)] = &[
        ("Firefox", "firefox"),
        ("Chromium", "chromium"),
        ("GIMP", "gimp"),
        ("Files (Nautilus)", "nautilus"),
        ("Text Editor (gedit)", "gedit"),
        ("Terminal (xterm)", "xterm"),
        ("Terminal (GNOME)", "gnome-terminal"),
        ("LibreOffice Writer", "libreoffice --writer"),
        ("VLC", "vlc"),
        ("VS Code", "code"),
    ];
    CANDIDATES
        .iter()
        .filter(|(_, cmd)| command_exists(cmd.split_whitespace().next().unwrap()))
        .map(|(title, cmd)| ItemDef {
            title,
            icon: "linux",
            kind: ItemKind::Linux((*cmd).to_string()),
        })
        .collect()
}

/// Build a GroupDef items list from candidates, keeping only those whose
/// command is actually installed (`which`). This is the mechanism behind
/// the "Linux Internet" / "Linux Games" / "Linux Programming" /
/// "Linux Preferences" / "Linux Office" / "Linux Multimedia" groups.
fn linux_apps_in_category(candidates: &[(&'static str, &'static str)]) -> Vec<ItemDef> {
    candidates
        .iter()
        .filter(|(_, cmd)| command_exists(cmd.split_whitespace().next().unwrap()))
        .map(|(title, cmd)| ItemDef {
            title,
            icon: "linux",
            kind: ItemKind::Linux((*cmd).to_string()),
        })
        .collect()
}

/// User-configurable "Desktop Shortcuts" group. Reads
/// `~/.config/open31/shortcuts.ini`:
///
/// ```ini
/// [shortcut]
/// Firefox=firefox
/// My Folder=nautilus /home/user/Documents
/// ```
fn user_desktop_shortcuts() -> Vec<ItemDef> {
    let path = crate::settings::config_dir().join("shortcuts.ini");
    let mut v = vec![];
    if let Ok(s) = std::fs::read_to_string(&path) {
        for line in s.lines() {
            let line = line.trim();
            if let Some((k, val)) = line.split_once('=') {
                let k = k.trim();
                let val = val.trim();
                if !k.is_empty() && !val.is_empty() {
                    // SAFETY: leak to get a 'static — these live for the
                    // program lifetime, OK. Use the fully-qualified path so
                    // `Box` resolves to std::boxed::Box, not gtk4::Box.
                    let title: &'static str = std::boxed::Box::leak(k.to_string().into_boxed_str());
                    let cmd: &'static str = std::boxed::Box::leak(val.to_string().into_boxed_str());
                    v.push(ItemDef { title, icon: "windows", kind: ItemKind::Linux(cmd.to_string()) });
                }
            }
        }
    }
    v
}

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

fn shell_message(text: &str) {
    if let Some(win) = crate::main_window() {
        crate::shell::message(Some(&win), "Program Manager", text);
    }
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
        file.append(Some("Run..."), Some("app.run-dialog"));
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

        let flow = FlowBox::new();
        flow.set_orientation(Orientation::Horizontal);
        flow.set_min_children_per_line(2);
        flow.set_max_children_per_line(3);
        flow.set_selection_mode(SelectionMode::Single);
        flow.set_valign(Align::Start);
        flow.set_hexpand(true);
        crate::a11y::set_label(&flow, &format!("Program items of group {}", g.title));

        for item in &g.items {
            let child = self.make_item(item);
            flow.insert(&child, -1);
        }

        {
            let flow2 = flow.clone();
            flow.connect_child_activated(move |_fb, child| {
                let idx = child.index();
                activate_group_item(&flow2, idx);
            });
        }
        win.set_content(&flow);
        win
    }

    fn make_item(&self, item: &ItemDef) -> FlowBoxChild {
        let child = FlowBoxChild::new();
        child.add_css_class("item31");
        let b = gtk4::Box::new(Orientation::Vertical, 2);
        let img = gtk4::Image::from_file(icon_path(item.icon));
        img.set_pixel_size(32);
        let lbl = gtk4::Label::new(Some(item.title));
        lbl.add_css_class("iconlabel31");
        lbl.set_justify(Justification::Center);
        lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        b.append(&img);
        b.append(&lbl);
        crate::a11y::set_label(&child, &format!("Program item {}: press Enter or double-click to start", item.title));
        child.set_child(Some(&b));
        child
    }
}

fn activate_group_item(flow: &FlowBox, idx: i32) {
    if let Some(child) = flow.child_at_index(idx) {
        if let Some(boxb) = child.child().and_then(|c| c.downcast::<gtk4::Box>().ok()) {
            let mut it = boxb.first_child();
            while let Some(w) = it {
                it = w.next_sibling();
                if let Some(lbl) = w.downcast_ref::<gtk4::Label>() {
                    let t = lbl.text().to_string();
                    crate::a11y::announce(&format!("Starting {}", t));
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
