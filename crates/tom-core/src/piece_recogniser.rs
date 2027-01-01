use crate::failure::Failure;
use crate::piece_cutter::{self, LONGEST_PIECE, seconds};
use crate::transcript::{RecognisedWord, SentenceJoiner, says_more};

/// Turns sound into words.
pub type Hear<'a> = dyn FnMut(&[f32]) -> Result<Vec<RecognisedWord>, Failure> + 'a;

/// Recognises sound while it is still arriving, a piece at a time.
#[derive(Default)]
pub struct PieceRecogniser {
    waiting_sound: Vec<f32>,
    finished_length: usize,
    joiner: SentenceJoiner,
    /// What the first hearing of the last cut piece found after the cut.
    words_after_cut: Vec<RecognisedWord>,
    /// Words of the last piece that only its first hearing found. Its times are rough, so some may come again after the cut.
    uncertain_words: Vec<RecognisedWord>,
}

impl PieceRecogniser {
    /// Returns the words that are final now, timed from the first sound.
    pub fn add(&mut self, sound: &[f32], hear: &mut Hear) -> Result<Vec<RecognisedWord>, Failure> {
        self.waiting_sound.extend_from_slice(sound);
        let mut words = Vec::new();
        while self.waiting_sound.len() > LONGEST_PIECE {
            words.extend(self.recognise_first_piece(hear)?);
        }
        Ok(words)
    }

    pub fn finish(&mut self, hear: &mut Hear) -> Result<Vec<RecognisedWord>, Failure> {
        // A short, quiet ending can go unnoticed on its own, although it was heard together with what came before.
        let again = hear(&self.waiting_sound)?;
        let heard = self.without_repetition(again);
        let words = self.joiner.tidy(if heard.is_empty() { &self.words_after_cut } else { &heard }, None);
        self.waiting_sound = Vec::new();
        Ok(self.timed(&words))
    }

    /// Hears the piece twice: first to find where to cut it, then only the part before the cut. The times that TinyASR
    /// gives are too rough to say which words belong to that part, so they only count when the second hearing missed some.
    fn recognise_first_piece(&mut self, hear: &mut Hear) -> Result<Vec<RecognisedWord>, Failure> {
        let heard = hear(&self.waiting_sound[..LONGEST_PIECE])?;
        let cut = piece_cutter::cut(&self.waiting_sound[..LONGEST_PIECE], &heard);
        let cut_time = seconds(cut.length);
        self.words_after_cut =
            heard.iter().filter(|word| word.start >= cut_time).map(|word| word.moved(-cut_time)).collect();
        let again = hear(&self.waiting_sound[..cut.length])?;
        let known: Vec<RecognisedWord> = heard.iter().filter(|word| word.end <= cut_time).cloned().collect();
        let is_uncertain = says_more(&known, &again);
        let before = self.without_repetition(if is_uncertain { known } else { again });
        if is_uncertain {
            self.uncertain_words.clone_from(&before);
        }
        // Some models only guess their times. With as many words before the cut as in the whole piece, none came after it.
        if before.len() >= heard.len() {
            self.words_after_cut = Vec::new();
        }
        let tidied = self.joiner.tidy(&before, Some(&cut.ending));
        let words = self.timed(&tidied);
        self.waiting_sound.drain(..cut.length);
        self.finished_length += cut.length;
        Ok(words)
    }

    fn without_repetition(&mut self, words: Vec<RecognisedWord>) -> Vec<RecognisedWord> {
        let last: Vec<String> = std::mem::take(&mut self.uncertain_words).iter().map(RecognisedWord::letters).collect();
        let next: Vec<String> = words.iter().map(RecognisedWord::letters).collect();
        let count = (2..=last.len().min(next.len())).rev().find(|&count| last[last.len() - count..] == next[..count]);
        words.into_iter().skip(count.unwrap_or(0)).collect()
    }

    fn timed(&self, words: &[RecognisedWord]) -> Vec<RecognisedWord> {
        let start = seconds(self.finished_length);
        words.iter().map(|word| word.moved(start)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcript::text_of;

    const TOO_LONG: usize = LONGEST_PIECE + 1;

    fn spoken(text: &str, step: f64, length: f64) -> Vec<RecognisedWord> {
        let word =
            |(index, word): (usize, &str)| RecognisedWord::new(word, index as f64 * step, index as f64 * step + length);
        text.split_whitespace().enumerate().map(word).collect()
    }

    #[test]
    fn keeps_a_quiet_ending_that_was_heard_before() {
        let words = [("We", 1.0, 6.0), ("stop", 6.2, 7.0), ("here.", 9.6, 9.9)]
            .map(|(text, start, end)| RecognisedWord::new(text, start, end));
        let mut hear = |sound: &[f32]| {
            let is_heard = sound.len() > 5 * 16_000;
            Ok(words.iter().filter(|word| is_heard && word.start < seconds(sound.len())).cloned().collect())
        };
        let mut pieces = PieceRecogniser::default();
        let mut all = pieces.add(&vec![0.1; TOO_LONG], &mut hear).unwrap();
        all.extend(pieces.finish(&mut hear).unwrap());
        assert_eq!(text_of(&all), "We stop here.");
    }

    #[test]
    fn keeps_a_sentence_that_the_second_hearing_missed() {
        let words = spoken("The tests are done. Now we can merge it", 1.0, 0.8);
        let mut hear = |sound: &[f32]| {
            Ok(match sound.len() {
                LONGEST_PIECE => words.clone(),
                length if length > 5 * 16_000 => words[..2].to_vec(),
                _ => Vec::new(),
            })
        };
        let first = PieceRecogniser::default().add(&vec![0.1; TOO_LONG], &mut hear).unwrap();
        assert!(text_of(&first).starts_with("The tests are done."));
    }

    /// Whisper guesses the times, and had put words before the cut that came after it.
    #[test]
    fn writes_nothing_twice_after_a_missed_sentence() {
        let mut hearings =
            ["It works provided that the base", "It works", "provided that the base station has dual radios."]
                .map(|text| spoken(text, 0.6, 0.5))
                .into_iter();
        let mut hear = |_: &[f32]| Ok(hearings.next().unwrap());
        let mut pieces = PieceRecogniser::default();
        let mut all = pieces.add(&vec![0.1; TOO_LONG], &mut hear).unwrap();
        all.extend(pieces.finish(&mut hear).unwrap());
        assert_eq!(text_of(&all), "It works provided that the base station has dual radios.");
    }

    #[test]
    fn times_every_word_from_the_first_sound_and_hears_all_of_it() {
        let mut longest = 0;
        let mut hear = |sound: &[f32]| {
            longest = longest.max(sound.len());
            Ok((0..sound.len())
                .step_by(16_000)
                .map(|at| RecognisedWord::new("Word.", seconds(at) + 0.1, seconds(at) + 0.5))
                .collect())
        };
        let mut pieces = PieceRecogniser::default();
        let mut words = Vec::new();
        for _ in 0..500 {
            words.extend(pieces.add(&[0.1; 800], &mut hear).unwrap());
        }
        words.extend(pieces.finish(&mut hear).unwrap());
        assert!(longest <= LONGEST_PIECE);
        assert!(words.is_sorted_by(|first, second| first.start <= second.start));
        assert!((24..=31).contains(&words.len()));
        assert!(words.last().unwrap().start > 23.0);
    }
}
