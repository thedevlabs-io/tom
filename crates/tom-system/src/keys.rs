use std::time::Instant;

use tom_core::keys::Key;
use tom_core::lone_keys::{KeyEvent, LoneKey, LoneKeys};
use tom_core::shortcut::ShortcutAction;

use crate::shortcuts::WantedShortcut;

/// Follows every key of the keyboard, and notices the shortcuts among them.
#[derive(Default)]
pub struct Keys {
    pub lone: LoneKeys,
    combinations: Vec<WantedShortcut>,
    modifiers_down: Vec<Key>,
    /// The key of a combination that is still down.
    active: Option<(Key, ShortcutAction)>,
}

impl Keys {
    pub fn watch(&mut self, wanted: &[WantedShortcut]) {
        let (lone, combinations): (Vec<_>, Vec<_>) =
            wanted.iter().cloned().partition(|wanted| wanted.shortcut.is_single_modifier());
        self.lone.watch(
            lone.iter()
                .map(|wanted| LoneKey { key: wanted.shortcut.key, action: wanted.action, is_held: wanted.is_held })
                .collect(),
        );
        self.combinations = combinations;
        self.active = None;
    }

    pub fn press(&mut self, key: Key, now: Instant) -> Vec<KeyEvent> {
        if key.is_modifier() {
            // The same key again is only repeated by the keyboard.
            if self.modifiers_down.contains(&key) {
                return Vec::new();
            }
            let is_alone = self.modifiers_down.is_empty();
            self.modifiers_down.push(key);
            return self.lone.press(key, is_alone, now).into_iter().collect();
        }
        let mut events: Vec<KeyEvent> = self.lone.press_other(now).into_iter().collect();
        if self.active.is_none()
            && let Some(wanted) = self.combinations.iter().find(|wanted| self.is_pressed(wanted, key))
        {
            self.active = Some((key, wanted.action));
            events.push(KeyEvent::Pressed(wanted.action));
        }
        events
    }

    pub fn release(&mut self, key: Key) -> Vec<KeyEvent> {
        if key.is_modifier() {
            self.modifiers_down.retain(|other| *other != key);
            return self.lone.release(key).into_iter().collect();
        }
        let ended = self.active.take_if(|(active, _)| *active == key);
        ended.map(|(_, action)| KeyEvent::Released(action)).into_iter().collect()
    }

    fn is_pressed(&self, wanted: &WantedShortcut, key: Key) -> bool {
        let is_down = |modifier| self.modifiers_down.iter().any(|key| key.modifier() == Some(modifier));
        wanted.shortcut.key == key
            && tom_core::keys::Modifier::ALL
                .into_iter()
                .all(|modifier| wanted.shortcut.has(modifier) == is_down(modifier))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ShortcutAction::{DictateEnglish, RecordMeeting};
    use tom_core::lone_keys::SHORTEST_HOLD;

    fn key(code: &str) -> Key {
        Key::with_code(code).unwrap()
    }

    fn keys() -> Keys {
        let mut keys = Keys::default();
        let wanted =
            |shortcut: &str, action, is_held| WantedShortcut { shortcut: shortcut.parse().unwrap(), action, is_held };
        keys.watch(&[wanted("ControlRight", DictateEnglish, true), wanted("Control+Alt+KeyM", RecordMeeting, false)]);
        keys
    }

    #[test]
    fn notices_a_combination_until_its_key_is_let_go() {
        let (mut keys, now) = (keys(), Instant::now());
        assert!(keys.press(key("ControlLeft"), now).is_empty() && keys.press(key("KeyM"), now).is_empty());
        assert!(keys.release(key("KeyM")).is_empty() && keys.press(key("AltLeft"), now).is_empty());
        assert_eq!(keys.press(key("KeyM"), now), [KeyEvent::Pressed(RecordMeeting)]);
        assert!(keys.press(key("KeyM"), now).is_empty());
        assert_eq!(keys.release(key("KeyM")), [KeyEvent::Released(RecordMeeting)]);
        keys.press(key("ShiftLeft"), now);
        assert!(keys.press(key("KeyM"), now).is_empty());
    }

    #[test]
    fn notices_a_single_key_and_forgives_repeats() {
        let (mut keys, now) = (keys(), Instant::now());
        assert!(keys.press(key("ControlRight"), now).is_empty() && keys.press(key("ControlRight"), now).is_empty());
        assert_eq!(keys.lone.check(now + SHORTEST_HOLD), Some(KeyEvent::Pressed(DictateEnglish)));
        assert_eq!(keys.release(key("ControlRight")), [KeyEvent::Released(DictateEnglish)]);
        keys.press(key("ControlRight"), now);
        assert!(keys.press(key("KeyC"), now).is_empty());
        assert_eq!(keys.lone.check(now + SHORTEST_HOLD), None);
        assert!(keys.release(key("ControlRight")).is_empty());
    }
}
