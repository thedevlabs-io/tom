use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};

use crate::accent_color::AccentColor;
use crate::agent_talk::AgentSettings;
use crate::badge_position::BadgePosition;
use crate::dictation_history::HistoryLength;
use crate::failure::Failure;
use crate::language::Language;
use crate::shortcut::{Shortcut, ShortcutAction};
use crate::speech_model::SpeechModel;
use crate::storage;

pub const USUAL_SIDEBAR_WIDTH: f32 = 212.0;

/// What the user can change. Every Tom process reads the same file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Whether the user has been through the first steps.
    pub is_set_up: bool,
    /// The ones that the user picked.
    #[serde(deserialize_with = "known_shortcuts")]
    pub shortcuts: BTreeMap<String, Shortcut>,
    /// Whether the user holds the shortcut while speaking, instead of pressing it once to start and once to stop.
    pub holds_to_talk: bool,
    pub history_length: HistoryLength,
    /// How the system names the chosen microphone, or nothing for the one that the system uses.
    pub microphone: Option<String>,
    pub meeting_language: Language,
    /// The chosen model of each language.
    pub models: BTreeMap<String, String>,
    pub appearance: Appearance,
    pub accent_color: AccentColor,
    pub badge_position: BadgePosition,
    /// Whether the badge of a meeting shows how long it has been recorded.
    pub badge_shows_time: bool,
    pub badge_shows_stop_button: bool,
    pub sidebar_width: f32,
    pub window_place: Option<WindowPlace>,
    /// Whether Tom presses the keys to paste. Some systems ask for a permission as well.
    pub pastes: bool,
    /// Whether Tom looks for newer versions and installs them by itself.
    pub updates_itself: bool,
    pub agents: AgentSettings,
}

/// A key that only a later version knows must not take the other shortcuts with it.
fn known_shortcuts<'de, D: Deserializer<'de>>(values: D) -> Result<BTreeMap<String, Shortcut>, D::Error> {
    let shortcuts = BTreeMap::<String, Value>::deserialize(values)?;
    Ok(shortcuts
        .into_iter()
        .filter_map(|(action, value)| Some((action, serde_json::from_value(value).ok()?)))
        .collect())
}

/// Where the window was when it closed. The corner counts for all screens together, in pixels, or in points on a Mac. Not every
/// desktop tells it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub corner: Option<(i32, i32)>,
    pub width: f64,
    pub height: f64,
}

/// Whether the window is light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            is_set_up: false,
            shortcuts: BTreeMap::new(),
            holds_to_talk: true,
            history_length: HistoryLength::default(),
            microphone: None,
            meeting_language: Language::English,
            models: BTreeMap::new(),
            appearance: Appearance::default(),
            accent_color: AccentColor::default(),
            badge_position: BadgePosition::default(),
            badge_shows_time: false,
            badge_shows_stop_button: false,
            sidebar_width: USUAL_SIDEBAR_WIDTH,
            window_place: None,
            pastes: true,
            updates_itself: true,
            agents: AgentSettings::default(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        SettingsStore::standard().load()
    }

    /// Everything that can be read of a file that is damaged, or that comes from a later version. Without knowing how long the
    /// user wants to keep dictations, Tom deletes none.
    fn rescued_from(content: &[u8]) -> Self {
        let mut settings = Self { history_length: HistoryLength::Forever, ..Self::default() };
        let values: Map<String, Value> = serde_json::from_slice(content).unwrap_or_default();
        for (name, value) in values {
            let mut changed = json!(settings);
            changed[name] = value;
            settings = serde_json::from_value(changed).unwrap_or(settings);
        }
        settings
    }

    pub fn shortcut(&self, action: ShortcutAction) -> Option<Shortcut> {
        self.shortcuts.get(action.code()).cloned().or_else(|| action.default_shortcut())
    }

    pub fn set_shortcut(&mut self, action: ShortcutAction, shortcut: Shortcut) {
        self.shortcuts.insert(action.code().to_owned(), shortcut);
    }

    /// The model that the user chose for the language. Without its file, another one that is there takes over.
    pub fn usable_model(&self, language: Language) -> Option<&'static SpeechModel> {
        let chosen = self.models.get(language.code());
        let mut installed = SpeechModel::of(language).filter(|model| model.is_installed()).peekable();
        let first = installed.peek().copied();
        installed.find(|model| chosen.is_some_and(|id| id == model.id)).or(first)
    }

    pub fn use_model(&mut self, model: &SpeechModel) {
        self.models.insert(model.language.code().to_owned(), model.id.to_owned());
    }
}

/// Where the settings are kept.
#[derive(Clone)]
pub struct SettingsStore {
    folder: PathBuf,
}

impl SettingsStore {
    pub fn standard() -> Self {
        Self::new(storage::folder())
    }

    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    pub fn load(&self) -> Settings {
        if !self.file().exists() {
            return Settings::default();
        }
        let content = fs::read(self.file()).unwrap_or_default();
        serde_json::from_slice(&content).unwrap_or_else(|_| Settings::rescued_from(&content))
    }

    pub fn save(&self, settings: &Settings) -> Result<(), Failure> {
        storage::locked(&self.folder, || storage::write(&self.file(), &serde_json::to_vec_pretty(settings)?))
    }

    pub fn file(&self) -> PathBuf {
        self.folder.join("settings.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TemporaryFolder;

    #[test]
    fn remembers_new_shortcuts() {
        let mut settings = Settings::default();
        let picked: Shortcut = "F5".parse().unwrap();
        settings.set_shortcut(ShortcutAction::DictateEnglish, picked.clone());
        assert_eq!(settings.shortcut(ShortcutAction::DictateEnglish), Some(picked));
        assert_eq!(
            settings.shortcut(ShortcutAction::DictateTanglish),
            ShortcutAction::DictateTanglish.default_shortcut()
        );
        settings.shortcuts.clear();
        assert_eq!(
            settings.shortcut(ShortcutAction::DictateEnglish),
            ShortcutAction::DictateEnglish.default_shortcut()
        );
    }

    #[test]
    fn survives_older_newer_and_damaged_files() {
        let folder = TemporaryFolder::new();
        let store = SettingsStore::new(&*folder);
        let file = store.file();
        assert_eq!(store.load(), Settings::default());
        let shortcuts = r#"{"recordMeeting":"Control+F9","dictateEnglish":"Knee"}"#;
        fs::write(&file, format!(r#"{{"accentColor":"teal","fromTheFuture":[1],"shortcuts":{shortcuts}}}"#)).unwrap();
        let settings = store.load();
        assert_eq!((settings.accent_color, settings.holds_to_talk), (AccentColor::Teal, true));
        assert_eq!(settings.shortcut(ShortcutAction::RecordMeeting).unwrap().to_string(), "Control+F9");
        store.save(&settings).unwrap();
        assert_eq!(store.load(), settings);
    }

    #[test]
    fn deletes_no_dictations_because_of_a_damaged_file() {
        let folder = TemporaryFolder::new();
        let store = SettingsStore::new(&*folder);
        fs::write(store.file(), r#"{"historyLength":"week","accentColor":"ultraviolet","sidebarWidth":260}"#).unwrap();
        let settings = store.load();
        assert_eq!((settings.history_length, settings.sidebar_width), (HistoryLength::Week, 260.0));
        assert_eq!(settings.accent_color, AccentColor::default());
        for damaged in ["{", "", "\0\0", r#"{"historyLength":"a year"}"#] {
            fs::write(store.file(), damaged).unwrap();
            assert_eq!(store.load(), Settings { history_length: HistoryLength::Forever, ..Settings::default() });
        }
    }
}
