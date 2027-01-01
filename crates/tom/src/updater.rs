//! What the waiting app knows about newer versions. The work is done in another process, see `update_process.rs`.

use std::collections::HashSet;
use std::time::Duration;

use tom_core::clock::ContinuousInstant;
use tom_core::update::{UPDATE_FAILED, UpdateStatus};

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
    /// What the user has already heard, and about which version.
    heard: HashSet<(String, String)>,
    /// The version whose download has broken off before.
    interrupted_version: Option<String>,
    /// What the user hasn't heard of yet.
    news: Option<String>,
    /// Whether the user has asked for the new version. Otherwise it only starts if nobody notices.
    is_wanted: bool,
}

impl Updater {
    /// A Tom that couldn't be updated is opened again with the reason. It then waits a day, because the same could happen again.
    pub fn new(arguments: impl IntoIterator<Item = String>) -> Self {
        let reason = arguments.into_iter().find_map(|argument| Some(argument.strip_prefix(UPDATE_FAILED)?.to_owned()));
        let Some(reason) = reason else { return Self::default() };
        let reason = if reason.is_empty() { "Please try again, or install it yourself." } else { &reason };
        let problem = format!("Tom couldn’t install the new version. {reason}");
        let (last_answer, news) = (Some(ContinuousInstant::now()), Some(problem.clone()));
        Self { status: UpdateStatus::Failed(problem), last_answer, news, ..Self::default() }
    }

    pub fn status(&self) -> &UpdateStatus {
        &self.status
    }

    /// Without the network, it is due again the next time that somebody asks.
    pub fn is_due(&self) -> bool {
        self.last_answer.is_none_or(|answer| answer.elapsed() >= TIME_BETWEEN_LOOKS)
    }

    pub fn is_wanted(&self) -> bool {
        self.is_wanted
    }

    pub fn take_news(&mut self) -> Option<String> {
        self.news.take()
    }

    /// Looks for a newer version and downloads it. Calls back from another thread with every line of news.
    pub fn look(&mut self, on_line: impl Fn(Option<String>) + Send + 'static) {
        self.start(&["--update"], false, on_line);
    }

    pub fn install(&mut self, is_wanted: bool, on_line: impl Fn(Option<String>) + Send + 'static) {
        let argument = if is_wanted { AFTER_UPDATE_WITH_WINDOW } else { AFTER_UPDATE };
        self.start(&["--install-update", argument], is_wanted, on_line);
    }

    fn start(&mut self, arguments: &[&str], is_wanted: bool, on_line: impl Fn(Option<String>) + Send + 'static) {
        if self.process.is_some() {
            return;
        }
        self.is_wanted = is_wanted;
        match HelperProcess::start(arguments, on_line) {
            Ok(process) => self.process = Some(process),
            Err(error) => self.learn(UpdateStatus::Failed(format!("Tom couldn’t look for an update: {error}"))),
        }
    }

    /// The new version must not start now, because the user quits Tom or has begun to use it. It can still do that later.
    pub fn stop(&mut self) {
        if let Some(process) = &mut self.process {
            process.send(STOP);
        }
        if let UpdateStatus::Restarting(version) = &self.status {
            self.status = UpdateStatus::Ready(version.clone());
        }
    }

    /// Takes a line of the process, or nothing when it has ended.
    pub fn hear(&mut self, line: Option<&str>) {
        if line.is_none() {
            self.process = None;
            if self.status.is_busy() {
                self.learn(UpdateStatus::Failed("The update stopped unexpectedly. Please try again.".into()));
            }
        }
        let Some(status) = line.and_then(UpdateStatus::from_line) else { return };
        if matches!(status, UpdateStatus::Newest | UpdateStatus::Available(_) | UpdateStatus::Ready(_)) {
            self.last_answer = Some(ContinuousInstant::now());
        }
        self.learn(status);
    }

    fn learn(&mut self, status: UpdateStatus) {
        // A laptop that has just woken up has no network yet, and should try again soon.
        if let (UpdateStatus::Looking, UpdateStatus::Failed(_)) = (&self.status, &status) {
            self.last_answer = None;
        }
        let news = match (&self.status, &status) {
            (_, UpdateStatus::Available(version)) => Some((version.clone(), format!("Tom {version} is out."))),
            // Without a word, somebody would stay on an old version for ever.
            (UpdateStatus::Installing(version), UpdateStatus::Failed(problem)) => {
                Some((version.clone(), problem.clone()))
            }
            // A connection can break off. But if that happens again, it may never work.
            (UpdateStatus::Downloading(version, _), UpdateStatus::Failed(problem)) => {
                let interrupted = self.interrupted_version.replace(version.clone());
                (interrupted.as_ref() == Some(version)).then(|| (version.clone(), problem.clone()))
            }
            _ => None,
        };
        match (&status, news) {
            (UpdateStatus::Failed(problem), _) if self.is_wanted => self.news = Some(problem.clone()),
            (_, Some(news)) if self.heard.insert(news.clone()) => self.news = Some(news.1),
            _ => {}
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
    fn looks_again_soon_after_a_moment_without_the_network() {
        let mut updater = Updater::default();
        let (ready, failed) = (UpdateStatus::Ready("9.0.0".into()), UpdateStatus::Failed("No network.".into()));
        for status in [ready, UpdateStatus::Looking, failed] {
            updater.hear(Some(&status.line()));
        }
        assert!(updater.is_due());
    }

    #[test]
    fn tells_the_user_once_about_a_version() {
        let mut updater = Updater::default();
        let mut news = |status: UpdateStatus| {
            updater.hear(Some(&status.line()));
            updater.take_news()
        };
        assert_eq!(news(UpdateStatus::Available("9.0.0".into())).as_deref(), Some("Tom 9.0.0 is out."));
        assert_eq!(news(UpdateStatus::Looking), None);
        assert_eq!(news(UpdateStatus::Available("9.0.0".into())), None);
        assert_eq!(news(UpdateStatus::Available("9.1.0".into())).as_deref(), Some("Tom 9.1.0 is out."));
    }

    #[test]
    fn says_once_why_there_is_no_update() {
        let (installing, failed) = (UpdateStatus::Installing("9.0.0".into()), UpdateStatus::Failed("No room.".into()));
        let mut updater = Updater::default();
        let hear = |updater: &mut Updater, statuses: [&UpdateStatus; 2]| {
            for status in statuses {
                updater.hear(Some(&status.line()));
            }
            updater.take_news()
        };
        // Without the network, it tries again later.
        assert_eq!(hear(&mut updater, [&UpdateStatus::Looking, &failed]), None);
        let (downloading, broken_off) =
            (UpdateStatus::Downloading("9.0.0".into(), 40), UpdateStatus::Failed("Gone.".into()));
        assert_eq!(hear(&mut updater, [&downloading, &broken_off]), None);
        assert_eq!(hear(&mut updater, [&downloading, &broken_off]).as_deref(), Some("Gone."));
        assert_eq!(hear(&mut updater, [&downloading, &broken_off]), None);
        assert_eq!(hear(&mut updater, [&installing, &failed]).as_deref(), Some("No room."));
        assert_eq!(hear(&mut updater, [&installing, &failed]), None);
        // Now the user asks for it.
        updater.is_wanted = true;
        assert_eq!(hear(&mut updater, [&installing, &failed]).as_deref(), Some("No room."));
    }

    #[test]
    fn comes_back_with_the_reason_and_waits() {
        let reopened = |argument: &str| Updater::new(["Tom", AFTER_UPDATE, argument].map(str::to_owned));
        let mut updater = reopened("--update-failed=No room.");
        assert!(!updater.is_due());
        assert!(updater.take_news().unwrap().ends_with("version. No room."));
        assert_eq!(updater.take_news(), None);
        assert!(reopened("--update-failed=").take_news().unwrap().ends_with("or install it yourself."));
        assert!(reopened("").is_due());
    }

    #[test]
    fn can_start_a_version_later() {
        let mut updater = Updater::default();
        updater.hear(Some(&UpdateStatus::Restarting("9.0.0".into()).line()));
        updater.stop();
        updater.hear(None);
        assert_eq!(updater.status(), &UpdateStatus::Ready("9.0.0".into()));
    }
}
