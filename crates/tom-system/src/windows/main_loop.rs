use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};

use tom_core::process;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Shutdown::ShutdownBlockReasonCreate;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_QUERYENDSESSION, WS_OVERLAPPED,
};

use super::desktop::was_opened_at_login;
use super::wide::Wide;
use super::window::{self, Message};
use crate::main_loop::{SystemEvent, deliver};

/// Other copies of Tom find the waiting app by this name.
pub const WAITING_CLASS: &str = "io.thedevlabs.tom.waiting";
const WORKING_CLASS: &str = "io.thedevlabs.tom.working";

const WAKE: u32 = WM_APP;
/// From a copy of Tom that was started while this one is running.
pub const OPEN: u32 = WM_APP + 1;

static WINDOW: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// The window that receives the messages for the first thread, once it exists.
pub fn window() -> Option<HWND> {
    let window = HWND(WINDOW.load(Ordering::Relaxed));
    (!window.is_invalid()).then_some(window)
}

pub fn wake() {
    // Without a window, nothing waits yet: the loop looks for events when it starts.
    if let Some(window) = window() {
        // SAFETY: the message carries nothing. If the window has gone, nobody needs it.
        drop(unsafe { PostMessageW(Some(window), WAKE, WPARAM(0), LPARAM(0)) });
    }
}

pub fn run(on_event: Box<dyn Fn(SystemEvent)>) -> ! {
    // SAFETY: nothing else has chosen this before. Otherwise badges would be blurred on sharp screens.
    drop(unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) });
    let is_waiting_app = std::env::args().len() == 1 || was_opened_at_login();
    let class = if is_waiting_app { WAITING_CLASS } else { WORKING_CLASS };
    on_event(SystemEvent::Launched { is_login: was_opened_at_login() });
    let handler = move |message: Message| handle(message, &on_event);
    if let Ok(window) = window::create(class, WS_OVERLAPPED, WINDOW_EX_STYLE(0), handler) {
        WINDOW.store(window.0, Ordering::Relaxed);
        super::tray::use_window(window);
        deliver();
        window::run();
    }
    process::end_at_once()
}

fn handle(message: Message, on_event: &dyn Fn(SystemEvent)) -> Option<LRESULT> {
    match message.id {
        WAKE => deliver(),
        OPEN => on_event(SystemEvent::OpenedAgain),
        WM_CLOSE => on_event(SystemEvent::Quit),
        WM_QUERYENDSESSION => {
            // Windows waits for this process until it has saved its text and ended.
            let reason = Wide::new("Tom is saving your text.");
            // SAFETY: the window belongs to this thread.
            drop(unsafe { ShutdownBlockReasonCreate(message.window, reason.pointer()) });
            on_event(SystemEvent::Quit);
        }
        _ => return super::tray::handle(message),
    }
    Some(LRESULT(0))
}
