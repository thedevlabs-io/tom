use tiny_skia::Pixmap;
use tom_core::accent_color::Rgb;

use crate::drawing::{Canvas, Shape};

/// What a dictation is doing right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DictationState {
    #[default]
    None,
    Listening,
    Writing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    /// A meeting is being recorded.
    Recording,
    /// Something went wrong that the user should know.
    Notice,
}

/// The logo in the menu bar or next to the clock: a voice above, the text it becomes below. The part that is at work has
/// the accent colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Icon {
    pub dictation: DictationState,
    pub mark: Mark,
    pub accent: Rgb,
}

/// In points, for both sides.
pub const SIZE: f32 = 18.0;
const LINE: f32 = 1.5;
const QUIET: f32 = 0.45;
const ALARM: Rgb = Rgb::hex(0xFF_3B30);

impl Icon {
    /// Whether nothing in it has a colour of its own.
    pub fn is_plain(&self) -> bool {
        self.dictation == DictationState::None && self.mark == Mark::None
    }

    pub fn name(&self) -> &'static str {
        if self.mark == Mark::Recording { "Tom, recording a meeting" } else { "Tom" }
    }

    /// `ink` is what stands out from the bar that the icon is in. `size` is in pixels.
    pub fn draw(&self, ink: Rgb, size: f32) -> Pixmap {
        let mut canvas = Canvas::new(SIZE, SIZE, size / SIZE);
        let (voice, text) = match self.dictation {
            DictationState::None => ((ink, 1.0), (ink, 1.0)),
            DictationState::Listening => ((self.accent, 1.0), (ink, QUIET)),
            DictationState::Writing => ((ink, QUIET), (self.accent, 1.0)),
        };
        for (x, height) in [(1.5, 3.0), (5.0, 7.0), (8.5, 9.0), (12.0, 7.0), (15.5, 3.0)] {
            canvas.fill(Shape::bar(x, 5.0 - height / 2.0, LINE, height), voice.0, voice.1);
        }
        for (y, width) in [(11.5, 15.5), (15.0, 10.0)] {
            canvas.fill(Shape::bar(1.5, y, width, LINE), text.0, text.1);
        }
        match self.mark {
            Mark::None => {}
            Mark::Recording => draw_dot(&mut canvas, self.accent),
            Mark::Notice => draw_dot(&mut canvas, ALARM),
        }
        canvas.finish()
    }
}

/// Cuts a gap around the dot, so that it doesn't touch the lines of text.
fn draw_dot(canvas: &mut Canvas, color: Rgb) {
    canvas.cut_out(Shape::circle(10.5, 10.0, 8.0));
    canvas.fill(Shape::circle(12.0, 11.5, 5.5), color, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon(dictation: DictationState, mark: Mark) -> Icon {
        Icon { dictation, mark, accent: Rgb::hex(0xF4_7C20) }
    }

    fn has_color(icon: Icon) -> bool {
        let picture = icon.draw(Rgb::BLACK, 36.0);
        picture.pixels().iter().any(|pixel| pixel.alpha() == 255 && pixel.red() > pixel.blue())
    }

    #[test]
    fn has_a_colour_only_while_something_happens() {
        assert!(!has_color(icon(DictationState::None, Mark::None)));
        for (dictation, mark) in [
            (DictationState::Listening, Mark::None),
            (DictationState::Writing, Mark::None),
            (DictationState::None, Mark::Recording),
            (DictationState::None, Mark::Notice),
        ] {
            assert!(has_color(icon(dictation, mark)) && !icon(dictation, mark).is_plain());
        }
    }

    #[test]
    fn fits_every_size() {
        for size in [16.0, 18.0, 20.0, 24.0, 32.0, 36.0, 48.0] {
            let picture = icon(DictationState::None, Mark::Recording).draw(Rgb::WHITE, size);
            assert_eq!((picture.width(), picture.height()), (size as u32, size as u32));
            assert!(picture.pixels().iter().any(|pixel| pixel.alpha() == 255));
        }
        if let Some(folder) = std::env::var_os("TOM_PICTURES") {
            let picture = icon(DictationState::Listening, Mark::Recording).draw(Rgb::WHITE, 144.0);
            picture.save_png(std::path::Path::new(&folder).join("icon.png")).unwrap();
        }
    }
}
