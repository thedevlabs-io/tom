//! Uses the whole window like a person does, without a screen.

use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use egui::accesskit::Role;
use egui::{TexturesDelta, UiBuilder, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, TestRenderer};
use tom_core::Language;
use tom_core::accent_color::AccentColor;
use tom_core::agent_messages::{AgentMessage, AgentMessages};
use tom_core::agent_talk::{AgentSettings, MessageLength};
use tom_core::dictation_history::{DictationHistory, HistoryLength, SavedDictation};
use tom_core::helper_event::WindowUpdate;
use tom_core::meeting::{Meeting, MeetingLine, Speaker};
use tom_core::meeting_store::MeetingStore;
use tom_core::moment::{DAY, Moment};
use tom_core::settings::{Appearance, Settings, SettingsStore};
use tom_core::shortcut::ShortcutAction;
use tom_core::update::UpdateStatus;
use tom_core::vocabulary::VocabularyStore;
use tom_core::voice_files::VoiceFiles;
use tom_system::shortcuts::KeyWatcher;

use crate::agents::VoiceState;
use crate::app::{App, Pane, Stores};
use crate::painter::{Canvas, Painter};
use crate::testing::TemporaryFolder;
use crate::theme::{NARROWEST_SIDEBAR, install_fonts};
use crate::updates::{Update, VoiceUpdate};

/// Keeps the letters and icons that egui makes, so that a picture can be painted at any time.
struct Screen(Rc<RefCell<Painter>>);

impl TestRenderer for Screen {
    fn handle_delta(&mut self, delta: &mut TexturesDelta) {
        // What was freed may still be in the last picture, so it stays.
        self.0.borrow_mut().update(delta);
        delta.clear();
    }
}

struct TestWindow {
    harness: Harness<'static, Option<App>>,
    painter: Rc<RefCell<Painter>>,
    folder: TemporaryFolder,
}

const SCALE: f32 = 2.0;

impl TestWindow {
    fn new(settings: &Settings) -> Self {
        Self::with_size(settings, 960.0, 660.0)
    }

    fn with_size(settings: &Settings, width: f32, height: f32) -> Self {
        Self::open(TemporaryFolder::new(), settings, width, height)
    }

    fn open(folder: TemporaryFolder, settings: &Settings, width: f32, height: f32) -> Self {
        stores(folder.path()).settings.save(settings).unwrap();
        let painter = Rc::new(RefCell::new(Painter::default()));
        let path = folder.path().to_owned();
        let show = move |ui: &mut egui::Ui, app: &mut Option<App>| {
            let context = ui.ctx().clone();
            let app = app.get_or_insert_with(|| App::new(move || context.request_repaint(), stores(&path)).0);
            app.take_updates(ui.input(|input| input.time));
            // The harness leaves a margin that a window doesn't have.
            let whole = ui.ctx().content_rect();
            let mut root = ui.new_child(UiBuilder::new().max_rect(whole));
            root.set_clip_rect(whole);
            app.show(&mut root);
        };
        let builder = Harness::builder();
        // A computer that only runs tests may have no typeface for every script.
        let builder = if cfg!(target_os = "macos") { builder } else { builder.allow_missing_glyphs() };
        let harness = builder
            .with_size(vec2(width, height))
            .with_pixels_per_point(SCALE)
            .renderer(Screen(Rc::clone(&painter)))
            .with_context_setup(install_fonts)
            .build_ui_state(show, None);
        let mut window = Self { harness, painter, folder };
        window.harness.run_ok();
        window
    }

    fn app(&mut self) -> &mut App {
        self.harness.state_mut().as_mut().expect("the first picture makes the app")
    }

    fn go_to(&mut self, pane: Pane) {
        self.app().go_to(pane);
        self.harness.run_ok();
    }

    /// A row of settings has its name twice: as a text, and for whoever can't see that.
    fn click(&mut self, name: &str) {
        let found = self.harness.query_all_by_label(name).find(|node| node.accesskit_node().role() != Role::Label);
        found.unwrap_or_else(|| panic!("nothing can be clicked that is called “{name}”")).click();
        self.harness.run_ok();
    }

    /// Something that happens outside the window.
    fn update(&mut self, update: Update) {
        self.app().take_now(update);
        self.harness.run_ok();
    }

    fn has(&self, text: &str) -> bool {
        self.harness.query_all_by_label_contains(text).next().is_some()
    }

    fn write_into(&mut self, name: &str, text: &str) {
        let field = self.harness.get_by_role_and_label(Role::TextInput, name);
        field.focus();
        self.harness.run_ok();
        self.harness.get_by_role_and_label(Role::TextInput, name).type_text(text);
        self.harness.run_ok();
    }

    /// To look at them: TOM_PICTURES=folder cargo test -p tom-window pictures
    fn save_picture(&self, name: &str) {
        let size = self.harness.ctx.content_rect().size() * SCALE;
        let (width, height) = (size.x as usize, size.y as usize);
        let mut pixels = vec![0; width * height];
        let shapes = self.harness.ctx.tessellate(self.harness.output().shapes.clone(), SCALE);
        let mut canvas = Canvas { pixels: &mut pixels, stride: width, width, height };
        self.painter.borrow().paint(&mut canvas, &shapes, SCALE);
        assert!(pixels.iter().any(|&pixel| pixel != pixels[0]), "{name} is empty");
        if let Some(folder) = std::env::var_os("TOM_PICTURES") {
            let bytes = pixels.iter().flat_map(|pixel| (pixel << 8 | 0xFF).to_be_bytes()).collect();
            let size = tiny_skia::IntSize::from_wh(width as u32, height as u32).unwrap();
            let picture = tiny_skia::Pixmap::from_vec(bytes, size).unwrap();
            picture.save_png(Path::new(&folder).join(format!("{name}.png"))).unwrap();
        }
    }
}

fn stores(folder: &Path) -> Stores {
    Stores {
        settings: SettingsStore::new(folder),
        history: DictationHistory::new(folder),
        meetings: MeetingStore::new(folder.join("Meetings")),
        vocabulary: VocabularyStore::new(folder),
        agent_messages: AgentMessages::new(folder),
        voice: VoiceFiles::new(folder.join("Phonon")),
    }
}

fn set_up() -> Settings {
    Settings { is_set_up: true, appearance: Appearance::Dark, ..Settings::default() }
}

fn with_dictations(texts: &[(&str, f64, Language)]) -> TemporaryFolder {
    let folder = TemporaryFolder::new();
    let history = stores(folder.path()).history;
    for (text, days, language) in texts.iter().rev() {
        let dictation = SavedDictation::new(Moment::now().before(days * DAY), *language, *text);
        history.add(dictation, HistoryLength::Forever).unwrap();
    }
    folder
}

fn usual_dictations() -> TemporaryFolder {
    with_dictations(&[
        ("Please review the pull request before the call, and merge it if the tests pass.", 0.0, Language::English),
        ("Naalaikku client call irukku, so demo ready pannunga.", 0.001, Language::Tanglish),
        (
            "The invoice is ready. I will send it to Karthik tomorrow, together with the notes from the last meeting and a short summary of what we still have to decide.",
            1.0,
            Language::English,
        ),
        ("Ask car thick about the server.", 1.0, Language::English),
    ])
}

fn add_meeting(folder: &Path, title: &str, days: f64, count: usize) -> Meeting {
    let store = stores(folder).meetings;
    let meeting = Meeting::new(title, Moment::now().before(days * DAY), Language::English);
    store.save(&meeting).unwrap();
    let texts = [
        (
            Speaker::Others,
            "Good morning, everyone. Before we start, here is a quick summary of where the release stands.",
        ),
        (Speaker::You, "Thanks. The tests pass, and car thick has reviewed the last change."),
        (Speaker::Others, "Great. What is still open?"),
        (Speaker::You, "Only the notes. I will write them after this call."),
    ];
    let lines: Vec<MeetingLine> = (0..count)
        .map(|index| {
            let (speaker, text) = texts[index % texts.len()];
            let start = index as f64 * 9.0;
            MeetingLine { speaker, start, end: start + 6.0, text: text.into() }
        })
        .collect();
    store.add(&lines, &meeting.id).unwrap();
    meeting
}

#[test]
fn takes_pictures_of_every_page() {
    let folder = usual_dictations();
    let meeting = add_meeting(folder.path(), "Zoom call", 0.0, 12);
    add_meeting(folder.path(), "Planning for January", 1.0, 3);
    let mut window = TestWindow::open(folder, &set_up(), 960.0, 660.0);
    window.save_picture("dark-dictations");
    for (pane, name) in [
        (Pane::Meetings, "dark-meetings"),
        (Pane::Vocabulary, "dark-vocabulary-empty"),
        (Pane::Models, "dark-models"),
        (Pane::Shortcuts, "dark-shortcuts"),
        (Pane::Settings, "dark-settings"),
    ] {
        window.go_to(pane);
        window.save_picture(name);
    }
    window.app().words.add("Karthik", &["car thick", "kartik"]);
    window.app().words.add("The Dev Labs", &[]);
    window.go_to(Pane::Vocabulary);
    window.save_picture("dark-vocabulary");
    window.app().meetings.open(meeting);
    window.go_to(Pane::Meetings);
    window.save_picture("dark-meeting");
    window.app().options.change(|settings| {
        settings.appearance = Appearance::Light;
        settings.accent_color = AccentColor::Teal;
    });
    for (pane, name) in
        [(Pane::Dictations, "light-dictations"), (Pane::Settings, "light-settings"), (Pane::Models, "light-models")]
    {
        window.go_to(pane);
        window.save_picture(name);
    }
}

#[test]
fn takes_a_picture_of_all_settings() {
    let mut window = TestWindow::with_size(&set_up(), 960.0, 1100.0);
    window.go_to(Pane::Settings);
    window.save_picture("dark-settings-whole");
    let row = window.harness.get_all_by_label("Theme").next().unwrap().rect();
    let choice = window.harness.get_by_label("Light").rect();
    assert!(choice.left() > row.right() && (choice.center().y - row.center().y).abs() < 4.0);
}

#[test]
fn shows_the_version_in_the_middle_of_the_sidebar() {
    let window = TestWindow::new(&Settings { sidebar_width: NARROWEST_SIDEBAR, ..set_up() });
    window.save_picture("dark-narrow-sidebar");
    let version = window.harness.get_by_label(concat!("v", env!("CARGO_PKG_VERSION"))).rect();
    assert!((version.center().x - NARROWEST_SIDEBAR / 2.0).abs() < 1.0);
}

#[test]
fn takes_pictures_of_the_first_steps() {
    let settings = Settings { is_set_up: false, ..set_up() };
    TestWindow::new(&settings).save_picture("dark-welcome");
    let light = Settings { appearance: Appearance::Light, ..settings };
    TestWindow::with_size(&light, 780.0, 540.0).save_picture("light-welcome-small");
    TestWindow::new(&set_up()).save_picture("dark-dictations-empty");
}

#[test]
fn says_where_the_desktop_watches_the_keys() {
    let mut window = TestWindow::new(&set_up());
    window.go_to(Pane::Shortcuts);
    assert!(window.has("Click a key to change it."));
    let commands = ["en", "ta", "meeting"].map(|name| format!("tom press {name}"));
    window.app().options.key_watcher = KeyWatcher::Commands(ShortcutAction::ALL.into_iter().zip(commands).collect());
    window.harness.run_ok();
    window.save_picture("dark-shortcuts-commands");
    assert!(window.has("Add shortcuts for these commands") && window.has("tom press meeting"));
    let chosen = [(ShortcutAction::DictateEnglish, "Alt+Super+E".to_owned())];
    window.app().options.key_watcher = KeyWatcher::Desktop(chosen.into());
    window.harness.run_ok();
    window.save_picture("dark-shortcuts-desktop");
    assert!(window.has("Your desktop watches these keys") && window.has("Alt+Super+E") && window.has("No key yet"));
}

#[test]
fn finds_and_deletes_dictations() {
    let mut window = TestWindow::open(usual_dictations(), &set_up(), 960.0, 900.0);
    assert!(window.has("Today") && window.has("Yesterday"));
    window.write_into("Search", "KARTHIK");
    assert!(window.has("The invoice is ready") && !window.has("Naalaikku"));
    window.write_into("Search", " nobody");
    assert!(window.has("Nothing found"));
    window.app().dictations.search.clear();
    window.harness.run_ok();
    window.click("Delete all dictations");
    window.click("Cancel");
    assert!(window.has("Naalaikku"));
    window.click("Delete all dictations");
    window.click("Delete All");
    assert!(window.has("Say something") && !window.has("Naalaikku"));
}

#[test]
fn learns_from_a_correction() {
    let folder = with_dictations(&[("Ask car thick about the server.", 0.0, Language::English)]);
    let mut window = TestWindow::open(folder, &set_up(), 960.0, 660.0);
    window.harness.get_by_label("Correct").click_accesskit();
    window.harness.run_ok();
    window.app().dictations.edit.draft = Some("Ask Karthik about the server.".into());
    window.harness.run_ok();
    window.save_picture("dark-correction");
    window.click("Save");
    assert!(window.has("Always write “Karthik” instead of “car thick”?"));
    window.save_picture("dark-offer");
    window.click("Always");
    let words = stores(window.folder.path()).vocabulary.load().unwrap();
    assert_eq!((words.words()[0].text.as_str(), words.words()[0].mistakes.join("")), ("Karthik", "car thick".into()));
    assert!(!window.has("Always write"));
}

#[test]
fn escape_loses_nothing_by_accident() {
    let folder = with_dictations(&[("Ask car thick.", 0.0, Language::English), ("Hello", 1.0, Language::English)]);
    let mut window = TestWindow::open(folder, &set_up(), 960.0, 660.0);
    window.harness.get_all_by_label("Correct").next().unwrap().click_accesskit();
    window.harness.run_ok();
    window.write_into("Search", "car");
    window.harness.key_press(egui::Key::Escape);
    window.harness.run_ok();
    assert!(window.app().dictations.edit.draft.is_some());
    window.click("Delete all dictations");
    window.harness.key_press(egui::Key::Escape);
    window.harness.run_ok();
    assert!(!window.has("Delete All") && window.app().dictations.edit.draft.is_some());
    window.harness.get_by_role_and_label(Role::MultilineTextInput, "Text").focus();
    window.harness.run_ok();
    window.harness.key_press(egui::Key::Escape);
    window.harness.run_ok();
    assert!(window.app().dictations.edit.draft.is_none() && window.has("Ask car thick."));
}

#[test]
fn puts_the_cursor_into_a_text_every_time() {
    let folder = with_dictations(&[("Ask car thick.", 0.0, Language::English)]);
    let mut window = TestWindow::open(folder, &set_up(), 960.0, 660.0);
    for _ in 0..2 {
        window.harness.get_by_label("Correct").click_accesskit();
        window.harness.run_ok();
        assert!(window.harness.get_by_role_and_label(Role::MultilineTextInput, "Text").is_focused());
        window.go_to(Pane::Settings);
        window.go_to(Pane::Dictations);
    }
}

#[test]
fn reaches_every_dictation_with_the_keyboard() {
    let texts: Vec<String> = (0..60).map(|number| format!("Dictation number {number}.")).collect();
    let texts: Vec<_> = texts.iter().map(|text| (text.as_str(), 0.0, Language::English)).collect();
    let mut window = TestWindow::open(with_dictations(&texts), &set_up(), 960.0, 660.0);
    assert!(window.has("number 0.") && !window.has("number 59."));
    window.harness.key_press(egui::Key::PageDown);
    window.harness.run_ok();
    assert!(!window.has("number 0."));
    // Three buttons for each dictation, and everything else in the window.
    for _ in 0..60 * 3 + 30 {
        window.harness.key_press(egui::Key::Tab);
        window.harness.run_ok();
        if window.has("number 59.") {
            return;
        }
    }
    panic!("the Tab key doesn't get to the last dictation");
}

#[test]
fn adds_a_word_with_the_keyboard() {
    let mut window = TestWindow::new(&set_up());
    window.click("Vocabulary");
    window.write_into("Word or name", "Postbox");
    window.write_into("Mistakes", "post box, post bugs");
    window.harness.key_press(egui::Key::Enter);
    window.harness.run_ok();
    assert!(window.has("Instead of post box, post bugs") && !window.has("No words yet"));
    window.click("Delete");
    assert!(window.has("No words yet"));
}

#[test]
fn opens_renames_and_leaves_a_meeting() {
    let folder = TemporaryFolder::new();
    add_meeting(folder.path(), "Zoom call", 0.0, 4);
    let mut window = TestWindow::open(folder, &set_up(), 960.0, 660.0);
    window.click("Meetings");
    window.click("Zoom call");
    assert!(window.has("Only the notes."));
    window.app().meetings.open.as_mut().unwrap().title = "Release".into();
    window.app().meetings.rename();
    window.click("All meetings");
    assert!(window.has("Release") && window.has("Recorded"));
    window.click("Release");
    window.click("Delete");
    window.harness.get_all_by_label("Delete").last().unwrap().click();
    window.harness.run_ok();
    assert!(window.has("No meetings yet"));
}

#[test]
fn says_what_is_still_happening_to_a_meeting() {
    let folder = TemporaryFolder::new();
    let (first, second) = (add_meeting(folder.path(), "First", 0.0, 4), add_meeting(folder.path(), "Second", 0.0, 2));
    let store = stores(folder.path()).meetings;
    let _recording = store.mark_as_recording(&second.id).unwrap();
    let mut writing = store.mark_as_recording(&first.id).unwrap();
    writing.change_to_writing();
    let mut window = TestWindow::open(folder, &set_up(), 960.0, 660.0);
    window.click("Meetings");
    assert!(window.has("Stop Recording") && window.has("Recording") && window.has("Still writing"));
    window.save_picture("dark-meetings-at-work");
    window.click("First");
    assert!(window.has("Still writing") && !window.has("Stop") && !window.has("Delete"));
    drop(writing);
    window.app().meetings.load();
    window.harness.run_ok();
    assert!(
        window.has("Delete") && window.has("Tom was ended before it had written everything, so the end is missing.")
    );
    window.save_picture("dark-meeting-cut-off");
    window.click("All meetings");
    assert!(window.has("Cut off"));
    window.click("Second");
    assert!(window.has("Stop") && !window.has("Delete"));
}

#[test]
fn draws_only_what_can_be_seen_of_a_long_meeting() {
    let folder = TemporaryFolder::new();
    let meeting = add_meeting(folder.path(), "Long", 0.0, 1200);
    let mut window = TestWindow::open(folder, &set_up(), 960.0, 660.0);
    window.app().meetings.open(meeting);
    window.go_to(Pane::Meetings);
    for _ in 0..60 {
        window.harness.step();
    }
    let drawn = window.harness.query_all_by_label("Correct").count();
    assert!((3..20).contains(&drawn), "{drawn} paragraphs are drawn");
    window.click("Scroll to the bottom");
    window.harness.run_steps(120);
    assert!(window.has("Scroll to the top") && !window.has("Scroll to the bottom"));
    window.save_picture("dark-long-meeting");
}

#[test]
fn changes_settings() {
    let mut window = TestWindow::with_size(&set_up(), 960.0, 1400.0);
    window.click("Settings");
    window.click("Show the time");
    window.click("Violet");
    window.click("Light");
    window.click("Bottom left");
    let settings = stores(window.folder.path()).settings.load();
    assert!(settings.badge_shows_time && settings.accent_color == AccentColor::Violet);
    assert_eq!(settings.appearance, Appearance::Light);
    assert_eq!(settings.badge_position, tom_core::badge_position::BadgePosition::BottomLeft);
    window.click("Keep dictations");
    window.save_picture("light-menu");
    window.click("Until I delete them");
    assert_eq!(stores(window.folder.path()).settings.load().history_length, HistoryLength::Forever);
}

#[test]
fn asks_before_a_shorter_history_deletes_anything() {
    let folder = with_dictations(&[("Old.", 20.0, Language::English), ("New.", 0.0, Language::English)]);
    let mut window = TestWindow::open(folder, &set_up(), 960.0, 1400.0);
    window.click("Settings");
    for (answer, length, count) in [("Cancel", HistoryLength::Month, 2), ("Delete", HistoryLength::Week, 1)] {
        window.click("Keep dictations");
        window.click("For 7 days");
        assert!(window.has("Delete 1 older dictations?"));
        window.click(answer);
        let stores = stores(window.folder.path());
        assert_eq!((stores.settings.load().history_length, stores.history.all().unwrap().len()), (length, count));
    }
}

#[test]
fn shows_that_an_update_waits() {
    let mut window = TestWindow::with_size(&set_up(), 960.0, 1560.0);
    let hear = |window: &mut TestWindow, status: UpdateStatus| {
        window.update(Update::WaitingApp(WindowUpdate::UpdateStatus(status.line())));
    };
    window.click("Settings");
    assert!(window.has("Check for Updates"));
    hear(&mut window, UpdateStatus::Downloading("9.0.0".into(), 40));
    assert!(window.has("Downloading Tom 9.0.0: 40%") && !window.has("Check for Updates"));
    hear(&mut window, UpdateStatus::Failed("Tom can’t reach the server.".into()));
    assert!(window.has("Tom can’t reach the server.") && window.has("Check for Updates") && !window.has("Update to"));
    window.click("Dictations");
    hear(&mut window, UpdateStatus::Ready("9.0.0".into()));
    window.click("Update to 9.0.0");
    assert!(window.has("Restart to Update") && window.has("What’s New"));
    window.save_picture("dark-update");
    window.click(if cfg!(target_os = "linux") { "Look for updates" } else { "Update automatically" });
    assert!(!stores(window.folder.path()).settings.load().updates_itself);
    hear(&mut window, UpdateStatus::Available("9.0.0".into()));
    assert!(window.has("Open Download Page") && !window.has("Restart to Update"));
}

#[test]
fn scrolls_to_the_updates() {
    let mut window = TestWindow::with_size(&set_up(), 960.0, 500.0);
    let is_visible = |window: &TestWindow| window.harness.get_by_label("Check for Updates").rect().bottom() < 500.0;
    // The first visit is drawn twice.
    window.update(Update::WaitingApp(WindowUpdate::ShowUpdates));
    window.harness.run_ok();
    assert!(is_visible(&window));
    let mut window = TestWindow::with_size(&set_up(), 960.0, 500.0);
    window.click("Settings");
    assert!(!is_visible(&window));
    window.click("Dictations");
    window.update(Update::WaitingApp(WindowUpdate::ShowUpdates));
    window.harness.run_ok();
    assert!(is_visible(&window));
}

/// Puts empty files in place of the voice.
fn with_voice() -> TemporaryFolder {
    let folder = TemporaryFolder::new();
    let voice = stores(folder.path()).voice;
    fs::create_dir(voice.model().parent().unwrap()).unwrap();
    for file in [voice.config(), voice.tokenizer(), voice.speaker(), voice.model()] {
        fs::write(file, "").unwrap();
    }
    folder
}

#[test]
fn keeps_agents_away_until_the_user_wants_them() {
    let mut window = TestWindow::with_size(&set_up(), 960.0, 1400.0);
    window.click("Settings");
    assert!(window.has("Let coding agents talk to you") && window.has("Download 65 MB") && !window.has("Agents"));
    window.save_picture("dark-experiments");
    let mut window = TestWindow::open(with_voice(), &set_up(), 960.0, 1400.0);
    window.click("Settings");
    window.click("Let coding agents talk to you");
    assert!(stores(window.folder.path()).settings.load().agents.may_speak);
    window.click("Agents");
    assert!(window.has("Copy Prompt") && window.has("Nothing yet."));
    stores(window.folder.path()).agent_messages.add(AgentMessage::new("Codex", None, "Hello.")).unwrap();
    wait_for(&mut window, "Hello.");
    window.click("Settings");
    window.click("Let coding agents talk to you");
    assert!(!window.has("Agents"));
    window.click("Remove the voice and all messages");
    window.save_picture("dark-remove-voice");
    window.click("Remove");
    assert!(window.has("Download 65 MB") && !window.has("Remove the voice"));
    let stores = stores(window.folder.path());
    assert!(!stores.voice.exist() && !stores.agent_messages.file().exists());
}

#[test]
fn lets_agents_transcribe_without_a_voice() {
    let mut window = TestWindow::with_size(&set_up(), 960.0, 1400.0);
    window.click("Settings");
    window.click("Let coding agents transcribe");
    let agents = stores(window.folder.path()).settings.load().agents;
    assert!(agents.may_transcribe && !agents.may_speak);
    window.save_picture("dark-experiments-transcribe");
    window.click("Agents");
    assert!(window.has("Copy Prompt") && !window.has("How they talk") && !window.has("What they said"));
    window.save_picture("dark-agents-transcribe");
    window.click("Settings");
    window.click("Let coding agents transcribe");
    assert!(!window.has("Agents"));
}

/// Agents speak whenever they want, and the window looks for it once in a while.
fn wait_for(window: &mut TestWindow, text: &str) {
    for _ in 0..50 {
        if window.has(text) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        window.harness.run_ok();
    }
    panic!("“{text}” doesn't appear");
}

#[test]
fn turns_agents_on_when_the_voice_has_arrived() {
    let mut window = TestWindow::with_size(&set_up(), 960.0, 1400.0);
    window.click("Settings");
    window.app().agents.voice = VoiceState::Downloading(0.4);
    window.harness.run_ok();
    window.save_picture("dark-voice-download");
    assert!(window.has("Cancel") && !window.app().may_close());
    window.harness.run_ok();
    assert!(window.has("The voice isn’t ready yet"));
    window.click("Keep the Window Open");
    window.update(Update::Voice(VoiceUpdate::Ended(Ok(()))));
    assert!(window.has("Agents") && stores(window.folder.path()).settings.load().agents.may_speak);
    // Late news of a download that was cancelled.
    window.app().agents.voice = VoiceState::Missing;
    window.update(Update::Voice(VoiceUpdate::Ended(Ok(()))));
    assert_eq!(window.app().agents.voice, VoiceState::Missing);
}

#[test]
fn keeps_what_the_user_wrote_when_the_window_closes() {
    let settings = Settings { agents: AgentSettings { may_speak: true, ..Default::default() }, ..set_up() };
    let mut window = TestWindow::with_size(&settings, 780.0, 1100.0);
    window.click("Agents");
    window.write_into("Anything else", "Be dry.");
    assert!(window.app().may_close());
    assert_eq!(stores(window.folder.path()).settings.load().agents.wishes, "Be dry.");
}

#[test]
fn can_always_turn_agents_off() {
    // Somebody may delete the voice by hand, and still has to be able to turn it off.
    let settings = Settings { agents: AgentSettings { may_speak: true, ..Default::default() }, ..set_up() };
    let mut window = TestWindow::with_size(&settings, 960.0, 1400.0);
    window.click("Settings");
    assert!(window.has("Download 65 MB"));
    window.click("Let coding agents talk to you");
    assert!(!stores(window.folder.path()).settings.load().agents.may_speak);
}

#[test]
fn shows_what_agents_said() {
    let folder = with_voice();
    let messages = stores(folder.path()).agent_messages;
    let quiet = AgentMessage::new("Codex", Some("gpt-5.5-codex".into()), "I need your decision about the database.");
    for message in [
        quiet.clone(),
        AgentMessage::new("Visual Studio Code Insiders", Some("m".repeat(40)), "This one has long names."),
        AgentMessage::new("Claude Code", Some("claude-opus-5-6".into()), "The release is out, and all the tests pass."),
    ] {
        messages.add(message).unwrap();
    }
    messages.finish(&quiet.id, Some("You may have missed this. The microphone was in use.")).unwrap();
    let settings = Settings { agents: AgentSettings { may_speak: true, ..Default::default() }, ..set_up() };
    let mut window = TestWindow::open(folder, &settings, 780.0, 1400.0);
    window.click("Agents");
    assert!(
        window.has("The release is out") && window.has("claude-opus-5-6") && window.has("The microphone was in use.")
    );
    window.save_picture("dark-agents");
    let (model, button) =
        (window.harness.get_by_label(&"m".repeat(40)).rect(), window.harness.get_by_label("Copy Prompt").rect());
    assert!(model.right() < button.right(), "long names stay inside the card");
    window.click("Delete all messages");
    window.click("Delete All");
    assert!(window.has("Nothing yet.") && stores(window.folder.path()).agent_messages.all().unwrap().is_empty());
}

#[test]
fn lets_the_user_say_how_agents_talk() {
    let settings = Settings { agents: AgentSettings { may_speak: true, ..Default::default() }, ..set_up() };
    let mut window = TestWindow::with_size(&settings, 960.0, 1250.0);
    window.click("Agents");
    window.click("A few");
    window.write_into("Your name", "Akhshy");
    window.harness.key_press(egui::Key::Enter);
    window.harness.run_ok();
    let saved = stores(window.folder.path()).settings.load().agents;
    assert_eq!((saved.length, saved.user_name.as_str()), (MessageLength::FewSentences, "Akhshy"));
    window.write_into("Anything else", "Be dry.");
    window.click("Dictations");
    assert_eq!(stores(window.folder.path()).settings.load().agents.wishes, "Be dry.");
    window.click("Agents");
    window.write_into("Word", "Akhshy");
    window.write_into("Sounds like", "ˈʌkʃeɪ");
    window.click("Add");
    assert!(window.has("ordinary English letters"));
    window.app().agents.word.clear();
    window.app().agents.sound.clear();
    window.harness.run_ok();
    assert!(!window.has("ordinary English letters"));
    for (word, sound) in [("Akhshy", "Akshay"), ("nginx", "engine x")] {
        window.write_into("Word", word);
        window.write_into("Sounds like", sound);
        window.click("Add");
    }
    window.save_picture("dark-agents-words");
    assert!(window.has("Sounds like Akshay") && window.has("Sounds like engine x"));
    window.harness.get_all_by_label("Delete").next().unwrap().click();
    window.harness.run_ok();
    let known = stores(window.folder.path()).settings.load().agents;
    assert_eq!(known.pronounced("Akhshy, nginx is up."), "Akshay, nginx is up.");
}

#[test]
fn shows_letters_that_its_own_typeface_does_not_have() {
    let folder = with_dictations(&[("நாளைக்கு client call இருக்கு. 明日 και αύριο.", 0.0, Language::Tanglish)]);
    let window = TestWindow::open(folder, &set_up(), 960.0, 400.0);
    window.save_picture("dark-other-letters");
}

#[test]
fn takes_no_files_from_an_installed_tom() {
    let home = std::env::var_os("TOM_HOME").expect("Cargo gives the tests a home of their own");
    assert!(Path::new(&home).components().any(|part| part.as_os_str() == "target"));
    drop(fs::create_dir_all(home));
}
