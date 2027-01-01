//! The shortcuts, which work in every app.
//!
//! An X server tells every program about every key. Wayland doesn't: there, Tom reads the keyboard itself if the user may do
//! that, and otherwise asks the desktop to watch some keys.

mod devices;
mod server;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tom_core::keys::Key;
use tom_core::lone_keys::KeyEvent;
use tom_core::shortcut::{Shortcut, ShortcutAction};

use super::portal::{self, PortalShortcuts};
use super::x11::{Display, FIRST_KEY};
use super::{instance, session};
use crate::keys::Keys;
use crate::shortcuts::{DesktopKey, WantedShortcut};

type OnEvent = Arc<dyn Fn(KeyEvent) + Send + Sync>;

/// What watches the keys, shared with the thread that reads them.
#[derive(Clone)]
struct Watch {
    keys: Arc<Mutex<Keys>>,
    on_event: OnEvent,
}

impl Watch {
    /// Changes the keys, and then reports what that means.
    fn report(&self, change: impl FnOnce(&mut Keys) -> Vec<KeyEvent>) {
        let events = change(&mut self.keys.lock().unwrap_or_else(PoisonError::into_inner));
        for event in events {
            (self.on_event)(event);
        }
    }
}

enum Source {
    Server(Arc<Display>),
    Devices,
    /// A desktop that can't watch keys only leaves commands such as `tom press en`.
    Portal(Option<PortalShortcuts>),
}

pub struct Shortcuts {
    watch: Watch,
    source: Source,
}

impl Shortcuts {
    pub fn new(on_event: impl Fn(KeyEvent) + Send + Sync + 'static) -> Self {
        let watch = Watch { keys: Arc::default(), on_event: Arc::new(on_event) };
        let on_command = Arc::clone(&watch.on_event);
        instance::listen_for_shortcuts(move |event| on_command(event));
        Self { source: Source::find(&watch), watch }
    }

    /// Replaces the current shortcuts. Returns the ones that other apps already use.
    pub fn register(&mut self, wanted: &[WantedShortcut]) -> Vec<Shortcut> {
        self.unregister();
        self.watch.report(|keys| {
            keys.watch(wanted);
            Vec::new()
        });
        match &mut self.source {
            Source::Server(display) => server::grab(display, wanted),
            Source::Portal(current) => {
                *current = portal::watch_shortcuts(wanted, Arc::clone(&self.watch.on_event));
                Vec::new()
            }
            Source::Devices => Vec::new(),
        }
    }

    pub fn unregister(&mut self) {
        self.watch.report(|keys| {
            keys.watch(&[]);
            Vec::new()
        });
        match &mut self.source {
            Source::Server(display) => server::ungrab(display),
            Source::Portal(current) => *current = None,
            Source::Devices => {}
        }
    }
}

impl Source {
    fn find(watch: &Watch) -> Self {
        if !session::is_wayland()
            && let Some(display) = Display::open()
        {
            let display = Arc::new(display);
            server::watch(&display, watch);
            return Self::Server(display);
        }
        if devices::watch(watch) {
            return Self::Devices;
        }
        Self::Portal(None)
    }
}

/// A desktop says so itself when Tom asks for a key.
pub fn is_used_by_system(_: &Shortcut) -> bool {
    false
}

/// What the key types with the current keyboard layout.
pub fn letter(key: Key) -> Option<String> {
    let display = Display::open()?;
    let code = (key.linux + FIRST_KEY) as u8;
    let symbol = server::symbol(&display, code)?;
    // Latin letters and signs have the number that they have everywhere. The others start at a million.
    let number = if symbol < 0x100 { symbol } else { symbol.checked_sub(0x0100_0000)? };
    char::from_u32(number).filter(|letter| !letter.is_control()).map(String::from)
}

/// Empty if Tom watches the keys itself.
pub fn desktop_keys() -> HashMap<ShortcutAction, DesktopKey> {
    if !session::is_wayland() || devices::can_be_read() {
        return HashMap::new();
    }
    let command = |action| (action, DesktopKey::Runs(instance::command(action)));
    portal::watched_keys().unwrap_or_else(|| ShortcutAction::ALL.into_iter().map(command).collect())
}
