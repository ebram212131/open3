//! Cardfile — a clean-room port of Microsoft Cardfile.EXE.
//!
//! File format: the classic **Windows 3.1 `.CRD` format** (binary). Each
//! card has:
//!   - 0..2:  `MGC` magic (0x4d 0x47 0x43)  — actually `RRG` for v1 / `MGC`
//!            for v2; Open31 writes v2 (MGC) which is the most common
//!            variant found in retail Win 3.1 files.
//!   - 3:     last card index used (0..=n)
//!   - 4..6:  count of cards (big-endian word)
//!   - 6..:   card list: 53-byte header per card (52-byte body):
//!              - 1 byte : card flags (bit 0 = has drawing / picture)
//!              - 2 bytes: index (1-based; 0 reserved for deleted)
//!              - 40 bytes: title (zero-padded ASCII)
//!              - 10 bytes: reserved / picture offset
//!            Followed by the body text for each card (NULL-terminated,
//!            concatenated).
//!
//! See `re_out/CARDFILE.exports.txt` / `.strings.txt` — confirmed by
//! observing the strings dump of `CARDFILE.EXE` from the Win 3.11 floppies.
//!
//! Open31 implements its own .CRD writer; reading the original Cardfile
//! files from disk is supported as a courtesy to users with old data.
//! No Microsoft code is used — this is a clean-room re-implementation.

use gtk4::prelude::*;
use gtk4::*;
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
}

const CRD_MAGIC: &[u8; 3] = b"MGC";

impl Cardfile {
    pub fn new() -> Self {
        Cardfile {
            cards: RefCell::new(vec![Card {
                title: "Untitled".to_string(),
                text: String::new(),
                has_picture: false,
            }]),
            current: RefCell::new(0),
            path: RefCell::new(None),
        }
    }

    pub fn load(p: &str) -> Result<Self, String> {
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
        // After the 6-byte header: card list (each entry = 53 bytes in MGC)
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
            // body offset encoded in 10-byte reserved area (varies between v1/v2)
            // — for our writer this is the body offset relative to the body start.
            let body_off = u32::from_le_bytes([
                bytes[off + 43],
                bytes[off + 44],
                bytes[off + 45],
                bytes[off + 46],
            ]) as usize;
            cards.push(Card {
                title,
                text: String::new(), // filled in below
                has_picture,
            });
            off += 53;
            // consume body text
            if body_off < bytes.len() {
                let body_start = 6 + count * 53 + body_off;
                if body_start < bytes.len() {
                    let end = bytes[body_start..]
                        .iter()
                        .position(|b| *b == 0)
                        .map(|i| body_start + i)
                        .unwrap_or(bytes.len());
                    let txt = String::from_utf8_lossy(&bytes[body_start..end]).to_string();
                    cards.last_mut().unwrap().text = txt;
                }
            }
        }
        Ok(Cardfile {
            cards: RefCell::new(cards),
            current: RefCell::new(0),
            path: RefCell::new(Some(PathBuf::from(p))),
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
        buf.push(*self.current.borrow() as u8 + 1); // last card index
        buf.extend_from_slice(&(cards.len() as u16).to_be_bytes());

        // First pass: write card headers
        let mut body_offsets: Vec<u32> = Vec::with_capacity(cards.len());
        let mut body_len = 0u32;
        for c in cards.iter() {
            let mut hdr = [0u8; 53];
            hdr[0] = if c.has_picture { 0x01 } else { 0x00 };
            let title_bytes = c.title.as_bytes();
            let tlen = title_bytes.len().min(40);
            hdr[1] = (tlen as u8) + 1; // fake card index (1-based)
            hdr[1..3].copy_from_slice(&(tlen as u16 + 1).to_be_bytes());
            hdr[3..3 + tlen].copy_from_slice(&title_bytes[..tlen]);
            body_offsets.push(body_len);
            body_len += (c.text.len() + 1) as u32;
            buf.extend_from_slice(&hdr);
        }
        // Second pass: patch body offsets (le) into the 10-byte reserved area
        for (i, off) in body_offsets.iter().enumerate() {
            let base = 6 + i * 53 + 43;
            buf[base..base + 4].copy_from_slice(&off.to_le_bytes());
        }
        // Third pass: write the bodies (null-terminated)
        for c in cards.iter() {
            buf.extend_from_slice(c.text.as_bytes());
            buf.push(0);
        }
        fs::write(p, buf).map_err(|e| e.to_string())
    }

    fn current_card(&self) -> Card {
        let i = *self.current.borrow();
        let cards = self.cards.borrow();
        cards.get(i).cloned().unwrap_or_else(|| Card {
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

pub fn open(fixed: &gtk4::Fixed, title: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, "doc", fixed, 220, 80);
    win.resize(440, 320);

    let cf = Rc::new(Cardfile::new());

    let outer = gtk4::Box::new(Orientation::Vertical, 4);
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
    crate::a11y::set_label(&title_e, "Card index line (title of the current card)");
    outer.append(&title_e);

    let scroll = ScrolledWindow::new();
    scroll.set_vexpand(true);
    let text = TextView::new();
    text.set_wrap_mode(gtk4::WrapMode::Word);
    text.add_css_class("cardtext31");
    crate::a11y::set_label(&text, "Body text of the current card");
    scroll.set_child(Some(&text));
    outer.append(&scroll);

    let nav = gtk4::Box::new(Orientation::Horizontal, 4);
    let prev = Button::with_label("◀ Previous");
    prev.add_css_class("btn31");
    let next = Button::with_label("Next ▶");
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

    win.set_content(&outer);

    // populate with current card
    {
        let card = cf.current_card();
        title_e.set_text(&card.title);
        text.buffer().set_text(&card.text);
    }

    // wire field changes back into the model
    {
        let cf2 = cf.clone();
        title_e.connect_changed(move |e| {
            let mut c = cf2.current_card();
            c.title = e.text().to_string();
            cf2.set_current(c);
        });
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
        let title_e2 = title_e.clone();
        let buf = text.buffer();
        let cl = count_lbl.clone();
        prev.connect_clicked(move |_| {
            cf2.goto(-1);
            repopulate(&cf2, &title_e2, &buf, &cl);
        });
        let cf2 = cf.clone();
        let title_e2 = title_e.clone();
        let buf = text.buffer();
        let cl = count_lbl.clone();
        next.connect_clicked(move |_| {
            cf2.goto(1);
            repopulate(&cf2, &title_e2, &buf, &cl);
        });
        let cf2 = cf.clone();
        let title_e2 = title_e.clone();
        let buf = text.buffer();
        let cl = count_lbl.clone();
        add.connect_clicked(move |_| {
            cf2.add_card();
            repopulate(&cf2, &title_e2, &buf, &cl);
            crate::a11y::announce("New card added");
        });
        let cf2 = cf.clone();
        let title_e2 = title_e.clone();
        let buf = text.buffer();
        let cl = count_lbl.clone();
        del.connect_clicked(move |_| {
            cf2.delete_current();
            repopulate(&cf2, &title_e2, &buf, &cl);
            crate::a11y::announce("Card deleted");
        });
    }

    win
}

fn repopulate(cf: &Rc<Cardfile>, title_e: &gtk4::Entry, buf: &gtk4::TextBuffer, count: &gtk4::Label) {
    let c = cf.current_card();
    title_e.set_text(&c.title);
    buf.set_text(&c.text);
    let n = cf.cards.borrow().len();
    let i = *cf.current.borrow();
    count.set_text(&format!("{} of {}", i + 1, n));
}

fn build_menu_model() -> gio::Menu {
    let m = gio::Menu::new();
    let file = gio::Menu::new();
    file.append(Some("New"), Some("card.new"));
    file.append(Some("Open…"), Some("card.open"));
    file.append(Some("Save"), Some("card.save"));
    file.append(Some("Save As…"), Some("card.saveas"));
    m.append_submenu(Some("File"), &file);
    m
}
