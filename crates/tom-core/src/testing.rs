//! What several tests need.

use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};

use crate::id::Id;

/// A folder that disappears with the test.
pub struct TemporaryFolder(PathBuf);

impl TemporaryFolder {
    pub fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("tom-test-{}", Id::new()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Deref for TemporaryFolder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}
