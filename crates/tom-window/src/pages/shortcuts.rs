use egui::{Align, Layout, Role, Sense, Ui, WidgetInfo};
use tom_core::shortcut::ShortcutAction;
use tom_system::shortcuts::KeyWatcher;

use crate::app::App;
use crate::components::{Row, choice, keycap, label, line, quiet_button, section_title, setting_group};
use crate::options::Options;
use crate::page::Page;
use crate::theme::{TITLE, Theme, sans};

pub fn show(ui: &mut Ui, app: &mut App) {
    let theme = Theme::of(ui);
    Page::new("shortcuts").show_with(ui, &mut app.options, show_header, |ui, options| {
        setting_group(ui, |rows| {
            for action in ShortcutAction::ALL {
                let problem =
                    options.shortcut_problem.clone().filter(|(other, _)| *other == action).map(|(_, text)| text);
                let row = Row {
                    title: action.name(),
                    detail: Some(&detail(action, options)),
                    problem: problem.as_deref(),
                    ..Row::default()
                };
                rows.row(row, |ui| show_key(ui, options, action));
            }
        });
        ui.add_space(12.0);
        label(ui, note(options), sans(12.5), theme.muted);
        if matches!(options.key_watcher, KeyWatcher::Commands(_)) {
            return;
        }
        section_title(ui, "When you dictate");
        let choices = [(true, "Hold while you speak"), (false, "Press to start and to stop")];
        ui.horizontal(|ui| {
            if let Some(is_held) = choice(ui, options.settings.holds_to_talk, &choices) {
                options.hold_to_talk(is_held);
            }
        });
    });
}

fn show_header(ui: &mut Ui, options: &mut Options) {
    line(ui, "Shortcuts", TITLE, Theme::of(ui).text);
    if options.key_watcher == KeyWatcher::Tom && !options.uses_default_shortcuts() {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if quiet_button(ui, "Use Defaults").clicked() {
                options.use_default_shortcuts();
            }
        });
    }
}

fn note(options: &Options) -> &'static str {
    match options.key_watcher {
        KeyWatcher::Commands(_) => {
            "Your desktop doesn’t let apps watch keys. Add shortcuts for these commands in its settings. They start a \
             dictation, and stop it when you press the key again."
        }
        KeyWatcher::Desktop(_) => {
            "They work in every app. Your desktop watches these keys for Tom, and you can change them in its settings."
        }
        KeyWatcher::Tom if cfg!(target_os = "macos") => {
            "They work in every app. Click a key to change it. One key is enough, such as Right ⌥ or fn."
        }
        KeyWatcher::Tom => "They work in every app. Click a key to change it. One key is enough, such as Right Ctrl.",
    }
}

fn show_key(ui: &mut Ui, options: &mut Options, action: ShortcutAction) {
    let current = options.key_name(action);
    if options.key_watcher != KeyWatcher::Tom {
        keycap(ui, current.as_deref().unwrap_or("No key yet"), false, Sense::hover());
        return;
    }
    let current = current.unwrap_or_else(|| "Set a key".to_owned());
    let is_picking = options.picking == Some(action);
    let text = if is_picking { "Press a key…" } else { &current };
    let key = keycap(ui, text, is_picking, Sense::click());
    key.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::Button, true, format!("Change the key for “{}”", action.name()));
        info.current_text_value = Some(current.clone());
        info
    });
    if key.clicked() {
        if is_picking {
            options.stop_picking();
        } else {
            options.pick_shortcut(action);
        }
    }
}

fn detail(action: ShortcutAction, options: &Options) -> String {
    if let Some(language) = action.language()
        && options.settings.usable_model(language).is_none()
    {
        return format!("Download a model for {} first.", language.name());
    }
    match action {
        ShortcutAction::DictateEnglish => "Tom writes what you say in English.",
        ShortcutAction::DictateTanglish => "Tom writes Tamil and English in English letters.",
        ShortcutAction::RecordMeeting => "Starts recording, and stops when you press it again.",
    }
    .to_owned()
}
