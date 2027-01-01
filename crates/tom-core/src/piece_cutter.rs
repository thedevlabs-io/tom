//! Decides where to cut a long recording. TinyASR's memory use grows with the length of what it is given.

use std::ops::Range;

use crate::transcript::{Ending, RecognisedWord};

pub const SAMPLE_RATE: usize = 16_000;
pub const LONGEST_PIECE: usize = 10 * SAMPLE_RATE;

/// Cutting off less than this would mean hearing the rest of the piece again too often.
const SHORTEST_PIECE: usize = 3 * SAMPLE_RATE;
const SHORTEST_PIECE_INSIDE_SENTENCE: usize = 6 * SAMPLE_RATE;
const PAUSE: usize = SAMPLE_RATE / 5;
const STEP: usize = SAMPLE_RATE / 20;

pub fn seconds(samples: usize) -> f64 {
    samples as f64 / SAMPLE_RATE as f64
}

pub struct Cut {
    /// How many samples come before the cut.
    pub length: usize,
    pub ending: Ending,
}

/// Cuts a piece of the longest length after its last whole sentence, so that the recogniser gets each sentence in one go.
/// Without a whole sentence, it cuts at the quietest moment near the end.
pub fn cut(piece: &[f32], words: &[RecognisedWord]) -> Cut {
    if let Some(gap) = last_gap_between_sentences(words) {
        return Cut { length: quietest_moment(piece, gap), ending: Ending::default() };
    }
    let length = quietest_moment(piece, SHORTEST_PIECE_INSIDE_SENTENCE..LONGEST_PIECE);
    let words_before = words.iter().take_while(|word| sample_at(word.start) < length).count();
    let is_inside_sentence = words[..words_before].last().is_some_and(|word| !word.ends_sentence());
    Cut {
        length,
        ending: Ending { is_inside_sentence, next_word: words.get(words_before).map(|word| word.text.clone()) },
    }
}

fn last_gap_between_sentences(words: &[RecognisedWord]) -> Option<Range<usize>> {
    words
        .windows(2)
        .filter(|pair| pair[0].ends_sentence())
        .map(|pair| sample_at(pair[0].end).max(SHORTEST_PIECE)..sample_at(pair[1].start))
        .rfind(|gap| gap.end >= gap.start + PAUSE)
}

pub(crate) fn quietest_moment(piece: &[f32], range: Range<usize>) -> usize {
    let quietest = (range.start..=range.end - PAUSE)
        .step_by(STEP)
        .min_by(|&first, &second| loudness(piece, first).total_cmp(&loudness(piece, second)));
    quietest.unwrap_or(range.start) + PAUSE / 2
}

fn loudness(piece: &[f32], start: usize) -> f32 {
    piece[start..start + PAUSE].iter().map(|sample| sample * sample).sum()
}

fn sample_at(seconds: f64) -> usize {
    ((seconds * SAMPLE_RATE as f64).max(0.0) as usize).min(LONGEST_PIECE)
}
