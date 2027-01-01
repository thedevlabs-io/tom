use std::collections::HashMap;
use std::thread;
use std::time::{Duration, Instant};

use tom_core::dictation_history::{DictationHistory, HistoryLength};
use tom_core::helper_event::WindowRequest;
use tom_core::keys::{Key, Modifier};
use tom_core::settings::{Settings, SettingsStore};
use tom_core::shortcut::{Shortcut, ShortcutAction};
use tom_system::badge::Badge;
use tom_system::desktop::{self, SYSTEM_NAME};
use tom_system::microphone;
use tom_system::permissions::{Permission, Permissions};
use tom_system::shortcuts::{DesktopKey, desktop_keys, is_used_by_system, letter};
use tom_system::sound::InputDevice;

use crate::updates::{Updater, tell_waiting_app};

const CHECK_INTERVAL: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_mins(5);
const PREVIEW: Duration = Duration::from_secs(3);

/// Shortcuts, settings and permissions.
pub struct Options {
    pub settings: Settings,
    pub permissions: Permissions,
    /// The user went to the system's settings to let Tom paste, but it isn't allowed yet.
    pub waiting_to_paste_since: Option<Instant>,
    pub microphones: Vec<InputDevice>,
    pub opens_at_login: bool,
    pub login_problem: Option<String>,
    pub problem: Option<String>,
    /// A shorter history that would delete so many dictations, until the user agrees.
    pub pending_history: Option<(HistoryLength, usize)>,
    /// The shortcut that the user is picking right now.
    pub picking: Option<ShortcutAction>,
    pub shortcut_problem: Option<(ShortcutAction, String)>,
    /// The keys that the user can't pick here, on some desktops.
    pub desktop_keys: HashMap<ShortcutAction, DesktopKey>,
    /// A modifier key that was pressed alone, and may turn out to be the whole shortcut.
    lone_modifier: Option<Key>,
    store: SettingsStore,
    history: DictationHistory,
    updater: Updater,
}

impl Options {
    pub fn new(store: SettingsStore, history: DictationHistory, updater: Updater) -> Self {
        Self {
            settings: store.load(),
            permissions: Permissions::known(),
            waiting_to_paste_since: None,
            microphones: microphone::input_devices(),
            opens_at_login: desktop::opens_at_login(),
            login_problem: None,
            problem: None,
            pending_history: None,
            picking: None,
            shortcut_problem: None,
            desktop_keys: desktop_keys(),
            lone_modifier: None,
            store,
            history,
            updater,
        }
    }

    /// The user may come back from the system's settings, or have plugged in a microphone.
    pub fn look_again(&mut self) {
        self.updater.look_up_theme();
        self.updater.look_up_permissions();
        self.microphones = microphone::input_devices();
        self.opens_at_login = desktop::opens_at_login();
        self.desktop_keys = desktop_keys();
    }

    pub fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.problem =
            self.store.save(&self.settings).err().map(|failure| format!("Tom couldn’t save this: {failure}"));
    }

    /// For what the badge and the icon show.
    pub fn change_look(&mut self, change: impl FnOnce(&mut Settings)) {
        self.change(change);
        tell_waiting_app(&WindowRequest::LookChanged);
    }

    /// Shows the badge of a meeting for a moment. While one is recorded there is a real badge, which changes by itself.
    pub fn change_badge(&mut self, is_recording: bool, change: impl FnOnce(&mut Settings)) {
        self.change_look(change);
        if !is_recording {
            let settings = self.settings.clone();
            thread::spawn(move || show_badge_for_a_moment(&settings));
        }
    }

    // MARK: - Shortcuts

    /// The key of an action, as the user knows it. Where the desktop can only run commands, it is the command.
    pub fn key_name(&self, action: ShortcutAction) -> Option<String> {
        match self.desktop_keys.get(&action) {
            Some(DesktopKey::Watched(name) | DesktopKey::Runs(name)) => Some(name.clone()),
            None => self.settings.shortcut(action).as_ref().map(name),
        }
    }

    pub fn only_runs_commands(&self) -> bool {
        self.desktop_keys.values().any(|key| matches!(key, DesktopKey::Runs(_)))
    }

    pub fn uses_default_shortcuts(&self) -> bool {
        ShortcutAction::ALL.iter().all(|&action| self.settings.shortcut(action) == action.default_shortcut())
    }

    pub fn use_default_shortcuts(&mut self) {
        self.shortcut_problem = None;
        self.change(|settings| settings.shortcuts.clear());
        tell_waiting_app(&WindowRequest::UseNewShortcuts);
    }

    pub fn hold_to_talk(&mut self, is_held: bool) {
        self.change(|settings| settings.holds_to_talk = is_held);
        tell_waiting_app(&WindowRequest::UseNewShortcuts);
    }

    pub fn pick_shortcut(&mut self, action: ShortcutAction) {
        self.stop_picking();
        self.picking = Some(action);
        (self.shortcut_problem, self.lone_modifier) = (None, None);
        tell_waiting_app(&WindowRequest::PauseShortcuts);
    }

    pub fn stop_picking(&mut self) {
        if self.picking.take().is_some() {
            tell_waiting_app(&WindowRequest::UseNewShortcuts);
        }
    }

    /// Takes a key while the user picks a shortcut. `is_down` tells which modifiers are down, without the key itself.
    pub fn take_key(&mut self, key: Key, is_pressed: bool, is_down: impl Fn(Modifier) -> bool) {
        let Some(action) = self.picking else { return };
        let is_alone = !Modifier::ALL.into_iter().any(&is_down);
        if key.is_modifier() {
            let is_whole_shortcut = !is_pressed && self.lone_modifier == Some(key);
            self.lone_modifier = (is_pressed && is_alone).then_some(key);
            if is_whole_shortcut {
                self.use_shortcut(Shortcut::single(key), action);
            }
        } else if is_pressed {
            self.lone_modifier = None;
            if key.code == "Escape" && is_alone {
                self.shortcut_problem = None;
                return self.stop_picking();
            }
            self.use_shortcut(Shortcut::new(key, is_down), action);
        }
    }

    fn use_shortcut(&mut self, shortcut: Shortcut, action: ShortcutAction) {
        self.shortcut_problem = self.reason_against(&shortcut, action).map(|reason| (action, reason));
        if self.shortcut_problem.is_none() {
            self.change(|settings| settings.set_shortcut(action, shortcut));
            self.stop_picking();
        }
    }

    fn reason_against(&self, shortcut: &Shortcut, action: ShortcutAction) -> Option<String> {
        let name = name(shortcut);
        if !shortcut.is_usable() {
            let advice = if cfg!(target_os = "macos") {
                "Right ⌥, or add ⌃, ⌥ or ⌘"
            } else {
                "Right Ctrl, or add Ctrl or Alt"
            };
            return Some(format!("You need {name} for typing. Try a key like {advice}."));
        }
        let other = ShortcutAction::ALL
            .into_iter()
            .find(|&other| other != action && self.settings.shortcut(other).as_ref() == Some(shortcut));
        if let Some(other) = other {
            return Some(format!("{name} is already used for “{}”.", other.name()));
        }
        is_used_by_system(shortcut).then(|| format!("{SYSTEM_NAME} already uses {name}."))
    }

    // MARK: - History

    pub fn choose_history(&mut self, length: HistoryLength) {
        let count = self.history.count_old(length).unwrap_or(0);
        if count > 0 {
            self.pending_history = Some((length, count));
        } else {
            self.change(|settings| settings.history_length = length);
        }
    }

    // MARK: - Permissions

    pub fn open_at_login(&mut self, is_wanted: bool) {
        self.login_problem = desktop::open_at_login(is_wanted).err().map(|failure| failure.0);
        self.opens_at_login = desktop::opens_at_login();
    }

    pub fn ask_for_microphone(&self) {
        let updater = self.updater.clone();
        microphone::ask(move |_| updater.look_up_permissions());
    }

    pub fn ask_to_paste(&mut self) {
        tell_waiting_app(&WindowRequest::AskToPaste);
        self.waiting_to_paste_since = Some(Instant::now());
        let updater = self.updater.clone();
        thread::spawn(move || {
            let start = Instant::now();
            while start.elapsed() < LONGEST_WAIT && !Permissions::current().can_paste {
                thread::sleep(CHECK_INTERVAL);
            }
            updater.look_up_permissions();
        });
    }

    pub fn use_permissions(&mut self, permissions: Permissions) {
        self.permissions = permissions;
        if permissions.can_paste {
            self.waiting_to_paste_since = None;
        }
    }

    pub fn may_listen(&self) -> bool {
        self.permissions.microphone == Permission::Allowed
    }
}

/// With the letter that the key types on this keyboard.
fn name(shortcut: &Shortcut) -> String {
    let letter = if shortcut.key.is_character() { letter(shortcut.key) } else { None };
    shortcut.name(letter.as_deref())
}

fn show_badge_for_a_moment(settings: &Settings) {
    let badge = Badge::for_meeting(settings, || {});
    let start = Instant::now();
    for loudness in [0.03, 0.08, 0.05, 0.1, 0.02, 0.06].iter().cycle() {
        if start.elapsed() > PREVIEW {
            return;
        }
        badge.hear(&[*loudness]);
        thread::sleep(Duration::from_millis(200));
    }
}
