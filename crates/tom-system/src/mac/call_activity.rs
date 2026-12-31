//! Which other apps use the microphone or play sound right now.

use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use objc2_core_audio::{
    AudioObjectID, kAudioHardwarePropertyProcessObjectList, kAudioProcessPropertyBundleID,
    kAudioProcessPropertyIsRunningInput, kAudioProcessPropertyIsRunningOutput, kAudioProcessPropertyPID,
};
use tom_core::call_watcher::Activity;

use super::audio_object::{SYSTEM, objects, text, value};

pub fn now() -> Vec<Activity> {
    objects(SYSTEM, kAudioHardwarePropertyProcessObjectList).into_iter().filter_map(activity).collect()
}

fn activity(app: AudioObjectID) -> Option<Activity> {
    let id = value(app, kAudioProcessPropertyPID, 0_i32)?.cast_unsigned();
    (id != std::process::id()).then(|| Activity {
        app: id,
        uses_microphone: uses_microphone(app),
        plays_sound: value(app, kAudioProcessPropertyIsRunningOutput, 0_u32) == Some(1),
    })
}

fn uses_microphone(app: AudioObjectID) -> bool {
    value(app, kAudioProcessPropertyIsRunningInput, 0_u32) == Some(1)
}

/// The app that is probably in a call. Browsers use the microphone from a helper, whose identifier starts with theirs.
pub fn call_app_name() -> Option<String> {
    let listening =
        objects(SYSTEM, kAudioHardwarePropertyProcessObjectList).into_iter().filter(|&app| uses_microphone(app));
    let identifiers: Vec<String> = listening.filter_map(|app| text(app, kAudioProcessPropertyBundleID)).collect();
    let own = identifier(&NSRunningApplication::currentApplication());
    let apps = NSWorkspace::sharedWorkspace().runningApplications();
    let app =
        apps.iter().filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular).find(|app| {
            identifier(app).filter(|identifier| Some(identifier) != own.as_ref()).is_some_and(|identifier| {
                let helper = format!("{identifier}.");
                identifiers.iter().any(|listening| *listening == identifier || listening.starts_with(&helper))
            })
        })?;
    app.localizedName().map(|name| name.to_string())
}

fn identifier(app: &NSRunningApplication) -> Option<String> {
    app.bundleIdentifier().map(|identifier| identifier.to_string())
}
