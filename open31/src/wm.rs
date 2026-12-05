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
use std::time::{Duration, Instant};

use gtk4::glib;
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
    net_wm_pid: u32,
    net_wm_window_type: u32,
    net_wm_window_type_dialog: u32,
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
            net_wm_pid: one("_NET_WM_PID")?,
            net_wm_window_type: one("_NET_WM_WINDOW_TYPE")?,
            net_wm_window_type_dialog: one("_NET_WM_WINDOW_TYPE_DIALOG")?,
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
    // blind user can cycle windows. v0.4.3 (project-owner request): ALSO
    // grab Alt+F4 — it must close the active window, and when Program
    // Manager is active it must open the classic Exit Windows dialog.
    // Only when we own the WM selection (i.e. Open31 IS the session WM).
    let (tab_keycode, f4_keycode) = if we_are_the_wm {
        let tab = find_keycode(&conn, 0xFF09); // XK_Tab
        let f4 = find_keycode(&conn, 0xFFBE); // XK_F4
        for kc in [tab, f4].into_iter().flatten() {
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
        }
        let _ = conn.flush();
        if tab.is_none() {
            eprintln!("open31-wm: Tab keycode not found; Alt+Tab grab skipped");
        }
        if f4.is_none() {
            eprintln!("open31-wm: F4 keycode not found; Alt+F4 grab skipped");
        }
        (tab, f4)
    } else {
        (None, None)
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
    // v0.4.4 Alt+Tab bug fix (project owner: "Alt+Tab has bugs"): with XKB
    // detectable auto-repeat the X server sends a KeyPress every ~30 ms
    // while Alt+Tab is held, and each one used to fire a full window
    // switch — one tap landed on a RANDOM window 20 steps away and Orca
    // spammed "… activated". The 180 ms gate turns a hold into a smooth
    // ~5 switches/second cycle (like the real Win 3.1 switcher) and a
    // tap into exactly ONE switch. The same gate protects Alt+F4 from
    // opening repeated Exit Windows dialogs while held.
    let mut last_tab = Instant::now() - Duration::from_secs(1);
    let mut last_f4 = last_tab;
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
                // v0.4.3 Alt+Tab / Alt+Shift+Tab and Alt+F4. The passive
                // grabs only exist when we are the session WM. When the
                // active window is Open31's own MAIN shell window, the
                // keys are forwarded into the GTK shell so Alt+Tab cycles
                // the MDI children (group + program windows — the real
                // Windows 3.1 behaviour) and Alt+F4 closes the active
                // window / opens Exit Windows. For dialogs and external
                // programs the WM acts on the X top-level windows itself.
                let alt = ev.state.contains(xproto::KeyButMask::MOD1);
                let shift = ev.state.contains(xproto::KeyButMask::SHIFT);
                if alt {
                    if let Some(kc) = tab_keycode {
                        if ev.detail == kc && last_tab.elapsed() >= Duration::from_millis(180) {
                            last_tab = Instant::now();
                            handle_alt_tab(
                                &conn,
                                root,
                                &atoms,
                                &order,
                                &mut active,
                                shift,
                            );
                        }
                    }
                    if let Some(kc) = f4_keycode {
                        if ev.detail == kc && last_f4.elapsed() >= Duration::from_millis(180) {
                            last_f4 = Instant::now();
                            handle_alt_f4(&conn, root, &atoms, active);
                        }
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

/// v0.4: locate the keycode whose first keysym is `keysym`
/// (0xFF09 = XK_Tab, 0xFFBE = XK_F4, …).
fn find_keycode(conn: &RustConnection, keysym: u32) -> Option<u8> {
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
        if chunk.first() == Some(&keysym) {
            return Some(min + i as u8);
        }
    }
    None
}

/// v0.4.3: is `w` a window of OUR OWN process? GTK/GDK stamps every
/// toplevel it maps with `_NET_WM_PID`; compare against our pid.
fn window_is_ours(conn: &RustConnection, atoms: &Atoms, w: Window) -> bool {
    if w == NONE {
        return false;
    }
    let pid = conn
        .get_property(false, w, atoms.net_wm_pid, u32::from(xproto::AtomEnum::CARDINAL), 0, 1)
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|r| r.value32().and_then(|mut it| it.next()));
    pid == Some(std::process::id())
}

/// v0.4.3: does `w` carry the EWMH dialog window type? GTK marks every
/// GtkDialog toplevel `_NET_WM_WINDOW_TYPE_DIALOG` — the WM uses this to
/// tell Open31's main Program Manager window apart from its own dialogs
/// (Run, Task List, Exit Windows…) which share our pid.
fn window_is_dialog(conn: &RustConnection, atoms: &Atoms, w: Window) -> bool {
    if w == NONE {
        return false;
    }
    conn.get_property(
        false,
        w,
        atoms.net_wm_window_type,
        u32::from(xproto::AtomEnum::ATOM),
        0,
        8,
    )
    .ok()
    .and_then(|c| c.reply().ok())
    .map(|r| {
        r.value32()
            .map(|mut it| it.any(|a| a == atoms.net_wm_window_type_dialog))
            .unwrap_or(false)
    })
    .unwrap_or(false)
}

/// v0.4.3 Alt+Tab routing (project-owner request: "fix Alt+Tab and
/// Alt+Shift+Tab").
///   * active = Open31's main shell window (or nothing focused):
///     forward into the GTK shell → `Win31Window::cycle_windows` cycles
///     the MDI children (group windows + program windows) — the real
///     Windows 3.1 task switch, with Orca announcing each window.
///   * active = a dialog of ours or an external program:
///     cycle the X top-level windows (dialog ↔ shell ↔ Firefox…).
fn handle_alt_tab(
    conn: &RustConnection,
    root: Window,
    atoms: &Atoms,
    order: &[Window],
    active: &mut Window,
    backward: bool,
) {
    let in_shell = match *active {
        NONE => true,
        w => window_is_ours(conn, atoms, w) && !window_is_dialog(conn, atoms, w),
    };
    if in_shell {
        glib::MainContext::default().invoke(move || {
            crate::shell::Win31Window::cycle_windows(backward);
        });
    } else {
        cycle_active_window(conn, root, atoms, order, active, backward);
    }
}

/// v0.4.3 Alt+F4 routing (project-owner request: "Alt+F4 closes windows;
/// on Program Manager it brings the Exit Windows dialog").
///   * active = Open31's main shell window: forward into the GTK shell →
///     `Win31Window::alt_f4()` closes the focused MDI child, or opens the
///     classic Exit Windows dialog when Program Manager itself is active.
///   * active = a dialog of ours or an external program: graceful
///     WM_DELETE_WINDOW to that top-level (closes it).
fn handle_alt_f4(conn: &RustConnection, root: Window, atoms: &Atoms, active: Window) {
    let _ = root;
    let in_shell = match active {
        NONE => true,
        w => window_is_ours(conn, atoms, w) && !window_is_dialog(conn, atoms, w),
    };
    if in_shell {
        glib::MainContext::default().invoke(|| {
            crate::shell::Win31Window::alt_f4();
        });
    } else {
        send_wm_delete(conn, active, atoms);
        let _ = conn.flush();
    }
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
