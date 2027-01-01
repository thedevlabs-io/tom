use std::collections::HashMap;
use std::fs;
use std::thread;

use tom_core::engine_process::EngineProcess;
use tom_core::file_download::{FileDownload, Wanted, missing_size};
use tom_core::helper_event::WindowRequest;
use tom_core::settings::Settings;
use tom_core::speech_model::{Engine, SpeechModel};
use tom_core::{Failure, Language};
use tom_system::desktop;

use crate::updates::{DownloadUpdate, Update, Updater, tell_waiting_app};

#[derive(Clone, Debug, PartialEq)]
pub enum ModelState {
    Missing,
    /// A download stopped, and can go on from there.
    Paused(f32),
    Downloading(f32),
    Checking,
    /// The model is used for the first time.
    Preparing,
    Ready,
    Failed(String),
}

/// Downloads, chooses and removes the models that understand speech.
pub struct Models {
    states: HashMap<&'static str, ModelState>,
    downloads: HashMap<&'static str, FileDownload>,
    updater: Updater,
}

impl Models {
    pub fn new(updater: Updater) -> Self {
        let states = SpeechModel::all().iter().map(|model| (model.id, state_on_disk(model))).collect();
        Self { states, downloads: HashMap::new(), updater }
    }

    /// The ones that this computer can run.
    pub fn of(language: Language) -> impl Iterator<Item = &'static SpeechModel> {
        let has_engine = EngineProcess::is_available();
        SpeechModel::of(language).filter(move |model| has_engine || model.engine == Engine::TinyAsr)
    }

    pub fn state(&self, model: &SpeechModel) -> &ModelState {
        self.states.get(model.id).unwrap_or(&ModelState::Missing)
    }

    /// Whether closing the window would stop something.
    pub fn is_busy(&self) -> bool {
        let is_working = |state: &ModelState| matches!(state, ModelState::Checking | ModelState::Preparing);
        !self.downloads.is_empty() || self.states.values().any(is_working)
    }

    pub fn has_model(&self) -> bool {
        self.states.values().any(|state| *state == ModelState::Ready)
    }

    pub fn remove(&mut self, model: &'static SpeechModel) {
        let state = match model.remove() {
            Ok(()) => ModelState::Missing,
            Err(failure) => ModelState::Failed(format!("Tom couldn’t remove it: {failure}")),
        };
        self.states.insert(model.id, state);
        tell_waiting_app(&WindowRequest::UseNewShortcuts);
    }

    // MARK: - Download

    pub fn download(&mut self, model: &'static SpeechModel) {
        if self.downloads.contains_key(model.id) {
            return;
        }
        if let Err(failure) = check_space(missing_size(&model.part(), model.download_size)) {
            return self.fail(model, failure);
        }
        self.states.insert(model.id, ModelState::Downloading(model.part_progress().unwrap_or(0.0)));
        let wanted = Wanted { source: model.source(), size: model.download_size, part: model.part() };
        let (progress, end) = (self.updater.clone(), self.updater.clone());
        // Every percent is enough. A big file reports many thousand times.
        let last = std::cell::Cell::new(-1.0);
        let on_progress = move |share: f32| {
            let percent = (share * 100.0).floor();
            if last.replace(percent) != percent {
                progress.send(Update::Download(model, DownloadUpdate::Progress(percent / 100.0)));
            }
        };
        let on_end = move |result| end.send(Update::Download(model, DownloadUpdate::Arrived(result)));
        self.downloads.insert(model.id, FileDownload::start(wanted, on_progress, on_end));
    }

    /// Also deletes what has arrived so far.
    pub fn cancel(&mut self, model: &'static SpeechModel) {
        match self.downloads.remove(model.id) {
            Some(download) => download.discard(),
            None => drop(fs::remove_file(model.part())),
        }
        self.states.insert(model.id, ModelState::Missing);
    }

    /// Returns the model once it is ready to use.
    pub fn handle(&mut self, model: &'static SpeechModel, update: DownloadUpdate) -> Option<&'static SpeechModel> {
        match update {
            DownloadUpdate::Progress(share) if self.downloads.contains_key(model.id) => {
                self.states.insert(model.id, ModelState::Downloading(share));
            }
            DownloadUpdate::Arrived(result) if self.downloads.remove(model.id).is_some() => match result {
                Ok(()) => self.install(model),
                Err(failure) => self.fail(model, failure),
            },
            // It was cancelled in the meantime.
            DownloadUpdate::Progress(_) | DownloadUpdate::Arrived(_) => {}
            DownloadUpdate::Preparing => {
                self.states.insert(model.id, ModelState::Preparing);
            }
            DownloadUpdate::Installed(Ok(())) => {
                self.states.insert(model.id, ModelState::Ready);
                return Some(model);
            }
            DownloadUpdate::Installed(Err(failure)) => self.fail(model, failure),
        }
        None
    }

    fn install(&mut self, model: &'static SpeechModel) {
        self.states.insert(model.id, ModelState::Checking);
        let updater = self.updater.clone();
        thread::spawn(move || {
            let result = model.install().and_then(|()| {
                if model.engine == Engine::Transcribe {
                    updater.send(Update::Download(model, DownloadUpdate::Preparing));
                    EngineProcess::prepare(model).inspect_err(|_| drop(model.remove()))?;
                }
                Ok(())
            });
            updater.send(Update::Download(model, DownloadUpdate::Installed(result)));
        });
    }

    fn fail(&mut self, model: &SpeechModel, failure: Failure) {
        self.states.insert(model.id, ModelState::Failed(failure.0));
    }
}

pub fn is_in_use(model: &SpeechModel, settings: &Settings) -> bool {
    settings.usable_model(model.language).is_some_and(|used| used.id == model.id)
}

fn state_on_disk(model: &SpeechModel) -> ModelState {
    if model.is_installed() {
        return ModelState::Ready;
    }
    model.part_progress().map_or(ModelState::Missing, ModelState::Paused)
}

/// Whether there is room for so many more bytes.
pub fn check_space(missing: u64) -> Result<(), Failure> {
    let folder = SpeechModel::create_folder()?;
    // A system that doesn't know how much is free will say so when the disk is full.
    let free = desktop::free_space(&folder).unwrap_or(u64::MAX);
    if free >= missing {
        return Ok(());
    }
    Err(Failure(format!("There isn’t enough space on this computer. Free up {} and try again.", size(missing - free))))
}

/// Rounded, such as 477 MB or 1.4 GB.
pub fn size(bytes: u64) -> String {
    let megabytes = bytes as f64 / 1_000_000.0;
    if megabytes < 1000.0 { format!("{megabytes:.0} MB") } else { format!("{:.1} GB", megabytes / 1000.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_short_sizes() {
        assert_eq!([33_400_935, 477_274_496, 1_404_711_296].map(size), ["33 MB", "477 MB", "1.4 GB"]);
    }

    #[test]
    fn follows_a_download() {
        let model = SpeechModel::with_id("tinyasr-en").unwrap();
        let (updater, _updates) = Updater::new(|| {});
        let mut models = Models::new(updater);
        models.states.insert(model.id, ModelState::Missing);
        // Without a download, late news about an old one changes nothing.
        assert_eq!(models.handle(model, DownloadUpdate::Progress(0.5)), None);
        assert_eq!(models.handle(model, DownloadUpdate::Arrived(Ok(()))), None);
        assert_eq!(models.state(model), &ModelState::Missing);
        models.handle(model, DownloadUpdate::Preparing);
        assert!(models.is_busy());
        assert_eq!(models.handle(model, DownloadUpdate::Installed(Ok(()))), Some(model));
        assert_eq!((models.state(model), models.is_busy()), (&ModelState::Ready, false));
        models.handle(model, DownloadUpdate::Installed(Err(Failure::new("No."))));
        assert_eq!(models.state(model), &ModelState::Failed("No.".into()));
    }
}
