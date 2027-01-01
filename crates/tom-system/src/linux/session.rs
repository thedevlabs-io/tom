//! Which kind of desktop Tom runs on. The two kinds allow very different things.

use std::env;
use std::io::Read;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use super::main_loop;
use super::x11::Display;
use crate::main_loop::SystemEvent;

const LONGEST_RESTART: Duration = Duration::from_secs(5);

/// Whether windows talk to a Wayland compositor. Then an app can't see keys that are meant for others, and can't press any.
pub fn is_wayland() -> bool {
    env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

/// Ends Tom together with the desktop. Not every desktop ends its programs when the user logs out, and a Tom that stays behind
/// would keep the one of the next login from starting.
pub fn end_with_desktop() {
    thread::spawn(|| {
        if is_wayland() {
            let Some(mut desktop) = wayland_desktop() else { return };
            loop {
                // It says nothing to a program that asks for nothing, until it hangs up.
                drop(desktop.read(&mut [0]));
                // KWin comes back after a crash, and the other programs with it.
                let Some(returned) = returned_desktop() else { break };
                desktop = returned;
            }
        } else {
            let Some(server) = Display::open() else { return };
            while server.next_event(None).is_ok() {}
        }
        main_loop::request(SystemEvent::Quit);
    });
}

fn returned_desktop() -> Option<UnixStream> {
    let end = Instant::now() + LONGEST_RESTART;
    while Instant::now() < end {
        thread::sleep(Duration::from_millis(200));
        if let Some(desktop) = wayland_desktop() {
            return Some(desktop);
        }
    }
    None
}

fn wayland_desktop() -> Option<UnixStream> {
    let folder = PathBuf::from(env::var_os("XDG_RUNTIME_DIR")?);
    UnixStream::connect(folder.join(env::var_os("WAYLAND_DISPLAY")?)).ok()
}

/// Whether there is an X server. Most Wayland desktops have one too, for older apps.
pub fn has_x11() -> bool {
    env::var_os("DISPLAY").is_some_and(|name| !name.is_empty())
}
