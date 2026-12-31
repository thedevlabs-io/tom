use egui::{Sense, Ui, vec2};
use tom_core::Language;
use tom_core::helper_event::WindowRequest;
use tom_core::speech_model::SpeechModel;
use tom_system::desktop::COMPUTER;

use crate::app::App;
use crate::components::{Row, Rows, done_label, icon_button, label, line, quiet_button, section_title, setting_group};
use crate::models::{ModelState, Models, is_in_use, size};
use crate::page::Page;
use crate::shapes;
use crate::theme::{TITLE, Theme, mono, sans};
use crate::updates::tell_waiting_app;

pub fn show(ui: &mut Ui, app: &mut App) {
    let theme = Theme::of(ui);
    let mut chosen = None;
    Page::new("models").show(
        ui,
        |ui| drop(line(ui, "Models", TITLE, theme.text)),
        |ui| {
            let text = format!(
                "A model turns your voice into text. All of them run on this {COMPUTER}. The bigger ones hear better, but need more memory while you speak."
            );
            label(ui, &text, sans(13.0).lines(3.0), theme.muted);
            for language in Language::ALL {
                section_title(ui, language.name());
                setting_group(ui, |rows| {
                    for model in Models::of(language) {
                        let detail = figures(model);
                        let row = Row { title: model.name, detail: Some(&detail), tag: model.suggestion, problem: None };
                        let is_used = is_in_use(model, &app.options.settings);
                        if show_row(rows, &mut app.models, model, row, Some(is_used)) {
                            chosen = Some(model);
                        }
                    }
                });
            }
            ui.add_space(14.0);
            let text = "Mistakes in our own test with recordings of real speakers. Tamil is harder than English, so don’t compare the two.";
            label(ui, text, sans(12.5), theme.muted);
        },
    );
    if let Some(model) = chosen {
        app.options.change(|settings| settings.use_model(model));
        tell_waiting_app(&WindowRequest::UseNewShortcuts);
    }
}

fn figures(model: &SpeechModel) -> String {
    let figures = format!("{} of 100 words wrong · {} GB of memory", model.mistakes, model.memory);
    model.drawback.map_or(figures.clone(), |drawback| format!("{figures}\n{drawback}"))
}

/// A model with its download. `is_used` is for a page where the user can choose between several. Returns whether they chose
/// this one.
pub fn show_row(
    rows: &mut Rows,
    models: &mut Models,
    model: &'static SpeechModel,
    row: Row,
    is_used: Option<bool>,
) -> bool {
    let state = models.state(model).clone();
    let problem = if let ModelState::Failed(problem) = &state { Some(problem.as_str()) } else { None };
    let mut is_chosen = false;
    rows.row(Row { problem, ..row }, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        match state {
            ModelState::Missing => {
                offer_download(ui, models, model, &format!("Download {}", size(model.download_size)));
            }
            ModelState::Failed(_) => offer_download(ui, models, model, "Try Again"),
            ModelState::Paused(share) => {
                if icon_button(ui, "Delete the download", shapes::CROSS, Theme::of(ui).muted).clicked() {
                    return models.cancel(model);
                }
                offer_download(ui, models, model, &format!("Continue at {}", percent(share)));
            }
            ModelState::Downloading(share) => show_progress(ui, models, model, share),
            ModelState::Checking => show_step(ui, "Checking…"),
            ModelState::Preparing => show_step(ui, "Preparing…"),
            ModelState::Ready => is_chosen = show_ready(ui, models, model, is_used),
        }
    });
    is_chosen
}

fn offer_download(ui: &mut Ui, models: &mut Models, model: &'static SpeechModel, text: &str) {
    if quiet_button(ui, text).clicked() {
        models.download(model);
    }
}

fn show_step(ui: &mut Ui, text: &str) {
    line(ui, text, mono(12.0), Theme::of(ui).muted);
}

fn show_progress(ui: &mut Ui, models: &mut Models, model: &'static SpeechModel, share: f32) {
    let theme = Theme::of(ui);
    if icon_button(ui, "Cancel", shapes::CROSS, theme.muted).clicked() {
        return models.cancel(model);
    }
    let (place, _) = ui.allocate_exact_size(vec2(38.0, 16.0), Sense::hover());
    let text = ui.painter().layout_job(mono(12.0).job(&percent(share), theme.muted));
    let corner = place.right_center() - vec2(text.size().x, text.size().y / 2.0);
    ui.painter().galley(corner, text, theme.muted);
    ui.add_space(4.0);
    let (bar, _) = ui.allocate_exact_size(vec2(130.0, 6.0), Sense::hover());
    ui.painter().rect_filled(bar, 2.0, theme.raised);
    let width = (bar.width() * share).max(6.0);
    ui.painter().rect_filled(bar.with_max_x(bar.left() + width), 2.0, theme.accent);
}

fn show_ready(ui: &mut Ui, models: &mut Models, model: &'static SpeechModel, is_used: Option<bool>) -> bool {
    let theme = Theme::of(ui);
    if icon_button(ui, &format!("Remove {} from this {COMPUTER}", model.name), shapes::TRASH, theme.muted).clicked() {
        models.remove(model);
        return false;
    }
    match is_used {
        Some(false) => quiet_button(ui, "Use").clicked(),
        Some(true) => {
            done_label(ui, "In use", theme.text);
            false
        }
        None => {
            done_label(ui, "Ready", theme.text);
            false
        }
    }
}

fn percent(share: f32) -> String {
    format!("{:.0}%", share * 100.0)
}
