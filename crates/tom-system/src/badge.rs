//! The badge that floats on the screen during a dictation or a meeting.

use std::fs;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use tiny_skia::{Path, PathBuilder, Pixmap, Transform};
use tom_core::accent_color::Rgb;
use tom_core::badge_position::BadgePosition;
use tom_core::settings::Settings;
use tom_core::{resources, volume};
use ttf_parser::{Face, OutlineBuilder, Tag};

use crate::drawing::{Canvas, Shape};
use crate::system::badge_window::BadgeWindow;

const HEIGHT: f32 = BadgePosition::BADGE_HEIGHT as f32;
const USUAL_WIDTH: f32 = 73.0;
/// Where the voice of a meeting ends, and the time or the button starts after a gap.
const END_OF_VOICE: f32 = 63.0;
const GAP: f32 = 7.0;
const BUTTON: f32 = 18.0;
const BAR: f32 = 3.0;
const BAR_DISTANCE: f32 = 6.0;
const HIGHEST_BAR: f32 = 14.0;
/// In decibels, so that a quiet voice moves the bars too.
const SILENCE: f32 = -55.0;
const RANGE: f32 = 40.0;

const SURFACE: Rgb = Rgb::hex(0x0E_0E10);
const TEXT: Rgb = Rgb::hex(0xF4_F3F1);

/// A badge that is on the screen. It disappears when it is dropped.
pub struct Badge {
    messages: Sender<Message>,
}

enum Message {
    Hear(f32),
    ShowWriting,
    UseSettings(Box<Settings>),
}

impl Badge {
    /// Leaves room for the badge of a meeting that is being recorded at the same time.
    pub fn for_dictation(settings: &Settings, is_beside_meeting: bool) -> Self {
        let look = Look { voice: Voice::new(9, 11.0, 80), meeting: None, is_writing: false };
        Self::open(look, settings.clone(), u8::from(is_beside_meeting), Box::new(|| {}))
    }

    /// `on_stop` is called from another thread when the user presses the button.
    pub fn for_meeting(settings: &Settings, on_stop: impl Fn() + Send + 'static) -> Self {
        let look = Look { voice: Voice::new(7, 24.0, 200), meeting: Some(Instant::now()), is_writing: false };
        Self::open(look, settings.clone(), 0, Box::new(on_stop))
    }

    fn open(look: Look, settings: Settings, row: u8, on_stop: Box<dyn Fn() + Send>) -> Self {
        let (sender, messages) = mpsc::channel();
        thread::spawn(move || look.show(settings, row, on_stop, &messages));
        Self { messages: sender }
    }

    pub fn hear(&self, sound: &[f32]) {
        self.send(Message::Hear(volume::loudness(sound)));
    }

    /// The voice becomes text, and nothing moves any more.
    pub fn show_writing(&self) {
        self.send(Message::ShowWriting);
    }

    pub fn use_settings(&self, settings: &Settings) {
        self.send(Message::UseSettings(Box::new(settings.clone())));
    }

    fn send(&self, message: Message) {
        // Without a screen there is no badge, and nobody who takes the message.
        drop(self.messages.send(message));
    }
}

struct Look {
    voice: Voice,
    /// When the meeting started.
    meeting: Option<Instant>,
    is_writing: bool,
}

/// Everything that a picture of the badge depends on, so that it is only drawn when it changes.
#[derive(Clone, Debug, PartialEq)]
struct Frame {
    width: f32,
    accent: Rgb,
    is_writing: bool,
    bars: Vec<Shape>,
    /// How bright the dot of a meeting is.
    dot: Option<f32>,
    time: Option<String>,
    button: Option<Shape>,
}

impl Look {
    fn show(mut self, mut settings: Settings, row: u8, on_stop: Box<dyn Fn() + Send>, messages: &Receiver<Message>) {
        let Some(window) = BadgeWindow::open(settings.badge_position, row, on_stop) else { return };
        let digits = Digits::load();
        let mut shown = None;
        let mut next_move = Instant::now() + self.voice.interval;
        loop {
            let frame = self.frame(&settings, digits.as_ref());
            if shown.as_ref() != Some(&frame) {
                window.show(&frame.draw(window.scale(), digits.as_ref()), f64::from(frame.width), frame.button);
                shown = Some(frame);
            }
            // While the text is being written, only the end is left to wait for.
            let wait =
                if self.is_writing { Duration::MAX } else { next_move.saturating_duration_since(Instant::now()) };
            match messages.recv_timeout(wait) {
                Ok(Message::Hear(loudness)) => self.voice.hear(loudness),
                Ok(Message::ShowWriting) => self.is_writing = true,
                Ok(Message::UseSettings(new)) => {
                    // It stays where the user dragged it, unless they chose another place.
                    if new.badge_position != settings.badge_position {
                        window.move_to(new.badge_position);
                    }
                    settings = *new;
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.voice.advance();
                    next_move += self.voice.interval;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn frame(&self, settings: &Settings, digits: Option<&Digits>) -> Frame {
        let empty = Frame {
            width: USUAL_WIDTH,
            accent: settings.accent_color.color(),
            is_writing: self.is_writing,
            bars: Vec::new(),
            dot: None,
            time: None,
            button: None,
        };
        if self.is_writing {
            let left = (USUAL_WIDTH - 34.0) / 2.0;
            let bars = [(7.5, 34.0), (13.5, 22.0)].map(|(y, width)| Shape::bar(left, y, width, BAR));
            return Frame { bars: bars.to_vec(), ..empty };
        }
        let Some(start) = self.meeting else { return Frame { bars: self.voice.bars(), ..empty } };
        let seconds = start.elapsed().as_secs();
        let time = settings.badge_shows_time.then(|| clock(seconds));
        let end = END_OF_VOICE + time.as_ref().zip(digits).map_or(0.0, |(time, digits)| GAP + digits.width(time));
        let button = settings.badge_shows_stop_button.then_some(Shape {
            x: end + GAP,
            y: (HEIGHT - BUTTON) / 2.0,
            width: BUTTON,
            height: BUTTON,
            radius: 4.0,
        });
        Frame {
            width: button.map_or(end + 10.0, |button| button.x + BUTTON + BAR),
            bars: self.voice.bars(),
            dot: Some(if seconds.is_multiple_of(2) { 1.0 } else { 0.35 }),
            time,
            button,
            ..empty
        }
    }
}

impl Frame {
    fn draw(&self, scale: f32, digits: Option<&Digits>) -> Pixmap {
        let mut canvas = Canvas::new(self.width, HEIGHT, scale);
        let surface = Shape { x: 0.0, y: 0.0, width: self.width, height: HEIGHT, radius: 6.0 };
        canvas.fill(surface, SURFACE, 0.97);
        canvas.outline(surface, 1.0, Rgb::WHITE, 0.16);
        for bar in &self.bars {
            canvas.fill(*bar, if self.is_writing { TEXT } else { self.accent }, 1.0);
        }
        if let Some(brightness) = self.dot {
            canvas.fill(Shape::circle(10.0, 9.0, 6.0), self.accent, brightness);
        }
        if let Some((time, digits)) = self.time.as_ref().zip(digits) {
            canvas.fill_path(digits.path(time, END_OF_VOICE + GAP).as_ref(), Rgb::WHITE);
        }
        if let Some(button) = self.button {
            canvas.fill(button, Rgb::WHITE, 0.14);
            let square = Shape { x: button.x + 6.0, y: button.y + 6.0, width: 6.0, height: 6.0, radius: 1.0 };
            canvas.fill(square, Rgb::WHITE, 1.0);
        }
        canvas.finish()
    }
}

/// Such as 4:05, and 1:04:05 after an hour.
fn clock(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours == 0 { format!("{minutes}:{seconds:02}") } else { format!("{hours}:{minutes:02}:{seconds:02}") }
}

/// The voice from Tom's logo, moving with the sound.
struct Voice {
    /// From 0 to 1. The newest one is on the right.
    levels: Vec<f32>,
    loudest: f32,
    left: f32,
    interval: Duration,
}

impl Voice {
    fn new(count: usize, left: f32, milliseconds: u64) -> Self {
        Self { levels: vec![0.0; count], loudest: 0.0, left, interval: Duration::from_millis(milliseconds) }
    }

    fn hear(&mut self, loudness: f32) {
        let level = (20.0 * loudness.max(1e-6).log10() - SILENCE) / RANGE;
        self.loudest = self.loudest.max(level.min(1.0));
    }

    fn advance(&mut self) {
        self.levels.remove(0);
        self.levels.push(std::mem::take(&mut self.loudest));
    }

    fn bars(&self) -> Vec<Shape> {
        let bar = |(index, level): (usize, &f32)| {
            let height = BAR + (HIGHEST_BAR - BAR) * level;
            Shape::bar(self.left + index as f32 * BAR_DISTANCE, (HEIGHT - height) / 2.0, BAR, height)
        };
        self.levels.iter().enumerate().map(bar).collect()
    }
}

/// Writes the time.
struct Digits {
    font: Vec<u8>,
}

const FONT_SIZE: f32 = 11.0;
/// Where the digits stand, from the top.
const BASELINE: f32 = 15.9;
const MEDIUM: f32 = 500.0;

impl Digits {
    /// Without the font, a badge has no time.
    fn load() -> Option<Self> {
        let digits = Self { font: fs::read(resources::folder().join("GeistMono.ttf")).ok()? };
        digits.face().is_some().then_some(digits)
    }

    fn face(&self) -> Option<Face<'_>> {
        let mut face = Face::parse(&self.font, 0).ok()?;
        face.set_variation(Tag::from_bytes(b"wght"), MEDIUM);
        Some(face)
    }

    fn width(&self, text: &str) -> f32 {
        let Some(face) = self.face() else { return 0.0 };
        let scale = FONT_SIZE / f32::from(face.units_per_em());
        text.chars().map(|letter| advance(&face, letter) * scale).sum()
    }

    fn path(&self, text: &str, left: f32) -> Option<Path> {
        let face = self.face()?;
        let scale = FONT_SIZE / f32::from(face.units_per_em());
        let mut outline = Outline(PathBuilder::new());
        let mut x = left;
        for letter in text.chars() {
            let mut glyph = Outline(PathBuilder::new());
            face.outline_glyph(face.glyph_index(letter)?, &mut glyph);
            let place = Transform::from_row(scale, 0.0, 0.0, -scale, x, BASELINE);
            if let Some(path) = glyph.0.finish().and_then(|path| path.transform(place)) {
                outline.0.push_path(&path);
            }
            x += advance(&face, letter) * scale;
        }
        outline.0.finish()
    }
}

fn advance(face: &Face, letter: char) -> f32 {
    face.glyph_index(letter).and_then(|glyph| face.glyph_hor_advance(glyph)).map_or(0.0, f32::from)
}

struct Outline(PathBuilder);

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.0.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meeting(settings: &Settings) -> Frame {
        let look = Look { voice: Voice::new(7, 24.0, 200), meeting: Some(Instant::now()), is_writing: false };
        look.frame(settings, None)
    }

    #[test]
    fn makes_room_for_what_the_user_wants_to_see() {
        let mut settings = Settings::default();
        assert_eq!((meeting(&settings).width, meeting(&settings).button), (USUAL_WIDTH, None));
        settings.badge_shows_stop_button = true;
        settings.badge_shows_time = true;
        let frame = meeting(&settings);
        let button = frame.button.unwrap();
        assert!(button.x > END_OF_VOICE && button.x + button.width < frame.width);
        assert_eq!(frame.time.as_deref(), Some("0:00"));
    }

    #[test]
    fn moves_with_the_voice() {
        let mut voice = Voice::new(3, 0.0, 80);
        voice.hear(0.0);
        voice.advance();
        assert!(voice.bars().iter().all(|bar| bar.height == BAR));
        voice.hear(0.2);
        voice.hear(0.001);
        voice.advance();
        assert_eq!(voice.bars().last().map(|bar| bar.height), Some(HIGHEST_BAR));
        assert!(voice.bars()[1].height < HIGHEST_BAR);
    }

    /// To look at them: TOM_PICTURES=folder cargo test -p tom-system pictures
    #[test]
    fn draws_pictures() {
        let digits = Digits { font: fs::read("../../Resources/Fonts/GeistMono.ttf").unwrap() };
        let mut settings = Settings { badge_shows_time: true, badge_shows_stop_button: true, ..Settings::default() };
        let mut look = Look { voice: Voice::new(7, 24.0, 200), meeting: Some(Instant::now()), is_writing: false };
        look.voice.levels = vec![0.1, 0.5, 0.9, 0.4, 0.7, 0.2, 0.0];
        let mut frames = vec![("meeting", look.frame(&settings, Some(&digits)))];
        settings.accent_color = tom_core::accent_color::AccentColor::Teal;
        look.meeting = None;
        look.voice = Voice { levels: vec![0.0, 0.2, 0.4, 0.9, 0.6, 0.3, 0.8, 0.1, 0.0], left: 11.0, ..look.voice };
        frames.push(("dictation", look.frame(&settings, None)));
        look.is_writing = true;
        frames.push(("writing", look.frame(&settings, None)));
        for (name, frame) in frames {
            let picture = frame.draw(4.0, Some(&digits));
            assert_eq!((picture.width(), picture.height()), ((frame.width * 4.0).ceil() as u32, 96));
            if let Some(folder) = std::env::var_os("TOM_PICTURES") {
                picture.save_png(std::path::Path::new(&folder).join(format!("badge-{name}.png"))).unwrap();
            }
        }
    }

    #[test]
    fn tells_the_time() {
        assert_eq!([0, 65, 3599, 3845].map(clock), ["0:00", "1:05", "59:59", "1:04:05"]);
    }
}
