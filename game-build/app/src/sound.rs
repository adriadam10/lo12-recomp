//! The game's sound on the system's output and, with `--dump-audio FILE`, in a WAV file as the game made it.

use sb4_audio::output::{Output, Settings, fold_rear};
use sb4_audio::wav::WavFile;
use std::path::Path;
use std::sync::OnceLock;

static OUTPUT: OnceLock<Output> = OnceLock::new();

/// Changes the volume (0 to 1) while the game runs.
pub fn set_volume(volume: f32) {
    if let Some(output) = OUTPUT.get() {
        output.set_volume(volume);
    }
}

/// Plays what a Wii Remote's speaker is sent.
pub fn speaker_push(remote: u32, samples: &[i16], rate: u32, gain: f32) {
    if let Some(output) = OUTPUT.get() {
        output.push_speaker(remote as usize, samples, rate, gain);
    }
}

/// How many samples of it wait to be played.
pub fn speaker_backlog(remote: u32) -> usize {
    OUTPUT.get().map_or(0, |output| output.speaker_backlog(remote as usize))
}

/// Drops those that wait.
pub fn speaker_clear(remote: u32) {
    if let Some(output) = OUTPUT.get() {
        output.clear_speaker(remote as usize);
    }
}

/// Sends the sound out from now on, at `volume` (0 to 1). With no device to play it, the game goes on without it.
pub fn start(volume: f32, file: Option<&Path>) -> std::io::Result<()> {
    let wanted = Settings { volume, effects: 1.0, device: String::new(), rear: false };
    match Output::open(&wanted) {
        Ok(output) => {
            eprintln!("[sound] on {}", output.device());
            let _ = OUTPUT.set(output);
        }
        Err(e) => eprintln!("[sound] none: {e}"),
    }
    let mut wav = file.map(WavFile::create).transpose()?;
    sb4_hw::set_audio_sink(Box::new(move |samples, rear, rate| {
        if let Some(output) = OUTPUT.get() {
            match rear.is_empty() {
                true => output.push(samples, rate),
                false => output.push_with_rear(samples, rear, rate),
            }
        }
        if let Some(open) = &mut wav {
            let written = match rear.is_empty() {
                true => open.push(samples, rate),
                false => open.push(&fold_rear(samples, rear), rate),
            };
            if let Err(e) = written {
                eprintln!("[sound] the file is not written any more: {e}");
                wav = None;
            }
        }
    }));
    Ok(())
}
