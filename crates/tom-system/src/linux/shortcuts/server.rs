//! Keys as the X server reports them.

use std::ops::RangeInclusive;
use std::sync::{Arc, PoisonError};
use std::thread;
use std::time::Instant;

use tom_core::keys::{Key, Modifier};
use tom_core::lone_keys::KeyEvent;
use tom_core::shortcut::Shortcut;
use x11rb::errors::ReplyError;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{ConnectionExt as _, Device, EventMask, XIEventMask};
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, ModMask};
use x11rb::protocol::xtest::ConnectionExt as _;

use super::Watch;
use crate::shortcuts::WantedShortcut;
use crate::system::x11::{Display, FIRST_KEY};

/// Caps Lock and Num Lock count as modifiers here, but must not make a difference.
const IGNORED: [ModMask; 2] = [ModMask::LOCK, ModMask::M2];

/// The symbols of both Meta, Alt and Super keys.
const MENU_KEYS: RangeInclusive<u32> = 0xFFE7..=0xFFEC;
/// Linux uses the first number for no key at all.
const NO_KEY: u8 = FIRST_KEY as u8;

/// Takes two connections to the server. It doesn't report a key with raw events to the one that has grabbed it.
pub fn watch(keys: Display, grabs: Arc<Display>, watch: Watch) {
    thread::spawn(move || drop(follow(&keys, &watch)));
    // Otherwise the server would collect what nobody reads.
    thread::spawn(move || while grabs.next_event(None).is_ok() {});
}

/// Raw events arrive whatever window has the focus.
fn follow(display: &Display, watch: &Watch) -> Result<(), ReplyError> {
    display.connection.xinput_xi_query_version(2, 2)?.reply()?;
    let mask = XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_KEY_RELEASE | XIEventMask::RAW_BUTTON_PRESS;
    let masks = [EventMask { deviceid: Device::ALL_MASTER.into(), mask: vec![mask] }];
    display.connection.xinput_xi_select_events(display.root(), &masks)?.check()?;
    loop {
        let next_check = watch.keys.lock().unwrap_or_else(PoisonError::into_inner).lone.next_check();
        let event = display.next_event(next_check)?;
        let mut menu_key = None;
        watch.report(|keys| {
            let now = Instant::now();
            let mut events: Vec<KeyEvent> = keys.lone.check(now).into_iter().collect();
            events.extend(match event {
                Some(Event::XinputRawKeyPress(press)) => match key(press.detail) {
                    Some(key) => keys.press(key, now),
                    None if press.detail == u32::from(NO_KEY) => Vec::new(),
                    None => keys.lone.press_other(now).into_iter().collect(),
                },
                Some(Event::XinputRawKeyRelease(release)) => {
                    key(release.detail).map_or_default(|key| keys.release(key))
                }
                Some(Event::XinputRawButtonPress(_)) => keys.lone.press_other(now).into_iter().collect(),
                _ => Vec::new(),
            });
            menu_key = keys.take_menu_key();
            events
        });
        if let Some(key) = menu_key {
            keep_menus_closed(display, key)?;
        }
    }
}

fn keep_menus_closed(display: &Display, key: Key) -> Result<(), ReplyError> {
    // An X server on another system may have a real key at the place of none.
    if opens_menu(display, key) && symbol(display, NO_KEY).is_none() {
        for kind in [KEY_PRESS_EVENT, KEY_RELEASE_EVENT] {
            display.connection.xtest_fake_input(kind, NO_KEY, 0, display.root(), 0, 0, 0)?;
        }
    }
    Ok(())
}

fn key(code: u32) -> Option<Key> {
    Key::with_linux_code(u16::try_from(code).ok()?.checked_sub(FIRST_KEY)?)
}

/// Keeps the keys of combinations from the app in front. Returns the ones that another program has already taken.
pub fn grab(display: &Display, wanted: &[WantedShortcut]) -> Vec<Shortcut> {
    let combinations = wanted.iter().map(|wanted| &wanted.shortcut).filter(|shortcut| !shortcut.is_single_modifier());
    let refused = combinations.filter(|shortcut| {
        let code = (shortcut.key.linux + FIRST_KEY) as u8;
        with_ignored(modifiers(shortcut)).into_iter().any(|modifiers| {
            let grab =
                display.connection.grab_key(false, display.root(), modifiers, code, GrabMode::ASYNC, GrabMode::ASYNC);
            grab.is_err() || grab.is_ok_and(|grab| grab.check().is_err())
        })
    });
    refused.cloned().collect()
}

pub fn ungrab(display: &Display) {
    let everything = u8::from(x11rb::protocol::xproto::Grab::ANY);
    if let Ok(request) = display.connection.ungrab_key(everything, display.root(), ModMask::ANY) {
        drop(request.check());
    }
}

fn with_ignored(modifiers: ModMask) -> [ModMask; 4] {
    let [caps, num] = IGNORED;
    [modifiers, modifiers | caps, modifiers | num, modifiers | caps | num]
}

fn modifiers(shortcut: &Shortcut) -> ModMask {
    let known = [
        (Modifier::Control, ModMask::CONTROL),
        (Modifier::Alt, ModMask::M1),
        (Modifier::Shift, ModMask::SHIFT),
        (Modifier::Super, ModMask::M4),
    ];
    known
        .into_iter()
        .filter(|(modifier, _)| shortcut.has(*modifier))
        .fold(ModMask::default(), |all, (_, mask)| all | mask)
}

/// Whether the key is Alt or Super with the user's layout. Others have the Compose key in its place, which another key would
/// disturb, or one for more letters.
pub fn opens_menu(display: &Display, key: Key) -> bool {
    symbol(display, (key.linux + FIRST_KEY) as u8).is_some_and(|symbol| MENU_KEYS.contains(&symbol))
}

/// What the key stands for without any modifier.
pub fn symbol(display: &Display, code: u8) -> Option<u32> {
    let answer = display.connection.get_keyboard_mapping(code, 1).ok()?.reply().ok()?;
    answer.keysyms.first().copied().filter(|&symbol| symbol != 0)
}
