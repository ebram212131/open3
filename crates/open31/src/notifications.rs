//! The Notifications UI of v1.1 — where a desktop notification lands
//! (project-owner request):
//!
//!   * a **Notifications group** inside the Program Manager MDI desktop:
//!     every notification is one program item; double-click opens the
//!     details window. Newest first, at most 50 in the session.
//!   * a **notification indicator in the System Tray** with the unread
//!     count; left click opens the group, right click offers
//!     *Open Notifications*, **Do Not Disturb** and *Clear All*.
//!   * a **Win 3.1-style toast popup** bottom-right of the screen with a
//!     *Show* and a *Close* button, auto-closing after expire_timeout.
//!   * **Orca reads every notification** through the live region
//!     (unless Do Not Disturb is on — critical/urgency-2 notifications
//!     bypass DND, the standard behaviour).
//!
//! Accessibility labels: default only — the tray indicator's accessible
//! label is its visible text ("Notifications (3)"), the group items
//! carry their summary exactly once.

use crate::dbusdaemon::{self, Event, Incoming, REASON_CLOSED, REASON_DISMISSED, REASON_EXPIRED};
use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::MdiWindow;
use open31_common::icon_path;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// History cap of the Notifications group.
const MAX_RECORDS: usize = 50;
/// Default toast lifetime when the client sends expire_timeout = -1.
const TOAST_DEFAULT_MS: u64 = 6000;
/// Upper bound we accept for client-supplied lifetimes.
const TOAST_MAX_MS: u64 = 30000;

pub struct NotifRecord {
    pub id: u32,
    pub app_name: String,
    pub summary: String,
    pub body: String,
    /// 0 low, 1 normal, 2 critical (bypasses Do Not Disturb)
    pub urgency: u8,
    /// client-supplied lifetime (ms; -1 default, 0 never)
    pub expire: i32,
    pub time: String,
    pub seen: Cell<bool>,
}

thread_local! {
    static RECORDS: RefCell<Vec<Rc<NotifRecord>>> = RefCell::new(Vec::new());
    static GROUP: RefCell<Option<Rc<MdiWindow>>> = RefCell::new(None);
    static TRAY_BTN: RefCell<Option<Button>> = RefCell::new(None);
    static TRAY_LBL: RefCell<Option<Label>> = RefCell::new(None);
    static APP: RefCell<Option<gtk4::Application>> = RefCell::new(None);
    static TOASTS: RefCell<Vec<(u32, ApplicationWindow)>> = RefCell::new(Vec::new());
}
// ---------------------------------------------------------------------------
// Init / wiring
// ---------------------------------------------------------------------------

/// Attach the Notifications group window to the Program Manager desktop
/// and register the app actions (open / DND / clear-all). Called by the
/// shell once, after the tray group exists (its indicator lives there).
pub fn attach(app: &gtk4::Application, desktop: &gtk4::Fixed, mgr_groups: &mut Vec<Rc<MdiWindow>>) {
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));
    register_actions(app);

    let win = MdiWindow::new("Notifications", "notification", desktop, 24, 12);
    win.resize(208, 176);
    GROUP.with(|g| *g.borrow_mut() = Some(win.clone()));

    // empty state until the first notification arrives
    win.set_content(&empty_state());
    // placement: right below the System Tray group (its width grows
    // with its items, so sharing its row would overlap it)
    let mut x = 24.0;
    let mut y = 12.0;
    if let Some(prev) = mgr_groups.last() {
        x = prev.x.get() as f64;
        y = prev.y.get() as f64 + 104.0;
        if y > 420.0 {
            y = 12.0;
            x = 24.0 + 252.0;
        }
    }
    win.move_to(x, y);
    mgr_groups.push(win);
}

fn register_actions(app: &gtk4::Application) {
    let act_open = gio::SimpleAction::new("open-notifications", None);
    act_open.connect_activate(|_, _| {
        open_group();
    });
    app.add_action(&act_open);

    let dnd_now = open31_common::settings::get().dnd;
    let act_dnd = gio::SimpleAction::new_stateful("dnd", None, &dnd_now.to_variant());
    act_dnd.connect_change_state(|a, v| {
        let Some(v) = v else { return };
        a.set_state(v);
        let on = v.get::<bool>().unwrap_or(false);
        open31_common::settings::with_mut(|s| s.dnd = on);
        open31_common::announce(if on {
            "Do Not Disturb on. New notifications only appear in the Notifications group."
        } else {
            "Do Not Disturb off."
        });
    });
    app.add_action(&act_dnd);

    let act_clear = gio::SimpleAction::new("clear-notifications", None);
    act_clear.connect_activate(|_, _| clear_all());
    app.add_action(&act_clear);
}

/// The notification indicator of the System Tray (created by the tray
/// group, wired here). Left click opens the Notifications group; right
/// click opens the notification menu (Open / Do Not Disturb / Clear All).
pub fn create_tray_button() -> Button {
    let btn = Button::new();
    btn.add_css_class("flat");
    btn.add_css_class("trayitem31");
    let inner = gtk4::Box::new(Orientation::Horizontal, 4);
    let icon = Image::from_file(icon_path("notification"));
    icon.set_pixel_size(16);
    icon.set_accessible_role(AccessibleRole::Presentation);
    let lbl = Label::new(Some("Notifications"));
    inner.append(&icon);
    inner.append(&lbl);
    btn.set_child(Some(&inner));
    // default label = the visible text
    btn.update_property(&[gtk4::accessible::Property::Label("Notifications")]);
    TRAY_BTN.with(|b| *b.borrow_mut() = Some(btn.clone()));
    TRAY_LBL.with(|l| *l.borrow_mut() = Some(lbl));

    btn.connect_clicked(|_| {
        open_group();
    });
    btn
}

/// The one entry point for every daemon event — called on the GTK main
/// loop (see `dbusdaemon::forward`).
pub fn handle_event(ev: Event) {
    match ev {
        Event::Notify(inc) => handle_incoming(inc),
        Event::Close(id) => remove_record(id, REASON_CLOSED),
    }
}

// ---------------------------------------------------------------------------
// The event pipeline
// ---------------------------------------------------------------------------

fn handle_incoming(inc: Incoming) {
    let existing = RECORDS.with(|r| {
        r.borrow()
            .iter()
            .position(|x| x.id == inc.replaces_id && inc.replaces_id != 0)
    });

    if let Some(pos) = existing {
        // an update of a notification we already show
        RECORDS.with(|r| {
            if let Some(rec) = r.borrow().get(pos) {
                // Rc fields are not mutable — replace with an updated copy
                // keeping the original seen state.
                let seen = rec.seen.get();
                let upd = Rc::new(NotifRecord {
                    id: rec.id,
                    app_name: inc.app_name.clone(),
                    summary: inc.summary.clone(),
                    body: inc.body.clone(),
                    urgency: inc.urgency,
                    expire: inc.expire_timeout,
                    time: now_hhmm(),
                    seen: Cell::new(seen),
                });
                r.borrow_mut()[pos] = upd.clone();
                Some(upd)
            } else {
                None
            }
        })
        .map(|rec| notify_user(&rec));
    } else {
        let rec = Rc::new(NotifRecord {
            id: inc.id,
            app_name: inc.app_name.clone(),
            summary: inc.summary,
            body: inc.body,
            urgency: inc.urgency,
            expire: inc.expire_timeout,
            time: now_hhmm(),
            seen: Cell::new(false),
        });
        RECORDS.with(|r| {
            let mut v = r.borrow_mut();
            v.insert(0, rec.clone());
            while v.len() > MAX_RECORDS {
                let old = v.pop();
                if let Some(old) = old {
                    close_toast_of(old.id);
                }
            }
        });
        notify_user(&rec);
    }
    refresh_all();
}

/// Everything the user perceives of one notification (unless it is
/// muted by Do Not Disturb — critical ones bypass DND).
fn notify_user(rec: &Rc<NotifRecord>) {
    let critical = rec.urgency >= 2;
    if open31_common::settings::get().dnd && !critical {
        println!("[open31-notify] {} muted by Do Not Disturb", rec.summary);
        return;
    }
    open31_common::play_sound(open31_common::RINGIN);
    let spoken = if rec.body.is_empty() {
        format!("Notification from {}. {}.", rec.app_name, rec.summary)
    } else {
        format!(
            "Notification from {}. {}. {}.",
            rec.app_name, rec.summary, rec.body
        )
    };
    open31_common::announce(&spoken);
    show_toast(rec);
}

fn remove_record(id: u32, reason: u32) {
    RECORDS.with(|r| r.borrow_mut().retain(|x| x.id != id));
    close_toast_of(id);
    // reason 3 = closed by a CloseNotification call, 2 = dismissed by
    // the user in our UI — either way the spec wants the signal out.
    dbusdaemon::emit_closed(id, reason);
    refresh_all();
}

/// Clear the whole history (tray menu → Clear All Notifications).
pub fn clear_all() {
    let ids: Vec<u32> = RECORDS.with(|r| r.borrow().iter().map(|x| x.id).collect());
    if ids.is_empty() {
        open31_common::announce("No notifications to clear");
        return;
    }
    for id in ids {
        close_toast_of(id);
        dbusdaemon::emit_closed(id, REASON_DISMISSED);
    }
    RECORDS.with(|r| r.borrow_mut().clear());
    refresh_all();
    open31_common::announce("All notifications cleared");
}

fn open_group() {
    mark_all_seen();
    if let Some(mw) = GROUP.with(|g| g.borrow().clone()) {
        if let Some(w) = crate::main_window() {
            w.present();
        }
        mw.focus_window();
    }
}

fn mark_all_seen() {
    RECORDS.with(|r| {
        for rec in r.borrow().iter() {
            rec.seen.set(true);
        }
    });
    refresh_all();
}

fn unread() -> usize {
    RECORDS.with(|r| r.borrow().iter().filter(|x| !x.seen.get()).count())
}

fn now_hhmm() -> String {
    glib::DateTime::now_local()
        .and_then(|t| t.format("%H:%M"))
        .unwrap_or_default()
        .to_string()
}

// ---------------------------------------------------------------------------
// Refreshing the two views (group + tray indicator)
// ---------------------------------------------------------------------------

fn refresh_all() {
    refresh_group();
    refresh_tray();
}

fn refresh_tray() {
    let n = unread();
    let text = if n > 0 {
        format!("Notifications ({n})")
    } else {
        "Notifications".to_string()
    };
    TRAY_LBL.with(|l| {
        if let Some(lbl) = l.borrow().as_ref() {
            lbl.set_text(&text);
        }
    });
    TRAY_BTN.with(|b| {
        if let Some(btn) = b.borrow().as_ref() {
            let spoken = if n > 0 {
                format!("Notifications, {n} unread")
            } else {
                "Notifications".to_string()
            };
            btn.update_property(&[gtk4::accessible::Property::Label(&spoken)]);
        }
    });
    // the group window title carries the unread count too
    GROUP.with(|g| {
        if let Some(win) = g.borrow().as_ref() {
            let title = if n > 0 {
                format!("Notifications ({n})")
            } else {
                "Notifications".to_string()
            };
            win.set_title(&title);
        }
    });
}

fn empty_state() -> Label {
    let lbl = Label::new(Some("No notifications."));
    lbl.add_css_class("panelnote31");
    lbl.set_margin_top(6);
    lbl.set_margin_bottom(6);
    lbl.set_margin_start(6);
    lbl.set_margin_end(6);
    lbl.set_xalign(0.0);
    lbl
}

fn refresh_group() {
    let Some(win) = GROUP.with(|g| g.borrow().clone()) else {
        return;
    };
    let records = RECORDS.with(|r| r.borrow().clone());
    while let Some(c) = win.content.first_child() {
        win.content.remove(&c);
    }

    if records.is_empty() {
        win.set_content(&empty_state());
        return;
    }

    let flow = FlowBox::new();
    flow.set_orientation(Orientation::Horizontal);
    flow.set_min_children_per_line(2);
    flow.set_max_children_per_line(3);
    flow.set_selection_mode(SelectionMode::Single);
    flow.set_valign(Align::Start);
    flow.set_hexpand(true);
    flow.update_property(&[gtk4::accessible::Property::Label("Notifications")]);

    for rec in &records {
        let child = FlowBoxChild::new();
        child.add_css_class("item31");
        let b = gtk4::Box::new(Orientation::Vertical, 2);
        let img = Image::from_file(icon_path("notification"));
        img.set_pixel_size(32);
        let lbl = Label::new(Some(&rec.summary));
        lbl.add_css_class("iconlabel31");
        lbl.set_justify(Justification::Center);
        lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        lbl.set_max_width_chars(12);
        img.set_accessible_role(AccessibleRole::Presentation);
        lbl.set_accessible_role(AccessibleRole::Presentation);
        b.append(&img);
        b.append(&lbl);
        child.update_property(&[gtk4::accessible::Property::Label(&rec.summary)]);
        child.set_child(Some(&b));
        flow.insert(&child, -1);
    }

    {
        let flow2 = flow.clone();
        flow.connect_child_activated(move |_fb, child| {
            let idx = child.index().max(0) as usize;
            let records = RECORDS.with(|r| r.borrow().clone());
            if let Some(rec) = records.get(idx) {
                open_viewer(&rec);
            }
            let _ = &flow2;
        });
    }

    let sc = ScrolledWindow::new();
    sc.set_child(Some(&flow));
    sc.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    sc.set_hexpand(true);
    sc.set_vexpand(true);
    win.set_content(&sc);
}

// ---------------------------------------------------------------------------
// The details window (double-click a group item)
// ---------------------------------------------------------------------------

fn open_viewer(rec: &Rc<NotifRecord>) {
    rec.seen.set(true);
    refresh_all();

    let parent = crate::main_window();
    let dlg = Dialog::builder().title("Notification").modal(true);
    let dlg = if let Some(p) = &parent {
        dlg.transient_for(p)
    } else {
        dlg
    };
    let dlg = dlg.build();
    dlg.add_button("Remove", ResponseType::No);
    dlg.add_button("Close", ResponseType::Ok);

    let content = dlg.content_area();
    let boxv = gtk4::Box::new(Orientation::Vertical, 6);

    let summary = Label::new(None);
    summary.set_markup(&format!(
        "<b>{}</b>",
        glib::markup_escape_text(&rec.summary)
    ));
    summary.set_xalign(0.0);
    summary.set_wrap(true);
    boxv.append(&summary);

    let meta = Label::new(Some(&format!(
        "From: {}    Time: {}",
        if rec.app_name.is_empty() {
            "unknown application"
        } else {
            &rec.app_name
        },
        rec.time
    )));
    meta.add_css_class("panelnote31");
    meta.set_xalign(0.0);
    boxv.append(&meta);

    if !rec.body.is_empty() {
        let body = Label::new(Some(&rec.body));
        body.set_xalign(0.0);
        body.set_wrap(true);
        body.set_width_chars(40);
        boxv.append(&body);
    }

    if rec.urgency >= 2 {
        let crit = Label::new(Some("This notification was marked critical."));
        crit.add_css_class("panelnote31");
        crit.set_xalign(0.0);
        boxv.append(&crit);
    }

    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.append(&boxv);

    let id = rec.id;
    dlg.connect_response(move |d, r| {
        if r == ResponseType::No {
            remove_record(id, REASON_DISMISSED);
        }
        d.destroy();
    });
    dlg.show();
}

// ---------------------------------------------------------------------------
// The toast popup (bottom-right, Win 3.1 message-box style)
// ---------------------------------------------------------------------------

fn show_toast(rec: &Rc<NotifRecord>) {
    let Some(app) = APP.with(|a| a.borrow().clone()) else {
        return;
    };
    let title = format!(
        "Notification — {}",
        if rec.app_name.is_empty() {
            "message"
        } else {
            &rec.app_name
        }
    );
    let win = ApplicationWindow::builder()
        .application(&app)
        .title(&title)
        .decorated(false)
        .default_width(340)
        .build();
    win.add_css_class("win31-window");
    win.add_css_class("toast31");
    open31_common::chrome::apply_scheme_classes(&win);

    let frame = gtk4::Box::new(Orientation::Vertical, 0);
    frame.add_css_class("win31-frame");

    // ---- mini title bar ----
    let titlebar = gtk4::Box::new(Orientation::Horizontal, 2);
    titlebar.add_css_class("titlebar31");
    titlebar.add_css_class("focused");
    let tlbl = Label::new(Some(&title));
    tlbl.add_css_class("title31");
    tlbl.set_hexpand(true);
    tlbl.set_xalign(0.0);
    tlbl.set_halign(Align::Start);
    tlbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    tlbl.set_accessible_role(AccessibleRole::Presentation);
    let xbtn = Button::with_label("X");
    xbtn.add_css_class("titlebtn");
    xbtn.set_accessible_role(AccessibleRole::Presentation);
    xbtn.set_can_focus(false);
    titlebar.append(&tlbl);
    titlebar.append(&xbtn);

    // ---- body ----
    let content = gtk4::Box::new(Orientation::Vertical, 6);
    content.add_css_class("win31-content");
    let summary = Label::new(None);
    summary.set_markup(&format!(
        "<b>{}</b>",
        glib::markup_escape_text(&rec.summary)
    ));
    summary.set_xalign(0.0);
    summary.set_wrap(true);
    content.append(&summary);
    if !rec.body.is_empty() {
        let body = Label::new(Some(&rec.body));
        body.set_xalign(0.0);
        body.set_wrap(true);
        body.set_width_chars(36);
        content.append(&body);
    }
    let meta = Label::new(Some(&format!("From {} at {}", rec.app_name, rec.time)));
    meta.add_css_class("panelnote31");
    meta.set_xalign(0.0);
    content.append(&meta);

    // ---- buttons ----
    let btns = gtk4::Box::new(Orientation::Horizontal, 6);
    btns.set_halign(Align::End);
    let bshow = Button::with_label("Show");
    bshow.add_css_class("btn31");
    let bclose = Button::with_label("Close");
    bclose.add_css_class("btn31");
    btns.append(&bshow);
    btns.append(&bclose);
    content.append(&btns);

    frame.append(&titlebar);
    frame.append(&content);
    win.set_child(Some(&frame));

    let id = rec.id;
    let w2 = win.clone();
    bclose.connect_clicked(move |_| {
        dismiss_toast(&w2, id, REASON_DISMISSED);
    });
    xbtn.connect_clicked(move |b| {
        let w = b.root().and_downcast::<ApplicationWindow>();
        if let Some(w) = w {
            dismiss_toast(&w, id, REASON_DISMISSED);
        }
    });
    {
        let w3 = win.clone();
        bshow.connect_clicked(move |_| {
            open_group();
            dismiss_toast(&w3, id, REASON_DISMISSED);
        });
    }
    {
        // Escape closes the toast — the keyboard path of the toast.
        let w4 = win.clone();
        let key = EventControllerKey::new();
        key.set_propagation_phase(PropagationPhase::Capture);
        key.connect_key_pressed(move |_, k, _c, _m| {
            if k.name().as_deref() == Some("Escape") {
                dismiss_toast(&w4, id, REASON_DISMISSED);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        win.add_controller(key);
    }

    TOASTS.with(|t| t.borrow_mut().push((id, win.clone())));

    // map without stealing the keyboard focus — Orca hears the live
    // region instead, and the toast stays reachable via Ctrl+Esc.
    win.show();

    // pin it and park it bottom-right (stacked when several are open).
    // The GTK toplevel keeps sending its own initial size configure for
    // a moment after mapping, and every such request lets marco place
    // the window again — so the position is re-applied (idempotently)
    // with increasing delays until it sticks.
    for delay in [300u64, 700, 1200] {
        let wt = win.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(delay), move || {
            crate::net::keep_window_above(&wt);
            reposition_toasts();
        });
    }

    // auto-close after the client-supplied timeout
    let id2 = rec.id;
    let w6 = win.clone();
    if let Some(ms) = toast_lifetime_ms(rec.expire) {
        glib::timeout_add_local_once(std::time::Duration::from_millis(ms), move || {
            dismiss_toast(&w6, id2, REASON_EXPIRED);
        });
    }
}

fn toast_lifetime_ms(expire_timeout: i32) -> Option<u64> {
    match expire_timeout {
        0 => None, // never expire automatically
        t if t < 0 => Some(TOAST_DEFAULT_MS),
        t => Some((t as u64).min(TOAST_MAX_MS)),
    }
}

fn dismiss_toast(win: &ApplicationWindow, id: u32, reason: u32) {
    let was_open = TOASTS.with(|t| {
        let mut v = t.borrow_mut();
        let before = v.len();
        v.retain(|(tid, w)| !(w == win || *tid == id));
        before != v.len()
    });
    if !was_open {
        return;
    }
    win.close();
    dbusdaemon::emit_closed(id, reason);
    reposition_toasts();
}

fn close_toast_of(id: u32) {
    let wins: Vec<ApplicationWindow> = TOASTS.with(|t| {
        let mut v = t.borrow_mut();
        let wins: Vec<ApplicationWindow> = v
            .iter()
            .filter(|(tid, _)| *tid == id)
            .map(|(_, w)| w.clone())
            .collect();
        v.retain(|(tid, _)| *tid != id);
        wins
    });
    for w in wins {
        w.close();
    }
    reposition_toasts();
}

fn reposition_toasts() {
    let toasts = TOASTS.with(|t| t.borrow().clone());
    let Some(mon) = primary_monitor() else {
        return;
    };
    let g = mon.geometry();
    let margin = 12;
    for (i, (_, w)) in toasts.iter().enumerate() {
        let (sw, sh) = w
            .surface()
            .map(|s| (s.width(), s.height()))
            .unwrap_or((340, 150));
        let i = i as i32;
        let x = g.x() + g.width() - sw - margin;
        let y = g.y() + g.height() - margin - (i + 1) * sh - i * 8;
        crate::net::place_window(w, x, y, sw, sh);
    }
}

/// The primary monitor (first of the display's monitor list model —
/// GTK 4.14 removed `Display::primary_monitor()`).
fn primary_monitor() -> Option<gtk4::gdk::Monitor> {
    let display = gtk4::gdk::Display::default()?;
    let mons = display.monitors();
    if mons.n_items() == 0 {
        return None;
    }
    mons.item(0)?.downcast::<gtk4::gdk::Monitor>().ok()
}
