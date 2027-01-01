use std::thread;

use objc2::AllocAnyThread;
use objc2_avf_audio::AVAudioPlayer;
use objc2_foundation::NSData;
use tom_core::Failure;

use crate::sound::{TIME_BETWEEN_LOOKS, no_speakers, wav_file};

/// Plays mono sound on what the user listens with, until its end or until `must_stop` says so.
pub fn play(samples: &[f32], sample_rate: u32, must_stop: impl Fn() -> bool) -> Result<(), Failure> {
    let file = NSData::with_bytes(&wav_file(samples, sample_rate));
    // SAFETY: the calls have no preconditions, and the player keeps the file.
    unsafe {
        let player = AVAudioPlayer::initWithData_error(AVAudioPlayer::alloc(), &file).map_err(|_| no_speakers())?;
        if !player.play() {
            return Err(no_speakers());
        }
        while player.isPlaying() {
            thread::sleep(TIME_BETWEEN_LOOKS);
            if must_stop() {
                player.stop();
                return Ok(());
            }
        }
    }
    Ok(())
}
