//! Draws what egui wants to show on the processor, so that the window needs no graphics driver and little memory.

use std::collections::HashMap;

use egui::epaint::{ClippedPrimitive, ImageData, Primitive, Vertex};
use egui::{Color32, Rect, TextureId, TexturesDelta};

/// The pixels of a window in rows, each as 0RGB.
pub struct Canvas<'a> {
    pub pixels: &'a mut [u32],
    /// How many pixels are in a row. The last ones may be outside the window.
    pub stride: usize,
    pub width: usize,
    pub height: usize,
}

#[derive(Default)]
pub struct Painter {
    textures: HashMap<TextureId, Texture>,
}

struct Texture {
    size: [usize; 2],
    pixels: Vec<Color32>,
}

impl Painter {
    /// Takes over the letters and pictures that are new.
    pub fn update(&mut self, delta: &mut TexturesDelta) {
        for (id, changes) in std::mem::take(&mut delta.set) {
            for change in changes {
                let ImageData::Color(image) = &change.image;
                match change.pos {
                    None => {
                        let texture = Texture { size: image.resolution(), pixels: image.pixels().to_vec() };
                        self.textures.insert(id, texture);
                    }
                    Some(corner) => {
                        if let Some(texture) = self.textures.get_mut(&id) {
                            texture.replace(corner, image.resolution(), image.pixels());
                        }
                    }
                }
            }
        }
    }

    /// Forgets the ones that aren't needed any more, once they have been painted for the last time.
    pub fn forget(&mut self, delta: &mut TexturesDelta) {
        for id in std::mem::take(&mut delta.free) {
            self.textures.remove(&id);
        }
    }

    pub fn paint(&self, canvas: &mut Canvas<'_>, primitives: &[ClippedPrimitive], scale: f32) {
        for ClippedPrimitive { clip_rect, primitive } in primitives {
            let Primitive::Mesh(mesh) = primitive else { continue };
            let Some(texture) = self.textures.get(&mesh.texture_id) else { continue };
            let clip = Clip::new(*clip_rect, scale, canvas);
            for corners in mesh.indices.as_chunks::<3>().0 {
                let corners = corners.map(|corner| &mesh.vertices[corner as usize]);
                Triangle::new(corners, scale).paint(texture, &clip, canvas);
            }
        }
    }
}

impl Texture {
    fn replace(&mut self, [left, top]: [usize; 2], [width, _]: [usize; 2], pixels: &[Color32]) {
        for (row, new) in pixels.chunks_exact(width).enumerate() {
            let start = (top + row) * self.size[0] + left;
            self.pixels[start..start + width].copy_from_slice(new);
        }
    }

    fn at(&self, x: f32, y: f32) -> Color32 {
        let [width, height] = self.size;
        let (column, row) = (x.max(0.0) as usize, y.max(0.0) as usize);
        self.pixels[row.min(height - 1) * width + column.min(width - 1)]
    }
}

/// The part of the window that may be painted, in pixels.
struct Clip {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Clip {
    fn new(area: Rect, scale: f32, canvas: &Canvas<'_>) -> Self {
        Self {
            left: (area.left() * scale).round().max(0.0),
            top: (area.top() * scale).round().max(0.0),
            right: (area.right() * scale).round().min(canvas.width as f32),
            bottom: (area.bottom() * scale).round().min(canvas.height as f32),
        }
    }
}

/// The value at a place, and how it changes with every pixel to the right and down.
#[derive(Clone, Copy)]
struct Slope {
    x: f32,
    y: f32,
    start: f32,
}

impl Slope {
    fn new(corners: [[f32; 2]; 3], values: [f32; 3], area: f32) -> Self {
        let [start, right, left] = corners;
        let (to_right, to_left) = (values[1] - values[0], values[2] - values[0]);
        let x = (to_right * (left[1] - start[1]) - to_left * (right[1] - start[1])) / area;
        let y = (to_left * (right[0] - start[0]) - to_right * (left[0] - start[0])) / area;
        Self { x, y, start: values[0] - x * start[0] - y * start[1] }
    }

    fn at(self, x: f32, y: f32) -> f32 {
        self.start + self.x * x + self.y * y
    }
}

/// How the pixels of a triangle get their colour.
#[derive(Clone, Copy)]
enum Ink {
    Plain(Color32),
    /// From one colour to another, such as at the soft edge of a shape.
    Blended([Slope; 4]),
}

struct Triangle<'a> {
    vertices: [&'a Vertex; 3],
    corners: [[f32; 2]; 3],
    area: f32,
}

impl<'a> Triangle<'a> {
    fn new(vertices: [&'a Vertex; 3], scale: f32) -> Self {
        let corners = vertices.map(|vertex| [vertex.pos.x * scale, vertex.pos.y * scale]);
        let [a, b, c] = corners;
        Self { vertices, corners, area: (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]) }
    }

    fn slope(&self, value: impl Fn(&Vertex) -> f32) -> Slope {
        Slope::new(self.corners, self.vertices.map(value), self.area)
    }

    fn paint(&self, texture: &Texture, clip: &Clip, canvas: &mut Canvas<'_>) {
        if self.area == 0.0 {
            return;
        }
        let [first, second, third] = self.vertices;
        let ink = if first.color == second.color && first.color == third.color {
            Ink::Plain(first.color)
        } else {
            Ink::Blended([0, 1, 2, 3].map(|part| self.slope(|vertex| f32::from(vertex.color.to_array()[part]))))
        };
        // Shapes without a picture all point to one white pixel.
        let has_picture = first.uv != second.uv || first.uv != third.uv;
        let [width, height] = texture.size.map(|size| size as f32);
        let picture =
            has_picture.then(|| (self.slope(|vertex| vertex.uv.x * width), self.slope(|vertex| vertex.uv.y * height)));

        let heights = self.corners.map(|corner| corner[1]);
        let top = heights.into_iter().fold(f32::MAX, f32::min).max(clip.top);
        let bottom = heights.into_iter().fold(f32::MIN, f32::max).min(clip.bottom);
        for row in first_pixel(top)..first_pixel(bottom) {
            let y = row as f32 + 0.5;
            let Some((left, right)) = self.span(y) else { continue };
            let columns = first_pixel(left.max(clip.left))..first_pixel(right.min(clip.right));
            if columns.start >= columns.end {
                continue;
            }
            let line = &mut canvas.pixels[row * canvas.stride..][columns.clone()];
            match (ink, picture) {
                (Ink::Plain(color), None) => fill(line, color),
                (ink, picture) => {
                    for (pixel, column) in line.iter_mut().zip(columns) {
                        let x = column as f32 + 0.5;
                        let color = ink.at(x, y);
                        let color = picture.map_or(color, |(u, v)| color * texture.at(u.at(x, y), v.at(x, y)));
                        *pixel = blend(*pixel, color);
                    }
                }
            }
        }
    }

    /// Where the triangle begins and ends in this row.
    fn span(&self, y: f32) -> Option<(f32, f32)> {
        let [a, b, c] = self.corners;
        let mut crossings = [(a, b), (b, c), (c, a)].into_iter().filter_map(|(from, to)| crossing(from, to, y));
        let (first, second) = (crossings.next()?, crossings.next()?);
        Some((first.min(second), first.max(second)))
    }
}

impl Ink {
    fn at(self, x: f32, y: f32) -> Color32 {
        match self {
            Self::Plain(color) => color,
            Self::Blended(slopes) => {
                let [red, green, blue, alpha] = slopes.map(|slope| slope.at(x, y).round().clamp(0.0, 255.0) as u8);
                Color32::from_rgba_premultiplied(red, green, blue, alpha)
            }
        }
    }
}

/// The first pixel whose middle is at this place or after it. Two shapes that touch so never share one.
fn first_pixel(place: f32) -> usize {
    (place - 0.5).ceil().max(0.0) as usize
}

/// Where an edge crosses the middle of a row. Both triangles at an edge get the same answer, so nothing is drawn twice.
fn crossing(from: [f32; 2], to: [f32; 2], y: f32) -> Option<f32> {
    let (top, bottom) = if from[1] < to[1] { (from, to) } else { (to, from) };
    let is_crossed = top[1] <= y && y < bottom[1];
    is_crossed.then(|| top[0] + (y - top[1]) * (bottom[0] - top[0]) / (bottom[1] - top[1]))
}

fn fill(line: &mut [u32], color: Color32) {
    if color.a() == 255 {
        line.fill(u32::from_be_bytes([0, color.r(), color.g(), color.b()]));
    } else if color != Color32::TRANSPARENT {
        for pixel in line {
            *pixel = blend(*pixel, color);
        }
    }
}

fn blend(below: u32, color: Color32) -> u32 {
    let rest = 255 - u32::from(color.a());
    let [_, red, green, blue] = below.to_be_bytes();
    let mix = |own: u8, below: u8| (u32::from(own) + (u32::from(below) * rest + 127) / 255).min(255);
    mix(color.r(), red) << 16 | mix(color.g(), green) << 8 | mix(color.b(), blue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::{ImageDelta, Mesh};
    use egui::{ColorImage, pos2, vec2};

    const WHITE: u32 = 0xFF_FFFF;

    fn painter() -> Painter {
        let mut painter = Painter::default();
        let mut delta = TexturesDelta::default();
        let image = ColorImage::filled([1, 1], Color32::WHITE);
        delta.set.entry(TextureId::default()).or_default().push(ImageDelta::full(image, egui::TextureOptions::NEAREST));
        painter.update(&mut delta);
        painter
    }

    fn paint(shapes: &[(Rect, Color32)], clip: Rect) -> Vec<u32> {
        let mut pixels = vec![0; 100];
        let mut mesh = Mesh::default();
        for (area, color) in shapes {
            mesh.add_colored_rect(*area, *color);
        }
        let job = ClippedPrimitive { clip_rect: clip, primitive: Primitive::Mesh(mesh) };
        painter().paint(&mut Canvas { pixels: &mut pixels, stride: 10, width: 10, height: 10 }, &[job], 2.0);
        pixels
    }

    #[test]
    fn paints_every_pixel_once() {
        let everything = Rect::from_min_size(pos2(0.0, 0.0), vec2(5.0, 5.0));
        let half = Color32::from_white_alpha(128);
        let halves = [everything.with_max_x(2.5), everything.with_min_x(2.5)].map(|area| (area, half));
        let pixels = paint(&halves, everything);
        assert!(pixels.iter().all(|&pixel| pixel == 0x80_8080), "{pixels:X?}");
    }

    #[test]
    fn stays_inside_the_part_that_may_be_painted() {
        let everything = Rect::from_min_size(pos2(-50.0, -50.0), vec2(200.0, 200.0));
        let clip = Rect::from_min_size(pos2(1.0, 1.0), vec2(2.0, 1.5));
        let pixels = paint(&[(everything, Color32::WHITE)], clip);
        let painted: Vec<usize> = (0..100).filter(|&index| pixels[index] == WHITE).collect();
        let expected: Vec<usize> = (2..5).flat_map(|row| (2..6).map(move |column| row * 10 + column)).collect();
        assert_eq!(painted, expected);
    }
}
