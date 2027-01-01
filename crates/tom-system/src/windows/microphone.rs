use tom_core::Failure;

use super::recording::{self, Recording, Source};
use super::registry;
use crate::desktop::Setting;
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
    /// Uses the microphone that Windows has selected when the preferred one isn’t connected. Reports from another thread.
    pub fn start(
        preferred: Option<&str>,
        on_event: impl Fn(SoundEvent) + Send + Sync + 'static,
    ) -> Result<Self, Failure> {
        let recording = recording::start(Source::Microphone, preferred, on_event)?;
        Ok(Self { name: recording.name.clone(), is_preferred: recording.is_preferred, _recording: recording })
    }
}

pub fn input_devices() -> Vec<InputDevice> {
    recording::microphones()
}

const PERMISSION: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

/// Windows has one switch for the whole computer, one for the user, and one for all apps that don't come from its store.
pub fn permission() -> Permission {
    let apps = format!(r"{PERMISSION}\NonPackaged");
    let answers = [
        registry::computer_text(PERMISSION, "Value"),
        registry::user_text(PERMISSION, "Value"),
        registry::user_text(&apps, "Value"),
    ];
    if answers.iter().flatten().any(|answer| answer == "Deny") { Permission::Refused } else { Permission::Allowed }
}

/// Windows has no question. The user has to turn it on in the settings.
pub fn ask(on_answer: impl Fn(bool) + Send + 'static) {
    super::desktop::open_setting(Setting::Microphone);
    on_answer(permission() == Permission::Allowed);
}
