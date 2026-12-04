//! Keyboard settings applet for the Open31 Control Panel.
//!
//! Combines the Windows 3.1 "Keyboard" Control Panel applet (typematic
//! repeat / delay — see `re_out/USER.exports.txt`: `SystemParametersInfo`
//! with `SPI_SETKEYBOARDDELAY` / `SPI_SETKEYBOARDSPEED`) with a Linux
//! **layout switcher** (setxkbmap/XKB) since Open31 ships a multi-layout
//! environment.
//!
//! **All XKB layouts** are enumerated at runtime by shelling out to
//! `localectl list-x11-keymap-layouts` (systemd) or by parsing
//! `/usr/share/X11/xkb/rules/base.lst` as a fallback. This way every
//! language the user's XKB database knows about is selectable, not just
//! the small fixed list we shipped in 0.1.
//!
//! Two or more layouts can be marked active (cycled by Win+Space); the
//! cycle is owned by `crate::kbdlayout`. The status label here mirrors
//! the layout currently published there, so the user gets a coherent UI.

use gtk4::prelude::*;
use gtk4::*;
use gtk4::glib;
use std::process::Command;
use std::rc::Rc;

/// Enumerate every XKB layout known to the system. Returns (id, pretty)
/// pairs sorted alphabetically by id.
pub fn all_xkb_layouts() -> Vec<(String, String)> {
    // 1) Prefer systemd's `localectl list-x11-keymap-layouts` (one id/line,
    //    plus a human description).
    if let Ok(o) = Command::new("localectl")
        .arg("list-x11-keymap-layouts")
        .output()
    {
        if o.status.success() {
            let s = String::from_utf8_lossy(&o.stdout);
            let mut v: Vec<(String, String)> = s
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| {
                    let id = l.split_whitespace().next().unwrap_or("").to_string();
                    let pretty = id.clone();
                    (id, pretty)
                })
                .filter(|(id, _)| !id.is_empty())
                .collect();
            v.sort();
            v.dedup();
            if !v.is_empty() {
                return v;
            }
        }
    }
    // 2) Fallback: parse /usr/share/X11/xkb/rules/base.lst — section
    //    `! layout` gives "id  description".
    if let Ok(s) = std::fs::read_to_string("/usr/share/X11/xkb/rules/base.lst") {
        let mut in_layout = false;
        let mut v: Vec<(String, String)> = vec![];
        for line in s.lines() {
            let t = line.trim();
            if t.starts_with('!') {
                in_layout = t == "! layout";
                continue;
            }
            if in_layout {
                let mut it = t.split_whitespace();
                if let Some(id) = it.next() {
                    let desc = it.collect::<Vec<_>>().join(" ");
                    v.push((id.to_string(), if desc.is_empty() { id.to_string() } else { desc }));
                }
            }
        }
        v.sort();
        v.dedup();
        if !v.is_empty() {
            return v;
        }
    }
    // 3) Final fallback: a sane built-in baseline so the panel always has
    //    something usable.
    vec![
        ("us".into(), "English (US)".into()),
        ("ir".into(), "Persian".into()),
        ("de".into(), "German".into()),
        ("fr".into(), "French".into()),
        ("es".into(), "Spanish".into()),
        ("ru".into(), "Russian".into()),
        ("tr".into(), "Turkish".into()),
        ("ara".into(), "Arabic".into()),
        ("jp".into(), "Japanese".into()),
        ("cn".into(), "Chinese".into()),
        ("kr".into(), "Korean".into()),
        ("it".into(), "Italian".into()),
        ("pt".into(), "Portuguese".into()),
        ("br".into(), "Brazilian ABNT2".into()),
        ("se".into(), "Swedish".into()),
        ("ch".into(), "Swiss German".into()),
        ("ua".into(), "Ukrainian".into()),
        ("cz".into(), "Czech".into()),
        ("pl".into(), "Polish".into()),
        ("hu".into(), "Hungarian".into()),
        ("gr".into(), "Greek".into()),
        ("he".into(), "Hebrew".into()),
        ("in".into(), "Hindi".into()),
        ("th".into(), "Thai".into()),
        ("vn".into(), "Vietnamese".into()),
    ]
}

pub fn open(fixed: &gtk4::Fixed, title: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, "control", fixed, 180, 130);
    win.resize(420, 360);

    let outer = gtk4::Box::new(Orientation::Vertical, 8);
    outer.add_css_class("panel31");
    outer.set_margin_start(8);
    outer.set_margin_end(8);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);

    let g1 = Label::new(Some("Layout Selection (XKB — all languages)"));
    g1.add_css_class("panelgroup31");
    g1.set_xalign(0.0);
    outer.append(&g1);

    let layouts = all_xkb_layouts();
    let configured = crate::kbdlayout::configured();
    let store = gtk4::ListStore::new(&[glib::Type::STRING, glib::Type::BOOL, glib::Type::STRING]);
    for (id, pretty) in &layouts {
        let active = configured.iter().any(|l| l == id);
        let it = store.append();
        store.set(&it, &[(0, &pretty), (1, &active), (2, &id)]);
    }

    let view = TreeView::with_model(&store);
    view.append_column(&col_toggle());
    view.append_column(&col_text("Layout", 0));
    view.append_column(&col_text("Code", 2));
    crate::a11y::set_label(&view, "All known XKB layouts; tick one or more to cycle with Win+Space");
    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&view));
    scroll.set_vexpand(true);
    outer.append(&scroll);

    let search = Entry::new();
    search.set_placeholder_text(Some("Filter layouts by name or code (e.g. persian, fa, de)…"));
    crate::a11y::set_label(&search, "Filter keyboard layouts by name or code");
    {
        let store_c = store.clone();
        let layouts_c = layouts.clone();
        search.connect_changed(move |e| {
            let q = e.text().to_lowercase();
            store_c.clear();
            for (id, pretty) in &layouts_c {
                if !q.is_empty()
                    && !pretty.to_lowercase().contains(&q)
                    && !id.to_lowercase().contains(&q)
                {
                    continue;
                }
                let active = store_c.iter_first().is_none(); // irrelevant here
                let _ = active;
                let it = store_c.append();
                let conf = crate::kbdlayout::configured();
                let on = conf.iter().any(|l| l == id);
                store_c.set(&it, &[(0, &pretty), (1, &on), (2, &id)]);
            }
        });
    }
    outer.append(&search);

    let g2 = Label::new(Some("Typematic Rate (repeat speed)"));
    g2.add_css_class("panelgroup31");
    g2.set_xalign(0.0);
    g2.set_margin_top(6);
    outer.append(&g2);

    let rate = Scale::builder()
        .orientation(Orientation::Horizontal)
        .adjustment(&gtk4::Adjustment::new(
            crate::settings::get().kb_rate as f64,
            0.0,
            50.0,
            1.0,
            5.0,
            0.0,
        ))
        .build();
    rate.set_draw_value(true);
    crate::a11y::set_label(&rate, "Keyboard repeat speed, characters per second");
    outer.append(&rate);

    let delay = Scale::builder()
        .orientation(Orientation::Horizontal)
        .adjustment(&gtk4::Adjustment::new(
            crate::settings::get().kb_delay as f64,
            100.0,
            1000.0,
            50.0,
            100.0,
            0.0,
        ))
        .build();
    delay.set_draw_value(true);
    crate::a11y::set_label(&delay, "Delay before key repeat, milliseconds");
    outer.append(&Label::new(Some("Delay before repeat (ms):")));
    outer.append(&delay);

    let apply = Button::with_label("Apply layouts");
    apply.add_css_class("btn31");
    outer.append(&apply);

    let status = Label::new(Some(""));
    status.add_css_class("panelnote31");
    status.set_xalign(0.0);
    outer.append(&status);

    win.set_content(&outer);

    let store_c = store.clone();
    let status_c = status.clone();
    apply.connect_clicked(move |_| {
        let mut picked: Vec<String> = vec![];
        // ListStore is a TreeModel; iter_n_children(None) gives total rows.
        use gtk4::prelude::TreeModelExt;
        let n = store_c.iter_n_children(None);
        for i in 0..n {
            if let Some(it) = store_c.iter_nth_child(None, i) {
                let active: bool = store_c.get_value(&it, 1).get().unwrap_or(false);
                let id: String = store_c.get_value(&it, 2).get().unwrap_or_default();
                if active {
                    picked.push(id);
                }
            }
        }
        if picked.is_empty() {
            crate::audio::play(crate::audio::DING);
            status_c.set_text("Select at least one layout.");
            return;
        }
        crate::kbdlayout::set_layouts(picked.clone());
        crate::settings::with_mut(|s| {
            s.layouts = picked.join(",");
        });
        status_c.set_text(&format!("Layouts set: {}", crate::kbdlayout::describe()));
        crate::a11y::announce(&format!("Keyboard layouts configured: {}", crate::kbdlayout::describe()));
    });

    {
        let rate_c = rate.clone();
        let delay_c = delay.clone();
        rate_c.connect_value_changed(move |s| {
            let v = s.value() as i32;
            crate::settings::with_mut(|st| st.kb_rate = v);
            crate::kbdlayout::apply_typematic(v, crate::settings::get().kb_delay);
        });
        delay_c.connect_value_changed(move |s| {
            let v = s.value() as i32;
            crate::settings::with_mut(|st| st.kb_delay = v);
            crate::kbdlayout::apply_typematic(crate::settings::get().kb_rate, v);
        });
    }

    win
}

fn col_toggle() -> TreeViewColumn {
    let cell = gtk4::CellRendererToggle::new();
    let col = TreeViewColumn::new();
    col.pack_start(&cell, true);
    col.add_attribute(&cell, "active", 1);
    col.set_title("On");
    col
}

fn col_text(title: &str, id: i32) -> TreeViewColumn {
    let cell = CellRendererText::new();
    let col = TreeViewColumn::new();
    col.set_title(title);
    col.pack_start(&cell, true);
    col.add_attribute(&cell, "text", id);
    col
}
