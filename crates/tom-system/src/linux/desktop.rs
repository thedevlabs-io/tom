//! Tom among the other apps: what it may do, which copy of it runs, and what the desktop opens for it.

use std::env;
use std::ffi::{CStr, CString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use ashpd::desktop::file_chooser::SelectedFiles;
use ashpd::desktop::inhibit::{InhibitFlags, InhibitOptions, InhibitProxy};
use ashpd::desktop::settings::{ColorScheme, Settings};
use futures_lite::future::block_on;
use tom_core::Failure;

pub use super::instance::{become_the_only_copy, shortcut_event, tell};
use super::portal;
use super::session;
use crate::desktop::{Pasting, Setting};
use crate::permissions::Permissions;

pub const SYSTEM_NAME: &str = "Linux";
pub const SYSTEM_SETTINGS: &str = "Settings";
pub const COMPUTER: &str = "computer";
pub const PASTE_KEYS: &str = "Ctrl+V";
/// What the desktop calls Tom. The file for its menu has the same name.
pub const APP_ID: &str = "io.thedevlabs.tom";

const AT_LOGIN: &str = "--at-login";

/// Who decides whether Tom may press the keys that paste.
pub fn pasting() -> Pasting {
    if session::is_wayland() { Pasting::AfterPermission } else { Pasting::Free }
}

/// Opens a page or a folder.
pub fn open(address: &str) {
    let opened =
        Command::new("xdg-open").arg(address).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    if let Ok(mut program) = opened {
        thread::spawn(move || drop(program.wait()));
    }
}

/// Shows the folder of the files. Not every file manager can point at a file.
pub fn show_in_folder(files: &[PathBuf]) {
    if let Some(folder) = files.first().and_then(|file| file.parent()) {
        open(&folder.to_string_lossy());
    }
}

/// Asks where to put a new file. Returns nothing if the user changed their mind.
pub fn ask_where_to_save(name: &str) -> Option<PathBuf> {
    let asked =
        block_on(async { SelectedFiles::save_file().title("Save the meeting").current_name(name).send().await });
    match asked {
        Ok(request) => {
            let address = request.response().ok()?.uris().first()?.as_str().to_owned();
            Some(PathBuf::from(decoded(address.strip_prefix("file://")?)))
        }
        // Without a desktop that asks, the file goes where the user will find it.
        Err(_) => free_place(&home(), name),
    }
}

/// Nothing may be overwritten without a question.
fn free_place(folder: &Path, name: &str) -> Option<PathBuf> {
    let (stem, kind) = name.rsplit_once('.').unwrap_or((name, "txt"));
    let others = (2..1000).map(|number| format!("{stem} {number}.{kind}"));
    std::iter::once(name.to_owned()).chain(others).map(|name| folder.join(name)).find(|place| !place.exists())
}

/// An address writes special letters as a percent sign with two digits.
fn decoded(address: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = address.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let code = after.get(..2).filter(|_| byte == b'%').and_then(|digits| std::str::from_utf8(digits).ok());
        if let Some(code) = code.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
            bytes.push(code);
            rest = &after[2..];
        } else {
            bytes.push(byte);
            rest = after;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn home() -> PathBuf {
    env::var_os("HOME").map_or_default(PathBuf::from)
}

/// Linux has no place where an app gets its permissions, except for what the desktop asks.
pub fn open_setting(_: Setting) {}

pub fn ask_to_paste() {
    thread::spawn(portal::ask_to_press_keys);
}

/// Only macOS ties the microphone to one program.
pub fn was_started_by_tom() -> bool {
    true
}

pub fn current_permissions() -> Permissions {
    Permissions::known()
}

/// The window comes to the front by itself, as far as the desktop allows it.
pub fn come_to_front() {}

// MARK: - Login

fn autostart_file() -> PathBuf {
    let folder = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    folder.unwrap_or_else(|| home().join(".config")).join("autostart").join(format!("{APP_ID}.desktop"))
}

pub fn was_opened_at_login() -> bool {
    env::args().any(|argument| argument == AT_LOGIN)
}

pub fn opens_at_login() -> bool {
    autostart_file().is_file()
}

pub fn open_at_login(is_wanted: bool) -> Result<(), Failure> {
    let file = autostart_file();
    if !is_wanted {
        return Ok(fs::remove_file(file)?);
    }
    // An AppImage runs from a folder that is gone after a restart.
    let program = env::var_os("APPIMAGE").map_or_else(env::current_exe, |file| Ok(PathBuf::from(file)))?;
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=Tom\nIcon={APP_ID}\nExec=\"{}\" {AT_LOGIN}\n",
        program.display().to_string().replace('\\', "\\\\").replace('"', "\\\"")
    );
    fs::create_dir_all(file.parent().unwrap_or(&file))?;
    Ok(fs::write(file, content)?)
}

// MARK: - The system

/// Keeps the computer from going to sleep, until the process ends.
pub fn stay_awake(reason: &str) {
    let reason = reason.to_owned();
    thread::spawn(move || {
        let asked = block_on(async {
            let portal = InhibitProxy::new().await?;
            let options = InhibitOptions::default().set_reason(&*reason);
            portal.inhibit(None, InhibitFlags::SUSPEND | InhibitFlags::IDLE, options).await
        });
        // It counts for as long as the connection is open.
        std::mem::forget(asked);
    });
}

/// Newer versions of the C library take memory in pieces of 2 MB, which doubles what the waiting app needs. The processes
/// that Tom starts inherit this.
pub fn use_small_pages() {
    // SAFETY: the call only takes numbers.
    unsafe { libc::prctl(libc::PR_SET_THP_DISABLE, 1, 0, 0, 0) };
}

/// Free bytes on the disk that the folder is on.
pub fn free_space(folder: &Path) -> Option<u64> {
    let folder = CString::new(folder.as_os_str().as_bytes()).ok()?;
    // SAFETY: the structure only holds numbers.
    let mut disk: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are valid.
    let status = unsafe { libc::statvfs(folder.as_ptr(), &raw mut disk) };
    #[allow(clippy::useless_conversion, reason = "small computers have smaller numbers")]
    (status == 0).then(|| u64::from(disk.f_bavail) * u64::from(disk.f_frsize))
}

/// Whether times look like 16:05 and not like 4:05 pm.
pub fn uses_24_hours() -> bool {
    // SAFETY: the texts are C strings, and nothing else in Tom reads or changes the locale.
    let format = unsafe {
        libc::setlocale(libc::LC_TIME, c"".as_ptr());
        CStr::from_ptr(libc::nl_langinfo(libc::T_FMT))
    };
    let format = format.to_string_lossy();
    !["%r", "%I", "%l", "%p", "%P"].iter().any(|part| format.contains(part))
}

/// Whether the desktop asks apps to be dark, if it says so.
pub fn prefers_dark() -> Option<bool> {
    let scheme = block_on(async { Settings::new().await?.color_scheme().await }).ok()?;
    match scheme {
        ColorScheme::PreferDark => Some(true),
        // The usual look of GNOME, which is light.
        ColorScheme::PreferLight | ColorScheme::NoPreference => Some(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_address_of_a_file() {
        assert_eq!(decoded("/home/me/Zoom%20call%20%E0%AE%A4.txt"), "/home/me/Zoom call த.txt");
        assert_eq!(decoded("/a%2"), "/a%2");
    }

    #[test]
    fn knows_the_free_space() {
        assert!(free_space(Path::new("/")).is_some_and(|space| space > 0));
        assert_eq!(free_space(Path::new("/nothing/here")), None);
    }
}
