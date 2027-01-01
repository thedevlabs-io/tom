//! Exchanges Tom.app for a newer version.

use std::ffi::{CString, OsStr};
use std::fs::{self, File};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use tom_core::process::own_program;
use tom_core::update::UPDATE_FAILED;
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
        delete_leftovers(app);
        // On the same disk, or they can't be exchanged in one step.
        let replacement = Self { app: app.to_owned(), new: app.with_extension(format!("{version}.update")) };
        let result = replacement.copy_from(image).and_then(|complaint| replacement.check(version, &complaint));
        result.inspect_err(|_| drop(fs::remove_dir_all(&replacement.new)))?;
        Ok(replacement)
    }

    pub fn discard(self) -> Result<(), Failure> {
        Ok(fs::remove_dir_all(self.new)?)
    }

    /// To be called once the old version has ended. If macOS doesn't open the new one, the old one comes back and says why.
    pub fn start(self, arguments: &[&str]) -> Result<(), Failure> {
        let result = exchange(&self.new, &self.app)
            .map_err(Into::into)
            .and_then(|()| open(&self.app, arguments).inspect_err(|_| drop(exchange(&self.new, &self.app))));
        if let Err(failure) = &result {
            open(&self.app, &[arguments, &[&format!("{UPDATE_FAILED}{failure}")]].concat())?;
        }
        drop(fs::remove_dir_all(&self.new));
        result
    }

    fn copy_from(&self, image: &Path) -> Result<String, Failure> {
        let folder = image.with_extension("mounted");
        storage::create_folder(&folder)?;
        let options = ["attach", "-quiet", "-nobrowse", "-readonly", "-mountpoint"];
        run(Command::new("/usr/bin/hdiutil").args(options).arg(&folder).arg(image))
            .map_err(|_| Failure::new("Tom couldn’t open its download. Please install the new version yourself."))?;
        let copied = run(Command::new("/usr/bin/ditto").arg(folder.join("Tom.app")).arg(&self.new));
        drop(run(Command::new("/usr/bin/hdiutil").args(["detach", "-quiet", "-force"]).arg(&folder)));
        // When the disk is full, ditto complains, and still ends as if nothing was wrong. Other complaints mean nothing. The signature
        // says whether the copy is complete.
        Ok(copied.unwrap_or_else(|Failure(complaint)| complaint))
    }

    fn incomplete(&self, complaint: &str) -> Option<Failure> {
        let reason = complaint.lines().next()?.rsplit(": ").next()?;
        let place = self.app.parent().unwrap_or(&self.app).display();
        Some(Failure(format!("Tom couldn’t copy the new version into {place}: {reason}. Please install it yourself.")))
    }

    /// macOS ties the permissions to the signature, and nobody else has the certificate. So a file that somebody has exchanged on
    /// its way isn't installed.
    fn check(&self, version: &str, complaint: &str) -> Result<(), Failure> {
        let own = run(Command::new("/usr/bin/codesign").args(["--display", "--requirements", "-"]).arg(&self.app))?;
        let signer = own.lines().find_map(|line| line.strip_prefix("designated => "));
        let signer = signer.ok_or_else(|| Failure::new("This copy of Tom isn’t signed, so it can’t be updated."))?;
        let options = ["--verify", "--strict", "--deep", "--test-requirement"];
        let foreign =
            || Failure::new("The new version wasn’t signed by the makers of this one, so Tom didn’t install it.");
        run(Command::new("/usr/bin/codesign").args(options).arg(format!("={signer}")).arg(&self.new))
            .map_err(|_| self.incomplete(complaint).unwrap_or_else(foreign))?;
        let found = self.about("CFBundleShortVersionString")?;
        if found != version {
            return Err(Failure(format!("The new version says that it is {found}, so Tom didn’t install it.")));
        }
        // macOS wouldn't open it, and then Tom would have closed for nothing.
        let needed = self.about("LSMinimumSystemVersion").unwrap_or_default();
        let system = run(Command::new("/usr/bin/sw_vers").arg("-productVersion"))?;
        if numbers(&needed) > numbers(&system) {
            return Err(Failure(format!("Tom {version} needs macOS {needed} or later.")));
        }
        Ok(())
    }

    /// What the new version says about itself.
    fn about(&self, key: &str) -> Result<String, Failure> {
        let file = self.new.join("Contents/Info.plist");
        let value = run(Command::new("/usr/bin/plutil").args(["-extract", key, "raw"]).arg(file))?;
        Ok(value.lines().next().unwrap_or_default().to_owned())
    }
}

/// What earlier updates have left behind. A version that somebody else on this Mac has installed can't be deleted, so each one has
/// a name of its own, or it would be in the way for ever.
fn delete_leftovers(app: &Path) {
    let (Some(place), Some(name)) = (app.parent(), app.file_stem()) else { return };
    for entry in fs::read_dir(place).into_iter().flatten().flatten() {
        let other = entry.file_name().to_string_lossy().into_owned();
        if other.starts_with(&format!("{}.", name.display())) && other.ends_with(".update") {
            drop(fs::remove_dir_all(entry.path()));
        }
    }
}

/// macOS 28.0 is enough for an app that needs 28.0.0.
fn numbers(version: &str) -> [u32; 3] {
    let mut numbers = version.lines().next().unwrap_or_default().split('.').map_while(|number| number.parse().ok());
    std::array::from_fn(|_| numbers.next().unwrap_or_default())
}

/// In one step, so that there is always an app in this place. Only disks with an older format need more.
fn exchange(new: &Path, app: &Path) -> io::Result<()> {
    let [first, second] = [new, app].map(|path| CString::new(path.as_os_str().as_bytes()));
    let (first, second) = (first?, second?);
    // SAFETY: both are C strings that live during the call.
    if unsafe { libc::renamex_np(first.as_ptr(), second.as_ptr(), libc::RENAME_SWAP) } == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() != Some(libc::ENOTSUP) {
        return Err(error);
    }
    let aside = app.with_extension("old.update");
    fs::rename(app, &aside)?;
    fs::rename(new, app).inspect_err(|_| drop(fs::rename(&aside, app)))?;
    fs::rename(aside, new)
}

/// As the user would. Otherwise macOS takes the new version for a part of the old one.
fn open(app: &Path, arguments: &[&str]) -> Result<(), Failure> {
    // macOS remembers what it thinks of an app until its date changes. Otherwise it would also refuse the one that comes back.
    drop(File::open(app).and_then(|folder| folder.set_modified(SystemTime::now())));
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

#[cfg(test)]
mod tests {
    #[test]
    fn compares_versions_of_any_length() {
        for (needed, system, is_refused) in [
            ("28.0.0", "28.0\n", false),
            ("28.0", "28.0", false),
            ("28", "28.1", false),
            ("28.0.1", "28.0", true),
            ("99.0", "27.3.1", true),
            ("", "27.3.1", false),
        ] {
            assert_eq!(super::numbers(needed) > super::numbers(system), is_refused, "{needed} {system}");
        }
    }
}
