use std::cell::RefCell;

use tom_core::accent_color::Rgb;
use windows::Win32::Foundation::{HWND, LRESULT, POINT};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4,
    NOTIFYICONDATAW, NOTIFYICONDATAW_0, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    GetSystemMetrics, HICON, HMENU, MF_GRAYED, MF_SEPARATOR, MF_STRING, RegisterWindowMessageW, SM_CXSMICON,
    SetForegroundWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_CONTEXTMENU, WM_LBUTTONUP,
};

use super::picture;
use super::registry;
use super::wide::{Wide, fill};
use super::window::Message;
use crate::icon::Icon;
use crate::tray::{MenuItem, TrayEvent};

const CLICK: u32 = WM_APP + 2;
const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Tom's icon next to the clock. It appears once the first thread has a window.
pub struct Tray;

struct State {
    on_event: Option<Box<dyn Fn(TrayEvent)>>,
    window: HWND,
    icon: Option<Icon>,
    menu: Vec<MenuItem>,
    is_shown: bool,
    /// Explorer sends it when it has started again, and has forgotten all icons.
    bar_created: u32,
}

thread_local! {
    static STATE: RefCell<State> = const {
        RefCell::new(State {
            on_event: None,
            window: HWND(std::ptr::null_mut()),
            icon: None,
            menu: Vec::new(),
            is_shown: false,
            bar_created: 0,
        })
    };
}

impl Tray {
    pub fn new(on_event: impl Fn(TrayEvent) + 'static) -> Self {
        let name = Wide::new("TaskbarCreated");
        STATE.with_borrow_mut(|state| {
            state.on_event = Some(Box::new(on_event));
            // SAFETY: the text lives during the call.
            state.bar_created = unsafe { RegisterWindowMessageW(name.pointer()) };
        });
        Self
    }

    pub fn show(&self, icon: &Icon) {
        STATE.with_borrow_mut(|state| {
            state.icon = Some(*icon);
            state.update();
        });
    }

    pub fn set_menu(&self, items: &[MenuItem]) {
        STATE.with_borrow_mut(|state| items.clone_into(&mut state.menu));
    }
}

/// Only the waiting app has an icon, but every first thread has a window.
pub fn use_window(window: HWND) {
    STATE.with_borrow_mut(|state| {
        state.window = window;
        state.update();
    });
}

/// Returns nothing for messages that have nothing to do with the icon.
pub fn handle(message: Message) -> Option<LRESULT> {
    let bar_created = STATE.with_borrow(|state| state.bar_created);
    if message.id == bar_created && bar_created != 0 {
        STATE.with_borrow_mut(|state| {
            state.is_shown = false;
            state.update();
        });
    } else if message.id == CLICK {
        match message.second.0 as u32 & 0xFFFF {
            WM_LBUTTONUP => {
                let_windows_come_to_front();
                report(TrayEvent::Clicked);
            }
            WM_CONTEXTMENU => open_menu(message.window),
            _ => {}
        }
    } else {
        return None;
    }
    Some(LRESULT(0))
}

fn report(event: TrayEvent) {
    // What the event leads to may change the menu, so the state must not be borrowed meanwhile.
    let on_event = STATE.with_borrow_mut(|state| state.on_event.take());
    if let Some(on_event) = on_event {
        on_event(event);
        STATE.with_borrow_mut(|state| state.on_event = Some(on_event));
    }
}

/// Windows lets only the program that was clicked do this. Tom's window belongs to another process.
fn let_windows_come_to_front() {
    // SAFETY: the call has no preconditions. It fails if the user has gone on to another program, which is right.
    drop(unsafe { AllowSetForegroundWindow(ASFW_ANY) });
}

fn open_menu(window: HWND) {
    report(TrayEvent::Opens);
    let chosen = STATE.with_borrow(|state| build_menu(&state.menu)).map(|menu| {
        let mut pointer = POINT::default();
        // SAFETY: the menu exists until it is destroyed here. It only closes by itself when its window is in front.
        unsafe {
            drop(GetCursorPos(&raw mut pointer));
            let _ = SetForegroundWindow(window);
            let chosen =
                TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pointer.x, pointer.y, None, window, None);
            drop(DestroyMenu(menu));
            chosen.0 as u32
        }
    });
    report(TrayEvent::Closed);
    if let Ok(chosen @ 1..) = chosen {
        let_windows_come_to_front();
        report(TrayEvent::Chosen(chosen));
    }
}

fn build_menu(items: &[MenuItem]) -> windows::core::Result<HMENU> {
    // SAFETY: the texts live during the calls.
    unsafe {
        let menu = CreatePopupMenu()?;
        for item in items {
            // An ampersand marks the letter that chooses an item.
            match item {
                MenuItem::Separator => AppendMenuW(menu, MF_SEPARATOR, 0, None)?,
                MenuItem::Text(text) => {
                    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, Wide::new(text.replace('&', "&&")).pointer())?;
                }
                MenuItem::Action { id, title, .. } => {
                    AppendMenuW(menu, MF_STRING, *id as usize, Wide::new(title.replace('&', "&&")).pointer())?;
                }
            }
        }
        Ok(menu)
    }
}

impl State {
    fn update(&mut self) {
        let Some(icon) = self.icon.filter(|_| !self.window.is_invalid()) else { return };
        // SAFETY: the call has no preconditions.
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        let ink = if has_light_bar() { Rgb::hex(0x0E_0E10) } else { Rgb::WHITE };
        let Ok(picture) = picture::icon(&icon.draw(ink, size as f32)) else { return };
        let mut data = self.data(picture);
        fill(&mut data.szTip, icon.name());
        // SAFETY: the structure is complete, and Windows copies the picture.
        unsafe {
            let task = if self.is_shown { NIM_MODIFY } else { NIM_ADD };
            self.is_shown = Shell_NotifyIconW(task, &raw const data).as_bool() || self.is_shown;
            if task == NIM_ADD {
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &raw const data);
            }
            drop(DestroyIcon(picture));
        }
    }

    fn data(&self, icon: HICON) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: CLICK,
            hIcon: icon,
            Anonymous: NOTIFYICONDATAW_0 { uVersion: NOTIFYICON_VERSION_4 },
            ..NOTIFYICONDATAW::default()
        }
    }
}

fn has_light_bar() -> bool {
    registry::user_number(THEME, "SystemUsesLightTheme") == Some(1)
}
