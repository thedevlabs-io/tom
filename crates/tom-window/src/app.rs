use std::sync::mpsc::Receiver;
use std::time::Duration;

use egui::{
    Align, Align2, Area, Context, CursorIcon, Frame, Id, Layout, Margin, Order, Rect, Response, Role, Sense, Ui,
    UiBuilder, WidgetInfo, pos2, vec2,
};
use tom_core::accent_color::AccentColor;
use tom_core::agent_messages::AgentMessages;
use tom_core::dictation_history::DictationHistory;
use tom_core::helper_event::{WindowRequest, WindowUpdate};
use tom_core::meeting_store::MeetingStore;
use tom_core::settings::{Appearance, SettingsStore, USUAL_SIDEBAR_WIDTH};
use tom_core::update::{CURRENT_VERSION, UpdateStatus};
use tom_core::vocabulary::VocabularyStore;
use tom_core::voice_files::VoiceFiles;

use crate::agents::Agents;
use crate::components::{Answer, built_by, confirmation, line};
use crate::dictations::Dictations;
use crate::meetings::Meetings;
use crate::models::Models;
use crate::options::Options;
use crate::pages;
use crate::pictures;
use crate::shapes;
use crate::theme::{CARD_CORNER, CONTROL_CORNER, NARROWEST_SIDEBAR, Theme, WIDEST_SIDEBAR, sans};
use crate::updates::{Update, Updater, tell_waiting_app};
use crate::vocabulary::Words;

/// In seconds.
const NOTICE_TIME: f64 = 6.0;
/// On a Mac, the buttons of the window are above the sidebar.
const TOP_OF_SIDEBAR: f32 = if cfg!(target_os = "macos") { 58.0 } else { 26.0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Dictations,
    Meetings,
    Vocabulary,
    /// Only while the user lets agents speak.
    Agents,
    Models,
    Shortcuts,
    Settings,
}

impl Pane {
    const ALL: [Self; 7] = [
        Self::Dictations,
        Self::Meetings,
        Self::Vocabulary,
        Self::Agents,
        Self::Models,
        Self::Shortcuts,
        Self::Settings,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Dictations => "Dictations",
            Self::Meetings => "Meetings",
            Self::Vocabulary => "Vocabulary",
            Self::Agents => "Agents",
            Self::Models => "Models",
            Self::Shortcuts => "Shortcuts",
            Self::Settings => "Settings",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Dictations => shapes::WAVEFORM,
            Self::Meetings => shapes::PEOPLE,
            Self::Vocabulary => shapes::BOOK,
            Self::Agents => shapes::BOT,
            Self::Models => shapes::CPU,
            Self::Shortcuts => shapes::COMMAND,
            Self::Settings => shapes::SLIDERS,
        }
    }
}

/// Where the window finds what it shows.
pub struct Stores {
    pub settings: SettingsStore,
    pub history: DictationHistory,
    pub meetings: MeetingStore,
    pub vocabulary: VocabularyStore,
    pub agent_messages: AgentMessages,
    pub voice: VoiceFiles,
}

impl Stores {
    pub fn standard() -> Self {
        Self {
            settings: SettingsStore::standard(),
            history: DictationHistory::standard(),
            meetings: MeetingStore::standard(),
            vocabulary: VocabularyStore::standard(),
            agent_messages: AgentMessages::standard(),
            voice: VoiceFiles::standard(),
        }
    }
}

/// Everything in Tom's window.
pub struct App {
    pub pane: Pane,
    pub dictations: Dictations,
    pub meetings: Meetings,
    pub words: Words,
    pub agents: Agents,
    pub models: Models,
    pub options: Options,
    /// Shown for a moment at the bottom of the window, until this time.
    notice: Option<(String, f64)>,
    is_confirming_close: bool,
    /// What the desktop said about it, if the toolkit doesn't know.
    prefers_dark: Option<bool>,
    pub update_status: UpdateStatus,
    /// Whether the page Settings has to scroll to the updates.
    pub scrolls_to_updates: bool,
    updates: Receiver<Update>,
}

/// What the window itself has to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    ComeToFront,
    Close,
}

impl App {
    /// `wake` is called from other threads when there is something for `take_updates`.
    pub fn new(wake: impl Fn() + Send + Sync + 'static, stores: Stores) -> (Self, Updater) {
        let (updater, receiver) = Updater::new(wake);
        let options = Options::new(stores.settings, stores.history.clone(), updater.clone());
        let app = Self {
            pane: Pane::Dictations,
            dictations: Dictations::new(stores.history, options.settings.history_length),
            meetings: Meetings::new(stores.meetings, stores.vocabulary.clone()),
            words: Words::new(stores.vocabulary),
            agents: Agents::new(stores.voice, stores.agent_messages, &options.settings, updater.clone()),
            models: Models::new(updater.clone()),
            options,
            notice: None,
            is_confirming_close: false,
            prefers_dark: None,
            update_status: UpdateStatus::default(),
            scrolls_to_updates: false,
            updates: receiver,
        };
        (app, updater)
    }

    /// Before a page or the window goes away. What can't be saved stays open.
    pub fn save_drafts(&mut self) {
        self.dictations.leave_edit();
        self.meetings.leave_edit();
        self.agents.save_manners(&mut self.options);
    }

    pub fn go_to(&mut self, pane: Pane) {
        if self.pane != pane {
            self.save_drafts();
            self.options.stop_picking();
            self.pane = pane;
        }
    }

    fn show_updates(&mut self) {
        self.go_to(Pane::Settings);
        self.scrolls_to_updates = true;
    }

    /// Whether the window may close now. Otherwise it asks the user.
    pub fn may_close(&mut self) -> bool {
        self.save_drafts();
        self.is_confirming_close = self.models.is_busy() || self.agents.is_downloading();
        !self.is_confirming_close
    }

    // MARK: - Updates

    pub fn take_updates(&mut self, now: f64) -> Vec<WindowAction> {
        let mut actions = Vec::new();
        while let Ok(update) = self.updates.try_recv() {
            actions.extend(self.take(update, now));
        }
        actions
    }

    #[cfg(test)]
    pub fn take_now(&mut self, update: Update) {
        self.take(update, 0.0);
    }

    pub fn show_notice_since(&mut self, text: String, now: f64) {
        self.notice = Some((text, now + NOTICE_TIME));
    }

    fn take(&mut self, update: Update, now: f64) -> Option<WindowAction> {
        match update {
            Update::WaitingApp(WindowUpdate::DictationsChanged) => self.dictations.load(),
            Update::WaitingApp(WindowUpdate::MeetingsChanged) => self.meetings.load(),
            Update::WaitingApp(WindowUpdate::ComeToFront) => return Some(WindowAction::ComeToFront),
            Update::WaitingApp(WindowUpdate::KeysChosen) => self.options.look_up_key_watcher(),
            Update::WaitingApp(WindowUpdate::ShowModels) => {
                self.go_to(Pane::Models);
                return Some(WindowAction::ComeToFront);
            }
            Update::WaitingApp(WindowUpdate::ShowUpdates) => {
                self.show_updates();
                return Some(WindowAction::ComeToFront);
            }
            Update::WaitingApp(WindowUpdate::Notice(text)) => self.show_notice_since(text, now),
            Update::WaitingApp(WindowUpdate::UpdateStatus(line)) => {
                self.update_status = UpdateStatus::from_line(&line).unwrap_or_default();
            }
            Update::TomQuit => {
                self.save_drafts();
                return Some(WindowAction::Close);
            }
            Update::Permissions(permissions) => self.options.use_permissions(permissions),
            Update::PrefersDark(is_dark) => self.prefers_dark = Some(is_dark),
            Update::KeyWatcher(watcher) => self.options.key_watcher = watcher,
            Update::AgentsSpoke => self.agents.load(),
            Update::Voice(update) => {
                if self.agents.handle(update) {
                    // Whoever downloads the voice wants to hear it.
                    self.options.change(|settings| settings.agents.may_speak = true);
                    self.agents.watch();
                }
            }
            Update::Download(model, update) => {
                if let Some(ready) = self.models.handle(model, update) {
                    // Whoever downloads a model wants to use it.
                    self.options.change(|settings| settings.use_model(ready));
                    tell_waiting_app(&WindowRequest::UseNewShortcuts);
                }
            }
        }
        None
    }

    /// Corrections can also change texts that are already on the screen.
    pub fn use_changed_vocabulary(&mut self, has_changed: bool) {
        if has_changed {
            self.meetings.load();
        }
    }

    // MARK: - Window

    /// Returns whether the user wants to close the window now.
    pub fn show(&mut self, ui: &mut Ui) -> bool {
        self.apply_theme(ui);
        let theme = Theme::of(ui);
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme.background);
        if self.options.settings.is_set_up {
            let width = self.options.settings.sidebar_width.clamp(NARROWEST_SIDEBAR, WIDEST_SIDEBAR);
            let (side, page) = ui.max_rect().split_left_right_at_x(ui.max_rect().left() + width);
            self.show_page(&mut ui.new_child(UiBuilder::new().id_salt("page").max_rect(page)));
            self.show_sidebar(&mut ui.new_child(UiBuilder::new().id_salt("sidebar").max_rect(side)));
            self.show_edge(ui, side);
        } else {
            pages::welcome::show(ui, self);
        }
        self.show_notice(ui);
        self.confirm_close(ui)
    }

    fn apply_theme(&self, ui: &Ui) {
        Theme::new(self.is_dark(ui.ctx()), self.options.settings.accent_color).apply(ui.ctx());
    }

    pub fn is_dark(&self, context: &Context) -> bool {
        match self.options.settings.appearance {
            Appearance::System => {
                let known = context.input(|input| input.raw.system_theme).map(|theme| theme == egui::Theme::Dark);
                known.or(self.prefers_dark).unwrap_or(true)
            }
            Appearance::Light => false,
            Appearance::Dark => true,
        }
    }

    fn show_page(&mut self, ui: &mut Ui) {
        match self.pane {
            Pane::Dictations => pages::dictations::show(ui, self),
            Pane::Meetings => pages::meetings::show(ui, self),
            Pane::Vocabulary => pages::vocabulary::show(ui, self),
            Pane::Agents => pages::agents::show(ui, self),
            Pane::Models => pages::models::show(ui, self),
            Pane::Shortcuts => pages::shortcuts::show(ui, self),
            Pane::Settings => pages::settings::show(ui, self),
        }
    }

    fn confirm_close(&mut self, ui: &Ui) -> bool {
        if !self.is_confirming_close {
            return false;
        }
        let text = "If you close Tom’s window now, the download stops. You can continue it later.";
        let title = if self.models.is_busy() { "A model isn’t ready yet" } else { "The voice isn’t ready yet" };
        let answer = confirmation(ui, title, text, "Keep the Window Open", "Stop and Close");
        self.is_confirming_close = answer.is_none();
        answer == Some(Answer::No)
    }

    fn show_notice(&mut self, ui: &Ui) {
        let now = ui.input(|input| input.time);
        self.notice.take_if(|(_, end)| *end <= now);
        let Some((text, end)) = &self.notice else { return };
        ui.ctx().request_repaint_after(Duration::from_secs_f64(end - now));
        let theme = Theme::of(ui);
        let page = Area::new(Id::unique("notice")).order(Order::Foreground).interactable(false);
        page.anchor(Align2::CENTER_BOTTOM, vec2(0.0, -22.0)).show(ui.ctx(), |ui| {
            Frame::new().fill(theme.text).corner_radius(CARD_CORNER).inner_margin(Margin::symmetric(18, 11)).show(
                ui,
                |ui| {
                    ui.set_max_width(520.0);
                    crate::components::label(ui, text, sans(13.0).medium(), theme.background);
                },
            );
        });
    }

    // MARK: - Sidebar

    fn show_sidebar(&mut self, ui: &mut Ui) {
        let theme = Theme::of(ui);
        let place = ui.max_rect();
        ui.painter().rect_filled(place, 0.0, theme.sidebar);
        let inside = place.shrink2(vec2(12.0, 0.0));
        let top = inside.with_min_y(place.top() + TOP_OF_SIDEBAR);
        let mut upper = ui.new_child(UiBuilder::new().max_rect(top).layout(Layout::top_down(Align::Min)));
        show_name(&mut upper, self.options.settings.accent_color);
        upper.add_space(22.0);
        let may_agents_speak = self.options.settings.agents.may_speak;
        for pane in Pane::ALL.into_iter().filter(|&pane| pane != Pane::Agents || may_agents_speak) {
            if self.show_item(&mut upper, pane) {
                self.go_to(pane);
            }
            upper.add_space(4.0);
        }
        let maker = Rect::from_min_size(pos2(inside.left() + 8.0, place.bottom() - 68.0), vec2(130.0, 36.0));
        built_by(&mut ui.new_child(UiBuilder::new().id_salt("maker").max_rect(maker)));
        let version = inside.with_min_y(place.bottom() - 22.0);
        let layout = Layout::top_down(Align::Center);
        let mut bottom = ui.new_child(UiBuilder::new().id_salt("version").max_rect(version).layout(layout));
        let ink = theme.muted.gamma_multiply(0.75);
        line(&mut bottom, &format!("v{CURRENT_VERSION}"), sans(10.0).letters(0.4), ink);
        if let Some(version) = self.update_status.waiting_version().map(str::to_owned) {
            let place = Rect::from_min_size(pos2(inside.left(), place.bottom() - 116.0), vec2(inside.width(), 34.0));
            if update_button(&mut ui.new_child(UiBuilder::new().id_salt("update").max_rect(place)), &version).clicked()
            {
                self.show_updates();
            }
        }
    }

    fn show_item(&self, ui: &mut Ui, pane: Pane) -> bool {
        let theme = Theme::of(ui);
        let is_selected = self.pane == pane;
        let (place, response) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, is_selected, pane.name()));
        let surface = if is_selected {
            theme.selected
        } else if response.hovered() || response.has_focus() {
            theme.raised.gamma_multiply(0.6)
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter().rect_filled(place, CONTROL_CORNER, surface);
        let ink = if is_selected { theme.accent } else { theme.muted };
        pictures::icon(ui, pane.icon(), 15.0, place.left_center() + vec2(19.0, 0.0), ink);
        let ink = if is_selected { theme.text } else { theme.muted };
        let text = ui.painter().layout_job(sans(13.5).medium().job(pane.name(), ink));
        ui.painter().galley(pos2(place.left() + 39.0, place.center().y - text.size().y / 2.0), text, ink);
        if pane == Pane::Meetings && self.meetings.is_recording() {
            ui.painter().circle_filled(place.right_center() - vec2(13.5, 0.0), 3.5, theme.accent);
        }
        response.clicked()
    }

    /// The line beside the sidebar. Dragging it changes the width, and a double click brings back the usual one.
    fn show_edge(&mut self, ui: &mut Ui, side: Rect) {
        let theme = Theme::of(ui);
        let line = Rect::from_min_max(pos2(side.right() - 1.0, side.top()), side.max);
        ui.painter().rect_filled(line, 0.0, theme.border);
        let edge =
            ui.interact(line.expand2(vec2(5.0, 0.0)), Id::unique("edge of the sidebar"), Sense::click_and_drag());
        let edge = edge.on_hover_and_drag_cursor(CursorIcon::ResizeColumn);
        if edge.double_clicked() {
            self.options.change(|settings| settings.sidebar_width = USUAL_SIDEBAR_WIDTH);
        } else if let Some(pointer) = edge.interact_pointer_pos().filter(|_| edge.dragged()) {
            self.options.settings.sidebar_width = (pointer.x - side.left()).clamp(NARROWEST_SIDEBAR, WIDEST_SIDEBAR);
        } else if edge.drag_stopped() {
            self.options.change(|_| {});
        }
    }
}

/// Says above the maker that a newer version waits.
fn update_button(ui: &mut Ui, version: &str) -> Response {
    let theme = Theme::of(ui);
    let name = format!("Update to {version}");
    let (place, response) = ui.allocate_exact_size(ui.available_size(), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
    let surface = if response.hovered() || response.has_focus() { theme.raised } else { theme.selected };
    ui.painter().rect_filled(place, CONTROL_CORNER, surface);
    ui.painter().circle_filled(place.left_center() + vec2(19.0, 0.0), 3.5, theme.accent);
    let text = ui.painter().layout_job(sans(13.0).medium().job(&name, theme.text));
    ui.painter().galley(pos2(place.left() + 39.0, place.center().y - text.size().y / 2.0), text, theme.text);
    response
}

fn show_name(ui: &mut Ui, accent: AccentColor) {
    let theme = Theme::of(ui);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        let (place, _) = ui.allocate_exact_size(vec2(40.0, 30.0), Sense::hover());
        pictures::logo(ui, &shapes::LOGO, 30.0, place.left_center() + vec2(15.0, 0.0), accent);
        line(ui, "Tom", sans(17.0).semibold().letters(-0.3), theme.text);
    });
}
