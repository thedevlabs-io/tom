//! The shortcuts, which work in every app.
//!
//! Windows reports every key to a window that asks for it, without slowing down the keyboard as a hook would. Combinations are
//! registered, so that they don't reach the app in front. Windows then says when one is pressed, but not when it is let go.

use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use tom_core::keys::{Key, Modifier};
use tom_core::lone_keys::KeyEvent;
use tom_core::shortcut::{Shortcut, ShortcutAction};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_CHAR, MAPVK_VSC_TO_VK, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    MapVirtualKeyW, RegisterHotKey, SendInput, UnregisterHotKey, VIRTUAL_KEY, VK_CONTROL, VK_LBUTTON, VK_LCONTROL,
    VK_LMENU, VK_LSHIFT, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_SHIFT,
};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RAWKEYBOARD, RID_INPUT, RIDEV_INPUTSINK,
    RIM_TYPEKEYBOARD, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    KillTimer, PostMessageW, SetTimer, WINDOW_EX_STYLE, WM_APP, WM_HOTKEY, WM_INPUT, WM_TIMER, WS_OVERLAPPED,
};

use super::window::{self, Message};
use crate::keys::Keys;
use crate::shortcuts::{KeyWatcher, WantedShortcut};

const REGISTER: u32 = WM_APP;
const CHECK: usize = 1;
const LOOK_AT_HELD_KEY: usize = 2;
/// In milliseconds.
const TIME_BETWEEN_LOOKS: u32 = 50;
/// In the numbers of USB devices.
const GENERAL_DEVICES: u16 = 1;
const KEYBOARDS: u16 = 6;
/// Flags of a key event.
const IS_RELEASE: u16 = 1;
const IS_EXTRA: u16 = 2;
/// Only the Pause key has it. It would look like the left Ctrl key.
const IS_PAUSE: u16 = 4;
const PLACE_OF_RIGHT_SHIFT: u16 = 0x36;
/// No keyboard has this key, and no app does anything with it.
const NO_KEY: u16 = 0xE8;
/// On many layouts, the right Alt key first presses the left Ctrl key, which nobody has touched.
const TIME_OF_FALSE_CONTROL: Duration = Duration::from_millis(5);

pub struct Shortcuts {
    window: Option<SharedWindow>,
}

/// A window that other threads only send messages to.
#[derive(Clone, Copy)]
struct SharedWindow(HWND);

// SAFETY: Windows takes messages for a window from every thread.
unsafe impl Send for SharedWindow {}

/// What the thread of the keys is asked to do, and where it says which shortcuts Windows refused.
struct Request {
    wanted: Vec<WantedShortcut>,
    refused: Sender<Vec<Shortcut>>,
}

impl Shortcuts {
    pub fn new(on_event: impl Fn(KeyEvent) + Send + Sync + 'static) -> Self {
        let (sender, created) = mpsc::channel();
        thread::spawn(move || {
            let mut watch = Watch {
                keys: Keys::default(),
                codes: Vec::new(),
                on_event: Box::new(on_event),
                combinations: Vec::new(),
                left_control: None,
            };
            let window = window::create("io.thedevlabs.tom.keys", WS_OVERLAPPED, WINDOW_EX_STYLE(0), move |message| {
                watch.handle(message)
            });
            let _ = sender.send(window.ok().filter(|&window| listen(window)).map(SharedWindow));
            window::run();
        });
        Self { window: created.recv().ok().flatten() }
    }

    /// Replaces the current shortcuts. Returns the ones that other apps already use.
    pub fn register(&mut self, wanted: &[WantedShortcut]) -> Vec<Shortcut> {
        let Some(SharedWindow(window)) = self.window else { return Vec::new() };
        let (refused, answer) = mpsc::channel();
        let request = Box::into_raw(Box::new(Request { wanted: wanted.to_vec(), refused }));
        // SAFETY: the other thread takes the request back into a box.
        if unsafe { PostMessageW(Some(window), REGISTER, WPARAM(0), LPARAM(request as isize)) }.is_err() {
            // SAFETY: nobody else has it.
            drop(unsafe { Box::from_raw(request) });
            return Vec::new();
        }
        answer.recv().unwrap_or_default()
    }

    pub fn unregister(&mut self) {
        self.register(&[]);
    }
}

fn listen(window: HWND) -> bool {
    let keyboards = RAWINPUTDEVICE {
        usUsagePage: GENERAL_DEVICES,
        usUsage: KEYBOARDS,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: window,
    };
    // SAFETY: the size is that of the structure.
    unsafe { RegisterRawInputDevices(&[keyboards], size_of::<RAWINPUTDEVICE>() as u32) }.is_ok()
}

/// Lives on the thread of the keys.
struct Watch {
    keys: Keys,
    /// The keys that are down, and what Windows takes them for. That depends on the layout: on a Korean one, the right Alt key
    /// switches between the letters.
    codes: Vec<(Key, u16)>,
    on_event: Box<dyn Fn(KeyEvent)>,
    /// What the registered combinations do. Windows knows them by their place here.
    combinations: Vec<ShortcutAction>,
    left_control: Option<Instant>,
}

impl Watch {
    fn handle(&mut self, message: Message) -> Option<LRESULT> {
        match message.id {
            WM_INPUT => {
                if let Some(event) = key_event(HRAWINPUT(message.second.0 as *mut _)) {
                    self.take(message.window, &event);
                }
                // Windows has to clean up after this message.
                return None;
            }
            WM_TIMER if message.first.0 == CHECK => self.check(message.window),
            WM_TIMER if message.first.0 == LOOK_AT_HELD_KEY => self.look_at_held_key(message.window),
            WM_HOTKEY => self.take_combination(message.window, message.first.0),
            REGISTER => {
                // SAFETY: `register` sent it, and has given it away.
                let request = unsafe { Box::from_raw(message.second.0 as *mut Request) };
                let _ = request.refused.send(self.register(message.window, &request.wanted));
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn register(&mut self, window: HWND, wanted: &[WantedShortcut]) -> Vec<Shortcut> {
        for id in 0..self.combinations.len() {
            // SAFETY: this thread registered it.
            drop(unsafe { UnregisterHotKey(Some(window), id as i32) });
        }
        self.keys.watch(wanted);
        let combinations: Vec<_> = wanted.iter().filter(|wanted| !wanted.shortcut.is_single_modifier()).collect();
        self.combinations = combinations.iter().map(|wanted| wanted.action).collect();
        let refused = combinations.iter().map(|wanted| &wanted.shortcut).zip(0..).filter(|(shortcut, id)| {
            // SAFETY: the window belongs to this thread.
            unsafe { RegisterHotKey(Some(window), *id, modifiers(shortcut), virtual_key(shortcut.key)) }.is_err()
        });
        refused.map(|(shortcut, _)| shortcut.clone()).collect()
    }

    fn take_combination(&mut self, window: HWND, id: usize) {
        let Some(&action) = self.combinations.get(id) else { return };
        self.keys.press_combination(action, Instant::now()).into_iter().for_each(&self.on_event);
        self.follow_held_key(window);
    }

    fn look_at_held_key(&mut self, window: HWND) {
        match self.keys.held_key() {
            Some(key) if is_down(&self.codes, key) => return,
            Some(key) => self.keys.release(key).into_iter().for_each(&self.on_event),
            None => {}
        }
        // SAFETY: the window belongs to this thread.
        drop(unsafe { KillTimer(Some(window), LOOK_AT_HELD_KEY) });
    }

    fn take(&mut self, window: HWND, event: &RAWKEYBOARD) {
        let (now, is_pressed) = (Instant::now(), event.Flags & IS_RELEASE == 0);
        self.notice_clicks(now);
        let Some(key) = key_of(event) else {
            if is_pressed {
                // It still makes a combination of the key that is down.
                self.keys.lone.press_other(now).into_iter().for_each(&self.on_event);
            }
            return;
        };
        self.codes.retain(|(other, _)| *other != key);
        if is_pressed && key.code == "ControlLeft" {
            self.left_control = Some(now);
        } else if is_pressed
            && key.code == "AltRight"
            && let Some(control) = Key::with_code("ControlLeft")
            && self.left_control.is_some_and(|time| now - time < TIME_OF_FALSE_CONTROL)
        {
            self.keys.release(control);
        }
        if is_pressed {
            self.codes.push((key, exact_code(event)));
            self.keys.forget_released(|key| is_down(&self.codes, key));
        }
        let events = if is_pressed { self.keys.press(key, now) } else { self.keys.release(key) };
        events.into_iter().for_each(&self.on_event);
        if self.keys.take_menu_key().is_some() {
            press(&[(NO_KEY, true), (NO_KEY, false)]);
        }
        self.wait_for_check(window);
        self.follow_held_key(window);
    }

    fn wait_for_check(&self, window: HWND) {
        if let Some(check) = self.keys.lone.next_check() {
            let time = check.saturating_duration_since(Instant::now()).as_millis() as u32 + 1;
            // SAFETY: the window belongs to this thread.
            unsafe { SetTimer(Some(window), CHECK, time, None) };
        }
    }

    /// The release of a key gets lost when the screen is locked, or when Windows asks for the administrator. The microphone
    /// must not stay on then.
    fn follow_held_key(&mut self, window: HWND) {
        if self.keys.held_key().is_some() {
            // SAFETY: the window belongs to this thread.
            unsafe { SetTimer(Some(window), LOOK_AT_HELD_KEY, TIME_BETWEEN_LOOKS, None) };
        }
    }

    fn check(&mut self, window: HWND) {
        // SAFETY: as above.
        drop(unsafe { KillTimer(Some(window), CHECK) });
        let now = Instant::now();
        self.notice_clicks(now);
        self.keys.lone.check(now).into_iter().for_each(&self.on_event);
        // Windows may have been a little early.
        self.wait_for_check(window);
    }

    /// Windows would report every movement of the mouse too, so Tom only asks whether it was clicked.
    fn notice_clicks(&mut self, now: Instant) {
        // SAFETY: the call has no preconditions. The lowest bit says whether it was pressed since the last time.
        let was_clicked = unsafe { GetAsyncKeyState(VK_LBUTTON.0.into()) } & 1 != 0;
        if was_clicked {
            self.keys.lone.press_other(now).into_iter().for_each(&self.on_event);
        }
    }
}

fn is_down(codes: &[(Key, u16)], key: Key) -> bool {
    let code = codes.iter().find(|(other, _)| *other == key).map(|(_, code)| u32::from(*code));
    // SAFETY: the call has no preconditions. The highest bit says whether the key is down.
    unsafe { GetAsyncKeyState(code.unwrap_or_else(|| virtual_key(key)) as i32) < 0 }
}

/// What a raw event says about a key that somebody has pressed or let go.
fn key_event(handle: HRAWINPUT) -> Option<RAWKEYBOARD> {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    // SAFETY: the size is that of the structure, and events of keyboards fit into it.
    let length = unsafe {
        let place = Some((&raw mut input).cast());
        GetRawInputData(handle, RID_INPUT, place, &raw mut size, size_of::<RAWINPUTHEADER>() as u32)
    };
    if length == u32::MAX || input.header.dwType != RIM_TYPEKEYBOARD.0 {
        return None;
    }
    // SAFETY: the kind of the event says that it is one of a keyboard.
    let event = unsafe { input.data.keyboard };
    // Tom presses this one itself.
    (event.VKey != NO_KEY).then_some(event)
}

/// Nothing if Tom doesn't know the key.
fn key_of(event: &RAWKEYBOARD) -> Option<Key> {
    let is_pause = event.Flags & IS_PAUSE != 0;
    key_at(event.MakeCode, event.Flags & IS_EXTRA != 0).filter(|_| !is_pause)
}

/// What Windows takes the key for. Raw events don't say which of the two Shift, Ctrl or Alt keys it was.
fn exact_code(event: &RAWKEYBOARD) -> u16 {
    let is_right = event.Flags & IS_EXTRA != 0;
    let (left, right) = match VIRTUAL_KEY(event.VKey) {
        VK_SHIFT if event.MakeCode == PLACE_OF_RIGHT_SHIFT => return VK_RSHIFT.0,
        VK_SHIFT => return VK_LSHIFT.0,
        VK_CONTROL => (VK_LCONTROL, VK_RCONTROL),
        VK_MENU => (VK_LMENU, VK_RMENU),
        code => return code.0,
    };
    if is_right { right.0 } else { left.0 }
}

/// The key at a place on the keyboard, whatever letter the layout puts there. Windows and Linux number the places of the first
/// keyboards in the same way. What came later has numbers of its own.
fn key_at(place: u16, is_extra: bool) -> Option<Key> {
    let code = match (place, is_extra) {
        (0x01..=0x58, false) => place,
        // From F13 to F20.
        (0x64..=0x6B, false) => place - 0x64 + 183,
        (_, true) => EXTRA_KEYS.iter().find(|(windows, _)| *windows == place)?.1,
        _ => return None,
    };
    Key::with_linux_code(code)
}

/// The places of Windows, with the numbers that Linux gives them.
const EXTRA_KEYS: [(u16, u16); 16] = [
    (0x1C, 96),
    (0x1D, 97),
    (0x35, 98),
    (0x38, 100),
    (0x47, 102),
    (0x48, 103),
    (0x49, 104),
    (0x4B, 105),
    (0x4D, 106),
    (0x4F, 107),
    (0x50, 108),
    (0x51, 109),
    (0x52, 110),
    (0x53, 111),
    (0x5B, 125),
    (0x5C, 126),
];

/// The number that Windows gives the key with the current layout. On a French keyboard, A and Q change places.
fn virtual_key(key: Key) -> u32 {
    if !key.is_character() {
        return key.windows.into();
    }
    // SAFETY: the call has no preconditions.
    unsafe { MapVirtualKeyW(key.linux.into(), MAPVK_VSC_TO_VK) }
}

/// Presses and releases keys, by their Windows numbers.
pub fn press(strokes: &[(u16, bool)]) {
    let inputs: Vec<INPUT> = strokes
        .iter()
        .map(|&(key, is_press)| {
            let flags = if is_press { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP };
            let event = KEYBDINPUT { wVk: VIRTUAL_KEY(key), dwFlags: flags, ..KEYBDINPUT::default() };
            INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: event } }
        })
        .collect();
    // SAFETY: the size is that of the structure.
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

fn modifiers(shortcut: &Shortcut) -> HOT_KEY_MODIFIERS {
    let known = [
        (Modifier::Control, MOD_CONTROL),
        (Modifier::Alt, MOD_ALT),
        (Modifier::Shift, MOD_SHIFT),
        (Modifier::Super, MOD_WIN),
    ];
    let wanted = known.into_iter().filter(|(modifier, _)| shortcut.has(*modifier));
    wanted.fold(MOD_NOREPEAT, |all, (_, modifier)| all | modifier)
}

/// Windows says so itself when Tom registers a shortcut.
pub fn is_used_by_system(_: &Shortcut) -> bool {
    false
}

/// What the key types with the current keyboard layout.
pub fn letter(key: Key) -> Option<String> {
    // SAFETY: the call has no preconditions. The highest bit marks a key for accents.
    let letter = unsafe { MapVirtualKeyW(virtual_key(key), MAPVK_VK_TO_CHAR) } & 0x7FFF_FFFF;
    char::from_u32(letter).filter(|letter| *letter != '\0' && !letter.is_control()).map(String::from)
}

pub fn key_watcher() -> KeyWatcher {
    KeyWatcher::Tom
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_HANGUL;

    use super::*;

    #[test]
    fn knows_keys_by_their_place() {
        let code = |place, is_extra| key_at(place, is_extra).map(|key| key.code);
        assert_eq!(
            [(0x10, false), (0x1D, false), (0x1D, true), (0x38, true)].map(|(place, is_extra)| code(place, is_extra)),
            [Some("KeyQ"), Some("ControlLeft"), Some("ControlRight"), Some("AltRight"),]
        );
        assert_eq!(
            (code(0x3F, false), code(0x64, false), code(0x36, false)),
            (Some("F5"), Some("F13"), Some("ShiftRight"))
        );
        // Windows adds a Shift to some keys that nobody has pressed.
        assert_eq!((code(0x2A, true), code(0, false)), (None, None));
    }

    #[test]
    fn knows_what_windows_takes_a_key_for() {
        let code = |place, flags, code: VIRTUAL_KEY| {
            exact_code(&RAWKEYBOARD { MakeCode: place, Flags: flags, VKey: code.0, ..RAWKEYBOARD::default() })
        };
        assert_eq!((code(0x1D, 0, VK_CONTROL), code(0x1D, IS_EXTRA, VK_CONTROL)), (VK_LCONTROL.0, VK_RCONTROL.0));
        assert_eq!((code(0x38, IS_EXTRA, VK_MENU), code(0x36, 0, VK_SHIFT)), (VK_RMENU.0, VK_RSHIFT.0));
        // The right Alt key of a Korean layout.
        assert_eq!(code(0x38, IS_EXTRA, VK_HANGUL), VK_HANGUL.0);
    }
}
