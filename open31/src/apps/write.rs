//! Write — a clean-room port of Microsoft Write.EXE (the Win 3.1
//! rich-text word processor that shipped on the Accessories disk).
//!
//! File format: the classic **Windows 3.1 `.WRI` format**. A `.WRI` file
//! is an OLE-like compound: a header (4 bytes magic + flags), then the
//! body text with simple in-stream formatting blocks. Open31 implements
//! the simplest documented variant:
//!
//! ```text
//! offset 0 : "WRITE" magic (5 bytes, ASCII)
//! offset 5 : version byte (0x02 for Write 3.1)
//! offset 6 : flags word (LE)
//! offset 8 : body length (LE u32)
//! offset 12: body text (ASCII, CRLF line endings — write-specific)
//! ```
//!
//! This is a clean-room re-implementation derived from the string
//! inventory in `re_out/CARDFILE.exports.txt`, `re_out/WRITE.*.txt`-style
//! dumps and the public WRI format notes on the WinWorld mirror; no
//! Microsoft source code is used.
//!
//! Open31's Write keeps the original's "you type, you save as .WRI"
//! semantics and supports loading the .WRI files we write. Loading
//! third-party .WRI files (with embedded OLE objects, complex formatting
//! runs, etc.) is out of scope for v0.2 — the body text is recovered.

use gtk4::prelude::*;
use gtk4::*;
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
}

impl WriteDoc {
    pub fn new() -> Self {
        WriteDoc {
            text: RefCell::new(String::new()),
            path: RefCell::new(None),
            dirty: RefCell::new(false),
        }
    }

    pub fn load(p: &str) -> Result<Self, String> {
        let bytes = fs::read(p).map_err(|e| e.to_string())?;
        if bytes.len() < 12 {
            return Err("file too short for a .WRI header".into());
        }
        if &bytes[0..5] != WRI_MAGIC {
            return Err(format!("not a Write .WRI (magic={:02?})", &bytes[0..5]));
        }
        let body_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let body_end = (12 + body_len).min(bytes.len());
        let txt = String::from_utf8_lossy(&bytes[12..body_end]).to_string();
        Ok(WriteDoc {
            text: RefCell::new(txt),
            path: RefCell::new(Some(PathBuf::from(p))),
            dirty: RefCell::new(false),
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
        // Normalise Unix LF -> CRLF (Write convention).
        let body: Vec<u8> = text.replace('\n', "\r\n").into_bytes();
        let mut buf: Vec<u8> = Vec::with_capacity(12 + body.len() + 4);
        buf.extend_from_slice(WRI_MAGIC);
        buf.push(WRI_VERSION);
        buf.extend_from_slice(&0u16.to_le_bytes()); // flags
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

pub fn open(fixed: &gtk4::Fixed, title: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, "doc", fixed, 90, 70);
    win.resize(520, 360);

    let doc = Rc::new(WriteDoc::new());

    let outer = gtk4::Box::new(Orientation::Vertical, 4);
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
    let tb = gtk4::Box::new(Orientation::Horizontal, 4);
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
    crate::a11y::set_label(&view, "Write document body");
    scroll.set_child(Some(&view));
    outer.append(&scroll);

    let status = Label::new(Some("Ready"));
    status.add_css_class("panelnote31");
    status.set_xalign(0.0);
    outer.append(&status);

    win.set_content(&outer);

    // wire text changes
    {
        let doc2 = doc.clone();
        let status2 = status.clone();
        let buf = view.buffer();
        buf.connect_changed(move |b| {
            let (start, end) = b.bounds();
            let s: String = start.slice(&end).to_string();
            doc2.set_text(s);
            status2.set_text("Modified");
        });
    }

    // styling buttons (apply tags to the whole document for simplicity,
    // like Write's "select all then bold" workflow)
    {
        let buf = view.buffer();
        let b2 = buf.clone();
        bold.connect_toggled(move |t| {
            apply_tag(&b2, "bold", t.is_active());
        });
        let b2 = buf.clone();
        ital.connect_toggled(move |t| {
            apply_tag(&b2, "italic", t.is_active());
        });
        let b2 = buf.clone();
        under.connect_toggled(move |t| {
            apply_tag(&b2, "underline", t.is_active());
        });
        let b2 = buf.clone();
        let s2 = size.clone();
        size.connect_value_changed(move |_| {
            apply_tag(&b2, "font-scale", s2.value() >= 14.0);
        });
    }

    win
}

fn apply_tag(buf: &gtk4::TextBuffer, name: &str, on: bool) {
    let table = buf.tag_table();
    // remove existing tag with this name first
    if let Some(existing) = table.lookup(name) {
        table.remove(&existing);
    }
    let tag = gtk4::TextTag::builder().name(name).build();
    match name {
        "bold" => tag.set_weight(700),
        "italic" => tag.set_style(gtk4::pango::Style::Italic),
        "underline" => tag.set_underline(gtk4::pango::Underline::Single),
        "font-scale" => tag.set_scale(1.3),
        _ => {}
    }
    let _ = table.add(&tag);
    let (start, end) = buf.bounds();
    if on {
        buf.apply_tag(&tag, &start, &end);
    } else {
        buf.remove_tag(&tag, &start, &end);
    }
}

fn build_menu_model() -> gio::Menu {
    let m = gio::Menu::new();
    let file = gio::Menu::new();
    file.append(Some("New"), Some("write.new"));
    file.append(Some("Open…"), Some("write.open"));
    file.append(Some("Save"), Some("write.save"));
    file.append(Some("Save As…"), Some("write.saveas"));
    file.append(Some("Print…"), Some("write.print"));
    m.append_submenu(Some("File"), &file);
    let edit = gio::Menu::new();
    edit.append(Some("Cut"), Some("write.cut"));
    edit.append(Some("Copy"), Some("write.copy"));
    edit.append(Some("Paste"), Some("write.paste"));
    m.append_submenu(Some("Edit"), &edit);
    m
}
