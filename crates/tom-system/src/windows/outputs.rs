use tom_core::Failure;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_EnumeratorName;
use windows::Win32::Media::Audio::IMMDevice;

use super::call_activity::apps_on;
pub use super::recording::Recording;
use super::recording::{self, Devices, Source, id, missing, property};
use crate::sound::SoundEvent;
use crate::system_sound::Output;

/// Windows says this of devices that only exist as a program.
const PROGRAM: &str = "ROOT";

/// The outputs that Windows knows.
pub struct Outputs(Devices);

impl Outputs {
    pub fn new() -> Result<Self, Failure> {
        Devices::new().map(Self).map_err(|_| missing(Source::Speakers))
    }

    pub fn now(&mut self) -> Result<Vec<Output>, Failure> {
        let devices = self.0.all(Source::Speakers).map_err(|_| missing(Source::Speakers))?;
        let usual = self.0.usual(Source::Speakers).and_then(|device| id(&device)).ok();
        let known = |device: &IMMDevice| {
            let id = id(device).ok()?;
            let is_playing = apps_on(device).is_ok_and(|apps| !apps.is_empty());
            let is_program = property(device, &PKEY_Device_EnumeratorName).is_ok_and(|kind| kind == PROGRAM);
            Some(Output {
                is_used: is_playing || usual.as_ref() == Some(&id),
                is_device: is_playing && !is_program,
                id,
            })
        };
        Ok(devices.iter().filter_map(known).collect())
    }
}

/// Reports from another thread.
pub fn record_output(
    output: &str,
    on_event: impl Fn(SoundEvent) + Send + Sync + 'static,
) -> Result<Recording, Failure> {
    let recording = recording::start(Source::Speakers, Some(output), on_event)?;
    // One that has just gone is replaced with the usual one, which has a recording of its own.
    if recording.is_preferred { Ok(recording) } else { Err(missing(Source::Speakers)) }
}
