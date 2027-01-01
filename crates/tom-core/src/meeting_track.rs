use crate::failure::Failure;
use crate::meeting::{MeetingLine, Speaker};
use crate::piece_cutter::seconds;
use crate::piece_recogniser::{Hear, PieceRecogniser};
use crate::transcript::{RecognisedWord, text_of};

/// Sound stops arriving while nothing plays or a device changes.
const LONGEST_DELAY: f64 = 1.0;
const LONGEST_PAUSE_IN_SENTENCE: f64 = 1.5;
/// Between the starts of two sentences.
const SHORTEST_STEP: f64 = 0.01;

/// One side of a meeting. Turns its sound into sentences that know when they were said.
pub struct MeetingTrack {
    speaker: Speaker,
    pieces: PieceRecogniser,
    start: f64,
    length: usize,
    /// Where the last sentence began.
    last_start: Option<f64>,
}

impl MeetingTrack {
    pub fn new(speaker: Speaker) -> Self {
        Self { speaker, pieces: PieceRecogniser::default(), start: 0.0, length: 0, last_start: None }
    }

    /// `time` is when the sound began, in seconds since the meeting started. Returns the sentences that are final now.
    pub fn add(&mut self, sound: &[f32], time: f64, hear: &mut Hear) -> Result<Vec<MeetingLine>, Failure> {
        let mut lines = Vec::new();
        let start = time - seconds(self.length);
        if start - self.start > LONGEST_DELAY {
            lines = self.finish(hear)?;
            self.pieces = PieceRecogniser::default();
            self.start = time;
            self.length = 0;
        } else {
            // Sound can arrive late, and then all at once, but never too early. So the earliest start is the right one.
            self.start = self.start.min(start);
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

    fn sentences(&mut self, words: &[RecognisedWord]) -> Vec<MeetingLine> {
        let sentences =
            words.chunk_by(|word, next| !word.ends_sentence() && next.start - word.end < LONGEST_PAUSE_IN_SENTENCE);
        let mut lines = Vec::new();
        for sentence in sentences {
            // An earlier start must not put a sentence before the ones that are already written, or at the same time: what the
            // user corrects is found again by its start.
            let earliest = self.last_start.map_or(0.0, |last| last + SHORTEST_STEP);
            let start = earliest.max(self.start + sentence[0].start);
            let end = start.max(self.start + sentence[sentence.len() - 1].end);
            self.last_start = Some(start);
            lines.push(MeetingLine { speaker: self.speaker, start, end, text: text_of(sentence) });
        }
        lines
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

    /// Every second of sound is one word.
    fn word_for_each_second(sound: &[f32]) -> Vec<RecognisedWord> {
        let words = (0..sound.len() / 16_000).map(|second| second as f64);
        words.map(|second| RecognisedWord::new("word", second + 0.1, second + 0.9)).collect()
    }

    #[test]
    fn follows_the_clock_when_too_much_sound_arrives() {
        let mut hear = |sound: &[f32]| Ok(word_for_each_second(sound));
        let mut track = MeetingTrack::new(Speaker::You);
        let three_seconds = vec![0.1; 48_000];
        assert!(track.add(&three_seconds, 0.0, &mut hear).unwrap().is_empty());
        // Only one second has passed, so the first three came late. That is no reason to cut a sentence in two.
        assert!(track.add(&three_seconds, 1.0, &mut hear).unwrap().is_empty());
        let lines = track.finish(&mut hear).unwrap();
        assert_eq!(lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), ["Word word word word word word"]);
        assert!((lines[0].end - 3.9).abs() < 0.001);
    }

    #[test]
    fn keeps_sentences_in_order_when_sound_comes_late() {
        let mut hear = |sound: &[f32]| {
            Ok(word_for_each_second(sound)
                .into_iter()
                .map(|word| RecognisedWord { text: "Yes.".into(), ..word })
                .collect())
        };
        let mut track = MeetingTrack::new(Speaker::Others);
        let second = vec![0.1; 16_000];
        // Everything from the fifth second on is held up, and arrives together six seconds later.
        let arrivals = (0..30).map(|index| if (5..11).contains(&index) { 10.0 } else { f64::from(index) });
        let mut lines: Vec<MeetingLine> =
            arrivals.flat_map(|time| track.add(&second, time, &mut hear).unwrap()).collect();
        lines.extend(track.finish(&mut hear).unwrap());
        assert!(lines.is_sorted_by(|line, next| line.start < next.start), "{lines:?}");
        assert_eq!(lines.len(), 30);
        assert!((lines[29].start - 29.1).abs() < 0.001, "{}", lines[29].start);
    }
}
