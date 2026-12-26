//! Cardfile — a clean-room port of the Windows 3.1 Cardfile, its own
//! binary.
//!
//! File format: the classic Windows 3.1 `.CRD` format (binary):
//!   - 0..2:   magic "MGC" (v2; "RRG" for v1)
//!   - 3:      last card index used
//!   - 4..6:   card count (big-endian for v2)
//!   - 6..:    card list — 53-byte header per card
//!               +0 : flags (bit 0 = has picture)
//!               +1..+3: index (BE u16)
//!               +3..+43: title (40 bytes, zero-padded)
//!               +43..+47: body offset (LE u32)
//!             followed by the concatenated NULL-terminated bodies.
//!
//! Clean-room re-implementation — no Microsoft code.

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::AppWindow;
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Card {
    pub title: String,
    pub text: String,
    pub has_picture: bool,
}

pub struct Cardfile {
    cards: RefCell<Vec<Card>>,
    current: RefCell<usize>,
    path: RefCell<Option<PathBuf>>,
    win: ApplicationWindow,
}

const CRD_MAGIC: &[u8; 3] = b"MGC";

impl Cardfile {
    pub fn new(win: ApplicationWindow) -> Self {
        Cardfile {
            cards: RefCell::new(vec![Card {
                title: "Untitled".to_string(),
                text: String::new(),
                has_picture: false,
            }]),
            current: RefCell::new(0),
            path: RefCell::new(None),
            win,
        }
    }

    pub fn load(p: &str, win: ApplicationWindow) -> Result<Self, String> {
        let bytes = fs::read(p).map_err(|e| e.to_string())?;
        if bytes.len() < 6 {
            return Err("file too short for a .CRD header".into());
        }
        if &bytes[0..3] != CRD_MAGIC && &bytes[0..3] != b"RRG" {
            return Err(format!(
                "not a Cardfile .CRD (magic={:02x?})",
                &bytes[0..3]
            ));
        }
        let is_v2 = &bytes[0..3] == CRD_MAGIC;
        let count = if is_v2 {
            u16::from_be_bytes([bytes[4], bytes[5]]) as usize
        } else {
            u16::from_le_bytes([bytes[4], bytes[5]]) as usize
        };
        let mut cards = Vec::with_capacity(count);
        let mut off = 6;
        for _ in 0..count {
            if off + 53 > bytes.len() {
                break;
            }
            let flags = bytes[off];
            let has_picture = (flags & 0x01) != 0;
            let title_end = off + 3 + 40;
            let title = String::from_utf8_lossy(
                &bytes[off + 3..title_end]
                    .iter()
                    .take_while(|b| **b != 0)
                    .copied()
                    .collect::<Vec<_>>(),
            )
            .to_string();
            let body_off = u32::from_le_bytes([
                bytes[off + 43],
                bytes[off + 44],
                bytes[off + 45],
                bytes[off + 46],
            ]) as usize;
            let mut card = Card {
                title,
                text: String::new(),
                has_picture,
            };
            off += 53;
            if body_off < bytes.len() {
                let body_start = 6 + count * 53 + body_off;
                if body_start < bytes.len() {
                    let end = bytes[body_start..]
                        .iter()
                        .position(|b| *b == 0)
                        .map(|i| body_start + i)
                        .unwrap_or(bytes.len());
                    card.text = String::from_utf8_lossy(&bytes[body_start..end]).to_string();
                }
            }
            cards.push(card);
        }
        Ok(Cardfile {
            cards: RefCell::new(cards),
            current: RefCell::new(0),
            path: RefCell::new(Some(PathBuf::from(p))),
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
        let cards = self.cards.borrow();
        let mut buf: Vec<u8> = Vec::new();
        buf.extend_from_slice(CRD_MAGIC);
        buf.push(*self.current.borrow() as u8 + 1);
        buf.extend_from_slice(&(cards.len() as u16).to_be_bytes());

        let mut body_offsets: Vec<u32> = Vec::with_capacity(cards.len());
        let mut body_len = 0u32;
        for c in cards.iter() {
            let mut hdr = [0u8; 53];
            hdr[0] = if c.has_picture { 0x01 } else { 0x00 };
            let title_bytes = c.title.as_bytes();
            let tlen = title_bytes.len().min(40);
            hdr[1..3].copy_from_slice(&(tlen as u16 + 1).to_be_bytes());
            hdr[3..3 + tlen].copy_from_slice(&title_bytes[..tlen]);
            body_offsets.push(body_len);
            body_len += (c.text.len() + 1) as u32;
            buf.extend_from_slice(&hdr);
        }
        for (i, off) in body_offsets.iter().enumerate() {
            let base = 6 + i * 53 + 43;
            buf[base..base + 4].copy_from_slice(&off.to_le_bytes());
        }
        for c in cards.iter() {
            buf.extend_from_slice(c.text.as_bytes());
            buf.push(0);
        }
        fs::write(p, buf).map_err(|e| e.to_string())
    }

    fn current_card(&self) -> Card {
        let i = *self.current.borrow();
        let cards = self.cards.borrow();
        cards.get(i).cloned().unwrap_or(Card {
            title: "Untitled".into(),
            text: String::new(),
            has_picture: false,
        })
    }

    fn set_current(&self, card: Card) {
        let i = *self.current.borrow();
        let mut cards = self.cards.borrow_mut();
        if i < cards.len() {
            cards[i] = card;
        }
    }

    fn add_card(&self) {
        let mut cards = self.cards.borrow_mut();
        cards.push(Card {
            title: "Untitled".into(),
            text: String::new(),
            has_picture: false,
        });
        *self.current.borrow_mut() = cards.len() - 1;
    }

    fn delete_current(&self) {
        let i = *self.current.borrow();
        let mut cards = self.cards.borrow_mut();
        if cards.len() > 1 {
            cards.remove(i);
            if *self.current.borrow() >= cards.len() {
                *self.current.borrow_mut() = cards.len() - 1;
            }
        }
    }

    fn goto(&self, delta: i32) {
        let n = self.cards.borrow().len();
        if n == 0 {
            return;
        }
        let mut i = *self.current.borrow() as i32 + delta;
        if i < 0 {
            i = n as i32 - 1;
        } else if i >= n as i32 {
            i = 0;
        }
        *self.current.borrow_mut() = i as usize;
    }
}

#[derive(Clone)]
struct Ui {
    title_e: Entry,
    buf: TextBuffer,
    count: Label,
}

fn main() {
    let app = Application::builder()
        .application_id("org.open31.Cardfile")
        .build();
    app.connect_startup(|_| {
        open31_common::load_css();
        open31_common::apply_scheme_at_startup();
    });
    app.connect_activate(|app| {
        let aw = AppWindow::new(app, "Cardfile - [Untitled]", 460, 340);
        let cf = Rc::new(Cardfile::new(aw.window.clone()));

        let outer = Box::new(Orientation::Vertical, 4);
        outer.add_css_class("panel31");
        outer.set_margin_start(4);
        outer.set_margin_end(4);
        outer.set_margin_top(4);
        outer.set_margin_bottom(4);

        // menu
        let mb = PopoverMenuBar::from_model(Some(&build_menu_model()));
        mb.set_hexpand(true);
        outer.append(&mb);

        let title_e = Entry::new();
        title_e.add_css_class("cardtitle31");
        outer.append(&title_e);

        let scroll = ScrolledWindow::new();
        scroll.set_vexpand(true);
        let text = TextView::new();
        text.set_wrap_mode(gtk4::WrapMode::Word);
        text.add_css_class("cardtext31");
        scroll.set_child(Some(&text));
        outer.append(&scroll);

        let nav = Box::new(Orientation::Horizontal, 4);
        let prev = Button::with_label("Previous");
        prev.add_css_class("btn31");
        let next = Button::with_label("Next");
        next.add_css_class("btn31");
        let add = Button::with_label("Add");
        add.add_css_class("btn31");
        let del = Button::with_label("Delete");
        del.add_css_class("btn31");
        let count_lbl = Label::new(Some("1 of 1"));
        nav.append(&prev);
        nav.append(&next);
        nav.append(&add);
        nav.append(&del);
        nav.append(&count_lbl);
        outer.append(&nav);

        aw.content.append(&outer);

        // populate with current card
        {
            let card = cf.current_card();
            title_e.set_text(&card.title);
            text.buffer().set_text(&card.text);
        }

        let ui = Ui {
            title_e: title_e.clone(),
            buf: text.buffer(),
            count: count_lbl.clone(),
        };

        // ---- actions ----
        let group = gio::SimpleActionGroup::new();
        {
            let cf2 = cf.clone();
            let ui = ui_clone(&ui);
            let a = gio::SimpleAction::new("new", None);
            a.connect_activate(glib::clone!(#[weak] cf2, move |_, _| {
                let fresh = Cardfile::new(cf2.win.clone());
                *cf2.cards.borrow_mut() = fresh.cards.borrow().clone();
                *cf2.current.borrow_mut() = 0;
                *cf2.path.borrow_mut() = None;
                repopulate(&cf2, &ui);
                cf2.win.set_title(Some("Cardfile - [Untitled]"));
            }));
            group.add_action(&a);
        }
        {
            let cf2 = cf.clone();
            let ui = ui_clone(&ui);
            let a = gio::SimpleAction::new("open", None);
            a.connect_activate(glib::clone!(#[weak] cf2, move |_, _| {
                let chooser = FileChooserNative::builder()
                    .title("Open")
                    .action(FileChooserAction::Open)
                    .transient_for(&cf2.win)
                    .build();
                chooser.connect_response(glib::clone!(#[weak] cf2, #[strong] ui, move |c, r| {
                    if r == ResponseType::Accept {
                        if let Some(p) = c.file().and_then(|f| f.path()) {
                            match Cardfile::load(&p.to_string_lossy(), cf2.win.clone()) {
                                Ok(loaded) => {
                                    *cf2.cards.borrow_mut() = loaded.cards.borrow().clone();
                                    *cf2.current.borrow_mut() = 0;
                                    *cf2.path.borrow_mut() = Some(p.clone());
                                    let name = p
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    cf2.win.set_title(Some(&format!("Cardfile - [{name}]")));
                                    repopulate(&cf2, &ui);
                                }
                                Err(e) => open31_common::chrome::message(
                                    Some(&cf2.win),
                                    "Cardfile",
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
            let cf2 = cf.clone();
            let a = gio::SimpleAction::new("save", None);
            a.connect_activate(glib::clone!(#[weak] cf2, move |_, _| {
                match cf2.save() {
                    Ok(_) => open31_common::announce("File saved"),
                    Err(e) => open31_common::chrome::message(Some(&cf2.win), "Cardfile", &e),
                }
            }));
            group.add_action(&a);
        }
        {
            let cf2 = cf.clone();
            let a = gio::SimpleAction::new("saveas", None);
            a.connect_activate(glib::clone!(#[weak] cf2, move |_, _| {
                let chooser = FileChooserNative::builder()
                    .title("Save As")
                    .action(FileChooserAction::Save)
                    .transient_for(&cf2.win)
                    .build();
                chooser.connect_response(glib::clone!(#[weak] cf2, move |c, r| {
                    if r == ResponseType::Accept {
                        if let Some(p) = c.file().and_then(|f| f.path()) {
                            match cf2.save_to(&p.to_string_lossy()) {
                                Ok(_) => {
                                    *cf2.path.borrow_mut() = Some(p.clone());
                                    let name = p
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    cf2.win.set_title(Some(&format!("Cardfile - [{name}]")));
                                    open31_common::announce("File saved");
                                }
                                Err(e) => open31_common::chrome::message(
                                    Some(&cf2.win),
                                    "Cardfile",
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
            let cf2 = cf.clone();
            let a = gio::SimpleAction::new("exit", None);
            a.connect_activate(move |_, _| cf2.win.close());
            group.add_action(&a);
        }
        aw.content.insert_action_group("card", Some(&group));

        // wire field changes back into the model
        {
            let cf2 = cf.clone();
            title_e.connect_changed(glib::clone!(#[weak] title_e, move |_| {
                let mut c = cf2.current_card();
                c.title = title_e.text().to_string();
                cf2.set_current(c);
            }));
        }
        {
            let cf2 = cf.clone();
            let buf = text.buffer();
            buf.connect_changed(move |b| {
                let (start, end) = b.bounds();
                let s = start.text(&end).to_string();
                let mut c = cf2.current_card();
                c.text = s;
                cf2.set_current(c);
            });
        }

        // navigation
        {
            let cf2 = cf.clone();
            let ui = ui_clone(&ui);
            prev.connect_clicked(move |_| {
                cf2.goto(-1);
                repopulate(&cf2, &ui);
            });
        }
        {
            let cf2 = cf.clone();
            let ui = ui_clone(&ui);
            next.connect_clicked(move |_| {
                cf2.goto(1);
                repopulate(&cf2, &ui);
            });
        }
        {
            let cf2 = cf.clone();
            let ui = ui_clone(&ui);
            add.connect_clicked(move |_| {
                cf2.add_card();
                repopulate(&cf2, &ui);
                open31_common::announce("New card added");
            });
        }
        {
            let cf2 = cf.clone();
            let ui = ui_clone(&ui);
            del.connect_clicked(move |_| {
                cf2.delete_current();
                repopulate(&cf2, &ui);
                open31_common::announce("Card deleted");
            });
        }

        aw.show();
    });
    app.run();
}

fn ui_clone(u: &Ui) -> Ui {
    Ui {
        title_e: u.title_e.clone(),
        buf: u.buf.clone(),
        count: u.count.clone(),
    }
}

fn repopulate(cf: &Rc<Cardfile>, ui: &Ui) {
    let c = cf.current_card();
    ui.title_e.set_text(&c.title);
    ui.buf.set_text(&c.text);
    let n = cf.cards.borrow().len();
    let i = *cf.current.borrow();
    ui.count.set_text(&format!("{} of {}", i + 1, n));
}

fn build_menu_model() -> gio::Menu {
    let m = gio::Menu::new();
    let file = gio::Menu::new();
    file.append(Some("New"), Some("card.new"));
    file.append(Some("Open…"), Some("card.open"));
    file.append(Some("Save"), Some("card.save"));
    file.append(Some("Save As…"), Some("card.saveas"));
    file.append(Some("Exit"), Some("card.exit"));
    m.append_submenu(Some("File"), &file);
    m
}
