use egui::Ui;
use tom_core::vocabulary::VocabularyWord;

use crate::app::App;
use crate::components::{
    Row, card, empty_note, field_pair, filled_button, icon_button, label, line, problem_label, quiet_button,
    section_title, setting_group,
};
use crate::page::Page;
use crate::shapes;
use crate::theme::{TITLE, Theme, sans};
use crate::vocabulary::Words;

const HELP: &str = "Tom writes the word in place of its mistakes. Separate several mistakes with commas. For English, every model but Cohere also listens for your words, so you can leave the mistakes empty. TinyASR listens for the 32 newest, Whisper for about the 60 newest.";

enum Action {
    Submit,
    Clear,
    Change(VocabularyWord),
    Delete(VocabularyWord),
}

pub fn show(ui: &mut Ui, app: &mut App) {
    let theme = Theme::of(ui);
    let words = &mut app.words;
    let mut action = None;
    Page::new("vocabulary").show(
        ui,
        |ui| drop(line(ui, "Vocabulary", TITLE, theme.text)),
        |ui| {
            action = show_form(ui, words);
            if let Some(problem) = &words.problem {
                ui.add_space(14.0);
                problem_label(ui, problem);
            }
            if words.vocabulary.words().is_empty() {
                let text = "Add the names and words that Tom gets wrong. You can also correct a dictation or a meeting, and Tom often offers to remember the word.";
                return empty_note(ui, shapes::BOOK, "No words yet", text);
            }
            section_title(ui, "Your words");
            action = show_words(ui, words).or(action.take());
        },
    );
    let has_changed = match action {
        Some(Action::Submit) => words.submit(),
        Some(Action::Delete(word)) => words.delete(&word.id),
        Some(Action::Change(word)) => {
            words.begin_changing(&word);
            false
        }
        Some(Action::Clear) => {
            words.clear_form();
            false
        }
        None => false,
    };
    app.use_changed_vocabulary(has_changed);
}

fn show_form(ui: &mut Ui, words: &mut Words) -> Option<Action> {
    let theme = Theme::of(ui);
    let mut action = None;
    card(ui, 18, |ui| {
        let (is_changing, can_submit) = (words.changing.is_some(), words.can_submit());
        let fields =
            [("Word or name", "Postbox", &mut words.text), ("Mistakes", "post box, post bugs", &mut words.mistakes)];
        let is_entered = field_pair(ui, fields, |ui| {
            if is_changing && quiet_button(ui, "Cancel").clicked() {
                action = Some(Action::Clear);
            }
            ui.add_enabled_ui(can_submit, |ui| {
                if filled_button(ui, if is_changing { "Save" } else { "Add" }).clicked() {
                    action = Some(Action::Submit);
                }
            });
        });
        if is_entered {
            action = Some(Action::Submit);
        }
        ui.add_space(14.0);
        label(ui, HELP, sans(12.5).lines(3.0), theme.muted);
    });
    action
}

fn show_words(ui: &mut Ui, words: &Words) -> Option<Action> {
    let theme = Theme::of(ui);
    let mut action = None;
    setting_group(ui, |rows| {
        for word in words.vocabulary.words() {
            let mistakes = (!word.mistakes.is_empty()).then(|| format!("Instead of {}", word.mistakes.join(", ")));
            rows.row(Row { title: &word.text, detail: mistakes.as_deref(), ..Row::default() }, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if icon_button(ui, "Delete", shapes::TRASH, theme.muted).clicked() {
                    action = Some(Action::Delete(word.clone()));
                }
                if icon_button(ui, "Change", shapes::PENCIL, theme.muted).clicked() {
                    action = Some(Action::Change(word.clone()));
                }
            });
        }
    });
    action
}
