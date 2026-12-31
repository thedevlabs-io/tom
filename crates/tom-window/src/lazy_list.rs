//! A long list that only draws what can be seen. A meeting of two hours has hundreds of paragraphs.

use egui::{Align, Id, Layout, Rect, Sense, Ui, UiBuilder, vec2};

/// So many rows that can't be seen are measured at once. The rest follows with the next pictures.
const MEASURED_AT_ONCE: usize = 40;
/// Until a row has been measured.
const USUAL_HEIGHT: f32 = 90.0;

/// `key` changes with everything that a row's height depends on, except for the width.
pub fn show<T>(ui: &mut Ui, rows: &[T], gap: f32, key: impl Fn(&T) -> Id, mut draw: impl FnMut(&mut Ui, &T)) {
    let width = ui.available_width();
    let mut measured = 0;
    for row in rows {
        let key = key(row).with(width.to_bits());
        let known: Option<f32> = ui.data(|data| data.get_temp(key));
        let place = Rect::from_min_size(ui.cursor().min, vec2(width, known.unwrap_or(USUAL_HEIGHT)));
        let is_visible = ui.is_rect_visible(place);
        let mut height = place.height();
        if is_visible || known.is_none() && measured < MEASURED_AT_ONCE {
            measured += usize::from(!is_visible);
            let builder = UiBuilder::new().id_salt(key).max_rect(place).layout(Layout::top_down(Align::Min));
            let mut own = ui.new_child(builder);
            draw(&mut own, row);
            height = own.min_rect().height();
            if known != Some(height) {
                ui.data_mut(|data| data.insert_temp(key, height));
            }
        }
        ui.allocate_exact_size(vec2(width, height), Sense::hover());
        ui.add_space(gap);
    }
    if measured == MEASURED_AT_ONCE {
        ui.ctx().request_repaint();
    }
}
