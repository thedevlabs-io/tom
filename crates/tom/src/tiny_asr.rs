use std::env;
use std::sync::Arc;

use tinyasr::{Models, Transcription, Word};
use tom_core::piece_cutter::seconds;
use tom_core::speech_model::SpeechModel;
use tom_core::transcript::RecognisedWord;
use tom_core::vocabulary::Vocabulary;
use tom_core::{Failure, Language, resources};

use crate::hints;

const CAREFUL_SEARCH: usize = 4;
const SIMPLE_SEARCH: usize = 1;
const SUSPICIOUS_GAP: f64 = 3.0;
/// How much the hints count among the texts that TinyASR can take words from. There are no others.
const WEIGHT: f32 = 2.0;

/// TinyASR takes its delay from this variable, and from nowhere else.
const DELAY: &str = "TINYASR_LAG";
/// TinyASR writes a word after it has heard it, and takes 0.32 s for this in every language. In Tamil it is less: with this
/// number, half of the words begin within 0.07 s of their time, and not 0.2 s too early. It was measured with 21 videos of one
/// speaker in Tanglish and 14 recordings of others in Tamil, which wanted 0.14 and 0.18.
const DELAY_OF_TAMIL: &str = "0.16";

/// Only at the start of a process, before it has other threads.
pub fn use_delay_of(language: Language) {
    if language == Language::Tanglish {
        // SAFETY: no other thread reads or changes the variables meanwhile. On Windows, the system takes care of that itself.
        unsafe { env::set_var(DELAY, DELAY_OF_TAMIL) };
    }
}

/// TinyASR with one model loaded. It runs on one thread. Four would write a short dictation up to 0.06 s sooner, but would
/// use 30 MB more for a long one.
#[derive(Clone)]
pub struct TinyAsr {
    models: Arc<Models>,
    language: Language,
    hints: String,
}

impl TinyAsr {
    pub fn new(model: &SpeechModel, vocabulary: &Vocabulary) -> Result<Self, Failure> {
        let models = Models::load_file(model.file(), resources::folder().join("silero_vad.onnx"))
            .map_err(|reason| Failure(format!("The {} model didn’t load: {reason}", model.language.name())))?;
        let hints = hints::hints(model.language, vocabulary);
        Ok(Self { models: Arc::new(models), language: model.language, hints })
    }

    /// The careful search is more accurate, but it sometimes skips clear speech. A long gap between its words may be a
    /// pause or skipped speech, so the simple one then gets a try.
    pub fn words(&self, samples: &[f32]) -> Result<Vec<RecognisedWord>, Failure> {
        let careful = self.search(samples, CAREFUL_SEARCH)?;
        if longest_gap(&careful, seconds(samples.len())) < SUSPICIOUS_GAP && !careful.is_empty() {
            return Ok(careful);
        }
        let simple = self.search(samples, SIMPLE_SEARCH)?;
        Ok(if simple.len() > careful.len() { simple } else { careful })
    }

    fn search(&self, samples: &[f32], beam: usize) -> Result<Vec<RecognisedWord>, Failure> {
        let mut recording = Transcription::new(&self.models, self.language.code(), beam)
            .map_err(|reason| Failure(format!("TinyASR couldn’t start: {reason}")))?;
        if !self.hints.is_empty() {
            recording.set_context(&[(&self.hints, WEIGHT)], hints::lean(self.language));
        }
        recording.push(samples);
        recording.finish();
        Ok(recording.flatten().map(recognised).collect())
    }
}

fn recognised(word: Word) -> RecognisedWord {
    // TinyASR knows times to a hundredth of a second. What comes after that is noise.
    let rounded = |time: f32| (f64::from(time) * 100.0).round() / 100.0;
    RecognisedWord { text: word.text, start: rounded(word.start), end: rounded(word.end), join: word.join }
}

fn longest_gap(words: &[RecognisedWord], duration: f64) -> f64 {
    let ends = std::iter::once(0.0).chain(words.iter().map(|word| word.end));
    let next_starts = words.iter().map(|word| word.start).chain(std::iter::once(duration));
    ends.zip(next_starts).map(|(end, next_start)| next_start - end).fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A newer copy of TinyASR may take it from somewhere else, and nobody would notice that Tamil words come too early again.
    #[test]
    fn sets_the_variable_that_tinyasr_reads() {
        let source = include_str!("../../../third-party/tinyasr/src/text.rs");
        assert!(source.contains(&format!("env::var(\"{DELAY}\")")));
    }
}
