//! What the waiting app knows about newer versions. The work is done in another process, see `update_process.rs`.

use std::time::Duration;

use tom_core::clock::ContinuousInstant;
use tom_core::update::UpdateStatus;

use crate::helper_process::HelperProcess;

const TIME_BETWEEN_LOOKS: Duration = Duration::from_hours(24);

/// How the new version is started, so that its window only opens if the user was waiting for it.
pub const AFTER_UPDATE: &str = "--after-update";
pub const AFTER_UPDATE_WITH_WINDOW: &str = "--after-update-with-window";
/// What the process hears if the new version must not start any more.
pub const STOP: &str = "stop";

#[derive(Default)]
pub struct Updater {
    status: UpdateStatus,
    process: Option<HelperProcess>,
    /// When GitHub last gave an answer.
    last_answer: Option<ContinuousInstant>,
    /// The version that the user has already heard of.
    known_version: Option<String>,
}

impl Updater {
    pub fn status(&self) -> &UpdateStatus {
        &self.status
    }

    /// Without the network, it is due again the next time that somebody asks.
    pub fn is_due(&self) -> bool {
        self.last_answer.is_none_or(|answer| answer.elapsed() >= TIME_BETWEEN_LOOKS)
    }

    /// A version that the user has to install, and hasn't heard of yet.
    pub fn take_news(&mut self) -> Option<String> {
        let UpdateStatus::Available(version) = &self.status else { return None };
        let is_news = self.known_version.as_ref() != Some(version);
        self.known_version = Some(version.clone());
        is_news.then(|| version.clone())
    }

    /// Looks for a newer version and downloads it. Calls back from another thread with every line of news.
    pub fn look(&mut self, on_line: impl Fn(Option<String>) + Send + 'static) {
        self.start(&["--update"], on_line);
    }

    pub fn install(&mut self, opens_window: bool, on_line: impl Fn(Option<String>) + Send + 'static) {
        let argument = if opens_window { AFTER_UPDATE_WITH_WINDOW } else { AFTER_UPDATE };
        self.start(&["--install-update", argument], on_line);
    }

    fn start(&mut self, arguments: &[&str], on_line: impl Fn(Option<String>) + Send + 'static) {
        if self.process.is_some() {
            return;
        }
        match HelperProcess::start(arguments, on_line) {
            Ok(process) => self.process = Some(process),
            Err(error) => self.status = UpdateStatus::Failed(format!("Tom couldn’t look for an update: {error}")),
        }
    }

    /// When the user quits Tom, no other version starts.
    pub fn stop(&mut self) {
        if let Some(process) = &mut self.process {
            process.send(STOP);
        }
    }

    /// Takes a line of the process, or nothing when it has ended.
    pub fn hear(&mut self, line: Option<&str>) {
        if line.is_none() {
            self.process = None;
            if self.status.is_busy() {
                self.status = UpdateStatus::Failed("The update stopped unexpectedly. Please try again.".into());
            }
        }
        let Some(status) = line.and_then(UpdateStatus::from_line) else { return };
        if matches!(status, UpdateStatus::Newest | UpdateStatus::Available(_) | UpdateStatus::Ready(_)) {
            self.last_answer = Some(ContinuousInstant::now());
        }
        self.status = status;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_an_update_that_breaks_off() {
        let mut updater = Updater::default();
        let downloading = UpdateStatus::Downloading("9.0.0".into(), 40);
        updater.hear(Some(&downloading.line()));
        updater.hear(Some("something else"));
        assert_eq!(updater.status(), &downloading);
        updater.hear(None);
        assert!(matches!(updater.status(), UpdateStatus::Failed(_)));
        let ready = UpdateStatus::Ready("9.0.0".into());
        updater.hear(Some(&ready.line()));
        updater.hear(None);
        assert_eq!(updater.status(), &ready);
    }

    #[test]
    fn looks_again_until_there_was_an_answer() {
        let mut updater = Updater::default();
        for (status, is_due) in [(UpdateStatus::Failed("No network.".into()), true), (UpdateStatus::Newest, false)] {
            updater.hear(Some(&status.line()));
            assert_eq!(updater.is_due(), is_due);
        }
    }

    #[test]
    fn tells_the_user_once_about_a_version() {
        let mut updater = Updater::default();
        let mut news = |status: UpdateStatus| {
            updater.hear(Some(&status.line()));
            updater.take_news()
        };
        assert_eq!(news(UpdateStatus::Available("9.0.0".into())).as_deref(), Some("9.0.0"));
        assert_eq!(news(UpdateStatus::Looking), None);
        assert_eq!(news(UpdateStatus::Available("9.0.0".into())), None);
        assert_eq!(news(UpdateStatus::Available("9.1.0".into())).as_deref(), Some("9.1.0"));
    }
}
