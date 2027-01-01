use std::mem;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use tom_core::piece_recogniser::PieceRecogniser;
use tom_core::speech_model::SpeechModel;
use tom_core::transcript::{RecognisedWord, text_of};
use tom_core::vocabulary::{Vocabulary, VocabularyStore};
use tom_core::{Failure, Language};

use crate::recogniser::{Recogniser, surviving};

/// Writes one dictation while it is still being spoken.
pub struct Transcriber {
    language: Language,
    vocabulary: Vocabulary,
    work: Sender<Work>,
    /// The words until now. A model that hangs keeps the recognition from ending, but not this from being read.
    written: Written,
}

type Written = Arc<Mutex<Vec<RecognisedWord>>>;

enum Work {
    Hear(Vec<f32>),
    /// Says when everything is recognised, or why it isn't.
    Finish(Sender<Option<Failure>>),
}

impl Transcriber {
    /// Loads the model at once. After a failure, called from another thread, nothing more is recognised. What was written
    /// until then stays.
    pub fn new(
        language: Language,
        model: Option<&'static SpeechModel>,
        on_failure: impl FnOnce() + Send + 'static,
    ) -> Self {
        // A damaged vocabulary must not stop a dictation. The window tells the user about it.
        let vocabulary = VocabularyStore::standard().load().unwrap_or_default();
        let (sender, work) = mpsc::channel();
        let written = Written::default();
        let recognition =
            Recognition { language, model, vocabulary: vocabulary.clone(), written: Arc::clone(&written) };
        thread::spawn(move || {
            if let Err(failure) = surviving(|| recognition.run(&work)) {
                on_failure();
                report(&failure, &work);
            }
        });
        Self { language, vocabulary, work: sender, written }
    }

    pub fn add(&self, sound: Vec<f32>) {
        drop(self.work.send(Work::Hear(sound)));
    }

    /// Waits until everything added so far is recognised. Returns the text, and the reason if some of it is missing.
    pub fn finish(self, limit: Duration) -> (String, Option<Failure>) {
        let (sender, end) = mpsc::channel();
        drop(self.work.send(Work::Finish(sender)));
        let took_too_long = |_| Some(Failure::new("The model took too long, so some or all of the text is missing."));
        let failure = end.recv_timeout(limit).unwrap_or_else(took_too_long);
        let words = mem::take(&mut *self.written.lock().unwrap_or_else(PoisonError::into_inner));
        (self.vocabulary.corrected(&self.language.readable(&text_of(&words))), failure)
    }
}

struct Recognition {
    language: Language,
    model: Option<&'static SpeechModel>,
    vocabulary: Vocabulary,
    written: Written,
}

impl Recognition {
    fn run(&self, work: &Receiver<Work>) -> Result<(), Failure> {
        let missing = || Failure(format!("Download a model for {} in Tom first.", self.language.name()));
        let mut recogniser = Recogniser::new(self.model.ok_or_else(missing)?, &self.vocabulary)?;
        let mut hear = |sound: &[f32]| recogniser.words(sound);
        let mut pieces = PieceRecogniser::default();
        for work in work {
            match work {
                Work::Hear(sound) => self.write(pieces.add(&sound, &mut hear)?),
                Work::Finish(end) => {
                    let last = pieces.finish(&mut hear);
                    let failure = last.map(|words| self.write(words)).err();
                    drop(end.send(failure));
                }
            }
        }
        Ok(())
    }

    fn write(&self, words: Vec<RecognisedWord>) {
        self.written.lock().unwrap_or_else(PoisonError::into_inner).extend(words);
    }
}

/// Answers whoever waits for the end.
fn report(failure: &Failure, work: &Receiver<Work>) {
    for work in work {
        if let Work::Finish(end) = work {
            drop(end.send(Some(failure.clone())));
        }
    }
}
