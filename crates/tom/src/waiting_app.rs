use std::collections::HashMap;
use std::io::{self, Write};
use std::time::{Duration, Instant};
use std::{env, thread};

use tom_core::helper_event::{HelperEvent, HelperRequest, Message, WindowRequest, WindowUpdate};
use tom_core::lone_keys::KeyEvent;
use tom_core::settings::Settings;
#[cfg(target_os = "macos")]
use tom_core::settings::SettingsStore;
use tom_core::shortcut::{Shortcut, ShortcutAction};
use tom_core::update::{self, UpdateStatus};
use tom_core::{Language, process, storage};
use tom_system::desktop::{self, PASTE_KEYS, SYSTEM_NAME, Setting};
use tom_system::icon::{DictationState, Icon, Mark};
use tom_system::main_loop::{self, Mailbox, SystemEvent};
use tom_system::microphone;
use tom_system::permissions::{Permission, Permissions};
use tom_system::shortcuts::{Shortcuts, WantedShortcut};
use tom_system::tray::{Tray, TrayEvent};

use crate::helper_process::HelperProcess;
use crate::menu::{Menu, MenuAction};
use crate::updater::{AFTER_UPDATE, AFTER_UPDATE_WITH_WINDOW, Updater};
use crate::{agent_connection, dictation, media_transcription};

/// Dictations and meetings say all the time that they are still writing. They give up by themselves when their model has done
/// nothing for half an hour, and need up to 14 minutes more to notice it.
const LONGEST_SILENCE: Duration = Duration::from_hours(1);
/// Shorter presses of a key are accidents.
const SHORTEST_HOLD: Duration = Duration::from_millis(300);
/// Someone who wants to stop may press the key just after Tom stopped by itself. That must not start again.
const PAUSE_AFTER_OWN_STOP: Duration = Duration::from_secs(5);
/// The network may not be there yet when the user has just logged in.
const TIME_UNTIL_FIRST_LOOK: Duration = Duration::from_mins(1);
/// How often Tom thinks of updates. It installs one by itself only if nobody has used Tom for so long.
const TIME_BETWEEN_THOUGHTS: Duration = Duration::from_mins(10);

enum Event {
    System(SystemEvent),
    Key(KeyEvent),
    Tray(TrayEvent),
    /// A line from the process with this number, or nothing when it has ended.
    Dictation(u32, Option<String>),
    Meeting(u32, Option<String>),
    Window(Option<String>),
    PermissionsKnown(Permissions),
    Update(Option<String>),
    ThinkOfUpdates,
}

/// The part of Tom that is always running. It only watches the shortcuts and shows an icon; dictations, meetings and the
/// window run in processes of their own.
struct WaitingApp {
    mailbox: Mailbox<Event>,
    settings: Settings,
    shortcuts: Shortcuts,
    must_register_shortcuts: bool,
    tray: Tray,
    menu: Menu,
    dictation_state: DictationState,
    /// Every dictation that hasn't said yet how it ended.
    dictations: Vec<Dictation>,
    /// The number of the one that the user is speaking.
    current: Option<u32>,
    /// Every meeting that isn't written to the end yet. A slow model may still be busy with one when the next begins.
    meetings: Vec<(u32, HelperProcess)>,
    /// The number of the one that is being recorded.
    recorded: Option<u32>,
    window: Option<HelperProcess>,
    last_number: u32,
    last_own_stops: HashMap<ShortcutAction, Instant>,
    last_use: Instant,
    updater: Updater,
}

struct Dictation {
    number: u32,
    process: HelperProcess,
    action: ShortcutAction,
    start: Instant,
}

pub fn run() -> ! {
    #[cfg(target_os = "macos")]
    take_over_earlier_settings();
    let mailbox = Mailbox::new();
    let (keys, tray) = (mailbox.clone(), mailbox.clone());
    let mut app = WaitingApp {
        mailbox: mailbox.clone(),
        settings: Settings::load(),
        shortcuts: Shortcuts::new(move |event| keys.send(Event::Key(event))),
        must_register_shortcuts: false,
        tray: Tray::new(move |event| tray.send_now(Event::Tray(event))),
        menu: Menu::default(),
        dictation_state: DictationState::None,
        dictations: Vec::new(),
        current: None,
        meetings: Vec::new(),
        recorded: None,
        window: None,
        last_number: 0,
        last_own_stops: HashMap::new(),
        last_use: Instant::now(),
        updater: Updater::new(env::args()),
    };
    app.show_status();
    main_loop::run(&mailbox, Event::System, move |event| app.handle(event))
}

/// Tom 0.6 and before kept its settings elsewhere.
#[cfg(target_os = "macos")]
fn take_over_earlier_settings() {
    let store = SettingsStore::standard();
    if !store.file().exists()
        && let Err(error) = store.save(&tom_system::earlier_settings())
    {
        eprintln!("Tom couldn’t take over its earlier settings: {error}");
    }
}

impl WaitingApp {
    fn handle(&mut self, event: Event) {
        if !matches!(event, Event::Update(_) | Event::ThinkOfUpdates) {
            self.last_use = Instant::now();
        }
        match event {
            Event::System(event) => self.handle_system(event),
            Event::Key(KeyEvent::Pressed(action)) => self.press(action),
            Event::Key(KeyEvent::Released(action)) => self.release(action),
            Event::Key(KeyEvent::Cancelled(action)) => self.cancel_dictation(action),
            Event::Tray(event) => self.handle_tray(event),
            Event::Dictation(number, line) => self.hear_from_dictation(number, line),
            Event::Meeting(number, line) => self.hear_from_meeting(number, line),
            Event::Window(line) => self.hear_from_window(line),
            Event::PermissionsKnown(permissions) => {
                self.menu.permissions = Some(permissions);
                self.show_status();
            }
            Event::Update(line) => self.hear_from_updater(line.as_deref()),
            Event::ThinkOfUpdates => self.think_of_updates(),
        }
        if matches!(self.updater.status(), UpdateStatus::Restarting(_)) {
            self.make_room();
        }
    }

    fn handle_system(&mut self, event: SystemEvent) {
        match event {
            SystemEvent::Launched { is_login } => {
                if !desktop::become_the_only_copy() {
                    process::end_at_once();
                }
                self.register_shortcuts();
                let is_after = |update: &str| env::args().any(|argument| argument == update);
                let problem = self.updater.take_news();
                if !is_login && !is_after(AFTER_UPDATE) {
                    let has_failed = problem.is_some();
                    self.open_window(if has_failed { &WindowUpdate::ShowUpdates } else { &WindowUpdate::ComeToFront });
                }
                if let Some(problem) = problem {
                    self.notify(&problem);
                } else if is_after(AFTER_UPDATE) || is_after(AFTER_UPDATE_WITH_WINDOW) {
                    update::delete_downloads();
                }
                // A copy that is being tested isn't replaced by another one.
                if storage::test_folder().is_none() {
                    self.mailbox.send_after(TIME_UNTIL_FIRST_LOOK, Event::ThinkOfUpdates);
                    self.mailbox.send_every(TIME_BETWEEN_THOUGHTS, || Event::ThinkOfUpdates);
                }
            }
            SystemEvent::OpenedAgain => self.open_window(&WindowUpdate::ComeToFront),
            SystemEvent::KeysChosen => self.tell_window(&WindowUpdate::KeysChosen),
            SystemEvent::Quit => self.quit(),
        }
    }

    // MARK: - Icon and menu

    fn show_status(&mut self) {
        let mark = if self.menu.is_recording {
            // Nobody should overlook that a meeting is being recorded, so that mark wins over a notice.
            Mark::Recording
        } else if self.menu.notice.is_some() {
            Mark::Notice
        } else {
            Mark::None
        };
        let accent = self.settings.accent_color.color();
        self.tray.show(&Icon { dictation: self.dictation_state, mark, accent });
        self.tray.set_menu(&self.menu.items(self.settings.meeting_language));
    }

    fn handle_tray(&mut self, event: TrayEvent) {
        match event {
            TrayEvent::Opens => {
                self.settings = Settings::load();
                self.show_status();
                self.look_up_permissions();
            }
            TrayEvent::Closed => {
                self.menu.notice = None;
                self.show_status();
            }
            TrayEvent::Clicked => self.open_window(&WindowUpdate::ComeToFront),
            TrayEvent::Chosen(id) => {
                if let Some(action) = MenuAction::with_id(id) {
                    self.choose(action);
                }
            }
        }
    }

    fn choose(&mut self, action: MenuAction) {
        match action {
            MenuAction::CopyLastText => self.menu.copy_last_text(),
            MenuAction::OpenWindow => self.open_window(&WindowUpdate::ComeToFront),
            MenuAction::StartOrStopMeeting => self.start_or_stop_meeting(),
            MenuAction::AllowMicrophone => self.ask_for_microphone(),
            MenuAction::AllowSystemSound => desktop::open_setting(Setting::SystemSound),
            MenuAction::AllowPasting => desktop::ask_to_paste(),
            MenuAction::LookForUpdate => {
                self.look_for_update();
                self.open_window(&WindowUpdate::ShowUpdates);
            }
            MenuAction::InstallUpdate => self.install_update(),
            MenuAction::OpenUpdatePage => {
                if let Some(version) = self.updater.status().waiting_version() {
                    desktop::open(&update::page(version));
                }
            }
            MenuAction::Quit => self.quit(),
        }
    }

    fn ask_for_microphone(&self) {
        // macOS shows its question only once. After a no, the user has to change it in System Settings.
        if self.menu.permissions.is_some_and(|permissions| permissions.microphone == Permission::NotAsked) {
            microphone::ask(|_| {});
        } else {
            desktop::open_setting(Setting::Microphone);
        }
    }

    fn look_up_permissions(&self) {
        let mailbox = self.mailbox.clone();
        thread::spawn(move || mailbox.send(Event::PermissionsKnown(Permissions::current())));
    }

    // MARK: - Shortcuts

    fn register_shortcuts(&mut self) {
        // Doing it now would miss that the key of the dictation is let go.
        self.must_register_shortcuts = self.current.is_some();
        if self.must_register_shortcuts {
            return;
        }
        self.settings = Settings::load();
        let wanted: Vec<WantedShortcut> =
            ShortcutAction::ALL.into_iter().filter_map(|action| self.wanted(action)).collect();
        let refused = self.shortcuts.register(&wanted);
        if !refused.is_empty() {
            let names: Vec<String> = refused.iter().map(|shortcut: &Shortcut| shortcut.name(None)).collect();
            self.notify(&format!("{SYSTEM_NAME} didn’t accept the shortcut {}.", names.join(" or ")));
        }
    }

    /// The key of a language that isn't downloaded stays free. People press the right ⌘ for other reasons too.
    fn wanted(&self, action: ShortcutAction) -> Option<WantedShortcut> {
        let has_model = action.language().is_none_or(|language| self.settings.usable_model(language).is_some());
        let shortcut = self.settings.shortcut(action).filter(|_| has_model)?;
        let is_held = action.language().is_some() && self.settings.holds_to_talk;
        Some(WantedShortcut { shortcut, action, is_held })
    }

    fn press(&mut self, action: ShortcutAction) {
        if self.last_own_stops.get(&action).is_some_and(|stop| stop.elapsed() < PAUSE_AFTER_OWN_STOP) {
            return;
        }
        if action == ShortcutAction::RecordMeeting {
            self.start_or_stop_meeting();
        } else if self.current_dictation().is_some_and(|current| current.action == action) {
            // Some desktops don't say that a key was let go, so this also counts if the user wants to hold it.
            self.finish_dictation();
        } else {
            self.start_dictation(action);
        }
    }

    fn release(&mut self, action: ShortcutAction) {
        if !self.settings.holds_to_talk {
            return;
        }
        let Some(current) = self.current_dictation().filter(|current| current.action == action) else { return };
        if current.start.elapsed() < SHORTEST_HOLD {
            self.cancel_dictation(action);
        } else {
            self.finish_dictation();
        }
    }

    // MARK: - Dictations

    fn current_dictation(&mut self) -> Option<&mut Dictation> {
        let current = self.current?;
        self.dictations.iter_mut().find(|dictation| dictation.number == current)
    }

    fn start_dictation(&mut self, action: ShortcutAction) {
        let Some(language) = action.language().filter(|_| self.current.is_none()) else { return };
        if !self.has_model(language) {
            return;
        }
        let number = self.next_number();
        let mailbox = self.mailbox.clone();
        let mut arguments = vec!["--dictate"];
        arguments.extend(self.recorded.is_some().then_some("--beside-meeting"));
        arguments.push(language.code());
        match HelperProcess::start(&arguments, move |line| mailbox.send(Event::Dictation(number, line))) {
            Ok(process) => {
                self.dictations.push(Dictation { number, process, action, start: Instant::now() });
                self.current = Some(number);
                self.forget_notice();
            }
            Err(error) => self.notify(&format!("Tom couldn’t start a dictation: {error}")),
        }
    }

    fn finish_dictation(&mut self) {
        if let Some(current) = self.current_dictation() {
            current.process.finish(LONGEST_SILENCE);
        }
        self.set_dictation_over(DictationState::Writing);
    }

    fn cancel_dictation(&mut self, action: ShortcutAction) {
        let Some(current) = self.current_dictation().filter(|current| current.action == action) else { return };
        current.process.cancel();
        let number = current.number;
        self.dictations.retain(|dictation| dictation.number != number);
        self.set_dictation_over(DictationState::None);
    }

    fn set_dictation_over(&mut self, state: DictationState) {
        self.current = None;
        self.dictation_state = state;
        self.show_status();
        if self.must_register_shortcuts {
            self.register_shortcuts();
        }
    }

    fn hear_from_dictation(&mut self, number: u32, line: Option<String>) {
        // One that said how it ended isn't on the list any more.
        let is_known = self.dictations.iter().any(|dictation| dictation.number == number);
        match line {
            Some(line) => {
                if let Some(event) = HelperEvent::from_line(&line) {
                    self.handle_dictation(number, event);
                }
            }
            None if is_known => self.handle_dictation(number, unexpected_end()),
            None => {}
        }
    }

    fn handle_dictation(&mut self, number: u32, event: HelperEvent) {
        let is_current = self.current == Some(number);
        if event == HelperEvent::Listening {
            if is_current {
                self.dictation_state = DictationState::Listening;
                self.show_status();
            }
            return;
        }
        let is_writing = event == HelperEvent::Writing;
        // Any other event means this dictation is over, even if its key is still held.
        if let Some(current) = self.current_dictation().filter(|_| is_current) {
            let (action, is_own_stop) = (current.action, current.start.elapsed() >= dictation::LONGEST);
            if is_writing {
                current.process.finish(LONGEST_SILENCE);
            }
            if is_own_stop {
                self.last_own_stops.insert(action, Instant::now());
            }
            self.set_dictation_over(if is_writing { DictationState::Writing } else { DictationState::None });
        }
        if is_writing {
            return;
        }
        if self.current.is_none() {
            self.dictation_state = DictationState::None;
        }
        if event.is_final() {
            self.dictations.retain(|dictation| dictation.number != number);
        }
        match event {
            HelperEvent::Pasted(text) => self.menu.remember(&text, true),
            HelperEvent::Copied(text) => {
                self.menu.remember(&text, true);
                let notice = format!("The text is on the clipboard. Press {PASTE_KEYS} to paste it.");
                self.tell_window(&WindowUpdate::Notice(notice));
            }
            HelperEvent::Kept(text) => self.menu.remember(&text, false),
            HelperEvent::NothingHeard => self.notify("Tom didn’t hear any words."),
            event => self.handle_problem(event),
        }
        self.show_status();
        self.tell_window(&WindowUpdate::DictationsChanged);
    }

    // MARK: - Meetings

    fn recorded_meeting(&mut self) -> Option<&mut HelperProcess> {
        let recorded = self.recorded?;
        self.meetings.iter_mut().find(|(number, _)| *number == recorded).map(|(_, meeting)| meeting)
    }

    fn start_or_stop_meeting(&mut self) {
        if let Some(meeting) = self.recorded_meeting() {
            meeting.finish(LONGEST_SILENCE);
            return;
        }
        self.settings = Settings::load();
        let language = self.settings.meeting_language;
        if !self.has_model(language) {
            return;
        }
        let number = self.next_number();
        let mailbox = self.mailbox.clone();
        let process = HelperProcess::start(&["--meeting", language.code()], move |line| {
            mailbox.send(Event::Meeting(number, line));
        });
        match process {
            Ok(process) => {
                self.meetings.push((number, process));
                self.recorded = Some(number);
                self.forget_notice();
            }
            Err(error) => self.notify(&format!("Tom couldn’t record the meeting: {error}")),
        }
    }

    fn hear_from_meeting(&mut self, number: u32, line: Option<String>) {
        let is_known = self.meetings.iter().any(|(known, _)| *known == number);
        match line {
            Some(line) => {
                if let Some(event) = HelperEvent::from_line(&line) {
                    self.handle_meeting(number, event);
                }
            }
            None if is_known => self.handle_meeting(number, unexpected_end()),
            None => {}
        }
        // A meeting counts as being written until its process has gone.
        self.tell_window(&WindowUpdate::MeetingsChanged);
    }

    fn handle_meeting(&mut self, number: u32, event: HelperEvent) {
        if self.recorded == Some(number) && (event == HelperEvent::Writing || event.is_final()) {
            self.set_recording_over();
        }
        if event.is_final() {
            self.meetings.retain(|(other, _)| *other != number);
        }
        match event {
            HelperEvent::Listening => self.menu.is_recording = true,
            HelperEvent::OthersNotHeard => {
                self.menu.are_others_not_heard = true;
                self.notify(
                    "Tom hasn’t heard the others yet. If someone is speaking, allow Tom to record system audio.",
                );
            }
            HelperEvent::Warning(message) => self.notify(&message),
            HelperEvent::MeetingSaved => self.tell_window(&WindowUpdate::Notice("The meeting is saved.".into())),
            HelperEvent::CallEnded => self.notify_own_stop("The call ended, so Tom stopped recording."),
            HelperEvent::MeetingWentQuiet => {
                self.notify_own_stop("Tom heard no words for 10 minutes, so it stopped recording.");
            }
            HelperEvent::ModelStandsStill => {
                self.notify_own_stop("The model has written nothing for half an hour, so Tom stopped recording.");
            }
            HelperEvent::NothingHeard => self.notify("Tom heard no words in the meeting, so it saved nothing."),
            event => self.handle_problem(event),
        }
        self.show_status();
    }

    fn set_recording_over(&mut self) {
        // It may have stopped by itself.
        if let Some(meeting) = self.recorded_meeting() {
            meeting.finish(LONGEST_SILENCE);
        }
        self.recorded = None;
        self.menu.is_recording = false;
        self.menu.are_others_not_heard = false;
    }

    fn notify_own_stop(&mut self, text: &str) {
        self.last_own_stops.insert(ShortcutAction::RecordMeeting, Instant::now());
        self.notify(text);
    }

    // MARK: - Window

    fn open_window(&mut self, update: &WindowUpdate) {
        if self.window.is_none() {
            let mailbox = self.mailbox.clone();
            match HelperProcess::start(&["--window"], move |line| mailbox.send(Event::Window(line))) {
                Ok(process) => self.window = Some(process),
                Err(error) => return self.notify(&format!("Tom couldn’t open its window: {error}")),
            }
            self.tell_window(&WindowUpdate::UpdateStatus(self.updater.status().line()));
        }
        self.tell_window(update);
    }

    fn hear_from_window(&mut self, line: Option<String>) {
        let Some(line) = line else {
            self.window = None;
            // The window may have closed while the user was picking a shortcut.
            return self.register_shortcuts();
        };
        match WindowRequest::from_line(&line) {
            Some(WindowRequest::StartMeeting) if self.recorded.is_none() => self.start_or_stop_meeting(),
            Some(WindowRequest::StopMeeting) if self.recorded.is_some() => self.start_or_stop_meeting(),
            Some(WindowRequest::UseNewShortcuts) => self.register_shortcuts(),
            Some(WindowRequest::PauseShortcuts) => {
                if self.current.is_some() {
                    self.finish_dictation();
                }
                self.shortcuts.unregister();
            }
            Some(WindowRequest::AskToPaste) => desktop::ask_to_paste(),
            Some(WindowRequest::LookChanged) => self.use_new_look(),
            Some(WindowRequest::LookForUpdate) => self.look_for_update(),
            Some(WindowRequest::InstallUpdate) => self.install_update(),
            Some(WindowRequest::StartMeeting | WindowRequest::StopMeeting) | None => {}
        }
    }

    fn use_new_look(&mut self) {
        self.settings = Settings::load();
        self.show_status();
        if let Some(meeting) = self.recorded_meeting() {
            meeting.send(&HelperRequest::LookChanged.line());
        }
    }

    fn tell_window(&mut self, update: &WindowUpdate) {
        if let Some(window) = &mut self.window {
            window.send(&update.line());
        }
    }

    // MARK: - Updates

    fn think_of_updates(&mut self) {
        if !Settings::load().updates_itself {
            return;
        }
        if self.updater.is_due() {
            self.look_for_update();
        } else if matches!(self.updater.status(), UpdateStatus::Ready(_)) && self.is_unused() {
            let mailbox = self.mailbox.clone();
            self.updater.install(false, move |line| mailbox.send(Event::Update(line)));
        }
    }

    fn look_for_update(&mut self) {
        let mailbox = self.mailbox.clone();
        self.updater.look(move |line| mailbox.send(Event::Update(line)));
        self.show_update();
    }

    /// The user asked for it.
    fn install_update(&mut self) {
        if self.is_busy() {
            return self.notify("Tom is still at work. Restart it when your recording is written down.");
        }
        let mailbox = self.mailbox.clone();
        self.updater.install(true, move |line| mailbox.send(Event::Update(line)));
        self.show_update();
    }

    fn hear_from_updater(&mut self, line: Option<&str>) {
        self.updater.hear(line);
        if let Some(news) = self.updater.take_news() {
            self.notify(&news);
        }
        self.show_update();
    }

    /// The new version starts when this one has ended. If nobody has asked for it, it must not disturb anybody.
    fn make_room(&mut self) {
        if !self.updater.is_wanted() && !self.is_unused() {
            self.updater.stop();
            self.show_update();
        } else if !self.is_busy() {
            process::end_at_once();
        }
    }

    fn show_update(&mut self) {
        let status = self.updater.status().clone();
        self.tell_window(&WindowUpdate::UpdateStatus(status.line()));
        // The menu doesn't say how far a download is.
        if std::mem::discriminant(&status) != std::mem::discriminant(&self.menu.update) {
            self.menu.update = status;
            self.show_status();
        }
    }

    /// Whether nobody would notice a restart. On Windows, the installer also closes the connections of agents.
    fn is_unused(&self) -> bool {
        let is_quiet = self.window.is_none() && self.last_use.elapsed() >= TIME_BETWEEN_THOUGHTS;
        is_quiet && !self.is_busy() && !(cfg!(windows) && agent_connection::is_any_open())
    }

    /// Whether ending Tom now would lose something. On Windows, the installer also ends what somebody has started in a terminal.
    fn is_busy(&self) -> bool {
        let is_transcribing = cfg!(windows) && media_transcription::is_any_running();
        !self.dictations.is_empty() || !self.meetings.is_empty() || is_transcribing
    }

    // MARK: - Shared

    /// Dictations and meetings notice it, and save what they heard.
    fn quit(&mut self) -> ! {
        self.updater.stop();
        process::end_at_once()
    }

    fn next_number(&mut self) -> u32 {
        self.last_number += 1;
        self.last_number
    }

    /// Without the language, the window opens where the user can download it.
    fn has_model(&mut self, language: Language) -> bool {
        let has_model = self.settings.usable_model(language).is_some();
        if !has_model {
            self.open_window(&WindowUpdate::ShowModels);
        }
        has_model
    }

    fn handle_problem(&mut self, event: HelperEvent) {
        match event {
            HelperEvent::MicrophoneOff => self.notify("Tom isn’t allowed to use the microphone."),
            HelperEvent::Problem(message) => self.notify(&message),
            _ => {}
        }
    }

    fn forget_notice(&mut self) {
        self.menu.notice = None;
        self.show_status();
    }

    /// Marks Tom's icon, for something that the user might miss. Linux also keeps it in the log of the session.
    fn notify(&mut self, text: &str) {
        drop(writeln!(io::stderr(), "{text}"));
        self.menu.notice = Some(text.to_owned());
        self.show_status();
        self.tell_window(&WindowUpdate::Notice(text.to_owned()));
    }
}

fn unexpected_end() -> HelperEvent {
    HelperEvent::Problem("Tom stopped unexpectedly. Please try again.".into())
}
