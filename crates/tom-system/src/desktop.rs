pub use crate::system::desktop::*;

/// Where the user allows what Tom needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Microphone,
    Pasting,
    SystemSound,
    LoginItems,
}
