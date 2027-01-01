//! Looks for a newer version of Tom, downloads it and puts it in place. This needs the network, which the waiting app should
//! never load, so it has a process of its own. Every line that it writes is a status for the waiting app.

use std::cell::Cell;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use tom_core::Failure;
use tom_core::update::{Release, UpdateStatus, delete_downloads};
use tom_system::update::{Replacement, download_name};

use crate::updater::STOP;

pub fn look() -> ExitCode {
    find().map_or_else(fail, |found| finish(&found.status()))
}

/// Looks again first, because there may be an even newer version by now. The new Tom gets the arguments.
pub fn install(arguments: &[&str]) -> ExitCode {
    let (version, file) = match find() {
        Ok(Found::ForTom(version, file)) => (version, file),
        Ok(found) => return finish(&found.status()),
        Err(failure) => return fail(failure),
    };
    report(&UpdateStatus::Installing(version.clone()));
    let replacement = match Replacement::prepare(&file, &version) {
        Ok(replacement) => replacement,
        Err(failure) => return fail(failure),
    };
    report(&UpdateStatus::Restarting(version));
    // The waiting app ends as soon as nobody is speaking, and the connection ends with it.
    let mut last_words = String::new();
    drop(io::stdin().read_line(&mut last_words));
    let result = if last_words.trim() == STOP { replacement.discard() } else { replacement.start(arguments) };
    result.map_or_else(fail, |()| ExitCode::SUCCESS)
}

enum Found {
    Nothing,
    /// A version that the user has to install.
    ForUser(String),
    /// A version, and its file on this computer.
    ForTom(String, PathBuf),
}

impl Found {
    fn status(self) -> UpdateStatus {
        match self {
            Self::Nothing => UpdateStatus::Newest,
            Self::ForUser(version) => UpdateStatus::Available(version),
            Self::ForTom(version, _) => UpdateStatus::Ready(version),
        }
    }
}

fn find() -> Result<Found, Failure> {
    report(&UpdateStatus::Looking);
    let release = Release::newest()?;
    let Some(version) = release.newer_version().map(str::to_owned) else {
        delete_downloads();
        return Ok(Found::Nothing);
    };
    let Some(name) = download_name(&version) else { return Ok(Found::ForUser(version)) };
    let file = release.file(&name)?;
    // If nothing arrives, the waiting app still knows which version it was.
    report(&UpdateStatus::Downloading(version.clone(), 0));
    let last = Cell::new(Some(0));
    let on_progress = |share: f32| {
        let percent = (share * 100.0) as u8;
        if last.replace(Some(percent)) != Some(percent) {
            report(&UpdateStatus::Downloading(version.clone(), percent));
        }
    };
    let file = file.download(&on_progress)?;
    Ok(Found::ForTom(version, file))
}

fn finish(status: &UpdateStatus) -> ExitCode {
    report(status);
    ExitCode::SUCCESS
}

fn fail(failure: Failure) -> ExitCode {
    report(&UpdateStatus::Failed(failure.0));
    ExitCode::FAILURE
}

fn report(status: &UpdateStatus) {
    let mut output = io::stdout();
    drop(writeln!(output, "{}", status.line()).and_then(|()| output.flush()));
}
