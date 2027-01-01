//! The typefaces of The Dev Labs. They are part of the program, so other apps don't see them.

pub const SANS: &[u8] = include_bytes!("../../../Resources/Fonts/Geist.ttf");
pub const MONO: &[u8] = include_bytes!("../../../Resources/Fonts/GeistMono.ttf");

/// How bold a text is, in the numbers that typefaces use.
pub const REGULAR: f32 = 400.0;
pub const MEDIUM: f32 = 500.0;
pub const SEMIBOLD: f32 = 600.0;
