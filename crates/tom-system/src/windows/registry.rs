//! Where Windows keeps its settings.

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW,
    RegGetValueW, RegSetKeyValueW,
};

use super::wide::{Wide, text};

pub fn user_text(key: &str, name: &str) -> Option<String> {
    read_text(HKEY_CURRENT_USER, key, name)
}

pub fn computer_text(key: &str, name: &str) -> Option<String> {
    read_text(HKEY_LOCAL_MACHINE, key, name)
}

fn read_text(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (key, name) = (Wide::new(key), Wide::new(name));
    let mut value = [0_u16; 1024];
    let mut size = size_of_val(&value) as u32;
    // SAFETY: Windows writes no more than the size it is given.
    let status = unsafe {
        let place = value.as_mut_ptr().cast();
        RegGetValueW(root, key.pointer(), name.pointer(), RRF_RT_REG_SZ, None, Some(place), Some(&raw mut size))
    };
    (status == ERROR_SUCCESS).then(|| text(&value))
}

pub fn user_number(key: &str, name: &str) -> Option<u32> {
    let (key, name) = (Wide::new(key), Wide::new(name));
    let (mut value, mut size) = (0_u32, size_of::<u32>() as u32);
    // SAFETY: as above.
    let status = unsafe {
        let place = (&raw mut value).cast();
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.pointer(),
            name.pointer(),
            RRF_RT_REG_DWORD,
            None,
            Some(place),
            Some(&raw mut size),
        )
    };
    (status == ERROR_SUCCESS).then_some(value)
}

/// Returns whether Windows took it.
pub fn set_user_text(key: &str, name: &str, value: &str) -> bool {
    let (key, name, value) = (Wide::new(key), Wide::new(name), Wide::new(value));
    // SAFETY: the texts live during the call, and the size is that of the value.
    let status = unsafe {
        let content = Some(value.units().as_ptr().cast());
        RegSetKeyValueW(HKEY_CURRENT_USER, key.pointer(), name.pointer(), REG_SZ.0, content, value.bytes())
    };
    status == ERROR_SUCCESS
}

pub fn remove_user_value(key: &str, name: &str) -> bool {
    let (key, name) = (Wide::new(key), Wide::new(name));
    // SAFETY: the texts live during the call.
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.pointer(), name.pointer()) == ERROR_SUCCESS }
}
