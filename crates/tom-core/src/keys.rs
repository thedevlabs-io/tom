//! The keys of a keyboard, by their place. Every system has numbers of its own for them.

use std::fmt;

/// One key. The names are those of the web standard, such as "KeyT" and "AltRight".
#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub code: &'static str,
    /// What it is called on the Mac, and elsewhere.
    mac_label: &'static str,
    label: &'static str,
    /// The virtual key code of macOS. `NO_CODE` for keys that it doesn't know.
    pub mac: u16,
    /// The virtual key of Windows.
    pub windows: u16,
    /// The input event code of Linux. X11 adds 8 to it.
    pub linux: u16,
}

pub const NO_CODE: u16 = 0xFFFF;

const fn key(
    code: &'static str,
    mac_label: &'static str,
    label: &'static str,
    mac: u16,
    windows: u16,
    linux: u16,
) -> Key {
    Key { code, mac_label, label, mac, windows, linux }
}

#[rustfmt::skip]
const KEYS: &[Key] = &[
    key("KeyA", "A", "A", 0x00, 0x41, 30),
    key("KeyB", "B", "B", 0x0B, 0x42, 48),
    key("KeyC", "C", "C", 0x08, 0x43, 46),
    key("KeyD", "D", "D", 0x02, 0x44, 32),
    key("KeyE", "E", "E", 0x0E, 0x45, 18),
    key("KeyF", "F", "F", 0x03, 0x46, 33),
    key("KeyG", "G", "G", 0x05, 0x47, 34),
    key("KeyH", "H", "H", 0x04, 0x48, 35),
    key("KeyI", "I", "I", 0x22, 0x49, 23),
    key("KeyJ", "J", "J", 0x26, 0x4A, 36),
    key("KeyK", "K", "K", 0x28, 0x4B, 37),
    key("KeyL", "L", "L", 0x25, 0x4C, 38),
    key("KeyM", "M", "M", 0x2E, 0x4D, 50),
    key("KeyN", "N", "N", 0x2D, 0x4E, 49),
    key("KeyO", "O", "O", 0x1F, 0x4F, 24),
    key("KeyP", "P", "P", 0x23, 0x50, 25),
    key("KeyQ", "Q", "Q", 0x0C, 0x51, 16),
    key("KeyR", "R", "R", 0x0F, 0x52, 19),
    key("KeyS", "S", "S", 0x01, 0x53, 31),
    key("KeyT", "T", "T", 0x11, 0x54, 20),
    key("KeyU", "U", "U", 0x20, 0x55, 22),
    key("KeyV", "V", "V", 0x09, 0x56, 47),
    key("KeyW", "W", "W", 0x0D, 0x57, 17),
    key("KeyX", "X", "X", 0x07, 0x58, 45),
    key("KeyY", "Y", "Y", 0x10, 0x59, 21),
    key("KeyZ", "Z", "Z", 0x06, 0x5A, 44),
    key("Digit1", "1", "1", 0x12, 0x31, 2),
    key("Digit2", "2", "2", 0x13, 0x32, 3),
    key("Digit3", "3", "3", 0x14, 0x33, 4),
    key("Digit4", "4", "4", 0x15, 0x34, 5),
    key("Digit5", "5", "5", 0x17, 0x35, 6),
    key("Digit6", "6", "6", 0x16, 0x36, 7),
    key("Digit7", "7", "7", 0x1A, 0x37, 8),
    key("Digit8", "8", "8", 0x1C, 0x38, 9),
    key("Digit9", "9", "9", 0x19, 0x39, 10),
    key("Digit0", "0", "0", 0x1D, 0x30, 11),
    key("F1", "F1", "F1", 0x7A, 0x70, 59),
    key("F2", "F2", "F2", 0x78, 0x71, 60),
    key("F3", "F3", "F3", 0x63, 0x72, 61),
    key("F4", "F4", "F4", 0x76, 0x73, 62),
    key("F5", "F5", "F5", 0x60, 0x74, 63),
    key("F6", "F6", "F6", 0x61, 0x75, 64),
    key("F7", "F7", "F7", 0x62, 0x76, 65),
    key("F8", "F8", "F8", 0x64, 0x77, 66),
    key("F9", "F9", "F9", 0x65, 0x78, 67),
    key("F10", "F10", "F10", 0x6D, 0x79, 68),
    key("F11", "F11", "F11", 0x67, 0x7A, 87),
    key("F12", "F12", "F12", 0x6F, 0x7B, 88),
    key("F13", "F13", "F13", 0x69, 0x7C, 183),
    key("F14", "F14", "F14", 0x6B, 0x7D, 184),
    key("F15", "F15", "F15", 0x71, 0x7E, 185),
    key("F16", "F16", "F16", 0x6A, 0x7F, 186),
    key("F17", "F17", "F17", 0x40, 0x80, 187),
    key("F18", "F18", "F18", 0x4F, 0x81, 188),
    key("F19", "F19", "F19", 0x50, 0x82, 189),
    key("F20", "F20", "F20", 0x5A, 0x83, 190),
    key("Minus", "-", "-", 0x1B, 0xBD, 12),
    key("Equal", "=", "=", 0x18, 0xBB, 13),
    key("BracketLeft", "[", "[", 0x21, 0xDB, 26),
    key("BracketRight", "]", "]", 0x1E, 0xDD, 27),
    key("Backslash", "\\", "\\", 0x2A, 0xDC, 43),
    key("Semicolon", ";", ";", 0x29, 0xBA, 39),
    key("Quote", "'", "'", 0x27, 0xDE, 40),
    key("Backquote", "`", "`", 0x32, 0xC0, 41),
    key("Comma", ",", ",", 0x2B, 0xBC, 51),
    key("Period", ".", ".", 0x2F, 0xBE, 52),
    key("Slash", "/", "/", 0x2C, 0xBF, 53),
    key("Space", "Space", "Space", 0x31, 0x20, 57),
    key("Enter", "↩", "Enter", 0x24, 0x0D, 28),
    key("Tab", "⇥", "Tab", 0x30, 0x09, 15),
    key("Backspace", "⌫", "Backspace", 0x33, 0x08, 14),
    key("Delete", "⌦", "Delete", 0x75, 0x2E, 111),
    key("Escape", "⎋", "Esc", 0x35, 0x1B, 1),
    key("ArrowLeft", "←", "←", 0x7B, 0x25, 105),
    key("ArrowRight", "→", "→", 0x7C, 0x27, 106),
    key("ArrowUp", "↑", "↑", 0x7E, 0x26, 103),
    key("ArrowDown", "↓", "↓", 0x7D, 0x28, 108),
    key("Home", "↖", "Home", 0x73, 0x24, 102),
    key("End", "↘", "End", 0x77, 0x23, 107),
    key("PageUp", "⇞", "Page Up", 0x74, 0x21, 104),
    key("PageDown", "⇟", "Page Down", 0x79, 0x22, 109),
    key("Insert", "Insert", "Insert", 0x72, 0x2D, 110),
    key("Numpad0", "Num 0", "Num 0", 0x52, 0x60, 82),
    key("Numpad1", "Num 1", "Num 1", 0x53, 0x61, 79),
    key("Numpad2", "Num 2", "Num 2", 0x54, 0x62, 80),
    key("Numpad3", "Num 3", "Num 3", 0x55, 0x63, 81),
    key("Numpad4", "Num 4", "Num 4", 0x56, 0x64, 75),
    key("Numpad5", "Num 5", "Num 5", 0x57, 0x65, 76),
    key("Numpad6", "Num 6", "Num 6", 0x58, 0x66, 77),
    key("Numpad7", "Num 7", "Num 7", 0x59, 0x67, 71),
    key("Numpad8", "Num 8", "Num 8", 0x5B, 0x68, 72),
    key("Numpad9", "Num 9", "Num 9", 0x5C, 0x69, 73),
    key("NumpadDecimal", "Num .", "Num .", 0x41, 0x6E, 83),
    key("NumpadMultiply", "Num *", "Num *", 0x43, 0x6A, 55),
    key("NumpadAdd", "Num +", "Num +", 0x45, 0x6B, 78),
    key("NumpadSubtract", "Num -", "Num -", 0x4E, 0x6D, 74),
    key("NumpadDivide", "Num /", "Num /", 0x4B, 0x6F, 98),
    // Windows doesn't tell it from the other Enter key.
    key("NumpadEnter", "⌤", "Num Enter", 0x4C, 0xFFFF, 96),
    key("NumpadEqual", "Num =", "Num =", 0x51, 0x92, 117),
    key("NumLock", "⌧", "Num Lock", 0x47, 0x90, 69),
    // Beside the left Shift key, or beside the 1 on a Mac. Only some keyboards have it.
    key("IntlBackslash", "§", "\\", 0x0A, 0xE2, 86),
    key("Pause", "Pause", "Pause", 0xFFFF, 0x13, 119),
    key("ScrollLock", "Scroll Lock", "Scroll Lock", 0xFFFF, 0x91, 70),
    key("CapsLock", "⇪", "Caps Lock", 0x39, 0x14, 58),
    key("AltRight", "Right ⌥", "Right Alt", 0x3D, 0xA5, 100),
    key("AltLeft", "Left ⌥", "Left Alt", 0x3A, 0xA4, 56),
    key("SuperRight", "Right ⌘", "Right Win", 0x36, 0x5C, 126),
    key("SuperLeft", "Left ⌘", "Left Win", 0x37, 0x5B, 125),
    key("ControlRight", "Right ⌃", "Right Ctrl", 0x3E, 0xA3, 97),
    key("ControlLeft", "Left ⌃", "Left Ctrl", 0x3B, 0xA2, 29),
    key("ShiftRight", "Right ⇧", "Right Shift", 0x3C, 0xA1, 54),
    key("ShiftLeft", "Left ⇧", "Left Shift", 0x38, 0xA0, 42),
    key("Fn", "fn", "Fn", 0x3F, 0xFF, 464),
];

impl Key {
    pub fn with_code(code: &str) -> Option<Self> {
        KEYS.iter().find(|key| key.code == code).copied()
    }

    pub fn with_mac_code(code: u16) -> Option<Self> {
        KEYS.iter().find(|key| key.mac == code && code != NO_CODE).copied()
    }

    pub fn with_linux_code(code: u16) -> Option<Self> {
        KEYS.iter().find(|key| key.linux == code).copied()
    }

    /// The name on most keyboards. Another layout may have a different letter there.
    pub fn label(self) -> &'static str {
        if cfg!(target_os = "macos") { self.mac_label } else { self.label }
    }

    /// Whether the letter on it depends on the keyboard's layout.
    pub fn is_character(self) -> bool {
        self.label.chars().count() == 1 && !self.code.starts_with("Arrow")
    }

    pub fn is_function_key(self) -> bool {
        self.code.starts_with('F') && self.code[1..].parse::<u8>().is_ok()
    }

    /// The modifier that the key stands for.
    pub fn modifier(self) -> Option<Modifier> {
        Modifier::ALL.into_iter().find(|modifier| {
            self.code.strip_prefix(modifier.name()).is_some_and(|side| ["Left", "Right"].contains(&side))
        })
    }

    /// Whether it does nothing on its own, so that Tom may use it alone.
    pub fn is_modifier(self) -> bool {
        self.modifier().is_some() || self.code == "Fn"
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.code == other.code
    }
}

impl Eq for Key {}

impl fmt::Display for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code)
    }
}

/// A key that changes what the others do. In the order in which a shortcut names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modifier {
    Control,
    Alt,
    Shift,
    /// ⌘ on the Mac, and the key with the logo elsewhere.
    Super,
}

impl Modifier {
    pub const ALL: [Self; 4] = [Self::Control, Self::Alt, Self::Shift, Self::Super];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Control => "Control",
            Self::Alt => "Alt",
            Self::Shift => "Shift",
            Self::Super => "Super",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Control if cfg!(target_os = "macos") => "⌃",
            Self::Alt if cfg!(target_os = "macos") => "⌥",
            Self::Shift if cfg!(target_os = "macos") => "⇧",
            Self::Super if cfg!(target_os = "macos") => "⌘",
            Self::Super if cfg!(windows) => "Win",
            Self::Control => "Ctrl",
            Self::Alt | Self::Shift | Self::Super => self.name(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_every_key_its_own_codes() {
        for (index, key) in KEYS.iter().enumerate() {
            for other in &KEYS[index + 1..] {
                assert!(
                    key.code != other.code && key.windows != other.windows && key.linux != other.linux,
                    "{key} and {other}"
                );
                assert!(key.mac != other.mac || key.mac == NO_CODE, "{key} and {other}");
            }
        }
    }

    #[test]
    fn knows_modifiers_and_function_keys() {
        let key = |code| Key::with_code(code).unwrap();
        assert_eq!(key("AltRight").modifier(), Some(Modifier::Alt));
        assert!(key("Fn").is_modifier() && !key("KeyT").is_modifier());
        assert!(key("F5").is_function_key() && !key("KeyF").is_function_key() && !key("Fn").is_function_key());
        assert!(key("KeyT").is_character() && !key("ArrowUp").is_character() && !key("Space").is_character());
    }
}
