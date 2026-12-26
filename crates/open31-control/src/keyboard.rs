//! Keyboard applet — XKB layout selection (all languages, ticked set is
//! cycled by Win+Space in the Program Manager) + typematic rate/delay.

use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::AppWindow;
use std::process::Command;

fn nm_kbd_typematic(rate: i32, delay: i32) {
    let _ = Command::new("xset")
        .args(["r", "rate", &delay.to_string(), &rate.to_string()])
        .status();
}

pub fn open(app: &Application) {
    let aw = AppWindow::new(app, "Keyboard", 420, 380);
    let s = open31_common::settings::get();

    let outer = Box::new(Orientation::Vertical, 8);
    outer.add_css_class("panel31");
    outer.set_margin_start(8);
    outer.set_margin_end(8);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);

    let g1 = Label::new(Some("Layout Selection (XKB — all languages)"));
    g1.add_css_class("panelgroup31");
    g1.set_xalign(0.0);
    outer.append(&g1);

    let layouts = open31_common::all_xkb_layouts();
    let configured: Vec<String> = s
        .layouts
        .split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect();
    let store = ListStore::new(&[glib::Type::STRING, glib::Type::BOOL, glib::Type::STRING]);
    for (id, pretty) in &layouts {
        let active = configured.iter().any(|l| l == id);
        let it = store.append();
        store.set(&it, &[(0, &pretty), (1, &active), (2, &id)]);
    }

    let view = TreeView::with_model(&store);
    view.append_column(&col_toggle());
    view.append_column(&col_text("Layout", 0));
    view.append_column(&col_text("Code", 2));
    let scroll = ScrolledWindow::new();
    scroll.set_child(Some(&view));
    scroll.set_vexpand(true);
    outer.append(&scroll);

    let search = Entry::new();
    search.set_placeholder_text(Some("Filter layouts by name or code (e.g. persian, fa, de)…"));
    {
        let store_c = store.clone();
        let layouts_c = layouts.clone();
        search.connect_changed(move |e| {
            let q = e.text().to_lowercase();
            let conf: Vec<String> = open31_common::settings::get()
                .layouts
                .split(',')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect();
            store_c.clear();
            for (id, pretty) in &layouts_c {
                if !q.is_empty()
                    && !pretty.to_lowercase().contains(&q)
                    && !id.to_lowercase().contains(&q)
                {
                    continue;
                }
                let on = conf.iter().any(|l| l == id);
                let it = store_c.append();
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
        .adjustment(&Adjustment::new(
            s.kb_rate as f64,
            0.0,
            50.0,
            1.0,
            5.0,
            0.0,
        ))
        .build();
    rate.set_draw_value(true);
    outer.append(&rate);

    let delay = Scale::builder()
        .orientation(Orientation::Horizontal)
        .adjustment(&Adjustment::new(
            s.kb_delay as f64,
            100.0,
            1000.0,
            50.0,
            100.0,
            0.0,
        ))
        .build();
    delay.set_draw_value(true);
    outer.append(&Label::new(Some("Delay before repeat (ms):")));
    outer.append(&delay);

    let apply = Button::with_label("Apply layouts");
    apply.add_css_class("btn31");
    outer.append(&apply);

    let status = Label::new(Some(""));
    status.add_css_class("panelnote31");
    status.set_xalign(0.0);
    outer.append(&status);

    aw.content.append(&outer);

    let store_c = store.clone();
    let status_c = status.clone();
    apply.connect_clicked(move |_| {
        let mut picked: Vec<String> = vec![];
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
            open31_common::play_sound(open31_common::DING);
            status_c.set_text("Select at least one layout.");
            return;
        }
        // set the first one active immediately, persist the list; the
        // Program Manager re-reads settings.ini on every Win+Space press.
        let _ = Command::new("setxkbmap").arg(&picked[0]).status();
        open31_common::settings::with_mut(|st| st.layouts = picked.join(","));
        let list = picked
            .iter()
            .map(|p| open31_common::pretty_layout(p))
            .collect::<Vec<_>>()
            .join(" ");
        status_c.set_text(&format!("Layouts set: {list}"));
        open31_common::announce(&format!("Keyboard layouts configured: {list}"));
    });

    {
        let rate_c = rate.clone();
        rate_c.connect_value_changed(move |s| {
            let v = s.value() as i32;
            open31_common::settings::with_mut(|st| st.kb_rate = v);
            nm_kbd_typematic(v, open31_common::settings::get().kb_delay);
        });
        let delay_c = delay.clone();
        delay_c.connect_value_changed(move |s| {
            let v = s.value() as i32;
            open31_common::settings::with_mut(|st| st.kb_delay = v);
            nm_kbd_typematic(open31_common::settings::get().kb_rate, v);
        });
    }

    aw.show();
}

fn col_toggle() -> TreeViewColumn {
    let cell = CellRendererToggle::new();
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
