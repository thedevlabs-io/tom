//! Tom among the other apps: what it may do, which copy of it runs, and what Windows opens for it.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use tom_core::moment::Moment;
use tom_core::{Failure, process, storage};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, FILETIME, GetLastError, HWND, LPARAM, SYSTEMTIME, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_ITIME};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::UI::Controls::Dialogs::{
    GetSaveFileNameW, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW, SW_SHOWNORMAL, SetForegroundWindow,
    WINDOW_EX_STYLE, WM_CLOSE, WM_QUERYENDSESSION, WS_OVERLAPPED,
};
use windows::core::{PCWSTR, PWSTR, w};

use super::main_loop::{OPEN, WAITING_CLASS};
use super::registry;
use super::wide::{Wide, fill, text};
use super::window::{self, Message};
use crate::desktop::{Pasting, Setting};
use crate::local_time::{Day, LocalTime};
use crate::permissions::Permissions;

pub const SYSTEM_NAME: &str = "Windows";
pub const SYSTEM_SETTINGS: &str = "Settings";
pub const COMPUTER: &str = "computer";
pub const PASTE_KEYS: &str = "Ctrl+V";

const AT_LOGIN: &str = "--at-login";
static IS_THE_ONLY_COPY: AtomicBool = AtomicBool::new(false);
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP: &str = "Tom";

/// Who decides whether Tom may press the keys that paste.
pub fn pasting() -> Pasting {
    Pasting::Free
}

/// Opens a page or a folder.
pub fn open(address: &str) {
    let address = Wide::new(address);
    // SAFETY: the texts live during the call.
    unsafe { ShellExecuteW(None, w!("open"), address.pointer(), None, None, SW_SHOWNORMAL) };
}

/// Shows the files in their folder.
pub fn show_in_folder(files: &[PathBuf]) {
    if let Some(file) = files.first() {
        // The Explorer wants the quotation marks in the middle of its argument.
        let mut command = Command::new("explorer");
        std::os::windows::process::CommandExt::raw_arg(&mut command, format!("/select,\"{}\"", file.display()));
        drop(command.spawn());
    }
}

/// Asks where to put a new file. Returns nothing if the user changed their mind.
pub fn ask_where_to_save(name: &str) -> Option<PathBuf> {
    let mut path = [0_u16; 1024];
    fill(&mut path, name);
    let mut question = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: w!("Text\0*.txt\0"),
        lpstrFile: PWSTR(path.as_mut_ptr()),
        nMaxFile: path.len() as u32,
        lpstrDefExt: w!("txt"),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR,
        ..OPENFILENAMEW::default()
    };
    // SAFETY: the structure is complete, and knows how much room there is for the answer.
    unsafe { GetSaveFileNameW(&raw mut question) }.as_bool().then(|| PathBuf::from(text(&path)))
}

/// Opens the part of the settings where the user allows something.
pub fn open_setting(setting: Setting) {
    open(match setting {
        Setting::LoginItems => "ms-settings:startupapps",
        Setting::Microphone | Setting::Pasting | Setting::SystemSound => "ms-settings:privacy-microphone",
    });
}

/// Windows lets every app press keys.
pub fn ask_to_paste() {}

/// Returns false if another copy was there first. That one then shows its window.
pub fn become_the_only_copy() -> bool {
    // A test has nothing to do with the Tom that somebody is using.
    let test = storage::test_folder().map_or_default(|folder| folder.display().to_string().replace('\\', "/"));
    let name = Wide::new(format!("Local\\{WAITING_CLASS}{test}"));
    // SAFETY: the text lives during the call. The mutex stays until this process ends.
    let is_first = unsafe {
        let mutex = CreateMutexW(None, false, name.pointer());
        mutex.is_ok() && GetLastError() != ERROR_ALREADY_EXISTS
    };
    IS_THE_ONLY_COPY.store(is_first, Ordering::Relaxed);
    if !is_first {
        let class = Wide::new(WAITING_CLASS);
        // SAFETY: the texts live during the calls, and the message carries nothing.
        unsafe {
            if let Ok(window) = FindWindowW(class.pointer(), PCWSTR::null()) {
                let mut process = 0;
                GetWindowThreadProcessId(window, Some(&raw mut process));
                // Otherwise the window of the other copy would stay in the background.
                drop(AllowSetForegroundWindow(process));
                drop(PostMessageW(Some(window), OPEN, WPARAM(0), LPARAM(0)));
            }
        }
    }
    is_first
}

/// Whether this is the waiting app, which others can find.
pub(super) fn is_the_only_copy() -> bool {
    IS_THE_ONLY_COPY.load(Ordering::Relaxed)
}

/// Only macOS ties the microphone to one program.
pub fn was_started_by_tom() -> bool {
    true
}

pub fn current_permissions() -> Permissions {
    Permissions::known()
}

/// Brings a window of this process in front of those of other apps, by its handle.
pub fn bring_to_front(window: isize) {
    // Windows only allows this to the program that had the last input. An empty movement of the mouse counts as that.
    let movement = INPUT { r#type: INPUT_MOUSE, ..INPUT::default() };
    // SAFETY: the size is that of the structure, and a window that has gone does no harm.
    unsafe {
        SendInput(&[movement], size_of::<INPUT>() as i32);
        drop(SetForegroundWindow(HWND(window as *mut _)).ok());
    }
}

/// For a process without a window. Windows can only ask windows to close, so Tom's installer would wait for it forever.
pub fn end_when_asked() {
    thread::spawn(|| {
        let handler = |message: Message| match message.id {
            WM_CLOSE | WM_QUERYENDSESSION => process::end_at_once(),
            _ => None,
        };
        if window::create("io.thedevlabs.tom.agent", WS_OVERLAPPED, WINDOW_EX_STYLE(0), handler).is_ok() {
            window::run();
        }
    });
}

/// A program without a console can still write into the one that it was started from.
pub fn use_console() {
    // SAFETY: the call has no preconditions, and fails without a console.
    drop(unsafe { AttachConsole(ATTACH_PARENT_PROCESS) });
}

// MARK: - Login

pub fn was_opened_at_login() -> bool {
    env::args().any(|argument| argument == AT_LOGIN)
}

pub fn opens_at_login() -> bool {
    registry::user_text(RUN, APP).is_some()
}

pub fn open_at_login(is_wanted: bool) -> Result<(), Failure> {
    let is_done = if is_wanted {
        let program = env::current_exe()?;
        registry::set_user_text(RUN, APP, &format!("\"{}\" {AT_LOGIN}", program.display()))
    } else {
        registry::remove_user_value(RUN, APP)
    };
    if is_done { Ok(()) } else { Err(Failure::new("Windows refused this.")) }
}

// MARK: - The system

/// Keeps the computer from going to sleep, until the process ends.
pub fn stay_awake(_: &str) {
    thread::spawn(|| {
        // SAFETY: the call has no preconditions. It counts for as long as this thread lives.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
        loop {
            thread::park();
        }
    });
}

/// Free bytes on the disk that the folder is on.
pub fn free_space(folder: &Path) -> Option<u64> {
    let folder = Wide::new(folder);
    let mut free = 0;
    // SAFETY: the pointers are valid.
    unsafe { GetDiskFreeSpaceExW(folder.pointer(), Some(&raw mut free), None, None) }.ok()?;
    Some(free)
}

/// Whether times look like 16:05 and not like 4:05 pm.
pub fn uses_24_hours() -> bool {
    let mut answer = [0_u16; 4];
    // SAFETY: Windows writes no more than there is room for. Without a name, it is about the user's own region.
    unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_ITIME, Some(&mut answer)) };
    text(&answer) != "0"
}

/// Windows tells the toolkit of the window whether it is dark.
pub fn prefers_dark() -> Option<bool> {
    None
}

/// Windows counts from the start of 1601, in units of 100 nanoseconds.
const SECONDS_FROM_1601_TO_1970: f64 = 11_644_473_600.0;

pub fn local_time(moment: Moment) -> LocalTime {
    let ticks = ((moment.unix().floor() + SECONDS_FROM_1601_TO_1970) * 1e7) as u64;
    let time = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut everywhere, mut here) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: the pointers are valid.
    unsafe {
        drop(FileTimeToSystemTime(&raw const time, &raw mut everywhere));
        drop(SystemTimeToTzSpecificLocalTime(None, &raw const everywhere, &raw mut here));
    }
    let day = Day { year: here.wYear.into(), month: here.wMonth as u8, day: here.wDay as u8 };
    LocalTime { day, hour: here.wHour as u8, minute: here.wMinute as u8 }
}
