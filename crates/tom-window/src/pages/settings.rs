use egui::{Align, Rect, Role, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2};
use tom_core::badge_position::BadgePosition;
use tom_core::dictation_history::HistoryLength;
use tom_core::helper_event::WindowRequest;
use tom_core::settings::Appearance;
use tom_core::update::{self, CURRENT_VERSION, UpdateStatus};
use tom_system::desktop::{self, COMPUTER, PASTE_KEYS, Pasting, SYSTEM_NAME, SYSTEM_SETTINGS, Setting, pasting};
use tom_system::permissions::Permission;

use crate::app::App;
use crate::components::{
    Answer, Row, Rows, choice, color_choice, confirmation, done_label, dropdown, filled_button, line, problem_label,
    quiet_button, section_title, setting_group, toggle,
};
use crate::options::Options;
use crate::page::Page;
use crate::theme::{CONTROL_CORNER, TITLE, Theme, sans};
use crate::updates::tell_waiting_app;

pub fn show(ui: &mut Ui, app: &mut App) {
    let theme = Theme::of(ui);
    let App { options, meetings, agents, update_status, scrolls_to_updates, .. } = app;
    let is_recording = meetings.is_recording();
    Page::new("settings").show(
        ui,
        |ui| drop(line(ui, "Settings", TITLE, theme.text)),
        |ui| {
            if let Some(problem) = &options.problem {
                problem_label(ui, problem);
                ui.add_space(12.0);
            }
            line(ui, "Dictation", sans(13.0).medium(), theme.muted);
            ui.add_space(10.0);
            setting_group(ui, |rows| show_dictation(rows, options));
            section_title(ui, "While Tom records");
            setting_group(ui, |rows| show_badge(rows, options, is_recording));
            section_title(ui, "General");
            setting_group(ui, |rows| show_general(rows, options));
            section_title(ui, "Updates");
            setting_group(ui, |rows| show_updates(rows, options, update_status));
            // On its first visit, a page is drawn twice, and only the second time counts.
            if *scrolls_to_updates && !ui.ctx().will_discard() {
                *scrolls_to_updates = false;
                ui.scroll_to_cursor(Some(Align::Center));
            }
            section_title(ui, "Experiments");
            setting_group(ui, |rows| {
                super::agents::show_switch(rows, agents, options);
                super::agents::show_transcription_switch(rows, options);
            });
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                let text = format!("Everything stays on this {COMPUTER}");
                line(ui, &text, sans(12.5), theme.muted);
            });
        },
    );
    confirm_shorter_history(ui, app);
    super::agents::confirm_removal(ui, &mut app.agents);
}

fn confirm_shorter_history(ui: &Ui, app: &mut App) {
    let Some((length, count)) = app.options.pending_history else { return };
    let title = format!("Delete {count} older dictations?");
    let text = "They are older than you want to keep. You can’t get them back.";
    let answer = confirmation(ui, &title, text, "Delete", "Cancel");
    if answer.is_some() {
        app.options.pending_history = None;
    }
    if answer == Some(Answer::Yes) {
        app.options.change(|settings| settings.history_length = length);
        app.dictations.delete_old(length);
    }
}

// MARK: - Dictation

fn show_dictation(rows: &mut Rows, options: &mut Options) {
    rows.row(Row { title: "Microphone", ..Row::default() }, |ui| {
        let choices = microphones(options);
        if let Some(microphone) = dropdown(ui, "Microphone", &options.settings.microphone, &choices) {
            options.change(|settings| settings.microphone = microphone);
        }
    });
    if !options.may_listen() {
        let row = Row { title: "Microphone access", detail: Some("Tom can’t hear you yet."), ..Row::default() };
        rows.row(row, |ui| offer_microphone(ui, options));
    }
    show_pasting(rows, options);
    let row = Row { title: "Keep dictations", detail: Some("Only the text, never the sound."), ..Row::default() };
    rows.row(row, |ui| {
        let choices = HistoryLength::ALL.map(|length| (length, length.name().to_owned()));
        if let Some(length) = dropdown(ui, "Keep dictations", &options.settings.history_length, &choices) {
            options.choose_history(length);
        }
    });
}

pub fn offer_microphone(ui: &mut Ui, options: &Options) {
    match options.permissions.microphone {
        Permission::Allowed => done_label(ui, "Allowed", Theme::of(ui).muted),
        Permission::NotAsked => {
            if filled_button(ui, "Allow").clicked() {
                options.ask_for_microphone();
            }
        }
        Permission::Refused => {
            if quiet_button(ui, &format!("Open {SYSTEM_SETTINGS}")).clicked() {
                desktop::open_setting(Setting::Microphone);
            }
        }
    }
}

fn microphones(options: &Options) -> Vec<(Option<String>, String)> {
    let chosen = &options.settings.microphone;
    let mut choices = vec![(None, format!("The one {SYSTEM_NAME} uses"))];
    choices.extend(options.microphones.iter().map(|device| (Some(device.id.clone()), device.name.clone())));
    if !choices.iter().any(|(id, _)| id == chosen) {
        choices.push((chosen.clone(), "Not connected".to_owned()));
    }
    choices
}

const BEFORE_PASTING: &str = if cfg!(target_os = "macos") {
    "Now you press ⌘V. If Tom does it, macOS lets it control your whole Mac, so only turn this on if you’re comfortable with that."
} else {
    "Now you press Ctrl+V. If Tom does it, your desktop lets it press any key, so only turn this on if you’re comfortable with that."
};
const WAITING_TO_PASTE: &str = if cfg!(target_os = "macos") {
    "macOS doesn’t allow it yet. If Tom is already on in the list, it belongs to an older version: remove it with − and add Tom again."
} else {
    "Your desktop calls this remote control. When it asks you, allow the interaction and let it remember your answer."
};

/// Some systems ask the user whether Tom may paste. On the others, they say it here.
fn show_pasting(rows: &mut Rows, options: &mut Options) {
    let row = |detail| Row { title: "Paste for me", detail: Some(detail), ..Row::default() };
    let on = "Tom puts the text where your cursor is.";
    match pasting() {
        Pasting::Free => {
            let off = format!("Now you press {PASTE_KEYS}.");
            rows.row(row(if options.settings.pastes { on } else { &off }), |ui| {
                if toggle(ui, "Paste for me", options.settings.pastes).clicked() {
                    options.change(|settings| settings.pastes = !settings.pastes);
                }
            });
        }
        Pasting::AfterPermission if options.permissions.can_paste => {
            rows.row(row(on), |ui| done_label(ui, "On", Theme::of(ui).muted));
        }
        Pasting::AfterPermission => {
            let is_waiting = options.waiting_to_paste_since.is_some();
            let (detail, button) =
                if is_waiting { (WAITING_TO_PASTE, "Ask Again") } else { (BEFORE_PASTING, "Turn On") };
            rows.row(row(detail), |ui| {
                if quiet_button(ui, button).clicked() {
                    options.ask_to_paste();
                }
            });
        }
    }
}

// MARK: - Recording

fn show_badge(rows: &mut Rows, options: &mut Options, is_recording: bool) {
    let detail = "It floats above your windows while you dictate or record a meeting. Click where you want it.";
    rows.row(Row { title: "Recording badge", detail: Some(detail), ..Row::default() }, |ui| {
        if let Some(position) = position_picker(ui, options.settings.badge_position) {
            options.change_badge(is_recording, |settings| settings.badge_position = position);
        }
    });
    let row = Row { title: "Show the time", detail: Some("How long a meeting has been recorded."), ..Row::default() };
    rows.row(row, |ui| {
        if toggle(ui, "Show the time", options.settings.badge_shows_time).clicked() {
            options.change_badge(is_recording, |settings| settings.badge_shows_time = !settings.badge_shows_time);
        }
    });
    let row = Row { title: "Show a stop button", detail: Some("To stop a meeting from the badge."), ..Row::default() };
    rows.row(row, |ui| {
        if toggle(ui, "Show a stop button", options.settings.badge_shows_stop_button).clicked() {
            options.change_badge(is_recording, |settings| {
                settings.badge_shows_stop_button = !settings.badge_shows_stop_button;
            });
        }
    });
}

/// A small picture of the screen. Clicking a spot puts the badge there.
fn position_picker(ui: &mut Ui, selection: BadgePosition) -> Option<BadgePosition> {
    let theme = Theme::of(ui);
    let (screen, _) = ui.allocate_exact_size(vec2(156.0, 96.0), Sense::hover());
    let edge = egui::Stroke::new(1.0, theme.border);
    ui.painter().rect(screen, CONTROL_CORNER, theme.background, edge, egui::StrokeKind::Inside);
    let inside = screen.shrink(3.0);
    let size = vec2(inside.width() / 3.0, inside.height() / 2.0);
    let mut chosen = None;
    for position in BadgePosition::ALL {
        let column = (position.alignment() * 2.0) as f32;
        let row = if position.is_at_top() { 0.0 } else { 1.0 };
        let spot = Rect::from_min_size(inside.min + vec2(column * size.x, row * size.y), size);
        let mut spot_ui = ui.new_child(UiBuilder::new().id_salt(position.name()).max_rect(spot));
        let (_, response) = spot_ui.allocate_exact_size(size, Sense::click());
        let is_selected = position == selection;
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, is_selected, position.name()));
        let width = if is_selected { 32.0 } else { 24.0 };
        let y = if position.is_at_top() { spot.top() + 13.0 } else { spot.bottom() - 13.0 };
        let badge = Rect::from_center_size(pos2(spot.center().x, y), vec2(width, 10.0));
        ui.painter().rect_filled(badge, 3.0, if is_selected { theme.accent } else { theme.border });
        if response.has_focus() {
            ui.painter().rect_stroke(badge.expand(3.0), 4.0, (1.5, theme.accent), egui::StrokeKind::Outside);
        }
        if response.on_hover_text(position.name()).clicked() && !is_selected {
            chosen = Some(position);
        }
    }
    chosen
}

// MARK: - General

fn show_general(rows: &mut Rows, options: &mut Options) {
    rows.row(Row { title: "Theme", ..Row::default() }, |ui| {
        let choices = Appearance::ALL.map(|appearance| (appearance, appearance.name()));
        if let Some(appearance) = choice(ui, options.settings.appearance, &choices) {
            options.change(|settings| settings.appearance = appearance);
        }
    });
    rows.row(Row { title: "Colour", detail: Some("Marks whatever is active."), ..Row::default() }, |ui| {
        if let Some(color) = color_choice(ui, options.settings.accent_color) {
            options.change_look(|settings| settings.accent_color = color);
        }
    });
    let problem = options.login_problem.clone();
    rows.row(Row { title: "Open Tom at login", problem: problem.as_deref(), ..Row::default() }, |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if toggle(ui, "Open Tom at login", options.opens_at_login).clicked() {
            options.open_at_login(!options.opens_at_login);
        }
        if problem.is_some() && quiet_button(ui, "Open Login Items").clicked() {
            desktop::open_setting(Setting::LoginItems);
        }
    });
}

// MARK: - Updates

const UPDATES: (&str, &str) = if cfg!(target_os = "linux") {
    ("Look for updates", "Tom asks GitHub once a day whether there is a new version, and tells you.")
} else {
    (
        "Update automatically",
        "Tom asks GitHub once a day whether there is a new version, and installs it when you haven’t used Tom for ten minutes.",
    )
};

fn show_updates(rows: &mut Rows, options: &mut Options, status: &UpdateStatus) {
    let (title, detail) = UPDATES;
    rows.row(Row { title, detail: Some(detail), ..Row::default() }, |ui| {
        if toggle(ui, title, options.settings.updates_itself).clicked() {
            options.change(|settings| settings.updates_itself = !settings.updates_itself);
        }
    });
    let problem = if let UpdateStatus::Failed(problem) = status { Some(problem.as_str()) } else { None };
    let detail = describe(status);
    let title = format!("Tom {CURRENT_VERSION}");
    rows.row(Row { title: &title, detail: detail.as_deref(), problem, ..Row::default() }, |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        match status {
            UpdateStatus::Ready(version) => {
                if filled_button(ui, "Restart to Update").clicked() {
                    tell_waiting_app(&WindowRequest::InstallUpdate);
                }
                offer_page(ui, "What’s New", version);
            }
            UpdateStatus::Available(version) => offer_page(ui, "Open Download Page", version),
            status if status.is_busy() => {}
            _ => {
                if quiet_button(ui, "Check for Updates").clicked() {
                    tell_waiting_app(&WindowRequest::LookForUpdate);
                }
            }
        }
    });
}

fn describe(status: &UpdateStatus) -> Option<String> {
    Some(match status {
        UpdateStatus::Unknown | UpdateStatus::Failed(_) => return None,
        UpdateStatus::Looking => "Looking for a new version…".to_owned(),
        UpdateStatus::Newest => "This is the newest version.".to_owned(),
        UpdateStatus::Available(version) => format!("Tom {version} is out."),
        UpdateStatus::Downloading(version, percent) => format!("Downloading Tom {version}: {percent}%"),
        UpdateStatus::Ready(version) => format!("Tom {version} is ready."),
        UpdateStatus::Installing(version) | UpdateStatus::Restarting(version) => format!("Installing Tom {version}…"),
    })
}

fn offer_page(ui: &mut Ui, text: &str, version: &str) {
    if quiet_button(ui, text).clicked() {
        desktop::open(&update::page(version));
    }
}
