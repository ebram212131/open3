//! System tray for Open31 — a 1995-style status strip pinned to the
//! bottom-right of the desktop, showing the clock, the current keyboard
//! layout, and a network status indicator (connected / not connected).
//!
//! Accessibility (v0.4.1): every tray item is a real, keyboard-focusable
//! Button with an AT-SPI label that always reflects its current state:
//!   * Network indicator — Enter opens the Network settings panel,
//!     right-click opens only the Wi-Fi submenu.
//!   * Keyboard layout indicator — Enter cycles to the next layout
//!     (same code path as Win+Space, which announces the change).
//!   * Clock — read-only label, read by Orca on Tab.
//!
//! Verbosity policy: the network state is announced ONLY when it actually
//! changes (Online ↔ Offline), never on the periodic poll. The first poll
//! after startup records the state silently.
//!
//! Implementation notes:
//!   - We don't use GtkStatusIcon because that's GTK3-only and broken on
//!     Wayland; instead we add a small Bevelled bar to the bottom of the
//!     Program Manager desktop.
//!   - Status is updated every 5s by polling `crate::apps::network::cached_status()`
//!     (refreshed lazily by the Network Control Panel and by tray clicks).
//!   - Logout uses the same code path as the File → Logout menu item.

use gtk4::prelude::*;
use gtk4::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

thread_local! {
    static TRAY_BAR: RefCell<Option<gtk4::Box>> = RefCell::new(None);
}

/// Build the tray bar widget and return it. Call once from main.
pub fn build() -> gtk4::Box {
    let bar = gtk4::Box::new(Orientation::Horizontal, 8);
    bar.add_css_class("systray31");
    bar.set_halign(Align::End);
    bar.set_valign(Align::End);
    bar.set_margin_end(2);
    bar.set_margin_bottom(2);
    bar.set_margin_top(2);
    bar.set_margin_start(2);

    // ---- network indicator: a real Button so keyboard users can reach it --
    let net_btn = gtk4::Button::new();
    net_btn.add_css_class("flat");
    net_btn.add_css_class("trayitem31");
    let net_inner = gtk4::Box::new(Orientation::Horizontal, 4);
    let net_icon = gtk4::Image::from_icon_name("network-wired-symbolic");
    net_icon.set_pixel_size(16);
    let net_lbl = gtk4::Label::new(Some("Offline"));
    net_inner.append(&net_icon);
    net_inner.append(&net_lbl);
    net_btn.set_child(Some(&net_inner));
    crate::a11y::set_label(
        &net_btn,
        "Network status: not connected. Enter opens Network settings, right-click for Wi-Fi options",
    );

    // ---- keyboard layout indicator: Button that cycles the layout --------
    let kbd_btn = gtk4::Button::new();
    kbd_btn.add_css_class("flat");
    kbd_btn.add_css_class("trayitem31");
    let kbd_lbl = gtk4::Label::new(Some("EN"));
    kbd_btn.set_child(Some(&kbd_lbl));
    crate::a11y::set_label(
        &kbd_btn,
        "Active keyboard layout. Enter switches to the next layout",
    );
    kbd_btn.connect_clicked(|_| crate::kbdlayout::cycle_next());

    // ---- clock: read-only label ------------------------------------------
    let clock_lbl = gtk4::Label::new(Some("--:--"));
    clock_lbl.add_css_class("trayitem31");
    crate::a11y::set_label(&clock_lbl, "System clock");

    bar.append(&net_btn);
    bar.append(&kbd_btn);
    bar.append(&clock_lbl);

    TRAY_BAR.with(|t| *t.borrow_mut() = Some(bar.clone()));

    // ---- Enter / left-click on the network indicator -> Network settings --
    net_btn.connect_clicked(|_| {
        crate::apps::launch(crate::apps::App::NetworkSettings, "Network");
    });

    // ---- right-click handling ---------------------------------------------
    // The network indicator opens ONLY the Wi-Fi submenu; a right-click
    // anywhere else on the tray opens the full context menu. A shared flag
    // stops the bar-level handler from firing twice for the same press.
    let skip_bar_menu: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    {
        let nb: gtk4::Widget = net_btn.clone().upcast();
        let skip = skip_bar_menu.clone();
        let rc = GestureClick::new();
        rc.set_button(3);
        rc.connect_released(move |g, _n, x, y| {
            if g.current_button() != 3 {
                return;
            }
            skip.set(true);
            open_net_submenu(&nb, x, y);
        });
        net_btn.add_controller(rc);
    }
    {
        let bar_c: gtk4::Widget = bar.clone().upcast();
        let skip = skip_bar_menu.clone();
        let click = GestureClick::new();
        click.set_button(3);
        click.connect_released(move |g, _n, x, y| {
            if g.current_button() != 3 {
                return;
            }
            if skip.replace(false) {
                return; // the network indicator already showed its submenu
            }
            open_tray_menu(&bar_c, x, y);
        });
        bar.add_controller(click);
    }

    // ---- periodic refresh (1s for clock + layout, 5s for net status) ------
    glib::timeout_add_local(std::time::Duration::from_secs(1), move || {
        if let Ok(now) = chrono_now_hhmm() {
            clock_lbl.set_text(&now);
        }
        let k = crate::kbdlayout::current();
        // Look up the pretty name from the system XKB list (covers all
        // languages). Short codes are shown next to the layout name.
        let short = crate::apps::keyboard::all_xkb_layouts()
            .iter()
            .find(|(lid, _)| lid == &k)
            .map(|(_, d)| d.clone())
            .unwrap_or_else(|| k.clone());
        kbd_lbl.set_text(&short);
        glib::ControlFlow::Continue
    });
    let last_online: Rc<Cell<Option<bool>>> = Rc::new(Cell::new(None));
    glib::timeout_add_local(std::time::Duration::from_secs(5), move || {
        let (_t, online) = crate::apps::network::refresh_status();
        if online {
            net_icon.set_icon_name(Some("network-wired-symbolic"));
        } else {
            net_icon.set_icon_name(Some("network-wireless-off-symbolic"));
        }
        net_lbl.set_text(if online { "Online" } else { "Offline" });
        // keep the AT-SPI name in sync so Orca always reads the live state
        crate::a11y::set_label(
            &net_btn,
            &format!(
                "Network status: {}. Enter opens Network settings, right-click for Wi-Fi options",
                if online { "connected" } else { "not connected" }
            ),
        );
        // announce ONLY on a real state change (verbosity fix); the very
        // first poll records the initial state silently.
        let prev = last_online.get();
        if prev.is_some() && prev != Some(online) {
            crate::a11y::announce(if online {
                "Network connected"
            } else {
                "Network not connected"
            });
        }
        last_online.set(Some(online));
        let _ = _t;
        glib::ControlFlow::Continue
    });

    bar
}

fn open_tray_menu(rel: &gtk4::Widget, _x: f64, _y: f64) {
    let menu = gio::Menu::new();
    menu.append(Some("Open Control Panel…"), Some("app.control-panel"));
    menu.append(Some("Cycle Keyboard Layout"), Some("app.kbd-cycle"));
    menu.append_section(None, &net_section());
    menu.append_section(None, &logout_section());
    let pop = PopoverMenu::from_model(Some(&menu));
    pop.set_has_arrow(false);
    let rect = gtk4::gdk::Rectangle::new(0, 0, 1, 1);
    pop.set_pointing_to(Some(&rect));
    pop.set_parent(rel);
    pop.popup();
    pop.connect_closed(move |p| p.unparent());
}

fn net_section() -> gio::Menu {
    let m = gio::Menu::new();
    m.append(Some("Connect to Wi-Fi…"), Some("app.wifi-connect"));
    m.append(Some("Disconnect from Wi-Fi"), Some("app.wifi-disconnect"));
    m.append(Some("Open Network Settings…"), Some("app.network-panel"));
    m
}

fn logout_section() -> gio::Menu {
    let m = gio::Menu::new();
    m.append(Some("About Open31…"), Some("app.about"));
    m.append(Some("Log off…"), Some("app.logoff"));
    m.append(Some("Shut Down…"), Some("app.exit-windows"));
    m
}

fn open_net_submenu(rel: &gtk4::Widget, _x: f64, _y: f64) {
    let menu = net_section();
    let pop = PopoverMenu::from_model(Some(&menu));
    pop.set_has_arrow(false);
    let rect = gtk4::gdk::Rectangle::new(0, 0, 1, 1);
    pop.set_pointing_to(Some(&rect));
    pop.set_parent(rel);
    pop.popup();
    pop.connect_closed(move |p| p.unparent());
}

/// Fallback clock (no chrono dep): format the local time as HH:MM.
fn chrono_now_hhmm() -> Result<String, ()> {
    use std::time::SystemTime;
    let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_err(|_| ())?;
    let secs = t.as_secs();
    // crude tz handling: read TZ offset from /etc/localtime indirectly via
    // `date +%H:%M` if available, else use UTC.
    if let Ok(o) = std::process::Command::new("date").arg("+%H:%M").output() {
        if o.status.success() {
            return Ok(String::from_utf8_lossy(&o.stdout).trim().to_string());
        }
    }
    let hours = (secs / 3600) % 24;
    let mins = (secs / 60) % 60;
    Ok(format!("{:02}:{:02}", hours, mins))
}

/// Place the tray at the bottom of the desktop Fixed container.
/// Call once after the Program Manager desktop is built.
pub fn attach(desktop: &gtk4::Fixed) {
    let bar = build();
    // bottom-right of the desktop; GTK4 Fixed wants explicit coords.
    // We approximate with the desktop's reported size, and re-pin on resize.
    desktop.put(&bar, 0.0, 0.0);
    let d = desktop.clone();
    glib::idle_add_local_once(move || {
        let w = d.width() as f64;
        let h = d.height() as f64;
        // estimate tray width (right side anchor)
        d.move_(&find_bar(), (w - 320.0).max(0.0), (h - 32.0).max(0.0));
    });
}

fn find_bar() -> gtk4::Box {
    TRAY_BAR.with(|t| t.borrow().clone().unwrap_or_else(|| gtk4::Box::new(Orientation::Horizontal, 0)))
}
