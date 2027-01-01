//! A long list that only draws what can be seen. A meeting of two hours has hundreds of paragraphs.

use egui::{Align, Id, Layout, Rect, Sense, Ui, UiBuilder, vec2};

/// So many rows that can't be seen are measured at once. The rest follows with the next pictures.
const MEASURED_AT_ONCE: usize = 40;
/// Rows this far outside are drawn too, so that the Tab key gets to them.
const MARGIN: f32 = 200.0;
/// Until a row has been measured.
const USUAL_HEIGHT: f32 = 90.0;

/// The identity stays with a row, and with the focus in it. The look changes with everything that the row's height depends on,
/// except for the width.
pub struct RowKey {
    pub identity: Id,
    pub look: Id,
}

pub fn show<T>(ui: &mut Ui, rows: &[T], gap: f32, key: impl Fn(&T) -> RowKey, mut draw: impl FnMut(&mut Ui, &T)) {
    let width = ui.available_width();
    let mut measured = 0;
    for row in rows {
        let RowKey { identity, look } = key(row);
        let look = look.with(width.to_bits());
        let known: Option<f32> = ui.data(|data| data.get_temp(look));
        let place = Rect::from_min_size(ui.cursor().min, vec2(width, known.unwrap_or(USUAL_HEIGHT)));
        let is_visible = ui.clip_rect().expand2(vec2(0.0, MARGIN)).intersects(place);
        let mut height = place.height();
        if is_visible || known.is_none() && measured < MEASURED_AT_ONCE {
            measured += usize::from(!is_visible);
            let builder = UiBuilder::new().scope_id(identity).max_rect(place).layout(Layout::top_down(Align::Min));
            let mut own = ui.new_child(builder);
            draw(&mut own, row);
            height = own.min_rect().height();
            if known != Some(height) {
                ui.data_mut(|data| data.insert_temp(look, height));
            }
        }
        ui.allocate_exact_size(vec2(width, height), Sense::hover());
        ui.add_space(gap);
    }
    if measured == MEASURED_AT_ONCE {
        ui.ctx().request_repaint();
    }
}
