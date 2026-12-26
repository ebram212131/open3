//! WAV playback via rodio.
//!
//! Sound event mapping from the decompiled Windows 3.11 `SND.CPL`
//! resources:
//!   - Start Windows   -> CHIMES.WAV   (SystemStart)
//!   - Exit Windows    -> CHORD.WAV    (SystemExit)
//!   - Critical / ding -> DING.WAV     (SystemDefault / SystemHand)
//!   - RingIn / RingOut (recovered)

use rodio::{OutputStream, Sink};
use std::io::BufReader;

pub const STARTUP: &str = "CHIMES.WAV";
pub const SHUTDOWN: &str = "CHORD.WAV";
pub const CHORD: &str = "CHORD.WAV";
pub const DING: &str = "DING.WAV";
pub const RINGIN: &str = "RINGIN.WAV";
pub const RINGOUT: &str = "RINGOUT.WAV";

/// Play a WAV asset asynchronously. Errors are ignored (no sound device in
/// many test environments).
pub fn play_sound(name: &str) {
    if !crate::settings::get().sounds {
        return;
    }
    let path = crate::sound_path(name);
    let name2 = name.to_string();
    std::thread::spawn(move || {
        if let Err(e) = play_blocking(&path.to_string_lossy()) {
            eprintln!("[open31-audio] {}: {}", name2, e);
        }
    });
}

fn play_blocking(path: &str) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let reader = BufReader::new(file);
    let source = rodio::Decoder::new_wav(reader).map_err(|e| format!("decode: {e}"))?;
    // rodio's OutputStream is !Send — create one per play call inside the
    // worker thread and let it drop after sleep_until_end.
    let (_stream, handle) = OutputStream::try_default().map_err(|e| format!("output: {e}"))?;
    let sink = Sink::try_new(&handle).map_err(|e| format!("sink: {e}"))?;
    sink.append(source);
    sink.sleep_until_end();
    Ok(())
}
