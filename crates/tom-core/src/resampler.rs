//! Turns the sound of a recording into the 16 kHz that the models want.

use std::f64::consts::PI;

use crate::piece_cutter::SAMPLE_RATE;

/// How many waves of the highest tone count for a new sample, on each side of it. More would cut off higher tones more sharply,
/// and take longer.
const WAVES: f64 = 16.0;
/// The highest tone that stays, as a share of what 16 kHz can hold. Anything above would come back as a lower, wrong tone.
const HIGHEST_TONE: f64 = 0.92;
/// So many products are added at the same time.
const LANES: usize = 8;

/// Takes sound of any rate while it arrives.
pub struct Resampler {
    /// Both rates, without their common factors.
    new_rate: usize,
    old_rate: usize,
    /// How much the old samples around a new one count for it. There is a row for every place between two old samples.
    weights: Vec<Vec<f32>>,
    /// Old samples that are still needed.
    waiting: Vec<f32>,
    /// Where the next new sample is, counted from the first one that waits. An old sample is as long as `new_rate` of these.
    position: usize,
}

impl Resampler {
    pub fn new(rate: u32) -> Self {
        let rate = rate as usize;
        let common = greatest_common_factor(rate, SAMPLE_RATE);
        let (new_rate, old_rate) = (SAMPLE_RATE / common, rate / common);
        let tone = HIGHEST_TONE * (new_rate as f64 / old_rate as f64).min(1.0);
        let reach = ((WAVES / tone).ceil() as usize).next_multiple_of(LANES / 2);
        let weights = (0..new_rate).map(|part| weights(part as f64 / new_rate as f64, tone, reach)).collect();
        // With silence before the first old sample, the first new one is at the same moment.
        Self { new_rate, old_rate, weights, waiting: vec![0.0; reach - 1], position: 0 }
    }

    /// Returns the new samples that are certain now.
    pub fn add(&mut self, sound: &[f32]) -> Vec<f32> {
        if self.new_rate == self.old_rate {
            return sound.to_vec();
        }
        self.waiting.extend_from_slice(sound);
        let mut new = Vec::with_capacity(sound.len() * self.new_rate / self.old_rate + 1);
        loop {
            let weights = &self.weights[self.position % self.new_rate];
            let first = self.position / self.new_rate;
            let Some(old) = self.waiting.get(first..first + weights.len()) else { break };
            new.push(sum_of_products(old, weights));
            self.position += self.old_rate;
        }
        let finished = (self.position / self.new_rate).min(self.waiting.len());
        self.waiting.drain(..finished);
        self.position -= finished * self.new_rate;
        new
    }

    /// Returns what is left at the end of the recording.
    pub fn finish(mut self) -> Vec<f32> {
        let silence = vec![0.0; self.weights[0].len() / 2];
        if self.new_rate == self.old_rate { Vec::new() } else { self.add(&silence) }
    }
}

/// A wave that lets everything below the tone through, for a new sample that is this far behind an old one.
fn weights(distance: f64, tone: f64, reach: usize) -> Vec<f32> {
    let weight = |index: usize| {
        let place = index as f64 - (reach - 1) as f64 - distance;
        let wave = if place == 0.0 { 1.0 } else { (PI * tone * place).sin() / (PI * tone * place) };
        // It fades out on both sides.
        wave * (0.5 + 0.5 * (PI * place / reach as f64).cos())
    };
    let weights: Vec<f64> = (0..2 * reach).map(weight).collect();
    let sum: f64 = weights.iter().sum();
    weights.iter().map(|weight| (weight / sum) as f32).collect()
}

fn sum_of_products(samples: &[f32], weights: &[f32]) -> f32 {
    let mut sums = [0.0; LANES];
    for (samples, weights) in samples.as_chunks::<LANES>().0.iter().zip(weights.as_chunks::<LANES>().0) {
        for lane in 0..LANES {
            sums[lane] += samples[lane] * weights[lane];
        }
    }
    sums.iter().sum()
}

fn greatest_common_factor(first: usize, second: usize) -> usize {
    if second == 0 { first } else { greatest_common_factor(second, first % second) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(frequency: f64, rate: u32, seconds: f64) -> Vec<f32> {
        let sample = |index| (2.0 * PI * frequency * f64::from(index) / f64::from(rate)).sin() as f32;
        (0..(f64::from(rate) * seconds) as u32).map(sample).collect()
    }

    /// In parts of odd lengths, as they come from a file.
    fn resampled(sound: &[f32], rate: u32) -> Vec<f32> {
        let mut resampler = Resampler::new(rate);
        let mut new: Vec<f32> = sound.chunks(1021).flat_map(|part| resampler.add(part)).collect();
        new.extend(resampler.finish());
        new
    }

    /// The beginning and the end, where the tone starts and stops, are left out.
    fn loudest(sound: impl Iterator<Item = f32>) -> f32 {
        sound.skip(200).take(7000).fold(0.0, |loudest, sample| loudest.max(sample.abs()))
    }

    #[test]
    fn keeps_every_tone_at_its_moment() {
        for rate in [8_000, 11_025, 16_000, 22_050, 44_100, 48_000, 96_000] {
            let (new, wanted) = (resampled(&tone(1000.0, rate, 0.5), rate), tone(1000.0, 16_000, 0.5));
            assert!(new.len().abs_diff(wanted.len()) <= 1, "{rate}: {}", new.len());
            let difference = loudest(new.iter().zip(&wanted).map(|(new, wanted)| new - wanted));
            assert!(difference < 0.002, "{rate}: {difference}");
        }
    }

    #[test]
    fn removes_tones_that_would_come_back_as_wrong_ones() {
        for (frequency, rate) in [(9_000.0, 48_000), (12_000.0, 44_100), (30_000.0, 96_000)] {
            let left = loudest(resampled(&tone(frequency, rate, 0.5), rate).into_iter());
            assert!(left < 0.002, "{frequency} at {rate}: {left}");
        }
    }
}
