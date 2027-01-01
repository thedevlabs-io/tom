//! On Linux, the user installs newer versions. Packages need their password, and they chose the place of an AppImage.

use std::path::Path;

use tom_core::Failure;

/// The file of a release that this copy is updated with.
pub fn download_name(_: &str) -> Option<String> {
    None
}

pub enum Replacement {}

impl Replacement {
    pub fn prepare(_: &Path, _: &str) -> Result<Self, Failure> {
        Err(Failure::new("Please install the new version yourself."))
    }

    pub fn discard(self) -> Result<(), Failure> {
        match self {}
    }

    pub fn start(self, _: &[&str]) -> Result<(), Failure> {
        match self {}
    }
}
