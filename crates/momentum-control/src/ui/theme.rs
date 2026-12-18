//! Colours and fonts, after Sennheiser's own app: a pale grey ground and white cards (near
//! black and graphite in dark mode), one bright blue for everything that is "on", and a
//! neutral grotesque typeface (Inter).

use std::cell::Cell;
use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub surface_hi: Color32,
    pub stroke: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    /// Accent wash behind selected items.
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub overlay: Color32,
    /// Headphone illustration.
    pub product: Color32,
    pub product_hi: Color32,
}

pub const LIGHT: Palette = Palette {
    dark: false,
    bg: Color32::from_rgb(0xEE, 0xEE, 0xEF),
    surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    surface_hi: Color32::from_rgb(0xF2, 0xF2, 0xF3),
    stroke: Color32::from_rgb(0xDF, 0xDF, 0xE2),
    text: Color32::from_rgb(0x14, 0x14, 0x15),
    text_dim: Color32::from_rgb(0x6E, 0x6E, 0x73),
    text_faint: Color32::from_rgb(0xA1, 0xA1, 0xA6),
    accent: Color32::from_rgb(0x0A, 0x8C, 0xD8),
    accent_soft: Color32::from_rgb(0xE3, 0xF1, 0xFA),
    on_accent: Color32::WHITE,
    good: Color32::from_rgb(0x2F, 0xA8, 0x5A),
    warn: Color32::from_rgb(0xE2, 0x9B, 0x00),
    overlay: Color32::from_rgba_premultiplied(8, 12, 20, 110),
    product: Color32::from_rgb(0x1C, 0x1C, 0x1E),
    product_hi: Color32::from_rgb(0x3C, 0x3C, 0x40),
};

pub const DARK: Palette = Palette {
    dark: true,
    bg: Color32::from_rgb(0x0B, 0x0B, 0x0C),
    surface: Color32::from_rgb(0x1C, 0x1C, 0x1E),
    surface_hi: Color32::from_rgb(0x27, 0x27, 0x2A),
    stroke: Color32::from_rgb(0x31, 0x31, 0x35),
    text: Color32::from_rgb(0xF2, 0xF2, 0xF3),
    text_dim: Color32::from_rgb(0xA0, 0xA0, 0xA6),
    text_faint: Color32::from_rgb(0x6B, 0x6B, 0x70),
    accent: Color32::from_rgb(0x1E, 0x9B, 0xE8),
    accent_soft: Color32::from_rgb(0x10, 0x2A, 0x3B),
    on_accent: Color32::WHITE,
    good: Color32::from_rgb(0x34, 0xC7, 0x59),
    warn: Color32::from_rgb(0xF0, 0xB0, 0x2A),
    overlay: Color32::from_rgba_premultiplied(0, 0, 0, 150),
    product: Color32::from_rgb(0x3A, 0x3A, 0x3D),
    product_hi: Color32::from_rgb(0x5A, 0x5A, 0x5F),
};

thread_local! {
    static CURRENT: Cell<Palette> = const { Cell::new(LIGHT) };
}

pub fn set_palette(p: Palette) {
    CURRENT.with(|c| c.set(p));
}

/// Palette for the frame being drawn.
pub fn pal() -> Palette {
    CURRENT.with(|c| c.get())
}

const REGULAR_TTF: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const MEDIUM_TTF: &[u8] = include_bytes!("../../assets/fonts/Inter-Medium.ttf");
const SEMIBOLD_TTF: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");
const BOLD_TTF: &[u8] = include_bytes!("../../assets/fonts/Inter-Bold.ttf");

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        ("pp-regular", REGULAR_TTF),
        ("pp-medium", MEDIUM_TTF),
        ("pp-semibold", SEMIBOLD_TTF),
        ("pp-bold", BOLD_TTF),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    let proportional = fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .expect("proportional family");
    proportional.insert(0, "pp-regular".into());
    // egui's own fonts stay as fallbacks (symbols, other scripts).
    let fallbacks: Vec<String> = proportional.iter().skip(1).cloned().collect();
    for (family, face) in [("medium", "pp-medium"), ("semibold", "pp-semibold"), ("bold", "pp-bold")] {
        let mut list = vec![face.to_string()];
        list.extend(fallbacks.iter().cloned());
        fonts.families.insert(FontFamily::Name(family.into()), list);
    }
    ctx.set_fonts(fonts);
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
