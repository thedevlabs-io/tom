use tom_core::Language;
use tom_core::update::UpdateStatus;
use tom_system::clipboard;
use tom_system::desktop::PASTE_KEYS;
use tom_system::permissions::{Permission, Permissions};
use tom_system::tray::MenuItem;

/// Longer texts are cut off in the menu.
const LONGEST_TEXT: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    CopyLastText,
    OpenWindow,
    StartOrStopMeeting,
    AllowMicrophone,
    AllowSystemSound,
    AllowPasting,
    LookForUpdate,
    InstallUpdate,
    OpenUpdatePage,
    Quit,
}

impl MenuAction {
    const ALL: [Self; 10] = [
        Self::CopyLastText,
        Self::OpenWindow,
        Self::StartOrStopMeeting,
        Self::AllowMicrophone,
        Self::AllowSystemSound,
        Self::AllowPasting,
        Self::LookForUpdate,
        Self::InstallUpdate,
        Self::OpenUpdatePage,
        Self::Quit,
    ];

    pub fn with_id(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.id() == id)
    }

    fn id(self) -> u32 {
        self as u32 + 1
    }

    fn item(self, title: impl Into<String>) -> MenuItem {
        MenuItem::Action { id: self.id(), title: title.into(), detail: None }
    }
}

/// What Tom's menu says.
#[derive(Default)]
pub struct Menu {
    /// Something that the user should know. It goes away once they have seen it.
    pub notice: Option<String>,
    pub is_recording: bool,
    pub are_others_not_heard: bool,
    pub permissions: Option<Permissions>,
    pub update: UpdateStatus,
    last_text: Option<LastText>,
}

/// The newest dictation, which is on the clipboard until something else is copied.
struct LastText {
    text: String,
    clipboard_version: Option<u64>,
}

impl Menu {
    pub fn remember(&mut self, text: &str, is_on_clipboard: bool) {
        let clipboard_version = clipboard::version().filter(|_| is_on_clipboard);
        self.last_text = Some(LastText { text: text.to_owned(), clipboard_version });
    }

    pub fn copy_last_text(&mut self) {
        let Some(LastText { text, .. }) = self.last_text.take() else { return };
        let is_copied = clipboard::copy(&text).is_ok();
        self.remember(&text, is_copied);
    }

    pub fn items(&self, meeting_language: Language) -> Vec<MenuItem> {
        let mut items = Vec::new();
        if let Some(notice) = &self.notice {
            items.extend([MenuItem::Text(notice.clone()), MenuItem::Separator]);
        }
        if let Some(last) = &self.last_text {
            items.extend([last.item(), MenuItem::Separator]);
        }
        let record = format!("Record Meeting in {}", meeting_language.name());
        let meeting = if self.is_recording { "Stop Recording Meeting".to_owned() } else { record };
        items.extend([
            MenuAction::OpenWindow.item("Open Tom"),
            MenuAction::StartOrStopMeeting.item(meeting),
            MenuItem::Separator,
        ]);
        let missing = self.missing_permissions();
        if !missing.is_empty() {
            items.extend(missing);
            items.push(MenuItem::Separator);
        }
        items.extend([self.update_item(), MenuAction::Quit.item("Quit Tom")]);
        items
    }

    fn update_item(&self) -> MenuItem {
        match &self.update {
            UpdateStatus::Ready(version) => MenuAction::InstallUpdate.item(format!("Restart to Update to {version}")),
            UpdateStatus::Available(version) => MenuAction::OpenUpdatePage.item(format!("Get Tom {version}…")),
            _ => MenuAction::LookForUpdate.item("Check for Updates…"),
        }
    }

    fn missing_permissions(&self) -> Vec<MenuItem> {
        let mut items = Vec::new();
        if self.permissions.is_some_and(|permissions| permissions.microphone != Permission::Allowed) {
            items.push(MenuAction::AllowMicrophone.item("Allow the Microphone…"));
        }
        if self.are_others_not_heard {
            items.push(MenuAction::AllowSystemSound.item("Allow System Audio…"));
        }
        if self.permissions.is_some_and(|permissions| !permissions.can_paste) {
            items.push(MenuAction::AllowPasting.item("Let Tom Paste for You…"));
        }
        items
    }
}

impl LastText {
    fn item(&self) -> MenuItem {
        let is_on_clipboard = self.clipboard_version.is_some() && clipboard::version() == self.clipboard_version;
        let detail = if is_on_clipboard {
            format!("On the clipboard. Press {PASTE_KEYS} to paste it.")
        } else {
            "Click to copy it again.".to_owned()
        };
        let title = format!("“{}”", beginning(&self.text));
        MenuItem::Action { id: MenuAction::CopyLastText.id(), title, detail: Some(detail) }
    }
}

fn beginning(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() <= LONGEST_TEXT {
        return text.to_owned();
    }
    let start: String = text.chars().take(LONGEST_TEXT).collect();
    format!("{}…", start.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(menu: &Menu) -> Vec<String> {
        let title = |item| match item {
            MenuItem::Text(title) | MenuItem::Action { title, .. } => title,
            MenuItem::Separator => "-".to_owned(),
        };
        menu.items(Language::Tanglish).into_iter().map(title).collect()
    }

    #[test]
    fn is_short_when_nothing_is_wrong() {
        let permissions = Permissions { microphone: Permission::Allowed, can_paste: true };
        let menu = Menu { permissions: Some(permissions), ..Menu::default() };
        let usual = ["Open Tom", "Record Meeting in Tanglish", "-", "Check for Updates…", "Quit Tom"];
        assert_eq!(titles(&menu), usual);
    }

    #[test]
    fn offers_what_is_missing() {
        let permissions = Permissions { microphone: Permission::Refused, can_paste: false };
        let menu = Menu {
            notice: Some("Something.".into()),
            is_recording: true,
            are_others_not_heard: true,
            permissions: Some(permissions),
            update: UpdateStatus::Ready("9.0.0".into()),
            last_text: None,
        };
        let expected = [
            "Something.",
            "-",
            "Open Tom",
            "Stop Recording Meeting",
            "-",
            "Allow the Microphone…",
            "Allow System Audio…",
            "Let Tom Paste for You…",
            "-",
            "Restart to Update to 9.0.0",
            "Quit Tom",
        ];
        assert_eq!(titles(&menu), expected);
    }

    #[test]
    fn cuts_off_a_long_text() {
        assert_eq!(beginning(" Merge it. "), "Merge it.");
        assert_eq!(beginning(&"நாளைக்கு ".repeat(20)).chars().last(), Some('…'));
        assert!(beginning(&"word ".repeat(20)).chars().count() <= LONGEST_TEXT + 1);
    }

    #[test]
    fn finds_every_action_again() {
        for action in MenuAction::ALL {
            assert_eq!(MenuAction::with_id(action.id()), Some(action));
        }
        assert_eq!(MenuAction::with_id(0), None);
    }
}
