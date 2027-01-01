use std::thread;
use std::time::Duration;

use tom_core::dictation_history::{DictationHistory, HistoryLength, SavedDictation};
use tom_core::helper_event::HelperEvent;
use tom_core::moment::Moment;
use tom_core::settings::Settings;
use tom_core::{Failure, Language, process};
use tom_system::badge::Badge;
use tom_system::clipboard::{self, Target};
use tom_system::main_loop::{self, Mailbox, SystemEvent};
use tom_system::microphone::Microphone;
use tom_system::sound::SoundEvent;

use crate::transcriber::Transcriber;
use crate::{helper, paster};

/// People let go of the shortcut while their last word is still sounding.
const EXTRA_RECORDING: Duration = Duration::from_millis(150);
const LONGEST_WAIT_FOR_SOUND: Duration = Duration::from_secs(3);
/// A slow computer may need 20 s for one piece of sound, and twice as long while a meeting is written at the same time. The
/// waiting app ends this process a little later.
const LONGEST_SILENCE_OF_MODEL: Duration = Duration::from_secs(60);
/// The microphone must not stay on if the system never reports that the shortcut was let go.
pub const LONGEST: Duration = Duration::from_mins(5);

enum Event {
    Sound(SoundEvent),
    NoSound,
    /// The shortcut was let go.
    Stop,
    Finish,
    /// Everything that was recorded has arrived.
    Recorded,
    MicrophoneAnswer(bool),
    Ignored,
}

/// One dictation, from the microphone to the pasted text. It runs in a process of its own, because only the end of a process
/// gives all of its memory back.
struct Dictation {
    language: Language,
    settings: Settings,
    is_beside_meeting: bool,
    mailbox: Mailbox<Event>,
    microphone: Option<Microphone>,
    /// Loads its model as soon as the dictation starts.
    transcriber: Option<Transcriber>,
    /// Made when the first sound arrives, so that it doesn't delay the microphone.
    badge: Option<Badge>,
    is_finishing: bool,
    /// Where the user finished speaking.
    target: Option<Target>,
    /// What the user should know about how the recording ended.
    notice: Option<HelperEvent>,
}

pub fn run(language: Language, is_beside_meeting: bool) -> ! {
    let mailbox = Mailbox::new();
    let settings = Settings::load();
    let mut dictation = Dictation {
        language,
        settings,
        is_beside_meeting,
        mailbox: mailbox.clone(),
        microphone: None,
        transcriber: None,
        badge: None,
        is_finishing: false,
        target: None,
        notice: None,
    };
    if helper::may_use_microphone(&mailbox, Event::MicrophoneAnswer) {
        dictation.start();
    }
    let from_system = |event| if event == SystemEvent::Quit { Event::Finish } else { Event::Ignored };
    main_loop::run(&mailbox, from_system, move |event| dictation.handle(event))
}

impl Dictation {
    fn start(&mut self) {
        let mailbox = self.mailbox.clone();
        // Speaking on would be for nothing. What was recognised until now gets written, with the reason.
        let on_failure = move || mailbox.send(Event::Finish);
        self.transcriber = Some(Transcriber::new(self.language, self.settings.usable_model(self.language), on_failure));
        let mailbox = self.mailbox.clone();
        let report = move |event| mailbox.send(Event::Sound(event));
        match Microphone::start(self.settings.microphone.as_deref(), report) {
            Ok(microphone) => self.microphone = Some(microphone),
            Err(failure) => helper::end(&HelperEvent::Problem(failure.0)),
        }
        self.mailbox.send_after(LONGEST_WAIT_FOR_SOUND, Event::NoSound);
        self.mailbox.send_after(LONGEST, Event::Finish);
        // Nothing changes the look of a dictation while it goes on.
        helper::listen(&self.mailbox, |request| request.map_or(Event::Stop, |_| Event::Ignored));
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Sound(SoundEvent::Sound(sound)) => self.hear(sound),
            Event::Sound(SoundEvent::Interrupted | SoundEvent::Failed(_)) => {
                self.finish(Some("The microphone was disconnected, so the text may be cut short."));
            }
            Event::NoSound if self.badge.is_none() && !self.is_finishing => {
                helper::end(&HelperEvent::Problem("The microphone isn’t sending any sound.".into()))
            }
            Event::Stop => self.mailbox.send_after(EXTRA_RECORDING, Event::Finish),
            Event::Finish => self.finish(None),
            Event::Recorded => self.write(),
            // The key that started this dictation was let go long ago, so it doesn't start now.
            Event::MicrophoneAnswer(is_allowed) => {
                helper::end(if is_allowed { &HelperEvent::MicrophoneAllowed } else { &HelperEvent::MicrophoneOff })
            }
            Event::NoSound | Event::Ignored => {}
        }
    }

    fn hear(&mut self, sound: Vec<f32>) {
        let badge = self.badge.get_or_insert_with(|| {
            helper::report(&HelperEvent::Listening);
            Badge::for_dictation(&self.settings, self.is_beside_meeting)
        });
        badge.hear(&sound);
        if let Some(transcriber) = &self.transcriber {
            transcriber.add(sound);
        }
    }

    fn finish(&mut self, notice: Option<&str>) {
        if self.is_finishing {
            return;
        }
        self.is_finishing = true;
        self.notice = notice.map(|notice| HelperEvent::Problem(notice.to_owned()));
        self.target = clipboard::target();
        self.microphone = None;
        helper::report(&HelperEvent::Writing);
        if let Some(badge) = &self.badge {
            badge.show_writing();
        }
        // Sound that arrived just before the stop is still queued ahead of this.
        self.mailbox.send(Event::Recorded);
    }

    fn write(&mut self) {
        let Some(transcriber) = self.transcriber.take() else { return };
        let (language, target, notice) = (self.language, self.target, self.notice.take());
        let (length, may_paste) = (self.settings.history_length, self.settings.pastes);
        thread::spawn(move || {
            let (text, failure) =
                transcriber.finish(LONGEST_SILENCE_OF_MODEL, || helper::report(&HelperEvent::Writing));
            let notice = failure.map(|failure| HelperEvent::Problem(failure.0)).or(notice);
            if text.is_empty() {
                helper::end(&notice.unwrap_or(HelperEvent::NothingHeard));
            }
            let not_saved = save(&text, language, length).err();
            let mut events = paster::paste(&format!("{text} "), target, may_paste);
            let not_saved = not_saved.map(|failure| format!("Tom couldn’t save this dictation: {failure}"));
            events.extend(notice.or(not_saved.map(HelperEvent::Problem)));
            events.iter().for_each(helper::report);
            process::end_at_once();
        });
    }
}

fn save(text: &str, language: Language, length: HistoryLength) -> Result<(), Failure> {
    if length == HistoryLength::Nothing {
        return Ok(());
    }
    DictationHistory::standard().add(SavedDictation::new(Moment::now(), language, text), length)
}
