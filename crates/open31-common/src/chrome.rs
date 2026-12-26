//! The Windows 3.1 window chrome, shared by every Open31 binary.
//!
//! Two flavours:
//!
//! * [`AppWindow`] — a top-level, undecorated GTK window that carries the
//!   classic Win 3.1 frame itself (system-menu glyph, title bar, minimize /
//!   maximize buttons). marco moves and maximizes it: dragging the title
//!   bar starts an EWMH interactive move (`GdkToplevel::begin_move`), the
//!   buttons call GTK's `minimize()`/`maximize()`. Alt+Space opens the
//!   classic system menu (letters R/N/X/C). Every separate program binary
//!   (winfile, notepad, cardfile, control, calc, clock, write, dos) opens
//!   exactly one of these — a real separate window, like the retail
//!   PROGMAN.EXE launched separate EXEs.
//!
//! * [`MdiWindow`] — the in-shell MDI child used by the Program Manager for
//!   its group windows (drag on the GtkFixed desktop, minimize to a desktop
//!   icon, Alt+Space menu), ported unchanged from the proven shell.rs of
//!   v0.4.4.
//!
//! Accessibility (project-owner policy, v1.0.0): **default labels only**.
//! The frame buttons are visual-only (presentation role, never focusable,
//! never labelled); the blind path is Alt+Space + the Win 3.1 letters
//! R/N/X/C with the result announced once. Window titles are the visible
//! text — Orca reads them naturally, exactly once.

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::icon_path;

// ---------------------------------------------------------------------------
// Top-level application window (used by every open31-* binary)
// ---------------------------------------------------------------------------

pub struct AppWindow {
    pub window: ApplicationWindow,
    /// The box apps fill with their UI (below the title bar).
    pub content: Box,
}

thread_local! {
    /// All live AppWindows of this process — used to re-apply the colour
    /// scheme live and to close dialogs against the right parent.
    static APP_WINDOWS: RefCell<Vec<ApplicationWindow>> = RefCell::new(Vec::new());
}

impl AppWindow {
    pub fn new(app: &Application, title: &str, w: i32, h: i32) -> AppWindow {
        let window = ApplicationWindow::builder()
            .application(app)
            .title(title)
            .decorated(false)
            .default_width(w)
            .default_height(h)
            .build();
        window.add_css_class("win31-window");
        apply_scheme_classes(&window);

        let root = Box::new(Orientation::Vertical, 0);
        root.add_css_class("win31-frame");

        // ---- title bar ----
        let titlebar = Box::new(Orientation::Horizontal, 2);
        titlebar.add_css_class("titlebar31");

        let sysmenu = Button::new();
        sysmenu.add_css_class("titlebtn");
        let sysimg = Image::from_file(icon_path("sysmenu"));
        sysimg.set_pixel_size(12);
        sysmenu.set_child(Some(&sysimg));
        sysmenu.set_accessible_role(AccessibleRole::Presentation);
        sysmenu.set_can_focus(false);

        let title_label = Label::new(Some(title));
        title_label.add_css_class("title31");
        title_label.set_hexpand(true);
        title_label.set_xalign(0.0);
        title_label.set_halign(Align::Start);
        title_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        title_label.set_accessible_role(AccessibleRole::Presentation);

        let minbtn = Button::new();
        minbtn.add_css_class("titlebtn");
        let minimg = Image::from_file(icon_path("minbtn"));
        minimg.set_pixel_size(12);
        minbtn.set_child(Some(&minimg));
        minbtn.set_accessible_role(AccessibleRole::Presentation);
        minbtn.set_can_focus(false);

        let maxbtn = Button::new();
        maxbtn.add_css_class("titlebtn");
        let maximg = Image::from_file(icon_path("maxbtn"));
        maximg.set_pixel_size(12);
        maxbtn.set_child(Some(&maximg));
        maxbtn.set_accessible_role(AccessibleRole::Presentation);
        maxbtn.set_can_focus(false);

        titlebar.append(&sysmenu);
        titlebar.append(&title_label);
        titlebar.append(&minbtn);
        titlebar.append(&maxbtn);

        let content = Box::new(Orientation::Vertical, 0);
        content.add_css_class("win31-content");

        root.append(&titlebar);
        root.append(&content);
        window.set_child(Some(&root));

        // ---- drag the title bar = interactive move (marco does the work) ----
        {
            let win = window.clone();
            let tb = titlebar.clone();
            let drag = GestureDrag::new();
            drag.connect_drag_begin(move |_d, x, y| {
                if win.is_maximized() {
                    return;
                }
                if let Some(surface) = win.surface() {
                    // gesture coords are titlebar-local; translate to window
                    if let Some((wx, wy)) = tb.translate_coordinates(&win, x, y) {
                        if let Some(tl) = surface.downcast_ref::<gtk4::gdk::Toplevel>() {
                            if let Some(seat) = gtk4::gdk::Display::default()
                                .as_ref()
                                .and_then(|d| d.default_seat())
                            {
                                if let Some(ptr) = seat.pointer() {
                                    tl.begin_move(&ptr, 1, wx, wy, 0);
                                }
                            }
                        }
                    }
                }
            });
            titlebar.add_controller(drag);
        }

        // ---- double-click the title bar = maximize ----
        {
            let win = window.clone();
            let click = GestureClick::new();
            click.set_propagation_phase(PropagationPhase::Capture);
            click.connect_released(move |g, n, _x, _y| {
                if n == 2 && g.current_button() == 1 {
                    if win.is_maximized() {
                        win.unmaximize();
                    } else {
                        win.maximize();
                    }
                }
            });
            titlebar.add_controller(click);
        }

        // ---- buttons ----
        {
            let win = window.clone();
            minbtn.connect_clicked(move |_| win.minimize());
            let win = window.clone();
            maxbtn.connect_clicked(move |_| {
                if win.is_maximized() {
                    win.unmaximize();
                } else {
                    win.maximize();
                }
            });
            let win = window.clone();
            let sm = sysmenu.clone();
            sysmenu.connect_clicked(move |_| {
                sysmenu_popover(&win, &sm);
            });
        }

        // ---- Alt+Space = the classic system menu ----
        {
            let win = window.clone();
            let sm = sysmenu.clone();
            let key = EventControllerKey::new();
            key.set_propagation_phase(PropagationPhase::Capture);
            key.connect_key_pressed(move |_, key, _code, mod_| {
                let alt = mod_.contains(gtk4::gdk::ModifierType::ALT_MASK);
                if alt && key.name().as_deref() == Some("space") {
                    sysmenu_popover(&win, &sm);
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            window.add_controller(key);
        }

        // ---- the a11y live region (hidden sr-only label) ----
        {
            let announce = Label::new(None);
            announce.add_css_class("sr-only");
            announce.set_size_request(0, 0);
            root.append(&announce);
            crate::init_live_region(&announce);
        }

        APP_WINDOWS.with(|l| l.borrow_mut().push(window.clone()));

        AppWindow { window, content }
    }

    /// Show and focus the window.
    pub fn show(&self) {
        self.window.present();
    }

    /// The transient parent every dialog of this app should use.
    pub fn as_transient(&self) -> &ApplicationWindow {
        &self.window
    }
}

/// Apply the dark31 / hc31 colour scheme classes to one window.
pub fn apply_scheme_classes<W: IsA<gtk4::Widget>>(w: &W) {
    for c in ["dark31", "hc31"] {
        w.remove_css_class(c);
    }
    match crate::settings::get().scheme {
        crate::Scheme::Dark => w.add_css_class("dark31"),
        crate::Scheme::HighContrast => w.add_css_class("hc31"),
        crate::Scheme::Light => {}
    }
}

/// Re-apply the scheme to every window of this process (live change).
pub fn apply_scheme_live(scheme: crate::Scheme) {
    crate::settings::with_mut(|s| s.scheme = scheme);
    APP_WINDOWS.with(|l| {
        for w in l.borrow().iter() {
            apply_scheme_classes(w);
        }
    });
}

/// The classic Alt+Space system menu for a top-level window:
/// non-focusable buttons + the Win 3.1 control-menu letters. The menu is
/// announced once on open; every action announces its result.
pub fn sysmenu_popover(win: &ApplicationWindow, rel: &impl IsA<gtk4::Widget>) {
    let pop = Popover::new();
    pop.set_has_arrow(false);
    pop.set_autohide(true);
    let boxv = Box::new(Orientation::Vertical, 0);
    boxv.add_css_class("sysmenu31");

    let mk_item = |text: &str| -> Button {
        let b = Button::with_label(text);
        b.add_css_class("sysmenuitem31");
        b.set_can_focus(false);
        b.set_focusable(false);
        b
    };
    let b_restore = mk_item("Restore   (R)");
    let b_min = mk_item("Minimize   (N)");
    let b_max = mk_item("Maximize   (X)");
    let b_close = mk_item("Close   (C)");
    for b in [&b_restore, &b_min, &b_max, &b_close] {
        boxv.append(b);
    }
    pop.set_child(Some(&boxv));

    {
        let pop2 = pop.clone();
        let w = win.clone();
        b_restore.connect_clicked(move |_| {
            pop2.popdown();
            w.unmaximize();
            crate::announce("Window restored");
        });
    }
    {
        let pop2 = pop.clone();
        let w = win.clone();
        b_min.connect_clicked(move |_| {
            pop2.popdown();
            w.minimize();
        });
    }
    {
        let pop2 = pop.clone();
        let w = win.clone();
        b_max.connect_clicked(move |_| {
            pop2.popdown();
            w.maximize();
        });
    }
    {
        let pop2 = pop.clone();
        let w = win.clone();
        b_close.connect_clicked(move |_| {
            pop2.popdown();
            w.close();
        });
    }

    {
        let pop2 = pop.clone();
        let br = b_restore.clone();
        let bn = b_min.clone();
        let bx = b_max.clone();
        let bc = b_close.clone();
        let key = EventControllerKey::new();
        key.set_propagation_phase(PropagationPhase::Capture);
        key.connect_key_pressed(move |_, key, _code, _mod| {
            let name = key
                .name()
                .map(|n| n.to_ascii_lowercase())
                .unwrap_or_default();
            match name.as_str() {
                "r" => {
                    pop2.popdown();
                    br.emit_clicked();
                    glib::Propagation::Stop
                }
                "n" | "m" => {
                    pop2.popdown();
                    bn.emit_clicked();
                    glib::Propagation::Stop
                }
                "x" => {
                    pop2.popdown();
                    bx.emit_clicked();
                    glib::Propagation::Stop
                }
                "c" => {
                    pop2.popdown();
                    bc.emit_clicked();
                    glib::Propagation::Stop
                }
                "escape" => {
                    pop2.popdown();
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        pop.add_controller(key);
    }

    let rect = gtk4::gdk::Rectangle::new(0, 0, 1, 1);
    pop.set_pointing_to(Some(&rect));
    pop.set_parent(rel);
    pop.popup();
    pop.connect_closed(move |p| p.unparent());
    crate::announce("System menu: Restore R, Minimize N, Maximize X, Close C. Press the letter or Escape.");
}

// ---------------------------------------------------------------------------
// MDI child (Program Manager group windows) — ported from the proven
// v0.4.4 shell.rs, unchanged behaviour.
// ---------------------------------------------------------------------------

thread_local! {
    static WINDOWS: RefCell<Vec<Rc<MdiWindow>>> = RefCell::new(Vec::new());
}

pub fn window_list() -> Option<Vec<Rc<MdiWindow>>> {
    WINDOWS.with(|w| Some(w.borrow().clone()))
}

pub fn register(w: &Rc<MdiWindow>) {
    WINDOWS.with(|l| l.borrow_mut().push(w.clone()));
}

pub fn unregister(w: &MdiWindow) {
    WINDOWS.with(|l| l.borrow_mut().retain(|x| x.root != w.root));
}

pub struct MdiWindow {
    pub win_title: RefCell<String>,
    pub root: gtk4::Box,
    pub titlebar: gtk4::Box,
    pub sysmenu: Button,
    pub title: Label,
    pub content: gtk4::Box,
    pub fixed: Fixed,
    pub x: Cell<i32>,
    pub y: Cell<i32>,
    pub minimized: Cell<bool>,
    pub maximized: Cell<bool>,
    pub saved: Cell<(i32, i32)>,
    pub icon_name: RefCell<String>,
    pub icon_widget: RefCell<Option<gtk4::Box>>,
    pub focused: Cell<bool>,
    pub on_close: RefCell<Option<std::boxed::Box<dyn Fn()>>>,
}

impl MdiWindow {
    pub fn new(title: &str, icon: &str, fixed: &Fixed, x: i32, y: i32) -> Rc<MdiWindow> {
        let root = gtk4::Box::new(Orientation::Vertical, 0);
        root.add_css_class("win31-window");
        // One clean AT-SPI identity per MDI child: role dialog, name = the
        // visible title. No extra labels (default-labels policy).
        root.set_accessible_role(AccessibleRole::Dialog);
        root.update_property(&[gtk4::accessible::Property::Label(title)]);
        root.set_focusable(true);

        let titlebar = gtk4::Box::new(Orientation::Horizontal, 2);
        titlebar.add_css_class("titlebar31");

        let sysmenu = Button::new();
        sysmenu.add_css_class("titlebtn");
        let sysimg = Image::from_file(icon_path("sysmenu"));
        sysimg.set_pixel_size(12);
        sysmenu.set_child(Some(&sysimg));
        sysmenu.set_accessible_role(AccessibleRole::Presentation);
        sysmenu.set_can_focus(false);

        let title_label = Label::new(Some(title));
        title_label.add_css_class("title31");
        title_label.set_hexpand(true);
        title_label.set_xalign(0.0);
        title_label.set_halign(Align::Start);
        title_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        title_label.set_accessible_role(AccessibleRole::Presentation);

        let minbtn = Button::new();
        minbtn.add_css_class("titlebtn");
        let minimg = Image::from_file(icon_path("minbtn"));
        minimg.set_pixel_size(12);
        minbtn.set_child(Some(&minimg));
        minbtn.set_accessible_role(AccessibleRole::Presentation);
        minbtn.set_can_focus(false);

        let maxbtn = Button::new();
        maxbtn.add_css_class("titlebtn");
        let maximg = Image::from_file(icon_path("maxbtn"));
        maximg.set_pixel_size(12);
        maxbtn.set_child(Some(&maximg));
        maxbtn.set_accessible_role(AccessibleRole::Presentation);
        maxbtn.set_can_focus(false);

        titlebar.append(&sysmenu);
        titlebar.append(&title_label);
        titlebar.append(&minbtn);
        titlebar.append(&maxbtn);

        let content = gtk4::Box::new(Orientation::Vertical, 0);
        content.add_css_class("win31-content");
        root.append(&titlebar);
        root.append(&content);

        fixed.put(&root, x as f64, y as f64);

        let w = Rc::new(MdiWindow {
            win_title: RefCell::new(title.to_string()),
            root,
            titlebar,
            sysmenu: sysmenu.clone(),
            title: title_label,
            content,
            fixed: fixed.clone(),
            x: Cell::new(x),
            y: Cell::new(y),
            minimized: Cell::new(false),
            maximized: Cell::new(false),
            saved: Cell::new((x, y)),
            icon_name: RefCell::new(icon.to_string()),
            icon_widget: RefCell::new(None),
            focused: Cell::new(false),
            on_close: RefCell::new(None),
        });

        // focus / raise on click
        {
            let wc = w.clone();
            let click = GestureClick::new();
            click.set_propagation_phase(PropagationPhase::Capture);
            click.connect_pressed(move |_, _n, _x, _y| {
                wc.raise();
            });
            w.root.add_controller(click);
        }

        // title-bar drag
        {
            let wc = w.clone();
            let drag = GestureDrag::new();
            drag.connect_drag_update(move |_d, dx, dy| {
                if wc.minimized.get() || wc.maximized.get() {
                    return;
                }
                let (nx, ny) = (wc.x.get() as f64 + dx, wc.y.get() as f64 + dy);
                wc.move_to(nx.max(0.0), ny.max(0.0));
            });
            w.titlebar.add_controller(drag);
        }

        // double-click title bar: maximize
        {
            let wc = w.clone();
            let click = GestureClick::new();
            click.set_propagation_phase(PropagationPhase::Capture);
            click.connect_released(move |g, n, _x, _y| {
                if n == 2 && g.current_button() == 1 {
                    wc.toggle_maximize();
                }
            });
            w.titlebar.add_controller(click);
        }

        // Alt+Space: the system menu of this MDI child
        {
            let wc = w.clone();
            let key = EventControllerKey::new();
            key.set_propagation_phase(PropagationPhase::Capture);
            key.connect_key_pressed(move |_, key, _code, mod_| {
                let alt = mod_.contains(gtk4::gdk::ModifierType::ALT_MASK);
                if alt && key.name().as_deref() == Some("space") {
                    wc.open_sysmenu(&wc.sysmenu);
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            w.root.add_controller(key);
        }

        // buttons
        {
            let wc = w.clone();
            minbtn.connect_clicked(move |_| wc.minimize());
            let wc = w.clone();
            maxbtn.connect_clicked(move |_| wc.toggle_maximize());
            let wc = w.clone();
            let sm = sysmenu.clone();
            sysmenu.connect_clicked(move |_| wc.open_sysmenu(&sm));
        }
        register(&w);
        w.raise();
        w
    }

    pub fn set_content(&self, widget: &impl IsA<gtk4::Widget>) {
        self.content.append(widget);
    }

    pub fn set_title(&self, title: &str) {
        self.title.set_text(title);
        *self.win_title.borrow_mut() = title.to_string();
        self.root
            .update_property(&[gtk4::accessible::Property::Label(title)]);
    }

    /// Grab keyboard focus on the first focusable widget inside this
    /// window's content (recursively).
    pub fn focus_first(&self) {
        if let Some(w) = first_focusable(&self.content) {
            w.grab_focus();
        }
    }

    /// Bring this window to front, restore it if minimized, move keyboard
    /// focus inside. No forced speech: Orca reads the newly focused widget
    /// and this window's title in its accessible ancestry.
    pub fn focus_window(self: &Rc<Self>) {
        if self.minimized.get() {
            self.restore();
        } else {
            self.raise();
        }
        self.focus_first();
    }

    pub fn move_to(&self, x: f64, y: f64) {
        self.x.set(x as i32);
        self.y.set(y as i32);
        self.fixed.move_(&self.root, x, y);
    }

    pub fn raise(&self) {
        let (x, y) = (self.x.get() as f64, self.y.get() as f64);
        self.fixed.remove(&self.root);
        self.fixed.put(&self.root, x, y);
        self.root
            .update_property(&[gtk4::accessible::Property::Label(&self.win_title.borrow())]);
        if let Some(list) = window_list() {
            for other in list {
                let on = other.root == self.root;
                other.focused.set(on);
                if on {
                    other.titlebar.add_css_class("focused");
                    other.titlebar.remove_css_class("unfocused");
                } else {
                    other.titlebar.remove_css_class("focused");
                    other.titlebar.add_css_class("unfocused");
                }
            }
        }
    }

    pub fn close(self: &Rc<Self>) {
        let was_focused = self.focused.get();
        if let Some(f) = self.on_close.borrow().as_ref() {
            f();
        }
        self.fixed.remove(&self.root);
        if let Some(iconw) = self.icon_widget.borrow_mut().take() {
            self.fixed.remove(&iconw);
        }
        unregister(self);
        // Focus never goes silent: closing the focused window hands the
        // keyboard to the most recently opened remaining window.
        if was_focused {
            if let Some(list) = window_list() {
                if let Some(last) = list.last() {
                    last.focus_window();
                }
            }
        }
    }

    pub fn minimize(self: &Rc<Self>) {
        if self.minimized.get() {
            return;
        }
        self.minimized.set(true);
        self.root.set_visible(false);
        if self.focused.get() {
            self.focused.set(false);
            if let Some(list) = window_list() {
                if let Some(next) = list
                    .iter()
                    .rev()
                    .find(|w| !w.minimized.get() && w.root != self.root)
                {
                    next.focus_window();
                }
            }
        }
        let iconbox = gtk4::Box::new(Orientation::Vertical, 2);
        let img = Image::from_file(icon_path(&self.icon_name.borrow()));
        img.set_pixel_size(32);
        let lbl = Label::new(Some(&self.title.text()));
        lbl.add_css_class("iconlabel31");
        iconbox.append(&img);
        iconbox.append(&lbl);
        iconbox.add_css_class("deskicon31");
        let ix = self.x.get();
        let iy = self.fixed.height().max(400) as i32 - 64;
        self.fixed.put(&iconbox, ix as f64, iy as f64);
        {
            let wc = self.clone();
            let click = GestureClick::new();
            click.connect_released(move |_, _n, _x, _y| wc.restore());
            iconbox.add_controller(click);
        }
        *self.icon_widget.borrow_mut() = Some(iconbox);
        crate::announce(&format!("{} minimized", self.title.text()));
    }

    pub fn restore(self: &Rc<Self>) {
        if !self.minimized.get() {
            return;
        }
        self.minimized.set(false);
        self.root.set_visible(true);
        if let Some(iconw) = self.icon_widget.borrow_mut().take() {
            self.fixed.remove(&iconw);
        }
        self.raise();
        crate::announce(&format!("{} restored", self.title.text()));
    }

    pub fn toggle_maximize(self: &Rc<Self>) {
        if self.maximized.get() {
            let (x, y) = self.saved.get();
            self.maximized.set(false);
            self.root.set_size_request(-1, -1);
            self.move_to(x as f64, y as f64);
        } else {
            self.saved.set((self.x.get(), self.y.get()));
            self.maximized.set(true);
            let fw = (self.fixed.width() - 8).max(200);
            let fh = (self.fixed.height() - 8).max(200);
            self.root.set_size_request(fw, fh);
            self.move_to(4.0, 4.0);
        }
    }

    pub fn resize(&self, wpx: i32, hpx: i32) {
        self.root.set_size_request(wpx, hpx);
    }

    /// Alt+Space system menu of this MDI child: non-focusable buttons +
    /// the Win 3.1 control-menu letters (R/N/X/C), result announced.
    pub fn open_sysmenu(self: &Rc<Self>, rel: &Button) {
        let pop = Popover::new();
        pop.set_has_arrow(false);
        pop.set_autohide(true);
        let boxv = gtk4::Box::new(Orientation::Vertical, 0);
        boxv.add_css_class("sysmenu31");

        let mk_item = |text: &str| -> Button {
            let b = Button::with_label(text);
            b.add_css_class("sysmenuitem31");
            b.set_can_focus(false);
            b.set_focusable(false);
            b
        };
        let b_restore = mk_item("Restore   (R)");
        let b_min = mk_item("Minimize   (N)");
        let b_max = mk_item("Maximize   (X)");
        let b_close = mk_item("Close   (C)");
        for b in [&b_restore, &b_min, &b_max, &b_close] {
            boxv.append(b);
        }
        pop.set_child(Some(&boxv));

        {
            let w = self.clone();
            let pop2 = pop.clone();
            b_restore.connect_clicked(move |_| {
                pop2.popdown();
                w.restore();
            });
        }
        {
            let w = self.clone();
            let pop2 = pop.clone();
            b_min.connect_clicked(move |_| {
                pop2.popdown();
                w.minimize();
            });
        }
        {
            let w = self.clone();
            let pop2 = pop.clone();
            b_max.connect_clicked(move |_| {
                pop2.popdown();
                w.toggle_maximize();
            });
        }
        {
            let w = self.clone();
            let pop2 = pop.clone();
            b_close.connect_clicked(move |_| {
                pop2.popdown();
                w.close();
            });
        }

        {
            let pop2 = pop.clone();
            let br = b_restore.clone();
            let bn = b_min.clone();
            let bx = b_max.clone();
            let bc = b_close.clone();
            let key = EventControllerKey::new();
            key.set_propagation_phase(PropagationPhase::Capture);
            key.connect_key_pressed(move |_, key, _code, _mod| {
                let name = key
                    .name()
                    .map(|n| n.to_ascii_lowercase())
                    .unwrap_or_default();
                match name.as_str() {
                    "r" => {
                        pop2.popdown();
                        br.emit_clicked();
                        glib::Propagation::Stop
                    }
                    "n" | "m" => {
                        pop2.popdown();
                        bn.emit_clicked();
                        glib::Propagation::Stop
                    }
                    "x" => {
                        pop2.popdown();
                        bx.emit_clicked();
                        glib::Propagation::Stop
                    }
                    "c" => {
                        pop2.popdown();
                        bc.emit_clicked();
                        glib::Propagation::Stop
                    }
                    "escape" => {
                        pop2.popdown();
                        glib::Propagation::Stop
                    }
                    _ => glib::Propagation::Proceed,
                }
            });
            pop.add_controller(key);
        }

        let rect = gtk4::gdk::Rectangle::new(0, 0, 1, 1);
        pop.set_pointing_to(Some(&rect));
        pop.set_parent(rel);
        pop.popup();
        pop.connect_closed(move |p| p.unparent());
        crate::announce(
            "System menu: Restore R, Minimize N, Maximize X, Close C. Press the letter or Escape.",
        );
    }
}

/// Depth-first search for the first focusable descendant widget.
pub fn first_focusable(w: &impl IsA<gtk4::Widget>) -> Option<gtk4::Widget> {
    if w.can_focus() && w.is_focusable() {
        return Some(w.clone().upcast());
    }
    let mut it = w.first_child();
    while let Some(c) = it {
        it = c.next_sibling();
        if let Some(found) = first_focusable(&c) {
            return Some(found);
        }
    }
    None
}

/// Classic 3.1 message dialog (modal, ding sound, gray).
pub fn message(parent: Option<&impl IsA<Window>>, title: &str, text: &str) {
    crate::play_sound(crate::DING);
    let dlg = MessageDialog::new(
        parent,
        DialogFlags::MODAL,
        MessageType::Info,
        ButtonsType::Ok,
        text,
    );
    dlg.set_title(Some(title));
    dlg.connect_response(|d, _r| {
        d.destroy();
    });
    dlg.show();
}
