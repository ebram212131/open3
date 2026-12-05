//! Display settings applet for the Open31 Control Panel.
//!
//! Mirrors the Windows 3.1 Control Panel "Display"/"Desktop Area" applet
//! (recovered from `re_out/USER.exports.txt` — `ChangeDisplaySettings`).
//! v0.4.4 (project-owner request: "دیسپلی ستینگ یه کاری کن رزولوشن را
//! بتونیم تغییر بدیم" — make Display Settings able to CHANGE the
//! resolution): the resolution list is no longer read-only. It is filled
//! from **`xrandr --query`** (the real mode list of the connected output,
//! including the currently active mode) and **Apply** runs
//! `xrandr --output <name> --mode <WxH> --rate <rate>` — the same thing
//! the GNOME/KDE display panels do on X11.
//!   - resolution list + apply (xrandr)
//!   - UI scaling (100% / 125% / 150% / 200%) — applied via the GTK
//!     `settings` `gtk-xft-dpi` property, like GNOME Tweaks
//!   - colour scheme (Light / Dark / High-contrast) — applied by toggling
//!     the `dark31` / `hc31` CSS class on the root window
//!
//! Persisted via `~/.config/open31/settings.ini` (Display section).

use gtk4::prelude::*;
use gtk4::*;
use gtk4::gio;
use std::rc::Rc;

/// One connected X output with its mode list.
struct OutputModes {
    name: String,
    /// mode name (e.g. "1024x768") currently marked `*` by xrandr
    current: Option<String>,
    /// (mode_name, label, rate) — deduplicated per resolution, highest rate
    modes: Vec<(String, String, Option<String>)>,
}

/// Parse `xrandr --query` into the per-output mode lists. Returns an
/// empty Vec when xrandr is missing (wayland, minimal systems) — the
/// panel then keeps the v0.4.3 behaviour (read-only info).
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
            // "   1024x768     60.00*+  59.94"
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
                // keep ONE entry per WxH — the mode xrandr marks `*`
                // (the current one) wins over a same-size duplicate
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
                // geometry token like "1920x1080+0+0"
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

#[cfg(test)]
mod tests {
    // NOTE: not `use super::*` — gtk4::* re-exports glib's `test` module,
    // which makes the built-in #[test] attribute ambiguous.
    use super::parse_xrandr;

    const SAMPLE: &str = "\
Screen 0: minimum 320 x 200, current 1920 x 1080, maximum 16384 x 16384
eDP-1 connected primary 1920x1080+0+0 (normal left inverted right) 509mm x 286mm
   1920x1080     60.00*+  59.94    47.99
   1680x1050     59.88    59.95
   1024x768      60.04    60.00
   800x600       60.32
HDMI-1 disconnected (normal left inverted right)
VIRTUAL1 connected 1024x768+1920+0 (normal left inverted right) 0mm x 0mm
   1024x768      60.00*
";

    #[test]
    fn parses_outputs_and_modes() {
        let outs = parse_xrandr(SAMPLE);
        assert_eq!(outs.len(), 2, "disconnected output must be skipped");
        let e = &outs[0];
        assert_eq!(e.name, "eDP-1");
        assert_eq!(e.current.as_deref(), Some("1920x1080"));
        assert_eq!(e.modes.len(), 4);
        assert_eq!(e.modes[0].0, "1920x1080");
        assert_eq!(e.modes[0].2.as_deref(), Some("60.00"));
        assert_eq!(e.modes[0].1, "1920×1080 @ 60.00 Hz");
        // highest rate kept for 1680x1050 (59.95 after 59.88)
        assert_eq!(e.modes[1].2.as_deref(), Some("59.95"));
        let v = &outs[1];
        assert_eq!(v.name, "VIRTUAL1");
        assert_eq!(v.current.as_deref(), Some("1024x768"));
        assert_eq!(v.modes.len(), 1);
    }
}

/// Run `xrandr --output <out> --mode <mode> [--rate <rate>]`.
fn apply_resolution(out: &str, mode: &str, rate: Option<&str>) -> Result<(), String> {
    let mut cmd = std::process::Command::new("xrandr");
    cmd.args(["--output", out, "--mode", mode]);
    if let Some(r) = rate {
        cmd.args(["--rate", r]);
    }
    let o = cmd.output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

/// Refill the resolution DropDown from the mode list of the currently
/// selected output, preselecting the mode xrandr marks as current.
fn refill_resolutions(
    out_combo: &gtk4::DropDown,
    res_combo: &gtk4::DropDown,
    state: &Rc<std::cell::RefCell<Vec<OutputModes>>>,
    note: &gtk4::Label,
) {
    let st = state.borrow();
    let idx = out_combo.selected() as usize;
    let Some(o) = st.get(idx) else { return };
    let items: Vec<String> = o.modes.iter().map(|(_, l, _)| l.clone()).collect();
    let strs: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
    let model = gtk4::StringList::new(&strs);
    res_combo.set_model(Some(&model));
    if let Some(cur) = &o.current {
        if let Some(i) = o.modes.iter().position(|(m, _, _)| m == cur) {
            res_combo.set_selected(i as u32);
        }
    }
    note.set_text(&format!(
        "Output {} — {} sizes available. Pick a size and press Apply.",
        o.name,
        o.modes.len()
    ));
}

pub fn open(fixed: &gtk4::Fixed, title: &str) -> Rc<crate::shell::Win31Window> {
    let win = crate::shell::Win31Window::new(title, "control", fixed, 80, 90);
    win.resize(380, 380);

    let s = crate::settings::get();

    let outer = gtk4::Box::new(Orientation::Vertical, 8);
    outer.add_css_class("panel31");
    outer.set_margin_start(8);
    outer.set_margin_end(8);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);

    // ---------------- Desktop Area (resolution — REAL, v0.4.4) ----------
    let g = Label::new(Some("Desktop Area"));
    g.add_css_class("panelgroup31");
    g.set_xalign(0.0);
    outer.append(&g);

    let outputs = query_outputs();
    let res_note = Label::new(None);
    res_note.add_css_class("panelnote31");
    res_note.set_xalign(0.0);
    res_note.set_wrap(true);

    // optional output selector (multi-monitor)
    let out_combo = gtk4::DropDown::from_strings(
        &outputs
            .iter()
            .map(|o| o.name.as_str())
            .collect::<Vec<_>>(),
    );
    let res_combo =
        gtk4::DropDown::new(Some(gtk4::StringList::new(&[])), None::<&gtk4::Expression>);
    crate::a11y::set_label(&res_combo, "Screen resolution; pick a size, then press Apply");

    let res_state: Rc<std::cell::RefCell<Vec<OutputModes>>> =
        Rc::new(std::cell::RefCell::new(outputs));

    // fill the resolution combo for the selected output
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
        crate::a11y::set_label(&out_combo, "Which display output to change");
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

    let g2 = Label::new(Some("UI Scaling"));
    g2.add_css_class("panelgroup31");
    g2.set_xalign(0.0);
    g2.set_margin_top(6);
    outer.append(&g2);

    let scales = ["100%", "125%", "150%", "200%"];
    let scale_combo = gtk4::DropDown::from_strings(&scales);
    let cur = match s.scale {
        100 => 0, 125 => 1, 150 => 2, 200 => 3, _ => 0,
    };
    scale_combo.set_selected(cur as u32);
    crate::a11y::set_label(&scale_combo, "User interface scaling factor");
    outer.append(&scale_combo);

    let g3 = Label::new(Some("Colour Scheme"));
    g3.add_css_class("panelgroup31");
    g3.set_xalign(0.0);
    g3.set_margin_top(6);
    outer.append(&g3);

    let schemes = ["Classic (light)", "Dark", "High contrast"];
    let scheme_combo = gtk4::DropDown::from_strings(&schemes);
    scheme_combo.set_selected(match s.scheme {
        crate::settings::Scheme::Light => 0,
        crate::settings::Scheme::Dark => 1,
        crate::settings::Scheme::HighContrast => 2,
    });
    crate::a11y::set_label(&scheme_combo, "Colour scheme for Open31 windows");
    outer.append(&scheme_combo);

    let apply = Button::with_label("Apply");
    apply.add_css_class("btn31");
    outer.append(&apply);

    win.set_content(&outer);

    apply.connect_clicked(move |_| {
        // ---- 1. resolution (v0.4.4: the real xrandr change) ----
        let idx = out_combo.selected() as usize;
        let picked: Option<(String, String, String, Option<String>)> = {
            let st = res_state.borrow();
            st.get(idx).and_then(|o| {
                let sel = res_combo.selected() as usize;
                o.modes.get(sel).map(|(m, l, r)| {
                    (o.name.clone(), m.clone(), l.clone(), r.clone())
                })
            })
        };
        if let Some((out_name, mode_name, label, rate)) = picked {
            let show = label.split(" @ ").next().unwrap_or(&label).to_string();
            match apply_resolution(&out_name, &mode_name, rate.as_deref()) {
                Ok(()) => {
                    crate::audio::play(crate::audio::DING);
                    crate::a11y::announce(&format!(
                        "Resolution changed to {} on {}",
                        show, out_name
                    ));
                    println!("[open31] resolution: {} -> {}", out_name, mode_name);
                }
                Err(e) => {
                    crate::audio::play(crate::audio::DING);
                    crate::a11y::announce(&format!(
                        "Could not change resolution: {}",
                        e
                    ));
                    if let Some(mw) = crate::main_window() {
                        crate::shell::message(
                            Some(&mw),
                            "Display",
                            &format!("Cannot change the resolution.\n{}", e),
                        );
                    }
                }
            }
        }

        // ---- 2. scale + scheme (as in 0.4.3) ----
        let scale = match scale_combo.selected() {
            0 => 100, 1 => 125, 2 => 150, 3 => 200, _ => 100,
        };
        let scheme = match scheme_combo.selected() {
            0 => crate::settings::Scheme::Light,
            1 => crate::settings::Scheme::Dark,
            2 => crate::settings::Scheme::HighContrast,
            _ => crate::settings::Scheme::Light,
        };
        crate::settings::with_mut(|st| {
            st.scale = scale;
            st.scheme = scheme;
        });
        apply_scale(scale);
        apply_scheme(scheme);
        crate::a11y::announce(&format!("Display settings applied: {}% scaling", scale));
    });

    win
}

/// Apply GTK-wide DPI scaling. GTK4 reads `gtk-xft-dpi` (in pico-dpi; 96dpi
/// = 1024 × 96). A `0` value means "let the toolkit decide".
pub fn apply_scale(scale: i32) {
    if let Some(dpy) = gtk4::gdk::Display::default() {
        let settings = gtk4::Settings::for_display(&dpy);
        // 100% => unset (auto), else scale the baseline 96 dpi.
        let dpi = if scale == 100 { 0 } else { (96 * scale / 100) * 1024 };
        settings.set_gtk_xft_dpi(dpi);
    }
}

/// Toggle CSS classes on every open Win31 window root.
pub fn apply_scheme(scheme: crate::settings::Scheme) {
    if let Some(list) = crate::shell::window_list() {
        for w in list {
            for c in ["dark31", "hc31"] {
                w.root.remove_css_class(c);
            }
            match scheme {
                crate::settings::Scheme::Dark => w.root.add_css_class("dark31"),
                crate::settings::Scheme::HighContrast => w.root.add_css_class("hc31"),
                _ => {}
            }
        }
    }
    if let Some(mw) = crate::main_window() {
        for c in ["dark31", "hc31"] {
            mw.remove_css_class(c);
        }
        match scheme {
            crate::settings::Scheme::Dark => mw.add_css_class("dark31"),
            crate::settings::Scheme::HighContrast => mw.add_css_class("hc31"),
            _ => {}
        }
    }
}
