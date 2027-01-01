//! What happens outside the window: on other threads, and in the waiting app that opened it.

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use std::{fs, thread};

use tom_core::Failure;
use tom_core::helper_event::{Message, WindowRequest, WindowUpdate};
use tom_core::process::own_program;
use tom_core::speech_model::SpeechModel;
use tom_system::desktop;
use tom_system::permissions::Permissions;
use tom_system::shortcuts::{KeyWatcher, key_watcher};

/// How often the window looks for something new from the agents.
const TIME_BETWEEN_LOOKS: Duration = Duration::from_secs(1);

pub enum Update {
    WaitingApp(WindowUpdate),
    /// Tom was quit, and so the window goes too.
    TomQuit,
    Permissions(Permissions),
    /// Whether the desktop asks apps to be dark.
    PrefersDark(bool),
    KeyWatcher(KeyWatcher),
    Download(&'static SpeechModel, DownloadUpdate),
    Voice(VoiceUpdate),
    /// An agent said something.
    AgentsSpoke,
}

pub enum VoiceUpdate {
    Progress(f32),
    Ended(Result<(), Failure>),
}

pub enum DownloadUpdate {
    Progress(f32),
    Arrived(Result<(), Failure>),
    /// The file is in place, and is used for the first time.
    Preparing,
    Installed(Result<(), Failure>),
}

/// Sends updates from any thread, and wakes up the window for them.
#[derive(Clone)]
pub struct Updater {
    updates: Sender<Update>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Updater {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> (Self, Receiver<Update>) {
        let (updates, receiver) = mpsc::channel();
        (Self { updates, wake: Arc::new(wake) }, receiver)
    }

    pub fn send(&self, update: Update) {
        drop(self.updates.send(update));
        (self.wake)();
    }

    pub fn listen_to_waiting_app(&self) {
        let updater = self.clone();
        thread::spawn(move || {
            for line in io::stdin().lines().map_while(Result::ok) {
                if let Some(update) = WindowUpdate::from_line(&line) {
                    updater.send(Update::WaitingApp(update));
                }
            }
            updater.send(Update::TomQuit);
        });
    }

    /// Many desktops on Linux only say it when they are asked, and some take long to answer.
    pub fn look_up_theme(&self) {
        let updater = self.clone();
        thread::spawn(move || {
            if let Some(is_dark) = desktop::prefers_dark() {
                updater.send(Update::PrefersDark(is_dark));
            }
        });
    }

    /// This takes as long as the theme, on the same desktops.
    pub fn look_up_key_watcher(&self) {
        let updater = self.clone();
        thread::spawn(move || {
            let watcher = key_watcher();
            if watcher != KeyWatcher::Tom {
                updater.send(Update::KeyWatcher(watcher));
            }
        });
    }

    /// Shows what was in the way, if the user can't hear it.
    pub fn say(&self, text: String) {
        let updater = self.clone();
        thread::spawn(move || {
            let result = own_program().and_then(|tom| Command::new(tom).args(["--say", &text]).output());
            let problem = result.map_or_else(
                |error| error.to_string(),
                |output| String::from_utf8_lossy(&output.stdout).trim().to_owned(),
            );
            if !problem.is_empty() {
                updater.send(Update::WaitingApp(WindowUpdate::Notice(problem)));
            }
        });
    }

    /// Agents start their own processes of Tom, which don't know the window. So it looks at the file.
    pub fn watch_agents(&self, file: PathBuf) {
        let updater = self.clone();
        let last_change = move || fs::metadata(&file).and_then(|file| file.modified()).ok();
        thread::spawn(move || {
            let mut known = last_change();
            loop {
                thread::sleep(TIME_BETWEEN_LOOKS);
                let newest = last_change();
                if newest != known {
                    known = newest;
                    updater.send(Update::AgentsSpoke);
                }
            }
        });
    }

    pub fn look_up_permissions(&self) {
        let updater = self.clone();
        thread::spawn(move || updater.send(Update::Permissions(Permissions::current())));
    }
}

pub fn tell_waiting_app(request: &WindowRequest) {
    let mut output = io::stdout();
    drop(writeln!(output, "{}", request.line()).and_then(|()| output.flush()));
}
