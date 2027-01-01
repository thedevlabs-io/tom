//! What a Wayland desktop does for apps that ask: it watches keys for them, and lets them press some.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use ashpd::desktop::PersistMode;
use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut, Shortcut};
use ashpd::desktop::remote_desktop::{
    DeviceType, KeyState, NotifyKeyboardKeycodeOptions, RemoteDesktop, SelectDevicesOptions, StartOptions,
};
use async_channel::Sender;
use futures_lite::future::{self, block_on};
use futures_lite::{StreamExt, stream};
use tom_core::Failure;
use tom_core::keys::{Key, Modifier};
use tom_core::lone_keys::KeyEvent;
use tom_core::shortcut::ShortcutAction;
use tom_core::storage;

use super::desktop::APP_ID;
use super::virtual_keyboard;
use crate::shortcuts::{DesktopKey, WantedShortcut};

type OnEvent = Arc<dyn Fn(KeyEvent) + Send + Sync>;

// MARK: - Watching keys

/// Shortcuts that the desktop watches until this is dropped.
pub struct PortalShortcuts {
    _stop: Sender<()>,
}

/// The desktop may ask the user, and lets them choose other keys.
pub fn watch_shortcuts(wanted: &[WantedShortcut], on_event: OnEvent) -> Option<PortalShortcuts> {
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
    thread::spawn(move || {
        let until_stopped = async {
            // It ends when the other side is dropped, and the session with it.
            stopped.recv().await.ok();
            Ok(())
        };
        if block_on(future::or(follow(&shortcuts, &on_event), until_stopped)).is_err() {
            drop(fs::remove_file(names_file()));
        }
    });
    Some(PortalShortcuts { _stop: stop })
}

/// A desktop wants to know which app asks, and some refuse without that. Older ones find it out by themselves.
async fn introduce_tom() {
    if let Ok(id) = APP_ID.parse() {
        drop(ashpd::register_host_app(id).await);
    }
}

async fn follow(shortcuts: &[NewShortcut], on_event: &OnEvent) -> ashpd::Result<()> {
    introduce_tom().await;
    let portal = GlobalShortcuts::new().await?;
    let session = portal.create_session(ashpd::desktop::CreateSessionOptions::default()).await?;
    let pressed = portal.receive_activated().await?.map(|event| (event.shortcut_id().to_owned(), true));
    let released = portal.receive_deactivated().await?.map(|event| (event.shortcut_id().to_owned(), false));
    let bound = portal.bind_shortcuts(&session, shortcuts, None, BindShortcutsOptions::default()).await?.response()?;
    remember_names(bound.shortcuts());
    let mut events = stream::or(Box::pin(pressed), Box::pin(released));
    while let Some((id, is_pressed)) = events.next().await {
        if let Some(action) = action(&id) {
            on_event(if is_pressed { KeyEvent::Pressed(action) } else { KeyEvent::Released(action) });
        }
    }
    Ok(())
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
    ];
    if let Some((_, name)) = known.iter().find(|(known, _)| *known == code) {
        return (*name).to_owned();
    }
    code.strip_prefix("Key")
        .map(str::to_lowercase)
        .or_else(|| code.strip_prefix("Digit").map(str::to_owned))
        .unwrap_or_else(|| code.to_owned())
}

fn names_file() -> PathBuf {
    storage::folder().join("desktop-shortcuts.json")
}

/// The window can't ask the desktop itself, because the session belongs to the waiting app.
fn remember_names(shortcuts: &[Shortcut]) {
    let names: BTreeMap<&str, &str> =
        shortcuts.iter().map(|shortcut| (shortcut.id(), shortcut.trigger_description())).collect();
    if let Ok(content) = serde_json::to_vec(&names) {
        drop(fs::write(names_file(), content));
    }
}

/// The keys that the desktop watches for Tom, or nothing if it doesn't do that.
pub fn watched_keys() -> Option<HashMap<ShortcutAction, DesktopKey>> {
    let names: BTreeMap<String, String> = serde_json::from_slice(&fs::read(names_file()).ok()?).ok()?;
    let keys = names.into_iter().filter_map(|(id, name)| {
        let name = if name.is_empty() { "No key yet".to_owned() } else { name };
        Some((action(&id)?, DesktopKey::Watched(name)))
    });
    Some(keys.collect())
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
    Ok(())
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
    }

    #[test]
    fn finds_every_action_again() {
        for wanted in ShortcutAction::ALL {
            assert_eq!(action(id(wanted)), Some(wanted));
        }
    }
}
