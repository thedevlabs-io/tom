//! Keys straight from the keyboards. Linux only allows that for members of the group "input", because such a program sees
//! everything that is typed. Tom looks for its own keys, and keeps nothing.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::PoisonError;
use std::thread;
use std::time::{Duration, Instant};

use tom_core::keys::Key;
use tom_core::lone_keys::KeyEvent;

use super::{Watch, server};
use crate::system::virtual_keyboard::{self, NO_KEY};
use crate::system::x11::Display;

const FOLDER: &str = "/dev/input";
const KEYS: u16 = 1;
const EVENT_SIZE: usize = size_of::<libc::input_event>();
/// Every keyboard has them, and hardly anything else does.
const TYPICAL_KEYS: [u16; 3] = [30, 44, 57];
/// A keyboard may be plugged in while Tom runs.
const TIME_BETWEEN_LOOKS: Duration = Duration::from_secs(5);

pub fn can_be_read() -> bool {
    !readable_devices(&HashMap::new()).is_empty()
}

/// Returns whether there is a keyboard that Tom may read.
pub fn watch(watch: &Watch) -> bool {
    let devices = readable_devices(&HashMap::new());
    if devices.is_empty() {
        return false;
    }
    let watch = watch.clone();
    thread::spawn(move || follow(devices, &watch));
    true
}

fn follow(mut devices: HashMap<PathBuf, File>, watch: &Watch) {
    loop {
        let next_check = watch.keys.lock().unwrap_or_else(PoisonError::into_inner).lone.next_check();
        let deadline = Instant::now() + TIME_BETWEEN_LOOKS;
        wait(&devices, next_check.map_or(deadline, |check| check.min(deadline)));
        let mut events = Vec::new();
        // One that can't be read any more was unplugged.
        devices.retain(|_, device| read_events(device).map(|new| events.extend(new)).is_some());
        if Instant::now() >= deadline {
            let new = readable_devices(&devices);
            devices.extend(new);
        }
        let mut menu_key = None;
        watch.report(|keys| {
            let now = Instant::now();
            let mut reported: Vec<KeyEvent> = keys.lone.check(now).into_iter().collect();
            for (code, value) in events {
                reported.extend(match (Key::with_linux_code(code), value) {
                    (Some(key), 0) => keys.release(key),
                    (Some(key), 1) => keys.press(key, now),
                    // Another key, or a button of the mouse.
                    (None, 1) => keys.lone.press_other(now).into_iter().collect(),
                    _ => Vec::new(),
                });
            }
            menu_key = keys.take_menu_key();
            reported
        });
        if let Some(key) = menu_key {
            // The X server that older apps use may only start now.
            thread::spawn(move || keep_menus_closed(key));
        }
    }
}

/// Without an X server, Tom doesn't know what the key is with the user's layout, and leaves it alone.
fn keep_menus_closed(key: Key) {
    if Display::open().is_some_and(|display| server::opens_menu(&display, key)) {
        virtual_keyboard::press(&[NO_KEY]);
    }
}

fn wait(devices: &HashMap<PathBuf, File>, deadline: Instant) {
    let descriptor = |device: &File| libc::pollfd { fd: device.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    let mut descriptors: Vec<libc::pollfd> = devices.values().map(descriptor).collect();
    let time = deadline.saturating_duration_since(Instant::now()).as_millis() as i32 + 1;
    // SAFETY: the list lives during the call, and its files are open.
    unsafe { libc::poll(descriptors.as_mut_ptr(), descriptors.len() as libc::nfds_t, time) };
}

/// The codes and values of new key events, or nothing if the device has gone.
fn read_events(device: &mut File) -> Option<Vec<(u16, i32)>> {
    let mut buffer = [0; 64 * EVENT_SIZE];
    match device.read(&mut buffer) {
        Ok(length) => {
            Some(buffer[..length].as_chunks::<EVENT_SIZE>().0.iter().filter_map(|event| key_event(event)).collect())
        }
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => Some(Vec::new()),
        Err(_) => None,
    }
}

/// An event ends with its kind, its code and its value. Before that comes its time, which has a different size on small
/// computers.
fn key_event(event: &[u8]) -> Option<(u16, i32)> {
    let [kind_low, kind_high, code_low, code_high, value @ ..] = &event[EVENT_SIZE - 8..] else { return None };
    let is_key = u16::from_ne_bytes([*kind_low, *kind_high]) == KEYS;
    let value = i32::from_ne_bytes(value.try_into().ok()?);
    is_key.then_some((u16::from_ne_bytes([*code_low, *code_high]), value))
}

fn readable_devices(known: &HashMap<PathBuf, File>) -> HashMap<PathBuf, File> {
    let entries = fs::read_dir(FOLDER).into_iter().flatten().flatten().map(|entry| entry.path());
    let devices = entries.filter(|path| {
        path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("event")) && !known.contains_key(path)
    });
    devices.filter_map(|path| Some((path.clone(), open(&path)?))).collect()
}

fn open(path: &PathBuf) -> Option<File> {
    let mut options = File::options();
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NONBLOCK);
    let device = options.read(true).open(path).ok()?;
    has_keys(&device).then_some(device)
}

fn has_keys(device: &File) -> bool {
    let mut keys = [0_u8; 96];
    // The request for the list of keys: read, so many bytes, from "E", number 0x20 plus the kind of event.
    let request = 2 << 30 | (keys.len() as libc::c_ulong) << 16 | 0x45 << 8 | (0x20 + libc::c_ulong::from(KEYS));
    // SAFETY: the kernel writes no more than the size in the request.
    let status = unsafe { libc::ioctl(device.as_raw_fd(), request as _, keys.as_mut_ptr()) };
    status >= 0 && TYPICAL_KEYS.iter().all(|&key| keys[usize::from(key / 8)] & 1 << (key % 8) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_keys() {
        let event = |kind: u16, code: u16, value: i32| {
            let mut bytes = vec![0; EVENT_SIZE - 8];
            bytes.extend(kind.to_ne_bytes().into_iter().chain(code.to_ne_bytes()).chain(value.to_ne_bytes()));
            bytes
        };
        assert_eq!(key_event(&event(1, 97, 1)), Some((97, 1)));
        assert_eq!(key_event(&event(4, 4, 30)), None);
    }
}
