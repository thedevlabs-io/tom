//! What Tom needs from the system it runs on. Each system has a folder with the same functions.

#[cfg_attr(target_os = "macos", path = "mac/mod.rs")]
#[cfg_attr(windows, path = "windows/mod.rs")]
#[cfg_attr(target_os = "linux", path = "linux/mod.rs")]
mod system;

pub mod badge;
pub mod desktop;
mod drawing;
pub mod fonts;
pub mod icon;
#[cfg(not(target_os = "macos"))]
mod keys;
pub mod local_time;
pub mod main_loop;
pub mod permissions;
pub mod sound;
pub mod tray;

#[cfg(target_os = "macos")]
pub use system::earlier_settings::earlier_settings;
#[cfg(target_os = "linux")]
pub use system::keyboard_libraries;
pub use system::{call_activity, clipboard, microphone, system_sound};

pub mod shortcuts {
    use tom_core::shortcut::{Shortcut, ShortcutAction};

    pub use crate::system::shortcuts::{Shortcuts, desktop_keys, is_used_by_system, letter};

    /// A key that Tom doesn't watch itself.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum DesktopKey {
        /// The desktop watches it, and describes it with these words.
        Watched(String),
        /// The desktop can only run this command when the key is pressed.
        Runs(String),
    }

    #[derive(Clone, Debug)]
    pub struct WantedShortcut {
        pub shortcut: Shortcut,
        pub action: ShortcutAction,
        /// Whether the user holds a modifier key for as long as the action lasts, instead of tapping it.
        pub is_held: bool,
    }
}
