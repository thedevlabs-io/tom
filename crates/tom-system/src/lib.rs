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
#[cfg(not(target_os = "macos"))]
pub mod system_sound;
pub mod tray;

#[cfg(target_os = "macos")]
pub use system::earlier_settings::earlier_settings;
#[cfg(target_os = "linux")]
pub use system::keyboard_libraries;
#[cfg(target_os = "macos")]
pub use system::system_sound;
pub use system::{call_activity, clipboard, microphone, speakers, update};

pub mod shortcuts {
    use std::collections::HashMap;

    use tom_core::shortcut::{Shortcut, ShortcutAction};

    pub use crate::system::shortcuts::{Shortcuts, is_used_by_system, key_watcher, letter};

    /// Who notices that the user presses a key.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub enum KeyWatcher {
        #[default]
        Tom,
        /// The desktop. The user chooses the keys there, and these are their names.
        Desktop(HashMap<ShortcutAction, String>),
        /// The desktop, but it can only run these commands.
        Commands(HashMap<ShortcutAction, String>),
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct WantedShortcut {
        pub shortcut: Shortcut,
        pub action: ShortcutAction,
        /// Whether the user holds a modifier key for as long as the action lasts, instead of tapping it.
        pub is_held: bool,
    }
}
