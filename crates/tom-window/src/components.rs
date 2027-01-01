//! The parts that the pages are made of.

use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Id, Key, Label, Layout, Margin, Modal, Popup, Pos2, Rect,
    Response, Role, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use tom_core::accent_color::AccentColor;
use tom_system::desktop;

use crate::pictures;
use crate::shapes;
use crate::theme::{CARD_CORNER, CONTROL_CORNER, Font, MARK_CORNER, Theme, mono, sans};

// MARK: - Texts

pub fn label(ui: &mut Ui, text: &str, font: Font, color: Color32) -> Response {
    ui.add(Label::new(font.job(text, color)).wrap())
}

/// Stays on one line, however long it is.
pub fn line(ui: &mut Ui, text: &str, font: Font, color: Color32) -> Response {
    ui.add(Label::new(font.job(text, color)).extend())
}

/// A text that the user can select and copy.
pub fn selectable(ui: &mut Ui, text: &str, font: Font, color: Color32) -> Response {
    ui.add(Label::new(font.job(text, color)).wrap().selectable(true))
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.add_space(26.0);
    line(ui, text, sans(13.0).medium(), Theme::of(ui).muted);
    ui.add_space(10.0);
}

pub fn problem_label(ui: &mut Ui, text: &str) {
    let theme = Theme::of(ui);
    ui.horizontal(|ui| {
        let (place, _) = ui.allocate_exact_size(vec2(20.0, 17.0), Sense::hover());
        pictures::icon(ui, shapes::ALERT, 14.0, place.left_center() + vec2(7.0, 0.0), theme.danger);
        label(ui, text, sans(12.5), theme.danger);
    });
}

const TAG_MARGIN: i8 = 7;

pub fn tag_width(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_job(mono(11.0).job(text, Color32::PLACEHOLDER)).size().x + 2.0 * f32::from(TAG_MARGIN)
}

pub fn tag(ui: &mut Ui, text: &str, is_highlighted: bool) {
    let theme = Theme::of(ui);
    let (ink, surface) =
        if is_highlighted { (theme.accent_text, theme.accent_soft) } else { (theme.muted, theme.raised) };
    Frame::new()
        .fill(surface)
        .corner_radius(MARK_CORNER)
        .inner_margin(Margin::symmetric(TAG_MARGIN, 2))
        .show(ui, |ui| line(ui, text, mono(11.0), ink));
}

/// A key as it looks on a keyboard.
pub fn keycap(ui: &mut Ui, name: &str, is_active: bool, sense: Sense) -> Response {
    let theme = Theme::of(ui);
    let (ink, surface, edge) = if is_active {
        (theme.accent_text, theme.accent_soft, theme.accent)
    } else {
        (theme.text, theme.raised, theme.border)
    };
    let text = ui.painter().layout_job(sans(13.0).medium().job(name, ink));
    let (place, response) = ui.allocate_exact_size(vec2((text.size().x + 22.0).max(34.0), 30.0), sense);
    if !is_active {
        ui.painter().rect_filled(place.translate(vec2(0.0, 1.5)), CONTROL_CORNER, Color32::from_black_alpha(51));
    }
    surface_with_edge(ui, place, surface, edge);
    ui.painter().galley(centered(place, text.size()), text, ink);
    show_focus(ui, &response, place);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
    response
}

// MARK: - Surfaces

fn surface_with_edge(ui: &Ui, place: Rect, surface: Color32, edge: Color32) {
    ui.painter().rect(place, CONTROL_CORNER, surface, Stroke::new(1.0, edge), StrokeKind::Inside);
}

pub fn card<R>(ui: &mut Ui, padding: i8, content: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let theme = Theme::of(ui);
    Frame::new()
        .fill(theme.card)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CARD_CORNER)
        .inner_margin(Margin::same(padding - 1))
        .show(ui, content)
}

fn centered(place: Rect, size: Vec2) -> Pos2 {
    Align2::CENTER_CENTER.align_size_within_rect(size, place).min
}

/// For people who move around with the Tab key.
fn show_focus(ui: &Ui, response: &Response, place: Rect) {
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if response.has_focus() {
        let edge = Stroke::new(2.0, Theme::of(ui).accent);
        ui.painter().rect_stroke(place.expand(2.0), CONTROL_CORNER + 2, edge, StrokeKind::Outside);
    }
}

// MARK: - Buttons

pub fn filled_button(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::of(ui);
    let button = button(ui, text, sans(13.0).semibold(), theme.background, 16.0);
    let pressed = if button.response.is_pointer_button_down_on() { 0.8 } else { 1.0 };
    ui.painter().set(
        button.surface,
        egui::Shape::rect_filled(button.place, CONTROL_CORNER, theme.text.gamma_multiply(pressed)),
    );
    button.response
}

pub fn quiet_button(ui: &mut Ui, text: &str) -> Response {
    let theme = Theme::of(ui);
    let button = button(ui, text, sans(13.0).medium(), theme.text, 14.0);
    let surface = if button.response.is_pointer_button_down_on() { theme.raised } else { Color32::TRANSPARENT };
    let edge = Stroke::new(1.0, theme.border);
    let shape = egui::epaint::RectShape::new(button.place, CONTROL_CORNER, surface, edge, StrokeKind::Inside);
    ui.painter().set(button.surface, shape);
    button.response
}

struct Button {
    response: Response,
    place: Rect,
    /// Below the text, for the surface.
    surface: egui::layers::ShapeIdx,
}

fn button(ui: &mut Ui, text: &str, font: Font, ink: Color32, padding: f32) -> Button {
    let name = text.to_owned();
    let text = ui.painter().layout_job(font.job(text, ink));
    let (place, response) = ui.allocate_exact_size(vec2(text.size().x + 2.0 * padding, 34.0), Sense::click());
    let is_enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, is_enabled, &name));
    let surface = ui.painter().add(egui::Shape::Noop);
    ui.painter().galley(centered(place, text.size()), text, ink);
    show_focus(ui, &response, place);
    Button { response, place, surface }
}

pub fn icon_button(ui: &mut Ui, name: &str, icon: &'static str, ink: Color32) -> Response {
    icon_button_with_height(ui, name, icon, ink, 30.0)
}

pub fn icon_button_with_height(ui: &mut Ui, name: &str, icon: &'static str, ink: Color32, height: f32) -> Response {
    let (place, response) = ui.allocate_exact_size(vec2(30.0, height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let theme = Theme::of(ui);
    let ink = if response.hovered() && ink == theme.muted { theme.text } else { ink };
    pictures::icon(ui, icon, 15.0, place.center(), ink);
    show_focus(ui, &response, place);
    response.on_hover_text(name)
}

/// Buttons that appear with the pointer, or when the user comes to them with the keyboard. For screen readers they are always
/// there. `buttons` returns whether one of them has the focus.
pub fn show_when_needed(ui: &mut Ui, id: Id, is_hovered: bool, buttons: impl FnOnce(&mut Ui) -> bool) {
    let was_focused = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    ui.set_opacity(if is_hovered || was_focused { 1.0 } else { 0.0 });
    let has_focus = buttons(ui);
    if has_focus != was_focused {
        ui.data_mut(|data| data.insert_temp(id, has_focus));
        ui.ctx().request_repaint();
    }
}

/// One of a few choices, all visible. Returns the one that was clicked.
pub fn choice<T: Copy + PartialEq>(ui: &mut Ui, selection: T, options: &[(T, &str)]) -> Option<T> {
    let theme = Theme::of(ui);
    let mut chosen = None;
    let widths = options
        .iter()
        .map(|(_, name)| ui.painter().layout_job(sans(13.0).medium().job(name, theme.text)).size().x + SEGMENT_MARGINS);
    let size = vec2(widths.sum::<f32>() + SEGMENT_GAP * (options.len() + 1) as f32 + 2.0, 34.0);
    from_left_to_right(ui, size, |ui| {
        surface_with_edge(ui, ui.max_rect(), theme.card, theme.border);
        ui.spacing_mut().item_spacing.x = SEGMENT_GAP;
        ui.add_space(1.0);
        for &(value, name) in options {
            if segment(ui, name, value == selection).clicked() {
                chosen = Some(value);
            }
        }
    });
    chosen.filter(|value| *value != selection)
}

const SEGMENT_MARGINS: f32 = 26.0;
const SEGMENT_GAP: f32 = 2.0;

fn segment(ui: &mut Ui, name: &str, is_selected: bool) -> Response {
    let theme = Theme::of(ui);
    let ink = if is_selected { theme.text } else { theme.muted };
    let text = ui.painter().layout_job(sans(13.0).medium().job(name, ink));
    let (place, response) = ui.allocate_exact_size(vec2(text.size().x + SEGMENT_MARGINS, 28.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, is_selected, name));
    if is_selected {
        ui.painter().rect_filled(place, MARK_CORNER, theme.raised);
    }
    ui.painter().galley(centered(place, text.size()), text, ink);
    show_focus(ui, &response, place);
    response
}

/// Keeps the order of reading in a row of settings, which starts at the right.
fn from_left_to_right(ui: &mut Ui, size: Vec2, content: impl FnOnce(&mut Ui)) {
    let (place, _) = ui.allocate_exact_size(size, Sense::hover());
    content(&mut ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Center))));
}

/// One of many choices, in a menu. Returns the one that was clicked.
pub fn dropdown<T: Clone + PartialEq>(ui: &mut Ui, name: &str, selection: &T, options: &[(T, String)]) -> Option<T> {
    let theme = Theme::of(ui);
    let current = options.iter().find(|(value, _)| value == selection).map_or("", |(_, name)| name);
    let mut job = sans(13.0).medium().job(current, theme.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(240.0);
    let text = ui.painter().layout_job(job);
    let (place, response) = ui.allocate_exact_size(vec2(text.size().x + 45.0, 32.0), Sense::click());
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, true, name);
        info.current_text_value = Some(current.to_owned());
        info
    });
    surface_with_edge(ui, place, Color32::TRANSPARENT, theme.border);
    ui.painter().galley(pos2(place.left() + 14.0, centered(place, text.size()).y), text, theme.text);
    pictures::icon(ui, shapes::CHEVRON_DOWN, 12.0, place.right_center() - vec2(19.0, 0.0), theme.muted);
    show_focus(ui, &response, place);
    let mut chosen = None;
    Popup::menu(&response).gap(4.0).align(egui::RectAlign::BOTTOM_END).show(|ui| {
        for (value, name) in options {
            if menu_item(ui, name, value == selection).clicked() {
                chosen = Some(value.clone());
                ui.close();
            }
        }
    });
    chosen.filter(|value| value != selection)
}

fn menu_item(ui: &mut Ui, name: &str, is_selected: bool) -> Response {
    let theme = Theme::of(ui);
    let text = ui.painter().layout_job(sans(13.0).job(name, theme.text));
    let width = (text.size().x + 48.0).max(ui.available_width());
    let (place, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, is_selected, name));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(place, MARK_CORNER, theme.raised);
    }
    if is_selected {
        pictures::icon(ui, shapes::CHECK, 13.0, place.left_center() + vec2(17.0, 0.0), theme.text);
    }
    ui.painter().galley(pos2(place.left() + 32.0, centered(place, text.size()).y), text, theme.text);
    response
}

pub fn toggle(ui: &mut Ui, name: &str, is_on: bool) -> Response {
    let theme = Theme::of(ui);
    let (place, response) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Switch, true, is_on, name));
    let track = if is_on { theme.accent } else { theme.border };
    ui.painter().rect_filled(place, CornerRadius::same(11), track);
    let share = ui.ctx().animate_bool_with_time(response.id, is_on, 0.12);
    let knob = pos2(place.left() + 11.0 + 16.0 * share, place.center().y);
    ui.painter().circle_filled(knob, 9.0, Color32::WHITE);
    show_focus(ui, &response, place);
    response
}

/// The colours to choose from.
pub fn color_choice(ui: &mut Ui, selection: AccentColor) -> Option<AccentColor> {
    let theme = Theme::of(ui);
    let mut chosen = None;
    let (side, gap, count) = (26.0, 6.0, AccentColor::ALL.len() as f32);
    from_left_to_right(ui, vec2(side * count + gap * (count - 1.0), side), |ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for option in AccentColor::ALL {
            let (place, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
            response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, option == selection, option.name()));
            ui.painter().rect_filled(place.shrink(4.0), MARK_CORNER, crate::theme::color(option.color()));
            if option == selection {
                let edge = Stroke::new(1.5, theme.text);
                ui.painter().rect_stroke(place, CONTROL_CORNER, edge, StrokeKind::Inside);
            }
            show_focus(ui, &response, place);
            if response.on_hover_text(option.name()).clicked() {
                chosen = Some(option);
            }
        }
    });
    chosen
}

// MARK: - Fields

pub fn input_field(ui: &mut Ui, name: &str, icon: Option<&'static str>, prompt: &str, text: &mut String) -> Response {
    let theme = Theme::of(ui);
    let width = ui.available_width();
    let (place, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
    surface_with_edge(ui, place, theme.background, theme.border);
    let mut inside = place.shrink2(vec2(13.0, 0.0));
    if let Some(icon) = icon {
        pictures::icon(ui, icon, 14.0, inside.left_center() + vec2(7.0, 0.0), theme.muted);
        *inside.left_mut() += 22.0;
    }
    let font = sans(13.0);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(inside).layout(Layout::left_to_right(Align::Center)));
    let field = TextEdit::singleline(text)
        .font(font.id())
        .text_color(theme.text)
        .hint_text(egui::RichText::new(prompt).font(font.id()).color(theme.muted))
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .desired_width(inside.width());
    let response = ui.add(field);
    if response.has_focus() {
        ui.painter().rect_stroke(place, CONTROL_CORNER, Stroke::new(1.0, theme.accent), StrokeKind::Inside);
    }
    name_field(&ui, &response, name);
    response
}

/// Two fields beside each other, with their names above and buttons behind them. Each has a name, a prompt and its text.
/// Returns whether the user pressed Enter in one of them.
pub fn field_pair(ui: &mut Ui, fields: [(&str, &str, &mut String); 2], buttons: impl FnOnce(&mut Ui)) -> bool {
    let theme = Theme::of(ui);
    let (place, _) = ui.allocate_exact_size(vec2(ui.available_width(), 57.0), Sense::hover());
    let end = place.with_min_y(place.bottom() - 34.0);
    let mut side = ui.new_child(UiBuilder::new().max_rect(end).layout(Layout::right_to_left(Align::Center)));
    side.spacing_mut().item_spacing.x = 10.0;
    buttons(&mut side);
    let rest = place.with_max_x(side.min_rect().left() - 10.0);
    let width = (rest.width() - 10.0) / 2.0;
    let places = [rest.with_max_x(rest.left() + width), rest.with_min_x(rest.right() - width)];
    let mut is_entered = false;
    for (place, (name, prompt, text)) in places.into_iter().zip(fields) {
        let mut field =
            ui.new_child(UiBuilder::new().id_salt(name).max_rect(place).layout(Layout::top_down(Align::Min)));
        line(&mut field, name, sans(12.5).medium(), theme.muted);
        field.add_space(7.0);
        let response = input_field(&mut field, name, None, prompt, text);
        is_entered |= is_submitted(ui, &response);
    }
    is_entered
}

/// For people who can't see the text above a field.
pub fn name_field(ui: &Ui, field: &Response, name: &str) {
    ui.ctx().accesskit_node_builder(field.id, |node| node.set_label(name));
}

/// Whether the user pressed Enter in this field.
pub fn is_submitted(ui: &Ui, field: &Response) -> bool {
    field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
}

// MARK: - Rows of settings

/// A title, an explanation, and something to change it with.
#[derive(Clone, Copy, Default)]
pub struct Row<'a> {
    pub title: &'a str,
    pub tag: Option<&'a str>,
    pub detail: Option<&'a str>,
    pub problem: Option<&'a str>,
}

pub struct Rows<'a> {
    ui: &'a mut Ui,
    /// Two groups of a page may have rows with the same title.
    group: Id,
    is_first: bool,
}

pub fn setting_group(ui: &mut Ui, rows: impl FnOnce(&mut Rows)) {
    let group = ui.next_auto_id();
    card(ui, 1, |ui| rows(&mut Rows { ui, group, is_first: true }));
}

/// The sizes of a row's text and control. They are only known once both are drawn.
#[derive(Clone, Copy, Default, PartialEq)]
struct RowSizes {
    text: f32,
    control: Vec2,
}

impl Rows<'_> {
    pub fn row(&mut self, row: Row, control: impl FnOnce(&mut Ui)) {
        let ui = &mut *self.ui;
        if !std::mem::take(&mut self.is_first) {
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(line, 0.0, Theme::of(ui).border);
        }
        let id = self.group.with(("row", row.title));
        let known: RowSizes = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        let height = known.text.max(known.control.y) + 28.0;
        let place = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
        let middle = place.center().y;

        let inside = place.shrink2(vec2(18.0, 0.0));
        let gap = if known.control.x > 0.0 { known.control.x + 20.0 } else { 0.0 };
        let text_place = Rect::from_min_size(
            pos2(inside.left(), middle - known.text / 2.0),
            vec2((inside.width() - gap).max(40.0), known.text),
        );
        let text = draw_row_text(ui, id, text_place, row);
        let control_place =
            Rect::from_center_size(pos2(inside.center().x, middle), vec2(inside.width(), known.control.y));
        let layout = Layout::right_to_left(Align::Center);
        let mut side =
            ui.new_child(UiBuilder::new().id_salt(id.with("control")).max_rect(control_place).layout(layout));
        control(&mut side);
        let found = RowSizes { text, control: side.min_size() };
        ui.allocate_rect(place, Sense::hover());
        if found != known {
            ui.data_mut(|data| data.insert_temp(id, found));
            ui.ctx().request_discard("a row found out its size");
        }
    }
}

fn draw_row_text(ui: &mut Ui, id: Id, place: Rect, row: Row) -> f32 {
    let theme = Theme::of(ui);
    let mut ui =
        ui.new_child(UiBuilder::new().id_salt(id.with("text")).max_rect(place).layout(Layout::top_down(Align::Min)));
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        label(ui, row.title, sans(14.0).medium(), theme.text);
        if let Some(text) = row.tag {
            tag(ui, text, true);
        }
    });
    if let Some(detail) = row.detail {
        label(&mut ui, detail, sans(12.5).lines(2.0), theme.muted);
    }
    if let Some(problem) = row.problem {
        problem_label(&mut ui, problem);
    }
    ui.min_size().y
}

/// Says that something is done, where a button would otherwise be.
pub fn done_label(ui: &mut Ui, text: &str, ink: Color32) {
    // From right to left, as the controls of a row are.
    line(ui, text, sans(13.0).medium(), ink);
    let (place, _) = ui.allocate_exact_size(vec2(20.0, 16.0), Sense::hover());
    pictures::icon(ui, shapes::CHECK, 14.0, place.left_center() + vec2(7.0, 0.0), ink);
}

/// How much of a download has arrived. Returns whether the user wants to stop it.
pub fn download_progress(ui: &mut Ui, share: f32) -> bool {
    let theme = Theme::of(ui);
    let is_cancelled = icon_button(ui, "Cancel", shapes::CROSS, theme.muted).clicked();
    let (place, _) = ui.allocate_exact_size(vec2(38.0, 16.0), Sense::hover());
    let text = ui.painter().layout_job(mono(12.0).job(&percent(share), theme.muted));
    let corner = place.right_center() - vec2(text.size().x, text.size().y / 2.0);
    ui.painter().galley(corner, text, theme.muted);
    ui.add_space(4.0);
    let (bar, _) = ui.allocate_exact_size(vec2(130.0, 6.0), Sense::hover());
    ui.painter().rect_filled(bar, 2.0, theme.raised);
    let width = (bar.width() * share).max(6.0);
    ui.painter().rect_filled(bar.with_max_x(bar.left() + width), 2.0, theme.accent);
    is_cancelled
}

pub fn percent(share: f32) -> String {
    format!("{:.0}%", share * 100.0)
}

// MARK: - Bigger parts

/// What a page shows before there is anything on it.
pub fn empty_note(ui: &mut Ui, icon: &'static str, title: &str, text: &str) {
    let theme = Theme::of(ui);
    ui.add_space(72.0);
    ui.vertical_centered(|ui| {
        let (place, _) = ui.allocate_exact_size(vec2(28.0, 32.0), Sense::hover());
        pictures::icon(ui, icon, 28.0, place.center(), theme.muted);
        ui.add_space(12.0);
        line(ui, title, sans(17.0).semibold(), theme.text);
        ui.add_space(10.0);
        ui.allocate_ui(vec2(380.0_f32.min(ui.available_width()), 0.0), |ui| {
            let mut job = sans(13.5).lines(3.0).job(text, theme.muted);
            job.halign = Align::Center;
            ui.add(Label::new(job).wrap());
        });
    });
    ui.add_space(24.0);
}

/// Says who made Tom, and leads to their website.
pub fn built_by(ui: &mut Ui) {
    let theme = Theme::of(ui);
    let (place, response) = ui.allocate_exact_size(vec2(130.0, 36.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, "Built by The Dev Labs"));
    pictures::logo(ui, &shapes::THE_DEV_LABS, 30.0, place.left_center() + vec2(15.0, 0.0), AccentColor::Orange);
    let left = place.left() + 40.0;
    for (text, font, ink, y) in [
        ("Built by", sans(11.5), theme.muted, place.top() + 2.0),
        ("The Dev Labs", sans(13.0).medium(), theme.text, place.top() + 17.0),
    ] {
        let text = ui.painter().layout_job(font.job(text, ink));
        ui.painter().galley(pos2(left, y), text, ink);
    }
    show_focus(ui, &response, place);
    if response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("www.thedevlabs.io").clicked() {
        desktop::open("https://www.thedevlabs.io");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    /// The user pressed Escape or clicked beside the question, so nothing may change.
    Neither,
}

/// Asks before something is lost. Returns the answer once there is one.
pub fn confirmation(ui: &Ui, title: &str, text: &str, yes: &str, no: &str) -> Option<Answer> {
    let theme = Theme::of(ui);
    let mut answer = None;
    let frame = Frame::new()
        .fill(theme.card)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CARD_CORNER)
        .inner_margin(Margin::same(20));
    let modal = Modal::new(Id::unique(title)).frame(frame).show(ui.ctx(), |ui| {
        ui.set_width(320.0);
        label(ui, title, sans(15.0).semibold(), theme.text);
        ui.add_space(6.0);
        label(ui, text, sans(13.0).lines(2.0), theme.muted);
        ui.add_space(18.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if filled_button(ui, yes).clicked() {
                answer = Some(Answer::Yes);
            }
            if quiet_button(ui, no).clicked() {
                answer = Some(Answer::No);
            }
        });
    });
    answer.or(modal.should_close().then_some(Answer::Neither))
}
