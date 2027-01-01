//! Says what an agent wants to tell the user, in a process of its own. It is small, because another one turns the text into
//! sound: see `voice.rs`.

use std::cell::Cell;
use std::fs::File;
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use tom_core::agent_messages::AgentMessages;
use tom_core::id::Id;
use tom_core::process::{self, lasting_program};
use tom_core::settings::Settings;
use tom_core::{Failure, storage};
use tom_system::{call_activity, speakers};

use crate::voice::{self, SAMPLE_RATE};

/// What an agent said a while ago is only confusing.
const LONGEST_WAIT: Duration = Duration::from_mins(1);
/// The longest message takes half a minute. Whoever takes longer hangs, and the others are waiting.
const LONGEST_TURN: Duration = Duration::from_mins(2);
/// How much longer than the sound it may take to play it. Headphones that were put away may never say that it is over.
const LONGEST_DELAY: Duration = Duration::from_secs(5);

pub fn start(message: &Id) -> Result<(), Failure> {
    let mut command = Command::new(lasting_program()?);
    command.args(["--speak", &message.to_string()]);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // Many agents say their last words and end, with every process that belongs to them.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut process = command.spawn()?;
    // A process that has ended stays on the list of the system until somebody asks how it ended.
    thread::spawn(move || drop(process.wait()));
    Ok(())
}

/// Writes down that a message was said, or what was in the way. The window shows it.
pub fn finish(message: &Id, obstacle: Option<&Failure>) {
    let silence = obstacle.map(|reason| format!("You may have missed this. {reason}"));
    if let Err(failure) = AgentMessages::standard().finish(message, silence.as_deref()) {
        eprintln!("Tom couldn’t save how the message ended: {failure}");
    }
}

pub fn run(message: &str) -> ExitCode {
    let id = Id::try_from(message.to_owned()).ok();
    let Some(message) = id.and_then(|id| AgentMessages::standard().with_id(&id).ok()?) else {
        return ExitCode::FAILURE;
    };
    let result = take_turn().and_then(|_turn| say(&Settings::load().agents.pronounced(&message.text)));
    finish(&message.id, result.err().as_ref());
    ExitCode::SUCCESS
}

/// Says something that no agent wrote, and writes down what was in the way. The window lets the user hear words with it.
pub fn try_out(text: &str) -> ExitCode {
    let Err(reason) = take_turn().and_then(|_turn| say(text)) else { return ExitCode::SUCCESS };
    println!("{reason}");
    ExitCode::FAILURE
}

/// Agents that finish together speak one after the other. The turn ends with the file.
fn take_turn() -> Result<File, Failure> {
    let (sender, turns) = mpsc::channel();
    thread::spawn(move || {
        let turn = storage::open_lock(&storage::folder().join("voice.lock"));
        drop(sender.send(turn.and_then(|turn| turn.lock().map(|()| turn))));
    });
    let turn = turns.recv_timeout(LONGEST_WAIT);
    let turn = turn.map_err(|_| Failure::new("Other agents were speaking for too long."))??;
    process::end_after(LONGEST_TURN);
    Ok(turn)
}

fn say(text: &str) -> Result<(), Failure> {
    let is_free = || obstacle().map_or(Ok(()), |reason| Err(Failure::new(reason)));
    is_free()?;
    let samples = voice::sound(text)?;
    is_free()?;
    let length = Duration::from_secs_f64(samples.len() as f64 / f64::from(SAMPLE_RATE));
    let end = Instant::now() + length + LONGEST_DELAY;
    let reason = Cell::new(None);
    speakers::play(&samples, SAMPLE_RATE, || {
        reason.set(obstacle().or_else(|| (Instant::now() > end).then_some("The speakers stopped working.")));
        reason.get().is_some()
    })?;
    reason.get().map_or(Ok(()), |reason| Err(Failure::new(reason)))
}

/// Why Tom must not speak right now.
fn obstacle() -> Option<&'static str> {
    if !Settings::load().agents.may_speak {
        return Some("You had turned this off.");
    }
    // Nobody wants to hear an agent during a call, and a dictation would write down what it says.
    let is_microphone_used = call_activity::now().iter().any(|app| app.uses_microphone);
    is_microphone_used.then_some("The microphone was in use.")
}
