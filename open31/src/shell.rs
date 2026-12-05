//! Open31 shell: classic Program Manager MDI window manager.
//! Windows are Win31Window widgets laid out on a GtkFixed (the MDI parent),
//! draggable by title bar, minimize-able to desktop icons, with a system menu.

use gtk4::prelude::*;
use gtk4::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

thread_local! {
    static WINDOWS: RefCell<Vec<Rc<Win31Window>>> = RefCell::new(Vec::new());
}

pub fn window_list() -> Option<Vec<Rc<Win31Window>>> {
    WINDOWS.with(|w| Some(w.borrow().clone()))
}

pub fn register(w: &Rc<Win31Window>) {
    WINDOWS.with(|l| l.borrow_mut().push(w.clone()));
}

pub fn unregister(w: &Win31Window) {
    WINDOWS.with(|l| l.borrow_mut().retain(|x| x.root != w.root));
}

/// The MDI child that really holds keyboard focus right now (GTK focus
/// chain), if any. Alt+F4 uses this: program/group window → close it,
/// Program Manager itself → the classic Exit Windows dialog.
pub fn focused_window() -> Option<Rc<Win31Window>> {
    let mw = crate::main_window()?;
    let fw = mw.focus_child()?;
    WINDOWS.with(|l| {
        l.borrow()
            .iter()
            .find(|w| widget_is_ancestor(w.root.upcast_ref(), &fw))
            .cloned()
    })
}

/// `true` when `desc` is `anc` itself or a descendant of it.
fn widget_is_ancestor(anc: &gtk4::Widget, desc: &gtk4::Widget) -> bool {
    let mut cur = Some(desc.clone());
    while let Some(c) = cur {
        if c == *anc {
            return true;
        }
        cur = c.parent();
    }
    false
}

pub fn icon_path(name: &str) -> String {
    if let Ok(dir) = std::env::var("OPEN31_ASSETS") {
        return format!("{}/icons/{}.png", dir, name);
    }
    format!("{}/assets/icons/{}.png", env!("CARGO_MANIFEST_DIR"), name)
}

pub struct Win31Window {
    /// AT-SPI identity of this MDI child (v0.4): title used for the
    /// accessible name and for Orca announcements on open/switch.
    pub win_title: RefCell<String>,
    pub root: gtk4::Box,
    pub titlebar: gtk4::Box,
    /// v0.4.3: the control-menu button — visual ONLY (presentation role,
    /// never focusable, invisible to Orca). Blind users open the same
    /// menu with Alt+Space anywhere in the window; the owner asked for
    /// the old "≡" text glyph to go because screen readers read it as
    /// "identical to" and it polluted the focus chain.
    pub sysmenu: gtk4::Button,
    pub title: gtk4::Label,
    pub content: gtk4::Box,
    pub fixed: gtk4::Fixed,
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

impl Win31Window {
    pub fn new(title: &str, icon: &str, fixed: &gtk4::Fixed, x: i32, y: i32) -> Rc<Win31Window> {
        let root = gtk4::Box::new(Orientation::Vertical, 0);
        root.add_css_class("win31-window");
        // v0.4 accessibility: expose every MDI child to AT-SPI/Orca as a
        // real dialog-like window with the window title as its accessible
        // name (role Group was invisible to screen readers — the blind-user
        // a11y bug of v0.3). Orca announces "<title> dialog" when focus
        // enters and lists it in the window hierarchy.
        root.set_accessible_role(AccessibleRole::Dialog);
        crate::a11y::set_label(&root, title);
        root.set_focusable(true);

        let titlebar = gtk4::Box::new(Orientation::Horizontal, 2);
        titlebar.add_css_class("titlebar31");

        // ---- v0.4.3 (project-owner request): the control-menu button is
        // a REAL PNG glyph (the wide Win 3.1 bar), not the unicode "≡"
        // (U+2261 IDENTICAL TO) that Orca read aloud as "identical to" and
        // that sighted users mistook for an equals sign. The button is
        // presentational: presentation role + never focusable, so Orca
        // NEVER reads it and Tab never lands on it. Blind users press
        // Alt+Space anywhere in the window (below) — mouse users click.
        let sysmenu = gtk4::Button::new();
        sysmenu.add_css_class("titlebtn");
        let sysimg = gtk4::Image::from_file(icon_path("sysmenu"));
        sysimg.set_pixel_size(12);
        sysmenu.set_child(Some(&sysimg));
        sysmenu.set_accessible_role(AccessibleRole::Presentation);
        sysmenu.set_can_focus(false);

        let title_label = gtk4::Label::new(Some(title));
        title_label.add_css_class("title31");
        title_label.set_hexpand(true);
        title_label.set_xalign(0.0);
        title_label.set_halign(Align::Start);
        title_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        // v0.4.4 (project-owner request, "accessibility better"): the
        // visible title text is DECORATION — the window root already
        // carries the title as its AT-SPI name, so Orca read the label
        // a second time ("Program Manager, Program Manager"). Make the
        // label presentational: one clean announcement per window.
        title_label.set_accessible_role(AccessibleRole::Presentation);

        // ---- v0.4.3: Minimize / Maximize buttons get real PNG glyphs
        // (the authentic solid triangles).
        // v0.4.4 (project-owner request, verbatim: "make minimize,
        // maximize, close NOT FOCUSABLE"): they are now purely visual /
        // mouse targets — presentation role, never in the Tab chain,
        // never announced by Orca. Blind users do everything with
        // **Alt+Space** (the keyboard system menu below), exactly the
        // model the owner described: "the icons only for sighted users,
        // only the Alt+Space shortcut for the blind".
        let minbtn = gtk4::Button::new();
        minbtn.add_css_class("titlebtn");
        let minimg = gtk4::Image::from_file(icon_path("minbtn"));
        minimg.set_pixel_size(12);
        minbtn.set_child(Some(&minimg));
        minbtn.set_accessible_role(AccessibleRole::Presentation);
        minbtn.set_can_focus(false);

        let maxbtn = gtk4::Button::new();
        maxbtn.add_css_class("titlebtn");
        let maximg = gtk4::Image::from_file(icon_path("maxbtn"));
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

        let w = Rc::new(Win31Window {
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

        // ---- focus / raise on click ----
        {
            let wc = w.clone();
            let click = GestureClick::new();
            click.set_propagation_phase(PropagationPhase::Capture);
            click.connect_pressed(move |_, _n, _x, _y| {
                wc.raise();
            });
            w.root.add_controller(click);
        }

        // ---- title-bar drag ----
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

        // ---- double-click title bar: maximize ----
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

        // ---- v0.4.3 (project-owner request): Alt+Space opens the classic
        // Windows 3.1 system menu of THIS window — Restore / Minimize /
        // Maximize / Close — with full keyboard navigation and Orca
        // announcement of every item. This is the BLIND user's path to the
        // menu: the on-titlebar control-menu button is sighted-only.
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

        // ---- buttons ----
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
        // v0.4: focus/announce happen after the caller fills the content
        // (see apps::launch → focus_window); content is empty here.
        w
    }

    /// Grab keyboard focus on the first focusable widget inside this
    /// window's content (recursively). Keeps Alt+Tab/Orca usable.
    pub fn focus_first(&self) {
        if let Some(w) = first_focusable(&self.content) {
            w.grab_focus();
        }
    }

    /// Bring this window to front, restore it if minimized, move keyboard
    /// focus inside. No forced speech: Orca reads the newly focused widget
    /// (and the window title label in its ancestor chain) on focus change.
    pub fn focus_window(self: &Rc<Self>) {
        if self.minimized.get() {
            self.restore();
        } else {
            self.raise();
        }
        self.focus_first();
    }

    /// v0.4 Alt+Tab inside the shell: cycle the MDI child windows.
    /// The built-in WM grabs real Alt+Tab for top-level X windows; this
    /// path is used when the shell itself owns the key (no host WM) and
    /// from the Task List (Ctrl+Esc).
    pub fn cycle_windows(backward: bool) {
        let list = match window_list() {
            Some(l) if !l.is_empty() => l,
            _ => return,
        };
        // v0.4.4 (project-owner request): Alt+Tab switches WINDOWS only —
        // program windows and Task-List-reachable tasks. The Program
        // Manager GROUP windows are NOT in this cycle any more: the ONLY
        // way to move between groups is **Ctrl+Tab** / Ctrl+Shift+Tab
        // (progman::cycle_groups). Minimized windows are skipped (they
        // would silently swallow the switch); Alt+Tab to a minimized
        // task is still possible from the Ctrl+Esc Task List, which
        // restores it.
        let groups = crate::progman::group_roots();
        let list: Vec<Rc<Win31Window>> = list
            .into_iter()
            .filter(|w| !groups.contains(&w.root) && !w.minimized.get())
            .collect();
        if list.is_empty() {
            // v0.4.4: never leave the blind user in silence — say WHY
            // nothing switched.
            crate::a11y::announce("No other windows. Only the Program Manager groups are open; press Ctrl+Tab to move between groups.");
            return;
        }
        // currently focused window (last raised)
        let cur = list.iter().position(|w| w.focused.get());
        let n = list.len();
        let next = match cur {
            None => 0,
            Some(i) => {
                if backward {
                    (i + n - 1) % n
                } else {
                    (i + 1) % n
                }
            }
        };
        list[next].focus_window();
        // v0.4.3 (Window-Eyes REA evidence, string ids [7]/"Activated" and
        // verbosity option "Window Activated = Always"): the real Win 3.1
        // screen reader announces "<title> Activated" on every task
        // switch, so the blind user always knows which window they landed
        // on. Announced only on keyboard cycling, never on mouse clicks.
        let t = list[next].title.text().to_string();
        crate::a11y::announce(&format!("{} activated", t));
    }

    /// v0.4: the authentic Windows 3.1 **Task List** (Ctrl+Esc).
    /// A modal dialog listing every open window; Switch To / End Task /
    /// Cascade / Tile / Cancel. This is the blind-user friendly way to
    /// reach any window (announced one by one, Enter = Switch To).
    pub fn task_list() {
        let parent = crate::main_window();
        crate::audio::play(crate::audio::DING);
        let dlg = gtk4::Dialog::builder().title("Task List").modal(true);
        let dlg = if let Some(p) = &parent { dlg.transient_for(p) } else { dlg };
        let dlg = dlg.build();
        dlg.add_button("Cancel", gtk4::ResponseType::Cancel);
        dlg.add_button("Cascade", gtk4::ResponseType::Apply);
        dlg.add_button("Tile", gtk4::ResponseType::Help);
        dlg.add_button("End Task", gtk4::ResponseType::No);
        dlg.add_button("Switch To", gtk4::ResponseType::Ok);

        let list = window_list().unwrap_or_default();
        let lb = gtk4::ListBox::new();
        lb.set_selection_mode(SelectionMode::Single);
        for w in &list {
            let row = gtk4::ListBoxRow::new();
            let lbl = gtk4::Label::new(Some(&w.title.text()));
            lbl.set_xalign(0.0);
            lbl.set_margin_top(2);
            lbl.set_margin_bottom(2);
            lbl.set_margin_start(6);
            lbl.set_margin_end(6);
            row.set_child(Some(&lbl));
            lb.append(&row);
        }
        let sc = gtk4::ScrolledWindow::new();
        sc.set_child(Some(&lb));
        sc.set_min_content_height(220);
        sc.set_min_content_width(320);
        sc.set_policy(PolicyType::Never, PolicyType::Automatic);
        let content = dlg.content_area();
        content.set_margin_top(10);
        content.set_margin_bottom(10);
        content.set_margin_start(10);
        content.set_margin_end(10);
        content.append(&sc);

        // no per-row announce: Orca reads ListBox rows on selection change
        // (verbosity fix — every arrow key used to speak twice)

        let d2 = dlg.clone();
        let list2 = list.clone();
        lb.connect_row_activated(move |_lb, row| {
            let idx = row.index().max(0) as usize;
            if let Some(w) = list2.get(idx) {
                w.focus_window();
            }
            d2.destroy();
        });

        let l3 = lb.clone();
        dlg.connect_response(move |d, r| {
            let idx = l3
                .selected_row()
                .map(|s| s.index().max(0) as usize);
            match r {
                gtk4::ResponseType::Ok => {
                    if let (Some(i), Some(list)) = (idx, window_list()) {
                        if let Some(w) = list.get(i) {
                            w.focus_window();
                        }
                    }
                    d.destroy();
                }
                gtk4::ResponseType::No => {
                    if let (Some(i), Some(list)) = (idx, window_list()) {
                        if let Some(w) = list.get(i) {
                            crate::a11y::announce(&format!("Ending task {}", w.title.text()));
                            w.close();
                        }
                    }
                    d.destroy();
                    // reopen so the list reflects the closed task
                    Self::task_list();
                }
                gtk4::ResponseType::Apply => {
                    d.destroy();
                    gtk4::Application::default().activate_action("cascade", None);
                }
                gtk4::ResponseType::Help => {
                    d.destroy();
                    gtk4::Application::default().activate_action("tile", None);
                }
                _ => d.destroy(),
            }
        });
        // preselect the currently focused window
        if let Some(cur) = list.iter().position(|w| w.focused.get()) {
            if let Some(row) = lb.row_at_index(cur as i32) {
                lb.select_row(Some(&row));
            }
        }
        if let Some(row) = lb.row_at_index(0) {
            row.grab_focus();
        }
        dlg.show();
        crate::a11y::announce("Task List. Up and Down arrows choose a window, Enter switches to it");
    }

    /// v0.4.3 (project-owner request): Alt+F4 inside the shell closes the
    /// ACTIVE window — like Windows 3.1. When the active window is a
    /// program/group window it is closed; when Program Manager itself is
    /// active (no MDI child focused) the classic **Exit Windows** dialog
    /// opens. Called from main.rs (GTK fallback) and from the WM thread
    /// via the main context (session WM grabbed Alt+F4).
    pub fn alt_f4() {
        match focused_window() {
            Some(w) => {
                let t = w.title.text().to_string();
                crate::a11y::announce(&format!("Closing {}", t));
                w.close();
            }
            None => {
                // Program Manager itself → Exit Windows dialog
                if let Some(mw) = crate::main_window() {
                    mw.close();
                }
            }
        }
    }

    pub fn set_content(&self, widget: &impl IsA<Widget>) {
        self.content.append(widget);
    }

    pub fn move_to(&self, x: f64, y: f64) {
        self.x.set(x as i32);
        self.y.set(y as i32);
        self.fixed.move_(&self.root, x, y);
    }

    pub fn raise(&self) {
        // GtkFixed stacking = insertion order: re-put moves to top
        let (x, y) = (self.x.get() as f64, self.y.get() as f64);
        self.fixed.remove(&self.root);
        self.fixed.put(&self.root, x, y);
        // v0.4: keep the AT-SPI name in sync when the title changes
        crate::a11y::set_label(&self.root, &self.win_title.borrow());
        // focus styling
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
        // a11y: when the focused window closes, hand keyboard focus to a
        // remaining window so the screen reader never goes silent.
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
        // v0.4.4 (project-owner bug report: "everything has bugs"): when
        // the minimized window owned keyboard focus, focus used to die on
        // the invisible window — Orca went silent and Tab did nothing.
        // Hand focus to the most recently opened remaining window (a
        // group window if that is all there is) BEFORE touching the icon.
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
        let img = gtk4::Image::from_file(icon_path(&self.icon_name.borrow()));
        img.set_pixel_size(32);
        let lbl = gtk4::Label::new(Some(&self.title.text()));
        lbl.add_css_class("iconlabel31");
        iconbox.append(&img);
        iconbox.append(&lbl);
        iconbox.add_css_class("deskicon31");
        let ix = self.x.get();
        let iy = self.fixed.height().max(400) as i32 - 64;
        self.fixed.put(&iconbox, ix as f64, iy as f64);
        crate::a11y::set_label(&iconbox, &format!("Minimized window {}, click to restore", self.title.text()));
        {
            let wc = self.clone();
            let click = GestureClick::new();
            click.connect_released(move |_, _n, _x, _y| wc.restore());
            iconbox.add_controller(click);
        }
        *self.icon_widget.borrow_mut() = Some(iconbox);
        crate::a11y::announce(&format!("{} minimized", self.title.text()));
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
        crate::a11y::announce(&format!("{} restored", self.title.text()));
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

    /// v0.4.3 (project-owner request): Alt+Space opens the classic
    /// Windows 3.1 system menu of THIS window — Restore / Minimize /
    /// Maximize / Close.
    ///
    /// v0.4.4 rewrite (project-owner request, verbatim: "make Minimize /
    /// Maximize / Close NOT FOCUSABLE"): the old PopoverMenu made every
    /// menu item a focusable modelbutton, so the popover grabbed the
    /// focus chain and Orca started reading menu widgets instead of the
    /// user's work. The menu is now a plain popover of **non-focusable**
    /// buttons — mouse users click; the blind user drives it with the
    /// authentic Win 3.1 system-menu LETTERS (the underlined keys of the
    /// real Control menu): **R**=Restore, **N**=Minimize (uNdline),
    /// **X**=Maximize, **C**=Close, Escape closes. On open we announce
    /// the menu once (Window-Eyes "Menu Mode" model: read the menu, wait
    /// for the letter) and after every action we announce the RESULT —
    /// so Orca never falls silent and no focus is ever trapped.
    pub fn open_sysmenu(self: &Rc<Self>, rel: &gtk4::Button) {
        let pop = Popover::new();
        pop.set_has_arrow(false);
        pop.set_autohide(true);
        let boxv = gtk4::Box::new(Orientation::Vertical, 0);
        boxv.add_css_class("sysmenu31");

        let mk_item = |text: &str| -> gtk4::Button {
            let b = gtk4::Button::with_label(text);
            b.add_css_class("sysmenuitem31");
            // the whole point of v0.4.4: clickable but NEVER focusable —
            // the Tab chain and Orca's focus tracker must not see it.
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

        // ---- actions (shared by clicks and letter keys) ----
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

        // ---- letter shortcuts (Win 3.1 system menu mnemonics) ----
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
        // Window-Eyes menu mode: when the menu opens, SAY it (once) and
        // tell the user the letters — no focusable widgets needed.
        crate::a11y::announce(
            "System menu: Restore R, Minimize N, Maximize X, Close C. Press the letter or Escape.",
        );
    }
}

/// Depth-first search for the first focusable descendant widget.
fn first_focusable(w: &impl IsA<Widget>) -> Option<gtk4::Widget> {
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
pub fn message(parent: Option<&impl IsA<gtk4::Window>>, title: &str, text: &str) {
    crate::audio::play(crate::audio::DING);
    let dlg = gtk4::MessageDialog::new(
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
