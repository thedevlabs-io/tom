use std::panic::{self, AssertUnwindSafe};

use tom_core::Failure;
use tom_core::engine_process::EngineProcess;
use tom_core::speech_model::{Engine, SpeechModel};
use tom_core::transcript::RecognisedWord;
use tom_core::vocabulary::Vocabulary;
use tom_core::volume;

use crate::tiny_asr::TinyAsr;

/// So many pieces in a row that couldn't be written mean that the model doesn't work at all. A passage that is too difficult can fail
/// eight times: both sides of a meeting may have heard it, and the parts of a piece are heard again.
pub const MOST_FAILURES: usize = 12;

/// An engine that crashes must not take the text with it that was written until then.
pub fn surviving<T>(work: impl FnOnce() -> Result<T, Failure>) -> Result<T, Failure> {
    let crashed = |_| Err(Failure::new("The model stopped unexpectedly, so some or all of the text is missing."));
    panic::catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(crashed)
}

/// Turns sound into words, with the model that the user chose for the language.
pub enum Recogniser {
    TinyAsr(Box<TinyAsr>),
    Transcribe(EngineProcess),
}

impl Recogniser {
    pub fn new(model: &SpeechModel, vocabulary: &Vocabulary) -> Result<Self, Failure> {
        Ok(match model.engine {
            Engine::TinyAsr => Self::TinyAsr(Box::new(TinyAsr::new(model, vocabulary)?)),
            Engine::Transcribe => Self::Transcribe(EngineProcess::new(model, vocabulary)?),
        })
    }

    /// One more with the same model in memory, to hear several things at once. The bigger models have none: a single one uses the
    /// whole graphics processor.
    pub fn another(&self) -> Option<Self> {
        match self {
            Self::TinyAsr(engine) => Some(Self::TinyAsr(engine.clone())),
            Self::Transcribe(_) => None,
        }
    }

    /// Calls back each time that the model has done a part of the work. After a failure, it can still be used for other sound.
    pub fn words(&mut self, samples: &[f32], on_progress: &dyn Fn()) -> Result<Vec<RecognisedWord>, Failure> {
        let samples = volume::raised(samples);
        match self {
            Self::TinyAsr(engine) => surviving(|| engine.words(&samples)).inspect(|_| on_progress()),
            // It says so itself after every run. Sound without speech never reaches the model, so it doesn't show that it works.
            Self::Transcribe(engine) => engine.words(&samples, on_progress),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_an_engine_that_crashes() {
        assert_eq!(surviving(|| Ok(1)), Ok(1));
        assert_eq!(surviving(|| Err::<(), _>(Failure::new("No."))), Err(Failure::new("No.")));
        let crashed = surviving(|| Vec::<i32>::new().first().map(|_| ()).ok_or_else(|| panic!("a bug in the engine")));
        assert!(crashed.is_err_and(|failure| failure.0.contains("unexpectedly")));
    }
}
