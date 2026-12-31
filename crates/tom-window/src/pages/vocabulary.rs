use egui::{Align, Layout, Ui, UiBuilder, vec2};
use tom_core::vocabulary::VocabularyWord;

use crate::app::App;
use crate::components::{
    Row, card, empty_note, filled_button, icon_button, input_field, is_submitted, label, line, problem_label,
    quiet_button, section_title, setting_group,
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
        let row = vec2(ui.available_width(), 57.0);
        let (place, _) = ui.allocate_exact_size(row, egui::Sense::hover());
        let buttons = place.with_min_y(place.bottom() - 34.0);
        let mut side = ui.new_child(UiBuilder::new().max_rect(buttons).layout(Layout::right_to_left(Align::Center)));
        side.spacing_mut().item_spacing.x = 10.0;
        if words.changing.is_some() && quiet_button(&mut side, "Cancel").clicked() {
            action = Some(Action::Clear);
        }
        let name = if words.changing.is_some() { "Save" } else { "Add" };
        side.add_enabled_ui(words.can_submit(), |ui| {
            if filled_button(ui, name).clicked() {
                action = Some(Action::Submit);
            }
        });
        let fields = place.with_max_x(side.min_rect().left() - 10.0);
        let width = (fields.width() - 10.0) / 2.0;
        let (first, second) = (fields.with_max_x(fields.left() + width), fields.with_min_x(fields.right() - width));
        for (place, name, prompt, text) in [
            (first, "Word or name", "Postbox", &mut words.text),
            (second, "Mistakes", "post box, post bugs", &mut words.mistakes),
        ] {
            let mut field =
                ui.new_child(UiBuilder::new().id_salt(name).max_rect(place).layout(Layout::top_down(Align::Min)));
            line(&mut field, name, sans(12.5).medium(), theme.muted);
            field.add_space(7.0);
            let response = input_field(&mut field, name, None, prompt, text);
            if is_submitted(ui, &response) {
                action = Some(Action::Submit);
            }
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
