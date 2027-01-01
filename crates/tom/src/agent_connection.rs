use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use serde_json::Value;
use tom_core::agent_messages::{AgentMessage, AgentMessages};
use tom_core::agent_server::{AgentServer, Errand, PendingAnswer};
use tom_core::agent_transcription::TranscriptionRequest;
use tom_core::process::own_program;
use tom_core::settings::SettingsStore;
use tom_core::transcription::{self, Transcription};
use tom_core::{Failure, storage};

use crate::speech;

/// The other end of an agent. The agent starts it and keeps it for as long as it runs, and many may be open at once. So this
/// process only passes messages on, and never loads a model or the voice.
pub fn run() -> ExitCode {
    let connection = lock();
    drop(connection.as_ref().map(File::lock_shared));
    let mut server = AgentServer::new(SettingsStore::standard(), transcription::models, pass_on);
    let mut transcriptions = Transcriptions::default();
    for line in io::stdin().lock().split(b'\n').map_while(Result::ok).filter(|line| !line.trim_ascii().is_empty()) {
        let answer = server.answer(&String::from_utf8_lossy(&line));
        if answer.is_some_and(|answer| send(&answer).is_err()) {
            break;
        }
        for errand in server.take_errands() {
            match errand {
                Errand::Transcribe(wanted, answer) => transcriptions.start(wanted, answer),
                Errand::Forget(request) => transcriptions.stop(&request),
            }
        }
    }
    ExitCode::SUCCESS
}

/// Whether an agent is connected right now.
pub fn is_any_open() -> bool {
    lock().is_ok_and(|lock| lock.try_lock().is_err())
}

/// Every connection shares it. The system gives it up when the process ends, whatever the reason.
fn lock() -> io::Result<File> {
    storage::open_lock(&storage::folder().join("agents.lock"))
}

fn pass_on(message: AgentMessage) -> Result<(), Failure> {
    let id = message.id.clone();
    AgentMessages::standard().add(message)?;
    speech::start(&id).inspect_err(|failure| speech::finish(&id, Some(failure)))
}

/// Several answers can be ready at once, but each needs a line of its own.
fn send(line: &str) -> io::Result<()> {
    let mut output = io::stdout().lock();
    writeln!(output, "{line}")?;
    output.flush()
}

/// The recordings that are being written down, each in a process of its own.
#[derive(Default)]
struct Transcriptions {
    running: Arc<Mutex<Vec<(Value, Child)>>>,
}

impl Transcriptions {
    fn start(&mut self, wanted: TranscriptionRequest, answer: PendingAnswer) {
        let request = answer.id.clone();
        let (output, errors) = match start_process(&wanted) {
            Ok(mut process) => {
                let pipes = (process.stdout.take(), process.stderr.take());
                locked(&self.running).push((request.clone(), process));
                pipes
            }
            Err(failure) => return drop(send(&answer.with(Err(failure)))),
        };
        let running = Arc::clone(&self.running);
        thread::spawn(move || {
            let result = read_transcription(output, errors, &answer).map(|written| wanted.answer(&written));
            // An agent that has changed its mind wants no answer any more.
            if let Some(mut process) = taken(&running, &request) {
                drop(process.wait());
                drop(send(&answer.with(result)));
            }
        });
    }

    fn stop(&mut self, request: &Value) {
        if let Some(process) = taken(&self.running, request) {
            end(process);
        }
    }
}

/// The agent has gone.
impl Drop for Transcriptions {
    fn drop(&mut self) {
        for (_, process) in locked(&self.running).drain(..) {
            end(process);
        }
    }
}

fn start_process(wanted: &TranscriptionRequest) -> Result<Child, Failure> {
    let mut command = Command::new(own_program()?);
    command.arg("--transcribe").arg(&wanted.file).args([wanted.model.id, "--json-with-progress"]);
    // The process also ends when this one is ended by force, because its input then closes.
    Ok(command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?)
}

/// First comes a line for every percent, and then all of it at once. Without it, the process has said why.
fn read_transcription(
    output: Option<impl Read>,
    errors: Option<impl Read>,
    answer: &PendingAnswer,
) -> Result<Transcription, Failure> {
    let mut json = String::new();
    for line in output.into_iter().flat_map(|output| BufReader::new(output).lines()).map_while(Result::ok) {
        match line.parse() {
            Ok(percent) => drop(answer.progress(percent).map(|progress| send(&progress))),
            Err(_) => json += &line,
        }
    }
    serde_json::from_str(&json).map_err(|_| {
        let mut reason = String::new();
        drop(errors.map(|mut errors| errors.read_to_string(&mut reason)));
        let reason = reason.trim();
        Failure::new(if reason.is_empty() { "Tom stopped unexpectedly. Please try again." } else { reason })
    })
}

fn taken(running: &Mutex<Vec<(Value, Child)>>, request: &Value) -> Option<Child> {
    let mut running = locked(running);
    let index = running.iter().position(|(id, _)| id == request)?;
    Some(running.swap_remove(index).1)
}

fn end(mut process: Child) {
    drop(process.kill());
    drop(process.wait());
}

fn locked<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}
