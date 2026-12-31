pub use crate::system::desktop::*;

/// Where the user allows what Tom needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Microphone,
    Pasting,
    SystemSound,
    LoginItems,
}

/// Who decides whether Tom may press the keys that paste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pasting {
    /// The user, in Tom's window.
    Free,
    /// The user, when the system asks them.
    AfterPermission,
}
