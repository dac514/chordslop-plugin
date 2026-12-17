//! The look of the Renoise dialog: colours sampled from Renoise's default theme, fonts and the
//! egui style that goes with them.

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(65, 65, 65);
pub const GROUP: Color32 = Color32::from_rgb(52, 52, 52);
pub const GROUP_EDGE: Color32 = Color32::from_rgb(38, 38, 38);
pub const FIELD: Color32 = Color32::from_rgb(42, 42, 42);
pub const FIELD_EDGE: Color32 = Color32::from_rgb(22, 22, 22);
pub const TEXT_FIELD: Color32 = Color32::from_rgb(22, 22, 22);
pub const BUTTON: Color32 = Color32::from_rgb(90, 90, 90);
pub const BUTTON_EDGE: Color32 = Color32::from_rgb(33, 33, 33);
pub const ACCENT: Color32 = Color32::from_rgb(210, 93, 44);
pub const TEXT_STRONG: Color32 = Color32::from_rgb(246, 246, 246);
pub const TEXT: Color32 = Color32::from_rgb(196, 196, 196);
pub const TEXT_DIM: Color32 = Color32::from_rgb(118, 118, 118);
pub const TEXT_DARK: Color32 = Color32::from_rgb(24, 24, 24);
/// The disc of the circle ("button_back" in the theme).
pub const DISC: Color32 = Color32::from_rgb(88, 88, 88);
/// The hole in the centre of the circle ("body_back").
pub const HOLE: Color32 = Color32::from_rgb(68, 68, 68);

/// The base colour the pad palette is built around: Renoise's button colour.
pub const PALETTE_BASE: [u8; 3] = [88, 88, 88];

/// Font sizes, in logical pixels.
pub const SIZE: f32 = 11.0;
pub const SIZE_BIG: f32 = 13.5;
pub const SIZE_SMALL: f32 = 10.5;
pub const SIZE_MONO: f32 = 10.5;

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, bold())
}

pub fn font_mono() -> FontId {
    FontId::new(SIZE_MONO, FontFamily::Monospace)
}

pub fn font_mono_small() -> FontId {
    FontId::new(SIZE_MONO - 1.0, FontFamily::Monospace)
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Text that reads on a fill: dark on light colours, light on dark ones.
pub fn text_on(fill: Color32) -> Color32 {
    let l = 0.299 * fill.r() as f32 + 0.587 * fill.g() as f32 + 0.114 * fill.b() as f32;
    if l > 140.0 { TEXT_DARK } else { TEXT_STRONG }
}

/// Install the fonts and the style. Call it once per egui context.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add(&mut fonts, "noto", include_bytes!("../../assets/fonts/NotoSans-Regular.ttf"));
    add(&mut fonts, "noto-bold", include_bytes!("../../assets/fonts/NotoSans-Bold.ttf"));
    add(&mut fonts, "noto-mono", include_bytes!("../../assets/fonts/NotoSansMono-Regular.ttf"));
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with = |first: &str| [vec![first.to_owned()], fallback.clone()].concat();
    fonts.families.insert(FontFamily::Proportional, with("noto"));
    fonts.families.insert(bold(), with("noto-bold"));
    fonts.families.insert(FontFamily::Monospace, with("noto-mono"));
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Body, font(SIZE)),
            (TextStyle::Button, font(SIZE)),
            (TextStyle::Small, font(SIZE_SMALL)),
            (TextStyle::Monospace, font_mono()),
            (TextStyle::Heading, font_bold(SIZE)),
        ]
        .into();
        style.interaction.tooltip_delay = 0.4;
        style.spacing.interact_size.y = 18.0;
        style.spacing.button_padding = egui::vec2(4.0, 1.0);
        let v = &mut style.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = GROUP;
        v.window_stroke = Stroke::new(1.0, FIELD_EDGE);
        v.extreme_bg_color = TEXT_FIELD;
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = Stroke::new(1.0, TEXT_STRONG);
        v.override_text_color = None;
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = 2.into();
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_STRONG);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_STRONG);
        v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_STRONG);
        v.widgets.inactive.weak_bg_fill = FIELD;
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(50, 50, 50);
        v.widgets.active.weak_bg_fill = FIELD;
        v.widgets.open.weak_bg_fill = FIELD;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, FIELD_EDGE);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, FIELD_EDGE);
        v.widgets.active.bg_stroke = Stroke::new(1.0, FIELD_EDGE);
        v.widgets.open.bg_stroke = Stroke::new(1.0, FIELD_EDGE);
    });
}
