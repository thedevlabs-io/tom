use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread;

use super::recording::{self, Source};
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
            let on_event = Arc::new(on_event);
            let report = Arc::clone(&on_event);
            match recording::start(Source::Speakers, None, move |event| report(event)) {
                // It ends when the other side is dropped.
                Ok(_recording) => {
                    let _ = stopped.recv();
                }
                Err(failure) => on_event(SoundEvent::Failed(failure.0)),
            }
        });
        Self { _stop: stop }
    }
}
