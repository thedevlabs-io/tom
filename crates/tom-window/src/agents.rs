use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use tom_core::Failure;
use tom_core::agent_messages::{AgentMessage, AgentMessages};
use tom_core::settings::Settings;
use tom_core::voice_files::{DOWNLOAD_SIZE, VoiceFiles};
use tom_system::local_time::Day;

use crate::models::check_space;
use crate::options::Options;
use crate::updates::{Update, Updater, VoiceUpdate};

#[derive(Clone, Debug, PartialEq)]
pub enum VoiceState {
    Missing,
    Downloading(f32),
    Ready,
    Failed(String),
}

/// The voice of the agents, and what they said.
pub struct Agents {
    pub voice: VoiceState,
    /// Newest first.
    pub messages: Vec<Entry>,
    pub problem: Option<String>,
    pub is_confirming_delete_all: bool,
    pub is_confirming_removal: bool,
    /// Until then, the window says that the invitation is copied.
    pub copied_until: f64,
    /// What the fields hold, until the user leaves them.
    pub user_name: String,
    pub wishes: String,
    /// A new word, and how it sounds.
    pub word: String,
    pub sound: String,
    pub word_problem: Option<String>,
    files: VoiceFiles,
    store: AgentMessages,
    stop_download: Arc<AtomicBool>,
    is_watching: bool,
    updater: Updater,
}

pub struct Entry {
    pub message: AgentMessage,
    pub day: Day,
}

impl Agents {
    pub fn new(files: VoiceFiles, store: AgentMessages, settings: &Settings, updater: Updater) -> Self {
        let voice = if files.are_complete() { VoiceState::Ready } else { VoiceState::Missing };
        let mut agents = Self {
            voice,
            messages: Vec::new(),
            problem: None,
            is_confirming_delete_all: false,
            is_confirming_removal: false,
            copied_until: 0.0,
            user_name: settings.agents.user_name.clone(),
            wishes: settings.agents.wishes.clone(),
            word: String::new(),
            sound: String::new(),
            word_problem: None,
            files,
            store,
            stop_download: Arc::default(),
            is_watching: false,
            updater,
        };
        agents.load();
        if settings.agents.may_speak {
            agents.watch();
        }
        agents
    }

    /// Shows the messages that arrive while the window is open. Nobody else tells the window about them.
    pub fn watch(&mut self) {
        if !std::mem::replace(&mut self.is_watching, true) {
            self.updater.watch_agents(self.store.file());
        }
    }

    pub fn load(&mut self) {
        self.attempt(|_| Ok(()));
    }

    pub fn delete_all(&mut self) {
        self.attempt(AgentMessages::delete_all);
    }

    fn attempt(&mut self, change: impl FnOnce(&AgentMessages) -> Result<(), Failure>) {
        let result = change(&self.store).and_then(|()| self.store.all());
        self.problem = result.as_ref().err().map(|failure| format!("Tom can’t open the messages: {failure}"));
        if let Ok(messages) = result {
            let entry = |message: AgentMessage| Entry { day: Day::of(message.date), message };
            self.messages = messages.into_iter().map(entry).collect();
        }
    }

    /// Keeps what the user wrote into the fields.
    pub fn save_manners(&self, options: &mut Options) {
        let known = &options.settings.agents;
        if (&known.user_name, &known.wishes) != (&self.user_name, &self.wishes) {
            options.change(|settings| {
                settings.agents.user_name.clone_from(&self.user_name);
                settings.agents.wishes.clone_from(&self.wishes);
            });
        }
    }

    pub fn can_add_word(&self) -> bool {
        !self.word.trim().is_empty() && !self.sound.trim().is_empty()
    }

    pub fn add_word(&mut self, options: &mut Options) {
        if self.can_add_word() {
            let mut changed = options.settings.agents.clone();
            self.word_problem = changed.pronounce(&self.word, &self.sound).err().map(|failure| failure.0);
            if self.word_problem.is_some() {
                return;
            }
            options.change(|settings| settings.agents = changed);
            if options.problem.is_none() {
                self.word.clear();
                self.sound.clear();
            }
        }
    }

    /// Lets the user hear a word. Alone it would sound different from how it does between others.
    pub fn try_out(&self, sound: &str) {
        self.updater.say(format!("This is how I say {sound}."));
    }

    // MARK: - Voice

    pub fn is_downloading(&self) -> bool {
        matches!(self.voice, VoiceState::Downloading(_))
    }

    pub fn download(&mut self) {
        if let Err(failure) = check_space(DOWNLOAD_SIZE) {
            self.voice = VoiceState::Failed(failure.0);
            return;
        }
        self.voice = VoiceState::Downloading(0.0);
        // An earlier download may still be waiting for the server, and keeps its own.
        self.stop_download = Arc::default();
        let is_stopped = Arc::clone(&self.stop_download);
        let (files, updater) = (self.files.clone(), self.updater.clone());
        thread::spawn(move || {
            let last = std::cell::Cell::new(-1.0);
            let on_progress = |share: f32| {
                let percent = (share * 100.0).floor();
                if last.replace(percent) != percent {
                    updater.send(Update::Voice(VoiceUpdate::Progress(percent / 100.0)));
                }
            };
            let result = files.download(&is_stopped, &on_progress);
            if !is_stopped.load(Ordering::SeqCst) {
                updater.send(Update::Voice(VoiceUpdate::Ended(result)));
            }
        });
    }

    /// Also deletes what has arrived so far.
    pub fn cancel_download(&mut self) {
        self.stop_download.store(true, Ordering::SeqCst);
        self.remove_voice();
    }

    /// Returns whether the voice is ready now.
    pub fn handle(&mut self, update: VoiceUpdate) -> bool {
        // It may have been stopped in the meantime.
        if !self.is_downloading() {
            return false;
        }
        match update {
            VoiceUpdate::Progress(share) => self.voice = VoiceState::Downloading(share),
            VoiceUpdate::Ended(Ok(())) => self.voice = VoiceState::Ready,
            VoiceUpdate::Ended(Err(failure)) => self.voice = VoiceState::Failed(failure.0),
        }
        self.voice == VoiceState::Ready
    }

    /// Whether there is anything left for somebody who doesn't want this any more.
    pub fn can_be_removed(&self) -> bool {
        self.files.exist() || !self.messages.is_empty()
    }

    pub fn remove_everything(&mut self) {
        self.delete_all();
        if self.files.exist() {
            self.remove_voice();
        }
    }

    fn remove_voice(&mut self) {
        self.voice = match self.files.remove() {
            Ok(()) => VoiceState::Missing,
            Err(failure) => VoiceState::Failed(format!("Tom couldn’t remove it: {failure}")),
        };
    }
}
