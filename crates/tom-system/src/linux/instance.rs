//! Only one Tom may run, and others can talk to it: a second start opens the window, and a desktop can press and release the
//! shortcuts with commands such as `tom press en`.

use std::env;
use std::fs::{self, File, TryLockError};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tom_core::Language;
use tom_core::lone_keys::KeyEvent;
use tom_core::shortcut::ShortcutAction;
use tom_core::storage;

use super::held_key::HeldKey;
use super::{main_loop, session};
use crate::main_loop::SystemEvent;

const OPEN: &str = "open";
const MEETING: &str = "meeting";
const LONGEST_START: Duration = Duration::from_secs(5);
type OnShortcut = Box<dyn Fn(KeyEvent) + Send>;

static ON_SHORTCUT: Mutex<Option<OnShortcut>> = Mutex::new(None);

fn socket() -> PathBuf {
    folder().join("tom.sock")
}

/// For what belongs to this computer. The home folder may be on a network, with a Tom on another computer.
fn folder() -> PathBuf {
    let of_session = || env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|folder| folder.is_dir());
    storage::test_folder().or_else(of_session).unwrap_or_else(storage::folder)
}

/// Returns false if another copy was there first. That one then shows its window.
pub fn become_the_only_copy() -> bool {
    drop(storage::create_folder(&folder()));
    let lock = storage::open_lock(&folder().join("tom.lock"));
    let start = Instant::now();
    loop {
        if tell(OPEN) {
            return false;
        }
        let is_first = !matches!(lock.as_ref().map(File::try_lock), Ok(Err(TryLockError::WouldBlock)));
        if is_first {
            break;
        }
        // The other copy has only just started, and can't listen yet.
        if start.elapsed() > LONGEST_START {
            return false;
        }
        thread::sleep(Duration::from_millis(50));
    }
    // The system gives it up when this process ends, whatever the reason.
    std::mem::forget(lock);
    session::end_with_desktop();
    // What is left of a Tom that crashed is in the way.
    drop(fs::remove_file(socket()));
    if let Ok(listener) = UnixListener::bind(socket()) {
        thread::spawn(move || {
            let mut key = HeldKey::default();
            listener.incoming().flatten().for_each(|visitor| listen(&visitor, &mut key));
        });
    }
    true
}

/// Returns whether a running Tom took the message.
pub fn tell(message: &str) -> bool {
    UnixStream::connect(socket()).and_then(|mut other| writeln!(other, "{message}")).is_ok()
}

fn listen(visitor: &UnixStream, key: &mut HeldKey) {
    for line in BufReader::new(visitor).lines().map_while(Result::ok) {
        if line == OPEN {
            main_loop::request(SystemEvent::OpenedAgain);
            continue;
        }
        // Some desktops run the command again and again while the key is down.
        let event = match shortcut_event(&line) {
            Some(KeyEvent::Pressed(action)) => key.press(action, Instant::now()),
            Some(KeyEvent::Released(action)) => key.release(action),
            _ => None,
        };
        if let Some(event) = event
            && let Some(on_shortcut) = &*ON_SHORTCUT.lock().unwrap_or_else(PoisonError::into_inner)
        {
            on_shortcut(event);
        }
    }
}

/// The command that a desktop has to run for a shortcut.
pub fn command(action: ShortcutAction) -> String {
    format!("tom press {}", action.language().map_or(MEETING, Language::code))
}

pub fn listen_for_shortcuts(on_shortcut: impl Fn(KeyEvent) + Send + 'static) {
    *ON_SHORTCUT.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(on_shortcut));
}

/// Reads "press en", "release ta" or "press meeting".
pub fn shortcut_event(command: &str) -> Option<KeyEvent> {
    let (what, name) = command.split_once(' ')?;
    let action = match Language::with_code(name) {
        Some(Language::English) => ShortcutAction::DictateEnglish,
        Some(Language::Tanglish) => ShortcutAction::DictateTanglish,
        None if name == MEETING => ShortcutAction::RecordMeeting,
        None => return None,
    };
    match what {
        "press" => Some(KeyEvent::Pressed(action)),
        "release" => Some(KeyEvent::Released(action)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_commands() {
        assert_eq!(shortcut_event("press en"), Some(KeyEvent::Pressed(ShortcutAction::DictateEnglish)));
        assert_eq!(shortcut_event("release ta"), Some(KeyEvent::Released(ShortcutAction::DictateTanglish)));
        assert_eq!(shortcut_event("press meeting"), Some(KeyEvent::Pressed(ShortcutAction::RecordMeeting)));
        for wrong in ["press", "press fr", "hold en", ""] {
            assert_eq!(shortcut_event(wrong), None);
        }
        for action in ShortcutAction::ALL {
            let command = command(action);
            assert_eq!(command.strip_prefix("tom ").and_then(shortcut_event), Some(KeyEvent::Pressed(action)));
        }
    }
}
