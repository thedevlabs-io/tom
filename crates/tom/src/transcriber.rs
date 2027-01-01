use std::mem;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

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
    sound: Sender<Vec<f32>>,
    progress: Receiver<Progress>,
    /// The words until now. They stay when the model fails.
    written: Written,
}

type Written = Arc<Mutex<Vec<RecognisedWord>>>;

enum Progress {
    /// The model has done a part of its work.
    Working,
    /// Everything is recognised, or there is a reason why it isn't.
    Finished(Option<Failure>),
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
        let (sound, new_sound) = mpsc::channel();
        let (report, progress) = mpsc::channel();
        let written = Written::default();
        let recognition = Recognition {
            language,
            model,
            vocabulary: vocabulary.clone(),
            written: Arc::clone(&written),
            report: report.clone(),
        };
        thread::spawn(move || {
            let failure = surviving(|| recognition.run(&new_sound)).err();
            if failure.is_some() {
                on_failure();
            }
            drop(report.send(Progress::Finished(failure)));
        });
        Self { language, vocabulary, sound, progress, written }
    }

    pub fn add(&self, sound: Vec<f32>) {
        drop(self.sound.send(sound));
    }

    /// Waits until everything added so far is recognised, and calls back while the model makes progress. Returns the text, and
    /// the reason if some of it is missing.
    pub fn finish(self, on_progress: impl Fn()) -> (String, Option<Failure>) {
        drop(self.sound);
        let mut failure = None;
        for progress in self.progress {
            match progress {
                Progress::Working => on_progress(),
                Progress::Finished(reason) => failure = reason,
            }
        }
        let words = mem::take(&mut *self.written.lock().unwrap_or_else(PoisonError::into_inner));
        (self.vocabulary.corrected(&self.language.readable(&text_of(&words))), failure)
    }
}

struct Recognition {
    language: Language,
    model: Option<&'static SpeechModel>,
    vocabulary: Vocabulary,
    written: Written,
    report: Sender<Progress>,
}

impl Recognition {
    /// Ends when the other side of `new_sound` is dropped.
    fn run(&self, new_sound: &Receiver<Vec<f32>>) -> Result<(), Failure> {
        let missing = || Failure(format!("Download a model for {} in Tom first.", self.language.name()));
        let mut recogniser = Recogniser::new(self.model.ok_or_else(missing)?, &self.vocabulary)?;
        let mut hear = |sound: &[f32]| recogniser.words(sound, &|| drop(self.report.send(Progress::Working)));
        let mut pieces = PieceRecogniser::default();
        for sound in new_sound {
            self.write(pieces.add(&sound, &mut hear)?);
        }
        self.write(pieces.finish(&mut hear)?);
        Ok(())
    }

    fn write(&self, words: Vec<RecognisedWord>) {
        self.written.lock().unwrap_or_else(PoisonError::into_inner).extend(words);
    }
}
