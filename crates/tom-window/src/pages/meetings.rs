use egui::{
    Align, Color32, Frame, Id, Label, Layout, Margin, Rect, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo, vec2,
};
use tom_core::correction::Correction;
use tom_core::meeting::{Meeting, Speaker};
use tom_core::meeting_store::Progress;
use tom_core::meeting_text::MeetingParagraph;
use tom_system::desktop::{self, COMPUTER};
use tom_system::local_time::{Day, time};

use super::editable_text::{self, EditAction, OfferAnswer, TEXT};
use crate::app::App;
use crate::components::{
    Answer, card, choice, confirmation, empty_note, filled_button, icon_button, icon_button_with_height, label, line,
    name_field, problem_label, quiet_button, section_title, selectable, show_when_needed, tag,
};
use crate::lazy_list::{self, RowKey};
use crate::meetings::{Meetings, date_and_time, language_choices};
use crate::options::Options;
use crate::page::Page;
use crate::pictures;
use crate::shapes;
use crate::text_edit::TextEdit;
use crate::theme::{CARD_CORNER, TITLE, Theme, mono, sans};

/// A paragraph leaves room beside it, like in a chat.
const WIDEST_PARAGRAPH: f32 = 540.0;

pub fn show(ui: &mut Ui, app: &mut App) {
    if app.meetings.open.is_some() {
        show_meeting(ui, app);
    } else {
        show_all(ui, app);
    }
}

// MARK: - All meetings

fn show_all(ui: &mut Ui, app: &mut App) {
    let mut chosen = None;
    let theme = Theme::of(ui);
    let App { meetings, options, .. } = app;
    Page::new("meetings").show(
        ui,
        |ui| drop(line(ui, "Meetings", TITLE, theme.text)),
        |ui| {
            show_record_card(ui, meetings, options);
            if let Some(problem) = &meetings.problem {
                ui.add_space(14.0);
                problem_label(ui, problem);
            }
            show_unreadable(ui, meetings);
            if meetings.all.is_empty() {
                let text =
                    "Start recording when your call begins. It works with Teams, Google Meet, Zoom and any other app.";
                return empty_note(ui, shapes::PEOPLE, "No meetings yet", text);
            }
            section_title(ui, "Recorded");
            let key = |meeting: &Meeting| {
                let identity = Id::unique(("meeting", meeting.id.to_string()));
                RowKey { identity, look: identity }
            };
            lazy_list::show(ui, &meetings.all, 8.0, key, |ui, meeting| {
                if show_meeting_card(ui, meeting, meetings.progress(&meeting.id)) {
                    chosen = Some(meeting.clone());
                }
            });
        },
    );
    if let Some(meeting) = chosen {
        meetings.open(meeting);
    }
}

fn show_unreadable(ui: &mut Ui, meetings: &Meetings) {
    if meetings.unreadable.is_empty() {
        return;
    }
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        let count = meetings.unreadable.len();
        problem_label(ui, &format!("{count} damaged. Tom can’t open it, but didn’t delete it."));
        ui.add_space(8.0);
        if quiet_button(ui, "Show the Folder").clicked() {
            desktop::show_in_folder(&meetings.unreadable);
        }
    });
}

fn show_record_card(ui: &mut Ui, meetings: &Meetings, options: &mut Options) {
    let theme = Theme::of(ui);
    let is_recording = meetings.is_recording();
    card(ui, 20, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            // The space in front of the text is for the sign.
            let text = if is_recording { "    Stop Recording" } else { "    Record Meeting" };
            let button = filled_button(ui, text);
            let sign = Rect::from_center_size(button.rect.left_center() + vec2(21.0, 0.0), vec2(10.0, 10.0));
            if is_recording {
                ui.painter().rect_filled(sign, 2.5, theme.background);
            } else {
                ui.painter().circle_filled(sign.center(), 5.0, theme.accent);
            }
            if button.clicked() {
                meetings.start_or_stop();
            }
            if is_recording {
                line(ui, "Recording. The text appears as people speak.", sans(13.5), theme.accent_text);
            } else if let Some(language) = choice(ui, options.settings.meeting_language, &language_choices()) {
                options.change(|settings| settings.meeting_language = language);
            }
        });
        ui.add_space(16.0);
        let text = format!(
            "Tom writes down your microphone and everything your {COMPUTER} plays. It keeps the text, not the sound. Tell the others that you’re recording: in some places the law requires it."
        );
        label(ui, &text, sans(12.5).lines(3.0), theme.muted);
    });
}

fn show_meeting_card(ui: &mut Ui, meeting: &Meeting, progress: Option<Progress>) -> bool {
    let theme = Theme::of(ui);
    let response = card(ui, 16, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width() - if progress.is_some() { 130.0 } else { 40.0 });
                ui.add(Label::new(sans(14.5).medium().job(&meeting.title, theme.text)).truncate());
                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    let start = format!("{}, {}", Day::of(meeting.start).name(), time(meeting.start));
                    line(ui, &start, mono(11.5), theme.muted);
                    tag(ui, meeting.language.name(), false);
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (arrow, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                pictures::icon(ui, shapes::ARROW_RIGHT, 14.0, arrow.center(), theme.muted);
                match progress {
                    Some(Progress::Recording) => {
                        line(ui, "Recording", sans(12.5).medium(), theme.accent_text);
                        let (dot, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.5, theme.accent);
                    }
                    Some(Progress::Writing) => drop(line(ui, "Still writing", sans(12.5).medium(), theme.muted)),
                    Some(Progress::CutOff) => drop(line(ui, "Cut off", sans(12.5).medium(), theme.muted)),
                    None => {}
                }
            });
        });
    })
    .response;
    let button = ui.interact(response.rect, Id::unique(("open", meeting.id.to_string())), Sense::click());
    button.widget_info(|| WidgetInfo::labeled(Role::Button, true, &meeting.title));
    if button.hovered() || button.has_focus() {
        let edge = Stroke::new(1.0, theme.muted);
        ui.painter().rect_stroke(response.rect, CARD_CORNER, edge, egui::StrokeKind::Inside);
    }
    button.clicked()
}

// MARK: - One meeting

/// Whether more text is still to come.
fn is_growing(progress: Option<Progress>) -> bool {
    matches!(progress, Some(Progress::Recording | Progress::Writing))
}

enum Action {
    Close,
    Copy,
    SaveAsFile,
    AskToDelete,
    Correct(MeetingParagraph),
    Edit(EditAction),
    Offer(Correction, OfferAnswer),
}

fn show_meeting(ui: &mut Ui, app: &mut App) {
    let meetings = &mut app.meetings;
    let Some(id) = meetings.open.as_ref().map(|open| open.meeting.id.clone()) else { return };
    let progress = meetings.progress(&id);
    let mut page = Page::new(("meeting", id.to_string()));
    // It follows the newest words while there are any.
    page.follows_end = is_growing(progress);
    let (mut from_header, mut from_text) = (None, None);
    page.show_with(
        ui,
        meetings,
        |ui, meetings| from_header = show_meeting_header(ui, meetings, progress),
        |ui, meetings| from_text = show_meeting_text(ui, meetings, progress),
    );
    if let Some(action) = from_header.or(from_text) {
        perform(ui, app, action);
    }
    let meetings = &mut app.meetings;
    if meetings.is_confirming_delete {
        let answer = confirmation(ui, "Delete this meeting?", "You can’t get it back.", "Delete", "Cancel");
        meetings.is_confirming_delete = answer.is_none();
        if answer == Some(Answer::Yes) {
            meetings.delete_open();
        }
    }
}

fn show_meeting_header(ui: &mut Ui, meetings: &mut Meetings, progress: Option<Progress>) -> Option<Action> {
    let theme = Theme::of(ui);
    let mut action = None;
    let back = ui.add(Label::new(TITLE.job("Meetings", theme.muted)).extend().sense(Sense::click()));
    back.widget_info(|| WidgetInfo::labeled(Role::Button, true, "All meetings"));
    if back.clicked() {
        action = Some(Action::Close);
    }
    let (place, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
    pictures::icon(ui, shapes::CHEVRON_RIGHT, 14.0, place.center(), theme.muted);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add_space(-8.0);
        let mut buttons =
            vec![("Save as a file", shapes::DOWNLOAD, Action::SaveAsFile), ("Copy", shapes::COPY, Action::Copy)];
        if !is_growing(progress) {
            buttons.insert(0, ("Delete", shapes::TRASH, Action::AskToDelete));
        }
        for (name, icon, chosen) in buttons {
            if icon_button(ui, name, icon, theme.muted).clicked() {
                action = Some(chosen);
            }
        }
        if progress == Some(Progress::Recording) {
            ui.add_space(6.0);
            if filled_button(ui, "Stop").on_hover_text("Stop recording").clicked() {
                meetings.start_or_stop();
            }
        }
        ui.add_space(10.0);
        show_title_field(ui, meetings);
    });
    action
}

fn show_title_field(ui: &mut Ui, meetings: &mut Meetings) {
    let Some(open) = &mut meetings.open else { return };
    let theme = Theme::of(ui);
    let mut ui = ui.new_child(
        UiBuilder::new().max_rect(ui.available_rect_before_wrap()).layout(Layout::left_to_right(Align::Center)),
    );
    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| {
        ui.fonts_mut(|fonts| fonts.layout_job(TITLE.job(text.as_str(), theme.text)))
    };
    let width = ui.available_width();
    // Another meeting must not get the undo history of this one.
    let id = Id::unique(("title", open.meeting.id.to_string()));
    let field =
        egui::TextEdit::singleline(&mut open.title).id(id).frame(Frame::NONE).margin(Margin::ZERO).desired_width(width);
    let response = ui.add(field.layouter(&mut layouter));
    name_field(&ui, &response, "Title");
    if response.changed() {
        meetings.rename();
    }
}

fn show_meeting_text(ui: &mut Ui, meetings: &mut Meetings, progress: Option<Progress>) -> Option<Action> {
    let theme = Theme::of(ui);
    let mut edit = std::mem::take(&mut meetings.edit);
    let mut action = None;
    if let Some(open) = &meetings.open {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            line(ui, &date_and_time(&open.meeting), mono(12.0), theme.muted);
            tag(ui, open.meeting.language.name(), false);
            if progress == Some(Progress::Writing) {
                line(ui, "Still writing", sans(12.5).medium(), theme.muted);
            }
        });
        ui.add_space(24.0);
        if let Some(problem) = &meetings.problem {
            problem_label(ui, problem);
        }
        if progress == Some(Progress::CutOff) {
            problem_label(ui, "Tom was ended before it had written everything, so the end is missing.");
            ui.add_space(18.0);
        }
        if open.paragraphs.is_empty() {
            let text = if is_growing(progress) {
                "The first words appear after about 10 seconds."
            } else {
                "Nobody spoke in this meeting."
            };
            label(ui, text, sans(14.0), theme.muted);
        }
        let key = |paragraph: &MeetingParagraph| {
            let identity = Id::unique(("paragraph", paragraph.speaker, paragraph.start.to_bits()));
            RowKey { identity, look: identity.with(paragraph.text.len()) }
        };
        let edited = meetings.edited.as_ref();
        lazy_list::show(ui, &open.paragraphs, 14.0, key, |ui, paragraph| {
            let edit = edited.is_some_and(|edited| edited.is_same_place(paragraph)).then_some(&mut edit);
            if let Some(new) = show_paragraph(ui, paragraph, edit) {
                action = Some(new);
            }
        });
    }
    meetings.edit = edit;
    action
}

fn show_paragraph(ui: &mut Ui, paragraph: &MeetingParagraph, edit: Option<&mut TextEdit>) -> Option<Action> {
    let is_you = paragraph.speaker == Speaker::You;
    let width = ui.available_width();
    let layout = Layout::top_down(if is_you { Align::Max } else { Align::Min });
    let id = ui.scope_id().with(("paragraph", paragraph.start.to_bits(), paragraph.speaker));
    let was_hovered = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    let mut action = None;
    let place = ui
        .allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if show_paragraph_header(ui, paragraph, was_hovered) {
                action = Some(Action::Correct(paragraph.clone()));
            }
            action = show_bubble(ui, paragraph, edit).or(action.take());
        })
        .response
        .rect;
    let is_hovered = ui.rect_contains_pointer(place);
    if is_hovered != was_hovered {
        ui.data_mut(|data| data.insert_temp(id, is_hovered));
        ui.ctx().request_repaint();
    }
    action
}

/// Who speaks, and when. Returns whether the user wants to correct the text.
fn show_paragraph_header(ui: &mut Ui, paragraph: &MeetingParagraph, is_hovered: bool) -> bool {
    let theme = Theme::of(ui);
    let is_you = paragraph.speaker == Speaker::You;
    let mut wants_correction = false;
    let layout = if is_you { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 16.0), layout, |ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        let name = |ui: &mut Ui| {
            let ink = if is_you { theme.text } else { theme.muted };
            line(ui, paragraph.speaker.name(), sans(12.0).medium(), ink);
        };
        let start = |ui: &mut Ui| drop(line(ui, &paragraph.time(), mono(11.0), theme.muted));
        if is_you {
            start(ui);
            name(ui);
        } else {
            name(ui);
            start(ui);
        }
        let id = Id::unique(("buttons", paragraph.start.to_bits(), paragraph.speaker));
        ui.scope(|ui| {
            show_when_needed(ui, id, is_hovered, |ui| {
                let correct = icon_button_with_height(ui, "Correct", shapes::PENCIL, theme.muted, 14.0);
                wants_correction = correct.clicked();
                correct.has_focus()
            });
        });
    });
    wants_correction
}

fn show_bubble(ui: &mut Ui, paragraph: &MeetingParagraph, mut edit: Option<&mut TextEdit>) -> Option<Action> {
    let theme = Theme::of(ui);
    let is_you = paragraph.speaker == Speaker::You;
    let mut action = None;
    let widest = ui.available_width().min(WIDEST_PARAGRAPH);
    let draft = edit.as_mut().and_then(|edit| edit.draft.as_mut());
    // A short text gets a small bubble.
    let text_width = ui.painter().layout_job(TEXT.job(&paragraph.text, Color32::WHITE)).size().x.ceil();
    let width = if draft.is_some() { widest - 34.0 } else { text_width.min(widest - 34.0) };
    Frame::new()
        .fill(if is_you { theme.raised } else { theme.card })
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CARD_CORNER)
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.with_layout(Layout::top_down(Align::Min), |ui| match draft {
                Some(draft) => {
                    let id = Id::unique(("correction", paragraph.start.to_bits(), paragraph.speaker));
                    action = editable_text::show(ui, id, draft).map(Action::Edit);
                }
                None => drop(selectable(ui, &paragraph.text, TEXT, theme.text)),
            });
        });
    if let Some(edit) = &edit
        && let Some((offer, answer)) = editable_text::show_offers(ui, &edit.offers)
    {
        action = Some(Action::Offer(offer, answer));
    }
    action
}

fn perform(ui: &Ui, app: &mut App, action: Action) {
    let meetings = &mut app.meetings;
    match action {
        Action::Close => meetings.close(),
        Action::Copy => meetings.copy_open(),
        Action::SaveAsFile => {
            if let Some(file) = meetings.save_open_as_file() {
                let now = ui.input(|input| input.time);
                app.show_notice_since(format!("Saved as {}", file.display()), now);
            }
        }
        Action::AskToDelete => meetings.is_confirming_delete = true,
        Action::Correct(paragraph) => meetings.correct(&paragraph),
        Action::Edit(EditAction::Save) => meetings.finish_edit(),
        Action::Edit(EditAction::Cancel) => meetings.cancel_edit(),
        Action::Offer(offer, answer) => {
            meetings.edit.forget(&offer);
            if answer == OfferAnswer::Always {
                let has_changed = app.words.add(&offer.correction, &[&offer.mistake]);
                app.use_changed_vocabulary(has_changed);
            }
        }
    }
}
