//! Which other apps use the microphone or play sound right now.

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;

use tom_core::call_watcher::Activity;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::{AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDevice};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{Interface, PWSTR, Result};

use super::recording::{Devices, Source};
use super::wide::{Wide, text};

pub fn now() -> Vec<Activity> {
    let mut activities: HashMap<u32, Activity> = HashMap::new();
    for source in [Source::Microphone, Source::Speakers] {
        for app in apps(source).unwrap_or_default() {
            let activity =
                activities.entry(app).or_insert(Activity { app, uses_microphone: false, plays_sound: false });
            activity.uses_microphone |= source == Source::Microphone;
            activity.plays_sound |= source == Source::Speakers;
        }
    }
    activities.into_values().collect()
}

/// The processes that use such a device right now.
fn apps(source: Source) -> Result<Vec<u32>> {
    let devices = Devices::new()?.all(source)?;
    Ok(devices.iter().filter_map(|device| apps_on(device).ok()).flatten().collect())
}

/// The processes that use the device right now, without Windows itself, which is number 0, and without this one: recording
/// what a device plays counts as using it too.
pub fn apps_on(device: &IMMDevice) -> Result<Vec<u32>> {
    // SAFETY: the numbers stay below the count.
    unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        let mut apps = Vec::new();
        for index in 0..sessions.GetCount()? {
            let session: IAudioSessionControl2 = sessions.GetSession(index)?.cast()?;
            if session.GetState()? == AudioSessionStateActive {
                apps.extend(session.GetProcessId());
            }
        }
        apps.retain(|&app| app != 0 && app != std::process::id());
        Ok(apps)
    }
}

/// The app that is probably in a call.
pub fn call_app_name() -> Option<String> {
    let file = program(*apps(Source::Microphone).ok()?.first()?)?;
    description(&file).or_else(|| Some(Path::new(&file).file_stem()?.to_string_lossy().into_owned()))
}

/// The file that a process runs.
pub fn program(process: u32) -> Option<String> {
    let mut path = [0_u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: Windows writes no more than the length it is given.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let result = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &raw mut length);
        drop(CloseHandle(handle));
        result.ok()?;
    }
    Some(text(&path))
}

/// What the makers call it, such as "Google Chrome".
fn description(file: &str) -> Option<String> {
    let file = Wide::new(file);
    // SAFETY: the information stays in `details` while it is read, and Windows says how long the text is.
    unsafe {
        let mut details = vec![0_u8; GetFileVersionInfoSizeW(file.pointer(), None) as usize];
        GetFileVersionInfoW(file.pointer(), None, details.len() as u32, details.as_mut_ptr().cast()).ok()?;
        let languages: &[u16] = value(&details, r"\VarFileInfo\Translation")?;
        let [language, letters, ..] = languages else { return None };
        let name: &[u16] = value(&details, &format!(r"\StringFileInfo\{language:04x}{letters:04x}\FileDescription"))?;
        Some(text(name)).filter(|name| !name.trim().is_empty())
    }
}

/// Looks up one value. Both kinds that are asked for consist of 16-bit numbers.
unsafe fn value<'a>(details: &'a [u8], name: &str) -> Option<&'a [u16]> {
    let name = Wide::new(name);
    let (mut place, mut length): (*mut c_void, u32) = (std::ptr::null_mut(), 0);
    // SAFETY: the pointers are valid, and the answer points into `details`.
    unsafe {
        let is_found = VerQueryValueW(details.as_ptr().cast(), name.pointer(), &raw mut place, &raw mut length);
        if !is_found.as_bool() || place.is_null() {
            return None;
        }
        // The length of a text is in letters, and that of other values in bytes. Both end before the information does.
        let room = (details.as_ptr_range().end as usize - place as usize) / 2;
        Some(std::slice::from_raw_parts(place.cast::<u16>(), (length as usize).min(room)))
    }
}
