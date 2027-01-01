#![cfg_attr(windows, windows_subsystem = "windows")]

mod agent_connection;
mod dictation;
mod file_transcription;
mod helper;
mod helper_process;
mod hints;
mod media_file;
mod media_transcription;
mod meeting_recording;
mod menu;
mod paster;
mod recogniser;
mod speech;
mod tiny_asr;
mod transcriber;
mod update_process;
mod updater;
mod video_index;
mod voice;
mod waiting_app;
mod waiting_sound;

use std::path::Path;
use std::process::ExitCode;

use tom_core::Language;
use tom_core::speech_model::SpeechModel;
#[cfg(not(target_os = "macos"))]
use tom_system::desktop;
use tom_system::permissions::Permissions;

use crate::media_transcription::Output;
use crate::updater::{AFTER_UPDATE, AFTER_UPDATE_WITH_WINDOW};

fn main() -> ExitCode {
    #[cfg(target_os = "linux")]
    desktop::use_small_pages();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    #[cfg(windows)]
    if let ["--mcp" | "--speak" | "--say" | "--voice" | "--transcribe" | "--update" | "--install-update", ..] =
        arguments[..]
    {
        desktop::end_when_asked();
    }
    let language = arguments.last().and_then(|code| Language::with_code(code));
    match (&arguments[..], language) {
        (["--dictate", ..], Some(language)) => {
            helper::require_started_by_tom();
            dictation::run(language, arguments.contains(&"--beside-meeting"))
        }
        (["--meeting", _], Some(language)) => {
            helper::require_started_by_tom();
            meeting_recording::run(language)
        }
        (["--window"], _) => tom_window::run(),
        (["--permissions"], _) => std::process::exit(Permissions::known().code()),
        (["--mcp"], _) => agent_connection::run(),
        (["--speak", message], _) => speech::run(message),
        (["--say", text], _) => speech::try_out(text),
        (["--voice"], _) => voice::run(),
        (["--file", file, language_or_model], _) => dictate_file(file, language_or_model),
        (["--transcribe", file, language_or_model, output @ ..], _) => transcribe(file, language_or_model, output),
        (["--update"], _) => update_process::look(),
        (["--install-update", arguments @ ..], _) => update_process::install(arguments),
        ([] | ["--at-login"] | [AFTER_UPDATE | AFTER_UPDATE_WITH_WINDOW, ..], _) => waiting_app::run(),
        #[cfg(target_os = "linux")]
        (["--clipboard"], _) => tom_system::clipboard::keep(),
        #[cfg(target_os = "linux")]
        ([what, name], _) if desktop::shortcut_event(&format!("{what} {name}")).is_some() => pass_on(what, name),
        _ => show_usage(),
    }
}

fn transcribe(file: &str, language_or_model: &str, output: &[&str]) -> ExitCode {
    #[cfg(windows)]
    desktop::use_console();
    let output = Output::with_name(output.first().copied()).filter(|_| output.len() < 2);
    let (Some((language, model)), Some(output)) = (language_and_model(language_or_model), output) else {
        return show_usage();
    };
    tiny_asr::use_delay_of(language);
    media_transcription::run(Path::new(file), language, model, output)
}

/// A language alone leaves the choice of the model to Tom.
fn language_and_model(text: &str) -> Option<(Language, Option<&'static SpeechModel>)> {
    let model = SpeechModel::with_id(text);
    Language::with_code(text).or_else(|| model.map(|model| model.language)).map(|language| (language, model))
}

fn dictate_file(file: &str, language_or_model: &str) -> ExitCode {
    #[cfg(windows)]
    desktop::use_console();
    let Some((language, model)) = language_and_model(language_or_model) else { return show_usage() };
    match file_transcription::run(Path::new(file), language, model) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("{failure}");
            ExitCode::FAILURE
        }
    }
}

/// For desktops whose shortcuts can only run commands.
#[cfg(target_os = "linux")]
fn pass_on(what: &str, name: &str) -> ExitCode {
    if desktop::tell(&format!("{what} {name}")) {
        return ExitCode::SUCCESS;
    }
    eprintln!("Tom isn’t running.");
    ExitCode::FAILURE
}

fn show_usage() -> ExitCode {
    #[cfg(windows)]
    desktop::use_console();
    let models: Vec<&str> = SpeechModel::all().iter().map(|model| model.id).collect();
    eprintln!("Usage: tom --transcribe video-or-recording en|ta|{} [--times|--json]", models.join("|"));
    ExitCode::from(64)
}
