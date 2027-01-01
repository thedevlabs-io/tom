use std::time::{Duration, Instant};

use crate::keys::Key;
use crate::shortcut::ShortcutAction;

/// What the user did with a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyEvent {
    Pressed(ShortcutAction),
    Released(ShortcutAction),
    /// The key turned out to be part of something else, such as ⌘C.
    Cancelled(ShortcutAction),
}

/// A shortcut that is a modifier key on its own.
#[derive(Clone, Copy, Debug)]
pub struct LoneKey {
    pub key: Key,
    pub action: ShortcutAction,
    /// Whether the user holds it for as long as the action lasts. Otherwise a tap starts it.
    pub is_held: bool,
}

/// Long enough to tell ⌘C from a held ⌘, and short enough not to miss the first word.
pub const SHORTEST_HOLD: Duration = Duration::from_millis(120);
/// Another key this soon makes it a combination, such as ⌘C. Later it is an accident, which must not throw away what the
/// user has said.
const COMBINATION_TIME: Duration = Duration::from_secs(1);

/// Notices when a modifier key is used on its own. Every system reports its keys in another way, but what counts as a
/// shortcut is the same.
#[derive(Default)]
pub struct LoneKeys {
    keys: Vec<LoneKey>,
    down: Option<Down>,
}

struct Down {
    key: LoneKey,
    start: Instant,
    is_reported: bool,
}

impl LoneKeys {
    /// Forgets a key that is down.
    pub fn watch(&mut self, keys: Vec<LoneKey>) {
        *self = Self { keys, down: None };
    }

    /// A modifier key went down. `is_alone` says whether no other one was down.
    pub fn press(&mut self, key: Key, is_alone: bool, now: Instant) -> Option<KeyEvent> {
        if self.down.is_some() {
            return self.press_other(now);
        }
        let key = self.keys.iter().find(|lone| is_alone && lone.key == key)?;
        self.down = Some(Down { key: *key, start: now, is_reported: false });
        None
    }

    /// Another key or a mouse button went down.
    pub fn press_other(&mut self, now: Instant) -> Option<KeyEvent> {
        let down = self.down.take_if(|down| down.could_be_combination(now))?;
        down.is_reported.then_some(KeyEvent::Cancelled(down.key.action))
    }

    pub fn release(&mut self, key: Key) -> Option<KeyEvent> {
        let down = self.down.take_if(|down| down.key.key == key)?;
        if !down.key.is_held {
            return Some(KeyEvent::Pressed(down.key.action));
        }
        down.is_reported.then_some(KeyEvent::Released(down.key.action))
    }

    /// Reports a key that has been down for long enough. To be called when `next_check` says so.
    pub fn check(&mut self, now: Instant) -> Option<KeyEvent> {
        let down = self.down.as_mut().filter(|down| down.waits_for_hold())?;
        if now < down.start + SHORTEST_HOLD {
            return None;
        }
        down.is_reported = true;
        Some(KeyEvent::Pressed(down.key.action))
    }

    pub fn next_check(&self) -> Option<Instant> {
        self.down.as_ref().filter(|down| down.waits_for_hold()).map(|down| down.start + SHORTEST_HOLD)
    }

    pub fn down_key(&self) -> Option<Key> {
        self.down.as_ref().map(|down| down.key.key)
    }

    /// Whether another key would still make a difference.
    pub fn is_undecided(&self, now: Instant) -> bool {
        self.down.as_ref().is_some_and(|down| down.could_be_combination(now))
    }
}

impl Down {
    fn waits_for_hold(&self) -> bool {
        self.key.is_held && !self.is_reported
    }

    /// A tap counts only if nothing else was pressed, however long it takes.
    fn could_be_combination(&self, now: Instant) -> bool {
        !self.key.is_held || now < self.start + COMBINATION_TIME
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ShortcutAction::{DictateEnglish, RecordMeeting};

    fn key(code: &str) -> Key {
        Key::with_code(code).unwrap()
    }

    fn lone_keys(is_held: bool) -> LoneKeys {
        let mut keys = LoneKeys::default();
        keys.watch(vec![
            LoneKey { key: key("AltRight"), action: DictateEnglish, is_held },
            LoneKey { key: key("ControlRight"), action: RecordMeeting, is_held: false },
        ]);
        keys
    }

    fn after(start: Instant, milliseconds: u64) -> Instant {
        start + Duration::from_millis(milliseconds)
    }

    #[test]
    fn reports_a_held_key_until_it_is_let_go() {
        let (mut keys, start) = (lone_keys(true), Instant::now());
        assert_eq!(keys.press(key("AltRight"), true, start), None);
        assert_eq!(keys.next_check(), Some(after(start, 120)));
        assert_eq!(keys.check(after(start, 100)), None);
        assert_eq!(keys.check(after(start, 120)), Some(KeyEvent::Pressed(DictateEnglish)));
        assert_eq!((keys.next_check(), keys.check(after(start, 240))), (None, None));
        assert_eq!(keys.press_other(after(start, 1500)), None);
        assert_eq!(keys.release(key("AltRight")), Some(KeyEvent::Released(DictateEnglish)));
        assert_eq!(keys.release(key("AltRight")), None);
    }

    #[test]
    fn leaves_combinations_alone() {
        let (mut keys, start) = (lone_keys(true), Instant::now());
        keys.press(key("AltRight"), true, start);
        assert_eq!(keys.press_other(after(start, 50)), None);
        assert_eq!((keys.check(after(start, 150)), keys.release(key("AltRight"))), (None, None));

        keys.press(key("AltRight"), true, start);
        keys.check(after(start, 120));
        assert_eq!(keys.press(key("ShiftLeft"), false, after(start, 300)), Some(KeyEvent::Cancelled(DictateEnglish)));
        assert_eq!(keys.release(key("AltRight")), None);

        assert_eq!(keys.press(key("AltRight"), false, start), None);
        assert_eq!(keys.next_check(), None);
    }

    #[test]
    fn reports_a_tap_only_when_nothing_else_was_pressed() {
        let (mut keys, start) = (lone_keys(false), Instant::now());
        for (is_combination, expected) in [(false, Some(KeyEvent::Pressed(DictateEnglish))), (true, None)] {
            keys.press(key("AltRight"), true, start);
            assert_eq!(keys.next_check(), None);
            if is_combination {
                assert_eq!(keys.press_other(after(start, 3000)), None);
            }
            assert_eq!(keys.release(key("AltRight")), expected);
        }
    }

    #[test]
    fn holds_a_meeting_key_only_for_a_tap() {
        let (mut keys, start) = (lone_keys(true), Instant::now());
        keys.press(key("ControlRight"), true, start);
        assert!(keys.is_undecided(after(start, 9000)));
        assert_eq!(keys.release(key("ControlRight")), Some(KeyEvent::Pressed(RecordMeeting)));
        assert!(!keys.is_undecided(start));
    }
}
