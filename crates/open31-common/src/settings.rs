//! Persistent settings for Open31 (`~/.config/open31/settings.ini`).

use std::cell::RefCell;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    Light,
    Dark,
    HighContrast,
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub screen_reader: bool,
    pub sounds: bool,
    /// Notifications: Do Not Disturb (no popup / sound / speech for new
    /// notifications — they still land in the Notifications group)
    pub dnd: bool,
    pub auto_arrange: bool,
    pub save_on_exit: bool,
    /// UI scaling percentage (100/125/150/200)
    pub scale: i32,
    /// Colour scheme of the shell
    pub scheme: Scheme,
    /// Mouse: left/right swap
    pub mouse_swapped: bool,
    /// Mouse: double-click threshold (ms)
    pub dbl_click_ms: i32,
    /// Mouse: pointer speed multiplier (1..=10)
    pub pointer_speed: f32,
    /// Keyboard: comma-separated XKB layout ids (e.g. "us,ir")
    pub layouts: String,
    /// Keyboard: typematic rate (chars/sec)
    pub kb_rate: i32,
    /// Keyboard: typematic delay (ms)
    pub kb_delay: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            screen_reader: false,
            sounds: true,
            dnd: false,
            auto_arrange: true,
            save_on_exit: true,
            scale: 100,
            scheme: Scheme::Light,
            mouse_swapped: false,
            dbl_click_ms: 400,
            pointer_speed: 5.0,
            layouts: "us".to_string(),
            kb_rate: 20,
            kb_delay: 250,
        }
    }
}

thread_local! {
    static SETTINGS: RefCell<Settings> = RefCell::new(load());
}

pub fn config_dir() -> PathBuf {
    let mut p = match std::env::var("XDG_CONFIG_HOME") {
        Ok(v) => PathBuf::from(v),
        Err(_) => PathBuf::from(format!(
            "{}/.config",
            std::env::var("HOME").unwrap_or_default()
        )),
    };
    p.push("open31");
    let _ = std::fs::create_dir_all(&p);
    p
}

fn config_path() -> PathBuf {
    config_dir().join("settings.ini")
}

pub fn load() -> Settings {
    let mut s = Settings::default();
    if let Ok(text) = std::fs::read_to_string(config_path()) {
        for line in text.lines() {
            let line = line.trim();
            if let Some((k, v)) = line.split_once('=') {
                let val = v.trim();
                let on = val.eq_ignore_ascii_case("true") || val == "1";
                match k.trim() {
                    "screen_reader" => s.screen_reader = on,
                    "sounds" => s.sounds = on,
                    "dnd" => s.dnd = on,
                    "auto_arrange" => s.auto_arrange = on,
                    "save_on_exit" => s.save_on_exit = on,
                    "scale" => s.scale = val.parse().unwrap_or(100),
                    "scheme" => {
                        s.scheme = match val {
                            "dark" => Scheme::Dark,
                            "hc" => Scheme::HighContrast,
                            _ => Scheme::Light,
                        };
                    }
                    "mouse_swapped" => s.mouse_swapped = on,
                    "dbl_click_ms" => s.dbl_click_ms = val.parse().unwrap_or(400),
                    "pointer_speed" => s.pointer_speed = val.parse().unwrap_or(5.0),
                    "layouts" => s.layouts = val.to_string(),
                    "kb_rate" => s.kb_rate = val.parse().unwrap_or(20),
                    "kb_delay" => s.kb_delay = val.parse().unwrap_or(250),
                    _ => {}
                }
            }
        }
    }
    s
}

pub fn get() -> Settings {
    SETTINGS.with(|s| s.borrow().clone())
}

pub fn with_mut<F: FnOnce(&mut Settings)>(f: F) {
    SETTINGS.with(|s| f(&mut s.borrow_mut()));
    save();
}

pub fn save() {
    SETTINGS.with(|s| {
        let s = s.borrow();
        let scheme_str = match s.scheme {
            Scheme::Light => "light",
            Scheme::Dark => "dark",
            Scheme::HighContrast => "hc",
        };
        let text = format!(
            "screen_reader={}\nsounds={}\ndnd={}\nauto_arrange={}\nsave_on_exit={}\n\
             scale={}\nscheme={}\n\
             mouse_swapped={}\ndbl_click_ms={}\npointer_speed={}\n\
             layouts={}\nkb_rate={}\nkb_delay={}\n",
            s.screen_reader,
            s.sounds,
            s.dnd,
            s.auto_arrange,
            s.save_on_exit,
            s.scale,
            scheme_str,
            s.mouse_swapped,
            s.dbl_click_ms,
            s.pointer_speed,
            s.layouts,
            s.kb_rate,
            s.kb_delay,
        );
        let _ = std::fs::write(config_path(), text);
    });
}
