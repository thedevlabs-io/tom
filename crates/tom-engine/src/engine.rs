use std::ops::Range;

use tom_core::Failure;
use tom_core::engine_pipe::EngineStart;
use tom_core::piece_cutter::{SAMPLE_RATE, seconds};
use tom_core::transcript::{GAP, RecognisedWord, says_more};
use tom_core::{missed_speech, word_times};
use transcribe_cpp::{Error, Feature, Model, RunOptions, Segment, Session, Transcript, VadOptions, VadSession, Word};

const SHORTEST_PART: usize = 2 * SAMPLE_RATE;

/// transcribe.cpp with one model loaded.
pub struct Engine {
    session: Session,
    voice_detector: VadSession,
    options: RunOptions,
    on_run: fn(),
}

impl Engine {
    /// `on_run` is called each time that the model has run.
    pub fn new(start: &EngineStart, on_run: fn()) -> Result<Self, Failure> {
        transcribe_cpp::disable_logging();
        transcribe_cpp::init_backends_default().map_err(failure)?;
        let model = Model::load(&start.model).map_err(failure)?;
        let mut options = RunOptions { language: Some(start.language.code().to_owned()), ..RunOptions::default() };
        if model.supports(Feature::Vocabulary) {
            options.vocabulary.clone_from(&start.vocabulary);
        }
        let voice_detector =
            Model::load(&start.voice_detector).and_then(|model| model.vad_session()).map_err(failure)?;
        let mut engine = Self { session: model.session().map_err(failure)?, voice_detector, options, on_run };
        if start.warms_up {
            engine.listen(&vec![0.0; SAMPLE_RATE])?;
        }
        Ok(engine)
    }

    pub fn words(&mut self, samples: &[f32]) -> Result<Vec<RecognisedWord>, Failure> {
        // These models write invented sentences when nobody speaks.
        let speech = self.find_speech(samples)?;
        let (Some(first), Some(last)) = (speech.first(), speech.last()) else { return Ok(Vec::new()) };
        let whole = self.listen(samples)?.map(|heard| heard_words(&heard, &speech));
        if let Some(whole) = &whole
            && !missed_speech::is_likely(whole, &speech)
        {
            return Ok(whole.clone());
        }

        // The model skipped a sentence, or repeated itself until it ran out of room. Half of the sound often helps.
        if samples.len() < 2 * SHORTEST_PART {
            return Ok(whole.unwrap_or_else(|| vec![RecognisedWord::new(GAP, first.start, last.end)]));
        }
        let halves = self.words_in_halves(samples, pause_near(samples.len() / 2, &speech))?;
        Ok(whole.filter(|whole| !says_more(&halves, whole)).unwrap_or(halves))
    }

    fn words_in_halves(&mut self, samples: &[f32], middle: usize) -> Result<Vec<RecognisedWord>, Failure> {
        let mut words = self.words(&samples[..middle])?;
        let second_half = self.words(&samples[middle..])?;
        words.extend(second_half.iter().map(|word| word.moved(seconds(middle))));
        Ok(words)
    }

    /// When somebody speaks, in seconds.
    fn find_speech(&mut self, samples: &[f32]) -> Result<Vec<Range<f64>>, Failure> {
        if samples.is_empty() {
            return Ok(Vec::new());
        }
        let found = self.voice_detector.run(samples, &VadOptions::default()).map_err(failure)?;
        let time = |sample: i64| sample as f64 / SAMPLE_RATE as f64;
        Ok(found.segments.iter().map(|segment| time(segment.start_sample)..time(segment.end_sample)).collect())
    }

    /// Returns nothing if the model didn't come to an end.
    fn listen(&mut self, samples: &[f32]) -> Result<Option<Transcript>, Failure> {
        let heard = self.session.run(samples, &self.options);
        (self.on_run)();
        match heard {
            Ok(heard) => Ok(Some(heard)),
            Err(Error::OutputTruncated { .. } | Error::OutputRepetition { .. }) => Ok(None),
            Err(error) => Err(failure(error)),
        }
    }
}

fn heard_words(heard: &Transcript, speech: &[Range<f64>]) -> Vec<RecognisedWord> {
    if heard.words.is_empty() {
        return heard.segments.iter().flat_map(|segment| words_in_segment(segment, speech)).collect();
    }
    heard.words.iter().map(recognised).collect()
}

fn recognised(word: &Word) -> RecognisedWord {
    RecognisedWord::new(word.text.trim(), time(word.t0_ms), time(word.t1_ms))
}

/// Whisper only times whole sentences, and lets them last until the next one.
fn words_in_segment(segment: &Segment, speech: &[Range<f64>]) -> Vec<RecognisedWord> {
    let words: Vec<&str> = segment.text.split_whitespace().collect();
    word_times::spread(&words, time(segment.t0_ms)..time(segment.t1_ms), speech)
}

fn time(milliseconds: i64) -> f64 {
    milliseconds as f64 / 1000.0
}

/// The sample in a pause between words, or `middle` if there is none near it.
fn pause_near(middle: usize, speech: &[Range<f64>]) -> usize {
    let centre = |pair: &[Range<f64>]| (f64::midpoint(pair[0].end, pair[1].start) * SAMPLE_RATE as f64) as usize;
    let near = speech.windows(2).map(centre).filter(|pause| pause.abs_diff(middle) < middle / 2);
    near.min_by_key(|pause| pause.abs_diff(middle)).unwrap_or(middle)
}

#[expect(clippy::needless_pass_by_value, reason = "map_err passes it like this")]
fn failure(error: Error) -> Failure {
    Failure(error.to_string())
}
