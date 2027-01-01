//! The Dev Labs look: near-black surfaces, the Geist typeface, and one accent colour that the user can choose.

use std::sync::Arc;

use egui::epaint::text::{FontData, FontDefinitions, LayoutJob, TextFormat, VariationCoords};
use egui::{Color32, Context, CornerRadius, FontFamily, FontId, Id, Shadow, Stroke, Ui, Vec2, Visuals};
use tom_core::accent_color::{AccentColor, Rgb};
use tom_core::settings::USUAL_SIDEBAR_WIDTH;
use tom_system::fonts;

use crate::system_fonts;

/// Small corners, as in the VS Code extensions of The Dev Labs.
pub const CARD_CORNER: u8 = 8;
pub const CONTROL_CORNER: u8 = 6;
pub const MARK_CORNER: u8 = 4;

pub const NARROWEST_SIDEBAR: f32 = 176.0;
pub const WIDEST_SIDEBAR: f32 = 300.0;
const _: () = assert!(NARROWEST_SIDEBAR < USUAL_SIDEBAR_WIDTH && USUAL_SIDEBAR_WIDTH < WIDEST_SIDEBAR);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub is_dark: bool,
    pub background: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    /// The chosen item in the sidebar.
    pub selected: Color32,
    pub raised: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub border: Color32,
    pub danger: Color32,
    /// Marks what is active, such as a recording. Buttons and text stay neutral.
    pub accent: Color32,
    pub accent_text: Color32,
    /// A quiet version for backgrounds.
    pub accent_soft: Color32,
}

impl Theme {
    pub fn new(is_dark: bool, accent: AccentColor) -> Self {
        let pick = |dark, light| color(Rgb::hex(if is_dark { dark } else { light }));
        // The surfaces that the accent colour has to stand out from.
        let (surface, card) = if is_dark { (0x1A_1A1D, 0x1A_1A1D) } else { (0xEB_E9E4, 0xFF_FDFA) };
        Self {
            is_dark,
            background: pick(0x0E_0E10, 0xF4_F3F1),
            sidebar: pick(0x13_1316, 0xEB_E9E4),
            card: pick(0x1A_1A1D, 0xFF_FDFA),
            selected: pick(0x26_262B, 0xFF_FDFA),
            raised: pick(0x26_262B, 0xEC_EAE6),
            text: pick(0xF4_F3F1, 0x0E_0E10),
            muted: pick(0xA3_A09A, 0x5A_5960),
            border: pick(0x2B_2B31, 0xDC_DAD5),
            danger: pick(0xFF_8A80, 0xB3_261E),
            accent: color(accent.mark_on(Rgb::hex(surface))),
            accent_text: color(accent.text_on(Rgb::hex(surface))),
            accent_soft: color(accent.tint_on(Rgb::hex(card))),
        }
    }

    pub fn of(ui: &Ui) -> Self {
        ui.data(|data| data.get_temp(Id::NULL)).unwrap_or_else(|| Self::new(true, AccentColor::default()))
    }

    /// Makes everything in the window use it.
    pub fn apply(self, context: &Context) {
        if context.data(|data| data.get_temp::<Self>(Id::NULL)) == Some(self) {
            return;
        }
        context.data_mut(|data| data.insert_temp(Id::NULL, self));
        context.all_styles_mut(|style| {
            style.visuals = self.visuals();
            style.interaction.selectable_labels = false;
            style.spacing.item_spacing = Vec2::ZERO;
            style.spacing.interact_size = Vec2::ZERO;
            style.spacing.button_padding = Vec2::ZERO;
        });
    }

    fn visuals(self) -> Visuals {
        let mut visuals = if self.is_dark { Visuals::dark() } else { Visuals::light() };
        visuals.panel_fill = self.background;
        visuals.window_fill = self.card;
        visuals.window_stroke = Stroke::new(1.0, self.border);
        visuals.window_corner_radius = CornerRadius::same(CARD_CORNER);
        visuals.menu_corner_radius = CornerRadius::same(CARD_CORNER);
        visuals.popup_shadow = Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(70) };
        visuals.window_shadow = visuals.popup_shadow;
        visuals.selection.bg_fill = self.accent.gamma_multiply(0.35);
        visuals.selection.stroke = Stroke::new(1.0, self.text);
        visuals.text_cursor.stroke = Stroke::new(1.5, self.accent);
        visuals.override_text_color = Some(self.text);
        visuals.weak_text_color = Some(self.muted);
        visuals
    }
}

pub fn color(color: Rgb) -> Color32 {
    let [red, green, blue] = color.bytes();
    Color32::from_rgb(red, green, blue)
}

/// How a text looks, except for its colour.
#[derive(Clone, Copy, Debug)]
pub struct Font {
    size: f32,
    weight: f32,
    is_mono: bool,
    letter_spacing: f32,
    /// What is added to the usual height of a line.
    line_spacing: f32,
}

pub const TITLE: Font = Font { letter_spacing: -0.6, ..sans(22.0) }.semibold();

pub const fn sans(size: f32) -> Font {
    Font { size, weight: fonts::REGULAR, is_mono: false, letter_spacing: 0.0, line_spacing: 0.0 }
}

pub const fn mono(size: f32) -> Font {
    Font { is_mono: true, ..sans(size) }
}

impl Font {
    pub const fn medium(self) -> Self {
        Self { weight: fonts::MEDIUM, ..self }
    }

    pub const fn semibold(self) -> Self {
        Self { weight: fonts::SEMIBOLD, ..self }
    }

    pub const fn letters(self, letter_spacing: f32) -> Self {
        Self { letter_spacing, ..self }
    }

    pub const fn lines(self, line_spacing: f32) -> Self {
        Self { line_spacing, ..self }
    }

    pub fn id(self) -> FontId {
        FontId::new(self.size, if self.is_mono { FontFamily::Monospace } else { FontFamily::Proportional })
    }

    pub fn line_height(self) -> f32 {
        (self.size * 1.3 + self.line_spacing).round()
    }

    pub fn format(self, color: Color32) -> TextFormat {
        TextFormat {
            font_id: self.id(),
            color,
            extra_letter_spacing: self.letter_spacing,
            line_height: Some(self.line_height()),
            coords: VariationCoords::new([("wght", self.weight)]),
            ..TextFormat::default()
        }
    }

    pub fn job(self, text: &str, color: Color32) -> LayoutJob {
        LayoutJob::single_section(text.to_owned(), self.format(color))
    }
}

/// The typefaces come with Tom. Letters that they don't have come from the system.
pub fn install_fonts(context: &Context) {
    let mut definitions = FontDefinitions::empty();
    for (family, name, font) in
        [(FontFamily::Proportional, "Geist", fonts::SANS), (FontFamily::Monospace, "Geist Mono", fonts::MONO)]
    {
        definitions.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(font)));
        definitions.families.insert(family, vec![name.to_owned()]);
    }
    context.set_fonts(definitions);
    context.add_font_provider(Arc::new(system_fonts::find));
}
