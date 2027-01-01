use egui::{Align, Id, Layout, Ui, vec2};
use tom_core::agent_talk::{MessageLength, Pronunciation, invitation};
use tom_core::process::lasting_program;
use tom_core::voice_files::DOWNLOAD_SIZE;
use tom_system::clipboard;
use tom_system::desktop::COMPUTER;
use tom_system::local_time::time;

use crate::agents::{Agents, Entry, VoiceState};
use crate::app::App;
use crate::components::{
    Answer, Row, Rows, card, choice, confirmation, download_progress, field_pair, filled_button, icon_button,
    input_field, label, line, problem_label, quiet_button, section_title, selectable, setting_group, tag, tag_width,
    toggle,
};
use crate::lazy_list::{self, RowKey};
use crate::models::size;
use crate::options::Options;
use crate::page::Page;
use crate::shapes;
use crate::theme::{TITLE, Theme, mono, sans};

/// How long the window says that the invitation is copied, in seconds.
const COPIED_TIME: f64 = 3.0;
const FIELD_WIDTH: f32 = 300.0;

pub fn show(ui: &mut Ui, app: &mut App) {
    let App { agents, options, .. } = app;
    Page::new("agents").show_with(ui, agents, show_header, |ui, agents| {
        if let Some(problem) = agents.problem.as_ref().or(options.problem.as_ref()) {
            problem_label(ui, problem);
            ui.add_space(12.0);
        }
        setting_group(ui, |rows| offer_invitation(rows, agents));
        if options.settings.agents.may_transcribe {
            ui.add_space(12.0);
            let note = "Then ask it to transcribe a video or another recording, and say whether it is in English or Tanglish. It chooses one of the models that you have downloaded, and whether it needs the times.";
            label(ui, note, sans(12.5).lines(3.0), Theme::of(ui).muted);
        }
        if !options.settings.agents.may_speak {
            return;
        }
        section_title(ui, "How they talk");
        setting_group(ui, |rows| show_manners(rows, agents, options));
        ui.add_space(12.0);
        let note = "An agent that is already running learns about changes when you start it again.";
        label(ui, note, sans(12.5), Theme::of(ui).muted);
        section_title(ui, "How they say words");
        show_pronunciations(ui, agents, options);
        section_title(ui, "What they said");
        show_messages(ui, &agents.messages);
    });
    if agents.is_confirming_delete_all {
        let answer = confirmation(ui, "Delete all messages?", "You can’t get them back.", "Delete All", "Cancel");
        agents.is_confirming_delete_all = answer.is_none();
        if answer == Some(Answer::Yes) {
            agents.delete_all();
        }
    }
}

fn show_header(ui: &mut Ui, agents: &mut Agents) {
    let theme = Theme::of(ui);
    line(ui, "Agents", TITLE, theme.text);
    if !agents.messages.is_empty() {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, "Delete all messages", shapes::TRASH, theme.muted).clicked() {
                agents.is_confirming_delete_all = true;
            }
        });
    }
}

fn offer_invitation(rows: &mut Rows, agents: &mut Agents) {
    let detail =
        "Copy this prompt and give it to Claude Code, Codex or another agent. It then connects itself with Tom.";
    rows.row(Row { title: "Connect an agent", detail: Some(detail), ..Row::default() }, |ui| {
        let now = ui.input(|input| input.time);
        let text = if agents.copied_until > now { "Copied" } else { "Copy Prompt" };
        if filled_button(ui, text).clicked() {
            let copied = lasting_program().map_err(Into::into).and_then(|tom| clipboard::copy(&invitation(&tom)));
            agents.problem = copied.err().map(|failure| failure.0);
            if agents.problem.is_none() {
                agents.copied_until = now + COPIED_TIME;
                ui.ctx().request_repaint_after_secs(COPIED_TIME as f32);
            }
        }
    });
}

fn show_manners(rows: &mut Rows, agents: &mut Agents, options: &mut Options) {
    rows.row(Row { title: "Length", ..Row::default() }, |ui| {
        let choices = MessageLength::ALL.map(|length| (length, length.name()));
        if let Some(length) = choice(ui, options.settings.agents.length, &choices) {
            options.change(|settings| settings.agents.length = length);
        }
    });
    let mut has_left = false;
    for (title, prompt, text) in [
        ("Your name", "What they call you", &mut agents.user_name),
        ("Anything else", "Be dry. Name the project.", &mut agents.wishes),
    ] {
        rows.row(Row { title, ..Row::default() }, |ui| {
            ui.allocate_ui(vec2(FIELD_WIDTH.min(ui.available_width() * 0.6), 34.0), |ui| {
                has_left |= input_field(ui, title, None, prompt, text).lost_focus();
            });
        });
    }
    if has_left {
        agents.save_manners(options);
    }
}

fn show_pronunciations(ui: &mut Ui, agents: &mut Agents, options: &mut Options) {
    let theme = Theme::of(ui);
    card(ui, 18, |ui| {
        let can_add = agents.can_add_word();
        if !can_add {
            agents.word_problem = None;
        }
        let mut is_added = false;
        let fields = [("Word", "kubectl", &mut agents.word), ("Sounds like", "cube control", &mut agents.sound)];
        is_added |= field_pair(ui, fields, |ui| {
            ui.add_enabled_ui(can_add, |ui| is_added = filled_button(ui, "Add").clicked());
        });
        if is_added {
            agents.add_word(options);
        }
        if let Some(problem) = &agents.word_problem {
            ui.add_space(14.0);
            problem_label(ui, problem);
        }
        ui.add_space(14.0);
        let help =
            "If the voice gets a word wrong, write it the way it sounds. You still see it as the agent wrote it.";
        label(ui, help, sans(12.5).lines(3.0), theme.muted);
    });
    let known = options.settings.agents.pronunciations.clone();
    if known.is_empty() {
        return;
    }
    ui.add_space(12.0);
    setting_group(ui, |rows| {
        for Pronunciation { word, sound } in &known {
            let detail = format!("Sounds like {sound}");
            rows.row(Row { title: word, detail: Some(&detail), ..Row::default() }, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if icon_button(ui, "Delete", shapes::TRASH, theme.muted).clicked() {
                    options.change(|settings| settings.agents.forget_word(word));
                }
                if icon_button(ui, "Listen", shapes::SPEAKER, theme.muted).clicked() {
                    agents.try_out(sound);
                }
            });
        }
    });
}

fn show_messages(ui: &mut Ui, messages: &[Entry]) {
    let theme = Theme::of(ui);
    if messages.is_empty() {
        label(ui, "Nothing yet.", sans(13.0), theme.muted);
        return;
    }
    let starts_day = |index: usize| index == 0 || messages[index - 1].day != messages[index].day;
    let rows: Vec<(bool, &Entry)> =
        messages.iter().enumerate().map(|(index, entry)| (starts_day(index), entry)).collect();
    let key = |(starts_day, entry): &(bool, &Entry)| {
        let identity = Id::unique(("agent message", entry.message.id.to_string()));
        RowKey { identity, look: identity.with((starts_day, &entry.message.silence)) }
    };
    lazy_list::show(ui, &rows, 8.0, key, |ui, (starts_day, entry)| {
        if *starts_day {
            line(ui, &entry.day.name(), sans(13.0).medium(), theme.muted);
            ui.add_space(8.0);
        }
        show_card(ui, entry);
    });
}

fn show_card(ui: &mut Ui, Entry { message, .. }: &Entry) {
    let theme = Theme::of(ui);
    card(ui, 16, |ui| {
        ui.set_width(ui.available_width());
        selectable(ui, &message.text, sans(14.0).lines(3.0), theme.text);
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(9.0, 6.0);
            line(ui, &time(message.date), mono(11.5), theme.muted);
            for name in [Some(&message.agent), message.model.as_ref()].into_iter().flatten() {
                if ui.available_size_before_wrap().x < tag_width(ui, name) {
                    ui.end_row();
                }
                tag(ui, name, false);
            }
        });
        if let Some(silence) = &message.silence {
            ui.add_space(8.0);
            label(ui, silence, sans(12.5), theme.muted);
        }
    });
}

// MARK: - Settings

/// Turns the whole thing on or off, on the page Settings.
pub fn show_switch(rows: &mut Rows, agents: &mut Agents, options: &mut Options) {
    let is_on = options.settings.agents.may_speak;
    let offer = format!(
        "Claude Code, Codex and others tell you out loud when they are done or need you. The voice runs on this {COMPUTER}."
    );
    let detail = if is_on { "The page Agents shows how to connect them, and what they said." } else { &offer };
    let problem = match &agents.voice {
        VoiceState::Failed(problem) => Some(problem.clone()),
        // While it is on, the page Agents shows this one.
        _ => agents.problem.clone().filter(|_| !is_on),
    };
    let title = "Let coding agents talk to you";
    let row = Row { title, detail: Some(detail), problem: problem.as_deref(), ..Row::default() };
    rows.row(row, |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let can_switch = is_on || agents.voice == VoiceState::Ready;
        if can_switch && toggle(ui, title, is_on).clicked() {
            options.change(|settings| settings.agents.may_speak = !is_on);
            agents.watch();
        }
        match agents.voice {
            VoiceState::Missing | VoiceState::Failed(_) => {
                if quiet_button(ui, &format!("Download {}", size(DOWNLOAD_SIZE))).clicked() {
                    agents.download();
                }
            }
            VoiceState::Downloading(share) => {
                if download_progress(ui, share) {
                    agents.cancel_download();
                }
            }
            VoiceState::Ready => {}
        }
        let may_remove = !is_on && !agents.is_downloading() && agents.can_be_removed();
        if may_remove
            && icon_button(ui, "Remove the voice and all messages", shapes::TRASH, Theme::of(ui).muted).clicked()
        {
            agents.is_confirming_removal = true;
        }
    });
}

/// This needs no download: it uses the models that are there for dictations.
pub fn show_transcription_switch(rows: &mut Rows, options: &mut Options) {
    let is_on = options.settings.agents.may_transcribe;
    let title = "Let coding agents transcribe";
    let detail = if is_on {
        "The page Agents shows how to connect them."
    } else {
        "They can have Tom write down a video or another recording, with the time of every word."
    };
    rows.row(Row { title, detail: Some(detail), ..Row::default() }, |ui| {
        if toggle(ui, title, is_on).clicked() {
            options.change(|settings| settings.agents.may_transcribe = !is_on);
        }
    });
}

pub fn confirm_removal(ui: &Ui, agents: &mut Agents) {
    if !agents.is_confirming_removal {
        return;
    }
    let text = "You can download the voice again, but you can’t get the messages back. Your agents stay connected until you tell them to remove the MCP server called tom.";
    let answer = confirmation(ui, "Remove the voice and all messages?", text, "Remove", "Cancel");
    agents.is_confirming_removal = answer.is_none();
    if answer == Some(Answer::Yes) {
        agents.remove_everything();
    }
}
