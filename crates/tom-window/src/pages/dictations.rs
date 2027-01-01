use egui::{Align, Id, Layout, Sense, Ui, UiBuilder, vec2};
use tom_core::dictation_history::SavedDictation;
use tom_core::id::Id as DictationId;
use tom_core::shortcut::ShortcutAction;
use tom_system::local_time::time;
use tom_system::shortcuts::KeyWatcher;
use tom_system::{clipboard, desktop};

use super::editable_text::{self, EditAction, OfferAnswer, TEXT};
use crate::app::App;
use crate::components::{
    Answer, card, confirmation, empty_note, icon_button, icon_button_with_height, input_field, keycap, line,
    problem_label, quiet_button, selectable, show_when_needed, tag,
};
use crate::dictations::{Dictations, Entry};
use crate::lazy_list::{self, RowKey};
use crate::options::Options;
use crate::page::Page;
use crate::shapes;
use crate::text_edit::TextEdit;
use crate::theme::{TITLE, Theme, mono, sans};

/// How long a check mark says that a text is copied, in seconds.
const COPIED_TIME: f64 = 1.5;

enum Action {
    Delete(DictationId),
    Correct(DictationId),
    Copy(DictationId, String),
    Edit(EditAction),
    Offer(tom_core::correction::Correction, OfferAnswer),
}

pub fn show(ui: &mut Ui, app: &mut App) {
    let dictations = &mut app.dictations;
    let mut action = None;
    Page::new("dictations").show_with(ui, dictations, header, |ui, dictations| {
        show_problems(ui, dictations);
        if dictations.is_empty() {
            show_first_steps(ui, &app.options);
        } else {
            action = show_list(ui, dictations);
        }
    });
    if let Some(action) = action {
        perform(ui, app, action);
    }
    let dictations = &mut app.dictations;
    if dictations.is_confirming_delete_all {
        let answer = confirmation(ui, "Delete all dictations?", "You can’t get them back.", "Delete All", "Cancel");
        dictations.is_confirming_delete_all = answer.is_none();
        if answer == Some(Answer::Yes) {
            dictations.delete_all();
        }
    }
}

fn header(ui: &mut Ui, dictations: &mut Dictations) {
    let theme = Theme::of(ui);
    line(ui, "Dictations", TITLE, theme.text);
    if dictations.is_empty() {
        return;
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if icon_button(ui, "Delete all dictations", shapes::TRASH, theme.muted).clicked() {
            dictations.is_confirming_delete_all = true;
        }
        let place = ui.available_rect_before_wrap();
        let place = place.with_min_x((place.right() - 220.0).max(place.left() + 16.0));
        let mut field = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Center)));
        input_field(&mut field, "Search", Some(shapes::SEARCH), "Search", &mut dictations.search);
    });
}

fn show_problems(ui: &mut Ui, dictations: &Dictations) {
    if let Some(problem) = &dictations.problem {
        problem_label(ui, problem);
    }
    if let Some(file) = dictations.history.file_set_aside() {
        ui.horizontal(|ui| {
            problem_label(ui, "The older dictations are damaged, so Tom set them aside.");
            ui.add_space(8.0);
            if quiet_button(ui, "Show the File").clicked() {
                desktop::show_in_folder(&[file]);
            }
        });
        ui.add_space(12.0);
    }
}

fn show_first_steps(ui: &mut Ui, options: &Options) {
    let holds_key = options.settings.holds_to_talk && !matches!(options.key_watcher, KeyWatcher::Commands(_));
    let press = if holds_key { "Hold" } else { "Press" };
    let text = format!(
        "Click into any app where you can type. {press} a key and speak. If the text doesn’t appear by itself, paste it with {}.",
        desktop::PASTE_KEYS
    );
    empty_note(ui, shapes::WAVEFORM, "Say something", &text);
    let keys: Vec<(&str, String)> = ShortcutAction::ALL
        .into_iter()
        .filter_map(|action| Some((action.language()?.name(), options.key_name(action)?)))
        .collect();
    let theme = Theme::of(ui);
    ui.vertical_centered(|ui| {
        ui.allocate_ui(vec2(300.0, 32.0), |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 9.0;
                for (language, key) in &keys {
                    keycap(ui, key, false, Sense::hover());
                    line(ui, language, sans(13.5), theme.text);
                    ui.add_space(13.0);
                }
            });
        });
    });
}

fn show_list(ui: &mut Ui, dictations: &mut Dictations) -> Option<Action> {
    let mut edit = std::mem::take(&mut dictations.edit);
    let mut action = None;
    let found = dictations.found();
    if found.is_empty() {
        let text = format!("No dictation contains “{}”.", dictations.search.trim());
        empty_note(ui, shapes::SEARCH, "Nothing found", &text);
    }
    let rows: Vec<(bool, &Entry)> = found
        .iter()
        .enumerate()
        .map(|(index, entry)| (index == 0 || found[index - 1].day != entry.day, *entry))
        .collect();
    let key = |(starts_day, entry): &(bool, &Entry)| {
        let identity = Id::unique(("dictation", entry.dictation.id.to_string()));
        RowKey { identity, look: identity.with((starts_day, entry.dictation.text.len())) }
    };
    let theme = Theme::of(ui);
    let is_edited = |entry: &Entry| dictations.edited.as_ref() == Some(&entry.dictation.id);
    let now = ui.input(|input| input.time);
    let copied = dictations.copied.as_ref().filter(|(_, end)| *end > now).map(|(id, _)| id);
    lazy_list::show(ui, &rows, 8.0, key, |ui, (starts_day, entry)| {
        if *starts_day {
            ui.add_space(10.0);
            line(ui, &entry.day.name(), sans(13.0).medium(), theme.muted);
            ui.add_space(8.0);
        }
        let edit = is_edited(entry).then_some(&mut edit);
        if let Some(new) = show_card(ui, entry, edit, copied == Some(&entry.dictation.id)) {
            action = Some(new);
        }
    });
    dictations.edit = edit;
    action
}

fn show_card(ui: &mut Ui, entry: &Entry, mut edit: Option<&mut TextEdit>, is_copied: bool) -> Option<Action> {
    let theme = Theme::of(ui);
    let dictation = &entry.dictation;
    let mut action = None;
    let id = ui.scope_id().with(("card", dictation.id.to_string()));
    let was_hovered = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    let response = card(ui, 16, |ui| {
        ui.set_width(ui.available_width());
        match edit.as_mut().and_then(|edit| edit.draft.as_mut()) {
            Some(draft) => {
                let id = Id::unique(("correction", dictation.id.to_string()));
                action = editable_text::show(ui, id, draft).map(Action::Edit);
            }
            None => drop(selectable(ui, &dictation.text, TEXT, theme.text)),
        }
        ui.add_space(10.0);
        let draft = edit.as_ref().and_then(|edit| edit.draft.as_deref());
        action = show_card_footer(ui, dictation, draft, was_hovered, is_copied).or(action.take());
        if let Some(edit) = &edit
            && let Some((offer, answer)) = editable_text::show_offers(ui, &edit.offers)
        {
            action = Some(Action::Offer(offer, answer));
        }
    })
    .response;
    let is_hovered = ui.rect_contains_pointer(response.rect);
    if is_hovered != was_hovered {
        ui.data_mut(|data| data.insert_temp(id, is_hovered));
        ui.ctx().request_repaint();
    }
    action
}

/// The time and the language on the left, and what can be done with the dictation on the right.
fn show_card_footer(
    ui: &mut Ui,
    dictation: &SavedDictation,
    draft: Option<&str>,
    is_hovered: bool,
    is_copied: bool,
) -> Option<Action> {
    let theme = Theme::of(ui);
    let mut action = None;
    ui.horizontal(|ui| {
        ui.set_height(22.0);
        ui.spacing_mut().item_spacing.x = 9.0;
        line(ui, &time(dictation.date), mono(11.5), theme.muted);
        tag(ui, dictation.language.name(), false);
        // The icons stand at the edge, not the wider fields around them.
        let place = ui.available_rect_before_wrap();
        let place = place.with_max_x(place.right() + 7.0);
        let mut side = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::right_to_left(Align::Center)));
        let (icon, ink) = if is_copied { (shapes::CHECK, theme.accent_text) } else { (shapes::COPY, theme.muted) };
        if icon_button_with_height(&mut side, "Copy", icon, ink, 22.0).clicked() {
            action = Some(Action::Copy(dictation.id.clone(), draft.unwrap_or(&dictation.text).to_owned()));
        }
        let others = Id::unique(("buttons", dictation.id.to_string()));
        show_when_needed(&mut side, others, is_hovered, |ui| {
            let correct = icon_button_with_height(ui, "Correct", shapes::PENCIL, theme.muted, 22.0);
            let delete = icon_button_with_height(ui, "Delete", shapes::TRASH, theme.muted, 22.0);
            if correct.clicked() {
                action = Some(Action::Correct(dictation.id.clone()));
            } else if delete.clicked() {
                action = Some(Action::Delete(dictation.id.clone()));
            }
            correct.has_focus() || delete.has_focus()
        });
    });
    action
}

fn perform(ui: &Ui, app: &mut App, action: Action) {
    let dictations = &mut app.dictations;
    match action {
        Action::Delete(id) => dictations.delete(&id),
        Action::Correct(id) => dictations.correct(&id),
        Action::Copy(id, text) => {
            dictations.problem = clipboard::copy(&text).err().map(|failure| failure.0);
            if dictations.problem.is_none() {
                dictations.copied = Some((id, ui.input(|input| input.time) + COPIED_TIME));
                ui.ctx().request_repaint_after_secs(COPIED_TIME as f32);
            }
        }
        Action::Edit(EditAction::Save) => dictations.finish_edit(),
        Action::Edit(EditAction::Cancel) => dictations.edit.cancel(),
        Action::Offer(offer, answer) => {
            dictations.edit.forget(&offer);
            if answer == OfferAnswer::Always {
                let has_changed = app.words.add(&offer.correction, &[&offer.mistake]);
                app.use_changed_vocabulary(has_changed);
            }
        }
    }
}
