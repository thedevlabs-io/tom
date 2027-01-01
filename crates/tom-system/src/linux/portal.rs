//! What a Wayland desktop does for apps that ask: it watches keys for them, and lets them press some.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut, Shortcut};
use ashpd::desktop::remote_desktop::{
    DeviceType, KeyState, NotifyKeyboardKeycodeOptions, RemoteDesktop, SelectDevicesOptions, StartOptions,
};
use ashpd::desktop::{PersistMode, Session};
use async_channel::{Receiver, Sender};
use async_io::Timer;
use futures_lite::future::{self, block_on};
use futures_lite::{StreamExt, stream};
use tom_core::Failure;
use tom_core::keys::{Key, Modifier};
use tom_core::lone_keys::KeyEvent;
use tom_core::shortcut::ShortcutAction;
use tom_core::storage;

use super::desktop::APP_ID;
use super::held_key::HeldKey;
use super::main_loop;
use super::virtual_keyboard;
use crate::main_loop::SystemEvent;
use crate::shortcuts::WantedShortcut;

type OnEvent = Arc<dyn Fn(KeyEvent) + Send + Sync>;

// MARK: - Watching keys

/// A portal that starts again can't do everything at once.
const MOST_TRIES: u32 = 10;
const TIME_BETWEEN_TRIES: Duration = Duration::from_secs(1);

/// Shortcuts that the desktop watches until this is dropped.
pub struct PortalShortcuts {
    wanted: Vec<WantedShortcut>,
    stop: Sender<()>,
    thread: JoinHandle<()>,
}

/// The desktop may ask the user, and lets them choose other keys. Replaces the previous shortcuts.
pub fn watch_shortcuts(
    wanted: &[WantedShortcut],
    previous: Option<PortalShortcuts>,
    on_event: OnEvent,
) -> Option<PortalShortcuts> {
    // The desktop would ask the user again. After a no, that is what they want.
    if previous.as_ref().is_some_and(|previous| previous.wanted == wanted && !previous.thread.is_finished()) {
        return previous;
    }
    if wanted.is_empty() {
        return None;
    }
    let shortcuts: Vec<NewShortcut> = ShortcutAction::ALL
        .into_iter()
        .filter_map(|action| {
            let new = NewShortcut::new(id(action), action.name());
            match wanted.iter().find(|wanted| wanted.action == action) {
                Some(wanted) => Some(new.preferred_trigger(&*trigger(wanted))),
                // Without a key, the desktop still lists it, so that the user can choose one there.
                None => action.language().is_none().then_some(new),
            }
        })
        .collect();
    let (stop, stopped) = async_channel::bounded(1);
    let thread = thread::spawn(move || {
        // With two sessions, the desktop would report every key twice.
        if let Some(PortalShortcuts { stop, thread, .. }) = previous {
            drop(stop);
            drop(thread.join());
        }
        keep_session(&shortcuts, &stopped, &on_event);
    });
    Some(PortalShortcuts { wanted: wanted.to_vec(), stop, thread })
}

/// A desktop wants to know which app asks, and some refuse without that. Older ones find it out by themselves.
async fn introduce_tom() {
    if let Ok(id) = APP_ID.parse() {
        drop(ashpd::register_host_app(id).await);
    }
}

/// Returns when nobody wants the shortcuts any more, or when the user declines them.
fn keep_session(shortcuts: &[NewShortcut], stopped: &Receiver<()>, on_event: &OnEvent) {
    let mut tries = 0;
    loop {
        match block_on(use_session(shortcuts, stopped, on_event)) {
            Ok(SessionEnd::PortalStartedAgain) => tries = MOST_TRIES,
            Ok(SessionEnd::Stopped) | Err(ashpd::Error::Response(_)) => return,
            Err(_) if tries == 0 => return,
            Err(_) => tries -= 1,
        }
        thread::sleep(TIME_BETWEEN_TRIES);
    }
}

enum SessionEnd {
    Stopped,
    /// It has forgotten everything, but not what the user has allowed.
    PortalStartedAgain,
}

async fn use_session(
    shortcuts: &[NewShortcut],
    stopped: &Receiver<()>,
    on_event: &OnEvent,
) -> ashpd::Result<SessionEnd> {
    introduce_tom().await;
    let portal = GlobalShortcuts::new().await?;
    let session = portal.create_session(ashpd::desktop::CreateSessionOptions::default()).await?;
    let until_stopped = async {
        // It ends when the other side is dropped.
        stopped.recv().await.ok();
        Ok(SessionEnd::Stopped)
    };
    let mut key = HeldKey::default();
    let result = future::or(follow(&portal, &session, shortcuts, &mut key, on_event), until_stopped).await;
    // Nobody will say any more that it was let go.
    if let Some(event) = key.end() {
        on_event(event);
    }
    drop(session.close().await);
    result
}

async fn follow(
    portal: &GlobalShortcuts,
    session: &Session<GlobalShortcuts>,
    shortcuts: &[NewShortcut],
    key: &mut HeldKey,
    on_event: &OnEvent,
) -> ashpd::Result<SessionEnd> {
    let started_again = portal.receive_owner_changed().await?.map(|_| Report::PortalStartedAgain);
    let pressed = portal.receive_activated().await?.map(|event| Report::Pressed(event.shortcut_id().to_owned()));
    let released = portal.receive_deactivated().await?.map(|event| Report::Released(event.shortcut_id().to_owned()));
    let changed = portal.receive_shortcuts_changed().await?.map(|event| Report::Changed(event.shortcuts().to_vec()));
    let bound = portal.bind_shortcuts(session, shortcuts, None, BindShortcutsOptions::default()).await?.response()?;
    remember_names(bound.shortcuts());
    let keys = stream::or(Box::pin(pressed), Box::pin(released));
    let others = stream::or(Box::pin(changed), Box::pin(started_again));
    let mut reports = stream::or(Box::pin(keys), Box::pin(others));
    loop {
        let check = key.next_check().map_or_else(Timer::never, Timer::at);
        let silence = async {
            check.await;
            Some(Report::Silence)
        };
        let now = Instant::now;
        let event = match future::or(reports.next(), silence).await {
            Some(Report::Pressed(id)) => action(&id).and_then(|action| key.press(action, now())),
            Some(Report::Released(id)) => action(&id).and_then(|action| key.release(action)),
            Some(Report::Silence) => key.check(now()),
            Some(Report::Changed(shortcuts)) => {
                remember_names(&shortcuts);
                None
            }
            Some(Report::PortalStartedAgain) | None => return Ok(SessionEnd::PortalStartedAgain),
        };
        if let Some(event) = event {
            on_event(event);
        }
    }
}

/// What the desktop says about a shortcut, by its name.
enum Report {
    Pressed(String),
    Released(String),
    /// The user has chosen other keys in the desktop's settings.
    Changed(Vec<Shortcut>),
    /// A key that repeated itself doesn't do that any more.
    Silence,
    PortalStartedAgain,
}

fn id(action: ShortcutAction) -> &'static str {
    match action {
        ShortcutAction::DictateEnglish => "dictate-english",
        ShortcutAction::DictateTanglish => "dictate-tanglish",
        ShortcutAction::RecordMeeting => "record-meeting",
    }
}

fn action(name: &str) -> Option<ShortcutAction> {
    ShortcutAction::ALL.into_iter().find(|&action| id(action) == name)
}

/// The keys to suggest to the desktop, as the "shortcuts" standard writes them. A desktop doesn't take a modifier key on its
/// own, so a letter goes with it.
fn trigger(wanted: &WantedShortcut) -> String {
    let shortcut = &wanted.shortcut;
    if shortcut.is_single_modifier() {
        let letter = match wanted.action {
            ShortcutAction::DictateEnglish => "e",
            ShortcutAction::DictateTanglish => "t",
            ShortcutAction::RecordMeeting => "m",
        };
        return format!("LOGO+ALT+{letter}");
    }
    let names =
        [(Modifier::Control, "CTRL"), (Modifier::Alt, "ALT"), (Modifier::Shift, "SHIFT"), (Modifier::Super, "LOGO")];
    let modifiers = names.into_iter().filter(|(modifier, _)| shortcut.has(*modifier)).map(|(_, name)| name.to_owned());
    modifiers.chain([key_name(shortcut.key)]).collect::<Vec<_>>().join("+")
}

/// The name of the key's symbol in the X server, without its prefix.
fn key_name(key: Key) -> String {
    let code = key.code;
    let known = [
        ("Space", "space"),
        ("Enter", "Return"),
        ("Backspace", "BackSpace"),
        ("ArrowLeft", "Left"),
        ("ArrowRight", "Right"),
        ("ArrowUp", "Up"),
        ("ArrowDown", "Down"),
        ("PageUp", "Page_Up"),
        ("PageDown", "Page_Down"),
        ("Minus", "minus"),
        ("Equal", "equal"),
        ("BracketLeft", "bracketleft"),
        ("BracketRight", "bracketright"),
        ("Backslash", "backslash"),
        ("Semicolon", "semicolon"),
        ("Quote", "apostrophe"),
        ("Backquote", "grave"),
        ("Comma", "comma"),
        ("Period", "period"),
        ("Slash", "slash"),
        ("IntlBackslash", "less"),
        ("NumLock", "Num_Lock"),
    ];
    if let Some((_, name)) = known.iter().find(|(known, _)| *known == code) {
        return (*name).to_owned();
    }
    code.strip_prefix("Key")
        .map(str::to_lowercase)
        .or_else(|| code.strip_prefix("Digit").map(str::to_owned))
        .or_else(|| code.strip_prefix("Numpad").map(|key| format!("KP_{key}")))
        .unwrap_or_else(|| code.to_owned())
}

fn names_file() -> PathBuf {
    storage::folder().join("desktop-shortcuts.json")
}

/// The window can't ask the desktop for them, because the session belongs to the waiting app.
fn remember_names(shortcuts: &[Shortcut]) {
    let names: BTreeMap<&str, String> =
        shortcuts.iter().map(|shortcut| (shortcut.id(), readable(shortcut.trigger_description()))).collect();
    if let Ok(content) = serde_json::to_vec(&names) {
        drop(fs::write(names_file(), content));
        main_loop::request(SystemEvent::KeysChosen);
    }
}

/// GNOME writes "Press <Alt><Super>e".
fn readable(description: &str) -> String {
    let Some(start) = description.find('<') else {
        return description.strip_prefix("Press ").unwrap_or(description).to_owned();
    };
    let keys = description[start..].split_whitespace().next().unwrap_or_default();
    let names = keys.split(['<', '>']).filter(|name| !name.is_empty()).map(|name| match name {
        "Control" | "Primary" => "Ctrl".to_owned(),
        letter if letter.chars().count() == 1 => letter.to_uppercase(),
        name => name.to_owned(),
    });
    names.collect::<Vec<_>>().join("+")
}

pub fn watches_keys() -> bool {
    block_on(GlobalShortcuts::new()).is_ok()
}

/// How the desktop describes the keys that the user has chosen there.
pub fn key_names() -> HashMap<ShortcutAction, String> {
    let names: BTreeMap<String, String> =
        fs::read(names_file()).ok().and_then(|content| serde_json::from_slice(&content).ok()).unwrap_or_default();
    let chosen = names.into_iter().filter(|(_, name)| !name.is_empty());
    chosen.filter_map(|(id, name)| Some((action(&id)?, name))).collect()
}

// MARK: - Pressing keys

/// A key press takes a moment to arrive, and the process that sent it may end right after.
const TIME_TO_ARRIVE: Duration = Duration::from_millis(100);

/// The desktop's proof that the user has allowed it.
fn permission_file() -> PathBuf {
    storage::folder().join("paste-permission")
}

pub fn may_press_keys() -> bool {
    virtual_keyboard::is_available() || permission_file().is_file()
}

/// Presses the keys together, and lets them go again.
pub fn press(keys: &[u16]) {
    if !virtual_keyboard::press(keys) {
        drop(block_on(press_through_portal(keys)));
    }
    thread::sleep(TIME_TO_ARRIVE);
}

/// Shows the question of the desktop. This takes until the user has answered.
pub fn ask_to_press_keys() -> Result<(), Failure> {
    block_on(press_through_portal(&[])).map_err(|_| Failure::new("Your desktop didn’t allow it."))
}

async fn press_through_portal(keys: &[u16]) -> ashpd::Result<()> {
    introduce_tom().await;
    let portal = RemoteDesktop::new().await?;
    let session = portal.create_session(ashpd::desktop::CreateSessionOptions::default()).await?;
    let known_permission = fs::read_to_string(permission_file()).ok();
    let options = SelectDevicesOptions::default()
        .set_devices(DeviceType::KEYBOARD)
        .set_persist_mode(PersistMode::ExplicitlyRevoked)
        .set_restore_token(known_permission.as_deref());
    portal.select_devices(&session, options).await?.response()?;
    let allowed = portal.start(&session, None, StartOptions::default()).await?.response()?;
    // Every permission is good for one time, and comes with the next one.
    match allowed.restore_token() {
        Some(token) => drop(fs::write(permission_file(), token)),
        None => drop(fs::remove_file(permission_file())),
    }
    let no_options = NotifyKeyboardKeycodeOptions::default;
    for &key in keys {
        portal.notify_keyboard_keycode(&session, key.into(), KeyState::Pressed, no_options()).await?;
    }
    for &key in keys.iter().rev() {
        portal.notify_keyboard_keycode(&session, key.into(), KeyState::Released, no_options()).await?;
    }
    // Until then, GNOME shows that somebody controls the computer.
    session.close().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_keys_in_the_words_of_the_standard() {
        let trigger = |shortcut: &str, action| {
            trigger(&WantedShortcut { shortcut: shortcut.parse().unwrap(), action, is_held: true })
        };
        assert_eq!(trigger("ControlRight", ShortcutAction::DictateEnglish), "LOGO+ALT+e");
        assert_eq!(trigger("Control+Shift+KeyD", ShortcutAction::DictateTanglish), "CTRL+SHIFT+d");
        assert_eq!(trigger("Super+F5", ShortcutAction::RecordMeeting), "LOGO+F5");
        assert_eq!(trigger("Alt+Digit1", ShortcutAction::RecordMeeting), "ALT+1");
        assert_eq!(trigger("Alt+NumpadAdd", ShortcutAction::RecordMeeting), "ALT+KP_Add");
    }

    #[test]
    fn makes_the_names_of_keys_readable() {
        for (description, name) in [
            ("Press <Alt><Super>e", "Alt+Super+E"),
            ("<Control><Shift>F5 drücken", "Ctrl+Shift+F5"),
            ("Press F9", "F9"),
            ("Meta+Alt+E", "Meta+Alt+E"),
            ("", ""),
        ] {
            assert_eq!(readable(description), name);
        }
    }

    #[test]
    fn finds_every_action_again() {
        for wanted in ShortcutAction::ALL {
            assert_eq!(action(id(wanted)), Some(wanted));
        }
    }
}
