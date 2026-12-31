//! Reads what Core Audio knows about devices, taps and the apps that use them.

use std::ffi::c_void;
use std::mem;
use std::ptr::{self, NonNull};

use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID, AudioObjectPropertyAddress,
    AudioObjectPropertyScope, AudioObjectPropertySelector, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
};
use objc2_core_foundation::{CFRetained, CFString};

pub const SYSTEM: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;

pub fn address(selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress { mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain }
}

/// Reads a value whose every pattern of bytes is valid, such as a number.
pub fn value<T: Copy>(object: AudioObjectID, selector: AudioObjectPropertySelector, initial: T) -> Option<T> {
    let mut value = initial;
    let mut size = mem::size_of::<T>() as u32;
    let address = address(selector, kAudioObjectPropertyScopeGlobal);
    // SAFETY: the pointers are valid, and `size` keeps Core Audio inside `value`.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    (status == 0).then_some(value)
}

pub fn text(object: AudioObjectID, selector: AudioObjectPropertySelector) -> Option<String> {
    let text = value(object, selector, ptr::null::<CFString>())?;
    let text = NonNull::new(text.cast_mut())?;
    // SAFETY: Core Audio hands over the text, so it has to be released here.
    Some(unsafe { CFRetained::from_raw(text) }.to_string())
}

pub fn objects(object: AudioObjectID, selector: AudioObjectPropertySelector) -> Vec<AudioObjectID> {
    let address = address(selector, kAudioObjectPropertyScopeGlobal);
    let mut size = size(object, &address);
    let mut objects: Vec<AudioObjectID> = vec![0; size as usize / mem::size_of::<AudioObjectID>()];
    let Some(first) = NonNull::new(objects.as_mut_ptr()) else { return Vec::new() };
    // SAFETY: the pointers are valid, and `size` keeps Core Audio inside `objects`.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            first.cast::<c_void>(),
        )
    };
    objects.truncate(if status == 0 { size as usize / mem::size_of::<AudioObjectID>() } else { 0 });
    objects
}

/// How many bytes a property has, or 0 without it.
pub fn size(object: AudioObjectID, address: &AudioObjectPropertyAddress) -> u32 {
    let mut size = 0;
    // SAFETY: the pointers are valid.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(object, NonNull::from(address), 0, ptr::null(), NonNull::from(&mut size))
    };
    if status == 0 { size } else { 0 }
}
