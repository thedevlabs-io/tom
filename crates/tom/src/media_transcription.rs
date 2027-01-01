//! Writes down what is said in a video or another recording, with the time of every word.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use tom_core::piece_cutter::seconds;
use tom_core::piece_recogniser::PieceRecogniser;
use tom_core::section_cutter::{Section, SectionCutter};
use tom_core::speech_model::SpeechModel;
use tom_core::transcript::RecognisedWord;
use tom_core::transcription::{Transcription, models, rounded, sentences};
use tom_core::vocabulary::{Vocabulary, VocabularyStore};
use tom_core::{Failure, Language, process, storage};

use crate::media_file::MediaFile;
use crate::recogniser::{MOST_FAILURES, Recogniser};

/// Each one needs its own memory and a core of the processor, so more of them would slow down everything else.
const MOST_AT_ONCE: usize = 4;

/// What to print.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Text,
    /// Every sentence with its start and end.
    Times,
    /// All of it, with the times of the words, and before that a line for every percent that is done.
    JsonWithProgress,
    Json,
}

impl Output {
    pub fn with_name(name: Option<&str>) -> Option<Self> {
        match name {
            None => Some(Self::Text),
            Some("--times") => Some(Self::Times),
            Some("--json") => Some(Self::Json),
            Some("--json-with-progress") => Some(Self::JsonWithProgress),
            Some(_) => None,
        }
    }
}

/// Without a model, it takes the best one on this computer.
pub fn run(file: &Path, language: Language, model: Option<&'static SpeechModel>, output: Output) -> ExitCode {
    match write_down(file, language, model, output) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("{failure}");
            ExitCode::FAILURE
        }
    }
}

fn write_down(
    file: &Path,
    language: Language,
    model: Option<&'static SpeechModel>,
    output: Output,
) -> Result<(), Failure> {
    let model = model.or_else(|| models(language, output != Output::Text).first().copied());
    let model = model.filter(|model| model.is_installed()).ok_or_else(|| {
        let name = model.map_or_else(|| format!("a model for {}", language.name()), |model| model.name.to_owned());
        Failure(format!("Download {name} in Tom first."))
    })?;
    let media = MediaFile::open(file)?;
    if output == Output::JsonWithProgress {
        end_with_agent();
    }
    let _turn = take_turn()?;
    let on_progress = |percent: u8| {
        if output == Output::JsonWithProgress {
            drop(writeln!(io::stdout(), "{percent}"));
        }
    };
    let transcription = transcribe(media, model, &on_progress)?;
    let text = match output {
        Output::Text | Output::Times => transcription.text(output == Output::Times),
        Output::Json | Output::JsonWithProgress => transcription.json()?,
    };
    io::stdout().write_all(text.as_bytes())?;
    if let Some(problem) = transcription.problem {
        eprintln!("Some of it is missing. {problem}");
    }
    Ok(())
}

/// The connection of the agent holds the other end of the input, which closes when that process ends, whatever the reason.
fn end_with_agent() {
    thread::spawn(|| {
        drop(io::stdin().read_to_end(&mut Vec::new()));
        process::end_at_once();
    });
}

/// Several agents may want something at the same time, and one recording already keeps the computer busy. The turn ends with the
/// file.
fn take_turn() -> Result<File, Failure> {
    storage::create_folder(&storage::folder())?;
    let turn = lock()?;
    turn.lock()?;
    Ok(turn)
}

fn lock() -> io::Result<File> {
    storage::open_lock(&storage::folder().join("transcription.lock"))
}

/// Whether a recording is being written down right now, by whoever has asked for it.
pub fn is_any_running() -> bool {
    lock().is_ok_and(|turn| turn.try_lock().is_err())
}

fn transcribe(
    mut media: MediaFile,
    model: &SpeechModel,
    on_progress: &(dyn Fn(u8) + Sync),
) -> Result<Transcription, Failure> {
    // A damaged vocabulary must not stop it. The window tells the user about it.
    let vocabulary = VocabularyStore::standard().load().unwrap_or_default();
    let recognisers = recognisers(model, &vocabulary)?;
    let notes = Notes::new(media.duration(), on_progress);
    thread::scope(|scope| {
        let (sections, waiting) = mpsc::sync_channel(1);
        let waiting = Arc::new(Mutex::new(waiting));
        for recogniser in recognisers {
            let (waiting, notes) = (Arc::clone(&waiting), &notes);
            scope.spawn(move || write_sections(&waiting, recogniser, notes));
        }
        // Only those who write have it now. If all of them crash, nobody waits for them.
        drop(waiting);
        read_sections(&mut media, sections, &notes);
    });
    let Notes { written, .. } = notes;
    let Written { sections, problem, is_hopeless, .. } = written.into_inner().unwrap_or_else(PoisonError::into_inner);
    if let Some(problem) = problem.clone().filter(|_| is_hopeless || media.length() == 0.0) {
        return Err(problem);
    }
    let words: Vec<RecognisedWord> = sections.into_values().flatten().collect();
    Ok(Transcription {
        language: model.language,
        model: model.id.to_owned(),
        duration: rounded(media.length()),
        problem: problem.map(|failure| failure.0),
        sentences: sentences(&words, model.language, &vocabulary),
    })
}

/// The bigger models use the whole graphics processor, so a second one wouldn't make it faster.
fn recognisers(model: &SpeechModel, vocabulary: &Vocabulary) -> Result<Vec<Recogniser>, Failure> {
    let first = Recogniser::new(model, vocabulary)?;
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let others: Vec<Recogniser> = (1..(cores / 2).min(MOST_AT_ONCE)).filter_map(|_| first.another()).collect();
    Ok(std::iter::once(first).chain(others).collect())
}

/// What is written until now, by everybody who works on it.
struct Notes<'a> {
    duration: Option<f64>,
    on_progress: &'a (dyn Fn(u8) + Sync),
    written: Mutex<Written>,
}

#[derive(Default)]
struct Written {
    /// By their number, because a later one can be ready first.
    sections: BTreeMap<usize, Vec<RecognisedWord>>,
    /// In seconds of sound.
    done: f64,
    percent: u8,
    /// How many pieces in a row couldn't be written.
    failures: usize,
    is_hopeless: bool,
    problem: Option<Failure>,
}

impl<'a> Notes<'a> {
    fn new(duration: Option<f64>, on_progress: &'a (dyn Fn(u8) + Sync)) -> Self {
        Self { duration, on_progress, written: Mutex::default() }
    }

    fn change<T>(&self, change: impl FnOnce(&mut Written) -> T) -> T {
        change(&mut self.written.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn is_hopeless(&self) -> bool {
        self.change(|written| written.is_hopeless)
    }

    /// Only the first problem counts, because others often follow from it.
    fn report(&self, problem: Failure) {
        self.change(|written| {
            written.problem.get_or_insert(problem);
        });
    }

    fn add(&self, number: usize, words: Vec<RecognisedWord>, duration: f64) {
        self.change(|written| {
            written.sections.insert(number, words);
            written.done += duration;
            let Some(whole) = self.duration.filter(|&duration| duration > 0.0) else { return };
            let percent = (100.0 * written.done / whole).min(99.0) as u8;
            if percent > written.percent {
                written.percent = percent;
                (self.on_progress)(percent);
            }
        });
    }

    /// What a model can't write becomes a gap. A model that only fails ends it.
    fn words(
        &self,
        heard: Result<Vec<RecognisedWord>, Failure>,
        duration: f64,
    ) -> Result<Vec<RecognisedWord>, Failure> {
        let has_failed = heard.is_err();
        let is_hopeless = self.change(|written| {
            written.failures = if has_failed { written.failures + 1 } else { 0 };
            written.is_hopeless |= written.failures >= MOST_FAILURES;
            written.is_hopeless
        });
        heard.or_else(|failure| {
            self.report(failure.clone());
            if is_hopeless { Err(failure) } else { Ok(vec![RecognisedWord::gap(duration)]) }
        })
    }
}

/// Hands over the recording in sections, as soon as somebody has time for one. What was read before a failure still counts.
#[expect(clippy::needless_pass_by_value, reason = "the others stop when it is gone")]
fn read_sections(media: &mut MediaFile, sections: SyncSender<(usize, Section)>, notes: &Notes) {
    let mut cutter = SectionCutter::default();
    let mut number = 0;
    let mut hand_over = |section| {
        drop(sections.send((number, section)));
        number += 1;
    };
    while !notes.is_hopeless() {
        match media.next_part() {
            Ok(Some(sound)) => {
                if let Some(section) = cutter.add(&sound) {
                    hand_over(section);
                }
            }
            Ok(None) => break,
            Err(failure) => {
                notes.report(failure);
                break;
            }
        }
    }
    hand_over(cutter.finish());
}

fn write_sections(waiting: &Mutex<Receiver<(usize, Section)>>, mut recogniser: Recogniser, notes: &Notes) {
    loop {
        let next = waiting.lock().unwrap_or_else(PoisonError::into_inner).recv();
        let Ok((number, section)) = next else { return };
        let duration = seconds(section.sound.len());
        // A model that doesn't work has already said why.
        let words = words_of(&section, &mut recogniser, notes).unwrap_or_default();
        notes.add(number, words, duration);
    }
}

fn words_of(section: &Section, recogniser: &mut Recogniser, notes: &Notes) -> Result<Vec<RecognisedWord>, Failure> {
    let mut hear = |sound: &[f32]| {
        // Where something is missing in a recording, it can be silent for hours.
        if notes.is_hopeless() || sound.iter().all(|&sample| sample == 0.0) {
            return Ok(Vec::new());
        }
        notes.words(recogniser.words(sound, &|| {}), seconds(sound.len()))
    };
    let mut pieces = PieceRecogniser::default();
    let mut words = pieces.add(&section.sound, &mut hear)?;
    words.extend(pieces.finish(&mut hear)?);
    Ok(words.iter().map(|word| word.moved(section.start)).collect())
}
