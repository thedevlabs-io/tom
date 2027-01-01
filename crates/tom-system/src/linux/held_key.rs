use std::time::{Duration, Instant};

use tom_core::lone_keys::KeyEvent;
use tom_core::shortcut::ShortcutAction;

/// A key that is held down repeats itself for the first time within this.
const LONGEST_DELAY: Duration = Duration::from_secs(1);
/// After that it repeats itself much more often than this.
const LONGEST_PAUSE: Duration = Duration::from_millis(300);

/// Makes one press and one release out of what a desktop reports while a key is down.
#[derive(Default)]
pub struct HeldKey {
    down: Option<Down>,
    /// Whether keys repeat themselves here. The user may have turned that off.
    is_repeated: bool,
}

struct Down {
    action: ShortcutAction,
    last: Instant,
    is_repeating: bool,
}

impl HeldKey {
    pub fn press(&mut self, action: ShortcutAction, now: Instant) -> Option<KeyEvent> {
        if let Some(down) = &mut self.down
            && down.action == action
            && now.duration_since(down.last) < LONGEST_DELAY
        {
            // Two quick taps look like the first repeat, so only the second one counts.
            self.is_repeated |= down.is_repeating && now.duration_since(down.last) < LONGEST_PAUSE;
            (down.last, down.is_repeating) = (now, true);
            return None;
        }
        self.down = Some(Down { action, last: now, is_repeating: false });
        Some(KeyEvent::Pressed(action))
    }

    pub fn release(&mut self, action: ShortcutAction) -> Option<KeyEvent> {
        self.down.take_if(|down| down.action == action).map(|_| KeyEvent::Released(action))
    }

    /// The key that is down counts as let go.
    pub fn end(&mut self) -> Option<KeyEvent> {
        self.down.take().map(|down| KeyEvent::Released(down.action))
    }

    /// GNOME says nothing when Super is let go before the letter. The key only stops repeating itself, or never starts.
    pub fn check(&mut self, now: Instant) -> Option<KeyEvent> {
        let check = self.next_check()?;
        if now < check { None } else { self.end() }
    }

    pub fn next_check(&self) -> Option<Instant> {
        let down = self.down.as_ref().filter(|_| self.is_repeated)?;
        Some(down.last + if down.is_repeating { LONGEST_PAUSE } else { LONGEST_DELAY })
    }
}

#[cfg(test)]
mod tests {
    use ShortcutAction::{DictateEnglish, DictateTanglish};

    use super::*;

    /// Holds the key for two seconds, as GNOME reports it. Returns the time of the last report.
    fn hold(key: &mut HeldKey, start: Instant) -> Instant {
        assert_eq!(key.press(DictateEnglish, start), Some(KeyEvent::Pressed(DictateEnglish)));
        assert_eq!(key.next_check(), None);
        for repeat in 0..50 {
            let now = start + Duration::from_millis(500 + repeat * 30);
            assert_eq!((key.press(DictateEnglish, now), key.check(now)), (None, None));
        }
        start + Duration::from_millis(500 + 49 * 30)
    }

    #[test]
    fn reports_a_held_key_once() {
        let (mut key, start) = (HeldKey::default(), Instant::now());
        hold(&mut key, start);
        assert_eq!(key.release(DictateTanglish), None);
        assert_eq!(key.release(DictateEnglish), Some(KeyEvent::Released(DictateEnglish)));
        assert_eq!(key.release(DictateEnglish), None);
    }

    #[test]
    fn notices_a_release_that_nobody_reports() {
        let (mut key, start) = (HeldKey::default(), Instant::now());
        let check = hold(&mut key, start) + LONGEST_PAUSE;
        assert_eq!(key.next_check(), Some(check));
        assert_eq!(key.check(check), Some(KeyEvent::Released(DictateEnglish)));
        assert_eq!((key.next_check(), key.check(check)), (None, None));
        // The next one is too short to repeat itself.
        let start = check + Duration::from_secs(5);
        assert_eq!(key.press(DictateEnglish, start), Some(KeyEvent::Pressed(DictateEnglish)));
        assert_eq!(key.check(start + Duration::from_millis(900)), None);
        assert_eq!(key.check(start + LONGEST_DELAY), Some(KeyEvent::Released(DictateEnglish)));
    }

    #[test]
    fn learns_nothing_from_two_quick_taps() {
        let (mut key, start) = (HeldKey::default(), Instant::now());
        key.press(DictateEnglish, start);
        assert_eq!(key.press(DictateEnglish, start + Duration::from_millis(250)), None);
        assert_eq!(key.next_check(), None);
        assert_eq!(key.end(), Some(KeyEvent::Released(DictateEnglish)));
        assert_eq!(key.end(), None);
    }

    #[test]
    fn takes_a_second_tap_for_a_new_press() {
        let (mut key, start) = (HeldKey::default(), Instant::now());
        key.press(DictateEnglish, start);
        assert_eq!(key.press(DictateTanglish, start), Some(KeyEvent::Pressed(DictateTanglish)));
        let later = start + Duration::from_secs(5);
        assert_eq!(key.press(DictateTanglish, later), Some(KeyEvent::Pressed(DictateTanglish)));
    }
}
