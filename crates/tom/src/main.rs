#![cfg_attr(windows, windows_subsystem = "windows")]

mod agent_connection;
mod dictation;
mod file_transcription;
mod helper;
mod helper_process;
mod hints;
mod meeting_recording;
mod menu;
mod paster;
mod recogniser;
mod speech;
mod tiny_asr;
mod transcriber;
mod update_process;
mod updater;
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

use crate::updater::{AFTER_UPDATE, AFTER_UPDATE_WITH_WINDOW};

fn main() -> ExitCode {
    #[cfg(target_os = "linux")]
    desktop::use_small_pages();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    #[cfg(windows)]
    if let ["--mcp" | "--speak" | "--say" | "--voice" | "--update" | "--install-update", ..] = arguments[..] {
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
        (["--file", file, language_or_model], _) => transcribe(file, language_or_model),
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

fn transcribe(file: &str, language_or_model: &str) -> ExitCode {
    #[cfg(windows)]
    desktop::use_console();
    let model = SpeechModel::with_id(language_or_model);
    let language = Language::with_code(language_or_model).or_else(|| model.map(|model| model.language));
    let Some(language) = language else { return show_usage() };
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
    eprintln!("Usage: tom --file recording.wav en|ta|{}", models.join("|"));
    ExitCode::from(64)
}
