//! Makes quiet speech as loud as the models need it. Someone far from the microphone would otherwise get many wrong words.

use crate::piece_cutter::SAMPLE_RATE;

const FRAME: usize = SAMPLE_RATE / 20;
/// The loudest moments tell how loud the speech is, but a single knock on the table must not count.
const LOUD_FRAMES: usize = 5;
const WANTED: f32 = 0.3;
/// More would turn the noise of a silent room into something like speech.
const MOST_GAIN: f32 = 30.0;

pub fn loudness(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

pub fn raised(samples: &[f32]) -> Vec<f32> {
    let mut levels: Vec<f32> = samples.chunks(FRAME).map(loudness).collect();
    levels.sort_by(|first, second| second.total_cmp(first));
    let level = levels.iter().take(LOUD_FRAMES).next_back().copied().unwrap_or(0.0);
    if level <= 0.0 || level >= WANTED {
        return samples.to_vec();
    }
    let gain = (WANTED / level).min(MOST_GAIN);
    samples.iter().map(|sample| sample * gain).collect()
}
