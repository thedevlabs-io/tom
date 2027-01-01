//! Everything that Tom does without a microphone, a window or a certain system.

pub mod accent_color;
pub mod badge_position;
pub mod call_watcher;
pub mod clock;
pub mod correction;
pub mod dictation_history;
pub mod dictionary;
pub mod engine_pipe;
pub mod engine_process;
pub mod failure;
pub mod file_download;
pub mod helper_event;
pub mod id;
pub mod keys;
mod known_words;
pub mod language;
pub mod lone_keys;
pub mod meeting;
pub mod meeting_store;
pub mod meeting_text;
pub mod meeting_track;
pub mod missed_speech;
pub mod moment;
pub mod piece_cutter;
pub mod piece_recogniser;
pub mod process;
pub mod resources;
pub mod settings;
pub mod shortcut;
pub mod speech_model;
pub mod storage;
mod tamil_spelling;
pub mod tanglish;
#[cfg(test)]
mod testing;
mod text;
pub mod transcript;
pub mod vocabulary;
pub mod volume;
pub mod word_times;

pub use failure::Failure;
pub use language::Language;
