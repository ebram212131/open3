//! X11 helpers for the Program Manager: window-manager detection (marco
//! must be running — the session module starts it), the EWMH client list
//! for the Task List, activate / close client messages, and the small
//! X11 tricks the notification toasts need (absolute move, keep above).
//!
//! This is NOT a window manager — Open31 ships no built-in WM
//! (project-owner decision: marco is the window manager). These are
//! read-mostly EWMH queries only.

use gtk4::prelude::*;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, Window};
use x11rb::rust_connection::RustConnection;

/// The X11 backend API of GDK is not exposed through the gtk4-rs
/// bindings; the symbol lives in the already-linked libgtk-4 whenever
/// the X11 backend is in use. Guarded by `x11_backend()` before use.
mod gdk_x11_ffi {
    use std::os::raw::c_ulong;
    extern "C" {
        pub fn gdk_x11_surface_get_xid(surface: *mut std::ffi::c_void) -> c_ulong;
    }
}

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

/// The name of the running window manager ("Marco", "Mutter", …) — read
/// the EWMH way: root's `_NET_SUPPORTING_WM_CHECK` names a child window
/// owned by the WM which carries `_NET_WM_NAME` / `WM_NAME`. `Some("")`
/// means "a WM is running but tells no name".
pub fn wm_name() -> Option<String> {
    let (conn, root) = connect()?;
    let check = atom(&conn, "_NET_SUPPORTING_WM_CHECK")?;
    let reply = conn
        .get_property(false, root, check, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    if reply.value.is_empty() {
        // EWMH check absent — a pre-EWMH WM may still own WM_S0.
        let wm_s0 = atom(&conn, "WM_S0")?;
        let owner = conn.get_selection_owner(wm_s0).ok()?.reply().ok()?;
        if owner.owner != x11rb::NONE {
            return Some(String::new());
        }
        return None;
    }
    let wm_win = u32::from_le_bytes([
        reply.value[0],
        reply.value[1],
        reply.value[2],
        reply.value[3],
    ]) as Window;
    Some(get_text(&conn, wm_win).unwrap_or_default())
}

/// True when the current GDK backend is X11 (toasts and the EWMH
/// helpers only make sense there — Open31 is an X11 desktop).
fn x11_backend(win: &impl IsA<gtk4::Native>) -> bool {
    let Some(surface) = win.surface() else {
        return false;
    };
    surface
        .display()
        .type_()
        .name()
        .to_string()
        .contains("X11Display")
}

/// The X window id of a mapped GTK window (X11 backend only).
fn xid_of(win: &impl IsA<gtk4::Native>) -> Option<Window> {
    if !x11_backend(win) {
        return None;
    }
    let surface = win.surface()?;
    let xid = unsafe {
        gdk_x11_ffi::gdk_x11_surface_get_xid(surface.as_ptr() as *mut std::ffi::c_void)
    };
    Some(xid as Window)
}

/// Park a window at an absolute position and keep it above others
/// (used by the notification toasts). marco ignores plain client
/// ConfigureWindow moves, so the EWMH way is used instead: the
/// `_NET_MOVERESIZE_WINDOW` root client message (the same one wmctrl
/// sends), with a WM_NORMAL_HINTS USPosition claim as a fallback for
/// WMs that only honour hints at mapping time.
pub fn place_window(win: &impl IsA<gtk4::Native>, x: i32, y: i32, w: i32, h: i32) {
    use x11rb::protocol::xproto::{ClientMessageData, PropMode};
    use x11rb::wrapper::ConnectionExt;
    let Some(xid) = xid_of(win) else {
        return;
    };
    let Some((conn, root)) = connect() else {
        return;
    };
    let Some(hints) = atom(&conn, "WM_NORMAL_HINTS") else {
        return;
    };
    // XSizeHints (18 CARD32): flags, pad, x, y, w, h, …
    // USPosition 0x1 | USSize 0x2 — "the user chose this position".
    let data: [u32; 18] = [
        0x1 | 0x2, 0, x as u32, y as u32, w as u32, h as u32, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0,
    ];
    let prop = conn.change_property32(
        PropMode::REPLACE,
        xid,
        hints,
        x11rb::protocol::xproto::AtomEnum::WM_SIZE_HINTS,
        &data,
    );
    if prop.is_err() {
        return;
    }

    // _NET_MOVERESIZE_WINDOW: l[0] = gravity (low byte) | flag bits
    // 1<<8 (x), 1<<9 (y) | source indication 2 << 12 (pager/taskbar —
    // the shell placing its own toasts; an "application" source is
    // treated like a client move request and ignored by marco).
    let Some(mt) = atom(&conn, "_NET_MOVERESIZE_WINDOW") else {
        return;
    };
    let ev = ClientMessageEvent {
        response_type: x11rb::protocol::xproto::CLIENT_MESSAGE_EVENT,
        format: 32,
        sequence: 0,
        window: xid,
        type_: mt,
        data: ClientMessageData::from([
            (1u32 << 8) | (1u32 << 9) | (2u32 << 12),
            x as u32,
            y as u32,
            0,
            0,
        ]),
    };
    let mask = EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT;
    let _ = conn.send_event(false, root, mask, ev);
    let _ = conn.flush();
}

/// Put a top-level window of this process into the _NET_WM_STATE_ABOVE
/// state (toasts must never be buried under other windows).
pub fn keep_window_above(win: &impl IsA<gtk4::Native>) {
    let Some(xid) = xid_of(win) else {
        return;
    };
    let Some((conn, root)) = connect() else {
        return;
    };
    let Some(above) = atom(&conn, "_NET_WM_STATE_ABOVE") else {
        return;
    };
    let Some(state) = atom(&conn, "_NET_WM_STATE") else {
        return;
    };
    let ev = ClientMessageEvent {
        response_type: x11rb::protocol::xproto::CLIENT_MESSAGE_EVENT,
        format: 32,
        sequence: 0,
        window: xid,
        type_: state,
        data: x11rb::protocol::xproto::ClientMessageData::from([
            1, above, 0, 0, 0,
        ]),
    };
    let mask = EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT;
    let _ = conn.send_event(false, root, mask, ev);
    let _ = conn.flush();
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
