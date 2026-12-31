//! Only one Tom may run, and others can talk to it: a second start opens the window, and a desktop can press and release the
//! shortcuts with commands such as `tom press en`.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::thread;

use tom_core::Language;
use tom_core::lone_keys::KeyEvent;
use tom_core::shortcut::ShortcutAction;
use tom_core::storage;

use super::main_loop;
use crate::main_loop::SystemEvent;

const OPEN: &str = "open";
type OnShortcut = Box<dyn Fn(KeyEvent) + Send>;

static ON_SHORTCUT: Mutex<Option<OnShortcut>> = Mutex::new(None);

fn socket() -> PathBuf {
    storage::folder().join("tom.sock")
}

/// Returns false if another copy was there first. That one then shows its window.
pub fn become_the_only_copy() -> bool {
    if tell(OPEN) {
        return false;
    }
    // What is left of a Tom that crashed is in the way.
    drop(fs::create_dir_all(storage::folder()));
    drop(fs::remove_file(socket()));
    if let Ok(listener) = UnixListener::bind(socket()) {
        thread::spawn(move || listener.incoming().flatten().for_each(|visitor| listen(&visitor)));
    }
    true
}

/// Returns whether a running Tom took the message.
pub fn tell(message: &str) -> bool {
    UnixStream::connect(socket()).and_then(|mut other| writeln!(other, "{message}")).is_ok()
}

fn listen(visitor: &UnixStream) {
    for line in BufReader::new(visitor).lines().map_while(Result::ok) {
        if line == OPEN {
            main_loop::request(SystemEvent::OpenedAgain);
        } else if let Some(event) = shortcut_event(&line)
            && let Some(on_shortcut) = &*ON_SHORTCUT.lock().unwrap_or_else(PoisonError::into_inner)
        {
            on_shortcut(event);
        }
    }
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
        None if name == "meeting" => ShortcutAction::RecordMeeting,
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
    }
}
