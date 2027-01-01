//! Exchanges Tom.app for a newer version.

use std::ffi::{CString, OsStr};
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use tom_core::process::own_program;
use tom_core::{Failure, storage};

/// The file of a release that this copy is updated with.
pub fn download_name(version: &str) -> Option<String> {
    Some(format!("Tom-{version}.dmg"))
}

/// A newer version, beside the one that is running.
pub struct Replacement {
    app: PathBuf,
    new: PathBuf,
}

impl Replacement {
    /// Takes the newer version out of the disk image, and makes sure that it was signed by the same people as this copy.
    pub fn prepare(image: &Path, version: &str) -> Result<Self, Failure> {
        let program = own_program()?;
        let app = program.ancestors().nth(3).filter(|app| app.extension() == Some(OsStr::new("app")));
        let app = app.ok_or_else(|| Failure::new("This copy of Tom isn’t an app, so it can’t be updated."))?;
        // On the same disk, or they can't be exchanged in one step.
        let replacement = Self { app: app.to_owned(), new: app.with_extension("update") };
        let result = replacement.copy_from(image).and_then(|()| replacement.check(version));
        result.inspect_err(|_| drop(fs::remove_dir_all(&replacement.new)))?;
        Ok(replacement)
    }

    pub fn discard(self) -> Result<(), Failure> {
        Ok(fs::remove_dir_all(self.new)?)
    }

    /// To be called once the old version has ended. If the new one doesn't start, the old one comes back.
    pub fn start(self, arguments: &[&str]) -> Result<(), Failure> {
        let result = exchange(&self.new, &self.app)
            .map_err(Into::into)
            .and_then(|()| open(&self.app, arguments).inspect_err(|_| drop(exchange(&self.new, &self.app))));
        if result.is_err() {
            open(&self.app, &[])?;
        }
        drop(fs::remove_dir_all(&self.new));
        result
    }

    fn copy_from(&self, image: &Path) -> Result<(), Failure> {
        let folder = image.with_extension("mounted");
        storage::create_folder(&folder)?;
        let options = ["attach", "-quiet", "-nobrowse", "-readonly", "-mountpoint"];
        run(Command::new("/usr/bin/hdiutil").args(options).arg(&folder).arg(image))?;
        // What an update that broke off has left behind.
        drop(fs::remove_dir_all(&self.new));
        let copied = run(Command::new("/usr/bin/ditto").arg(folder.join("Tom.app")).arg(&self.new));
        drop(run(Command::new("/usr/bin/hdiutil").args(["detach", "-quiet", "-force"]).arg(&folder)));
        copied.map(drop).map_err(|_| {
            let place = self.app.parent().unwrap_or(&self.app).display();
            Failure(format!(
                "Tom can’t change {place}. Move Tom into the folder Applications, or install the new version yourself."
            ))
        })
    }

    /// macOS ties the permissions to the signature, and nobody else has the certificate. So a file that somebody has exchanged on
    /// its way isn't installed.
    fn check(&self, version: &str) -> Result<(), Failure> {
        let own = run(Command::new("/usr/bin/codesign").args(["--display", "--requirements", "-"]).arg(&self.app))?;
        let signer = own.lines().find_map(|line| line.strip_prefix("designated => "));
        let signer = signer.ok_or_else(|| Failure::new("This copy of Tom isn’t signed, so it can’t be updated."))?;
        let options = ["--verify", "--strict", "--deep", "--test-requirement"];
        run(Command::new("/usr/bin/codesign").args(options).arg(format!("={signer}")).arg(&self.new)).map_err(
            |_| Failure::new("The new version wasn’t signed by the makers of this one, so Tom didn’t install it."),
        )?;
        let version_of_app = ["-extract", "CFBundleShortVersionString", "raw"];
        let about = self.new.join("Contents/Info.plist");
        let found = run(Command::new("/usr/bin/plutil").args(version_of_app).arg(about))?;
        if found.trim() == version {
            Ok(())
        } else {
            Err(Failure(format!("The new version says that it is {}, so Tom didn’t install it.", found.trim())))
        }
    }
}

/// In one step, so that there is always an app in this place.
fn exchange(first: &Path, second: &Path) -> io::Result<()> {
    let [first, second] = [first, second].map(|path| CString::new(path.as_os_str().as_bytes()));
    let (first, second) = (first?, second?);
    // SAFETY: both are C strings that live during the call.
    let status = unsafe { libc::renamex_np(first.as_ptr(), second.as_ptr(), libc::RENAME_SWAP) };
    if status == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// As the user would. Otherwise macOS takes the new version for a part of the old one.
fn open(app: &Path, arguments: &[&str]) -> Result<(), Failure> {
    let mut command = Command::new("/usr/bin/open");
    command.args(["-n", "-g"]);
    // A copy that is being tested stays one.
    if let Some(folder) = storage::test_folder() {
        command.arg("--env").arg(format!("TOM_HOME={}", folder.display()));
    }
    run(command.arg(app).arg("--args").args(arguments)).map(drop)
}

/// Returns what the program writes, or why it failed.
fn run(command: &mut Command) -> Result<String, Failure> {
    let output = command.output()?;
    if output.status.success() {
        // codesign writes to either of them.
        let all = [output.stdout, output.stderr].concat();
        return Ok(String::from_utf8_lossy(&all).into_owned());
    }
    Err(Failure(String::from_utf8_lossy(&output.stderr).trim().to_owned()))
}
