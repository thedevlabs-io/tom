//! What the user chose in Tom 0.6 and before. That Tom was another program, and macOS kept its settings.

use objc2::runtime::AnyObject;
use objc2_foundation::{NSData, NSDictionary, NSNumber, NSString, NSUserDefaults};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use tom_core::Language;
use tom_core::dictation_history::HistoryLength;
use tom_core::keys::Key;
use tom_core::settings::Settings;
use tom_core::shortcut::{Shortcut, ShortcutAction};

use super::shortcuts::carbon_code;

/// In Carbon's codes.
#[derive(Deserialize)]
struct EarlierShortcut {
    key: u16,
    modifiers: u32,
}

impl EarlierShortcut {
    fn shortcut(&self) -> Option<Shortcut> {
        let key = Key::with_mac_code(self.key)?;
        Some(Shortcut::new(key, |modifier| self.modifiers & carbon_code(modifier) != 0))
    }
}

/// The usual settings, where the user chose nothing else.
pub fn earlier_settings() -> Settings {
    settings_in(&Values(&NSUserDefaults::standardUserDefaults().dictionaryRepresentation()))
}

fn settings_in(values: &Values) -> Settings {
    let mut settings = Settings {
        is_set_up: values.is_on("isSetUp"),
        holds_to_talk: !values.is_on("pressToStartAndStop"),
        history_length: values.number("historyDays").map_or_else(HistoryLength::default, |days| match days as i64 {
            0 => HistoryLength::Nothing,
            7 => HistoryLength::Week,
            30 => HistoryLength::Month,
            _ => HistoryLength::Forever,
        }),
        microphone: values.text("microphone"),
        badge_shows_time: values.is_on("badgeShowsTime"),
        badge_shows_stop_button: values.is_on("badgeShowsStopButton"),
        ..Settings::default()
    };
    values.copy_choice("appearance", &mut settings.appearance);
    values.copy_choice("accentColor", &mut settings.accent_color);
    values.copy_choice("badgePosition", &mut settings.badge_position);
    values.copy_choice("meetingLanguage", &mut settings.meeting_language);
    if let Some(width) = values.number("sidebarWidth") {
        settings.sidebar_width = width as f32;
    }
    for language in Language::ALL {
        if let Some(model) = values.text(&format!("model.{}", language.code())) {
            settings.models.insert(language.code().to_owned(), model);
        }
    }
    for action in ShortcutAction::ALL {
        let earlier: Option<EarlierShortcut> = values.json(&format!("shortcut.{}", action.code()));
        if let Some(shortcut) = earlier.and_then(|shortcut| shortcut.shortcut()) {
            settings.set_shortcut(action, shortcut);
        }
    }
    settings
}

struct Values<'a>(&'a NSDictionary<NSString, AnyObject>);

impl Values<'_> {
    fn is_on(&self, name: &str) -> bool {
        self.number(name).is_some_and(|number| number != 0.0)
    }

    fn number(&self, name: &str) -> Option<f64> {
        Some(self.0.objectForKey(&NSString::from_str(name))?.downcast::<NSNumber>().ok()?.as_f64())
    }

    fn text(&self, name: &str) -> Option<String> {
        Some(self.0.objectForKey(&NSString::from_str(name))?.downcast::<NSString>().ok()?.to_string())
    }

    fn json<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let data = self.0.objectForKey(&NSString::from_str(name))?.downcast::<NSData>().ok()?;
        serde_json::from_slice(&data.to_vec()).ok()
    }

    /// Choices have the same names as before.
    fn copy_choice<T: DeserializeOwned>(&self, name: &str, choice: &mut T) {
        if let Some(value) = self.text(name).and_then(|text| serde_json::from_value(text.into()).ok()) {
            *choice = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use objc2::rc::Retained;
    use tom_core::accent_color::AccentColor;
    use tom_core::badge_position::BadgePosition;
    use tom_core::settings::Appearance;

    use super::*;

    fn settings(values: &[(&str, Retained<AnyObject>)]) -> Settings {
        let names: Vec<_> = values.iter().map(|(name, _)| NSString::from_str(name)).collect();
        let names: Vec<&NSString> = names.iter().map(|name| &**name).collect();
        let values: Vec<Retained<AnyObject>> = values.iter().map(|(_, value)| value.clone()).collect();
        settings_in(&Values(&NSDictionary::from_retained_objects(&names, &values)))
    }

    fn text(text: &str) -> Retained<AnyObject> {
        NSString::from_str(text).into_super().into()
    }

    fn number(number: f64) -> Retained<AnyObject> {
        NSNumber::new_f64(number).into_super().into_super().into()
    }

    fn data(text: &str) -> Retained<AnyObject> {
        NSData::with_bytes(text.as_bytes()).into_super().into()
    }

    #[test]
    fn keeps_what_the_user_chose_in_tom_0_6() {
        let settings = settings(&[
            ("isSetUp", number(1.0)),
            ("pressToStartAndStop", number(1.0)),
            ("historyDays", number(-1.0)),
            ("microphone", text("BuiltInMicrophoneDevice")),
            ("meetingLanguage", text("ta")),
            ("model.en", text("cohere-2-nano")),
            ("appearance", text("dark")),
            ("accentColor", text("graphite")),
            ("badgePosition", text("bottomLeft")),
            ("badgeShowsTime", number(1.0)),
            ("sidebarWidth", number(260.5)),
            ("shortcut.dictateEnglish", data(r#"{"key":96,"modifiers":0}"#)),
            ("shortcut.recordMeeting", data(r#"{"modifiers":4608,"key":46}"#)),
        ]);
        assert!(settings.is_set_up && !settings.holds_to_talk && settings.badge_shows_time);
        assert!(!settings.badge_shows_stop_button);
        assert_eq!(settings.history_length, HistoryLength::Forever);
        assert_eq!(settings.microphone.as_deref(), Some("BuiltInMicrophoneDevice"));
        assert_eq!(settings.meeting_language, Language::Tanglish);
        assert_eq!(settings.models.get("en").map(String::as_str), Some("cohere-2-nano"));
        assert_eq!((settings.appearance, settings.accent_color), (Appearance::Dark, AccentColor::Graphite));
        assert_eq!((settings.badge_position, settings.sidebar_width), (BadgePosition::BottomLeft, 260.5));
        let shortcut = |action| settings.shortcut(action).map(|shortcut| shortcut.to_string());
        assert_eq!(shortcut(ShortcutAction::DictateEnglish).as_deref(), Some("F5"));
        assert_eq!(shortcut(ShortcutAction::DictateTanglish).as_deref(), Some("SuperRight"));
        assert_eq!(shortcut(ShortcutAction::RecordMeeting).as_deref(), Some("Control+Shift+KeyM"));
    }

    #[test]
    fn uses_the_usual_settings_where_there_was_nothing() {
        assert_eq!(settings(&[]), Settings::default());
        assert_eq!(settings(&[("accentColor", text("beige")), ("historyDays", text("?"))]), Settings::default());
    }
}
