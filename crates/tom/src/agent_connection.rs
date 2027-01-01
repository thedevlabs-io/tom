use std::fs::File;
use std::io::{self, BufRead, Write};
use std::process::ExitCode;

use tom_core::agent_messages::{AgentMessage, AgentMessages};
use tom_core::agent_server::AgentServer;
use tom_core::settings::SettingsStore;
use tom_core::{Failure, storage};

use crate::speech;

/// The other end of an agent. The agent starts it and keeps it for as long as it runs, and many may be open at once. So this
/// process only passes messages on, and never loads the voice.
pub fn run() -> ExitCode {
    let connection = lock();
    drop(connection.as_ref().map(File::lock_shared));
    let mut server = AgentServer::new(SettingsStore::standard(), pass_on);
    let mut output = io::stdout();
    for line in io::stdin().lock().split(b'\n').map_while(Result::ok).filter(|line| !line.trim_ascii().is_empty()) {
        let Some(answer) = server.answer(&String::from_utf8_lossy(&line)) else { continue };
        if writeln!(output, "{answer}").and_then(|()| output.flush()).is_err() {
            break;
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
