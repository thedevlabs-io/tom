use tom_core::Failure;

use super::sound_server::Connection;

/// Plays mono sound on what the user listens with, until its end or until `must_stop` says so.
pub fn play(samples: &[f32], sample_rate: u32, must_stop: impl Fn() -> bool) -> Result<(), Failure> {
    Connection::open()?.play(samples, sample_rate, must_stop)
}
