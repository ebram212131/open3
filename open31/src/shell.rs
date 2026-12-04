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

pub fn icon_path(name: &str) -> String {
    if let Ok(dir) = std::env::var("OPEN31_ASSETS") {
        return format!("{}/icons/{}.png", dir, name);
    }
    format!("{}/assets/icons/{}.png", env!("CARGO_MANIFEST_DIR"), name)
}

pub struct Win31Window {
    pub root: gtk4::Box,
    pub titlebar: gtk4::Box,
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
        root.set_accessible_role(AccessibleRole::Group);

        let titlebar = gtk4::Box::new(Orientation::Horizontal, 2);
        titlebar.add_css_class("titlebar31");

        let sysmenu = gtk4::Button::new();
        sysmenu.add_css_class("titlebtn");
        sysmenu.set_label("≡");
        crate::a11y::set_label(&sysmenu, &format!("System menu of {}", title));

        let title_label = gtk4::Label::new(Some(title));
        title_label.add_css_class("title31");
        title_label.set_hexpand(true);
        title_label.set_xalign(0.0);
        title_label.set_halign(Align::Start);
        title_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        crate::a11y::set_label(&title_label, &format!("Window title: {}", title));

        let minbtn = gtk4::Button::new();
        minbtn.add_css_class("titlebtn");
        minbtn.set_label("▼");
        crate::a11y::set_label(&minbtn, &format!("Minimize {}", title));

        let maxbtn = gtk4::Button::new();
        maxbtn.add_css_class("titlebtn");
        maxbtn.set_label("▲");
        crate::a11y::set_label(&maxbtn, &format!("Maximize {}", title));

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
            root,
            titlebar,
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
        w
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
        if let Some(f) = self.on_close.borrow().as_ref() {
            f();
        }
        self.fixed.remove(&self.root);
        if let Some(iconw) = self.icon_widget.borrow_mut().take() {
            self.fixed.remove(&iconw);
        }
        unregister(self);
    }

    pub fn minimize(self: &Rc<Self>) {
        if self.minimized.get() {
            return;
        }
        self.minimized.set(true);
        self.root.set_visible(false);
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

    fn open_sysmenu(self: &Rc<Self>, rel: &gtk4::Button) {
        let menu = gio::Menu::new();
        menu.append(Some("Restore"), Some("win31.restore"));
        menu.append(Some("Minimize"), Some("win31.minimize"));
        menu.append(Some("Maximize"), Some("win31.maximize"));
        menu.append(Some("Close"), Some("win31.close"));
        let pop = PopoverMenu::from_model(Some(&menu));
        pop.set_has_arrow(false);
        let rect = gtk4::gdk::Rectangle::new(0, 0, 1, 1);
        pop.set_pointing_to(Some(&rect));
        pop.set_parent(rel);
        pop.popup();

        let group = gio::SimpleActionGroup::new();

        {
            let w = self.clone();
            let pop2 = pop.clone();
            let act = gio::SimpleAction::new("restore", None);
            act.connect_activate(move |_, _| {
                w.restore();
                pop2.popdown();
            });
            group.add_action(&act);
        }
        {
            let w = self.clone();
            let pop2 = pop.clone();
            let act = gio::SimpleAction::new("minimize", None);
            act.connect_activate(move |_, _| {
                w.minimize();
                pop2.popdown();
            });
            group.add_action(&act);
        }
        {
            let w = self.clone();
            let pop2 = pop.clone();
            let act = gio::SimpleAction::new("maximize", None);
            act.connect_activate(move |_, _| {
                w.toggle_maximize();
                pop2.popdown();
            });
            group.add_action(&act);
        }
        {
            let w = self.clone();
            let pop2 = pop.clone();
            let act = gio::SimpleAction::new("close", None);
            act.connect_activate(move |_, _| {
                pop2.popdown();
                w.close();
            });
            group.add_action(&act);
        }

        pop.insert_action_group("win31", Some(&group));
        pop.connect_closed(move |p| p.unparent());
    }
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
