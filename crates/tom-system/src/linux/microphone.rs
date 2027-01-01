use pulseaudio::protocol::{Command, DEFAULT_SOURCE, GetSourceInfo, SourceInfo, SourceInfoList};
use tom_core::Failure;

use super::sound_server::{Connection, Recording};
use crate::permissions::Permission;
use crate::sound::{InputDevice, SoundEvent};

/// A microphone that is being recorded, as 16 kHz mono sound. Dropping it stops the recording.
pub struct Microphone {
    pub name: String,
    /// Whether it is the one that the user chose.
    pub is_preferred: bool,
    _recording: Recording,
}

impl Microphone {
    /// Uses the microphone that the system has selected when the preferred one isn’t connected. Reports from another thread.
    pub fn start(
        preferred: Option<&str>,
        on_event: impl Fn(SoundEvent) + Send + Sync + 'static,
    ) -> Result<Self, Failure> {
        let mut connection = Connection::open()?;
        let chosen =
            sources(&mut connection)?.into_iter().find(|source| Some(&*source.name.to_string_lossy()) == preferred);
        let is_preferred = chosen.is_some();
        let source = match chosen {
            Some(source) => source,
            None => usual_source(&mut connection)?,
        };
        let name = name(&source);
        // The usual one may change while Tom records. By this name, the sound server then switches over by itself.
        let wanted = if is_preferred { source.name } else { DEFAULT_SOURCE.to_owned() };
        // The one that the user chose may come back, so Tom has to know that it has gone.
        Ok(Self { name, is_preferred, _recording: connection.record(wanted, is_preferred, on_event)? })
    }
}

fn usual_source(connection: &mut Connection) -> Result<SourceInfo, Failure> {
    let question = GetSourceInfo { name: Some(DEFAULT_SOURCE.to_owned()), ..GetSourceInfo::default() };
    let source: Option<SourceInfo> = connection.ask(&Command::GetSourceInfo(question)).ok();
    // Without a microphone, the sound of the speakers takes its place.
    source.filter(is_microphone).ok_or_else(|| Failure::new("No microphone is connected."))
}

fn sources(connection: &mut Connection) -> Result<Vec<SourceInfo>, Failure> {
    let sources: SourceInfoList = connection.ask(&Command::GetSourceInfoList)?;
    Ok(sources.into_iter().filter(is_microphone).collect())
}

fn is_microphone(source: &SourceInfo) -> bool {
    source.monitor_of_sink_index.is_none()
}

fn name(source: &SourceInfo) -> String {
    source.description.as_ref().unwrap_or(&source.name).to_string_lossy().into_owned()
}

pub fn input_devices() -> Vec<InputDevice> {
    let sources = Connection::open().and_then(|mut connection| sources(&mut connection)).unwrap_or_default();
    sources
        .iter()
        .map(|source| InputDevice { id: source.name.to_string_lossy().into_owned(), name: name(source) })
        .collect()
}

/// Linux doesn't ask. Whoever may use the computer's sound may use its microphone.
pub fn permission() -> Permission {
    Permission::Allowed
}

pub fn ask(on_answer: impl Fn(bool) + Send + 'static) {
    on_answer(true);
}
