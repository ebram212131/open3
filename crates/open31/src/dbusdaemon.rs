//! The org.freedesktop.Notifications daemon (v1.1) — Open31 IS the
//! notification server of its own session (project-owner request:
//! "نوتیفیکیشن‌ها هم باید اد کنیم").
//!
//! Any application that sends a desktop notification through the session
//! bus (notify-send, GNOME apps, …) is served HERE: Open31 collects the
//! notification into the Notifications group of the Program Manager,
//! shows a Win 3.1-style toast popup, plays RINGIN, and — when Do Not
//! Disturb is off — lets Orca read it through the live region.
//!
//! Implementation notes:
//!   * zbus 5, blocking API, running on its own thread. The daemon owns
//!     the well-known name `org.freedesktop.Notifications`; when no
//!     session bus exists (or another daemon owns the name) Open31
//!     keeps running, it just serves no notifications.
//!   * The UI never blocks: every incoming notification is forwarded to
//!     the GTK main loop with `MainContext::invoke`.
//!   * Spec compliance level: Notify (with replaces_id), GetCapabilities
//!     (body, icon-static), GetServerInformation, CloseNotification and
//!     the NotificationClosed signal (reason 1 expired, 2 dismissed,
//!     3 closed by call).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::OwnedValue;
use zbus::{blocking::Connection, interface};

/// One notification as delivered over D-Bus, plus our own id.
#[derive(Clone, Debug)]
pub struct Incoming {
    pub id: u32,
    pub app_name: String,
    pub replaces_id: u32,
    pub summary: String,
    pub body: String,
    /// 0 = low, 1 = normal, 2 = critical (critical bypasses DND)
    pub urgency: u8,
    pub expire_timeout: i32,
}

/// Every D-Bus event lands on the GTK main loop through this single
/// enum; the daemon side never touches GTK widgets itself.
#[derive(Clone, Debug)]
pub enum Event {
    Notify(Incoming),
    /// Another client asked us to withdraw a notification.
    Close(u32),
}

/// Reason codes of the NotificationClosed signal (the spec).
pub const REASON_EXPIRED: u32 = 1;
pub const REASON_DISMISSED: u32 = 2;
pub const REASON_CLOSED: u32 = 3;

static BUS_CONN: OnceLock<Arc<Connection>> = OnceLock::new();
static NEXT_ID: AtomicU32 = AtomicU32::new(0);

/// Hand one event to the GTK main loop (thread-safe; called from the
/// zbus executor threads).
fn forward(ev: Event) {
    let ctx = gtk4::glib::MainContext::default();
    ctx.invoke(move || {
        crate::notifications::handle_event(ev);
    });
}

struct NotificationsDaemon {}

#[interface(name = "org.freedesktop.Notifications")]
impl NotificationsDaemon {
    /// The one and only method apps call. Signature per the spec:
    /// (s app_name, u replaces_id, s app_icon, s summary, s body,
    ///  as actions, a{sv} hints, i expire_timeout) → u id
    fn notify(
        &mut self,
        app_name: &str,
        replaces_id: u32,
        _app_icon: &str,
        summary: &str,
        body: &str,
        _actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let urgency = hints
            .get("urgency")
            .and_then(|v| <u8 as TryFrom<OwnedValue>>::try_from(v.clone()).ok())
            .unwrap_or(1);
        let id = if replaces_id != 0 {
            replaces_id
        } else {
            NEXT_ID.fetch_add(1, Ordering::Relaxed) + 1
        };
        println!(
            "[open31-notify] id {id} from {app_name:?}: {summary:?} (urgency {urgency})"
        );
        forward(Event::Notify(Incoming {
            id,
            app_name: app_name.to_string(),
            replaces_id,
            summary: summary.to_string(),
            body: body.to_string(),
            urgency,
            expire_timeout,
        }));
        id
    }

    fn get_capabilities(&self) -> Vec<String> {
        vec!["body".to_string(), "icon-static".to_string()]
    }

    fn get_server_information(&self) -> (String, String, String, u32) {
        (
            "open31 Notifications".to_string(),
            "Open31 Project".to_string(),
            env!("CARGO_PKG_VERSION").to_string(),
            1, // spec version 1.x line
        )
    }

    fn close_notification(&mut self, id: u32) {
        println!("[open31-notify] CloseNotification({id})");
        forward(Event::Close(id));
    }

    /// NotificationClosed(id, reason) — emitted for every notification
    /// this daemon withdraws (see the reason codes above).
    #[zbus(signal)]
    pub async fn notification_closed(
        emitter: &SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;
}

/// Start the daemon on a background thread. Returns immediately; when
/// no session bus exists the daemon logs a note and stays disabled.
pub fn spawn() {
    std::thread::Builder::new()
        .name("open31-notifications".into())
        .spawn(move || {
            let conn = match Connection::session() {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("[open31-notify] no session bus — notifications disabled ({e})");
                    return;
                }
            };
            let daemon = NotificationsDaemon {};
            if let Err(e) = conn
                .object_server()
                .at("/org/freedesktop/Notifications", daemon)
            {
                eprintln!("[open31-notify] cannot register interface: {e}");
                return;
            }
            match conn.request_name("org.freedesktop.Notifications") {
                Ok(_) => {
                    println!("[open31-notify] serving org.freedesktop.Notifications");
                    let _ = BUS_CONN.set(Arc::new(conn));
                    // Park this thread forever; zbus serves the bus on
                    // its own internal executor.
                    loop {
                        std::thread::park();
                    }
                }
                Err(e) => {
                    eprintln!(
                        "[open31-notify] org.freedesktop.Notifications already owned \
                         — notifications stay with the other daemon ({e})"
                    );
                }
            }
        })
        .expect("spawn notifications thread");
}

/// Emit NotificationClosed(id, reason). Called from the GTK side after a
/// toast expired, was dismissed or the notification was cleared. Safe to
/// call when the daemon is not running (no bus / name not owned).
pub fn emit_closed(id: u32, reason: u32) {
    let Some(conn) = BUS_CONN.get() else {
        return;
    };
    let emitter = match SignalEmitter::new(conn.inner(), "/org/freedesktop/Notifications") {
        Ok(e) => e,
        Err(e) => {
            eprintln!("[open31-notify] cannot build signal emitter: {e}");
            return;
        }
    };
    // zbus's blocking driver: run the generated async signal on the
    // async-io reactor the connection already uses.
    if let Err(e) =
        zbus::block_on(NotificationsDaemon::notification_closed(&emitter, id, reason))
    {
        eprintln!("[open31-notify] NotificationClosed failed: {e}");
    }
}
