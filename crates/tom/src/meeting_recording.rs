use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tom_core::call_watcher::CallWatcher;
use tom_core::clock::ContinuousInstant;
use tom_core::helper_event::{HelperEvent, HelperRequest};
use tom_core::meeting::{Meeting, MeetingLine, Speaker};
use tom_core::meeting_store::{MeetingStore, ProgressMark};
use tom_core::meeting_track::MeetingTrack;
use tom_core::moment::Moment;
use tom_core::piece_cutter::{SAMPLE_RATE, seconds};
use tom_core::settings::Settings;
use tom_core::transcript::{GAP, RecognisedWord};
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
use crate::waiting_sound::WaitingSound;

const CHECK_INTERVAL: Duration = Duration::from_secs(5);
const LONGEST_WAIT_FOR_OTHERS: Duration = Duration::from_secs(20);
const LONGEST_SILENCE: Duration = Duration::from_mins(10);
/// A model that hangs is replaced within 24 minutes. One that has done nothing for even longer doesn't work, and then nobody
/// knows whether anybody still speaks.
const LONGEST_STANDSTILL: Duration = Duration::from_mins(30);
/// With so much sound from both sides waiting for it, a model won't catch up any more, and the user should know.
const MOST_WAITING_SAMPLES: usize = 2 * 60 * SAMPLE_RATE;
/// So many in a row mean that the model doesn't work at all. A passage that is too difficult can fail eight times: both sides may
/// have heard it, and the parts of a piece are heard again.
const MOST_FAILURES: usize = 12;

enum Event {
    /// What the microphone reports, and how long after the start. Starting a microphone again can keep this thread busy for
    /// seconds, so the time has to come with the sound.
    You(Duration, SoundEvent),
    /// From the recording of the others with this number. An older one has nothing to say any more.
    Others(u32, Duration, SoundEvent),
    Check,
    /// The model has done a part of its work.
    ModelWorks,
    LookChanged,
    Stop,
    /// Everything that was recorded has arrived.
    Recorded,
    MicrophoneAnswer(bool),
    Ignored,
}

/// One meeting: the microphone and everything the computer plays, written down while it goes on. The sound isn't kept.
struct MeetingRecording {
    settings: Settings,
    mailbox: Mailbox<Event>,
    start: ContinuousInstant,
    notes: NotesQueue,
    badge: Option<Badge>,
    call_watcher: CallWatcher,
    microphone: Option<Microphone>,
    has_heard_microphone: bool,
    has_warned_about_microphone: bool,
    system_sound: Option<SystemSound>,
    system_sound_number: u32,
    /// Stays false while the system doesn't allow Tom to hear other apps: it then delivers silence.
    has_heard_others: bool,
    has_warned_about_others: bool,
    others_playing_for: Duration,
    mark: ProgressMark,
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
        let start = ContinuousInstant::now();
        let title = call_activity::call_app_name().map_or_else(|| "Meeting".to_owned(), |app| format!("{app} call"));
        let microphone = start_microphone(&settings, mailbox, start)?;
        let store = MeetingStore::standard();
        let meeting = Meeting::new(title, Moment::now(), language);
        store.save(&meeting)?;
        let mark = store.mark_as_recording(&meeting.id)?;
        let stop = mailbox.clone();
        let mut recording = Self {
            badge: Some(Badge::for_meeting(&settings, move || stop.send(Event::Stop))),
            settings,
            mailbox: mailbox.clone(),
            start,
            notes: Notes::start(meeting, store, mailbox.clone()),
            call_watcher: CallWatcher::default(),
            microphone: Some(microphone),
            has_heard_microphone: false,
            has_warned_about_microphone: false,
            system_sound: None,
            system_sound_number: 0,
            has_heard_others: false,
            has_warned_about_others: false,
            others_playing_for: Duration::ZERO,
            mark,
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
            Event::You(time, SoundEvent::Sound(sound)) => {
                self.has_heard_microphone = true;
                self.add(&sound, Speaker::You, time);
            }
            Event::You(_, SoundEvent::Interrupted | SoundEvent::Failed(_)) => self.microphone = None,
            Event::Others(number, time, event) if number == self.system_sound_number => self.handle_others(event, time),
            Event::Check if !self.is_finishing => self.check(),
            // A slow model may take long, and the next meeting has a badge of its own.
            Event::Check => self.badge = None,
            Event::ModelWorks if self.is_finishing => helper::report(&HelperEvent::Writing),
            Event::LookChanged => {
                self.settings = Settings::load();
                if let Some(badge) = &self.badge {
                    badge.use_settings(&self.settings);
                }
            }
            Event::Stop => self.finish(None),
            Event::Recorded => self.notes.send(Work::Finish),
            Event::Others(..) | Event::ModelWorks | Event::MicrophoneAnswer(_) | Event::Ignored => {}
        }
    }

    fn handle_others(&mut self, event: SoundEvent, time: Duration) {
        match event {
            SoundEvent::Sound(sound) => {
                self.has_heard_others |= sound.iter().any(|&sample| sample != 0.0);
                if std::mem::replace(&mut self.has_warned_about_others, false) {
                    helper::report(&HelperEvent::Warning("Tom hears the others again.".to_owned()));
                }
                self.add(&sound, Speaker::Others, time);
            }
            SoundEvent::Interrupted => self.record_system_sound(),
            SoundEvent::Failed(reason) => {
                eprintln!("Tom can’t hear the others: {reason}");
                self.system_sound = None;
                if !std::mem::replace(&mut self.has_warned_about_others, true) {
                    let warning = "Tom can’t hear the others right now. It keeps trying.";
                    helper::report(&HelperEvent::Warning(warning.to_owned()));
                }
            }
        }
    }

    /// `end` is when the sound arrived, so it began a little earlier.
    fn add(&self, sound: &[f32], speaker: Speaker, end: Duration) {
        if let Some(badge) = &self.badge {
            badge.hear(sound);
        }
        let time = end.as_secs_f64() - seconds(sound.len());
        locked(&self.notes.progress).waiting_samples += sound.len();
        self.notes.send(Work::Hear(speaker, WaitingSound::new(sound), time));
    }

    /// The reason is for the user, who didn't stop it themselves.
    fn finish(&mut self, reason: Option<HelperEvent>) {
        if std::mem::replace(&mut self.is_finishing, true) {
            return;
        }
        self.microphone = None;
        self.system_sound = None;
        if let Some(reason) = reason {
            helper::report(&reason);
        }
        self.mark.change_to_writing();
        locked(&self.notes.progress).is_recording_over = true;
        helper::report_stop();
        if let Some(badge) = &self.badge {
            badge.show_writing();
        }
        // Sound that arrived just before the stop is still queued ahead of this.
        self.mailbox.send(Event::Recorded);
    }

    // MARK: - Changes during the meeting

    fn check(&mut self) {
        let (activities, now) = (call_activity::now(), self.start.elapsed().as_secs_f64());
        if self.call_watcher.has_call_ended(&activities, now) {
            return self.finish(Some(HelperEvent::CallEnded));
        }
        let (silence, does_stand_still) = {
            let progress = locked(&self.notes.progress);
            (progress.silence(now), progress.does_stand_still(Instant::now()))
        };
        if silence > LONGEST_SILENCE.as_secs_f64() {
            return self.finish(Some(HelperEvent::MeetingWentQuiet));
        }
        if does_stand_still {
            let reason = "The model has written nothing for half an hour, so Tom stopped recording.";
            return self.finish(Some(HelperEvent::Warning(reason.to_owned())));
        }
        self.check_microphone();
        if self.system_sound.is_none() {
            self.record_system_sound();
        }
        // Only macOS can keep the sound of other apps from Tom.
        let may_be_kept_out = cfg!(target_os = "macos") && !self.has_heard_others;
        if may_be_kept_out && activities.iter().any(|activity| activity.plays_sound) {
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
        self.microphone = start_microphone(&self.settings, &self.mailbox, self.start).ok();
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
        let (number, mailbox, start) = (self.system_sound_number, self.mailbox.clone(), self.start);
        self.system_sound = None;
        let report = move |event| mailbox.send(Event::Others(number, start.elapsed(), event));
        self.system_sound = Some(SystemSound::start(report));
    }
}

fn start_microphone(
    settings: &Settings,
    mailbox: &Mailbox<Event>,
    start: ContinuousInstant,
) -> Result<Microphone, Failure> {
    let mailbox = mailbox.clone();
    let report = move |event| mailbox.send(Event::You(start.elapsed(), event));
    Microphone::start(settings.microphone.as_deref(), report)
}

enum Work {
    /// Sound that began so many seconds after the meeting.
    Hear(Speaker, WaitingSound, f64),
    Finish,
}

/// What the thread that writes the notes still has to do.
struct NotesQueue {
    work: Sender<Work>,
    progress: Arc<Mutex<NotesProgress>>,
}

impl NotesQueue {
    fn send(&self, work: Work) {
        // After a failure, the process is about to end.
        drop(self.work.send(work));
    }
}

/// What the two threads know of each other. The times are in seconds after the start of the meeting.
struct NotesProgress {
    waiting_samples: usize,
    is_recording_over: bool,
    /// How far the model has come. A slow one may be an hour behind.
    heard_until: f64,
    last_words: f64,
    /// When the model last did a part of its work.
    last_success: Instant,
}

impl NotesProgress {
    fn new() -> Self {
        Self {
            waiting_samples: 0,
            is_recording_over: false,
            heard_until: 0.0,
            last_words: 0.0,
            last_success: Instant::now(),
        }
    }

    /// How long nobody has spoken. What the model hasn't heard yet may be speech.
    fn silence(&self, now: f64) -> f64 {
        let known_until = if self.waiting_samples == 0 { now } else { self.heard_until };
        known_until - self.last_words
    }

    fn does_stand_still(&self, now: Instant) -> bool {
        self.waiting_samples > 0 && now - self.last_success > LONGEST_STANDSTILL
    }
}

fn locked(progress: &Mutex<NotesProgress>) -> MutexGuard<'_, NotesProgress> {
    progress.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Writes down what both sides say, on a thread of its own.
struct Notes {
    meeting: Meeting,
    store: MeetingStore,
    mailbox: Mailbox<Event>,
    progress: Arc<Mutex<NotesProgress>>,
    has_lines: bool,
    has_fallen_behind: bool,
    /// How often in a row the model has failed.
    failures: usize,
    /// Why it failed the last time. The user doesn't know yet.
    failure: Option<Failure>,
    has_warned_about_gap: bool,
}

impl Notes {
    fn start(meeting: Meeting, store: MeetingStore, mailbox: Mailbox<Event>) -> NotesQueue {
        let (sender, work) = mpsc::channel();
        let queue = NotesQueue { work: sender, progress: Arc::new(Mutex::new(NotesProgress::new())) };
        let notes = Self {
            meeting,
            store,
            mailbox,
            progress: Arc::clone(&queue.progress),
            has_lines: false,
            has_fallen_behind: false,
            failures: 0,
            failure: None,
            has_warned_about_gap: false,
        };
        thread::spawn(move || notes.take(&work));
        queue
    }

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
        let [mut you, mut others] = Speaker::ALL.map(MeetingTrack::new);
        for work in work {
            match work {
                Work::Hear(speaker, sound, time) => {
                    let sound = sound.samples();
                    if locked(&self.progress).waiting_samples > MOST_WAITING_SAMPLES {
                        self.warn_about_slow_model();
                    }
                    let track = if speaker == Speaker::You { &mut you } else { &mut others };
                    let lines = track.add(&sound, time, &mut |sound| self.hear(sound, &mut recogniser))?;
                    self.save(&lines)?;
                    let mut progress = locked(&self.progress);
                    progress.heard_until = time;
                    // Only now, so that this sound counts as waiting while the model is busy with it.
                    progress.waiting_samples -= sound.len();
                }
                Work::Finish => {
                    for track in [&mut you, &mut others] {
                        let lines = track.finish(&mut |sound| self.hear(sound, &mut recogniser))?;
                        self.save(&lines)?;
                    }
                    if self.has_lines {
                        drop(self.store.mark_as_written(&self.meeting.id));
                        helper::end(&HelperEvent::MeetingSaved);
                    }
                    self.store.delete(&self.meeting.id)?;
                    helper::end(&HelperEvent::NothingHeard);
                }
            }
        }
        Ok(())
    }

    /// A piece that the model can't write becomes a gap. The meeting goes on: the model may only have been too slow for a while,
    /// and nobody can record the rest again. Once the recording is over, a model that only fails ends it.
    fn hear(&mut self, sound: &[f32], recogniser: &mut Recogniser) -> Result<Vec<RecognisedWord>, Failure> {
        let words = recogniser.words(sound, &|| {
            locked(&self.progress).last_success = Instant::now();
            self.mailbox.send(Event::ModelWorks);
        });
        self.failures = if words.is_err() { self.failures + 1 } else { 0 };
        words.or_else(|failure| {
            let progress = locked(&self.progress);
            let is_hopeless = self.failures >= MOST_FAILURES || progress.last_success.elapsed() > LONGEST_STANDSTILL;
            if progress.is_recording_over && is_hopeless {
                return Err(failure);
            }
            self.failure = Some(failure);
            Ok(vec![gap(sound)])
        })
    }

    fn warn_about_gap(&mut self, lines: &[MeetingLine]) {
        if !self.has_warned_about_gap
            && lines.iter().any(|line| line.text.contains(GAP))
            && let Some(failure) = self.failure.take()
        {
            self.has_warned_about_gap = true;
            let warning = format!("A part of this meeting is missing, and marked with {GAP}. {failure}");
            helper::report(&HelperEvent::Warning(warning));
        }
    }

    fn warn_about_slow_model(&mut self) {
        if !std::mem::replace(&mut self.has_fallen_behind, true) {
            let warning = "This model can’t keep up on your computer. Tom writes the rest after the meeting. A smaller model is faster.";
            helper::report(&HelperEvent::Warning(warning.to_owned()));
        }
    }

    fn save(&mut self, lines: &[MeetingLine]) -> Result<(), Failure> {
        if lines.is_empty() {
            return Ok(());
        }
        self.store.add(lines, &self.meeting.id)?;
        self.has_lines = true;
        self.warn_about_gap(lines);
        if let Some(line) = lines.iter().rfind(|line| has_words(line)) {
            let mut progress = locked(&self.progress);
            progress.last_words = progress.last_words.max(line.end);
        }
        helper::report(&HelperEvent::MeetingChanged);
        Ok(())
    }
}

/// A line that is only a gap says nothing about whether somebody spoke.
fn has_words(line: &MeetingLine) -> bool {
    line.text.replace(GAP, "").contains(char::is_alphanumeric)
}

/// Takes the place of a piece that the model couldn't write.
fn gap(sound: &[f32]) -> RecognisedWord {
    RecognisedWord::new(GAP, 0.0, seconds(sound.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_no_slow_model_for_silence() {
        let mut progress = NotesProgress { heard_until: 130.0, last_words: 120.0, ..NotesProgress::new() };
        assert_eq!(progress.silence(4000.0), 3880.0);
        // Nobody knows yet what was said in the last hour.
        progress.waiting_samples = 1;
        assert_eq!(progress.silence(4000.0), 10.0);
    }

    #[test]
    fn notices_a_model_that_does_nothing() {
        let (mut progress, much_later) = (NotesProgress::new(), Instant::now() + 2 * LONGEST_STANDSTILL);
        // Without any sound, it has nothing to do.
        assert!(!progress.does_stand_still(much_later));
        progress.waiting_samples = 1;
        assert!(progress.does_stand_still(much_later) && !progress.does_stand_still(Instant::now()));
    }

    #[test]
    fn counts_no_gap_as_words() {
        let line = |text: &str| MeetingLine { speaker: Speaker::You, start: 0.0, end: 1.0, text: text.to_owned() };
        assert!(has_words(&line("Yes. […]")) && has_words(&line("சரி")));
        assert!(!has_words(&line(GAP)) && !has_words(&line("[…] […]")));
    }
}
