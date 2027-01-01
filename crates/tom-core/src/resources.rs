//! Where the files are that come with Tom.

use std::env;
use std::path::PathBuf;

use crate::process;

/// The folder with the voice detectors.
pub fn folder() -> PathBuf {
    let program = program_folder();
    if cfg!(target_os = "macos") {
        program.join("../Resources")
    } else if cfg!(windows) {
        program
    } else {
        program.join("../lib/tom")
    }
}

/// The program for the bigger models. Not every system has one.
pub fn engine() -> PathBuf {
    let folder = if cfg!(target_os = "macos") { program_folder() } else { folder() };
    folder.join(format!("tom-engine{}", env::consts::EXE_SUFFIX))
}

fn program_folder() -> PathBuf {
    let program = process::own_program().unwrap_or_default();
    program.parent().map_or_default(PathBuf::from)
}
