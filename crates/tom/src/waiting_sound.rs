/// Sound that waits for the model, in half the memory. With a slow one, most of a long meeting may have to wait.
pub struct WaitingSound {
    loudest: f32,
    samples: Vec<i16>,
}

impl WaitingSound {
    /// Every piece has a scale of its own, so that a quiet voice stays as clear as a loud one.
    pub fn new(sound: &[f32]) -> Self {
        let loudest = sound.iter().fold(f32::MIN_POSITIVE, |loudest, sample| loudest.max(sample.abs()));
        let small = |sample: &f32| (sample / loudest * f32::from(i16::MAX)).round() as i16;
        Self { loudest, samples: sound.iter().map(small).collect() }
    }

    pub fn samples(&self) -> Vec<f32> {
        self.samples.iter().map(|&sample| f32::from(sample) / f32::from(i16::MAX) * self.loudest).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_quiet_and_loud_sound_as_it_was() {
        for volume in [1.0, 0.0001] {
            let sound: Vec<f32> = (0..800).map(|index| volume * (index as f32 * 0.1).sin()).collect();
            let samples = WaitingSound::new(&sound).samples();
            assert_eq!(samples.len(), sound.len());
            assert!(samples.iter().zip(&sound).all(|(after, before)| (after - before).abs() < volume / 30_000.0));
        }
        assert_eq!(WaitingSound::new(&[0.0; 3]).samples(), [0.0; 3]);
    }
}
