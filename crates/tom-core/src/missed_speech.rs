//! Notices when a model left out something that was said. Some skip a whole sentence without reporting an error.

use std::ops::Range;

use crate::transcript::RecognisedWord;

/// So many seconds of speech without a word, which is almost never a pause.
const LONGEST_GAP: f64 = 1.5;
/// In a second of speech. Even slow speakers say about two.
const FEWEST_WORDS: f64 = 1.3;
/// A single slow word can take this long.
const SHORTEST_SPEECH: f64 = 2.0;

/// `speech` is when somebody speaks, in seconds.
pub fn is_likely(words: &[RecognisedWord], speech: &[Range<f64>]) -> bool {
    let duration = length(speech, 0.0, f64::INFINITY);
    if duration >= SHORTEST_SPEECH && (words.len() as f64) < FEWEST_WORDS * duration {
        return true;
    }
    let ends = std::iter::once(0.0).chain(words.iter().map(|word| word.end));
    let next_starts = words.iter().map(|word| word.start).chain(std::iter::once(f64::INFINITY));
    ends.zip(next_starts).any(|(end, next_start)| length(speech, end, next_start) >= LONGEST_GAP)
}

fn length(speech: &[Range<f64>], start: f64, end: f64) -> f64 {
    speech.iter().map(|part| (part.end.min(end) - part.start.max(start)).max(0.0)).sum()
}
