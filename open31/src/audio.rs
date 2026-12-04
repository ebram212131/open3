//! WAV playback via rodio (cpal + symphonia under the hood).
//!
//! rodio gives a robust high-level `Sink` that handles resampling and
//! device-loss gracefully; this is the "better library" the project owner
//! asked for, replacing the hand-rolled nearest-neighbour resampler we
//! shipped in 0.1.0.
//!
//! Sound event mapping comes straight from the Windows 3.11 decompiled
//! `SND.CPL` resources (see `ne_resources/SND.strings.txt`,
//! `re_out/SND.exports.txt`):
//!   - Start Windows   -> CHIMES.WAV   (SystemStart)
//!   - Exit Windows    -> CHORD.WAV    (SystemExit)
//!   - Critical / ding -> DING.WAV     (SystemDefault / SystemHand)
//!   - RingIn / RingOut were also recovered (SystemRingIn/Out).
//!
//! Note on `OutputStream`: rodio's `OutputStream` is `!Send` (it owns a
//! cpal stream which is `!Send`). We therefore create a fresh
//! `OutputStream` per play call inside the worker thread and let it drop
//! after `sleep_until_end`. This is slightly wasteful but works on every
//! platform without needing a global Send-wrapper.

use rodio::{OutputStream, Sink};
use std::io::BufReader;

pub const STARTUP: &str = "CHIMES.WAV";
pub const SHUTDOWN: &str = "CHORD.WAV";
pub const DING: &str = "DING.WAV";
pub const RINGIN: &str = "RINGIN.WAV";
pub const RINGOUT: &str = "RINGOUT.WAV";

fn asset_path(name: &str) -> String {
    if let Ok(dir) = std::env::var("OPEN31_ASSETS") {
        return format!("{}/sounds/{}", dir, name);
    }
    format!("{}/assets/sounds/{}", env!("CARGO_MANIFEST_DIR"), name)
}

/// Play a WAV asset asynchronously. Errors are ignored (no sound device in
/// many test environments); a11y users still get spoken feedback via Orca.
pub fn play(name: &str) {
    if !crate::settings::get().sounds {
        return;
    }
    let path = asset_path(name);
    let name2 = name.to_string();
    std::thread::spawn(move || {
        if let Err(e) = play_blocking(&path) {
            eprintln!("[open31-audio] {}: {}", name2, e);
        }
    });
}

fn play_blocking(path: &str) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let reader = BufReader::new(file);
    // rodio's Decoder auto-detects WAV/PCM/Float and resamples to the
    // device's preferred rate/channels.
    let source = rodio::Decoder::new_wav(reader).map_err(|e| format!("decode: {e}"))?;
    let (_stream, handle) = OutputStream::try_default().map_err(|e| format!("output: {e}"))?;
    let sink = Sink::try_new(&handle).map_err(|e| format!("sink: {e}"))?;
    sink.append(source);
    // wait until the buffer drains; the OutputStream lives on this thread
    // for the whole duration.
    sink.sleep_until_end();
    Ok(())
}

/// No-op warmer — kept for source-compat with main.rs. The per-call
/// approach above means we don't need to keep a global stream alive.
pub fn warm() {}
