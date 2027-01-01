use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::keys::{Key, Modifier};
use crate::language::Language;

/// What a shortcut does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShortcutAction {
    DictateEnglish,
    DictateTanglish,
    RecordMeeting,
}

impl ShortcutAction {
    pub const ALL: [Self; 3] = [Self::DictateEnglish, Self::DictateTanglish, Self::RecordMeeting];

    pub fn language(self) -> Option<Language> {
        match self {
            Self::DictateEnglish => Some(Language::English),
            Self::DictateTanglish => Some(Language::Tanglish),
            Self::RecordMeeting => None,
        }
    }

    /// As in the settings.
    pub fn code(self) -> &'static str {
        match self {
            Self::DictateEnglish => "dictateEnglish",
            Self::DictateTanglish => "dictateTanglish",
            Self::RecordMeeting => "recordMeeting",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::DictateEnglish => "Dictate in English",
            Self::DictateTanglish => "Dictate in Tanglish",
            Self::RecordMeeting => "Start or stop recording a meeting",
        }
    }

    /// Two keys at the right side of the space bar. Meetings have none until the user picks one: a key pressed by accident
    /// must not start a recording.
    pub fn default_shortcut(self) -> Option<Shortcut> {
        let code = match self {
            Self::DictateEnglish if cfg!(target_os = "macos") => "AltRight",
            Self::DictateTanglish if cfg!(target_os = "macos") => "SuperRight",
            Self::DictateEnglish => "ControlRight",
            Self::DictateTanglish => "AltRight",
            Self::RecordMeeting => return None,
        };
        Key::with_code(code).map(Shortcut::single)
    }
}

/// One key, such as the right Option key, or a key with its modifiers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Shortcut {
    pub key: Key,
    /// In the order of `Modifier::ALL`.
    modifiers: Vec<Modifier>,
}

impl Shortcut {
    pub fn single(key: Key) -> Self {
        Self::new(key, |_| false)
    }

    pub fn new(key: Key, is_down: impl Fn(Modifier) -> bool) -> Self {
        Self { key, modifiers: Modifier::ALL.into_iter().filter(|&modifier| is_down(modifier)).collect() }
    }

    pub fn has(&self, modifier: Modifier) -> bool {
        self.modifiers.contains(&modifier)
    }

    /// Whether this is a modifier key on its own.
    pub fn is_single_modifier(&self) -> bool {
        self.modifiers.is_empty() && self.key.is_modifier()
    }

    /// A letter on its own can't be taken from every app: nobody could type it any more.
    pub fn is_usable(&self) -> bool {
        self.is_single_modifier()
            || self.key.is_function_key()
            || self.modifiers.iter().any(|&modifier| modifier != Modifier::Shift)
    }

    /// For example "⌃⇧Space" or "Ctrl+Shift+Space". `letter` is what the key types with the user's keyboard layout.
    pub fn name(&self, letter: Option<&str>) -> String {
        let key =
            letter.filter(|_| self.key.is_character()).map_or_else(|| self.key.label().to_owned(), str::to_uppercase);
        let mut parts: Vec<&str> = self.modifiers.iter().map(|modifier| modifier.label()).collect();
        parts.push(&key);
        parts.join(if cfg!(target_os = "macos") { "" } else { "+" })
    }
}

/// As in the settings, such as "Control+Shift+Space".
impl fmt::Display for Shortcut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for modifier in &self.modifiers {
            write!(formatter, "{}+", modifier.name())?;
        }
        write!(formatter, "{}", self.key)
    }
}

impl FromStr for Shortcut {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let key = parts.pop().and_then(Key::with_code).ok_or_else(|| format!("no key in “{text}”"))?;
        if let Some(unknown) = parts.iter().find(|part| Modifier::ALL.iter().all(|modifier| modifier.name() != **part))
        {
            return Err(format!("“{unknown}” isn’t a modifier"));
        }
        Ok(Self::new(key, |modifier| parts.contains(&modifier.name())))
    }
}

impl TryFrom<String> for Shortcut {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Shortcut> for String {
    fn from(shortcut: Shortcut) -> Self {
        shortcut.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(text: &str) -> Shortcut {
        text.parse().unwrap()
    }

    #[test]
    fn has_a_readable_name() {
        for (text, mac, other) in [
            ("Control+Shift+Space", "⌃⇧Space", "Ctrl+Shift+Space"),
            ("F5", "F5", "F5"),
            ("Alt+Control+ArrowLeft", "⌃⌥←", "Ctrl+Alt+←"),
            ("AltRight", "Right ⌥", "Right Alt"),
            ("Fn", "fn", "Fn"),
        ] {
            assert_eq!(shortcut(text).name(None), if cfg!(target_os = "macos") { mac } else { other });
        }
        assert!(shortcut("Control+KeyQ").name(Some("a")).ends_with('A'));
        assert!(shortcut("F5").name(Some("x")).ends_with("F5"));
    }

    #[test]
    fn leaves_keys_alone_that_people_type_with() {
        for text in ["Super+KeyT", "F5", "AltRight", "Shift+F5", "Control+Alt+KeyE"] {
            assert!(shortcut(text).is_usable(), "{text}");
        }
        for text in ["KeyT", "Shift+KeyT", "Space", "Enter"] {
            assert!(!shortcut(text).is_usable(), "{text}");
        }
    }

    #[test]
    fn survives_being_saved() {
        let picked = Shortcut::new(Key::with_code("KeyT").unwrap(), |modifier| modifier != Modifier::Super);
        assert_eq!(picked.to_string(), "Control+Alt+Shift+KeyT");
        assert_eq!(shortcut(&picked.to_string()), picked);
        for wrong in ["", "Nothing", "Hyper+KeyT", "Control+"] {
            assert!(wrong.parse::<Shortcut>().is_err());
        }
    }

    #[test]
    fn starts_with_two_different_keys() {
        let [english, tanglish, meeting] = ShortcutAction::ALL.map(ShortcutAction::default_shortcut);
        assert!(
            english.as_ref().is_some_and(Shortcut::is_single_modifier)
                && tanglish.as_ref().is_some_and(Shortcut::is_single_modifier)
        );
        assert!(english != tanglish && meeting.is_none());
    }
}
