use std::thread;
use std::time::{Duration, Instant};

use tom_core::Failure;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FLAGS, SND_MEMORY, SND_NODEFAULT};
use windows::core::PCWSTR;

use super::recording::{Devices, Source};
use crate::sound::{TIME_BETWEEN_LOOKS, no_speakers, wav_file};

/// Windows doesn't say when the sound ends, and some headphones start late.
const EXTRA_TIME: Duration = Duration::from_millis(500);

/// Plays mono sound on what the user listens with, until its end or until `must_stop` says so.
pub fn play(samples: &[f32], sample_rate: u32, must_stop: impl Fn() -> bool) -> Result<(), Failure> {
    // Without speakers, Windows would play the sound to nobody and report no error.
    Devices::new().and_then(|devices| devices.usual(Source::Speakers)).map_err(|_| no_speakers())?;
    let file = wav_file(samples, sample_rate);
    let end = Instant::now() + Duration::from_secs_f64(samples.len() as f64 / f64::from(sample_rate)) + EXTRA_TIME;
    // SAFETY: the pointer leads to a whole file, as SND_MEMORY says. It lives until the sound has been stopped below.
    let is_playing = unsafe { PlaySoundW(PCWSTR(file.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    if !is_playing.as_bool() {
        return Err(no_speakers());
    }
    let mut is_stopped = false;
    while !is_stopped && Instant::now() < end {
        thread::sleep(TIME_BETWEEN_LOOKS);
        is_stopped = must_stop();
    }
    // SAFETY: without a sound, this stops the one before.
    let _ = unsafe { PlaySoundW(PCWSTR::null(), None, SND_FLAGS::default()) };
    Ok(())
}
