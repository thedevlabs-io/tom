use std::collections::HashSet;
use std::ffi::CString;

use pulseaudio::protocol::{Command, ServerInfo, SinkFlags, SinkInfo, SinkInfoList, SinkInputInfoList};
use tom_core::Failure;

use super::sound_server::Connection;
pub use super::sound_server::Recording;
use crate::sound::SoundEvent;
use crate::system_sound::Output;

/// The outputs that the sound server knows.
pub struct Outputs {
    connection: Connection,
}

impl Outputs {
    pub fn new() -> Result<Self, Failure> {
        Ok(Self { connection: Connection::open()? })
    }

    pub fn now(&mut self) -> Result<Vec<Output>, Failure> {
        let server: ServerInfo = self.connection.ask(&Command::GetServerInfo)?;
        let outputs: SinkInfoList = self.connection.ask(&Command::GetSinkInfoList)?;
        let sounds: SinkInputInfoList = self.connection.ask(&Command::GetSinkInputInfoList)?;
        let playing: HashSet<u32> = sounds.iter().filter(|sound| !sound.corked).map(|sound| sound.sink_index).collect();
        let known = |output: SinkInfo| {
            Some(Output {
                is_used: playing.contains(&output.index) || server.default_sink_name.as_ref() == Some(&output.name),
                is_device: output.flags.intersects(SinkFlags::HARDWARE | SinkFlags::NETWORK),
                // Every output has a source that repeats what it plays, and that is what Tom records.
                id: output.monitor_source_name?.into_string().ok()?,
            })
        };
        Ok(outputs.into_iter().filter_map(known).collect())
    }
}

/// Reports from another thread.
pub fn record_output(
    output: &str,
    on_event: impl Fn(SoundEvent) + Send + Sync + 'static,
) -> Result<Recording, Failure> {
    // Without its output, the sound server would let Tom hear the microphone instead.
    let must_stay = true;
    Connection::open()?.record(CString::new(output).unwrap_or_default(), must_stay, on_event)
}
