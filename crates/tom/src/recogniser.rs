use tom_core::Failure;
use tom_core::engine_process::EngineProcess;
use tom_core::speech_model::{Engine, SpeechModel};
use tom_core::transcript::RecognisedWord;
use tom_core::vocabulary::Vocabulary;
use tom_core::volume;

use crate::tiny_asr::TinyAsr;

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

    pub fn words(&mut self, samples: &[f32]) -> Result<Vec<RecognisedWord>, Failure> {
        let samples = volume::raised(samples);
        match self {
            Self::TinyAsr(engine) => engine.words(&samples),
            Self::Transcribe(engine) => engine.words(&samples),
        }
    }
}
