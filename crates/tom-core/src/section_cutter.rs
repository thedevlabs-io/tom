//! Cuts a long recording into sections, so that several can be written down at the same time.

use crate::piece_cutter::{SAMPLE_RATE, quietest_moment, seconds};

/// Every cut is looked for in the last half minute of a section, where hardly anybody speaks without a pause.
const SHORTEST_SECTION: usize = 45 * SAMPLE_RATE;
const LONGEST_SECTION: usize = 75 * SAMPLE_RATE;

pub struct Section {
    /// When it begins, in seconds.
    pub start: f64,
    pub sound: Vec<f32>,
}

#[derive(Default)]
pub struct SectionCutter {
    waiting_sound: Vec<f32>,
    finished_length: usize,
}

impl SectionCutter {
    /// Returns a section once there is enough sound for one.
    pub fn add(&mut self, sound: &[f32]) -> Option<Section> {
        self.waiting_sound.extend_from_slice(sound);
        if self.waiting_sound.len() < LONGEST_SECTION {
            return None;
        }
        let rest =
            self.waiting_sound.split_off(quietest_moment(&self.waiting_sound, SHORTEST_SECTION..LONGEST_SECTION));
        Some(self.section(rest))
    }

    /// Returns what is left at the end of the recording.
    pub fn finish(mut self) -> Section {
        self.section(Vec::new())
    }

    fn section(&mut self, rest: Vec<f32>) -> Section {
        let section =
            Section { start: seconds(self.finished_length), sound: std::mem::replace(&mut self.waiting_sound, rest) };
        self.finished_length += section.sound.len();
        section
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_in_pauses_and_loses_nothing() {
        // Somebody speaks for 200 s, with pauses of half a second after 50, 110 and 170 s.
        let is_pause = |second: f64| [50.0, 110.0, 170.0].iter().any(|start| (*start..start + 0.5).contains(&second));
        let sound: Vec<f32> = (0..200 * SAMPLE_RATE)
            .map(|index| if is_pause(seconds(index)) { 0.0 } else { 0.3 * (index as f32 * 0.2).sin() })
            .collect();
        let mut cutter = SectionCutter::default();
        let mut sections: Vec<Section> = sound.chunks(5000).filter_map(|part| cutter.add(part)).collect();
        sections.push(cutter.finish());
        let starts: Vec<f64> = sections.iter().map(|section| section.start).collect();
        assert_eq!(starts.len(), 4, "{starts:?}");
        assert!(starts[1..].iter().all(|&start| is_pause(start)), "{starts:?}");
        assert!(sections.iter().flat_map(|section| &section.sound).eq(&sound));
    }
}
