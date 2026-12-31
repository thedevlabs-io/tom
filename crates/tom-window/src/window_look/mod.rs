//! What is special about a window on each system.

#[cfg_attr(target_os = "macos", path = "mac.rs")]
#[cfg_attr(not(target_os = "macos"), path = "other.rs")]
mod system;

pub use system::{prepare, system_theme, with_look};
