//! Which kind of desktop Tom runs on. The two kinds allow very different things.

use std::env;

/// Whether windows talk to a Wayland compositor. Then an app can't see keys that are meant for others, and can't press any.
pub fn is_wayland() -> bool {
    env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

/// Whether there is an X server. Most Wayland desktops have one too, for older apps.
pub fn has_x11() -> bool {
    env::var_os("DISPLAY").is_some_and(|name| !name.is_empty())
}
