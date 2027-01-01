use egui::{Align, Layout, ScrollArea, Sense, Ui, UiBuilder, scroll_area::ScrollBarVisibility, vec2};
use tom_core::Language;
use tom_core::shortcut::ShortcutAction;
use tom_system::desktop::COMPUTER;
use tom_system::shortcuts::KeyWatcher;

use super::models::show_row;
use super::settings::offer_microphone;
use crate::app::App;
use crate::components::{Row, built_by, filled_button, label, line, setting_group};
use crate::models::Models;
use crate::pictures;
use crate::shapes;
use crate::theme::{Theme, sans};

const WIDTH: f32 = 560.0;

/// The first steps: get a language, allow the microphone, and try it.
pub fn show(ui: &mut Ui, app: &mut App) {
    let page = ui.max_rect();
    let mut area = ui.new_child(UiBuilder::new().max_rect(page));
    ScrollArea::vertical().auto_shrink(false).scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden).show(
        &mut area,
        |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(52.0);
                show_greeting(ui, app);
                let width = WIDTH.min(ui.available_width() - 48.0);
                ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| show_steps(ui, app));
                ui.add_space(30.0);
                let is_ready = app.models.has_model() && app.options.may_listen();
                ui.add_enabled_ui(is_ready, |ui| {
                    if filled_button(ui, "Start Using Tom").clicked() {
                        app.options.change(|settings| settings.is_set_up = true);
                    }
                });
                ui.add_space(12.0);
                line(ui, &hint(app), sans(12.5), Theme::of(ui).muted);
                ui.add_space(34.0);
                built_by(ui);
                ui.add_space(52.0);
            });
        },
    );
}

fn show_greeting(ui: &mut Ui, app: &App) {
    let theme = Theme::of(ui);
    let (place, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
    pictures::logo(ui, &shapes::LOGO, 72.0, place.center(), app.options.settings.accent_color);
    ui.add_space(22.0);
    line(ui, "Say it, and Tom types it", sans(32.0).semibold().letters(-1.1), theme.text);
    ui.add_space(8.0);
    let text = format!("It works in every app. What you say never leaves this {COMPUTER}.");
    line(ui, &text, sans(15.0), theme.muted);
    ui.add_space(30.0);
}

fn show_steps(ui: &mut Ui, app: &mut App) {
    show_step_title(ui, "Choose your languages", app.models.has_model());
    setting_group(ui, |rows| {
        // The first steps only offer the lightest model of each language. The page with all of them comes later.
        for (language, model) in
            Language::ALL.into_iter().filter_map(|language| Some((language, Models::of(language).next()?)))
        {
            let row = Row { title: language.name(), detail: Some(summary(language)), ..Row::default() };
            show_row(rows, &mut app.models, model, row, None);
        }
    });
    show_step_title(ui, "Let Tom hear you", app.options.may_listen());
    setting_group(ui, |rows| {
        let detail = "Tom only listens while you hold a key or record a meeting.";
        let row = Row { title: "Microphone", detail: Some(detail), ..Row::default() };
        rows.row(row, |ui| offer_microphone(ui, &app.options));
    });
}

fn show_step_title(ui: &mut Ui, title: &str, is_done: bool) {
    let theme = Theme::of(ui);
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        let (place, _) = ui.allocate_exact_size(vec2(24.0, 18.0), Sense::hover());
        let (icon, ink) = if is_done { (shapes::CIRCLE_CHECK, theme.text) } else { (shapes::CIRCLE, theme.muted) };
        pictures::icon(ui, icon, 16.0, place.left_center() + vec2(8.0, 0.0), ink);
        label(ui, title, sans(14.0).medium(), theme.text);
    });
    ui.add_space(10.0);
}

fn summary(language: Language) -> &'static str {
    match language {
        Language::English => "For everything you say in English.",
        Language::Tanglish => "Tamil mixed with English, written in English letters.",
    }
}

fn hint(app: &App) -> String {
    if matches!(app.options.key_watcher, KeyWatcher::Commands(_)) {
        return "Your desktop doesn’t let apps watch keys. The page Shortcuts tells you how to choose some.".to_owned();
    }
    let keys = [ShortcutAction::DictateEnglish, ShortcutAction::DictateTanglish];
    match keys.map(|action| app.options.key_name(action)) {
        [Some(english), Some(tanglish)] => {
            format!("Then hold {english} and speak English, or {tanglish} for Tanglish. You can change the keys later.")
        }
        [Some(key), None] => format!("Then hold {key} and speak English. You can change the key later."),
        [None, Some(key)] => format!("Then hold {key} and speak Tanglish. You can change the key later."),
        [None, None] => "Your desktop will ask you which keys Tom may use.".to_owned(),
    }
}
