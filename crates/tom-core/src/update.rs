//! Newer versions of Tom, which GitHub publishes.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::{env, fs};

use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::file_download::{self, Wanted};
use crate::speech_model::checksum;
use crate::storage;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const NEWEST_RELEASE: &str = "https://api.github.com/repos/thedevlabs-io/tom/releases/latest";

/// How a Tom that couldn't be updated is opened again. The reason follows, if there is one. The installer for Windows knows this too.
pub const UPDATE_FAILED: &str = "--update-failed=";

/// How far Tom is with an update. Its processes tell each other, and the window shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateStatus {
    /// Nobody has looked since Tom was opened.
    #[default]
    Unknown,
    Looking,
    /// There is nothing newer.
    Newest,
    /// The user has to install this version, because their system doesn't let Tom do it.
    Available(String),
    Downloading(String, u8),
    /// This version is here, and only needs a restart.
    Ready(String),
    Installing(String),
    /// As soon as Tom has ended, this version takes its place.
    Restarting(String),
    Failed(String),
}

impl UpdateStatus {
    pub fn line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_line(line: &str) -> Option<Self> {
        serde_json::from_str(line).ok()
    }

    /// The version that waits for the user.
    pub fn waiting_version(&self) -> Option<&str> {
        match self {
            Self::Available(version) | Self::Ready(version) => Some(version),
            _ => None,
        }
    }

    /// Whether a process is at work.
    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Looking | Self::Downloading(..) | Self::Installing(_) | Self::Restarting(_))
    }
}

/// What GitHub says about a version.
#[derive(Debug, Deserialize)]
pub struct Release {
    #[serde(rename = "tag_name")]
    tag: String,
    #[serde(rename = "assets")]
    files: Vec<ReleaseFile>,
}

#[derive(Debug, Deserialize)]
pub struct ReleaseFile {
    name: String,
    size: u64,
    #[serde(rename = "browser_download_url")]
    address: String,
    /// The kind of the checksum, a colon and the checksum.
    digest: Option<String>,
}

impl Release {
    pub fn newest() -> Result<Self, Failure> {
        // Only a copy that is being tested gets its updates from somebody else.
        let for_test = storage::test_folder().and_then(|_| env::var("TOM_RELEASES").ok());
        let text = file_download::text(for_test.as_deref().unwrap_or(NEWEST_RELEASE))?;
        serde_json::from_str(&text).map_err(|_| Failure::new("GitHub gave an answer that Tom doesn’t understand."))
    }

    /// The version, if it is newer than this one.
    pub fn newer_version(&self) -> Option<&str> {
        let version = self.tag.strip_prefix('v')?;
        (numbers(version)? > numbers(CURRENT_VERSION)?).then_some(version)
    }

    pub fn file(&self, name: &str) -> Result<&ReleaseFile, Failure> {
        let missing = || Failure(format!("{name} isn’t there yet. Please try again later."));
        self.files.iter().find(|file| file.name == name).ok_or_else(missing)
    }
}

impl ReleaseFile {
    /// Returns where the file is, once every byte is right. An earlier try goes on where it stopped.
    pub fn download(&self, on_progress: &impl Fn(f32)) -> Result<PathBuf, Failure> {
        let wanted = self.digest.as_deref().and_then(|digest| digest.strip_prefix("sha256:"));
        let wanted = wanted.ok_or_else(|| Failure(format!("GitHub doesn’t say how to check {}.", self.name)))?;
        let (file, part) = (folder().join(&self.name), folder().join(format!("{}.part", self.name)));
        if file.is_file() && checksum(&file)? == wanted {
            return Ok(file);
        }
        // What is there belongs to other versions.
        if !part.is_file() {
            delete_downloads();
        }
        storage::create_folder(&folder())?;
        let source = Wanted { source: self.address.clone(), size: self.size, part: part.clone() };
        file_download::download(&source, &AtomicBool::new(false), on_progress)?;
        if checksum(&part)? != wanted {
            // Continuing with a damaged file would never help.
            fs::remove_file(&part)?;
            return Err(Failure::new("The download was damaged. Please try again."));
        }
        fs::rename(&part, &file)?;
        Ok(file)
    }
}

/// A version only consists of three numbers.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let numbers: Option<Vec<u32>> = version.split('.').map(|number| number.parse().ok()).collect();
    numbers?.try_into().ok()
}

fn folder() -> PathBuf {
    storage::folder().join("Updates")
}

/// Nobody needs them any more after an update.
pub fn delete_downloads() {
    drop(fs::remove_dir_all(folder()));
}

/// Where the user reads what is new, and finds the files.
pub fn page(version: &str) -> String {
    format!("https://github.com/thedevlabs-io/tom/releases/tag/v{version}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        let file = r#"{"name":"Tom-9.0.0.dmg","size":5,"browser_download_url":"http://127.0.0.1:1/","digest":null}"#;
        serde_json::from_str(&format!(r#"{{"tag_name":"{tag}","draft":false,"assets":[{file}]}}"#)).unwrap()
    }

    #[test]
    fn notices_only_newer_versions() {
        assert_eq!(release("v999.0.0").newer_version(), Some("999.0.0"));
        let [major, minor, patch] = numbers(CURRENT_VERSION).unwrap();
        // Ten comes after nine, although its first digit is smaller.
        let newer = format!("v{major}.{}.0", minor * 10 + 10);
        assert!(release(&newer).newer_version().is_some());
        for other in [&format!("v{major}.{minor}.{patch}"), "v0.0.1", "v999.0.0-beta", "v999", "nightly", "999.0.0"] {
            assert_eq!(release(other).newer_version(), None, "{other}");
        }
    }

    #[test]
    fn takes_only_what_it_can_check() {
        let release = release("v9.0.0");
        assert!(release.file("Tom-9.0.0.exe").is_err());
        let unchecked = release.file("Tom-9.0.0.dmg").unwrap().download(&|_| {});
        assert!(unchecked.unwrap_err().0.contains("how to check"));
    }

    #[test]
    fn passes_every_status_on() {
        let version = || "1.2.3".to_owned();
        for status in [
            UpdateStatus::Unknown,
            UpdateStatus::Downloading(version(), 40),
            UpdateStatus::Ready(version()),
            UpdateStatus::Failed("No “network”.\nTry again.".into()),
        ] {
            let line = status.line();
            assert!(!line.contains('\n'));
            assert_eq!(UpdateStatus::from_line(&line), Some(status));
        }
        assert_eq!(UpdateStatus::from_line("{"), None);
        assert_eq!(UpdateStatus::Ready(version()).waiting_version(), Some("1.2.3"));
    }
}
