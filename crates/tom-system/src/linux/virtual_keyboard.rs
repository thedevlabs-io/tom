//! Presses keys on desktops that offer programs a keyboard of their own, such as Sway and Hyprland.

use std::ffi::CString;
use std::io::{Seek, SeekFrom, Write};
use std::os::fd::{AsFd, FromRawFd};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_keyboard::{KeyState, KeymapFormat};
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1;

/// A keyboard that only has the keys to paste with, and one that stands for nothing. The numbers are those of Linux, with 8
/// added.
const KEYMAP: &str = r#"xkb_keymap {
xkb_keycodes "tom" { minimum = 8; maximum = 255; <VOID> = 8; <SHFT> = 50; <INSR> = 118; };
xkb_types "tom" { include "complete" };
xkb_compatibility "tom" { include "complete" };
xkb_symbols "tom" {
  key <VOID> { [ VoidSymbol ] }; key <SHFT> { [ Shift_L ] }; key <INSR> { [ Insert ] };
  modifier_map Shift { <SHFT> };
};
};
"#;
pub const NO_KEY: u16 = 0;
const SHIFT: u16 = 42;
const SHIFT_BIT: u32 = 1;

struct Nothing;

impl Dispatch<WlRegistry, GlobalListContents> for Nothing {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wayland_client::protocol::wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Nothing: ignore WlSeat);
delegate_noop!(Nothing: ZwpVirtualKeyboardManagerV1);
delegate_noop!(Nothing: ZwpVirtualKeyboardV1);

pub fn is_available() -> bool {
    with_keyboard(|_| {}).is_some()
}

/// Returns false if the desktop doesn't offer this.
pub fn press(keys: &[u16]) -> bool {
    let press = |keyboard: &ZwpVirtualKeyboardV1| {
        for &key in keys {
            keyboard.key(0, key.into(), KeyState::Pressed.into());
            if key == SHIFT {
                keyboard.modifiers(SHIFT_BIT, 0, 0, 0);
            }
        }
        for &key in keys.iter().rev() {
            keyboard.key(0, key.into(), KeyState::Released.into());
        }
        keyboard.modifiers(0, 0, 0, 0);
    };
    with_keyboard(press).is_some()
}

fn with_keyboard(work: impl FnOnce(&ZwpVirtualKeyboardV1)) -> Option<()> {
    let connection = Connection::connect_to_env().ok()?;
    let (globals, mut queue) = registry_queue_init::<Nothing>(&connection).ok()?;
    let handle = queue.handle();
    let manager: ZwpVirtualKeyboardManagerV1 = globals.bind(&handle, 1..=1, ()).ok()?;
    let seat: WlSeat = globals.bind(&handle, 1..=1, ()).ok()?;
    let keyboard = manager.create_virtual_keyboard(&seat, &handle, ());
    let keymap = CString::new(KEYMAP).ok()?;
    let file = shared_file(keymap.as_bytes_with_nul())?;
    keyboard.keymap(KeymapFormat::XkbV1.into(), file.as_fd(), keymap.as_bytes_with_nul().len() as u32);
    work(&keyboard);
    // A desktop that refuses the keyboard closes the connection.
    queue.roundtrip(&mut Nothing).ok()?;
    keyboard.destroy();
    connection.flush().ok()
}

fn shared_file(content: &[u8]) -> Option<std::fs::File> {
    // SAFETY: the name is a C string, and the descriptor belongs to nobody else.
    let mut file = unsafe {
        let descriptor = libc::memfd_create(c"tom".as_ptr(), libc::MFD_CLOEXEC);
        (descriptor >= 0).then(|| std::fs::File::from_raw_fd(descriptor))?
    };
    file.write_all(content).ok()?;
    file.seek(SeekFrom::Start(0)).ok()?;
    Some(file)
}
