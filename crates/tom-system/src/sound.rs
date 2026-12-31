/// What a recording reports.
#[derive(Clone, Debug, PartialEq)]
pub enum SoundEvent {
    /// New sound: 16,000 samples a second, for one ear.
    Sound(Vec<f32>),
    /// The recording ended by itself, for example because a device was unplugged.
    Interrupted,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputDevice {
    /// Stays the same when the device is unplugged and plugged in again.
    pub id: String,
    pub name: String,
}
