//! open31's built-in EWMH window manager.
//!
//! Why this exists
//! ---------------
//! Open31 is a Windows 3.1-style desktop shell that draws its OWN
//! titlebars, menus and MDI children on top of GTK4. It therefore does
//! not want any external WM (mutter, kwin, openbox…) drawing decorations
//! or moving its windows.
//!
//! But GTK4 needs a WM in two important ways:
//!
//!   1. The first time a top-level window is mapped, the X server sends
//!      a MapRequest to the WM (not a MapNotify). If no WM is running,
//!      the request just hangs and the window never appears on screen.
//!   2. EWMH atoms like `_NET_SUPPORTED`, `_NET_ACTIVE_WINDOW` and
//!      `_NET_CLIENT_LIST` are what `xdotool`, AT-SPI (Orca), GNOME
//!      Shell and every modern accessibility / automation tool probe
//!      to discover the active window. Without them, `xdotool
//!      getactivewindow` returns "Your windowmanager claims not to
//!      support _NET_ACTIVE_WINDOW" — which is exactly the failure we
//!      hit while testing the v0.2.0 AppImage under Xvfb.
//!
//! So this module does the absolute minimum a WM has to do for Open31
//! to work as a real session:
//!
//!   * Grant every `MapRequest` and `ConfigureRequest` as-is — windows
//!     position and size themselves. No decorations, no overrides.
//!   * Track `_NET_ACTIVE_WINDOW` and `_NET_CLIENT_LIST` so AT-SPI /
//!     xdotool can find the focused window.
//!   * Advertise `_NET_SUPPORTED` so clients know we speak EWMH.
//!   * Forward `_NET_CLOSE_WINDOW` to clients as a graceful `WM_DELETE_WINDOW`
//!     ClientMessage so Log Off / Shut Down from the tray can close apps.
//!   * Honour `_NET_REQUEST_FRAME_EXTENTS` (return all zeros) so GTK4
//!     does not try to add client-side shadows.
//!
//! That's it. `main()` spawns this in a background thread right before
//! starting the GTK main loop, so a single `open31` binary is the entire
//! session: shell + WM + apps.

use std::collections::HashSet;

use x11rb::connection::Connection as _;
use x11rb::errors::ReplyError;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    self, ClientMessageEvent, ConfigureRequestEvent, EventMask, MapRequestEvent, Window,
};
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{CURRENT_TIME, NONE};

/// All the EWMH atoms we read or write, interned once at startup.
struct Atoms {
    net_supported: u32,
    net_active_window: u32,
    net_client_list: u32,
    net_client_list_stacking: u32,
    net_close_window: u32,
    net_request_frame_extents: u32,
    net_frame_extents: u32,
    net_wm_name: u32,
    utf8_string: u32,
    wm_protocols: u32,
    wm_delete_window: u32,
    wm_state: u32,
}

impl Atoms {
    fn intern(conn: &RustConnection) -> Result<Self, ReplyError> {
        let one = |name: &str| -> Result<u32, ReplyError> {
            let cookie = conn.intern_atom(false, name.as_bytes())?;
            Ok(cookie.reply()?.atom)
        };
        Ok(Atoms {
            net_supported: one("_NET_SUPPORTED")?,
            net_active_window: one("_NET_ACTIVE_WINDOW")?,
            net_client_list: one("_NET_CLIENT_LIST")?,
            net_client_list_stacking: one("_NET_CLIENT_LIST_STACKING")?,
            net_close_window: one("_NET_CLOSE_WINDOW")?,
            net_request_frame_extents: one("_NET_REQUEST_FRAME_EXTENTS")?,
            net_frame_extents: one("_NET_FRAME_EXTENTS")?,
            net_wm_name: one("_NET_WM_NAME")?,
            utf8_string: one("UTF8_STRING")?,
            wm_protocols: one("WM_PROTOCOLS")?,
            wm_delete_window: one("WM_DELETE_WINDOW")?,
            wm_state: one("WM_STATE")?,
        })
    }
}

/// Entry point — spawn this in a background thread from main().
pub fn run() {
    if let Err(e) = run_inner() {
        eprintln!("open31-wm: {}", e);
    }
}

fn run_inner() -> Result<(), String> {
    let (conn, screen_num) = x11rb::connect(None).map_err(|e| format!("connect: {}", e))?;

    // Take the WM selection so a second WM refuses to start.
    let wm_sn = format!("WM_S{}", screen_num);
    let wm_sn_atom = conn
        .intern_atom(false, wm_sn.as_bytes())
        .map_err(|e| format!("intern WM_S: {}", e))?
        .reply()
        .map_err(|e| format!("WM_S reply: {}", e))?
        .atom;
    let root = conn.setup().roots[screen_num].root;
    let _ = conn.set_selection_owner(root, wm_sn_atom, CURRENT_TIME);
    let _ = conn.flush();
    // v0.4: verify we REALLY own the WM selection. When Open31 runs inside
    // an existing desktop session (GNOME/KDE running mutter/kwin), we must
    // NOT grab global keys — that would steal the host's Alt+Tab.
    let we_are_the_wm = conn
        .get_selection_owner(wm_sn_atom)
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| r.owner == root)
        .unwrap_or(false);

    let atoms = Atoms::intern(&conn).map_err(|e| format!("atoms: {}", e))?;

    // Advertise _NET_SUPPORTED and the initial empty client lists on the root.
    let supported: [u32; 7] = [
        atoms.net_supported,
        atoms.net_active_window,
        atoms.net_client_list,
        atoms.net_client_list_stacking,
        atoms.net_close_window,
        atoms.net_request_frame_extents,
        atoms.net_frame_extents,
    ];
    let _ = conn.change_property32(
        xproto::PropMode::REPLACE,
        root,
        atoms.net_supported,
        u32::from(xproto::AtomEnum::ATOM),
        &supported,
    );
    let _ = update_client_list(&conn, root, &atoms, &[]);
    let _ = set_active_window(&conn, root, &atoms, NONE);

    // SubstructureRedirectMask → MapRequest / ConfigureRequest come to us.
    // SubstructureNotifyMask → MapNotify / DestroyNotify for child windows.
    // KeyPressMask → the Alt+Tab passive grabs below deliver here.
    let mut mask = EventMask::SUBSTRUCTURE_REDIRECT
        | EventMask::SUBSTRUCTURE_NOTIFY
        | EventMask::STRUCTURE_NOTIFY;
    if we_are_the_wm {
        mask |= EventMask::KEY_PRESS;
    }
    let _ = conn.change_window_attributes(
        root,
        &xproto::ChangeWindowAttributesAux::new().event_mask(mask),
    );

    // v0.4 accessibility: grab Alt+Tab / Shift+Alt+Tab on the root so the
    // blind user can cycle real top-level windows (the shell + every
    // program launched from Run / File Manager / groups). Only when we
    // own the WM selection (i.e. Open31 IS the session window manager).
    let tab_keycode = if we_are_the_wm {
        match find_tab_keycode(&conn) {
            Some(kc) => {
                for mods in [
                    xproto::ModMask::M1,
                    xproto::ModMask::M1 | xproto::ModMask::M2,
                    xproto::ModMask::M1 | xproto::ModMask::LOCK,
                    xproto::ModMask::M1 | xproto::ModMask::M2 | xproto::ModMask::LOCK,
                ] {
                    let _ = conn.grab_key(
                        false,
                        root,
                        mods,
                        kc,
                        xproto::GrabMode::ASYNC,
                        xproto::GrabMode::ASYNC,
                    );
                    let _ = conn.grab_key(
                        false,
                        root,
                        mods | xproto::ModMask::SHIFT,
                        kc,
                        xproto::GrabMode::ASYNC,
                        xproto::GrabMode::ASYNC,
                    );
                }
                let _ = conn.flush();
                Some(kc)
            }
            None => {
                eprintln!("open31-wm: Tab keycode not found; Alt+Tab grab skipped");
                None
            }
        }
    } else {
        None
    };

    // Re-parent / map pre-existing windows.
    let pre_existing: Vec<Window> = match conn.query_tree(root) {
        Ok(cookie) => match cookie.reply() {
            Ok(r) => r.children,
            Err(_) => vec![],
        },
        Err(_) => vec![],
    };
    for child in pre_existing {
        let keep = match conn.get_window_attributes(child) {
            Ok(cookie) => match cookie.reply() {
                Ok(attrs) => !attrs.override_redirect,
                Err(_) => false,
            },
            Err(_) => false,
        };
        if keep {
            let _ = conn.map_window(child);
        }
    }
    let _ = conn.flush();

    eprintln!("open31-wm: ready on screen {}", screen_num);

    let mut managed: HashSet<Window> = HashSet::new();
    // v0.4: creation order of managed clients (stable Alt+Tab cycle order).
    let mut order: Vec<Window> = Vec::new();
    let mut active: Window = NONE;
    loop {
        let event = match conn.wait_for_event() {
            Ok(e) => e,
            Err(e) => {
                eprintln!("open31-wm: connection error: {}", e);
                return Err(format!("connection: {}", e));
            }
        };
        match event {
            Event::KeyPress(ev) => {
                // Alt+Tab (Shift+Alt+Tab = reverse). The passive grabs only
                // exist when we are the session WM.
                if let Some(kc) = tab_keycode {
                    if ev.detail == kc && ev.state.contains(xproto::KeyButMask::MOD1) {
                        let backward = ev.state.contains(xproto::KeyButMask::SHIFT);
                        cycle_active_window(
                            &conn,
                            root,
                            &atoms,
                            &order,
                            &mut active,
                            backward,
                        );
                    }
                }
            }
            Event::MapRequest(ev) => {
                handle_map_request(&conn, root, &atoms, &mut managed, &mut order, &mut active, ev);
            }
            Event::ConfigureRequest(ev) => {
                handle_configure_request(&conn, &ev);
            }
            Event::MapNotify(ev) => {
                if !ev.override_redirect && managed.insert(ev.window) {
                    order.push(ev.window);
                    let v: Vec<Window> = managed.iter().copied().collect();
                    let _ = update_client_list(&conn, root, &atoms, &v);
                    // If nothing is active yet, focus this window so
                    // _NET_ACTIVE_WINDOW is set and AT-SPI / xdotool can
                    // find it. GTK never sends us a _NET_ACTIVE_WINDOW
                    // ClientMessage on its own at startup.
                    if active == NONE {
                        active = ev.window;
                        let _ = set_active_window(&conn, root, &atoms, active);
                        let _ = conn.set_input_focus(
                            xproto::InputFocus::POINTER_ROOT,
                            ev.window,
                            CURRENT_TIME,
                        );
                        let _ = conn.flush();
                    }
                }
            }
            Event::UnmapNotify(ev) => {
                if managed.remove(&ev.window) {
                    order.retain(|w| *w != ev.window);
                    let v: Vec<Window> = managed.iter().copied().collect();
                    let _ = update_client_list(&conn, root, &atoms, &v);
                    if active == ev.window {
                        active = NONE;
                        let _ = set_active_window(&conn, root, &atoms, NONE);
                    }
                }
            }
            Event::DestroyNotify(ev) => {
                if managed.remove(&ev.window) {
                    order.retain(|w| *w != ev.window);
                    let v: Vec<Window> = managed.iter().copied().collect();
                    let _ = update_client_list(&conn, root, &atoms, &v);
                    if active == ev.window {
                        active = NONE;
                        let _ = set_active_window(&conn, root, &atoms, NONE);
                    }
                }
            }
            Event::ClientMessage(ev) => {
                handle_client_message(&conn, root, &atoms, &mut active, &ev);
            }
            _ => {
                // Ignore everything else.
            }
        }
    }
}

/// v0.4: locate the keycode whose first keysym is XK_Tab (0xFF09).
fn find_tab_keycode(conn: &RustConnection) -> Option<u8> {
    let setup = conn.setup();
    let min = setup.min_keycode;
    let max = setup.max_keycode;
    if max < min {
        return None;
    }
    let count = (max - min + 1) as u8;
    let reply = conn
        .get_keyboard_mapping(min, count)
        .ok()?
        .reply()
        .ok()?;
    let per = reply.keysyms_per_keycode as usize;
    if per == 0 {
        return None;
    }
    for (i, chunk) in reply.keysyms.chunks(per).enumerate() {
        if chunk.first() == Some(&0xFF09) {
            return Some(min + i as u8);
        }
    }
    None
}

/// v0.4: focus the next (or previous) managed top-level window and update
/// _NET_ACTIVE_WINDOW, so Alt+Tab works for the blind user in the Open31
/// session (Orca announces the newly focused window via AT-SPI focus
/// events; xdotool / EWMH tools see the change too).
fn cycle_active_window(
    conn: &RustConnection,
    root: Window,
    atoms: &Atoms,
    order: &[Window],
    active: &mut Window,
    backward: bool,
) {
    if order.len() < 2 {
        return;
    }
    let cur = order.iter().position(|w| *w == *active);
    let n = order.len();
    let next_idx = match cur {
        None => 0,
        Some(i) => {
            if backward {
                (i + n - 1) % n
            } else {
                (i + 1) % n
            }
        }
    };
    let next = order[next_idx];
    let _ = conn.configure_window(
        next,
        &xproto::ConfigureWindowAux::new().stack_mode(xproto::StackMode::ABOVE),
    );
    let _ = conn.set_input_focus(xproto::InputFocus::POINTER_ROOT, next, CURRENT_TIME);
    *active = next;
    let _ = set_active_window(conn, root, atoms, next);
    let _ = conn.flush();
}

fn handle_map_request(
    conn: &RustConnection,
    root: Window,
    atoms: &Atoms,
    managed: &mut HashSet<Window>,
    order: &mut Vec<Window>,
    active: &mut Window,
    ev: MapRequestEvent,
) {
    let _ = conn.map_window(ev.window);
    let was_new = managed.insert(ev.window);
    if was_new {
        order.push(ev.window);
        let v: Vec<Window> = managed.iter().copied().collect();
        let _ = update_client_list(conn, root, atoms, &v);
        // Auto-focus the first window so _NET_ACTIVE_WINDOW is set.
        if *active == NONE {
            *active = ev.window;
            let _ = set_active_window(conn, root, atoms, *active);
            let _ = conn.set_input_focus(
                xproto::InputFocus::POINTER_ROOT,
                ev.window,
                CURRENT_TIME,
            );
        }
    }
    let _ = conn.flush();
}

fn handle_configure_request(conn: &RustConnection, ev: &ConfigureRequestEvent) {
    // GTK4, after a top-level window is mapped for the first time under a
    // minimal WM that does not reparent, sometimes sends a ConfigureRequest
    // with width=1 height=1 (its GdkSurface has not been size-allocated
    // yet). If we grant that request verbatim, the Program Manager shrinks
    // to 1x1 and the whole desktop becomes unusable. So if the requested
    // width or height is suspiciously tiny (≤2 px), keep the window's
    // current geometry instead.
    let mut aux = xproto::ConfigureWindowAux::from_configure_request(ev);
    if ev.width <= 2 || ev.height <= 2 {
        let geom_ok = match conn.get_geometry(ev.window) {
            Ok(cookie) => match cookie.reply() {
                Ok(g) => Some(g),
                Err(_) => None,
            },
            Err(_) => None,
        };
        if let Some(geom) = geom_ok {
            aux = aux
                .x(i32::from(geom.x))
                .y(i32::from(geom.y))
                .width(u32::from(geom.width))
                .height(u32::from(geom.height));
        }
    }
    if let Err(e) = conn.configure_window(ev.window, &aux) {
        eprintln!("open31-wm: configure_window error: {}", e);
    }
    let _ = conn.flush();
}

fn handle_client_message(
    conn: &RustConnection,
    root: Window,
    atoms: &Atoms,
    active: &mut Window,
    ev: &ClientMessageEvent,
) {
    if ev.type_ == atoms.net_active_window {
        let w = ev.data.as_data32()[2];
        let _ = conn.set_input_focus(xproto::InputFocus::POINTER_ROOT, w, CURRENT_TIME);
        *active = w;
        let _ = set_active_window(conn, root, atoms, w);
        let _ = conn.flush();
    } else if ev.type_ == atoms.net_request_frame_extents {
        // Reply with all-zero extents: no decoration.
        let extents: [u32; 4] = [0, 0, 0, 0]; // left, right, top, bottom
        let _ = conn.change_property32(
            xproto::PropMode::REPLACE,
            ev.window,
            atoms.net_frame_extents,
            u32::from(xproto::AtomEnum::CARDINAL),
            &extents,
        );
        let _ = conn.flush();
    } else if ev.type_ == atoms.net_close_window {
        // Send WM_DELETE_WINDOW to the target window, gracefully.
        send_wm_delete(conn, ev.window, atoms);
        let _ = conn.flush();
    }
}

/// Write `_NET_CLIENT_LIST` (and `_NET_CLIENT_LIST_STACKING`) on the root.
fn update_client_list(
    conn: &RustConnection,
    root: Window,
    atoms: &Atoms,
    wins: &[Window],
) -> Result<(), ReplyError> {
    conn.change_property32(
        xproto::PropMode::REPLACE,
        root,
        atoms.net_client_list,
        u32::from(xproto::AtomEnum::WINDOW),
        wins,
    )?;
    conn.change_property32(
        xproto::PropMode::REPLACE,
        root,
        atoms.net_client_list_stacking,
        u32::from(xproto::AtomEnum::WINDOW),
        wins,
    )?;
    Ok(())
}

/// Write `_NET_ACTIVE_WINDOW` on the root. Pass `NONE` for "no active".
fn set_active_window(
    conn: &RustConnection,
    root: Window,
    atoms: &Atoms,
    w: u32,
) -> Result<(), ReplyError> {
    conn.change_property32(
        xproto::PropMode::REPLACE,
        root,
        atoms.net_active_window,
        u32::from(xproto::AtomEnum::WINDOW),
        &[w],
    )?;
    Ok(())
}

/// Send a graceful `WM_DELETE_WINDOW` ClientMessage to the target window.
fn send_wm_delete(conn: &RustConnection, w: Window, atoms: &Atoms) {
    let msg = ClientMessageEvent::new(
        32,
        w,
        atoms.wm_protocols,
        [atoms.wm_delete_window, CURRENT_TIME, 0, 0, 0],
    );
    let _ = conn.send_event(false, w, EventMask::NO_EVENT, msg);
}

/// Helper used by main() to spawn the WM in a background thread.
pub fn spawn() {
    std::thread::Builder::new()
        .name("open31-wm".to_string())
        .spawn(run)
        .expect("failed to spawn WM thread");
    // Give the WM a moment to take the WM_S selection before GTK starts
    // mapping windows — otherwise the very first MapRequest might be
    // granted by the X server directly (no WM yet) and never reach us.
    std::thread::sleep(std::time::Duration::from_millis(150));
}
