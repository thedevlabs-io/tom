//! The clipboard, and pressing the keys that paste from it.

use std::thread;
use std::time::Duration;

use objc2_app_kit::{NSPasteboard, NSPasteboardContentsOptions, NSPasteboardTypeString, NSWorkspace};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGPreflightPostEventAccess,
};
use objc2_foundation::NSString;
use tom_core::Failure;

const KEY_V: u16 = 0x09;

pub fn copy(text: &str) -> Result<(), Failure> {
    let clipboard = NSPasteboard::generalPasteboard();
    // Otherwise macOS would offer the text to the user's iPhone and other Macs.
    clipboard.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
    // SAFETY: the type is a constant of the system.
    let is_copied = clipboard.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
    if is_copied { Ok(()) } else { Err(Failure::new("macOS didn’t take the text for the clipboard.")) }
}

/// Changes whenever something is copied.
pub fn version() -> Option<u64> {
    u64::try_from(NSPasteboard::generalPasteboard().changeCount()).ok()
}

pub fn may_paste() -> bool {
    CGPreflightPostEventAccess()
}

/// Whether a key that would turn ⌘V into another shortcut is down.
pub fn are_modifiers_down() -> bool {
    let modifiers =
        CGEventFlags::MaskControl | CGEventFlags::MaskShift | CGEventFlags::MaskAlternate | CGEventFlags::MaskCommand;
    CGEventSource::flags_state(CGEventSourceStateID::HIDSystemState).intersects(modifiers)
}

/// The app or window that keys go to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target(i32);

pub fn target() -> Option<Target> {
    NSWorkspace::sharedWorkspace().frontmostApplication().map(|app| Target(app.processIdentifier()))
}

pub fn press_paste() {
    for is_down in [true, false] {
        let event = CGEvent::new_keyboard_event(None, KEY_V, is_down);
        CGEvent::set_flags(event.as_deref(), CGEventFlags::MaskCommand);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
    }
    // macOS can drop key presses whose sender has already gone, and the process of a dictation ends right after.
    thread::sleep(Duration::from_millis(100));
}
