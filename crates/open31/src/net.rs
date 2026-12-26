//! X11 helpers for the Program Manager: window-manager detection (marco
//! must be running — Open31 warns when it is not), the EWMH client list
//! for the Task List, and activate / close client messages.
//!
//! This is NOT a window manager — Open31 v1.0.0 ships no built-in WM any
//! more (project-owner decision: marco is the window manager). These are
//! read-mostly EWMH queries only.

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, Window};
use x11rb::rust_connection::RustConnection;

/// One entry of the Task List.
#[derive(Clone, Debug)]
pub struct Task {
    pub window: Window,
    pub title: String,
}

fn connect() -> Option<(RustConnection, Window)> {
    let (conn, screen) = RustConnection::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    Some((conn, root))
}

fn atom(conn: &RustConnection, name: &str) -> Option<u32> {
    conn.intern_atom(false, name.as_bytes())
        .ok()?
        .reply()
        .ok()
        .map(|r| r.atom)
}

fn get_u32s(conn: &RustConnection, win: Window, prop: &str) -> Option<Vec<u32>> {
    let a = atom(conn, prop)?;
    let reply = conn
        .get_property(false, win, a, AtomEnum::WINDOW, 0, 1024)
        .ok()?
        .reply()
        .ok()?;
    Some(
        reply
            .value
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect(),
    )
}

fn get_text(conn: &RustConnection, win: Window) -> Option<String> {
    // _NET_WM_NAME (UTF-8) first, WM_NAME fallback.
    for prop in ["_NET_WM_NAME", "WM_NAME"] {
        let a = atom(conn, prop)?;
        let reply = conn
            .get_property(false, win, a, AtomEnum::ANY, 0, 512)
            .ok()?
            .reply()
            .ok()?;
        if !reply.value.is_empty() {
            let end = reply
                .value
                .iter()
                .position(|b| *b == 0)
                .unwrap_or(reply.value.len());
            return Some(String::from_utf8_lossy(&reply.value[..end]).into_owned());
        }
    }
    None
}

/// Is an EWMH-compliant window manager running (marco)? True when the
/// root window carries `_NET_SUPPORTING_WM_CHECK` or someone owns WM_S0.
pub fn wm_running() -> bool {
    let Some((conn, root)) = connect() else {
        return false;
    };
    if let Some(a) = atom(&conn, "_NET_SUPPORTING_WM_CHECK") {
        if let Ok(req) = conn.get_property(false, root, a, AtomEnum::WINDOW, 0, 1) {
            if let Ok(rep) = req.reply() {
                if !rep.value.is_empty() {
                    return true;
                }
            }
        }
    }
    if let Some(wm_s0) = atom(&conn, "WM_S0") {
        if let Ok(req) = conn.get_selection_owner(wm_s0) {
            if let Ok(rep) = req.reply() {
                if rep.owner != x11rb::NONE {
                    return true;
                }
            }
        }
    }
    false
}

/// The acceptable-window filter: skip docks, desktops, splash screens,
/// menus, notifications and tooltips (the set marco's Alt+Tab skips too).
fn acceptable(conn: &RustConnection, win: Window) -> bool {
    let Some(types) = get_u32s(conn, win, "_NET_WM_WINDOW_TYPE") else {
        return true;
    };
    let skip = [
        "_NET_WM_WINDOW_TYPE_DOCK",
        "_NET_WM_WINDOW_TYPE_DESKTOP",
        "_NET_WM_WINDOW_TYPE_SPLASH",
        "_NET_WM_WINDOW_TYPE_MENU",
        "_NET_WM_WINDOW_TYPE_NOTIFICATION",
        "_NET_WM_WINDOW_TYPE_TOOLTIP",
        "_NET_WM_WINDOW_TYPE_COMBO",
        "_NET_WM_WINDOW_TYPE_DND",
    ];
    let skip_atoms: Vec<Option<u32>> = skip.iter().map(|n| atom(conn, n)).collect();
    !types
        .iter()
        .any(|t| skip_atoms.contains(&Some(*t)))
}

/// The Task-List contents: every acceptable client window, in
/// `_NET_CLIENT_LIST` order.
pub fn client_list() -> Vec<Task> {
    let Some((conn, root)) = connect() else {
        return Vec::new();
    };
    let clients = get_u32s(&conn, root, "_NET_CLIENT_LIST").unwrap_or_default();
    let mut out = Vec::new();
    for w in clients {
        let win = w as Window;
        if !acceptable(&conn, win) {
            continue;
        }
        let title = get_text(&conn, win).unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        out.push(Task { window: win, title });
    }
    out
}

fn client_message(conn: &RustConnection, root: Window, target: Window, name: &str, data: [u32; 5]) {
    let Some(msg_type) = atom(conn, name) else {
        return;
    };
    let ev = ClientMessageEvent {
        response_type: x11rb::protocol::xproto::CLIENT_MESSAGE_EVENT,
        format: 32,
        sequence: 0,
        window: target,
        type_: msg_type,
        data: x11rb::protocol::xproto::ClientMessageData::from(data),
    };
    let mask = EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT;
    let _ = conn.send_event(false, root, mask, ev);
    let _ = conn.flush();
}

/// Switch to a window (raise it and give it focus). Also maps the window
/// when it is iconized/minimized.
pub fn activate(win: Window) {
    let Some((conn, root)) = connect() else {
        return;
    };
    let _ = conn.map_window(win);
    client_message(&conn, root, win, "_NET_ACTIVE_WINDOW", [1, 0, 0, 0, 0]);
}

/// Politely ask a window to close (`_NET_CLOSE_WINDOW`).
pub fn close_client(win: Window) {
    let Some((conn, root)) = connect() else {
        return;
    };
    client_message(&conn, root, win, "_NET_CLOSE_WINDOW", [0, 0, 0, 0, 0]);
}
