//! Windows sends its messages to windows, so some threads have one that nobody sees.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, RegisterClassW, TranslateMessage,
    WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW,
};

use super::wide::Wide;

/// A message with its two parameters.
#[derive(Clone, Copy)]
pub struct Message {
    pub window: HWND,
    pub id: u32,
    pub first: WPARAM,
    pub second: LPARAM,
}

/// Returns the answer, or nothing for what Windows should handle.
type Handler = Box<dyn FnMut(Message) -> Option<LRESULT>>;

thread_local! {
    static HANDLERS: RefCell<Vec<(HWND, Handler)>> = const { RefCell::new(Vec::new()) };
}

/// Makes a window for this thread. Its messages arrive while the thread is inside `run`.
pub fn create(
    class: &str,
    style: WINDOW_STYLE,
    look: WINDOW_EX_STYLE,
    handler: impl FnMut(Message) -> Option<LRESULT> + 'static,
) -> windows::core::Result<HWND> {
    let (class, title) = (Wide::new(class), Wide::new("Tom"));
    // SAFETY: the texts live during the calls, and the procedure stays for as long as the process.
    let window = unsafe {
        let program = HINSTANCE::from(GetModuleHandleW(None)?);
        // The second window of a kind finds it registered already.
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(handle),
            hInstance: program,
            lpszClassName: class.pointer(),
            ..WNDCLASSW::default()
        });
        CreateWindowExW(look, class.pointer(), title.pointer(), style, 0, 0, 0, 0, None, None, Some(program), None)?
    };
    HANDLERS.with_borrow_mut(|handlers| handlers.push((window, Box::new(handler))));
    Ok(window)
}

/// Handles the messages of this thread until somebody quits it.
pub fn run() {
    let mut message = MSG::default();
    // SAFETY: the pointer is valid. Windows returns a negative number for an error.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
        // SAFETY: as above.
        unsafe {
            let _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

extern "system" fn handle(window: HWND, id: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    let message = Message { window, id, first, second };
    // While a handler works, Windows may send the next message, such as when a menu opens. Then it isn't here.
    let taken = HANDLERS.with_borrow_mut(|handlers| {
        handlers.iter().position(|(owner, _)| *owner == window).map(|place| handlers.swap_remove(place))
    });
    let answer = taken.and_then(|(owner, mut handler)| {
        let answer = handler(message);
        HANDLERS.with_borrow_mut(|handlers| handlers.push((owner, handler)));
        answer
    });
    // SAFETY: these are the parameters that Windows gave.
    answer.unwrap_or_else(|| unsafe { DefWindowProcW(window, id, first, second) })
}
