//! A page whose header stays in place while the rest scrolls.

use egui::scroll_area::ScrollBarVisibility;
use egui::{
    Align, Id, Key, Layout, Rect, ScrollArea, Sense, Shadow, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};

use crate::components::icon_button;
use crate::shapes;
use crate::theme::{CONTROL_CORNER, Theme};

const COLUMN: f32 = 760.0;
const SIDE: f32 = 36.0;
/// The buttons to jump appear this far from an end.
const FAR: f32 = 300.0;
const JUMP_TIME: f64 = 0.25;
/// How far an arrow key scrolls.
const STEP: f32 = 60.0;

/// A movement to one end of the page that is still going on.
#[derive(Clone, Copy)]
struct Jump {
    from: f32,
    is_to_end: bool,
    start: f64,
}

pub struct Page {
    id: Id,
    /// Whether it follows what is added at its end.
    pub follows_end: bool,
}

impl Page {
    pub fn new(name: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self { id: Id::unique(("page", format!("{name:?}"))), follows_end: false }
    }

    pub fn show(self, ui: &mut Ui, header: impl FnOnce(&mut Ui), content: impl FnOnce(&mut Ui)) {
        self.show_with(ui, &mut (), |ui, ()| header(ui), |ui, ()| content(ui));
    }

    /// For a header and a page that both change the same data.
    pub fn show_with<T>(
        self,
        ui: &mut Ui,
        data: &mut T,
        header: impl FnOnce(&mut Ui, &mut T),
        content: impl FnOnce(&mut Ui, &mut T),
    ) {
        let theme = Theme::of(ui);
        let page = ui.available_rect_before_wrap();
        let column = in_column(page);
        let top = Rect::from_min_size(pos2(column.left(), page.top() + 30.0), vec2(column.width(), 36.0));
        let mut above = ui.new_child(UiBuilder::new().max_rect(top).layout(Layout::left_to_right(Align::Center)));
        above.spacing_mut().item_spacing.x = 10.0;
        header(&mut above, data);

        let line = Rect::from_min_size(pos2(page.left(), top.bottom() + 13.0), vec2(page.width(), 1.0));
        let below = Rect::from_min_max(pos2(page.left(), line.bottom()), page.max);
        let mut area = ui.new_child(UiBuilder::new().max_rect(below).layout(Layout::top_down(Align::Min)));
        let mut scroll = ScrollArea::vertical()
            .id_salt(self.id)
            .auto_shrink(false)
            .stick_to_bottom(self.follows_end)
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden);
        if let Some(offset) = self.jump_offset(&area) {
            scroll = scroll.vertical_scroll_offset(offset);
        }
        let step = keyboard_step(&area, below.height());
        let output = scroll.show(&mut area, |ui| {
            ui.scroll_with_delta(vec2(0.0, -step));
            let whole = ui.max_rect();
            let place = in_column(whole).with_max_y(f32::INFINITY);
            let mut middle = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::top_down(Align::Min)));
            middle.add_space(10.0);
            content(&mut middle, data);
            middle.add_space(32.0);
            ui.allocate_rect(whole.with_max_y(middle.min_rect().bottom()), Sense::hover());
        });
        let (offset, end) = (output.state.clamped_offset().y, output.content_size.y - output.inner_rect.height());
        if offset > 0.5 {
            ui.painter().rect_filled(line, 0.0, theme.border);
        }
        self.show_jumps(ui, below, offset, end);
        for (key, is_to_end) in [(Key::Home, false), (Key::End, true)] {
            if is_free(ui) && ui.input(|input| input.key_pressed(key)) {
                self.jump(ui, offset, is_to_end);
            }
        }
    }

    fn jump(&self, ui: &Ui, from: f32, is_to_end: bool) {
        let jump = Jump { from, is_to_end, start: ui.input(|input| input.time) };
        ui.data_mut(|data| data.insert_temp(self.id, jump));
        ui.ctx().request_repaint();
    }

    fn jump_offset(&self, ui: &Ui) -> Option<f32> {
        let jump: Jump = ui.data(|data| data.get_temp(self.id))?;
        let end: f32 = ui.data(|data| data.get_temp(self.id.with("end"))).unwrap_or(0.0);
        let share = ((ui.input(|input| input.time) - jump.start) / JUMP_TIME).min(1.0) as f32;
        if share >= 1.0 {
            ui.data_mut(|data| data.remove::<Jump>(self.id));
        }
        ui.ctx().request_repaint();
        let to = if jump.is_to_end { end } else { 0.0 };
        // Fast at first, and slow at the end.
        Some(to + (jump.from - to) * (1.0 - share).powi(3))
    }

    fn show_jumps(&self, ui: &mut Ui, page: Rect, offset: f32, end: f32) {
        ui.data_mut(|data| data.insert_temp(self.id.with("end"), end));
        let jumps = [
            (offset > FAR, "Scroll to the top", shapes::ARROW_UP, false),
            (end - offset > FAR, "Scroll to the bottom", shapes::ARROW_DOWN, true),
        ];
        // Inside the margin, so that they never cover the text.
        let mut bottom = page.bottom() - 16.0;
        for (_, name, icon, is_to_end) in jumps.into_iter().rev().filter(|(is_far, ..)| *is_far) {
            let place = Rect::from_min_size(pos2(page.right() - 33.0, bottom - 30.0), Vec2::splat(30.0));
            bottom -= 36.0;
            if jump_button(ui, place, name, icon) {
                self.jump(ui, offset, is_to_end);
            }
        }
    }
}

/// How far the user scrolls down with the keyboard.
fn keyboard_step(ui: &Ui, height: f32) -> f32 {
    if !is_free(ui) {
        return 0.0;
    }
    let page = height - STEP;
    [(Key::PageDown, page), (Key::PageUp, -page), (Key::ArrowDown, STEP), (Key::ArrowUp, -STEP)]
        .into_iter()
        .filter(|(key, _)| ui.input(|input| input.key_pressed(*key)))
        .map(|(_, step)| step)
        .sum()
}

/// Whether the keys have nothing else to do, such as moving in a text.
fn is_free(ui: &Ui) -> bool {
    ui.memory(|memory| memory.focused().is_none())
}

fn jump_button(ui: &mut Ui, place: Rect, name: &str, icon: &'static str) -> bool {
    let theme = Theme::of(ui);
    let shadow = Shadow { offset: [0, 2], blur: 5, spread: 0, color: egui::Color32::from_black_alpha(46) };
    ui.painter().add(shadow.as_shape(place, CONTROL_CORNER));
    ui.painter().rect(place, CONTROL_CORNER, theme.card, Stroke::new(1.0, theme.border), StrokeKind::Inside);
    let mut ui = ui.new_child(UiBuilder::new().id_salt(name).max_rect(place));
    icon_button(&mut ui, name, icon, theme.text).clicked()
}

/// The middle of a page, with margins on both sides.
fn in_column(page: Rect) -> Rect {
    let width = (page.width() - 2.0 * SIDE).min(COLUMN);
    let left = page.left() + ((page.width() - width) / 2.0).max(SIDE);
    Rect::from_min_max(pos2(left, page.top()), pos2(left + width, page.bottom()))
}
