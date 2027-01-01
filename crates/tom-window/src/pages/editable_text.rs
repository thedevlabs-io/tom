use egui::{Frame, Id, Key, KeyboardShortcut, Margin, Modifiers, TextEdit, Ui};
use tom_core::correction::Correction;

use crate::components::{filled_button, icon_button, label, name_field, quiet_button};
use crate::shapes;
use crate::theme::{Font, Theme, sans};

pub const TEXT: Font = sans(14.5).lines(4.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditAction {
    Save,
    Cancel,
}

/// A text that the user can correct where it stands. Enter saves it, and Shift and Enter start a new line. `id` stays the same
/// for one text, so that the cursor does too.
pub fn show(ui: &mut Ui, id: Id, draft: &mut String) -> Option<EditAction> {
    let theme = Theme::of(ui);
    let mut action = None;
    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, width: f32| {
        let mut job = TEXT.job(text.as_str(), theme.text);
        job.wrap.max_width = width;
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let field = ui.add(
        TextEdit::multiline(draft)
            .id(id)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .desired_width(f32::INFINITY)
            .desired_rows(1)
            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            .layouter(&mut layouter),
    );
    name_field(ui, &field, "Text");
    // It may have closed in any way, so what counts is whether it was there just before.
    let (last_shown, now) = (id.with("last shown"), ui.ctx().cumulative_pass_nr());
    if ui.data(|data| data.get_temp::<u64>(last_shown)).is_none_or(|last| last + 1 < now) {
        field.request_focus();
    }
    ui.data_mut(|data| data.insert_temp(last_shown, now));
    if field.has_focus() && ui.input(|input| input.key_pressed(Key::Enter) && !input.modifiers.shift) {
        action = Some(EditAction::Save);
    }
    // The toolkit takes the focus away for the same key.
    if field.lost_focus() && ui.input(|input| input.key_pressed(Key::Escape)) {
        action = Some(EditAction::Cancel);
    }
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if filled_button(ui, "Save").clicked() {
            action = Some(EditAction::Save);
        }
        if quiet_button(ui, "Cancel").clicked() {
            action = Some(EditAction::Cancel);
        }
    });
    action
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferAnswer {
    Always,
    NotNow,
}

/// Offers to remember the words that the user has just replaced.
pub fn show_offers(ui: &mut Ui, offers: &[Correction]) -> Option<(Correction, OfferAnswer)> {
    let theme = Theme::of(ui);
    let mut answer = None;
    for offer in offers {
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let question = format!("Always write “{}” instead of “{}”?", offer.correction, offer.mistake);
            label(ui, &question, sans(12.5), theme.muted);
            if quiet_button(ui, "Always").clicked() {
                answer = Some((offer.clone(), OfferAnswer::Always));
            }
            if icon_button(ui, "Not now", shapes::CROSS, theme.muted).clicked() {
                answer = Some((offer.clone(), OfferAnswer::NotNow));
            }
        });
    }
    answer
}
