//! Lets Tom's installer put a newer version in place.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tom_core::Failure;
use tom_core::process::own_program;
use tom_core::update::UPDATE_FAILED;

/// The file of a release that this copy is updated with.
pub fn download_name(version: &str) -> Option<String> {
    Some(format!("Tom-{version}-windows-x86_64.exe"))
}

/// The installer does everything, as when the user runs it.
pub struct Replacement {
    installer: PathBuf,
}

impl Replacement {
    pub fn prepare(installer: &Path, _: &str) -> Result<Self, Failure> {
        Ok(Self { installer: installer.to_owned() })
    }

    pub fn discard(self) -> Result<(), Failure> {
        Ok(())
    }

    /// To be called once the old version has ended. The installer closes what is left of it, and opens the new one. If something
    /// goes wrong, the old one comes back and says so.
    pub fn start(self, arguments: &[&str]) -> Result<(), Failure> {
        let program = own_program()?;
        let options = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];
        let (open, old) = (format!("/open={}", arguments.join(" ")), format!("/program={}", program.display()));
        install(Command::new(self.installer).args(options).arg(open).arg(old)).or_else(|failure| {
            quiet(Command::new(program).args(arguments).arg(format!("{UPDATE_FAILED}{failure}"))).spawn()?;
            Err(failure)
        })
    }
}

/// The installer ends this process before it changes a file, and from then on it opens the old version itself if something goes
/// wrong. If it fails before that, because it can't unpack itself for example, nobody else would.
fn install(installer: &mut Command) -> Result<(), Failure> {
    if quiet(installer).status()?.success() { Ok(()) } else { Err(Failure::new("Its installer didn’t start.")) }
}

fn quiet(program: &mut Command) -> &mut Command {
    program.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}
