use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use tom_core::call_watcher::CallWatcher;
use tom_core::helper_event::{HelperEvent, HelperRequest};
use tom_core::meeting::{Meeting, MeetingLine, Speaker};
use tom_core::meeting_store::{MeetingStore, RecordingMark};
use tom_core::meeting_track::MeetingTrack;
use tom_core::moment::Moment;
use tom_core::piece_cutter::seconds;
use tom_core::settings::Settings;
use tom_core::vocabulary::VocabularyStore;
use tom_core::{Failure, Language};
use tom_system::badge::Badge;
use tom_system::main_loop::{self, Mailbox, SystemEvent};
use tom_system::microphone::{self, Microphone};
use tom_system::sound::SoundEvent;
use tom_system::system_sound::SystemSound;
use tom_system::{call_activity, desktop};

use crate::helper;
use crate::recogniser::{Recogniser, surviving};

const CHECK_INTERVAL: Duration = Duration::from_secs(5);
const LONGEST_WAIT_FOR_OTHERS: Duration = Duration::from_secs(20);
const LONGEST_SILENCE: Duration = Duration::from_mins(10);

enum Event {
    You(SoundEvent),
    /// From the recording of the others with this number. An older one has nothing to say any more.
    Others(u32, SoundEvent),
    Check,
    LinesSaved,
    LookChanged,
    Stop,
    /// Everything that was recorded has arrived.
    Recorded(HelperEvent),
    MicrophoneAnswer(bool),
    Ignored,
}

/// One meeting: the microphone and everything the computer plays, written down while it goes on. The sound isn't kept.
struct MeetingRecording {
    settings: Settings,
    mailbox: Mailbox<Event>,
    start: Instant,
    recognition: Sender<Work>,
    badge: Badge,
    call_watcher: CallWatcher,
    microphone: Option<Microphone>,
    has_heard_microphone: bool,
    has_warned_about_microphone: bool,
    system_sound: Option<SystemSound>,
    system_sound_number: u32,
    /// Stays false while the system doesn't allow Tom to hear other apps: it then delivers silence.
    has_heard_others: bool,
    others_playing_for: Duration,
    last_words: Instant,
    is_finishing: bool,
}

pub fn run(language: Language) -> ! {
    let mailbox = Mailbox::new();
    let mut recording = None;
    let begin = {
        let mailbox = mailbox.clone();
        move || {
            let begun = MeetingRecording::begin(language, &mailbox);
            begun.unwrap_or_else(|failure| helper::end(&HelperEvent::Problem(failure.0)))
        }
    };
    if helper::may_use_microphone(&mailbox, Event::MicrophoneAnswer) {
        recording = Some(begin());
    }
    let from_system = |event| if event == SystemEvent::Quit { Event::Stop } else { Event::Ignored };
    main_loop::run(&mailbox, from_system, move |event| match event {
        Event::MicrophoneAnswer(true) => recording = Some(begin()),
        Event::MicrophoneAnswer(false) => helper::end(&HelperEvent::MicrophoneOff),
        event => {
            if let Some(recording) = &mut recording {
                recording.handle(event);
            }
        }
    })
}

impl MeetingRecording {
    fn begin(language: Language, mailbox: &Mailbox<Event>) -> Result<Self, Failure> {
        let settings = Settings::load();
        let start = Instant::now();
        let title = call_activity::call_app_name().map_or_else(|| "Meeting".to_owned(), |app| format!("{app} call"));
        let microphone = start_microphone(&settings, mailbox)?;
        let store = MeetingStore::standard();
        let meeting = Meeting::new(title, Moment::now(), language);
        store.save(&meeting)?;
        let mark = store.mark_as_recording(&meeting.id)?;

        let (recognition, work) = mpsc::channel();
        let notes = Notes { meeting, store, mailbox: mailbox.clone(), has_lines: false, _mark: mark };
        thread::spawn(move || notes.take(&work));
        let stop = mailbox.clone();
        let mut recording = Self {
            badge: Badge::for_meeting(&settings, move || stop.send(Event::Stop)),
            settings,
            mailbox: mailbox.clone(),
            start,
            recognition,
            call_watcher: CallWatcher::default(),
            microphone: Some(microphone),
            has_heard_microphone: false,
            has_warned_about_microphone: false,
            system_sound: None,
            system_sound_number: 0,
            has_heard_others: false,
            others_playing_for: Duration::ZERO,
            last_words: start,
            is_finishing: false,
        };
        recording.record_system_sound();
        mailbox.send_every(CHECK_INTERVAL, || Event::Check);
        helper::listen(mailbox, |request| match request {
            Some(HelperRequest::LookChanged) => Event::LookChanged,
            None => Event::Stop,
        });
        desktop::stay_awake("Recording a meeting");
        helper::report(&HelperEvent::Listening);
        Ok(recording)
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::You(SoundEvent::Sound(sound)) => {
                self.has_heard_microphone = true;
                self.add(sound, Speaker::You);
            }
            Event::You(SoundEvent::Interrupted | SoundEvent::Failed(_)) => self.microphone = None,
            Event::Others(number, event) if number == self.system_sound_number => self.handle_others(event),
            Event::Check if !self.is_finishing => self.check(),
            Event::LinesSaved => self.last_words = Instant::now(),
            Event::LookChanged => {
                self.settings = Settings::load();
                self.badge.use_settings(&self.settings);
            }
            Event::Stop => self.finish(HelperEvent::MeetingSaved),
            Event::Recorded(end) => drop(self.recognition.send(Work::Finish(end))),
            Event::Others(..) | Event::Check | Event::MicrophoneAnswer(_) | Event::Ignored => {}
        }
    }

    fn handle_others(&mut self, event: SoundEvent) {
        match event {
            SoundEvent::Sound(sound) => {
                self.has_heard_others |= sound.iter().any(|&sample| sample != 0.0);
                self.add(sound, Speaker::Others);
            }
            SoundEvent::Interrupted => self.record_system_sound(),
            SoundEvent::Failed(reason) => helper::report(&HelperEvent::Warning(reason)),
        }
    }

    fn add(&self, sound: Vec<f32>, speaker: Speaker) {
        self.badge.hear(&sound);
        let time = self.start.elapsed().as_secs_f64() - seconds(sound.len());
        drop(self.recognition.send(Work::Hear(speaker, sound, time)));
    }

    fn finish(&mut self, end: HelperEvent) {
        if std::mem::replace(&mut self.is_finishing, true) {
            return;
        }
        self.microphone = None;
        self.system_sound = None;
        self.badge.show_writing();
        // Sound that arrived just before the stop is still queued ahead of this.
        self.mailbox.send(Event::Recorded(end));
    }

    // MARK: - Changes during the meeting

    fn check(&mut self) {
        let activities = call_activity::now();
        if self.call_watcher.has_call_ended(&activities, self.start.elapsed().as_secs_f64()) {
            return self.finish(HelperEvent::CallEnded);
        }
        if self.last_words.elapsed() > LONGEST_SILENCE {
            return self.finish(HelperEvent::MeetingWentQuiet);
        }
        self.check_microphone();
        if !self.has_heard_others && activities.iter().any(|activity| activity.plays_sound) {
            self.wait_for_others();
        }
    }

    fn check_microphone(&mut self) {
        if self.microphone.is_none() || self.should_return_to_preferred() {
            self.restart_microphone();
        } else if !self.has_heard_microphone && self.start.elapsed() < 2 * CHECK_INTERVAL {
            let name = self.microphone.as_ref().map_or("The microphone", |microphone| &microphone.name);
            helper::report(&HelperEvent::Warning(format!("“{name}” isn’t sending any sound.")));
        }
    }

    /// Whether the microphone that the user chose is back after another one took over.
    fn should_return_to_preferred(&self) -> bool {
        let Some(preferred) = &self.settings.microphone else { return false };
        self.microphone.as_ref().is_some_and(|microphone| !microphone.is_preferred)
            && microphone::input_devices().iter().any(|device| device.id == *preferred)
    }

    fn restart_microphone(&mut self) {
        self.microphone = start_microphone(&self.settings, &self.mailbox).ok();
        if let Some(microphone) = &self.microphone {
            self.has_warned_about_microphone = false;
            helper::report(&HelperEvent::Warning(format!("Tom now hears you through “{}”.", microphone.name)));
        } else if !std::mem::replace(&mut self.has_warned_about_microphone, true) {
            let warning = "Tom can’t hear you any more. It keeps trying to find a microphone.";
            helper::report(&HelperEvent::Warning(warning.to_owned()));
        }
    }

    /// macOS only lets sound through to a recording that started after the user allowed it, so Tom keeps starting again.
    fn wait_for_others(&mut self) {
        self.others_playing_for += CHECK_INTERVAL;
        if self.others_playing_for == LONGEST_WAIT_FOR_OTHERS {
            helper::report(&HelperEvent::OthersNotHeard);
        }
        self.record_system_sound();
    }

    /// Starts again if it is running already.
    fn record_system_sound(&mut self) {
        if self.is_finishing {
            return;
        }
        self.system_sound_number += 1;
        let (number, mailbox) = (self.system_sound_number, self.mailbox.clone());
        self.system_sound = None;
        self.system_sound = Some(SystemSound::start(move |event| mailbox.send(Event::Others(number, event))));
    }
}

fn start_microphone(settings: &Settings, mailbox: &Mailbox<Event>) -> Result<Microphone, Failure> {
    let mailbox = mailbox.clone();
    Microphone::start(settings.microphone.as_deref(), move |event| mailbox.send(Event::You(event)))
}

enum Work {
    /// Sound that began so many seconds after the meeting.
    Hear(Speaker, Vec<f32>, f64),
    Finish(HelperEvent),
}

/// Writes down what both sides say, on a thread of its own.
struct Notes {
    meeting: Meeting,
    store: MeetingStore,
    mailbox: Mailbox<Event>,
    has_lines: bool,
    _mark: RecordingMark,
}

impl Notes {
    fn take(mut self, work: &Receiver<Work>) {
        // Lines that were already saved stay, whatever goes wrong.
        if let Err(failure) = surviving(|| self.write(work)) {
            if !self.has_lines {
                drop(self.store.delete(&self.meeting.id));
            }
            helper::end(&HelperEvent::Problem(failure.0));
        }
    }

    fn write(&mut self, work: &Receiver<Work>) -> Result<(), Failure> {
        let language = self.meeting.language;
        let missing = || Failure(format!("Download a model for {} in Tom first.", language.name()));
        let model = Settings::load().usable_model(language).ok_or_else(missing)?;
        let vocabulary = VocabularyStore::standard().load().unwrap_or_default();
        let mut recogniser = Recogniser::new(model, &vocabulary)?;
        let mut hear = |sound: &[f32]| recogniser.words(sound);
        let [mut you, mut others] = Speaker::ALL.map(MeetingTrack::new);
        for work in work {
            match work {
                Work::Hear(Speaker::You, sound, time) => self.save(&you.add(&sound, time, &mut hear)?)?,
                Work::Hear(Speaker::Others, sound, time) => self.save(&others.add(&sound, time, &mut hear)?)?,
                Work::Finish(end) => {
                    for track in [&mut you, &mut others] {
                        self.save(&track.finish(&mut hear)?)?;
                    }
                    if self.has_lines {
                        helper::end(&end);
                    }
                    self.store.delete(&self.meeting.id)?;
                    helper::end(&HelperEvent::NothingHeard);
                }
            }
        }
        Ok(())
    }

    fn save(&mut self, lines: &[MeetingLine]) -> Result<(), Failure> {
        if lines.is_empty() {
            return Ok(());
        }
        self.store.add(lines, &self.meeting.id)?;
        self.has_lines = true;
        helper::report(&HelperEvent::MeetingChanged);
        self.mailbox.send(Event::LinesSaved);
        Ok(())
    }
}
