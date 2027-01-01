//! Where the pixels of the window go.

#[cfg_attr(target_os = "macos", path = "mac.rs")]
#[cfg_attr(not(target_os = "macos"), path = "other.rs")]
mod system;

pub use system::Surface;
