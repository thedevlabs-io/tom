//! The clipboard, and pressing the keys that paste from it.

use std::thread;
use std::time::Duration;

use tom_core::Failure;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use super::shortcuts::press;
use super::wide::Wide;

/// Another app may be using the clipboard just now.
const TRIES: u32 = 20;
const TIME_BETWEEN_TRIES: Duration = Duration::from_millis(10);

pub fn copy(text: &str) -> Result<(), Failure> {
    let refused = || Failure::new("Another app keeps the clipboard busy, so Tom couldn’t copy the text.");
    // SAFETY: the clipboard is closed again below.
    let is_open = (0..TRIES).any(|_| {
        unsafe { OpenClipboard(None) }.is_ok() || {
            thread::sleep(TIME_BETWEEN_TRIES);
            false
        }
    });
    if !is_open {
        return Err(refused());
    }
    // SAFETY: this thread has opened the clipboard.
    unsafe {
        drop(EmptyClipboard());
        let result = put(CF_UNICODETEXT.0.into(), Wide::new(text).units());
        // Otherwise Windows would send the text to the user's other computers.
        let cloud = Wide::new("CanUploadToCloudClipboard");
        drop(put(RegisterClipboardFormatW(cloud.pointer()), &[0_u32]));
        drop(CloseClipboard());
        result.map_err(|_| refused())
    }
}

/// Gives a copy of the content to the clipboard, which this thread must have opened.
unsafe fn put<T: Copy>(format: u32, content: &[T]) -> windows::core::Result<()> {
    // SAFETY: the memory is as big as the content, and belongs to Windows once it has taken it.
    unsafe {
        let memory: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, size_of_val(content))?;
        let place = GlobalLock(memory);
        std::ptr::copy_nonoverlapping(content.as_ptr(), place.cast::<T>(), content.len());
        drop(GlobalUnlock(memory));
        SetClipboardData(format, Some(HANDLE(memory.0))).map(drop).inspect_err(|_| drop(GlobalFree(Some(memory))))
    }
}

/// Changes whenever something is copied.
pub fn version() -> Option<u64> {
    // SAFETY: the call has no preconditions.
    Some(unsafe { GetClipboardSequenceNumber() }.into())
}

pub fn may_paste() -> bool {
    true
}

/// Whether a key that would turn Ctrl+V into another shortcut is down.
pub fn are_modifiers_down() -> bool {
    // SAFETY: the call has no preconditions. The highest bit says whether the key is down.
    [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|key| unsafe { GetAsyncKeyState(key.0.into()) } < 0)
}

/// The window that keys go to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target(isize);

pub fn target() -> Option<Target> {
    // SAFETY: the call has no preconditions.
    let window: HWND = unsafe { GetForegroundWindow() };
    (!window.is_invalid()).then_some(Target(window.0 as isize))
}

pub fn press_paste() {
    press(&[(VK_CONTROL.0, true), (VK_V.0, true), (VK_V.0, false), (VK_CONTROL.0, false)]);
}
