//! Built-in Open31 applications (3.1 program manager items).

pub mod calc;
pub mod cardfile;
pub mod clock;
pub mod control;
pub mod display;
pub mod dos;
pub mod keyboard;
pub mod mouse;
pub mod network;
pub mod notepad;
pub mod write;

use crate::shell::Win31Window;

#[derive(Clone, Copy, Debug)]
pub enum App {
    Notepad,
    Clock,
    Calculator,
    FileManager,
    ControlPanel,
    DosPrompt,
    TerminalApp,
    // --- new in 0.2 ---
    Cardfile,
    Write,
    DisplaySettings,
    KeyboardSettings,
    MouseSettings,
    NetworkSettings,
}

pub fn launch(kind: App, title: &str) -> Option<std::rc::Rc<Win31Window>> {
    let fixed = crate::desktop_fixed()?;
    let win = match kind {
        App::Notepad => notepad::open(&fixed, title),
        App::Clock => clock::open(&fixed, title),
        App::Calculator => calc::open(&fixed, title),
        App::FileManager => crate::winfile::open(&fixed, title),
        App::ControlPanel => control::open(&fixed, title),
        App::DosPrompt => dos::open(&fixed, "MS-DOS Prompt", "msdos"),
        App::TerminalApp => dos::open(&fixed, "Terminal Emulator", "terminal"),
        App::Cardfile => cardfile::open(&fixed, "Cardfile"),
        App::Write => write::open(&fixed, "Write"),
        App::DisplaySettings => display::open(&fixed, "Display"),
        App::KeyboardSettings => keyboard::open(&fixed, "Keyboard"),
        App::MouseSettings => mouse::open(&fixed, "Mouse"),
        App::NetworkSettings => network::open(&fixed, "Network"),
    };
    // v0.4 accessibility: move keyboard focus into the freshly opened
    // window and announce it, so Orca reads the new window instead of
    // continuing on the desktop (blind-user bug of v0.3).
    win.focus_window();
    Some(win)
}
