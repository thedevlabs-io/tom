//! Draws the icons and the logos for the size that they have on the screen.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, ColorImage, Id, Pos2, Rect, TextureHandle, TextureId, TextureOptions, Ui, Vec2, pos2};
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Shader, Stroke, Transform};
use tom_core::accent_color::{AccentColor, Rgb};

use crate::shapes::Logo;

/// The field that Lucide's icons are drawn on.
const ICON_FIELD: f32 = 24.0;
const ICON_LINE: f32 = 2.0;
#[cfg(not(target_os = "macos"))]
const WINDOW_ICON: u32 = 64;

#[derive(Clone, Default)]
struct Pictures(Arc<egui::mutex::Mutex<HashMap<(usize, u32, u32), TextureHandle>>>);

/// Draws an icon with its middle at `center`.
pub fn icon(ui: &Ui, shape: &'static str, size: f32, center: Pos2, color: Color32) {
    let picture = picture(ui, shape.as_ptr() as usize, size, 0, |pixels| {
        let mut picture = Pixmap::new(pixels, pixels)?;
        let scale = Transform::from_scale(pixels as f32 / ICON_FIELD, pixels as f32 / ICON_FIELD);
        picture.stroke_path(&path(shape)?, &paint(Color::WHITE), &line(ICON_LINE), scale, None);
        Some(picture)
    });
    show(ui, picture, size, center, color);
}

/// Draws a logo. Its orange becomes the colour that the user chose.
pub fn logo(ui: &Ui, logo: &'static Logo, size: f32, center: Pos2, accent: AccentColor) {
    let draw = |pixels| draw_logo(logo, pixels, 0.0, accent);
    let picture = picture(ui, std::ptr::from_ref(logo) as usize, size, accent as u32 + 1, draw);
    show(ui, picture, size, center, Color32::WHITE);
}

/// `margin` is the part of the picture that stays empty at each side.
fn draw_logo(logo: &Logo, pixels: u32, margin: f32, accent: AccentColor) -> Option<Pixmap> {
    let mut picture = Pixmap::new(pixels, pixels)?;
    let (edge, size) = (pixels as f32 * margin, pixels as f32 * (1.0 - 2.0 * margin));
    let scale = Transform::from_scale(size / logo.size, size / logo.size).post_translate(edge, edge);
    for part in logo.parts {
        let orange = AccentColor::Orange.color();
        let own = Rgb::hex(part.color);
        let [red, green, blue] = if own == orange { accent.color() } else { own }.bytes();
        let (path, paint) = (path(part.path)?, paint(Color::from_rgba8(red, green, blue, 255)));
        match part.stroke {
            Some(width) => picture.stroke_path(&path, &paint, &line(width), scale, None),
            None => picture.fill_path(&path, &paint, FillRule::Winding, scale, None),
        }
    }
    Some(picture)
}

/// Tom's icon in a file, for `examples/draw_icons.rs`.
pub fn app_icon(pixels: u32, margin: f32) -> Option<Pixmap> {
    draw_logo(&crate::shapes::LOGO, pixels, margin, AccentColor::Orange)
}

/// The icon that a window has outside the Mac.
#[cfg(not(target_os = "macos"))]
pub fn window_icon() -> Option<winit::window::Icon> {
    let picture = app_icon(WINDOW_ICON, 0.0)?;
    let colors = picture.pixels().iter().map(tiny_skia::PremultipliedColorU8::demultiply);
    let pixels = colors.flat_map(|color| [color.red(), color.green(), color.blue(), color.alpha()]).collect();
    winit::window::Icon::from_rgba(pixels, WINDOW_ICON, WINDOW_ICON).ok()
}

fn picture(ui: &Ui, shape: usize, size: f32, color: u32, draw: impl FnOnce(u32) -> Option<Pixmap>) -> TextureId {
    let pixels = (size * ui.pixels_per_point()).round().max(1.0) as u32;
    let pictures: Pictures = ui.data_mut(|data| data.get_temp_mut_or_default::<Pictures>(Id::NULL).clone());
    let mut pictures = pictures.0.lock();
    let texture = pictures.entry((shape, pixels, color)).or_insert_with(|| {
        let drawn = draw(pixels).expect("every shape in this file can be drawn");
        let image = ColorImage::from_rgba_premultiplied([pixels as usize; 2], drawn.data());
        ui.ctx().load_texture("picture", image, TextureOptions::NEAREST)
    });
    texture.id()
}

fn show(ui: &Ui, picture: TextureId, size: f32, center: Pos2, color: Color32) {
    // On whole pixels, so that no line gets blurred.
    let scale = ui.pixels_per_point();
    let corner = (center - Vec2::splat(size / 2.0)).to_vec2() * scale;
    let place = Rect::from_min_size(Pos2::ZERO + corner.round() / scale, Vec2::splat((size * scale).round() / scale));
    ui.painter().image(picture, place, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
}

fn paint(color: Color) -> Paint<'static> {
    Paint { shader: Shader::SolidColor(color), ..Paint::default() }
}

fn line(width: f32) -> Stroke {
    Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }
}

/// Reads a path such as "M4 5L6 7Z".
fn path(shape: &str) -> Option<Path> {
    let mut path = PathBuilder::new();
    let starts: Vec<usize> =
        shape.match_indices(|letter: char| letter.is_ascii_uppercase()).map(|(at, _)| at).collect();
    for (index, &start) in starts.iter().enumerate() {
        let end = starts.get(index + 1).copied().unwrap_or(shape.len());
        let numbers: Vec<f32> =
            shape[start + 1..end].split_whitespace().filter_map(|number| number.parse().ok()).collect();
        match (&shape[start..=start], &numbers[..]) {
            ("M", &[x, y]) => path.move_to(x, y),
            ("L", &[x, y]) => path.line_to(x, y),
            ("C", &[x1, y1, x2, y2, x, y]) => path.cubic_to(x1, y1, x2, y2, x, y),
            ("Z", []) => path.close(),
            _ => return None,
        }
    }
    path.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::*;

    #[test]
    fn can_draw_every_shape() {
        for shape in [
            ALERT,
            ARROW_DOWN,
            ARROW_RIGHT,
            ARROW_UP,
            BOOK,
            CHECK,
            CHEVRON_DOWN,
            CHEVRON_RIGHT,
            CIRCLE,
            CIRCLE_CHECK,
            COMMAND,
            COPY,
            CPU,
            CROSS,
            DOWNLOAD,
            PENCIL,
            PEOPLE,
            SEARCH,
            SLIDERS,
            TRASH,
            WAVEFORM,
        ] {
            let bounds = path(shape).unwrap().bounds();
            assert!(bounds.left() >= 0.0 && bounds.right() <= ICON_FIELD && bounds.bottom() <= ICON_FIELD, "{shape}");
        }
        for logo in [&LOGO, &THE_DEV_LABS] {
            assert!(logo.parts.iter().all(|part| path(part.path).is_some()));
        }
        assert!(path("M1 2X3").is_none());
    }
}
