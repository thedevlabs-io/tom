//! Tom among the other apps: what it may do, which copy of it runs, and what the system opens for it.

use std::ffi::CStr;
use std::os::unix::process::parent_id;
use std::path::{Path, PathBuf};
use std::process::Command;

use objc2_app_kit::{NSApplication, NSModalResponseOK, NSRunningApplication, NSSavePanel, NSWorkspace};
use objc2_core_graphics::CGRequestPostEventAccess;
use objc2_foundation::{
    NSActivityOptions, NSArray, NSBundle, NSDateFormatter, NSLocale, NSNumber, NSProcessInfo, NSString, NSURL,
    NSURLResourceKey, NSURLVolumeAvailableCapacityForImportantUsageKey, NSURLVolumeAvailableCapacityKey,
};
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use tom_core::{Failure, storage};

use super::main_loop::first_thread;
use crate::desktop::{Pasting, Setting};
use crate::permissions::Permissions;

/// What the user knows the system as.
pub const SYSTEM_NAME: &str = "macOS";
pub const SYSTEM_SETTINGS: &str = "System Settings";
pub const COMPUTER: &str = "Mac";
pub const PASTE_KEYS: &str = "⌘V";

/// Who decides whether Tom may press the keys that paste.
pub fn pasting() -> Pasting {
    Pasting::AfterPermission
}

/// Opens a page or a folder.
pub fn open(address: &str) {
    if let Some(address) = NSURL::URLWithString(&NSString::from_str(address)) {
        NSWorkspace::sharedWorkspace().openURL(&address);
    }
}

/// Shows the files in their folder.
pub fn show_in_folder(files: &[PathBuf]) {
    let files: Vec<_> =
        files.iter().map(|file| NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()))).collect();
    NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&files));
}

/// Asks where to put a new file. Returns nothing if the user changed their mind.
pub fn ask_where_to_save(name: &str) -> Option<PathBuf> {
    let panel = NSSavePanel::savePanel(first_thread());
    panel.setNameFieldStringValue(&NSString::from_str(name));
    let is_chosen = panel.runModal() == NSModalResponseOK;
    let path = panel.URL().filter(|_| is_chosen)?.path()?;
    Some(PathBuf::from(path.to_string()))
}

/// Comes in front of the other apps.
pub fn come_to_front() {
    NSApplication::sharedApplication(first_thread()).activate();
}

/// Free bytes on the disk that the folder is on.
pub fn free_space(folder: &Path) -> Option<u64> {
    let folder = NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()));
    // SAFETY: the keys are constants of the system.
    let keys = unsafe { [NSURLVolumeAvailableCapacityForImportantUsageKey, NSURLVolumeAvailableCapacityKey] };
    let values = folder.resourceValuesForKeys_error(&NSArray::from_slice(&keys)).ok()?;
    // The first one also counts what macOS would clear away, but it is 0 for other disks.
    let space =
        |key: &NSURLResourceKey| values.objectForKey(key)?.downcast::<NSNumber>().ok().map(|space| space.as_u64());
    keys.into_iter().filter_map(space).max()
}

/// macOS tells the toolkit of the window whether it is dark.
pub fn prefers_dark() -> Option<bool> {
    None
}

/// Whether times look like 16:05 and not like 4:05 pm.
pub fn uses_24_hours() -> bool {
    let (template, locale) = (NSString::from_str("j"), NSLocale::currentLocale());
    let format = NSDateFormatter::dateFormatFromTemplate_options_locale(&template, 0, Some(&locale));
    !format.is_some_and(|format| format.to_string().contains('a'))
}

/// Opens the part of System Settings where the user allows something.
pub fn open_setting(setting: Setting) {
    let section = match setting {
        Setting::Microphone => "Privacy_Microphone",
        Setting::Pasting => "Privacy_Accessibility",
        Setting::SystemSound => "Privacy_AudioCapture",
        // SAFETY: the call has no preconditions.
        Setting::LoginItems => return unsafe { SMAppService::openSystemSettingsLoginItems() },
    };
    open(&format!("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?{section}"));
}

/// Puts Tom on the list of apps that may press keys, so that the user only has to turn it on.
pub fn ask_to_paste() {
    CGRequestPostEventAccess();
    open_setting(Setting::Pasting);
}

/// Two copies would both answer the same keys, such as an old one and the one on a disk image. The newest stays, so the
/// answer is always that this one may run.
pub fn become_the_only_copy() -> bool {
    // A test must not close the Tom that somebody is using.
    if storage::test_folder().is_some() {
        return true;
    }
    let Some(identifier) = NSBundle::mainBundle().bundleIdentifier() else { return true };
    let own = std::process::id().cast_signed();
    for copy in NSRunningApplication::runningApplicationsWithBundleIdentifier(&identifier) {
        if copy.processIdentifier() != own {
            copy.terminate();
        }
    }
    true
}

/// Only Tom itself may start a recording. Otherwise any other program could use the microphone through Tom.
pub fn was_started_by_tom() -> bool {
    let parent = path_of(parent_id());
    parent.is_some() && parent == path_of(std::process::id())
}

/// As the kernel knows it. Other ways to ask can write the same path differently, such as without its /private.
fn path_of(process: u32) -> Option<String> {
    let mut path = [0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the kernel writes no more than the size it is given.
    let length = unsafe { libc::proc_pidpath(process.cast_signed(), path.as_mut_ptr().cast(), path.len() as u32) };
    let path = (length > 0).then(|| CStr::from_bytes_until_nul(&path).ok()).flatten()?;
    path.to_str().ok().map(str::to_owned)
}

pub fn opens_at_login() -> bool {
    // SAFETY: these calls have no preconditions.
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}

pub fn open_at_login(is_wanted: bool) -> Result<(), Failure> {
    // SAFETY: these calls have no preconditions.
    let result = unsafe {
        let app = SMAppService::mainAppService();
        if is_wanted { app.registerAndReturnError() } else { app.unregisterAndReturnError() }
    };
    // macOS remembers the exact build that was turned on, and refuses every other one.
    result.map_err(|_| {
        Failure::new("macOS refused this. If Tom is already in its list of login items, remove it there and try again.")
    })
}

/// Keeps macOS from slowing this process down or putting the Mac to sleep, until the process ends.
pub fn stay_awake(reason: &str) {
    let options = NSActivityOptions::UserInitiated;
    let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &NSString::from_str(reason));
    std::mem::forget(activity);
}

/// Asks a new process, because macOS gives a process the same answer for as long as it lives.
pub fn current_permissions() -> Permissions {
    let known = Permissions::known();
    let Ok(program) = std::env::current_exe() else { return known };
    let answer = Command::new(program).arg("--permissions").status();
    answer.ok().and_then(|status| status.code()).and_then(Permissions::from_code).unwrap_or(known)
}
