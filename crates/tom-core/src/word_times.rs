//! Times for words of a model that only says when a sentence starts and ends.

use std::ops::Range;

use crate::transcript::RecognisedWord;

/// Shares the time by the length of the words. Nobody speaks in a pause, so only the time with a voice counts.
pub fn spread(words: &[&str], sentence: Range<f64>, speech: &[Range<f64>]) -> Vec<RecognisedWord> {
    let mut voice: Vec<Range<f64>> = speech
        .iter()
        .map(|part| part.start.max(sentence.start)..part.end.min(sentence.end))
        .filter(|part| part.end > part.start)
        .collect();
    if voice.is_empty() {
        voice.push(sentence);
    }
    let duration: f64 = voice.iter().map(|part| part.end - part.start).sum();
    let length: usize = words.iter().map(|word| word.chars().count()).sum();
    let mut position = 0;
    let mut time = |letters: usize, is_end: bool| {
        position += letters;
        moment(duration * position as f64 / length as f64, &voice, is_end)
    };
    words
        .iter()
        .map(|word| {
            let start = time(0, false);
            RecognisedWord::new(*word, start, time(word.chars().count(), true))
        })
        .collect()
}

/// When this much of the speech is over. At a pause, a word ends before it and the next one starts after it.
fn moment(time: f64, voice: &[Range<f64>], is_end: bool) -> f64 {
    let mut left = time;
    for part in voice {
        let duration = part.end - part.start;
        if left < duration || (is_end && left <= duration + 1e-9) {
            return part.start + left.min(duration);
        }
        left -= duration;
    }
    voice.last().map_or(time, |part| part.end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::missed_speech;

    #[test]
    fn gives_words_no_time_in_a_pause() {
        let words = spread(&["one", "two", "six"], 0.0..10.0, &[0.0..2.0, 5.0..6.0]);
        assert_eq!(
            words.iter().map(|word| (word.start, word.end)).collect::<Vec<_>>(),
            [(0.0, 1.0), (1.0, 2.0), (5.0, 6.0)]
        );
        // The sentence ends before the second voice, which is someone else.
        let words = spread(&["one", "two"], 0.0..4.0, &[1.0..3.0, 5.0..6.0]);
        assert_eq!(words.iter().map(|word| word.start).collect::<Vec<_>>(), [1.0, 2.0]);
        assert_eq!(spread(&["one", "two"], 2.0..4.0, &[]).iter().map(|word| word.end).collect::<Vec<_>>(), [3.0, 4.0]);
    }

    /// What the models did in real recordings.
    #[test]
    fn notices_what_a_model_left_out() {
        let cases: [(usize, Range<f64>, &[Range<f64>], bool); 7] = [
            // A sentence of 4 s is missing at the end, and another at the start.
            (6, 0.0..3.3, &[0.1..3.8, 5.7..9.4], true),
            (12, 4.2..8.8, &[0.3..3.0, 4.2..8.8], true),
            // Whisper says that three words took all of 10 s.
            (3, 0.0..10.0, &[0.1..2.0, 3.6..7.1, 7.2..9.7], true),
            (0, 0.0..0.0, &[1.0..4.0], true),
            (33, 0.8..9.3, &[0.8..6.8, 6.9..9.3], false),
            (1, 0.5..1.9, &[0.5..1.9], false),
            (6, 0.1..3.0, &[0.1..3.2, 3.9..4.6], false),
        ];
        for (count, time, speech, is_missing) in cases {
            let heard = spread(&vec!["word"; count], time, speech);
            assert_eq!(missed_speech::is_likely(&heard, speech), is_missing, "{count} words in {speech:?}");
        }
    }
}
