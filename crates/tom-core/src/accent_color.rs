use serde::{Deserialize, Serialize};

/// A colour with parts from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
}

impl Rgb {
    pub const BLACK: Self = Self::hex(0x00_0000);
    pub const WHITE: Self = Self::hex(0xFF_FFFF);

    pub const fn hex(value: u32) -> Self {
        let [_, red, green, blue] = value.to_be_bytes();
        Self { red: red as f64 / 255.0, green: green as f64 / 255.0, blue: blue as f64 / 255.0 }
    }

    pub fn bytes(self) -> [u8; 3] {
        [self.red, self.green, self.blue].map(|part| (part * 255.0).round() as u8)
    }

    fn mixed(self, other: Self, share: f64) -> Self {
        let mix = |own: f64, other: f64| own + (other - own) * share;
        Self { red: mix(self.red, other.red), green: mix(self.green, other.green), blue: mix(self.blue, other.blue) }
    }

    /// From 1 to 21, as the accessibility guidelines define it.
    fn contrast(self, other: Self) -> f64 {
        let (one, two) = (self.brightness(), other.brightness());
        (one.max(two) + 0.05) / (one.min(two) + 0.05)
    }

    fn brightness(self) -> f64 {
        let linear = |part: f64| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
        0.2126 * linear(self.red) + 0.7152 * linear(self.green) + 0.0722 * linear(self.blue)
    }
}

/// The colour that Tom uses for what is active: a recording, a choice, a voice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccentColor {
    #[default]
    Orange,
    Red,
    Pink,
    Violet,
    Blue,
    Teal,
    Green,
    Graphite,
}

/// What the accessibility guidelines ask for.
const READABLE_TEXT: f64 = 4.5;
const VISIBLE_MARK: f64 = 3.0;

impl AccentColor {
    pub const ALL: [Self; 8] =
        [Self::Orange, Self::Red, Self::Pink, Self::Violet, Self::Blue, Self::Teal, Self::Green, Self::Graphite];

    pub fn name(self) -> &'static str {
        match self {
            Self::Orange => "Orange",
            Self::Red => "Red",
            Self::Pink => "Pink",
            Self::Violet => "Violet",
            Self::Blue => "Blue",
            Self::Teal => "Teal",
            Self::Green => "Green",
            Self::Graphite => "Graphite",
        }
    }

    pub fn color(self) -> Rgb {
        Rgb::hex(match self {
            Self::Orange => 0xF4_7C20,
            Self::Red => 0xE5_484D,
            Self::Pink => 0xE3_54A0,
            Self::Violet => 0x8E_6CF0,
            Self::Blue => 0x3E_8BF5,
            Self::Teal => 0x18_A9A0,
            Self::Green => 0x3B_A55C,
            Self::Graphite => 0x8B_8A93,
        })
    }

    pub fn text_on(self, surface: Rgb) -> Rgb {
        self.color_on(surface, READABLE_TEXT)
    }

    /// The colour for icons and dots.
    pub fn mark_on(self, surface: Rgb) -> Rgb {
        self.color_on(surface, VISIBLE_MARK)
    }

    /// Moves the colour towards black or white until it stands out enough.
    fn color_on(self, surface: Rgb, contrast: f64) -> Rgb {
        let target = if surface.contrast(Rgb::WHITE) > surface.contrast(Rgb::BLACK) { Rgb::WHITE } else { Rgb::BLACK };
        let steps = (0..=20).map(|step| self.color().mixed(target, f64::from(step) * 0.05));
        steps.into_iter().find(|color| color.contrast(surface) >= contrast).unwrap_or(target)
    }

    /// A quiet version for backgrounds.
    pub fn tint_on(self, surface: Rgb) -> Rgb {
        surface.mixed(self.color(), 0.16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_be_read_and_seen_everywhere() {
        // The cards and the sidebar, dark and light.
        let surfaces = [0x1A_1A1D, 0x13_1316, 0xFF_FDFA, 0xEB_E9E4].map(Rgb::hex);
        for accent in AccentColor::ALL {
            assert!(accent.color().contrast(Rgb::hex(0x0E_0E10)) >= VISIBLE_MARK);
            for surface in surfaces {
                assert!(accent.text_on(surface).contrast(surface) >= READABLE_TEXT);
                assert!(accent.mark_on(surface).contrast(surface) >= VISIBLE_MARK);
            }
        }
    }

    #[test]
    fn measures_contrast_like_the_guidelines() {
        assert!((Rgb::BLACK.contrast(Rgb::WHITE) - 21.0).abs() < 0.01);
        assert!((Rgb::WHITE.contrast(Rgb::WHITE) - 1.0).abs() < f64::EPSILON);
        assert_eq!(AccentColor::Orange.color().bytes(), [0xF4, 0x7C, 0x20]);
    }
}
