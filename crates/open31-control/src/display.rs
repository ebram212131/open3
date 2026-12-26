//! Display applet — resolution (real xrandr change), UI scaling, colour
//! scheme. Adapted from the Control Panel of v0.4.4, now in its own
//! window of the open31-control process.

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::*;
use open31_common::chrome::AppWindow;
use std::cell::RefCell;
use std::rc::Rc;

/// One connected X output with its mode list.
struct OutputModes {
    name: String,
    current: Option<String>,
    /// (mode_name, label, rate) — deduplicated per resolution, highest rate
    modes: Vec<(String, String, Option<String>)>,
}

fn query_outputs() -> Vec<OutputModes> {
    match std::process::Command::new("xrandr").arg("--query").output() {
        Ok(o) if o.status.success() => parse_xrandr(&String::from_utf8_lossy(&o.stdout)),
        _ => Vec::new(),
    }
}

fn parse_xrandr(text: &str) -> Vec<OutputModes> {
    let mut v: Vec<OutputModes> = Vec::new();
    for line in text.lines() {
        let mut sp = line.split_whitespace();
        let first = match sp.next() {
            Some(f) => f,
            None => continue,
        };
        let is_mode_line = first.contains('x')
            && first
                .chars()
                .all(|c| c.is_ascii_digit() || c == 'x')
            && line.starts_with("   ");
        if is_mode_line {
            let mode_name = first.to_string();
            let mut rate: Option<String> = None;
            let mut best: f64 = -1.0;
            let mut starred = false;
            for tok in sp {
                let clean = tok.trim_end_matches('+');
                if clean.contains('*') {
                    rate = Some(clean.trim_end_matches('*').to_string());
                    starred = true;
                    break;
                }
                if let Ok(r) = clean.parse::<f64>() {
                    if r > best {
                        best = r;
                        rate = Some(clean.to_string());
                    }
                }
            }
            if let Some(o) = v.last_mut() {
                if let Some(slot) = o.modes.iter_mut().find(|(m, _, _)| *m == mode_name) {
                    if starred {
                        let rate_v = rate.clone().unwrap_or_default();
                        slot.1 = format!("{} @ {} Hz", mode_name.replace('x', "×"), rate_v);
                        slot.2 = rate;
                    }
                } else {
                    let rate_v = rate.clone().unwrap_or_default();
                    let label = if rate_v.is_empty() {
                        mode_name.replace('x', "×")
                    } else {
                        format!("{} @ {} Hz", mode_name.replace('x', "×"), rate_v)
                    };
                    o.modes.push((mode_name, label, rate));
                }
            }
        } else if sp.next() == Some("connected") {
            let mut current = None;
            for tok in sp {
                if tok.contains('x') && tok.contains('+') {
                    if let Some(wh) = tok.split('+').next() {
                        current = Some(wh.to_string());
                    }
                    break;
                }
            }
            v.push(OutputModes {
                name: first.to_string(),
                current,
                modes: Vec::new(),
            });
        }
    }
    v
}

fn apply_resolution(out: &str, mode: &str, rate: Option<&str>) -> Result<(), String> {
    let mut args: Vec<String> = vec![
        "--output".into(),
        out.into(),
        "--mode".into(),
        mode.into(),
    ];
    if let Some(r) = rate {
        args.push("--rate".into());
        args.push(r.into());
    }
    let o = std::process::Command::new("xrandr")
        .args(&args)
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

fn refill_resolutions(
    dd: &DropDown,
    res_combo: &DropDown,
    state: &Rc<RefCell<Vec<OutputModes>>>,
    note: &Label,
) {
    let idx = dd.selected() as usize;
    let st = state.borrow();
    let Some(o) = st.get(idx) else {
        return;
    };
    let strs: Vec<&str> = o.modes.iter().map(|(_, l, _)| l.as_str()).collect();
    let sm = StringList::new(&strs);
    res_combo.set_model(Some(&sm));
    // preselect the current mode
    if let Some(cur) = &o.current {
        if let Some(pos) = o.modes.iter().position(|(m, _, _)| m == cur) {
            res_combo.set_selected(pos as u32);
        }
    }
    note.set_text(&format!(
        "Output {} — {} sizes available. Pick a size and press Apply.",
        o.name,
        o.modes.len()
    ));
}

pub fn open(app: &Application) {
    let aw = AppWindow::new(app, "Display", 400, 400);
    let s = open31_common::settings::get();

    let outer = Box::new(Orientation::Vertical, 8);
    outer.add_css_class("panel31");
    outer.set_margin_start(8);
    outer.set_margin_end(8);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);

    // ---------------- Desktop Area (resolution) ----------------
    let g = Label::new(Some("Desktop Area"));
    g.add_css_class("panelgroup31");
    g.set_xalign(0.0);
    outer.append(&g);

    let outputs = query_outputs();
    let res_note = Label::new(None);
    res_note.add_css_class("panelnote31");
    res_note.set_xalign(0.0);
    res_note.set_wrap(true);

    let out_combo = DropDown::from_strings(
        &outputs.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(),
    );
    let res_combo = DropDown::new(Some(StringList::new(&[])), None::<&Expression>);

    let res_state: Rc<RefCell<Vec<OutputModes>>> = Rc::new(RefCell::new(outputs));

    {
        let res_combo = res_combo.clone();
        let state = res_state.clone();
        let note = res_note.clone();
        out_combo.connect_selected_notify(move |dd| {
            refill_resolutions(dd, &res_combo, &state, &note);
        });
    }
    refill_resolutions(&out_combo, &res_combo, &res_state, &res_note);

    if res_state.borrow().len() > 1 {
        outer.append(&out_combo);
    }
    outer.append(&res_combo);
    outer.append(&res_note);

    if res_state.borrow().is_empty() {
        res_note.set_text(
            "xrandr is not available on this display — Open31 cannot\nchange the resolution here. Use your display manager.",
        );
        res_combo.set_sensitive(false);
    }

    // ---------------- UI Scaling ----------------
    let g2 = Label::new(Some("UI Scaling"));
    g2.add_css_class("panelgroup31");
    g2.set_xalign(0.0);
    g2.set_margin_top(6);
    outer.append(&g2);

    let scales = ["100%", "125%", "150%", "200%"];
    let scale_combo = DropDown::from_strings(&scales);
    let cur = match s.scale {
        100 => 0,
        125 => 1,
        150 => 2,
        200 => 3,
        _ => 0,
    };
    scale_combo.set_selected(cur as u32);
    outer.append(&scale_combo);

    // ---------------- Colour Scheme ----------------
    let g3 = Label::new(Some("Colour Scheme"));
    g3.add_css_class("panelgroup31");
    g3.set_xalign(0.0);
    g3.set_margin_top(6);
    outer.append(&g3);

    let schemes = ["Classic (light)", "Dark", "High contrast"];
    let scheme_combo = DropDown::from_strings(&schemes);
    scheme_combo.set_selected(match s.scheme {
        open31_common::Scheme::Light => 0,
        open31_common::Scheme::Dark => 1,
        open31_common::Scheme::HighContrast => 2,
    });
    outer.append(&scheme_combo);

    let apply = Button::with_label("Apply");
    apply.add_css_class("btn31");
    outer.append(&apply);

    aw.content.append(&outer);

    let weak_win = aw.window.clone();
    apply.connect_clicked(glib::clone!(#[weak] weak_win, #[strong] res_state, #[weak] out_combo, #[weak] res_combo, #[weak] scale_combo, #[weak] scheme_combo, move |_| {
        // 1. resolution via xrandr
        let idx = out_combo.selected() as usize;
        let picked: Option<(String, String, String, Option<String>)> = {
            let st = res_state.borrow();
            st.get(idx).and_then(|o| {
                let sel = res_combo.selected() as usize;
                o.modes
                    .get(sel)
                    .map(|(m, l, r)| (o.name.clone(), m.clone(), l.clone(), r.clone()))
            })
        };
        if let Some((out_name, mode_name, label, rate)) = picked {
            let show = label.split(" @ ").next().unwrap_or(&label).to_string();
            match apply_resolution(&out_name, &mode_name, rate.as_deref()) {
                Ok(()) => {
                    open31_common::play_sound(open31_common::DING);
                    open31_common::announce(&format!("Resolution changed to {} on {}", show, out_name));
                }
                Err(e) => {
                    open31_common::play_sound(open31_common::DING);
                    open31_common::announce(&format!("Could not change resolution: {e}"));
                    open31_common::chrome::message(
                        Some(&weak_win),
                        "Display",
                        &format!("Cannot change the resolution.\n{e}"),
                    );
                }
            }
        }

        // 2. scale + scheme
        let scale = match scale_combo.selected() {
            0 => 100, 1 => 125, 2 => 150, 3 => 200, _ => 100,
        };
        let scheme = match scheme_combo.selected() {
            0 => open31_common::Scheme::Light,
            1 => open31_common::Scheme::Dark,
            2 => open31_common::Scheme::HighContrast,
            _ => open31_common::Scheme::Light,
        };
        open31_common::settings::with_mut(|st| {
            st.scale = scale;
            st.scheme = scheme;
        });
        open31_common::apply_text_scale(scale);
        open31_common::chrome::apply_scheme_live(scheme);
        open31_common::announce(&format!("Display settings applied: {}% scaling", scale));
    }));

    aw.show();
}
