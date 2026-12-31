use std::ffi::CString;
use std::sync::mpsc::{self, Sender};
use std::thread;

use pulseaudio::protocol::{Command, ServerInfo};
use tom_core::Failure;

use super::sound_server::{Connection, Recording};
use crate::sound::SoundEvent;

/// Everything the computer plays, being recorded as 16 kHz mono sound. Dropping it stops the recording.
pub struct SystemSound {
    _stop: Sender<()>,
}

impl SystemSound {
    /// Reports from other threads.
    pub fn start(on_event: impl Fn(SoundEvent) + Send + Sync + 'static) -> Self {
        let (stop, stopped) = mpsc::channel();
        thread::spawn(move || {
            let on_event = std::sync::Arc::new(on_event);
            let report = std::sync::Arc::clone(&on_event);
            match record(move |event| report(event)) {
                // It ends when the other side is dropped.
                Ok(_recording) => drop(stopped.recv()),
                Err(failure) => on_event(SoundEvent::Failed(failure.0)),
            }
        });
        Self { _stop: stop }
    }
}

fn record(on_event: impl Fn(SoundEvent) + Send + Sync + 'static) -> Result<Recording, Failure> {
    let mut connection = Connection::open()?;
    let server: ServerInfo = connection.ask(&Command::GetServerInfo)?;
    let speakers =
        server.default_sink_name.ok_or_else(|| Failure::new("Tom can’t find the speakers of this computer."))?;
    // Every output has a source that repeats what it plays.
    let source = CString::new([speakers.as_bytes(), b".monitor"].concat()).unwrap_or_default();
    connection.record(source, true, on_event)
}
