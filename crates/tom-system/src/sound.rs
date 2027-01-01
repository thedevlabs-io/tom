use std::time::Duration;

use tom_core::Failure;

/// While a sound plays, Tom looks this often whether it has to stop.
pub(crate) const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(100);

/// What a recording reports.
#[derive(Clone, Debug, PartialEq)]
pub enum SoundEvent {
    /// New sound: 16,000 samples a second, for one ear.
    Sound(Vec<f32>),
    /// The recording ended by itself, for example because a device was unplugged.
    Interrupted,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputDevice {
    /// Stays the same when the device is unplugged and plugged in again.
    pub id: String,
    pub name: String,
}

pub(crate) fn no_speakers() -> Failure {
    Failure::new("Tom found no speakers or headphones.")
}

/// Mono sound as a file with 16 bits for each sample, for the systems that want whole files.
#[cfg(not(target_os = "linux"))]
pub(crate) fn wav_file(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    const BYTES_PER_SAMPLE: u32 = 2;
    let length = samples.len() as u32 * BYTES_PER_SAMPLE;
    let mut file = Vec::with_capacity(length as usize + 44);
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(length + 36).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend_from_slice(&sample_rate.to_le_bytes());
    file.extend_from_slice(&(sample_rate * BYTES_PER_SAMPLE).to_le_bytes());
    file.extend_from_slice(b"\x02\0\x10\0data");
    file.extend_from_slice(&length.to_le_bytes());
    file.extend(samples.iter().flat_map(|&sample| sixteen_bits(sample)));
    file
}

pub(crate) fn sixteen_bits(sample: f32) -> [u8; 2] {
    ((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16).to_le_bytes()
}

#[cfg(all(test, not(target_os = "linux")))]
mod tests {
    use super::*;

    #[test]
    fn writes_whole_files() {
        let file = wav_file(&[0.0, 1.0, -2.0], 24_000);
        assert_eq!((&file[..4], &file[8..16], &file[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
        let number = |place: usize| u32::from_le_bytes(file[place..place + 4].try_into().unwrap());
        assert_eq!([4, 16, 24, 28, 40].map(number), [42, 16, 24_000, 48_000, 6]);
        assert_eq!(file[44..], [0, 0, 0xFF, 0x7F, 0x01, 0x80]);
    }
}
