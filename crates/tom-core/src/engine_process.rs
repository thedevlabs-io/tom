use std::io::{BufReader, Read};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use crate::engine_pipe::{self, EngineAnswer, EngineStart};
use crate::failure::Failure;
use crate::resources;
use crate::speech_model::SpeechModel;
use crate::transcript::RecognisedWord;
use crate::vocabulary::Vocabulary;

/// One core of a processor needs 40 s to run Whisper once. An old laptop needs longer, and much longer when it writes two
/// meetings at the same time. Only a model that takes even longer than this hangs: to give up too early loses text.
const LONGEST_RUN: Duration = Duration::from_mins(10);
const LONGEST_START: Duration = Duration::from_mins(2);
/// The first time, the system prepares the model's code for the graphics processor.
const LONGEST_PREPARATION: Duration = Duration::from_mins(5);

/// The program that runs one of the bigger models. It ends when this process does.
pub struct EngineProcess {
    start: EngineStart,
    connection: Connection,
}

impl EngineProcess {
    /// Whether this copy of Tom can run the bigger models.
    pub fn is_available() -> bool {
        resources::engine().is_file()
    }

    /// Uses the model once, which takes a few seconds the first time: macOS prepares the code for the graphics processor and
    /// remembers it. It also shows whether the model works on this computer.
    pub fn prepare(model: &SpeechModel) -> Result<(), Failure> {
        let start = EngineStart { warms_up: true, ..engine_start(model, &Vocabulary::default()) };
        Connection::open(&start, LONGEST_PREPARATION).map(drop)
    }

    pub fn new(model: &SpeechModel, vocabulary: &Vocabulary) -> Result<Self, Failure> {
        let start = engine_start(model, vocabulary);
        Ok(Self { connection: Connection::open(&start, LONGEST_START)?, start })
    }

    /// Calls back each time that the model has run. After a failure, it can still be used for other sound.
    pub fn words(&mut self, samples: &[f32], on_run: &dyn Fn()) -> Result<Vec<RecognisedWord>, Failure> {
        self.connection.words(samples, on_run).or_else(|_| {
            // It crashed, hangs, or was ended because the computer ran out of memory, which has no room for two of them. A new
            // one gets the same sound once more.
            self.connection.end();
            self.connection = Connection::open(&self.start, LONGEST_START)?;
            self.connection.words(samples, on_run).inspect_err(|_| self.connection.end())
        })
    }
}

fn engine_start(model: &SpeechModel, vocabulary: &Vocabulary) -> EngineStart {
    EngineStart {
        model: model.file(),
        voice_detector: resources::folder().join("silero-vad-v6.2-F32.gguf"),
        language: model.language,
        vocabulary: vocabulary.words().iter().map(|word| word.text.clone()).collect(),
        warms_up: false,
    }
}

struct Connection {
    process: Child,
    to_engine: ChildStdin,
    answers: Receiver<EngineAnswer>,
}

impl Connection {
    /// Tries it again if the engine crashes or hangs while it loads the model.
    fn open(start: &EngineStart, limit: Duration) -> Result<Self, Failure> {
        Self::attempt(start, limit).or_else(|_| Self::attempt(start, limit))?
    }

    /// The outer failure is worth another try. The inner one is what the engine itself says is wrong.
    fn attempt(start: &EngineStart, limit: Duration) -> Result<Result<Self, Failure>, Failure> {
        let mut connection = Self::start_engine()?;
        engine_pipe::write(start, &mut connection.to_engine)?;
        Ok(match connection.answer(limit, &|| {})? {
            EngineAnswer::Problem(problem) => Err(cannot_work(&problem)),
            _ => Ok(connection),
        })
    }

    fn start_engine() -> Result<Self, Failure> {
        let mut process = Command::new(resources::engine())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let (Some(to_engine), Some(from_engine)) = (process.stdin.take(), process.stdout.take()) else {
            return Err(Failure::new("The model has no connection to Tom."));
        };
        let (sender, answers) = mpsc::channel();
        thread::spawn(move || pass_on_answers(from_engine, &sender));
        Ok(Self { process, to_engine, answers })
    }

    fn words(&mut self, samples: &[f32], on_run: &dyn Fn()) -> Result<Vec<RecognisedWord>, Failure> {
        engine_pipe::write_sound(samples, &mut self.to_engine)?;
        match self.answer(LONGEST_RUN, on_run)? {
            EngineAnswer::Words(words) => Ok(words),
            EngineAnswer::Problem(problem) => Err(cannot_work(&problem)),
            EngineAnswer::Ready | EngineAnswer::Working => Err(Failure::new("The model gave an unexpected answer.")),
        }
    }

    /// Waits for the end of the work. The limit is for each run of the model.
    fn answer(&self, limit: Duration, on_run: &dyn Fn()) -> Result<EngineAnswer, Failure> {
        loop {
            match self.answers.recv_timeout(limit) {
                Ok(EngineAnswer::Working) => on_run(),
                Ok(answer) => return Ok(answer),
                Err(RecvTimeoutError::Timeout) => {
                    return Err(Failure::new("The model took too long. Your computer may be too slow for it."));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    let reason =
                        "The model stopped unexpectedly. Your computer may not have enough free memory for it.";
                    return Err(Failure::new(reason));
                }
            }
        }
    }

    /// It may hang, so it isn't asked.
    fn end(&mut self) {
        drop(self.process.kill());
        drop(self.process.wait());
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.end();
    }
}

fn pass_on_answers(from_engine: impl Read, answers: &Sender<EngineAnswer>) {
    let mut from_engine = BufReader::new(from_engine);
    while let Ok(Some(answer)) = engine_pipe::read(&mut from_engine) {
        if answers.send(answer).is_err() {
            return;
        }
    }
}

fn cannot_work(problem: &str) -> Failure {
    Failure(format!("The model can’t work: {problem}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_on_answers_that_arrive_together() {
        let answers = [EngineAnswer::Working, EngineAnswer::Words(vec![RecognisedWord::new("Hello.", 0.5, 1.0)])];
        let mut pipe = Vec::new();
        for answer in &answers {
            engine_pipe::write(answer, &mut pipe).unwrap();
        }
        let (sender, passed_on) = mpsc::channel();
        pass_on_answers(pipe.as_slice(), &sender);
        drop(sender);
        assert_eq!(passed_on.iter().collect::<Vec<_>>(), answers);
    }
}
