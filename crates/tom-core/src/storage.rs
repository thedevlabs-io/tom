//! Where Tom keeps dictations and meetings. Only this user can open the folder.

use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::failure::Failure;

pub fn folder() -> PathBuf {
    test_folder().unwrap_or_else(usual_folder)
}

/// A copy of Tom that is only being tested keeps its files elsewhere.
pub fn test_folder() -> Option<PathBuf> {
    env::var_os("TOM_HOME").map(PathBuf::from)
}

#[cfg(target_os = "macos")]
fn usual_folder() -> PathBuf {
    home("HOME").join("Library/Application Support/Tom")
}

#[cfg(windows)]
fn usual_folder() -> PathBuf {
    // Not the folder that Windows copies to other computers: the models are big.
    home("LOCALAPPDATA").join("Tom")
}

#[cfg(not(any(target_os = "macos", windows)))]
fn usual_folder() -> PathBuf {
    let data = env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    data.unwrap_or_else(|| home("HOME").join(".local/share")).join("tom")
}

fn home(variable: &str) -> PathBuf {
    env::var_os(variable).map_or_default(PathBuf::from)
}

pub fn create_folder(folder: &Path) -> Result<(), Failure> {
    #[cfg_attr(windows, expect(unused_mut, reason = "Windows gives folders in the user's profile to that user alone"))]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    if !folder.is_dir() {
        if let Some(parent) = folder.parent() {
            fs::create_dir_all(parent)?;
        }
        builder.create(folder).or_else(|error| if folder.is_dir() { Ok(()) } else { Err(error) })?;
    }
    Ok(())
}

/// Runs the work while no other Tom process is inside `locked` for the same folder.
pub(crate) fn locked<T>(folder: &Path, work: impl FnOnce() -> Result<T, Failure>) -> Result<T, Failure> {
    create_folder(folder)?;
    let lock = open_lock(&folder.join(".lock"))?;
    // Closing the file also gives up the lock.
    lock.lock()?;
    work()
}

pub fn open_lock(file: &Path) -> std::io::Result<File> {
    File::options().read(true).write(true).create(true).truncate(false).open(file)
}

/// Replaces a file in one step, so that a crash never leaves half of it. Only for work inside `locked`: the new file always
/// has the same name, so that the next one also replaces what a crash has left behind.
pub(crate) fn write(file: &Path, content: &[u8]) -> Result<(), Failure> {
    let new = file.with_extension("new");
    let result = File::create(&new).and_then(|mut new| {
        new.write_all(content)?;
        new.sync_all()
    });
    result.and_then(|()| fs::rename(&new, file)).inspect_err(|_| drop(fs::remove_file(&new)))?;
    Ok(())
}
