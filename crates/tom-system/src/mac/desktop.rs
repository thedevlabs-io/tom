//! Tom among the other apps: what it may do, which copy of it runs, and what the system opens for it.

use std::ffi::CStr;
use std::os::unix::process::parent_id;
use std::process::Command;

use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_core_graphics::CGRequestPostEventAccess;
use objc2_foundation::{NSActivityOptions, NSBundle, NSProcessInfo, NSString, NSURL};
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use tom_core::Failure;

use crate::desktop::Setting;
use crate::permissions::Permissions;

/// What the user knows the system as.
pub const SYSTEM_NAME: &str = "macOS";
pub const PASTE_KEYS: &str = "⌘V";

/// Opens a page or a folder.
pub fn open(address: &str) {
    if let Some(address) = NSURL::URLWithString(&NSString::from_str(address)) {
        NSWorkspace::sharedWorkspace().openURL(&address);
    }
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
