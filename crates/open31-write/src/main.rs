//! Write — a clean-room port of the Windows 3.1 Write, its own binary.
//!
//! File format: the Open31 documented `.WRI` variant:
//!   offset 0 : "WRITE" magic (5 bytes)
//!   offset 5 : version byte (0x02)
//!   offset 6 : flags word (LE)
//!   offset 8 : body length (LE u32)
//!   offset 12: body text (CRLF line endings — the Write convention)
//!
//! Clean-room re-implementation — no Microsoft code.

use gtk4::glib;
use gtk4::glib::translate::IntoGlib;
use gtk4::pango;
use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::AppWindow;
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

const WRI_MAGIC: &[u8; 5] = b"WRITE";
const WRI_VERSION: u8 = 0x02;

pub struct WriteDoc {
    text: RefCell<String>,
    path: RefCell<Option<PathBuf>>,
    dirty: RefCell<bool>,
    win: ApplicationWindow,
}

impl WriteDoc {
    pub fn new(win: ApplicationWindow) -> Self {
        WriteDoc {
            text: RefCell::new(String::new()),
            path: RefCell::new(None),
            dirty: RefCell::new(false),
            win,
        }
    }

    pub fn load(p: &str, win: ApplicationWindow) -> Result<Self, String> {
        let bytes = fs::read(p).map_err(|e| e.to_string())?;
        if bytes.len() < 12 {
            return Err("file too short for a .WRI header".into());
        }
        if &bytes[0..5] != WRI_MAGIC {
            return Err(format!("not a Write .WRI (magic={:02?})", &bytes[0..5]));
        }
        let body_len =
            u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let body_end = (12 + body_len).min(bytes.len());
        let txt = String::from_utf8_lossy(&bytes[12..body_end]).to_string();
        Ok(WriteDoc {
            text: RefCell::new(txt),
            path: RefCell::new(Some(PathBuf::from(p))),
            dirty: RefCell::new(false),
            win,
        })
    }

    pub fn save(&self) -> Result<(), String> {
        let path = self
            .path
            .borrow()
            .clone()
            .ok_or_else(|| "no file path set; use Save As".to_string())?;
        self.save_to(&path.to_string_lossy())
    }

    pub fn save_to(&self, p: &str) -> Result<(), String> {
        let text = self.text.borrow();
        let body: Vec<u8> = text.replace('\n', "\r\n").into_bytes();
        let mut buf: Vec<u8> = Vec::with_capacity(12 + body.len());
        buf.extend_from_slice(WRI_MAGIC);
        buf.push(WRI_VERSION);
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
        buf.extend_from_slice(&body);
        fs::write(p, buf).map_err(|e| e.to_string())?;
        *self.path.borrow_mut() = Some(PathBuf::from(p));
        *self.dirty.borrow_mut() = false;
        Ok(())
    }

    fn set_text(&self, t: String) {
        *self.text.borrow_mut() = t;
        *self.dirty.borrow_mut() = true;
    }
}

fn main() {
    let app = Application::builder()
        .application_id("org.open31.Write")
        .build();
    app.connect_startup(|_| {
        open31_common::load_css();
        open31_common::apply_scheme_at_startup();
    });
    app.connect_activate(|app| {
        let aw = AppWindow::new(app, "Untitled - Write", 540, 380);
        let doc = Rc::new(WriteDoc::new(aw.window.clone()));

        let outer = Box::new(Orientation::Vertical, 4);
        outer.add_css_class("panel31");
        outer.set_margin_start(2);
        outer.set_margin_end(2);
        outer.set_margin_top(2);
        outer.set_margin_bottom(2);

        // menu bar
        let mb = PopoverMenuBar::from_model(Some(&build_menu_model()));
        mb.set_hexpand(true);
        outer.append(&mb);

        // toolbar
        let tb = Box::new(Orientation::Horizontal, 4);
        let bold = ToggleButton::with_label("Bold");
        let ital = ToggleButton::with_label("Italic");
        let under = ToggleButton::with_label("Underline");
        let left = ToggleButton::with_label("Left");
        left.set_active(true);
        let ctr = ToggleButton::with_label("Center");
        ctr.set_group(Some(&left));
        let right = ToggleButton::with_label("Right");
        right.set_group(Some(&left));
        let just = ToggleButton::with_label("Justify");
        just.set_group(Some(&left));
        for b in [&bold, &ital, &under, &left, &ctr, &right, &just] {
            tb.append(b);
        }
        let size_lbl = Label::new(Some("Font:"));
        let size = SpinButton::with_range(8.0, 36.0, 1.0);
        size.set_value(11.0);
        tb.append(&size_lbl);
        tb.append(&size);
        outer.append(&tb);

        let scroll = ScrolledWindow::new();
        scroll.set_vexpand(true);
        let view = TextView::new();
        view.set_wrap_mode(gtk4::WrapMode::Word);
        view.add_css_class("writetext31");
        scroll.set_child(Some(&view));
        outer.append(&scroll);

        let status = Label::new(Some("Ready"));
        status.add_css_class("panelnote31");
        status.set_xalign(0.0);
        outer.append(&status);

        aw.content.append(&outer);

        // wire text changes
        {
            let doc2 = doc.clone();
            let status2 = status.clone();
            let buf = view.buffer();
            buf.connect_changed(move |b| {
                let (start, end) = b.bounds();
                let s: String = start.text(&end).to_string();
                doc2.set_text(s);
                status2.set_text("Modified");
            });
        }

        // styling buttons (whole-document tags, like "select all then bold")
        {
            let buf = view.buffer();
            let b2 = buf.clone();
            bold.connect_toggled(glib::clone!(#[weak] b2, move |t| {
                apply_tag(&b2, "bold", t.is_active());
            }));
            let b2 = buf.clone();
            ital.connect_toggled(glib::clone!(#[weak] b2, move |t| {
                apply_tag(&b2, "italic", t.is_active());
            }));
            let b2 = buf.clone();
            under.connect_toggled(glib::clone!(#[weak] b2, move |t| {
                apply_tag(&b2, "underline", t.is_active());
            }));
            // justification: reset the others, then set the pressed one
            let buf4 = buf.clone();
            left.connect_toggled(glib::clone!(#[weak] buf4, move |t| {
                if t.is_active() {
                    set_justify(&buf4, gtk4::Justification::Left);
                }
            }));
            let buf4 = buf.clone();
            ctr.connect_toggled(glib::clone!(#[weak] buf4, move |t| {
                if t.is_active() {
                    set_justify(&buf4, gtk4::Justification::Center);
                }
            }));
            let buf4 = buf.clone();
            right.connect_toggled(glib::clone!(#[weak] buf4, move |t| {
                if t.is_active() {
                    set_justify(&buf4, gtk4::Justification::Right);
                }
            }));
            let buf4 = buf.clone();
            just.connect_toggled(glib::clone!(#[weak] buf4, move |t| {
                if t.is_active() {
                    set_justify(&buf4, gtk4::Justification::Fill);
                }
            }));
            let buf4 = buf.clone();
            size.connect_value_changed(glib::clone!(#[weak] buf4, move |s| {
                set_font_size(&buf4, s.value() as f64);
            }));
        }

        // actions
        let group = gio::SimpleActionGroup::new();
        {
            let doc2 = doc.clone();
            let view2 = view.clone();
            let a = gio::SimpleAction::new("new", None);
            a.connect_activate(glib::clone!(#[weak] doc2, move |_, _| {
                view2.buffer().set_text("");
                *doc2.path.borrow_mut() = None;
                doc2.win.set_title(Some("Untitled - Write"));
            }));
            group.add_action(&a);
        }
        {
            let doc2 = doc.clone();
            let view2 = view.clone();
            let a = gio::SimpleAction::new("open", None);
            a.connect_activate(glib::clone!(#[weak] doc2, move |_, _| {
                let chooser = FileChooserNative::builder()
                    .title("Open")
                    .action(FileChooserAction::Open)
                    .transient_for(&doc2.win)
                    .build();
                chooser.connect_response(glib::clone!(#[weak] doc2, #[weak] view2, move |c, r| {
                    if r == ResponseType::Accept {
                        if let Some(p) = c.file().and_then(|f| f.path()) {
                            match WriteDoc::load(&p.to_string_lossy(), doc2.win.clone()) {
                                Ok(loaded) => {
                                    let txt = loaded.text.borrow().clone();
                                    view2.buffer().set_text(&txt);
                                    *doc2.path.borrow_mut() = Some(p.clone());
                                    let name = p
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    doc2.win.set_title(Some(&format!("{name} - Write")));
                                }
                                Err(e) => open31_common::chrome::message(
                                    Some(&doc2.win),
                                    "Write",
                                    &e,
                                ),
                            }
                        }
                    }
                    c.destroy();
                }));
                chooser.show();
            }));
            group.add_action(&a);
        }
        {
            let doc2 = doc.clone();
            let a = gio::SimpleAction::new("save", None);
            a.connect_activate(glib::clone!(#[weak] doc2, move |_, _| {
                match doc2.save() {
                    Ok(_) => open31_common::announce("File saved"),
                    Err(e) => open31_common::chrome::message(Some(&doc2.win), "Write", &e),
                }
            }));
            group.add_action(&a);
        }
        {
            let doc2 = doc.clone();
            let a = gio::SimpleAction::new("saveas", None);
            a.connect_activate(glib::clone!(#[weak] doc2, move |_, _| {
                let chooser = FileChooserNative::builder()
                    .title("Save As")
                    .action(FileChooserAction::Save)
                    .transient_for(&doc2.win)
                    .build();
                chooser.connect_response(glib::clone!(#[weak] doc2, move |c, r| {
                    if r == ResponseType::Accept {
                        if let Some(p) = c.file().and_then(|f| f.path()) {
                            match doc2.save_to(&p.to_string_lossy()) {
                                Ok(_) => {
                                    let name = p
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    doc2.win.set_title(Some(&format!("{name} - Write")));
                                    open31_common::announce("File saved");
                                }
                                Err(e) => open31_common::chrome::message(
                                    Some(&doc2.win),
                                    "Write",
                                    &e,
                                ),
                            }
                        }
                    }
                    c.destroy();
                }));
                chooser.show();
            }));
            group.add_action(&a);
        }
        {
            let doc2 = doc.clone();
            let a = gio::SimpleAction::new("exit", None);
            a.connect_activate(move |_, _| doc2.win.close());
            group.add_action(&a);
        }
        {
            let win2 = aw.window.clone();
            let a = gio::SimpleAction::new("about", None);
            a.connect_activate(move |_, _| {
                let dlg = MessageDialog::new(
                    Some(&win2),
                    DialogFlags::MODAL,
                    MessageType::Info,
                    ButtonsType::Ok,
                    "Open31 Write 1.0.0\n\nThe Windows 3.1 Write as its own\nLinux binary (Rust + GTK4), clean-room.",
                );
                dlg.set_title(Some("About Write"));
                dlg.connect_response(|d, _r| d.destroy());
                dlg.show();
            });
            group.add_action(&a);
        }
        aw.content.insert_action_group("wr", Some(&group));

        view.grab_focus();
        aw.show();
    });
    app.run();
}

fn apply_tag(buf: &TextBuffer, name: &str, on: bool) {
    let tag_table = buf.tag_table();
    if tag_table.lookup(name).is_none() {
        let tag = TextTag::new(Some(name));
        match name {
            "bold" => tag.set_weight(pango::Weight::Bold.into_glib()),
            "italic" => tag.set_style(pango::Style::Italic),
            "underline" => tag.set_underline(pango::Underline::Single),
            _ => {}
        }
        let _ = tag_table.add(&tag);
    }
    let (start, end) = buf.bounds();
    if let Some(tag) = tag_table.lookup(name) {
        if on {
            buf.apply_tag(&tag, &start, &end);
        } else {
            buf.remove_tag(&tag, &start, &end);
        }
    }
}

fn set_justify(buf: &TextBuffer, j: gtk4::Justification) {
    let tag_table = buf.tag_table();
    let name = "justify";
    if tag_table.lookup(name).is_none() {
        let tag = TextTag::new(Some(name));
        tag.set_justification(j);
        let _ = tag_table.add(&tag);
    }
    let (start, end) = buf.bounds();
    // remove any previous justify, then apply
    if let Some(tag) = tag_table.lookup(name) {
        buf.remove_tag(&tag, &start, &end);
        tag.set_justification(j);
        buf.apply_tag(&tag, &start, &end);
    }
}

fn set_font_size(buf: &TextBuffer, pts: f64) {
    let tag_table = buf.tag_table();
    let name = "size";
    if tag_table.lookup(name).is_none() {
        let tag = TextTag::new(Some(name));
        tag.set_size((pts * pango::SCALE as f64) as i32);
        let _ = tag_table.add(&tag);
    }
    let (start, end) = buf.bounds();
    if let Some(tag) = tag_table.lookup(name) {
        tag.set_size((pts * pango::SCALE as f64) as i32);
        buf.apply_tag(&tag, &start, &end);
    }
}

fn build_menu_model() -> gio::Menu {
    let m = gio::Menu::new();
    let file = gio::Menu::new();
    file.append(Some("New"), Some("wr.new"));
    file.append(Some("Open…"), Some("wr.open"));
    file.append(Some("Save"), Some("wr.save"));
    file.append(Some("Save As…"), Some("wr.saveas"));
    file.append(Some("Exit"), Some("wr.exit"));
    m.append_submenu(Some("File"), &file);
    let help = gio::Menu::new();
    help.append(Some("About Write"), Some("wr.about"));
    m.append_submenu(Some("Help"), &help);
    m
}
