use crate::failure::Failure;
use crate::meeting::{MeetingLine, Speaker};
use crate::piece_cutter::seconds;
use crate::piece_recogniser::{Hear, PieceRecogniser};
use crate::transcript::{RecognisedWord, text_of};

/// Sound stops arriving while nothing plays or a device changes.
const LONGEST_GAP: f64 = 1.0;
const LONGEST_PAUSE_IN_SENTENCE: f64 = 1.5;

/// One side of a meeting. Turns its sound into sentences that know when they were said.
pub struct MeetingTrack {
    speaker: Speaker,
    pieces: PieceRecogniser,
    start: f64,
    length: usize,
}

impl MeetingTrack {
    pub fn new(speaker: Speaker) -> Self {
        Self { speaker, pieces: PieceRecogniser::default(), start: 0.0, length: 0 }
    }

    /// `time` is when the sound began, in seconds since the meeting started. Returns the sentences that are final now.
    pub fn add(&mut self, sound: &[f32], time: f64, hear: &mut Hear) -> Result<Vec<MeetingLine>, Failure> {
        let mut lines = Vec::new();
        if time - (self.start + seconds(self.length)) > LONGEST_GAP {
            lines = self.finish(hear)?;
            self.pieces = PieceRecogniser::default();
            self.start = time;
            self.length = 0;
        }
        self.length += sound.len();
        let words = self.pieces.add(sound, hear)?;
        lines.extend(self.sentences(&words));
        Ok(lines)
    }

    pub fn finish(&mut self, hear: &mut Hear) -> Result<Vec<MeetingLine>, Failure> {
        let words = self.pieces.finish(hear)?;
        Ok(self.sentences(&words))
    }

    fn sentences(&self, words: &[RecognisedWord]) -> Vec<MeetingLine> {
        words
            .chunk_by(|word, next| !word.ends_sentence() && next.start - word.end < LONGEST_PAUSE_IN_SENTENCE)
            .map(|sentence| MeetingLine {
                speaker: self.speaker,
                start: self.start + sentence[0].start,
                end: self.start + sentence[sentence.len() - 1].end,
                text: text_of(sentence),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_sentences_from_the_start_of_the_meeting() {
        let words = [RecognisedWord::new("Hello.", 0.5, 1.0), RecognisedWord::new("Bye.", 1.5, 1.9)];
        let mut hear = |sound: &[f32]| Ok(if sound.is_empty() { Vec::new() } else { words.to_vec() });
        let mut track = MeetingTrack::new(Speaker::Others);
        let second = vec![0.1; 16_000];
        assert!(track.add(&second, 60.0, &mut hear).unwrap().is_empty());
        assert!(track.add(&second, 61.0, &mut hear).unwrap().is_empty());
        // Nothing arrives for a while, so what came before is final.
        let after_gap = track.add(&second, 100.0, &mut hear).unwrap();
        assert_eq!(after_gap.iter().map(|line| line.start).collect::<Vec<_>>(), [60.5, 61.5]);
        let at_end = track.finish(&mut hear).unwrap();
        assert_eq!(at_end.iter().map(|line| line.start).collect::<Vec<_>>(), [100.5, 101.5]);
    }
}
