//! The voice that reads the messages of agents: Phonon 31M by Gradium. Nobody gets it who doesn't want it.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::failure::Failure;
use crate::file_download::{self, Wanted};
use crate::speech_model::{self, SpeechModel};

/// Where its publisher keeps it, fixed to one version.
const SOURCE: &str = "https://huggingface.co/gradium/phonon-31m-en/resolve/92741c5b07d085ff840e26fea8ce43110b87852f";
/// All files together, in bytes.
pub const DOWNLOAD_SIZE: u64 = 65_051_089;

struct VoiceFile {
    name: &'static str,
    size: u64,
    checksum: &'static str,
}

static FILES: [VoiceFile; 4] = [
    VoiceFile {
        name: "config.json",
        size: 4_634,
        checksum: "b5d0f88353638370d94035b7d73d7d6577c0554d78f8d7ecfd40490aae39ae85",
    },
    VoiceFile {
        name: "tokenizer.json",
        size: 277_967,
        checksum: "691a00068fa7b989f2f3e5ae5daa2d1a5bb319f2d5360deafcfb19a8bb6e7936",
    },
    VoiceFile {
        name: "default-voice.safetensors",
        size: 256_136,
        checksum: "dc537478eaadc1a5257fcda2e3501ab81e14c111a5d95a5838f350db2afd0f1a",
    },
    VoiceFile {
        name: "model.q8.gguf",
        size: 64_512_352,
        checksum: "a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae",
    },
];

/// A folder of its own, beside the models that understand speech.
#[derive(Clone)]
pub struct VoiceFiles {
    folder: PathBuf,
}

impl VoiceFiles {
    pub fn standard() -> Self {
        Self::new(speech_model::folder().join("Phonon"))
    }

    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    pub fn config(&self) -> PathBuf {
        self.folder.join(FILES[0].name)
    }

    pub fn tokenizer(&self) -> PathBuf {
        self.folder.join(FILES[1].name)
    }

    /// How the voice sounds.
    pub fn speaker(&self) -> PathBuf {
        self.folder.join(FILES[2].name)
    }

    pub fn model(&self) -> PathBuf {
        self.folder.join(FILES[3].name)
    }

    pub fn are_complete(&self) -> bool {
        FILES.iter().all(|file| self.folder.join(file.name).is_file())
    }

    /// Whether there is anything to remove, such as what has arrived of a download.
    pub fn exist(&self) -> bool {
        self.folder.exists()
    }

    /// Returns once everything is there and checked. After a failure, the next time goes on from there.
    pub fn download(&self, is_stopped: &AtomicBool, on_progress: &impl Fn(f32)) -> Result<(), Failure> {
        SpeechModel::create_folder()?;
        fs::create_dir_all(&self.folder)?;
        let mut received = 0;
        for file in &FILES {
            let before = received as f32;
            received += file.size;
            if self.folder.join(file.name).is_file() {
                continue;
            }
            // Another download may have begun since, and has parts of the same name.
            if is_stopped.load(Ordering::SeqCst) {
                return Err(Failure::new("The download was stopped."));
            }
            let part = self.folder.join(format!("{}.part", file.name));
            let wanted = Wanted { source: format!("{SOURCE}/{}", file.name), size: file.size, part: part.clone() };
            let share_of_all = |share: f32| on_progress((before + share * file.size as f32) / DOWNLOAD_SIZE as f32);
            file_download::download(&wanted, is_stopped, &share_of_all)?;
            if speech_model::checksum(&part)? != file.checksum {
                // Continuing with a damaged file would never help.
                fs::remove_file(&part)?;
                return Err(Failure::new("The download was damaged. Please try again."));
            }
            fs::rename(&part, self.folder.join(file.name))?;
        }
        Ok(())
    }

    /// Also takes what has arrived of a download.
    pub fn remove(&self) -> Result<(), Failure> {
        Ok(fs::remove_dir_all(&self.folder)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TemporaryFolder;

    #[test]
    fn says_how_big_the_download_is() {
        assert_eq!(FILES.iter().map(|file| file.size).sum::<u64>(), DOWNLOAD_SIZE);
    }

    #[test]
    fn needs_every_file() {
        let folder = TemporaryFolder::new();
        let files = VoiceFiles::new(folder.join("Phonon"));
        fs::create_dir(folder.join("Phonon")).unwrap();
        for file in [files.config(), files.tokenizer(), files.speaker(), files.model()] {
            assert!(!files.are_complete());
            fs::write(file, "").unwrap();
        }
        assert!(files.are_complete());
        files.remove().unwrap();
        assert!(!files.are_complete() && !folder.join("Phonon").exists());
    }
}
