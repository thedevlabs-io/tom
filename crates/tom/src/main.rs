#![cfg_attr(windows, windows_subsystem = "windows")]

mod dictation;
mod file_transcription;
mod helper;
mod helper_process;
mod hints;
mod meeting_recording;
mod menu;
mod paster;
mod recogniser;
mod tiny_asr;
mod transcriber;
mod waiting_app;

use std::path::Path;
use std::process::ExitCode;

use tom_core::Language;
use tom_core::speech_model::SpeechModel;
use tom_system::permissions::Permissions;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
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
        (["--file", file, language_or_model], _) => transcribe(file, language_or_model),
        ([], _) => waiting_app::run(),
        _ => show_usage(),
    }
}

fn transcribe(file: &str, language_or_model: &str) -> ExitCode {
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

fn show_usage() -> ExitCode {
    let models: Vec<&str> = SpeechModel::all().iter().map(|model| model.id).collect();
    eprintln!("Usage: tom --file recording.wav en|ta|{}", models.join("|"));
    ExitCode::from(64)
}
