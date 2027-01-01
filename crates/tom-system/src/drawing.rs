//! Draws with whole and partial pixels, the same on every system.

use tiny_skia::{BlendMode, Color, FillRule, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};
use tom_core::accent_color::Rgb;

/// A picture whose places and sizes are in points. A point has more than one pixel on most screens.
pub struct Canvas {
    pixels: Pixmap,
    scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// How round its corners are.
    pub radius: f32,
}

impl Canvas {
    pub fn new(width: f32, height: f32, scale: f32) -> Self {
        let size = |points: f32| ((points * scale).ceil() as u32).max(1);
        let pixels = Pixmap::new(size(width), size(height)).expect("a small picture has a size");
        Self { pixels, scale }
    }

    pub fn fill(&mut self, shape: Shape, color: Rgb, alpha: f32) {
        self.paint(shape.path().as_ref(), color, alpha, BlendMode::SourceOver);
    }

    /// Takes away what is there.
    pub fn cut_out(&mut self, shape: Shape) {
        self.paint(shape.path().as_ref(), Rgb::BLACK, 1.0, BlendMode::Clear);
    }

    pub fn fill_path(&mut self, path: Option<&Path>, color: Rgb) {
        self.paint(path, color, 1.0, BlendMode::SourceOver);
    }

    /// Draws a line along the inside of the shape's edge.
    pub fn outline(&mut self, shape: Shape, thickness: f32, color: Rgb, alpha: f32) {
        let half = thickness / 2.0;
        let middle = Shape {
            x: shape.x + half,
            y: shape.y + half,
            width: shape.width - thickness,
            height: shape.height - thickness,
            radius: shape.radius - half,
        };
        let stroke = Stroke { width: thickness, ..Stroke::default() };
        if let Some(path) = middle.path() {
            let scale = Transform::from_scale(self.scale, self.scale);
            self.pixels.stroke_path(&path, &paint(color, alpha, BlendMode::SourceOver), &stroke, scale, None);
        }
    }

    fn paint(&mut self, path: Option<&Path>, color: Rgb, alpha: f32, mode: BlendMode) {
        if let Some(path) = path {
            let scale = Transform::from_scale(self.scale, self.scale);
            self.pixels.fill_path(path, &paint(color, alpha, mode), FillRule::Winding, scale, None);
        }
    }

    pub fn finish(self) -> Pixmap {
        self.pixels
    }
}

fn paint(color: Rgb, alpha: f32, blend_mode: BlendMode) -> Paint<'static> {
    let [red, green, blue] = [color.red, color.green, color.blue].map(|part| part as f32);
    let color = Color::from_rgba(red, green, blue, alpha).unwrap_or(Color::BLACK);
    Paint { shader: tiny_skia::Shader::SolidColor(color), blend_mode, ..Paint::default() }
}

impl Shape {
    pub fn circle(x: f32, y: f32, size: f32) -> Self {
        Self { x, y, width: size, height: size, radius: size / 2.0 }
    }

    /// A line with round ends.
    pub fn bar(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height, radius: width.min(height) / 2.0 }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn contains(self, x: f32, y: f32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    fn path(self) -> Option<Path> {
        let area = Rect::from_xywh(self.x, self.y, self.width, self.height)?;
        let radius = self.radius.min(self.width / 2.0).min(self.height / 2.0);
        // How far the handles of a curve are from its corner, for a quarter of a circle.
        let handle = radius * (1.0 - 0.552_284_8);
        let (left, top, right, bottom) = (area.left(), area.top(), area.right(), area.bottom());
        let mut path = PathBuilder::new();
        path.move_to(left + radius, top);
        path.line_to(right - radius, top);
        path.cubic_to(right - handle, top, right, top + handle, right, top + radius);
        path.line_to(right, bottom - radius);
        path.cubic_to(right, bottom - handle, right - handle, bottom, right - radius, bottom);
        path.line_to(left + radius, bottom);
        path.cubic_to(left + handle, bottom, left, bottom - handle, left, bottom - radius);
        path.line_to(left, top + radius);
        path.cubic_to(left, top + handle, left + handle, top, left + radius, top);
        path.close();
        path.finish()
    }
}
