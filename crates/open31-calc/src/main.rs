//! Calculator — the Windows 3.1 Accessories calculator, its own binary.
//! Classic 4-function layout.

use gtk4::prelude::*;
use open31_common::chrome::AppWindow;
use std::cell::RefCell;
use std::rc::Rc;

fn main() {
    let app = gtk4::Application::builder()
        .application_id("org.open31.Calculator")
        .build();
    app.connect_startup(|_| {
        open31_common::load_css();
        open31_common::apply_scheme_at_startup();
    });
    app.connect_activate(|app| {
        let aw = AppWindow::new(app, "Calculator", 200, 220);

        let grid = gtk4::Grid::new();
        grid.set_row_homogeneous(true);
        grid.set_column_homogeneous(true);
        let entry = gtk4::Entry::new();
        entry.set_text("0");
        entry.set_hexpand(true);
        entry.set_property("xalign", 1.0f32);
        entry.add_css_class("calc31");
        grid.attach(&entry, 0, 0, 4, 1);

        let state: Rc<RefCell<(f64, String, bool)>> =
            Rc::new(RefCell::new((0.0, String::new(), false)));

        let keys: [(&str, u32, u32); 17] = [
            ("7", 0, 1), ("8", 1, 1), ("9", 2, 1), ("/", 3, 1),
            ("4", 0, 2), ("5", 1, 2), ("6", 2, 2), ("*", 3, 2),
            ("1", 0, 3), ("2", 1, 3), ("3", 2, 3), ("-", 3, 3),
            ("0", 0, 4), (".", 1, 4), ("=", 2, 4), ("+", 3, 4),
            ("C", 3, 0),
        ];
        for (label, col, row) in keys {
            let btn = gtk4::Button::with_label(label);
            btn.add_css_class("btn31");
            let entry = entry.clone();
            let st = state.clone();
            btn.connect_clicked(move |_| {
                let key = label;
                if let Ok(mut s) = st.try_borrow_mut() {
                    let acc = s.0;
                    let op = s.1.clone();
                    let fresh = s.2;
                    match key {
                        "C" => {
                            entry.set_text("0");
                            *s = (0.0, String::new(), false);
                        }
                        "=" => {
                            let cur: f64 = entry.text().parse().unwrap_or(0.0);
                            let r = apply(acc, cur, &op);
                            entry.set_text(&fmt(r));
                            *s = (r, String::new(), true);
                        }
                        "+" | "-" | "*" | "/" => {
                            let cur: f64 = entry.text().parse().unwrap_or(0.0);
                            let r = apply(acc, cur, &op);
                            entry.set_text(&fmt(r));
                            *s = (r, key.to_string(), true);
                        }
                        "." => {
                            if fresh {
                                entry.set_text("0.");
                                *s = (acc, op.clone(), false);
                            } else {
                                let t = entry.text().to_string();
                                if !t.contains('.') {
                                    entry.set_text(&format!("{t}."));
                                }
                            }
                        }
                        d => {
                            let digit = d.parse::<f64>().unwrap_or(0.0);
                            if fresh {
                                entry.set_text(&format!("{}", digit as i64));
                                *s = (acc, op.clone(), false);
                            } else {
                                let t = entry.text().to_string();
                                let nt = if t == "0" {
                                    digit.to_string()
                                } else {
                                    format!("{}{}", t, digit as i64)
                                };
                                entry.set_text(&nt);
                            }
                        }
                    }
                }
            });
            grid.attach(&btn, col as i32, row as i32, 1, 1);
        }

        aw.content.append(&grid);
        aw.show();
    });
    app.run();
}

fn apply(acc: f64, cur: f64, op: &str) -> f64 {
    match op {
        "+" => acc + cur,
        "-" => acc - cur,
        "*" => acc * cur,
        "/" => {
            if cur != 0.0 {
                acc / cur
            } else {
                0.0
            }
        }
        _ => cur,
    }
}

fn fmt(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}
