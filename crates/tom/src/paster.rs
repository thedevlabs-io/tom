//! Puts the text on the clipboard and, if Tom may, where the cursor is. The text always stays on the clipboard. Putting back
//! what was there before could lose the text, and could take hundreds of megabytes for a copied picture.

use std::thread;
use std::time::{Duration, Instant};

use tom_core::helper_event::HelperEvent;
use tom_system::clipboard::{self, Target};

/// The user may already hold the key for the next dictation.
const LONGEST_WAIT_FOR_RELEASE: Duration = Duration::from_secs(10);

/// `target` is where the user finished speaking. Returns what happened, and what the user should know about it.
pub fn paste(text: &str, target: Option<Target>, may_paste: bool) -> Vec<HelperEvent> {
    let problem = |text: &str| HelperEvent::Problem(text.to_owned());
    if let Err(failure) = clipboard::copy(text) {
        return vec![HelperEvent::Kept(text.to_owned()), HelperEvent::Problem(failure.0)];
    }
    let version = clipboard::version();
    let may_paste = may_paste && clipboard::may_paste();
    let is_released = may_paste && are_keys_released();
    // The user may have copied something or gone to another app while Tom waited.
    if clipboard::version() != version {
        let what = problem("You copied something else, so Tom didn’t paste. The text is in Tom’s menu.");
        return vec![HelperEvent::Kept(text.to_owned()), what];
    }
    let copied = HelperEvent::Copied(text.to_owned());
    if !may_paste {
        return vec![copied];
    }
    if !is_released {
        return vec![
            copied,
            problem("A key stayed down, so Tom didn’t paste. Look for the text in Tom’s menu or under Dictations."),
        ];
    }
    if clipboard::target() != target {
        return vec![copied, problem("You went to another app, so Tom didn’t paste. The text is on the clipboard.")];
    }
    clipboard::press_paste();
    vec![HelperEvent::Pasted(text.to_owned())]
}

/// The keys of the shortcut may still be down when the text is ready, and would turn the keys to paste into others.
fn are_keys_released() -> bool {
    let deadline = Instant::now() + LONGEST_WAIT_FOR_RELEASE;
    while clipboard::are_modifiers_down() {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    true
}
