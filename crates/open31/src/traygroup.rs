//! The System Tray as its own Program Manager group window
//! (project-owner request: "سیستم تری هم توی گروه خودش باشه").
//!
//! The group shows the network status, the active keyboard layout, the
//! notification indicator (v1.1) and the clock — the classic bottom-right
//! status strip, living inside the Program Manager MDI desktop as a
//! group window. It takes part in group switching (Ctrl+Tab / Page Up /
//! Page Down) like every other group.
//!
//! Accessibility: default labels only — each control's accessible name
//! is exactly its visible text (Online/Offline, the layout name, the
//! time). The network state is announced ONLY when it actually changes,
//! never on the periodic poll.

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::MdiWindow;
use std::cell::Cell;
use std::rc::Rc;

pub fn attach(desktop: &gtk4::Fixed, mgr_groups: &mut Vec<Rc<MdiWindow>>) {
    let win = MdiWindow::new("System Tray", "windows", desktop, 24, 12);
    win.resize(240, 72);

    let bar = gtk4::Box::new(Orientation::Horizontal, 8);
    bar.add_css_class("systray31");
    bar.set_hexpand(true);

    // ---- network indicator ----
    let net_btn = Button::new();
    net_btn.add_css_class("flat");
    net_btn.add_css_class("trayitem31");
    let net_inner = gtk4::Box::new(Orientation::Horizontal, 4);
    let net_icon = Image::from_icon_name("network-wired-symbolic");
    net_icon.set_pixel_size(16);
    let net_lbl = Label::new(Some("Offline"));
    net_inner.append(&net_icon);
    net_inner.append(&net_lbl);
    net_btn.set_child(Some(&net_inner));
    // default label = the visible text
    net_btn.update_property(&[gtk4::accessible::Property::Label("Offline")]);

    // ---- keyboard layout indicator ----
    let kbd_btn = Button::new();
    kbd_btn.add_css_class("flat");
    kbd_btn.add_css_class("trayitem31");
    let kbd_lbl = Label::new(Some("English (US)"));
    kbd_btn.set_child(Some(&kbd_lbl));
    kbd_btn.update_property(&[gtk4::accessible::Property::Label("English (US)")]);
    kbd_btn.connect_clicked(|_| crate::kbdlayout::cycle_next());

    // ---- notification indicator (v1.1) ----
    let notif_btn = crate::notifications::create_tray_button();

    // ---- clock ----
    let clock_lbl = Label::new(Some("--:--"));
    clock_lbl.add_css_class("trayitem31");

    bar.append(&net_btn);
    bar.append(&kbd_btn);
    bar.append(&notif_btn);
    bar.append(&clock_lbl);

    let wrap = gtk4::Box::new(Orientation::Vertical, 0);
    wrap.set_margin_start(2);
    wrap.set_margin_end(2);
    wrap.set_margin_top(2);
    wrap.set_margin_bottom(2);
    wrap.append(&bar);
    win.set_content(&wrap);

    // ---- Enter / click on the network indicator → Network settings ----
    net_btn.connect_clicked(|_| {
        let _ = open31_common::launch_app(
            "open31-control",
            &["network"],
            "Network",
        );
    });

    // ---- right-click handling ----
    {
        let nb: gtk4::Widget = net_btn.clone().upcast();
        let rc = GestureClick::new();
        rc.set_button(3);
        rc.connect_released(move |g, _n, x, y| {
            if g.current_button() != 3 {
                return;
            }
            open_net_submenu(&nb, x, y);
        });
        net_btn.add_controller(rc);
    }
    {
        let nb2: gtk4::Widget = notif_btn.clone().upcast();
        let rc = GestureClick::new();
        rc.set_button(3);
        rc.connect_released(move |g, _n, x, y| {
            if g.current_button() != 3 {
                return;
            }
            open_notification_menu(&nb2, x, y);
        });
        notif_btn.add_controller(rc);
    }
    {
        let bar_c: gtk4::Widget = bar.clone().upcast();
        let skip: Rc<Cell<bool>> = Rc::new(Cell::new(false));
        // net button sets the flag so the bar menu does not double-fire
        {
            let skip2 = skip.clone();
            let nb: gtk4::Widget = net_btn.clone().upcast();
            let rc = GestureClick::new();
            rc.set_button(3);
            rc.connect_released(move |g, _n, _x, _y| {
                if g.current_button() == 3 {
                    skip2.set(true);
                }
            });
            nb.add_controller(rc);
        }
        {
            let skip3 = skip.clone();
            let nb: gtk4::Widget = notif_btn.clone().upcast();
            let rc = GestureClick::new();
            rc.set_button(3);
            rc.connect_released(move |g, _n, _x, _y| {
                if g.current_button() == 3 {
                    skip3.set(true);
                }
            });
            nb.add_controller(rc);
        }
        let click = GestureClick::new();
        click.set_button(3);
        click.connect_released(move |g, _n, x, y| {
            if g.current_button() != 3 {
                return;
            }
            if skip.replace(false) {
                return;
            }
            open_tray_menu(&bar_c, x, y);
        });
        bar.add_controller(click);
    }

    // ---- periodic refresh (1 s clock + layout, 5 s network) ----
    glib::timeout_add_local(std::time::Duration::from_secs(1), glib::clone!(#[weak] kbd_lbl, #[weak] clock_lbl, #[upgrade_or] glib::ControlFlow::Continue, move || {
        if let Ok(now) = glib::DateTime::now_local() {
            if let Ok(t) = now.format("%H:%M") {
                clock_lbl.set_text(&t);
                clock_lbl.update_property(&[gtk4::accessible::Property::Label(&t)]);
            }
        }
        let k = crate::kbdlayout::current();
        let short = open31_common::pretty_layout(&k);
        kbd_lbl.set_text(&short);
        kbd_lbl.update_property(&[gtk4::accessible::Property::Label(&short)]);
        glib::ControlFlow::Continue
    }));

    let last_online: Rc<Cell<Option<bool>>> = Rc::new(Cell::new(None));
    glib::timeout_add_local(std::time::Duration::from_secs(5), glib::clone!(#[weak] net_btn, #[weak] net_lbl, #[weak] net_icon, #[upgrade_or] glib::ControlFlow::Continue, move || {
        let (_t, online) = open31_common::refresh_status();
        if online {
            net_icon.set_icon_name(Some("network-wired-symbolic"));
        } else {
            net_icon.set_icon_name(Some("network-wireless-off-symbolic"));
        }
        let text = if online { "Online" } else { "Offline" };
        net_lbl.set_text(text);
        net_btn.update_property(&[gtk4::accessible::Property::Label(text)]);
        // announce ONLY on a real state change; first poll is silent.
        let prev = last_online.get();
        if prev.is_some() && prev != Some(online) {
            open31_common::announce(if online {
                "Network connected"
            } else {
                "Network not connected"
            });
        }
        last_online.set(Some(online));
        glib::ControlFlow::Continue
    }));

    mgr_groups.push(win);
}

fn open_tray_menu(rel: &gtk4::Widget, _x: f64, _y: f64) {
    let menu = gio::Menu::new();
    menu.append(Some("Open Control Panel…"), Some("app.control-panel"));
    menu.append(Some("Cycle Keyboard Layout"), Some("app.kbd-cycle"));
    menu.append_section(None, &net_section());
    menu.append_section(None, &notify_section());
    menu.append_section(None, &logout_section());
    let pop = PopoverMenu::from_model(Some(&menu));
    pop.set_has_arrow(false);
    let rect = gtk4::gdk::Rectangle::new(0, 0, 1, 1);
    pop.set_pointing_to(Some(&rect));
    pop.set_parent(rel);
    pop.popup();
    pop.connect_closed(move |p| p.unparent());
}

/// The notification section of the tray menu (v1.1): Open Notifications,
/// Do Not Disturb (checkmark) and Clear All — the project-owner's
/// "میتونی دونات دیسترب و اینها روشن کنی".
fn notify_section() -> gio::Menu {
    let m = gio::Menu::new();
    m.append(Some("Open Notifications"), Some("app.open-notifications"));
    m.append(Some("Do Not Disturb"), Some("app.dnd"));
    m.append(Some("Clear All Notifications"), Some("app.clear-notifications"));
    m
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

/// Right-click menu of the notification indicator itself.
fn open_notification_menu(rel: &gtk4::Widget, _x: f64, _y: f64) {
    let menu = notify_section();
    let pop = PopoverMenu::from_model(Some(&menu));
    pop.set_has_arrow(false);
    let rect = gtk4::gdk::Rectangle::new(0, 0, 1, 1);
    pop.set_pointing_to(Some(&rect));
    pop.set_parent(rel);
    pop.popup();
    pop.connect_closed(move |p| p.unparent());
}
