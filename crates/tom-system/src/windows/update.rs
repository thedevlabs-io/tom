//! Lets Tom's installer put a newer version in place.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tom_core::Failure;

/// The file of a release that this copy is updated with.
pub fn download_name(version: &str) -> Option<String> {
    Some(format!("Tom-{version}-windows-x86_64.exe"))
}

/// The installer does everything, as when the user runs it.
pub struct Replacement {
    installer: PathBuf,
}

impl Replacement {
    #[expect(clippy::unnecessary_wraps, reason = "on a Mac, this can fail")]
    pub fn prepare(installer: &Path, _: &str) -> Result<Self, Failure> {
        Ok(Self { installer: installer.to_owned() })
    }

    #[expect(clippy::unnecessary_wraps, reason = "on a Mac, this can fail")]
    pub fn discard(self) -> Result<(), Failure> {
        Ok(())
    }

    /// To be called once the old version has ended. The installer closes what is left of it, and starts the new one.
    pub fn start(self, arguments: &[&str]) -> Result<(), Failure> {
        let options = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];
        let open = format!("/open={}", arguments.join(" "));
        let mut installer = Command::new(self.installer);
        installer.args(options).arg(open).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        Ok(installer.spawn().map(drop)?)
    }
}
