//! The shortcuts, which work in every app. macOS allows them without any permission.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::rc::Rc;
use std::time::Instant;

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchTime, MainThreadBound};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSApplication, NSEvent, NSEventMask, NSEventModifierFlags};
use objc2_core_foundation::{CFArray, CFBoolean, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};
use tom_core::keys::{Key, Modifier};
use tom_core::lone_keys::{KeyEvent, LoneKey, LoneKeys, SHORTEST_HOLD};
use tom_core::shortcut::{Shortcut, ShortcutAction};

use super::main_loop::first_thread;
use crate::shortcuts::{KeyWatcher, WantedShortcut};

pub struct Shortcuts {
    state: Rc<State>,
    hot_keys: Vec<HotKeyRef>,
    /// They end with the process.
    _monitors: Vec<Option<Retained<AnyObject>>>,
}

struct State {
    on_event: Box<dyn Fn(KeyEvent)>,
    keys: RefCell<Keys>,
}

#[derive(Default)]
struct Keys {
    lone: LoneKeys,
    modifiers: ModifiersDown,
    other_presses: u32,
}

impl Shortcuts {
    pub fn new(on_event: impl Fn(KeyEvent) + 'static) -> Self {
        let state = Rc::new(State { on_event: Box::new(on_event), keys: RefCell::default() });
        // If the app comes after the handler, macOS never calls it.
        NSApplication::sharedApplication(first_thread());
        listen_for_hot_keys(&state);
        Self { _monitors: monitors(&state), state, hot_keys: Vec::new() }
    }

    /// Replaces the current shortcuts. Returns the ones that macOS refused.
    pub fn register(&mut self, wanted: &[WantedShortcut]) -> Vec<Shortcut> {
        self.unregister();
        let (lone, others): (Vec<_>, Vec<_>) = wanted.iter().partition(|wanted| wanted.shortcut.is_single_modifier());
        let lone = lone.iter().map(|wanted| LoneKey {
            key: wanted.shortcut.key,
            action: wanted.action,
            is_held: wanted.is_held,
        });
        self.state.keys.borrow_mut().lone.watch(lone.collect());
        let mut refused = Vec::new();
        for WantedShortcut { shortcut, action, .. } in others {
            match hot_key(shortcut, *action) {
                Some(hot_key) => self.hot_keys.push(hot_key),
                None => refused.push(shortcut.clone()),
            }
        }
        refused
    }

    pub fn unregister(&mut self) {
        for hot_key in self.hot_keys.drain(..) {
            // SAFETY: it was registered by this process, and only once.
            unsafe { UnregisterEventHotKey(hot_key) };
        }
        self.state.keys.borrow_mut().lone.watch(Vec::new());
    }
}

// MARK: - Modifier keys on their own

/// macOS tells every app about modifier keys without a permission, but not about the other ones.
fn monitors(state: &Rc<State>) -> Vec<Option<Retained<AnyObject>>> {
    let elsewhere = Rc::clone(state);
    let in_other_apps = RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: the event lives until the block returns.
        State::change(&elsewhere, unsafe { event.as_ref() });
    });
    let own = Rc::clone(state);
    let in_tom = RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: as above.
        State::change(&own, unsafe { event.as_ref() });
        event.as_ptr()
    });
    // SAFETY: the second block returns the event that it got, which is still valid.
    let local = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::FlagsChanged, &in_tom) };
    vec![NSEvent::addGlobalMonitorForEventsMatchingMask_handler(NSEventMask::FlagsChanged, &in_other_apps), local]
}

impl State {
    fn change(state: &Rc<Self>, event: &NSEvent) {
        let (code, flags, now) = (event.keyCode(), event.modifierFlags(), Instant::now());
        let Some(key) = Key::with_mac_code(code) else { return };
        let mut keys = state.keys.borrow_mut();
        // What was pressed since the last change comes first.
        let mut events = vec![keys.count_other_presses(now)];
        let was_down = keys.modifiers.is_down(code);
        let is_alone = keys.modifiers.presses_alone(code, flags);
        if keys.modifiers.is_down(code) {
            events.push(keys.lone.press(key, is_alone, now));
        } else if was_down {
            events.push(keys.lone.release(key));
        }
        let must_check = keys.lone.next_check().is_some();
        drop(keys);
        events.into_iter().flatten().for_each(&state.on_event);
        if must_check {
            Self::check_soon(state);
        }
    }

    /// Other keys and clicks aren't reported without a permission, but macOS says how many there were.
    fn check_soon(state: &Rc<Self>) {
        let state = MainThreadBound::new(Rc::clone(state), first_thread());
        let check = move || {
            let state = state.into_inner(first_thread());
            let now = Instant::now();
            let mut keys = state.keys.borrow_mut();
            let events = [keys.count_other_presses(now), keys.lone.check(now)];
            let is_undecided = keys.lone.is_undecided(now);
            drop(keys);
            events.into_iter().flatten().for_each(&state.on_event);
            if is_undecided {
                Self::check_soon(&state);
            }
        };
        let soon = DispatchTime::try_from(SHORTEST_HOLD).unwrap_or(DispatchTime::NOW);
        // It only refuses a time that is too far away.
        let _ = DispatchQueue::main().after(soon, check);
    }
}

impl Keys {
    fn count_other_presses(&mut self, now: Instant) -> Option<KeyEvent> {
        let state = CGEventSourceStateID::CombinedSessionState;
        let presses = [CGEventType::KeyDown, CGEventType::LeftMouseDown]
            .map(|kind| CGEventSource::counter_for_event_type(state, kind))
            .into_iter()
            .fold(0, u32::wrapping_add);
        let is_new = presses != std::mem::replace(&mut self.other_presses, presses);
        if is_new { self.lone.press_other(now) } else { None }
    }
}

/// Follows which modifier keys are down. Without a permission, macOS says that an Option key is down, but not which one.
#[derive(Default)]
struct ModifiersDown(Vec<u16>);

impl ModifiersDown {
    /// Takes the next change of a modifier key. Returns whether it pressed that key while no other one was down.
    fn presses_alone(&mut self, code: u16, flags: NSEventModifierFlags) -> bool {
        self.0.retain(|&key| flag_of(key).is_some_and(|flag| flags.contains(flag)));
        let Some(flag) = flag_of(code).filter(|&flag| flags.contains(flag)) else { return false };
        // The flag stays while the same key on the other side is still down.
        if self.is_down(code) {
            self.0.retain(|&key| key != code);
            return false;
        }
        self.0.push(code);
        self.0.len() == 1 && !flags.intersects(ALL_MODIFIERS.difference(flag))
    }

    fn is_down(&self, code: u16) -> bool {
        self.0.contains(&code)
    }
}

const ALL_MODIFIERS: NSEventModifierFlags = NSEventModifierFlags::Command
    .union(NSEventModifierFlags::Option)
    .union(NSEventModifierFlags::Control)
    .union(NSEventModifierFlags::Shift)
    .union(NSEventModifierFlags::Function);

fn flag_of(code: u16) -> Option<NSEventModifierFlags> {
    let key = Key::with_mac_code(code)?;
    match key.modifier() {
        Some(Modifier::Control) => Some(NSEventModifierFlags::Control),
        Some(Modifier::Alt) => Some(NSEventModifierFlags::Option),
        Some(Modifier::Shift) => Some(NSEventModifierFlags::Shift),
        Some(Modifier::Super) => Some(NSEventModifierFlags::Command),
        None => key.is_modifier().then_some(NSEventModifierFlags::Function),
    }
}

// MARK: - Keys with modifiers

type HotKeyRef = *mut c_void;
type EventRef = *mut c_void;

#[repr(C)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventKind {
    class: u32,
    kind: u32,
}

const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const HOT_KEY_PRESSED: u32 = 5;
const HOT_KEY_RELEASED: u32 = 6;
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
const HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");
const NOT_HANDLED: i32 = -9874;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: unsafe extern "C-unwind" fn(*mut c_void, EventRef, *mut c_void) -> i32,
        count: usize,
        kinds: *const EventKind,
        context: *mut c_void,
        handler_ref: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        key: u32,
        modifiers: u32,
        id: HotKeyId,
        target: *mut c_void,
        options: u32,
        hot_key: *mut HotKeyRef,
    ) -> i32;
    fn UnregisterEventHotKey(hot_key: HotKeyRef) -> i32;
    fn GetEventKind(event: EventRef) -> u32;
    fn GetEventParameter(
        event: EventRef,
        name: u32,
        wanted: u32,
        actual: *mut u32,
        size: usize,
        actual_size: *mut usize,
        value: *mut c_void,
    ) -> i32;
}

pub fn carbon_code(modifier: Modifier) -> u32 {
    match modifier {
        Modifier::Super => 0x100,
        Modifier::Shift => 0x200,
        Modifier::Alt => 0x800,
        Modifier::Control => 0x1000,
    }
}

fn carbon_modifiers(shortcut: &Shortcut) -> u32 {
    Modifier::ALL.into_iter().filter(|&modifier| shortcut.has(modifier)).map(carbon_code).sum()
}

fn hot_key(shortcut: &Shortcut, action: ShortcutAction) -> Option<HotKeyRef> {
    let id = ShortcutAction::ALL.iter().position(|&other| other == action)?;
    let id = HotKeyId { signature: u32::from_be_bytes(*b"TOM "), id: id as u32 };
    let mut hot_key = ptr::null_mut();
    // SAFETY: the pointer for the answer is valid.
    let status = unsafe {
        let (key, modifiers) = (u32::from(shortcut.key.mac), carbon_modifiers(shortcut));
        RegisterEventHotKey(key, modifiers, id, GetApplicationEventTarget(), 0, &raw mut hot_key)
    };
    (status == 0 && !hot_key.is_null()).then_some(hot_key)
}

fn listen_for_hot_keys(state: &Rc<State>) {
    let kinds = [HOT_KEY_PRESSED, HOT_KEY_RELEASED].map(|kind| EventKind { class: KEYBOARD, kind });
    // SAFETY: the handler keeps the state alive for as long as the process lives.
    unsafe {
        let context = Rc::into_raw(Rc::clone(state)).cast_mut().cast();
        InstallEventHandler(
            GetApplicationEventTarget(),
            handle_hot_key,
            kinds.len(),
            kinds.as_ptr(),
            context,
            ptr::null_mut(),
        );
    }
}

/// Called on the first thread.
unsafe extern "C-unwind" fn handle_hot_key(_: *mut c_void, event: EventRef, context: *mut c_void) -> i32 {
    let mut id = HotKeyId { signature: 0, id: 0 };
    // SAFETY: the event carries a HotKeyId, and the context is the state that `listen_for_hot_keys` gave.
    let (status, kind, state) = unsafe {
        let size = size_of::<HotKeyId>();
        let answer = (&raw mut id).cast();
        let status =
            GetEventParameter(event, DIRECT_OBJECT, HOT_KEY_ID, ptr::null_mut(), size, ptr::null_mut(), answer);
        (status, GetEventKind(event), &*context.cast::<State>())
    };
    let Some(&action) = ShortcutAction::ALL.get(id.id as usize).filter(|_| status == 0) else { return NOT_HANDLED };
    (state.on_event)(if kind == HOT_KEY_PRESSED { KeyEvent::Pressed(action) } else { KeyEvent::Released(action) });
    0
}

// MARK: - Names and other uses

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: *const c_void;
    fn CopySymbolicHotKeys(list: *mut *const CFArray) -> i32;
    fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> *mut CFType;
    fn TISGetInputSourceProperty(source: *const CFType, key: *const c_void) -> *const CFData;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const u8,
        key: u16,
        action: u16,
        modifiers: u32,
        keyboard: u32,
        options: u32,
        dead_keys: *mut u32,
        room: usize,
        length: *mut usize,
        letters: *mut u16,
    ) -> i32;
}

const DISPLAYED: u16 = 3;
const WITHOUT_DEAD_KEYS: u32 = 1;

/// Whether macOS already uses these keys, for example for Spotlight. Tom would never see them.
pub fn is_used_by_system(shortcut: &Shortcut) -> bool {
    let mut list = ptr::null();
    // SAFETY: the pointer for the answer is valid.
    let status = unsafe { CopySymbolicHotKeys(&raw mut list) };
    let Some(list) = NonNull::new(list.cast_mut()).filter(|_| status == 0) else { return false };
    // SAFETY: the list belongs to the caller now, and holds dictionaries with texts as their keys.
    let list =
        unsafe { CFRetained::cast_unchecked::<CFArray<CFDictionary<CFString, CFType>>>(CFRetained::from_raw(list)) };
    let (key, modifiers) = (i64::from(shortcut.key.mac), i64::from(carbon_modifiers(shortcut)));
    list.iter().any(|used| {
        let number = |name| used.get(&CFString::from_static_str(name))?.downcast_ref::<CFNumber>()?.as_i64();
        let is_on = used
            .get(&CFString::from_static_str("kHISymbolicHotKeyEnabled"))
            .is_some_and(|value| value.downcast_ref::<CFBoolean>().is_some_and(CFBoolean::as_bool));
        is_on && number("kHISymbolicHotKeyCode") == Some(key) && number("kHISymbolicHotKeyModifiers") == Some(modifiers)
    })
}

pub fn key_watcher() -> KeyWatcher {
    KeyWatcher::Tom
}

/// What the key types with the current keyboard layout.
pub fn letter(key: Key) -> Option<String> {
    let mut letters = [0_u16; 4];
    let (mut dead_keys, mut length) = (0, 0);
    // SAFETY: the source belongs to the caller and keeps the layout alive, and `letters` has the room that is given.
    let status = unsafe {
        let source = CFRetained::from_raw(NonNull::new(TISCopyCurrentASCIICapableKeyboardLayoutInputSource())?);
        let layout = TISGetInputSourceProperty(&raw const *source, kTISPropertyUnicodeKeyLayoutData).as_ref()?;
        UCKeyTranslate(
            layout.byte_ptr(),
            key.mac,
            DISPLAYED,
            0,
            u32::from(LMGetKbdType()),
            WITHOUT_DEAD_KEYS,
            &raw mut dead_keys,
            letters.len(),
            &raw mut length,
            letters.as_mut_ptr(),
        )
    };
    (status == 0 && length > 0).then(|| String::from_utf16_lossy(&letters[..length.min(letters.len())]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT_OPTION: u16 = 0x3A;
    const RIGHT_OPTION: u16 = 0x3D;
    const COMMAND: u16 = 0x37;
    const SHIFT: u16 = 0x38;
    const NONE: NSEventModifierFlags = NSEventModifierFlags::empty();

    fn presses(changes: &[(u16, NSEventModifierFlags)]) -> Vec<bool> {
        let mut modifiers = ModifiersDown::default();
        changes.iter().map(|&(code, flags)| modifiers.presses_alone(code, flags)).collect()
    }

    #[test]
    fn notices_a_single_key() {
        let option = NSEventModifierFlags::Option;
        assert_eq!(
            presses(&[(RIGHT_OPTION, option), (RIGHT_OPTION, NONE), (RIGHT_OPTION, option)]),
            [true, false, true]
        );
    }

    #[test]
    fn does_not_mistake_letting_go_for_a_press_while_the_other_side_is_down() {
        let option = NSEventModifierFlags::Option;
        let both = [(LEFT_OPTION, option), (RIGHT_OPTION, option), (RIGHT_OPTION, option), (LEFT_OPTION, NONE)];
        assert_eq!(presses(&both), [true, false, false, false]);
    }

    #[test]
    fn knows_the_keyboard_and_the_shortcuts_of_macos() {
        assert!(letter(Key::with_code("KeyA").unwrap()).is_some_and(|letter| !letter.trim().is_empty()));
        assert!(!is_used_by_system(&"Control+Alt+Shift+Super+F19".parse().unwrap()));
    }

    #[test]
    fn leaves_combinations_alone() {
        let (command, shift) = (NSEventModifierFlags::Command, NSEventModifierFlags::Shift);
        let combination = [(COMMAND, command), (SHIFT, command | shift), (SHIFT, command), (COMMAND, NONE)];
        assert_eq!(presses(&combination), [true, false, false, false]);
    }
}
