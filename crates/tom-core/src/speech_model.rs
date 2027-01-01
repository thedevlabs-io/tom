use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};

use crate::failure::Failure;
use crate::language::Language;
use crate::storage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    TinyAsr,
    /// Bigger models, which run in a process of their own.
    Transcribe,
}

/// A file that lets Tom understand a language. It is downloaded once and then stays on the computer.
#[derive(Debug, PartialEq)]
pub struct SpeechModel {
    pub id: &'static str,
    pub name: &'static str,
    pub language: Language,
    pub engine: Engine,
    /// Bytes to download.
    pub download_size: u64,
    /// What it is best at, for the ones that are worth choosing.
    pub suggestion: Option<&'static str>,
    /// What the user should know before they choose it.
    pub drawback: Option<&'static str>,
    /// How many of 100 words it got wrong in our test.
    pub mistakes: u8,
    /// How far off the start of a word usually was in our test, in milliseconds.
    pub time_error: u16,
    /// In gigabytes, while the user speaks. The bigger models also need their whole file in memory.
    pub memory: f32,
    /// Where its publisher keeps it, fixed to one version.
    address: &'static str,
    checksum: &'static str,
}

impl SpeechModel {
    pub fn all() -> &'static [Self] {
        &MODELS
    }

    /// The first one is the one that Tom starts with.
    pub fn of(language: Language) -> impl Iterator<Item = &'static Self> {
        MODELS.iter().filter(move |model| model.language == language)
    }

    pub fn with_id(id: &str) -> Option<&'static Self> {
        MODELS.iter().find(|model| model.id == id)
    }

    pub fn source(&self) -> String {
        format!("https://huggingface.co/{}", self.address)
    }

    pub fn file(&self) -> PathBuf {
        folder().join(self.download_name().trim_end_matches(".gz"))
    }

    pub fn is_installed(&self) -> bool {
        self.file().is_file()
    }

    /// What has arrived of a download that isn't complete yet.
    pub fn part(&self) -> PathBuf {
        folder().join(format!("{}.part", self.download_name()))
    }

    /// From 0 to 1, or nothing without a download to continue.
    pub fn part_progress(&self) -> Option<f32> {
        let size = fs::metadata(self.part()).ok()?.len();
        (size > 0).then(|| (size as f64 / self.download_size as f64).min(1.0) as f32)
    }

    fn download_name(&self) -> &'static str {
        self.address.rsplit('/').next().unwrap_or(self.address)
    }

    pub fn create_folder() -> Result<PathBuf, Failure> {
        storage::create_folder(&storage::folder())?;
        storage::create_folder(&folder())?;
        Ok(folder())
    }

    /// Puts the complete download in place, once it is certain that every byte is right. Until then the download stays
    /// where it is, so that it isn't lost if Tom is closed meanwhile.
    pub fn install(&self) -> Result<(), Failure> {
        let (part, file) = (self.part(), self.file());
        let ready = if self.download_name().ends_with(".gz") { file.with_extension("new") } else { part.clone() };
        let checked = unpack(&part, &ready).and_then(|()| {
            let is_right = checksum(&ready)? == self.checksum;
            if is_right { Ok(()) } else { Err(Failure::new("The download was damaged. Please try again.")) }
        });
        // Continuing with a damaged file would never help.
        let installed =
            checked.inspect_err(|_| drop(fs::remove_file(&part))).and_then(|()| Ok(fs::rename(&ready, &file)?));
        for leftover in [&ready, &part] {
            if leftover != &part || installed.is_ok() {
                drop(fs::remove_file(leftover));
            }
        }
        installed
    }

    pub fn remove(&self) -> Result<(), Failure> {
        Ok(fs::remove_file(self.file())?)
    }
}

pub(crate) fn folder() -> PathBuf {
    storage::folder().join("Models")
}

fn unpack(part: &Path, ready: &Path) -> Result<(), Failure> {
    if part == ready {
        return Ok(());
    }
    let mut packed = GzDecoder::new(BufReader::new(File::open(part)?));
    let mut unpacked = BufWriter::new(File::create(ready)?);
    let result = io::copy(&mut packed, &mut unpacked).and_then(|_| unpacked.flush());
    result.map_err(|_| {
        Failure::new("Tom couldn’t unpack the download. Check that there is some free space, and try again.")
    })
}

pub(crate) fn checksum(file: &Path) -> Result<String, Failure> {
    let mut file = File::open(file)?;
    let mut hash = Sha256::new();
    let mut part = vec![0; 1 << 20];
    loop {
        let length = file.read(&mut part)?;
        if length == 0 {
            return Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect());
        }
        hash.update(&part[..length]);
    }
}

macro_rules! tinyasr {
    ($file:literal) => {
        concat!("TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/", $file)
    };
}

/// The mistakes come from 104 dictations of 45 seconds, joined from FLEURS recordings, and the memory from an M4 Pro. The errors
/// of the times come from 12 of these recordings, and for Tamil from 14 others and 21 videos in Tanglish, compared with a forced
/// alignment.
static MODELS: [SpeechModel; 7] = [
    SpeechModel {
        id: "tinyasr-en",
        name: "TinyASR",
        language: Language::English,
        engine: Engine::TinyAsr,
        download_size: 33_400_935,
        suggestion: Some("Lightest"),
        drawback: None,
        mistakes: 9,
        time_error: 60,
        memory: 0.1,
        address: tinyasr!("en-ru-uk.tzf.gz"),
        checksum: "78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69",
    },
    SpeechModel {
        id: "cohere-2-nano",
        name: "Cohere Transcribe 2 Nano",
        language: Language::English,
        engine: Engine::Transcribe,
        download_size: 385_788_960,
        suggestion: Some("Best balance"),
        drawback: None,
        mistakes: 6,
        time_error: 30,
        memory: 0.6,
        address: "handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/e964315c3683c5c767418452ccce0819f455ac11/cohere-transcribe-2.0-nano-Q5_K_M.gguf",
        checksum: "b4777c482d026ef4f9b9df26692e41abf0a214cf4324ebbee86756e97c16286f",
    },
    SpeechModel {
        id: "cohere-2",
        name: "Cohere Transcribe 2",
        language: Language::English,
        engine: Engine::Transcribe,
        download_size: 1_404_711_296,
        suggestion: Some("Most accurate"),
        drawback: None,
        mistakes: 5,
        time_error: 30,
        memory: 1.7,
        address: "handy-computer/cohere-transcribe-2.0-gguf/resolve/c5ee570b152bafdede71a08da15a10526d889209/cohere-transcribe-2.0-Q4_K_M.gguf",
        checksum: "27ce7f9d9a69bf00353e8d69a17a4a79f070fad993a3e836ab76514589da8890",
    },
    SpeechModel {
        id: "parakeet-unified",
        name: "Parakeet Unified",
        language: Language::English,
        engine: Engine::Transcribe,
        download_size: 477_274_496,
        suggestion: None,
        drawback: None,
        mistakes: 7,
        time_error: 270,
        memory: 0.7,
        address: "handy-computer/parakeet-unified-en-0.6b-gguf/resolve/843b1b175ace04f5a89d379c79e2518c0d065b25/parakeet-unified-en-0.6b-Q4_K_M.gguf",
        checksum: "a8bf3de2b393bd14ead5a858c3748d5e3b07a20fdeabdd3b498fba4f463fa929",
    },
    SpeechModel {
        id: "parakeet-3",
        name: "Parakeet v3",
        language: Language::English,
        engine: Engine::Transcribe,
        download_size: 485_425_504,
        suggestion: None,
        drawback: Some("Sometimes writes a short answer in another language."),
        mistakes: 7,
        time_error: 60,
        memory: 0.8,
        address: "handy-computer/parakeet-tdt-0.6b-v3-gguf/resolve/d8d8c32cb2017c57e5307767343e97870f8a7f53/parakeet-tdt-0.6b-v3-Q4_K_M.gguf",
        checksum: "b68557be1e3c40207fd7c4bd9d63f1d3316b963f15325bfb0cc16a8bb0ffd181",
    },
    SpeechModel {
        id: "whisper-turbo",
        name: "Whisper Large v3 Turbo",
        language: Language::English,
        engine: Engine::Transcribe,
        download_size: 619_628_096,
        suggestion: Some("Best with vocabulary"),
        drawback: Some("Slower than the others."),
        mistakes: 6,
        time_error: 140,
        memory: 0.9,
        address: "handy-computer/whisper-large-v3-turbo-gguf/resolve/18ada752005f5fddef499256f9a458d0b37a203a/whisper-large-v3-turbo-Q5_K_M.gguf",
        checksum: "06fc9923c09fb3ae878ea12c34d1be3ed18fad039ab14b4b045c7b6c40af56b2",
    },
    SpeechModel {
        id: "tinyasr-ta",
        name: "TinyASR",
        language: Language::Tanglish,
        engine: Engine::TinyAsr,
        download_size: 38_749_394,
        suggestion: None,
        drawback: None,
        mistakes: 26,
        time_error: 60,
        memory: 0.1,
        address: tinyasr!("ta-te-kn-ml.tzf.gz"),
        checksum: "f00f25e36f8c93b2fa5dc013551082da6084efc23154eab9f60aaf35500659e4",
    },
];

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn offers_every_model_once() {
        let count = MODELS.len();
        assert_eq!(MODELS.iter().map(|model| model.id).collect::<HashSet<_>>().len(), count);
        assert_eq!(MODELS.iter().map(SpeechModel::file).collect::<HashSet<_>>().len(), count);
        for language in Language::ALL {
            assert_eq!(SpeechModel::of(language).next().map(|model| model.engine), Some(Engine::TinyAsr));
        }
    }

    /// A fixed version and a checksum, so that nobody can exchange the file.
    #[test]
    fn fixes_every_file() {
        for model in &MODELS {
            assert!(model.checksum.len() == 64 && model.checksum.chars().all(|digit| digit.is_ascii_hexdigit()));
            let version = model.address.split("/resolve/").nth(1).and_then(|rest| rest.split('/').next()).unwrap();
            assert!(version.len() == 40 && version.chars().all(|digit| digit.is_ascii_hexdigit()));
        }
    }
}
